// o agente de autenticação do polkit: quando um programa pede uma ação administrativa (pkexec, gerenciadores
// de pacote, montar discos), o polkitd chama o agente da sessão, e o agente pede a senha numa janela do shell.
//
// O fluxo: o shell registra este processo como agente (RegisterAuthenticationAgent); o polkitd chama
// BeginAuthentication e espera; o agente abre uma conversa com o helper do polkit pelo socket
// /run/polkit/agent-helper.socket (o helper é quem fala com o PAM), mostra o que o PAM pede, manda a senha
// e responde ao polkitd quando acaba. O polkitd nunca vê a senha.
//
// A senha não passa por TextInput: o campo do amane guarda o texto em claro num mapa e não o zera. Aqui ela
// vive num buffer fixo (`Secret`) que só este módulo toca, é zerado ao sair de qualquer caminho, e a tela só
// sabe quantas letras há.
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU64, Ordering, compiler_fence};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use amane::{Key, Service};

use crate::sysbus::{self, Bus, Inbox, Message, Out, Val};

const AUTHORITY: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const AUTHORITY_INTERFACE: &str = "org.freedesktop.PolicyKit1.Authority";
const AGENT_PATH: &str = "/org/freedesktop/PolicyKit1/AuthenticationAgent";
const AGENT_INTERFACE: &str = "org.freedesktop.PolicyKit1.AuthenticationAgent";
const CANCELLED: &str = "org.freedesktop.PolicyKit1.Error.Cancelled";
const FAILED: &str = "org.freedesktop.PolicyKit1.Error.Failed";

const HELPER_SOCKET: &str = "/run/polkit/agent-helper.socket";

// o helper lê a resposta com fgets(512): sobram 510 bytes de senha mais o \n
const MAX_SECRET: usize = 510;
// quantas senhas erradas antes de desistir do pedido
const MAX_TRIES: u32 = 3;
// de quanto em quanto tempo tenta registrar de novo quando outro agente ocupa o lugar
const RETRY: Duration = Duration::from_secs(20);

// ---------- o que a tela lê ----------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PromptUi {
    // o texto que o PAM pediu, já limpo ("senha" para o pedido de senha de sempre)
    pub field: String,
    // quantas letras já foram digitadas: a tela desenha só os pontinhos
    pub typed: usize,
    pub busy: bool,
    pub error: Option<String>,
    pub info: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum AgentState {
    #[default]
    Off,
    Starting,
    Active,
    // já há outro agente nesta sessão (o do Noctalia, por exemplo)
    Conflict,
    Failed(String),
}

#[derive(Default)]
pub struct Polkit {
    pub prompt: Option<PromptUi>,
    pub state: AgentState,
}

impl Service for Polkit {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {}
}

impl Polkit {
    // o aviso que o ajuste mostra junto do interruptor
    pub fn note(&self) -> Option<&'static str> {
        match self.state {
            AgentState::Conflict => Some("outro agente já está ativo nesta sessão; desligue o do Noctalia"),
            AgentState::Failed(_) => Some("não foi possível registrar o agente (veja o terminal)"),
            _ => None,
        }
    }
}

fn edit(change: impl FnOnce(&mut PromptUi)) {
    let mut polkit = Polkit::write();

    if let Some(prompt) = polkit.prompt.as_mut() {
        change(prompt);
    }
}

fn set_state(state: AgentState) {
    let mut polkit = Polkit::write();

    if polkit.state != state {
        polkit.state = state;
    }
}

// ---------- a senha ----------

// um buffer fixo, sem realocar, que não é Clone, Debug nem Display e se apaga ao sair
struct Secret {
    bytes: [u8; 512],
    len: usize,
    chars: usize,
}

fn wipe(bytes: &mut [u8]) {
    for byte in bytes.iter_mut() {
        // volátil, para o compilador não descartar a escrita por ninguém ler depois
        unsafe { std::ptr::write_volatile(byte, 0) };
    }

    compiler_fence(Ordering::SeqCst);
}

impl Secret {
    fn new() -> Box<Self> {
        Box::new(Self { bytes: [0; 512], len: 0, chars: 0 })
    }

    fn push(&mut self, letter: char) -> bool {
        let size = letter.len_utf8();

        if self.len + size > MAX_SECRET {
            return false;
        }

        letter.encode_utf8(&mut self.bytes[self.len..self.len + size]);

        self.len += size;
        self.chars += 1;

        true
    }

