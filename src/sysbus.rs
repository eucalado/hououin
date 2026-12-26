// um cliente D-Bus mínimo, só com a biblioteca padrão. O agente do polkit precisa registrar o próprio processo
// no polkitd (a chamada leva uma estrutura `(sa{sv})` que a API de D-Bus do amane não monta) e receber as
// chamadas do polkitd, e o amane não deixa um projeto acrescentar crates (o `amane compile` refaz o Cargo.toml).
// Então este módulo fala o protocolo direto: autenticação EXTERNAL, Hello, chamadas, respostas e sinais.
// Só o necessário: mensagens pequenas, bytes little-endian, sem passar descritores de arquivo.
use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub const CALL: u8 = 1;
pub const RETURN: u8 = 2;
pub const ERROR: u8 = 3;
pub const SIGNAL: u8 = 4;

// nenhuma mensagem nossa nem do polkitd chega perto disso
const MAX_MESSAGE: usize = 1 << 20;
const DEFAULT_ADDRESS: &str = "unix:path=/run/dbus/system_bus_socket";

// ---------- valores ----------

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Byte(u8),
    Bool(bool),
    Int(i64),
    Uint(u64),
    Double(f64),
    Str(String),
    Variant(Box<Val>),
    Array(Vec<Val>),
    // uma estrutura, ou uma entrada de dicionário (chave e valor)
    Struct(Vec<Val>),
}