    // tira a última letra e zera os bytes dela
    fn pop(&mut self) {
        if self.len == 0 {
            return;
        }

        let mut start = self.len - 1;

        while start > 0 && (self.bytes[start] & 0b1100_0000) == 0b1000_0000 {
            start -= 1;
        }

        wipe(&mut self.bytes[start..self.len]);

        self.len = start;
        self.chars -= 1;
    }

    fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        wipe(&mut self.bytes);

        self.len = 0;
        self.chars = 0;
    }
}

// a senha que está sendo digitada; só existe com um pedido aberto
static SECRET: Mutex<Option<Box<Secret>>> = Mutex::new(None);

fn secret() -> std::sync::MutexGuard<'static, Option<Box<Secret>>> {
    SECRET.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// ---------- o pedido em andamento ----------

enum Command {
    Submit(Box<Secret>),
    Cancel,
}

struct Active {
    cookie: String,
    commands: Sender<Command>,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

fn active() -> std::sync::MutexGuard<'static, Option<Active>> {
    ACTIVE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// teclas da janela do pedido: só Enter, Esc, apagar e letras; a tela nunca vê o que foi digitado
pub fn key(key: Key) {
    let Some(prompt) = Polkit::read().prompt.clone() else {
        return;
    };

    if key == Key::Escape {
        cancel();
        return;
    }

    // verificando: o campo espera
    if prompt.busy {
        return;
    }

    match key {
        Key::Enter => submit(),
        Key::Backspace => edit_secret(|secret| secret.pop()),
        Key::Space => edit_secret(|secret| {
            secret.push(' ');
        }),
        Key::Character(letter) if !letter.is_control() => edit_secret(|secret| {
            secret.push(letter);
        }),
        _ => {}
    }
}

fn edit_secret(change: impl FnOnce(&mut Secret)) {
    let typed = {
        let mut guard = secret();

        let Some(secret) = guard.as_mut() else {
            return;
        };

        change(secret);

        secret.chars
    };

    edit(|prompt| prompt.typed = typed);
}

// Enter: a senha sai do buffer da tela para o trabalhador, que a escreve no helper e a apaga
fn submit() {
    let taken = {
        let mut guard = secret();

        match guard.as_ref() {
            Some(secret) if secret.chars > 0 => guard.take(),
            _ => None,
        }
    };

    let Some(taken) = taken else {
        return;
    };

    // verificando: o campo fica ocupado e vazio até o PAM responder
    edit(|prompt| {
        prompt.busy = true;
        prompt.typed = 0;
        prompt.error = None;
    });

    let sent = active().as_ref().map(|active| active.commands.send(Command::Submit(taken)));

    // sem pedido ativo (ou canal fechado) o Box cai aqui e se apaga
    if !matches!(sent, Some(Ok(()))) {
        edit(|prompt| prompt.busy = false);
    }
}

// Esc ou bloqueio de tela: encerra o pedido aberto
pub fn cancel() {
    if let Some(active) = active().as_ref() {
        let _ = active.commands.send(Command::Cancel);
    }
}

// ---------- o protocolo do helper ----------

#[derive(Debug, PartialEq)]
enum Line {
    Prompt { echo: bool, text: String },
    Error(String),
    Info(String),
    Success,
    Failure,
    Unknown,
}

// o helper escapa a mensagem como o g_strescape do glib: \n, \t, \\, \" e bytes fora do ASCII em octal
fn unescape(raw: &[u8]) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(raw.len());
    let mut index = 0;

    while index < raw.len() {
        let byte = raw[index];

        if byte != b'\\' || index + 1 >= raw.len() {
            out.push(byte);
            index += 1;
            continue;
        }

        index += 1;

        match raw[index] {
            b'n' => out.push(b'\n'),
            b't' => out.push(b'\t'),
            b'r' => out.push(b'\r'),
            b'b' => out.push(8),
            b'f' => out.push(12),
            digit @ b'0'..=b'7' => {
                // até três dígitos octais
                let mut value = u32::from(digit - b'0');
                let mut count = 1;

                while count < 3 && index + 1 < raw.len() && matches!(raw[index + 1], b'0'..=b'7') {
                    index += 1;
                    value = value * 8 + u32::from(raw[index] - b'0');
                    count += 1;
                }

                out.push((value & 0xff) as u8);
            }
            other => out.push(other),
        }

        index += 1;
    }

    String::from_utf8_lossy(&out).to_string()
}

fn parse_line(raw: &[u8]) -> Line {
    let text = unescape(raw);
    let text = text.trim_end_matches(['\r', '\n']);

    let after = |prefix: &str| text.strip_prefix(prefix).map(|rest| rest.to_string());

    if let Some(rest) = after("PAM_PROMPT_ECHO_OFF ") {
        return Line::Prompt { echo: false, text: rest };
    }

    if let Some(rest) = after("PAM_PROMPT_ECHO_ON ") {
        return Line::Prompt { echo: true, text: rest };
    }

    if let Some(rest) = after("PAM_ERROR_MSG ") {
        return Line::Error(rest);
    }

    if let Some(rest) = after("PAM_TEXT_INFO ") {
        return Line::Info(rest);
    }

    match text {
        "SUCCESS" => Line::Success,
        "FAILURE" => Line::Failure,
        _ => Line::Unknown,
    }
}

// o texto do campo: o pedido de senha de sempre vira "senha"; qualquer outro (um código, um PIN) aparece como veio
fn field_name(prompt: &str) -> String {
    let clean = prompt.trim().trim_end_matches(':').trim();
    let lower = clean.to_lowercase();

    if clean.is_empty() || lower.contains("password") || lower.contains("senha") || lower.contains("passwd") {
        String::from("senha")
    } else {
        lower
    }
}

// lê o que o helper manda, uma linha por vez, sem travar: devolve None quando ainda não há uma linha inteira
struct Lines {
    stream: UnixStream,
    pending: Vec<u8>,
}

impl Lines {
    fn next(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            if let Some(end) = self.pending.iter().position(|byte| *byte == b'\n') {
                let mut line: Vec<u8> = self.pending.drain(..=end).collect();

                line.pop();

                return Ok(Some(line));
            }

            let mut chunk = [0u8; 512];

            match self.stream.read(&mut chunk) {
                Ok(0) => return Err(io::Error::from(ErrorKind::UnexpectedEof)),
                Ok(count) => self.pending.extend_from_slice(&chunk[..count]),
                Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Ok(None),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }
}

enum Attempt {
    Success,
    Failure,
    Cancelled,
    Error(String),
}

// uma conversa com o helper: o PAM pede, a tela mostra, a senha vai, o PAM responde
fn attempt(socket: &str, user: &str, cookie: &str, commands: &Receiver<Command>) -> Attempt {
    let Ok(stream) = UnixStream::connect(socket) else {
        return Attempt::Error(String::from("o helper do polkit não está disponível"));
    };

    let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));

    let Ok(mut writer) = stream.try_clone() else {
        return Attempt::Error(String::from("não consegui abrir a conversa com o helper"));
    };

    // o helper espera o usuário e o cookie, um por linha
    if writer.write_all(format!("{user}\n{cookie}\n").as_bytes()).is_err() {
        return Attempt::Error(String::from("o helper do polkit fechou a conversa"));
    }

    let mut lines = Lines { stream, pending: Vec::new() };
    let mut waiting = false;

    loop {
        match commands.try_recv() {
            Ok(Command::Submit(password)) => {
                // a senha só segue se o PAM está esperando uma; do contrário se apaga aqui
                if waiting {
                    waiting = false;

                    let written = writer.write_all(password.as_bytes()).and_then(|()| writer.write_all(b"\n"));

                    if written.is_err() {
                        return Attempt::Error(String::from("o helper do polkit fechou a conversa"));
                    }
                }
            }
            Ok(Command::Cancel) | Err(TryRecvError::Disconnected) => {
                let _ = writer.shutdown(std::net::Shutdown::Both);

                return Attempt::Cancelled;
            }
            Err(TryRecvError::Empty) => {}
        }

        let line = match lines.next() {
            Ok(Some(line)) => line,
            Ok(None) => continue,
            // o helper foi embora sem dizer o resultado: conta como falha
            Err(_) => return Attempt::Failure,
        };

        match parse_line(&line) {
            Line::Prompt { text, .. } => {
                #[cfg(test)]
                tests::PROMPTS.fetch_add(1, Ordering::SeqCst);

                // o que o PAM pedir, eco ligado ou não, aparece mascarado
                *secret() = Some(Secret::new());

                edit(|prompt| {
                    prompt.field = field_name(&text);
                    prompt.typed = 0;
                    prompt.busy = false;
                });

                waiting = true;
            }
            Line::Error(text) => edit(|prompt| prompt.error = Some(text)),
            Line::Info(text) => edit(|prompt| prompt.info = Some(text)),
            Line::Success => return Attempt::Success,
            Line::Failure => return Attempt::Failure,
            Line::Unknown => {}
        }
    }
}