impl Val {
    pub fn str(&self) -> Option<&str> {
        match self {
            Val::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn uint(&self) -> Option<u64> {
        match self {
            Val::Uint(number) => Some(*number),
            Val::Variant(inner) => inner.uint(),
            _ => None,
        }
    }

    pub fn array(&self) -> Option<&[Val]> {
        match self {
            Val::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn fields(&self) -> Option<&[Val]> {
        match self {
            Val::Struct(fields) => Some(fields),
            _ => None,
        }
    }
}

fn alignment(kind: u8) -> usize {
    match kind {
        b'n' | b'q' => 2,
        b'b' | b'i' | b'u' | b's' | b'o' | b'a' => 4,
        b'x' | b't' | b'd' | b'(' | b'{' => 8,
        _ => 1,
    }
}

// onde termina o tipo completo que começa em `start` da assinatura
fn complete_end(signature: &[u8], start: usize) -> Option<usize> {
    match *signature.get(start)? {
        b'a' => complete_end(signature, start + 1),
        open @ (b'(' | b'{') => {
            let close = if open == b'(' { b')' } else { b'}' };

            let mut depth = 0;

            for (index, byte) in signature.iter().enumerate().skip(start) {
                if *byte == open {
                    depth += 1;
                } else if *byte == close {
                    depth -= 1;

                    if depth == 0 {
                        return Some(index + 1);
                    }
                }
            }

            None
        }
        _ => Some(start + 1),
    }
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn align(&mut self, to: usize) -> Option<()> {
        let next = self.pos.checked_add(to - 1)? / to * to;

        if next > self.data.len() {
            return None;
        }

        self.pos = next;

        Some(())
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(count)?;
        let bytes = self.data.get(self.pos..end)?;

        self.pos = end;

        Some(bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.align(4)?;

        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn text(&mut self) -> Option<String> {
        let length = self.u32()? as usize;
        let bytes = self.take(length)?;

        self.take(1)?;

        Some(String::from_utf8_lossy(bytes).to_string())
    }

    fn signature(&mut self) -> Option<String> {
        let length = usize::from(*self.take(1)?.first()?);
        let bytes = self.take(length)?;

        self.take(1)?;

        Some(String::from_utf8_lossy(bytes).to_string())
    }

    // lê um valor do tipo que começa em `at`, e avança `at` para depois dele
    fn value(&mut self, signature: &[u8], at: &mut usize, depth: usize) -> Option<Val> {
        if depth > 16 {
            return None;
        }

        let kind = *signature.get(*at)?;

        match kind {
            b'y' => {
                *at += 1;
                Some(Val::Byte(*self.take(1)?.first()?))
            }
            b'b' => {
                *at += 1;
                Some(Val::Bool(self.u32()? != 0))
            }
            b'n' | b'q' => {
                *at += 1;
                self.align(2)?;

                let raw = u16::from_le_bytes(self.take(2)?.try_into().ok()?);

                Some(if kind == b'n' { Val::Int(i64::from(raw as i16)) } else { Val::Uint(u64::from(raw)) })
            }
            b'i' => {
                *at += 1;
                Some(Val::Int(i64::from(self.u32()? as i32)))
            }
            b'u' => {
                *at += 1;
                Some(Val::Uint(u64::from(self.u32()?)))
            }
            b'x' | b't' => {
                *at += 1;
                self.align(8)?;

                let raw = u64::from_le_bytes(self.take(8)?.try_into().ok()?);

                Some(if kind == b'x' { Val::Int(raw as i64) } else { Val::Uint(raw) })
            }
            b'd' => {
                *at += 1;
                self.align(8)?;

                Some(Val::Double(f64::from_le_bytes(self.take(8)?.try_into().ok()?)))
            }
            b's' | b'o' => {
                *at += 1;
                Some(Val::Str(self.text()?))
            }
            b'g' => {
                *at += 1;
                Some(Val::Str(self.signature()?))
            }
            b'v' => {
                *at += 1;

                let inner = self.signature()?;
                let mut inner_at = 0;

                Some(Val::Variant(Box::new(self.value(inner.as_bytes(), &mut inner_at, depth + 1)?)))
            }
            b'a' => {
                let element = *at + 1;
                let end = complete_end(signature, element)?;

                *at = end;

                let length = self.u32()? as usize;

                if length > MAX_MESSAGE {
                    return None;
                }

                // o primeiro elemento começa alinhado ao tipo dele, mesmo com o vetor vazio
                self.align(alignment(*signature.get(element)?))?;

                let stop = self.pos.checked_add(length)?;

                if stop > self.data.len() {
                    return None;
                }

                let mut items = Vec::new();

                while self.pos < stop {
                    let mut inner_at = element;

                    items.push(self.value(&signature[..end], &mut inner_at, depth + 1)?);
                }

                Some(Val::Array(items))
            }
            b'(' | b'{' => {
                let end = complete_end(signature, *at)?;

                self.align(8)?;

                let mut fields = Vec::new();
                let mut inner = *at + 1;

                while inner < end - 1 {
                    fields.push(self.value(signature, &mut inner, depth + 1)?);
                }

                *at = end;

                Some(Val::Struct(fields))
            }
            _ => None,
        }
    }
}

// ---------- mensagens ----------

#[derive(Debug, Clone, Default)]
pub struct Message {
    pub kind: u8,
    pub serial: u32,
    pub path: Option<String>,
    pub interface: Option<String>,
    pub member: Option<String>,
    pub sender: Option<String>,
    pub error: Option<String>,
    pub reply_serial: Option<u32>,
    pub signature: String,
    body: Vec<u8>,
}

impl Message {
    // os argumentos, na ordem; None se o corpo não bate com a assinatura
    pub fn values(&self) -> Option<Vec<Val>> {
        let mut cursor = Cursor { data: &self.body, pos: 0 };
        let signature = self.signature.as_bytes();

        let mut at = 0;
        let mut values = Vec::new();

        while at < signature.len() {
            values.push(cursor.value(signature, &mut at, 0)?);
        }

        Some(values)
    }
}

// lê uma mensagem inteira do começo do buffer; devolve também quantos bytes ela ocupa
fn parse(buffer: &[u8]) -> io::Result<Option<(Message, usize)>> {
    let bad = |text: &str| io::Error::new(ErrorKind::InvalidData, text.to_string());

    if buffer.len() < 16 {
        return Ok(None);
    }

    if buffer[0] != b'l' {
        return Err(bad("mensagem em big-endian"));
    }

    let word = |at: usize| u32::from_le_bytes([buffer[at], buffer[at + 1], buffer[at + 2], buffer[at + 3]]) as usize;

    let (body_length, fields_length) = (word(4), word(12));
    let body_start = (16 + fields_length).div_ceil(8) * 8;
    let total = body_start + body_length;

    if total > MAX_MESSAGE {
        return Err(bad("mensagem grande demais"));
    }

    if buffer.len() < total {
        return Ok(None);
    }

    let mut message = Message { kind: buffer[1], serial: word(8) as u32, body: buffer[body_start..total].to_vec(), ..Message::default() };

    let mut cursor = Cursor { data: &buffer[16..16 + fields_length], pos: 0 };

    while cursor.pos < cursor.data.len() {
        cursor.align(8).ok_or_else(|| bad("campo de cabeçalho truncado"))?;

        if cursor.pos >= cursor.data.len() {
            break;
        }

        let code = *cursor.take(1).and_then(|byte| byte.first()).ok_or_else(|| bad("campo de cabeçalho truncado"))?;
        let signature = cursor.signature().ok_or_else(|| bad("campo de cabeçalho truncado"))?;
        let mut at = 0;

        let value = cursor.value(signature.as_bytes(), &mut at, 0).ok_or_else(|| bad("campo de cabeçalho inválido"))?;

        match (code, value) {
            (1, Val::Str(text)) => message.path = Some(text),
            (2, Val::Str(text)) => message.interface = Some(text),
            (3, Val::Str(text)) => message.member = Some(text),
            (4, Val::Str(text)) => message.error = Some(text),
            (5, Val::Uint(number)) => message.reply_serial = Some(number as u32),
            (7, Val::Str(text)) => message.sender = Some(text),
            (8, Val::Str(text)) => message.signature = text,
            _ => {}
        }
    }

    Ok(Some((message, total)))
}

// ---------- escrita ----------

#[derive(Default)]
pub struct Out {
    buf: Vec<u8>,
}

impl Out {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn align(&mut self, to: usize) {
        while !self.buf.len().is_multiple_of(to) {
            self.buf.push(0);
        }
    }

    pub fn u32(&mut self, number: u32) {
        self.align(4);
        self.buf.extend_from_slice(&number.to_le_bytes());
    }

    // string ou caminho de objeto: tamanho, bytes e um zero
    pub fn string(&mut self, text: &str) {
        self.u32(text.len() as u32);
        self.buf.extend_from_slice(text.as_bytes());
        self.buf.push(0);
    }

    pub fn signature(&mut self, text: &str) {
        self.buf.push(text.len() as u8);
        self.buf.extend_from_slice(text.as_bytes());
        self.buf.push(0);
    }

    // começa um vetor: o tamanho entra depois, em `end_array`
    pub fn begin_array(&mut self, element_alignment: usize) -> (usize, usize) {
        self.align(4);

        let at = self.buf.len();

        self.buf.extend_from_slice(&[0; 4]);
        self.align(element_alignment);

        (at, self.buf.len())
    }

    pub fn end_array(&mut self, (at, start): (usize, usize)) {
        let length = (self.buf.len() - start) as u32;

        self.buf[at..at + 4].copy_from_slice(&length.to_le_bytes());
    }

    pub fn finish(self) -> Vec<u8> {
        self.buf
    }
}

enum Field<'a> {
    Path(&'a str),
    Text(&'a str),
    Number(u32),
    Signature(&'a str),
}

fn build(kind: u8, serial: u32, fields: &[(u8, Field)], signature: &str, body: &[u8]) -> Vec<u8> {
    let mut out = Out::new();

    // endianness, tipo, flags (sem resposta automática de erro), versão do protocolo
    out.buf.extend_from_slice(&[b'l', kind, 0, 1]);
    out.u32(body.len() as u32);
    out.u32(serial);

    let array = out.begin_array(8);

    let mut all: Vec<(u8, &Field)> = fields.iter().map(|(code, field)| (*code, field)).collect();

    let signature_field = Field::Signature(signature);

    if !body.is_empty() {
        all.push((8, &signature_field));
    }

    for (code, field) in all {
        out.align(8);
        out.buf.push(code);

        match field {
            Field::Path(text) => {
                out.signature("o");
                out.string(text);
            }
            Field::Text(text) => {
                out.signature("s");
                out.string(text);
            }
            Field::Number(number) => {
                out.signature("u");
                out.u32(*number);
            }
            Field::Signature(text) => {
                out.signature("g");
                out.signature(text);
            }
        }
    }

    out.end_array(array);
    out.align(8);
    out.buf.extend_from_slice(body);

    out.finish()
}

// ---------- a conexão ----------

// o lado que escreve: pode ser clonado e usado de qualquer thread
#[derive(Clone)]
pub struct Bus {
    writer: Arc<Mutex<UnixStream>>,
    serial: Arc<AtomicU32>,
}

impl Bus {
    fn send(&self, kind: u8, fields: &[(u8, Field)], signature: &str, body: &[u8]) -> io::Result<u32> {
        let serial = self.serial.fetch_add(1, Ordering::SeqCst) + 1;
        let bytes = build(kind, serial, fields, signature, body);

        let mut writer = self.writer.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        writer.write_all(&bytes)?;

        Ok(serial)
    }

    // uma chamada de método; devolve o número de série, que a resposta traz de volta
    pub fn call(&self, destination: &str, path: &str, interface: &str, member: &str, signature: &str, body: &[u8]) -> io::Result<u32> {
        self.send(
            CALL,
            &[(1, Field::Path(path)), (2, Field::Text(interface)), (3, Field::Text(member)), (6, Field::Text(destination))],
            signature,
            body,
        )
    }

    // a resposta vazia de uma chamada
    pub fn reply(&self, to: &Message) -> io::Result<()> {
        let mut fields = vec![(5, Field::Number(to.serial))];

        if let Some(sender) = to.sender.as_deref() {
            fields.push((6, Field::Text(sender)));
        }

        self.send(RETURN, &fields, "", &[]).map(|_| ())
    }

    pub fn reply_error(&self, to: &Message, name: &str, text: &str) -> io::Result<()> {
        let mut fields = vec![(4, Field::Text(name)), (5, Field::Number(to.serial))];

        if let Some(sender) = to.sender.as_deref() {
            fields.push((6, Field::Text(sender)));
        }

        let mut body = Out::new();

        body.string(text);

        self.send(ERROR, &fields, "s", &body.finish()).map(|_| ())
    }

    // fecha a conexão: o laço que lê termina, e o polkitd esquece o agente sozinho
    pub fn shutdown(&self) {
        let writer = self.writer.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        let _ = writer.shutdown(Shutdown::Both);
    }
}

// o lado que lê: um laço só
pub struct Inbox {
    stream: UnixStream,
    buffer: Vec<u8>,
    backlog: VecDeque<Message>,
    bus: Bus,
}

// o erro que o outro lado respondeu a uma chamada: nome e texto
pub type Remote = (String, String);

impl Inbox {
    fn read_message(&mut self) -> io::Result<Message> {
        loop {
            if let Some((message, used)) = parse(&self.buffer)? {
                self.buffer.drain(..used);

                return Ok(message);
            }

            let mut chunk = [0u8; 4096];

            match self.stream.read(&mut chunk) {
                Ok(0) => return Err(io::Error::from(ErrorKind::UnexpectedEof)),
                Ok(count) => self.buffer.extend_from_slice(&chunk[..count]),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }

    // a próxima mensagem; bloqueia, e dá erro quando a conexão cai
    pub fn next(&mut self) -> io::Result<Message> {
        match self.backlog.pop_front() {
            Some(message) => Ok(message),
            None => self.read_message(),
        }
    }

    // chama e espera a resposta; o que chegar no meio (outras chamadas, sinais) fica na fila para o `next`
    pub fn call(&mut self, destination: &str, path: &str, interface: &str, member: &str, signature: &str, body: &[u8]) -> io::Result<Result<Message, Remote>> {
        let serial = self.bus.call(destination, path, interface, member, signature, body)?;

        loop {
            let message = self.read_message()?;

            if message.reply_serial == Some(serial) && (message.kind == RETURN || message.kind == ERROR) {
                if message.kind == RETURN {
                    return Ok(Ok(message));
                }

                let text = message.values().and_then(|values| values.first().and_then(|value| value.str().map(str::to_string))).unwrap_or_default();

                return Ok(Err((message.error.clone().unwrap_or_default(), text)));
            }

            self.backlog.push_back(message);
        }
    }
}

fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;

    while index < bytes.len() {
        let escaped = (bytes[index] == b'%' && index + 2 < bytes.len())
            .then(|| std::str::from_utf8(&bytes[index + 1..index + 3]).ok().and_then(|hex| u8::from_str_radix(hex, 16).ok()))
            .flatten();

        match escaped {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }

    out
}

fn open(address: &str) -> io::Result<UnixStream> {
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::SocketAddr;

    for entry in address.split(';') {
        let Some(rest) = entry.strip_prefix("unix:") else {
            continue;
        };

        for pair in rest.split(',') {
            if let Some(path) = pair.strip_prefix("path=") {
                return UnixStream::connect(String::from_utf8_lossy(&percent_decode(path)).to_string());
            }

            if let Some(name) = pair.strip_prefix("abstract=") {
                return UnixStream::connect_addr(&SocketAddr::from_abstract_name(percent_decode(name))?);
            }
        }
    }

    Err(io::Error::new(ErrorKind::InvalidInput, "endereço de barramento sem socket unix"))
}

// o barramento do sistema: DBUS_SYSTEM_BUS_ADDRESS, ou o socket de sempre
pub fn system() -> io::Result<(Bus, Inbox)> {
    connect(&std::env::var("DBUS_SYSTEM_BUS_ADDRESS").unwrap_or_else(|_| String::from(DEFAULT_ADDRESS)))
}

pub fn connect(address: &str) -> io::Result<(Bus, Inbox)> {
    let mut stream = open(address)?;

    // EXTERNAL: o daemon confere o uid pelas credenciais do socket; o uid vai em hexadecimal do texto
    let uid = std::fs::metadata("/proc/self")?.uid();
    let hex: String = uid.to_string().bytes().map(|byte| format!("{byte:02x}")).collect();

    stream.write_all(format!("\0AUTH EXTERNAL {hex}\r\n").as_bytes())?;

    // a resposta é lida byte a byte para não engolir nada do que vem depois
    let mut line = Vec::new();

    while !line.ends_with(b"\r\n") {
        let mut byte = [0u8; 1];

        stream.read_exact(&mut byte)?;
        line.push(byte[0]);

        if line.len() > 512 {
            return Err(io::Error::new(ErrorKind::InvalidData, "resposta de autenticação longa demais"));
        }
    }

    if !line.starts_with(b"OK") {
        return Err(io::Error::new(ErrorKind::PermissionDenied, "o barramento recusou a autenticação"));
    }

    stream.write_all(b"BEGIN\r\n")?;

    let bus = Bus { writer: Arc::new(Mutex::new(stream.try_clone()?)), serial: Arc::new(AtomicU32::new(0)) };

    let mut inbox = Inbox { stream, buffer: Vec::new(), backlog: VecDeque::new(), bus: bus.clone() };

    inbox
        .call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", "", &[])?
        .map_err(|(name, text)| io::Error::other(format!("{name}: {text}")))?;

    Ok((bus, inbox))
}

#[cfg(test)]
mod tests {
    use super::*;

    // uma mensagem montada e lida de volta
    #[test]
    fn a_call_survives_a_round_trip() {
        let mut body = Out::new();

        body.string("olá");
        body.u32(7);

        let bytes = build(
            CALL,
            5,
            &[(1, Field::Path("/a/b")), (2, Field::Text("org.exemplo.Interface")), (3, Field::Text("Metodo")), (6, Field::Text(":1.9"))],
            "su",
            &body.finish(),
        );

        let (message, used) = parse(&bytes).unwrap().unwrap();

        assert_eq!(used, bytes.len());
        assert_eq!(message.kind, CALL);
        assert_eq!(message.serial, 5);
        assert_eq!(message.path.as_deref(), Some("/a/b"));
        assert_eq!(message.interface.as_deref(), Some("org.exemplo.Interface"));
        assert_eq!(message.member.as_deref(), Some("Metodo"));
        assert_eq!(message.values().unwrap(), vec![Val::Str(String::from("olá")), Val::Uint(7)]);
    }

    #[test]
    fn an_incomplete_message_waits_for_more_bytes() {
        let bytes = build(CALL, 1, &[(1, Field::Path("/")), (3, Field::Text("X"))], "", &[]);

        assert!(parse(&bytes[..bytes.len() - 1]).unwrap().is_none());
        assert!(parse(&bytes[..5]).unwrap().is_none());
        assert!(parse(&bytes).unwrap().is_some());
    }

    #[test]
    fn two_messages_in_one_buffer() {
        let one = build(CALL, 1, &[(1, Field::Path("/")), (3, Field::Text("Um"))], "", &[]);
        let two = build(CALL, 2, &[(1, Field::Path("/")), (3, Field::Text("Dois"))], "", &[]);

        let mut both = one.clone();

        both.extend_from_slice(&two);

        let (first, used) = parse(&both).unwrap().unwrap();
        let (second, _) = parse(&both[used..]).unwrap().unwrap();

        assert_eq!((first.member.as_deref(), second.member.as_deref()), (Some("Um"), Some("Dois")));
    }

    // o corpo de BeginAuthentication: s s s a{ss} s a(sa{sv}), como o polkitd o monta
    fn begin_body() -> Vec<u8> {
        let mut out = Out::new();

        out.string("org.exemplo.acao");
        out.string("Autenticação é necessária");
        out.string("dialog-password");

        let details = out.begin_array(8);

        for (key, value) in [("program", "true"), ("polkit.caller-pid", "42")] {
            out.align(8);
            out.string(key);
            out.string(value);
        }

        out.end_array(details);

        out.string("cookie-xyz");

        let identities = out.begin_array(8);

        out.align(8);
        out.string("unix-user");

        let fields = out.begin_array(8);

        out.align(8);
        out.string("uid");
        out.signature("u");
        out.u32(1000);
        out.end_array(fields);

        out.end_array(identities);

        out.finish()
    }

    #[test]
    fn begin_authentication_body_is_read() {
        let bytes = build(CALL, 9, &[(1, Field::Path("/x")), (3, Field::Text("BeginAuthentication"))], "sssa{ss}sa(sa{sv})", &begin_body());

        let (message, _) = parse(&bytes).unwrap().unwrap();
        let values = message.values().expect("corpo lido");

        assert_eq!(values.len(), 6);
        assert_eq!(values[0].str(), Some("org.exemplo.acao"));
        assert_eq!(values[1].str(), Some("Autenticação é necessária"));
        assert_eq!(values[4].str(), Some("cookie-xyz"));

        let details = values[3].array().unwrap();

        assert_eq!(details.len(), 2);
        assert_eq!(details[0].fields().unwrap()[0].str(), Some("program"));

        let identity = values[5].array().unwrap()[0].fields().unwrap();

        assert_eq!(identity[0].str(), Some("unix-user"));
        assert_eq!(identity[1].array().unwrap()[0].fields().unwrap()[1].uint(), Some(1000));
    }

    #[test]
    fn empty_arrays_and_bad_bodies() {
        // a{ss} vazio, com o preenchimento até 8
        let mut out = Out::new();
        let array = out.begin_array(8);

        out.end_array(array);
        out.string("fim");

        let bytes = build(CALL, 1, &[(1, Field::Path("/")), (3, Field::Text("X"))], "a{ss}s", &out.finish());
        let (message, _) = parse(&bytes).unwrap().unwrap();

        assert_eq!(message.values().unwrap(), vec![Val::Array(Vec::new()), Val::Str(String::from("fim"))]);

        // uma assinatura que não bate com o corpo não vira valores
        let (mut broken, _) = parse(&bytes).unwrap().unwrap();

        broken.signature = String::from("ssssss");

        assert!(broken.values().is_none());
    }

    #[test]
    fn register_body_has_the_polkit_shape() {
        // ((sa{sv}) s s): o sujeito da sessão, o locale e o caminho do agente
        let mut out = Out::new();

        out.align(8);
        out.string("unix-session");

        let details = out.begin_array(8);

        out.align(8);
        out.string("session-id");
        out.signature("s");
        out.string("7");
        out.end_array(details);

        out.string("pt_BR.UTF-8");
        out.string("/org/freedesktop/PolicyKit1/AuthenticationAgent");

        let bytes = build(CALL, 3, &[(1, Field::Path("/x")), (3, Field::Text("RegisterAuthenticationAgent"))], "(sa{sv})ss", &out.finish());
        let (message, _) = parse(&bytes).unwrap().unwrap();
        let values = message.values().unwrap();

        assert_eq!(values[0].fields().unwrap()[0].str(), Some("unix-session"));

        let entry = values[0].fields().unwrap()[1].array().unwrap()[0].fields().unwrap();

        assert_eq!(entry[0].str(), Some("session-id"));
        assert_eq!(entry[1], Val::Variant(Box::new(Val::Str(String::from("7")))));
        assert_eq!(values[1].str(), Some("pt_BR.UTF-8"));
    }

    #[test]
    fn percent_decoding() {
        assert_eq!(percent_decode("/tmp/dbus%2dabc"), b"/tmp/dbus-abc");
        assert_eq!(percent_decode("sem"), b"sem");
        assert_eq!(percent_decode("100%"), b"100%");
    }

    // contra um daemon de verdade, quando há um (rode com `dbus-run-session -- cargo test`)
    #[test]
    fn talks_to_a_real_bus() {
        let Ok(address) = std::env::var("DBUS_SESSION_BUS_ADDRESS") else {
            return;
        };

        let (bus, mut inbox) = connect(&address).expect("conectou");

        let mut body = Out::new();

        body.string("org.freedesktop.DBus");

        let owner = inbox
            .call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetNameOwner", "s", &body.finish())
            .unwrap()
            .expect("o daemon tem dono");

        assert_eq!(owner.values().unwrap()[0].str(), Some("org.freedesktop.DBus"));

        // um nome que não existe volta como erro, não como travamento
        let mut missing = Out::new();

        missing.string("org.nao.Existe");

        let error = inbox
            .call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetNameOwner", "s", &missing.finish())
            .unwrap()
            .expect_err("sem dono");

        assert!(error.0.contains("NameHasNoOwner"), "{error:?}");

        bus.shutdown();
    }
}