enum Outcome {
    // o polkitd decide pelo resultado que o helper mandou: aqui só se responde ()
    Done,
    Cancelled,
    Error(String),
}

// o pedido inteiro, com as tentativas
fn session(socket: &str, user: &str, cookie: &str, commands: &Receiver<Command>) -> Outcome {
    let mut tries = 0;

    loop {
        match attempt(socket, user, cookie, commands) {
            Attempt::Success => return Outcome::Done,
            Attempt::Cancelled => return Outcome::Cancelled,
            Attempt::Error(text) => return Outcome::Error(text),
            Attempt::Failure => {
                tries += 1;

                if tries >= MAX_TRIES {
                    return Outcome::Done;
                }

                // o campo volta a pedir, com o aviso
                *secret() = Some(Secret::new());

                edit(|prompt| {
                    prompt.error = Some(String::from("senha incorreta"));
                    prompt.typed = 0;
                    prompt.busy = true;
                });
            }
        }
    }
}

// ---------- o pedido do polkitd ----------

struct Begin {
    cookie: String,
    users: Vec<u32>,
}

// BeginAuthentication(s action_id, s message, s icon_name, a{ss} details, s cookie, a(sa{sv}) identities)
fn parse_begin(message: &Message) -> Option<Begin> {
    let values = message.values()?;

    let cookie = values.get(4)?.str()?.to_string();

    let users = values
        .get(5)?
        .array()?
        .iter()
        .filter_map(|identity| {
            let fields = identity.fields()?;

            if fields.first()?.str()? != "unix-user" {
                return None;
            }

            fields.get(1)?.array()?.iter().find_map(|entry| {
                let pair = entry.fields()?;

                if pair.first()?.str()? == "uid" { u32::try_from(pair.get(1)?.uint()?).ok() } else { None }
            })
        })
        .collect();

    Some(Begin { cookie, users })
}

// o usuário que vai se autenticar: o da sessão, se o pedido o aceita; senão o primeiro da lista
fn choose_user(users: &[u32]) -> Option<u32> {
    let mine = std::fs::metadata("/proc/self").map(|meta| meta.uid()).ok();

    mine.filter(|uid| users.contains(uid)).or_else(|| users.first().copied())
}

fn user_name(passwd: &str, uid: u32) -> Option<String> {
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        let name = fields.next()?;

        fields.next()?;

        (fields.next()?.parse::<u32>().ok()? == uid).then(|| name.to_string())
    })
}

// o trabalhador de um pedido: roda a conversa e responde ao polkitd
fn serve_request(bus: Bus, call: Message, begin: Begin, commands: Receiver<Command>) {
    let user = choose_user(&begin.users).and_then(|uid| user_name(&std::fs::read_to_string("/etc/passwd").unwrap_or_default(), uid));

    // um pânico na conversa não pode deixar o cartão aberto nem o polkitd sem resposta
    let outcome = crate::resilient::guarded(|| match user {
        Some(user) => {
            *secret() = Some(Secret::new());

            Polkit::write().prompt = Some(PromptUi {
                field: String::from("senha"),
                busy: true,
                ..PromptUi::default()
            });

            crate::state::polkit_changed(true);

            session(HELPER_SOCKET, &user, &begin.cookie, &commands)
        }
        None => Outcome::Error(String::from("o pedido não traz um usuário que possa se autenticar")),
    })
    .unwrap_or_else(|| Outcome::Error(String::from("erro interno no agente")));

    // qualquer saída fecha a janela e apaga a senha
    Polkit::write().prompt = None;
    drop(secret().take());

    crate::state::polkit_changed(false);

    {
        let mut current = active();

        if current.as_ref().is_some_and(|active| active.cookie == begin.cookie) {
            *current = None;
        }
    }

    // o polkitd decide pelo resultado que o helper mandou a ele: aqui só se responde ()
    // (inclusive depois de uma falha do PAM); Cancelled marca o pedido como dispensado
    let _ = match outcome {
        Outcome::Done => bus.reply(&call),
        Outcome::Cancelled => bus.reply_error(&call, CANCELLED, "cancelado"),
        Outcome::Error(text) => {
            crate::log::warn("polkit", &text);

            bus.reply_error(&call, FAILED, &text)
        }
    };
}

fn text_body(text: &str) -> Vec<u8> {
    let mut body = Out::new();

    body.string(text);

    body.finish()
}

// só o polkitd pode pedir: outro programa do barramento chamando o agente seria uma janela de senha falsa
fn from_authority(inbox: &mut Inbox, message: &Message) -> bool {
    let Some(sender) = message.sender.as_deref() else {
        return false;
    };

    let owner = inbox
        .call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetNameOwner", "s", &text_body(AUTHORITY))
        .ok()
        .and_then(|reply| reply.ok())
        .and_then(|reply| reply.values())
        .and_then(|values| values.first().and_then(|value| value.str().map(str::to_string)));

    owner.as_deref() == Some(sender)
}

fn handle(inbox: &mut Inbox, bus: &Bus, message: Message) {
    if !from_authority(inbox, &message) {
        let _ = bus.reply_error(&message, "org.freedesktop.DBus.Error.AccessDenied", "só o polkitd chama o agente");
        return;
    }

    match message.member.as_deref() {
        Some("BeginAuthentication") => {
            let Some(begin) = parse_begin(&message) else {
                let _ = bus.reply_error(&message, "org.freedesktop.DBus.Error.InvalidArgs", "argumentos inválidos");
                return;
            };

            // um pedido por vez: um novo cancela o anterior, que responde Cancelled sozinho
            let (commands, receiver) = mpsc::channel();

            {
                let mut current = active();

                if let Some(old) = current.take() {
                    let _ = old.commands.send(Command::Cancel);
                }

                *current = Some(Active { cookie: begin.cookie.clone(), commands });
            }

            let bus = bus.clone();

            thread::spawn(move || serve_request(bus, message, begin, receiver));
        }
        Some("CancelAuthentication") => {
            let cookie = message.values().and_then(|values| values.first().and_then(|value| value.str().map(str::to_string))).unwrap_or_default();

            if let Some(active) = active().as_ref().filter(|active| active.cookie == cookie) {
                let _ = active.commands.send(Command::Cancel);
            }

            let _ = bus.reply(&message);
        }
        _ => {
            let _ = bus.reply_error(&message, "org.freedesktop.DBus.Error.UnknownMethod", "método desconhecido");
        }
    }
}

// ---------- o registro no polkitd ----------

fn locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| String::from("C"))
}

// o sujeito do registro: (sa{sv}) com ("unix-session", {"session-id": <o id da sessão>})
fn write_subject(out: &mut Out, session: &str) {
    out.align(8);
    out.string("unix-session");

    let details = out.begin_array(8);

    out.align(8);
    out.string("session-id");
    out.signature("s");
    out.string(session);
    out.end_array(details);
}

fn session_id() -> Option<String> {
    std::env::var("XDG_SESSION_ID").ok().filter(|id| !id.is_empty())
}

enum Registered {
    Yes,
    Conflict,
    No(String),
}

// RegisterAuthenticationAgent((sa{sv}) subject, s locale, s object_path)
fn register(inbox: &mut Inbox) -> Registered {
    let Some(session) = session_id() else {
        return Registered::No(String::from("a variável XDG_SESSION_ID não existe"));
    };

    let mut body = Out::new();

    write_subject(&mut body, &session);
    body.string(&locale());
    body.string(AGENT_PATH);

    match inbox.call(AUTHORITY, AUTHORITY_PATH, AUTHORITY_INTERFACE, "RegisterAuthenticationAgent", "(sa{sv})ss", &body.finish()) {
        Ok(Ok(_)) => Registered::Yes,
        Ok(Err((name, text))) if text.contains("already exists") => {
            let _ = name;

            Registered::Conflict
        }
        Ok(Err((name, text))) => Registered::No(format!("{name}: {text}")),
        Err(error) => Registered::No(error.to_string()),
    }
}

// não espera a resposta: logo depois a conexão fecha, e o polkitd esquece o agente de qualquer jeito
fn unregister(bus: &Bus) {
    let Some(session) = session_id() else {
        return;
    };

    let mut body = Out::new();

    write_subject(&mut body, &session);
    body.string(AGENT_PATH);

    let _ = bus.call(AUTHORITY, AUTHORITY_PATH, AUTHORITY_INTERFACE, "UnregisterAuthenticationAgent", "(sa{sv})s", &body.finish());
}

// a conexão de quem está rodando agora
struct Running {
    bus: Bus,
    registered: bool,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
// cada partida do agente tem um número: uma thread velha sabe pelo número que deve sair
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn running() -> std::sync::MutexGuard<'static, Option<Running>> {
    RUNNING.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn current(generation: u64) -> bool {
    GENERATION.load(Ordering::SeqCst) == generation
}

// liga ou desliga o agente conforme o ajuste "polkit_agent"; chamada na partida e a cada Aplicar
pub fn sync() {
    let wanted = crate::settings::Settings::read().flag("polkit_agent");
    let state = Polkit::read().state.clone();

    if wanted && state == AgentState::Off {
        start();
    } else if !wanted && state != AgentState::Off {
        stop();
    }
}

fn start() {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;

    set_state(AgentState::Starting);

    thread::spawn(move || supervise(generation));
}

// mantém o agente de pé: se a conexão cai, o registro falha cedo ou `run` entra em pânico,
// tenta de novo com espera crescente, até o ajuste ser desligado
fn supervise(generation: u64) {
    let mut backoff = crate::resilient::Backoff::new(Duration::from_secs(2), Duration::from_secs(30));

    while current(generation) {
        set_state(AgentState::Starting);

        let began = Instant::now();

        if crate::resilient::guarded(|| run(generation)).is_none() && current(generation) {
            if let Some(running) = running().take() {
                running.bus.shutdown();
            }

            set_state(AgentState::Failed(String::from("erro interno")));
        }

        let wait = backoff.delay(began.elapsed());
        let mut waited = Duration::ZERO;

        while waited < wait {
            if !current(generation) {
                return;
            }

            thread::sleep(Duration::from_millis(200));
            waited += Duration::from_millis(200);
        }
    }
}

fn stop() {
    GENERATION.fetch_add(1, Ordering::SeqCst);

    // um pedido aberto é cancelado, o que também apaga a senha
    cancel();

    if let Some(running) = running().take() {
        if running.registered {
            unregister(&running.bus);
        }

        // fechar a conexão faz o laço de leitura terminar
        running.bus.shutdown();
    }

    let mut polkit = Polkit::write();

    polkit.state = AgentState::Off;
    polkit.prompt = None;

    drop(polkit);
    drop(secret().take());

    crate::state::polkit_changed(false);
}

fn run(generation: u64) {
    let (bus, mut inbox) = match sysbus::system() {
        Ok(connection) => connection,
        Err(error) => {
            crate::log::error("polkit", format!("sem acesso ao barramento do sistema: {error}"));
            set_state(AgentState::Failed(error.to_string()));
            return;
        }
    };

    // a troca de dono do polkitd é escutada antes de registrar, para não perder o primeiro aviso
    let rule = format!("type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{AUTHORITY}'");

    let _ = inbox.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", "s", &text_body(&rule));

    if !current(generation) {
        bus.shutdown();
        return;
    }

    *running() = Some(Running { bus: bus.clone(), registered: false });

    // registra; se outro agente ocupa o lugar, tenta de novo de tempos em tempos
    loop {
        match register(&mut inbox) {
            Registered::Yes => break,
            Registered::Conflict => {
                if !matches!(Polkit::read().state, AgentState::Conflict) {
                    crate::log::warn("polkit", "outro agente já está registrado nesta sessão; desligue o do Noctalia");
                }

                set_state(AgentState::Conflict);
            }
            Registered::No(error) => {
                crate::log::error("polkit", format!("não registrei o agente: {error}"));
                set_state(AgentState::Failed(error));
            }
        }

        // espera em passos curtos para sair logo quando o ajuste é desligado
        for _ in 0..(RETRY.as_millis() / 200) {
            thread::sleep(Duration::from_millis(200));

            if !current(generation) {
                return;
            }
        }
    }

    if !current(generation) {
        unregister(&bus);
        bus.shutdown();
        return;
    }

    if let Some(running) = running().as_mut() {
        running.registered = true;
    }

    set_state(AgentState::Active);

    while let Ok(message) = inbox.next() {
        if !current(generation) {
            break;
        }

        match message.kind {
            sysbus::CALL if message.path.as_deref() == Some(AGENT_PATH) && message.interface.as_deref() == Some(AGENT_INTERFACE) => {
                handle(&mut inbox, &bus, message);
            }
            // o polkitd reiniciou: o registro dele se perdeu, então registra de novo
            sysbus::SIGNAL if message.member.as_deref() == Some("NameOwnerChanged") => {
                let fresh = message.values().is_some_and(|values| values.get(2).and_then(Val::str).is_some_and(|owner| !owner.is_empty()));

                if fresh {
                    let _ = register(&mut inbox);
                }
            }
            _ => {}
        }
    }

    // a conexão caiu (ou foi fechada por `stop`): se ainda era a vez deste agente, o estado reflete a queda
    if current(generation) {
        crate::log::error("polkit", "a conexão com o barramento caiu");
        *running() = None;
        set_state(AgentState::Failed(String::from("conexão perdida")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::sync::atomic::AtomicUsize;

    // quantas vezes o PAM pediu a senha, e uma trava: os testes de conversa dividem o estado global
    pub(super) static PROMPTS: AtomicUsize = AtomicUsize::new(0);
    static SERIAL: Mutex<()> = Mutex::new(());

    #[test]
    fn secret_holds_utf8_and_wipes() {
        let mut secret = Secret::new();

        assert!(secret.push('a'));
        assert!(secret.push('é'));
        assert!(secret.push('日'));
        assert_eq!(secret.chars, 3);
        assert_eq!(secret.as_bytes(), "aé日".as_bytes());

        secret.pop();
        assert_eq!(secret.as_bytes(), "aé".as_bytes());
        // os bytes tirados foram zerados
        assert!(secret.bytes[3..].iter().all(|byte| *byte == 0));

        secret.pop();
        secret.pop();
        secret.pop();
        assert_eq!(secret.len, 0);
        assert_eq!(secret.chars, 0);
    }

    #[test]
    fn secret_stops_at_510_bytes() {
        let mut secret = Secret::new();

        for _ in 0..MAX_SECRET {
            assert!(secret.push('x'));
        }

        assert!(!secret.push('y'));
        assert_eq!(secret.len, MAX_SECRET);

        // uma letra de dois bytes que não cabe também fica de fora
        secret.pop();
        assert!(secret.push('x'));
        secret.pop();
        secret.pop();
        assert!(secret.push('é'));
        assert!(!secret.push('é'));
    }

    #[test]
    fn wipe_zeroes_bytes() {
        let mut bytes = *b"segredo!";

        wipe(&mut bytes);

        assert_eq!(bytes, [0; 8]);
    }

    #[test]
    fn unescape_follows_glib() {
        assert_eq!(unescape(b"Password: "), "Password: ");
        assert_eq!(unescape(b"uma\\nlinha"), "uma\nlinha");
        assert_eq!(unescape(b"barra \\\\ e aspa \\\""), "barra \\ e aspa \"");
        // "é" são os bytes 0xC3 0xA9, em octal
        assert_eq!(unescape(b"Autentica\\303\\247\\303\\243o"), "Autenticação");
        assert_eq!(unescape(b"termina em \\"), "termina em \\");
    }

    #[test]
    fn helper_lines_are_classified() {
        assert_eq!(parse_line(b"PAM_PROMPT_ECHO_OFF Password: "), Line::Prompt { echo: false, text: String::from("Password: ") });
        assert_eq!(parse_line(b"PAM_PROMPT_ECHO_ON Usu\\303\\241rio: "), Line::Prompt { echo: true, text: String::from("Usuário: ") });
        assert_eq!(parse_line(b"PAM_ERROR_MSG Tente de novo"), Line::Error(String::from("Tente de novo")));
        assert_eq!(parse_line(b"PAM_TEXT_INFO Toque na chave"), Line::Info(String::from("Toque na chave")));
        assert_eq!(parse_line(b"SUCCESS"), Line::Success);
        assert_eq!(parse_line(b"FAILURE"), Line::Failure);
        assert_eq!(parse_line(b"qualquer coisa"), Line::Unknown);
    }

    #[test]
    fn field_names() {
        assert_eq!(field_name("Password: "), "senha");
        assert_eq!(field_name("Senha:"), "senha");
        assert_eq!(field_name("Código de verificação:"), "código de verificação");
        assert_eq!(field_name(""), "senha");
    }

    #[test]
    fn user_lookup_and_choice() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\nana:x:1000:1000:Ana:/home/ana:/bin/fish\n";

        assert_eq!(user_name(passwd, 1000).as_deref(), Some("ana"));
        assert_eq!(user_name(passwd, 0).as_deref(), Some("root"));
        assert_eq!(user_name(passwd, 7), None);

        // sem o usuário da sessão na lista, vale o primeiro
        assert_eq!(choose_user(&[4242, 4243]), Some(4242));
        assert_eq!(choose_user(&[]), None);
    }

    // um helper falso: lê usuário e cookie, pede a senha e responde conforme ela
    fn fake_helper(path: &str, sessions: usize) -> thread::JoinHandle<Vec<String>> {
        let _ = std::fs::remove_file(path);

        let listener = UnixListener::bind(path).unwrap();

        thread::spawn(move || {
            let mut seen = Vec::new();

            for _ in 0..sessions {
                let (mut stream, _) = listener.accept().unwrap();

                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();

                std::io::BufRead::read_line(&mut reader, &mut line).unwrap();
                seen.push(line.trim().to_string());

                line.clear();
                std::io::BufRead::read_line(&mut reader, &mut line).unwrap();
                seen.push(line.trim().to_string());

                stream.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();

                line.clear();
                std::io::BufRead::read_line(&mut reader, &mut line).unwrap();
                seen.push(line.trim().to_string());

                let _ = stream.write_all(if line.trim() == "certa" { b"SUCCESS\n" } else { b"PAM_ERROR_MSG Authentication failure\nFAILURE\n" });
            }

            seen
        })
    }

    fn send(commands: &Sender<Command>, text: &str) {
        let mut password = Secret::new();

        for letter in text.chars() {
            password.push(letter);
        }

        commands.send(Command::Submit(password)).unwrap();
    }

    // espera o PAM fazer o pedido de número `count`
    fn wait_for_prompt(count: usize) {
        for _ in 0..200 {
            if PROMPTS.load(Ordering::SeqCst) >= count {
                return;
            }

            thread::sleep(Duration::from_millis(20));
        }

        panic!("o pedido de senha não chegou");
    }

    fn begin_test() -> (std::sync::MutexGuard<'static, ()>, usize) {
        let guard = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        drop(secret().take());
        Polkit::write().prompt = Some(PromptUi::default());

        (guard, PROMPTS.load(Ordering::SeqCst))
    }

    #[test]
    fn session_retries_then_succeeds_with_the_right_password() {
        let (_serial, base) = begin_test();

        let path = "/tmp/hououin-test-helper-a.sock";
        let helper = fake_helper(path, 2);

        let (commands, receiver) = mpsc::channel();
        let worker = thread::spawn(move || session(path, "ana", "cookie-1", &receiver));

        wait_for_prompt(base + 1);
        send(&commands, "errada");

        // depois da falha, um novo pedido, com o aviso no campo
        wait_for_prompt(base + 2);
        assert_eq!(Polkit::read().prompt.as_ref().and_then(|prompt| prompt.error.clone()).as_deref(), Some("senha incorreta"));
        send(&commands, "certa");

        assert!(matches!(worker.join().unwrap(), Outcome::Done));
        assert_eq!(helper.join().unwrap(), ["ana", "cookie-1", "errada", "ana", "cookie-1", "certa"]);

        drop(secret().take());
        Polkit::write().prompt = None;
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn session_gives_up_after_three_wrong_passwords() {
        let (_serial, base) = begin_test();

        let path = "/tmp/hououin-test-helper-b.sock";
        let helper = fake_helper(path, 3);

        let (commands, receiver) = mpsc::channel();
        let worker = thread::spawn(move || session(path, "ana", "cookie-2", &receiver));

        for round in 1..=3 {
            wait_for_prompt(base + round);
            send(&commands, "errada");
        }

        assert!(matches!(worker.join().unwrap(), Outcome::Done));
        assert_eq!(helper.join().unwrap().len(), 9);

        drop(secret().take());
        Polkit::write().prompt = None;
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn cancel_closes_the_conversation() {
        let (_serial, base) = begin_test();

        let path = "/tmp/hououin-test-helper-c.sock";
        let _helper = fake_helper(path, 1);

        let (commands, receiver) = mpsc::channel();
        let worker = thread::spawn(move || session(path, "ana", "cookie-3", &receiver));

        wait_for_prompt(base + 1);
        commands.send(Command::Cancel).unwrap();

        assert!(matches!(worker.join().unwrap(), Outcome::Cancelled));

        drop(secret().take());
        Polkit::write().prompt = None;
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn missing_helper_is_an_error_not_a_hang() {
        let (_serial, _) = begin_test();
        let (_commands, receiver) = mpsc::channel();

        let outcome = session("/tmp/hououin-nao-existe.sock", "ana", "cookie-4", &receiver);

        assert!(matches!(outcome, Outcome::Error(_)));
    }
}
