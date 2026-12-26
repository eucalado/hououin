// a rede pelo NetworkManager (`nmcli`): como está a conexão, as redes Wi-Fi à vista, entrar numa
// rede (pedindo a senha quando é nova), esquecer uma rede e ligar/desligar o rádio
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use amane::{Bus, Key, Service, Value};

// uma rede Wi-Fi à vista (várias antenas da mesma rede viram uma linha)
#[derive(Debug, Clone, PartialEq)]
pub struct AccessPoint {
    pub ssid: String,
    pub signal: u8,
    pub secured: bool,
    // a rede em que o computador está agora
    pub active: bool,
    // o NetworkManager já tem um perfil (com a senha) dela
    pub saved: bool,
}

// uma senha WPA tem de 8 a 63 caracteres
const PASSWORD_MIN: usize = 8;
const PASSWORD_MAX: usize = 63;

// o que a pessoa está digitando: só o texto fica aqui, a tela recebe apenas quantas letras são
static PASSWORD: Mutex<String> = Mutex::new(String::new());

// os nomes dos perfis Wi-Fi salvos; mudam raramente, então não se pergunta a cada leitura
static SAVED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static TICKS: AtomicU32 = AtomicU32::new(0);
// já se perguntou ao menos uma vez (uma lista vazia, num PC só de cabo, não é motivo para perguntar de novo)
static LOADED: AtomicBool = AtomicBool::new(false);
static ADDRESS: Mutex<String> = Mutex::new(String::new());
const SAVED_EVERY: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    None,
    Wifi,
    Wired,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    // o NetworkManager respondeu
    pub available: bool,
    pub wifi_enabled: bool,
    pub link: Link,
    // nome da rede (SSID) ou da conexão
    pub name: String,
    // 0 a 100, só no Wi-Fi
    pub signal: u8,
    // as redes à vista: a ativa primeiro, depois o sinal mais forte
    pub access_points: Vec<AccessPoint>,
    // entrando nesta rede agora
    pub joining: Option<String>,
    // a última tentativa que falhou: (rede, motivo)
    pub failure: Option<(String, String)>,
    // pedindo a senha desta rede, com quantas letras já digitadas
    pub asking: Option<(String, usize)>,
    // o computador tem adaptador Wi-Fi (sem ele, só a conexão do cabo faz sentido)
    pub has_wifi: bool,
    // o primeiro adaptador de cabo: (nome do dispositivo, conectado)
    pub wired: Option<(String, bool)>,
    // o endereço IPv4 da conexão do cabo, quando conectada
    pub address: String,
}

impl Network {
    fn empty() -> Self {
        Self {
            available: false,
            wifi_enabled: false,
            link: Link::None,
            name: String::new(),
            signal: 0,
            access_points: Vec::new(),
            joining: None,
            failure: None,
            asking: None,
            has_wifi: false,
            wired: None,
            address: String::new(),
        }
    }
}

impl Service for Network {
    fn new() -> Self {
        Self::empty()
    }

    fn interval() -> Duration {
        POLL
    }

    // o NetworkManager avisa quando algo muda: a leitura (que é o `nmcli`) só roda nesses momentos.
    // Sem o aviso (barramento fora do ar) volta a perguntar de 4 em 4 segundos.
    fn listen() {
        let (sender, events) = mpsc::channel();

        thread::spawn(move || watch(&sender));

        let mut last_weak: Option<Instant> = None;

        loop {
            let wait = if LIVE.load(Ordering::Relaxed) { SAFETY } else { POLL };

            match events.recv_timeout(wait) {
                Ok(Event::Weak) => {
                    // a força do sinal muda a cada poucos segundos: não vale uma leitura por aviso
                    if last_weak.is_some_and(|at| at.elapsed() < WEAK_EVERY) {
                        continue;
                    }

                    last_weak = Some(Instant::now());
                }

                // uma rajada (entrar numa rede manda vários avisos) vira uma leitura só
                Ok(Event::Strong) => {
                    let started = Instant::now();

                    while started.elapsed() < SETTLE_AT_MOST {
                        match events.recv_timeout(SETTLE) {
                            Ok(_) => {}
                            Err(RecvTimeoutError::Timeout) => break,
                            Err(RecvTimeoutError::Disconnected) => break,
                        }
                    }
                }

                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => thread::sleep(POLL),
            }

            // só roda num aviso, na pergunta de segurança ou sem o vigia: redesenhar a cada leitura é barato
            let _ = Self::write().update();
        }
    }

    fn update(&mut self) -> bool {
        let mut fresh = read(false);

        // o que a tela guarda entre uma leitura e outra não vem do NetworkManager
        fresh.joining = self.joining.clone();
        fresh.failure = self.failure.clone();
        fresh.asking = self.asking.clone();

        let changed = *self != fresh;

        // a conexão mudou (e não é a primeira leitura): avisa na pílula
        if self.available && fresh.available && (self.link != fresh.link || (fresh.link != Link::None && self.name != fresh.name)) {
            let (link, name) = (fresh.link, fresh.name.clone());

            // fora desta thread: o write da rede não pode esperar pelo estado da pílula
            thread::spawn(move || crate::state::osd(crate::state::Osd::Network(link, name)));
        }

        *self = fresh;

        changed
    }
}

// sem o aviso do NetworkManager, de quanto em quanto tempo se pergunta
const POLL: Duration = Duration::from_secs(4);
// com o aviso funcionando, a pergunta de segurança (caso algum aviso se perca)
const SAFETY: Duration = Duration::from_secs(30);
// avisos só de força do sinal valem uma leitura por este tempo
const WEAK_EVERY: Duration = Duration::from_secs(10);
// uma rajada de avisos espera este silêncio (e no máximo o outro prazo) antes da leitura
const SETTLE: Duration = Duration::from_millis(250);
const SETTLE_AT_MOST: Duration = Duration::from_secs(1);

// o vigia do barramento está ligado
static LIVE: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    // a conexão, o rádio ou a lista de redes mudou
    Strong,
    // só a força do sinal de uma antena
    Weak,
}

// o que um aviso `PropertiesChanged` mudou: só força de sinal (e o que nada mostra), ou algo que importa
fn classify(interface: &str, changed: &[&str]) -> Option<Event> {
    // nada do que a tela mostra: a taxa de bits e a última vez que a antena foi vista
    let shown: Vec<&&str> = changed.iter().filter(|name| !matches!(**name, "Bitrate" | "LastSeen")).collect();

    if shown.is_empty() {
        return None;
    }

    if interface == "org.freedesktop.NetworkManager.AccessPoint" && shown.iter().all(|name| ***name == *"Strength") {
        Some(Event::Weak)
    } else {
        Some(Event::Strong)
    }
}

// roda numa thread: manda os avisos do NetworkManager e, se o barramento cair, assina de novo
fn watch(sender: &mpsc::Sender<Event>) {
    loop {
        let signals = Bus::system().signals_from("org.freedesktop.NetworkManager", "org.freedesktop.DBus.Properties", "PropertiesChanged");

        LIVE.store(true, Ordering::Relaxed);

        for signal in signals {
            let [interface, Value::Map(changed), ..] = signal.arguments() else {
                continue;
            };

            let names: Vec<&str> = changed.keys().map(String::as_str).collect();

            if let Some(event) = classify(interface.text(), &names)
                && sender.send(event).is_err()
            {
                return;
            }
        }

        LIVE.store(false, Ordering::Relaxed);
        thread::sleep(Duration::from_secs(5));
    }
}

fn nmcli(arguments: &[&str]) -> Option<String> {
    // o NetworkManager parado ou lento não pode travar as leituras seguintes
    let output = crate::resilient::output(
        Command::new("nmcli")
            .args(arguments)
            // a saída tem que estar em inglês e sem acento para o programa entender
            .env("LC_ALL", "C"),
        Duration::from_secs(5),
    )?;

    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).to_string())
}

fn read(force_saved: bool) -> Network {
    let Some(radio) = nmcli(&["radio", "wifi"]) else {
        return Network::empty();
    };

    let mut network = Network {
        available: true,
        wifi_enabled: radio.trim() == "enabled",
        ..Network::empty()
    };

    // um passo lento (perfis salvos, endereço) só de tempos em tempos
    let slow = slow_step(force_saved);

    // linhas "DISPOSITIVO:TIPO:ESTADO:CONEXÃO" (o ':' dentro de um nome vem com barra)
    let devices = nmcli(&["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"]).unwrap_or_default();

    let mut wifi_link: Option<String> = None;
    let mut wired_link: Option<String> = None;

    for line in devices.lines() {
        let fields = split(line);

        let [device, kind, state, connection] = fields.as_slice() else {
            continue;
        };

        let connected = state == "connected";

        match kind.as_str() {
            "wifi" => {
                network.has_wifi = true;

                if connected && wifi_link.is_none() {
                    wifi_link = Some(connection.clone());
                }
            }
            "ethernet" => {
                // o cabo ligado vale mais que um adaptador parado
                if network.wired.as_ref().is_none_or(|(_, up)| !up && connected) {
                    network.wired = Some((device.clone(), connected));
                }

                if connected && wired_link.is_none() {
                    wired_link = Some(connection.clone());
                }
            }
            _ => {}
        }
    }

    // o Wi-Fi vale mais que o cabo na hora de mostrar
    if let Some(name) = wifi_link {
        network.link = Link::Wifi;
        network.name = name;
    } else if let Some(name) = wired_link {
        network.link = Link::Wired;
        network.name = name;
    }

    // sem adaptador, o rádio não é de ninguém
    if !network.has_wifi {
        network.wifi_enabled = false;
    }

    network.address = match &network.wired {
        Some((device, true)) if network.link == Link::Wired => address_of(device, slow),
        _ => {
            crate::resilient::lock(&ADDRESS).clear();

            String::new()
        }
    };

    if network.has_wifi && network.wifi_enabled {
        let list = nmcli(&["-t", "-f", "ACTIVE,SSID,SIGNAL,SECURITY", "device", "wifi", "list"]).unwrap_or_default();

        network.access_points = parse_list(&list);

        let saved = saved_names(slow);

        for point in &mut network.access_points {
            point.saved = saved.contains(&point.ssid);
        }

        if network.link == Link::Wifi {
            network.signal = network.access_points.iter().find(|point| point.active).map_or(0, |point| point.signal);
        }
    }

    network
}

// linhas "ATIVA:SSID:SINAL:SEGURANÇA": uma rede com várias antenas vira uma só linha
fn parse_list(text: &str) -> Vec<AccessPoint> {
    let mut points: Vec<AccessPoint> = Vec::new();

    for line in text.lines() {
        let fields = split(line);

        let [active, ssid, signal, security] = fields.as_slice() else {
            continue;
        };

        // uma rede escondida não tem nome para mostrar nem para entrar
        if ssid.is_empty() {
            continue;
        }

        let signal: u8 = signal.trim().parse().unwrap_or(0);
        let secured = !security.is_empty() && security != "--";
        let active = active == "yes";

        match points.iter_mut().find(|point| point.ssid == *ssid) {
            Some(same) => {
                same.signal = same.signal.max(signal);
                same.secured |= secured;
                same.active |= active;
            }
            None => points.push(AccessPoint { ssid: ssid.clone(), signal, secured, active, saved: false }),
        }
    }

    // a rede ativa primeiro, depois a de sinal mais forte
    points.sort_by(|a, b| b.active.cmp(&a.active).then(b.signal.cmp(&a.signal)).then(a.ssid.cmp(&b.ssid)));

    points
}

// de tempos em tempos (e na primeira vez, ou quando se força) o que muda pouco é perguntado de novo
fn slow_step(force: bool) -> bool {
    let tick = TICKS.fetch_add(1, Ordering::Relaxed);
    let first = !LOADED.swap(true, Ordering::Relaxed);

    force || first || tick.is_multiple_of(SAVED_EVERY)
}

// os perfis Wi-Fi que o NetworkManager guarda (o nome do perfil criado pelo nmcli é o da rede)
fn saved_names(slow: bool) -> Vec<String> {
    let mut saved = crate::resilient::lock(&SAVED);

    if slow {
        let list = nmcli(&["-t", "-f", "NAME,TYPE", "connection", "show"]).unwrap_or_default();

        *saved = list
            .lines()
            .filter_map(|line| match split(line).as_slice() {
                [name, kind] if kind == "802-11-wireless" => Some(name.clone()),
                _ => None,
            })
            .collect();
    }

    saved.clone()
}

// o IPv4 do dispositivo, sem a máscara; some do cache quando o cabo sai
fn address_of(device: &str, slow: bool) -> String {
    let mut cached = crate::resilient::lock(&ADDRESS);

    if slow || cached.is_empty() {
        let text = nmcli(&["-g", "IP4.ADDRESS", "device", "show", device]).unwrap_or_default();

        *cached = text.lines().next().map(|line| line.split('/').next().unwrap_or("").trim().to_string()).unwrap_or_default();
    }

    cached.clone()
}

// separa nos ':' sem cortar os que vêm escapados como "\:"
fn split(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut escaped = false;

    for character in line.chars() {
        match (escaped, character) {
            (true, _) => {
                fields.last_mut().expect("sempre há um campo").push(character);
                escaped = false;
            }
            (false, '\\') => escaped = true,
            (false, ':') => fields.push(String::new()),
            (false, _) => fields.last_mut().expect("sempre há um campo").push(character),
        }
    }

    fields
}

// ---------- entrar, sair, esquecer ----------

pub fn asking() -> bool {
    Network::read().asking.is_some()
}

// desiste da senha que estava sendo digitada
pub fn cancel_ask() {
    if !asking() {
        return;
    }

    crate::resilient::lock(&PASSWORD).clear();

    let mut network = Network::write();

    network.asking = None;
    network.failure = None;
}

// clicar numa rede: a ativa desconecta; uma salva ou aberta entra direto; uma nova com senha pergunta
pub fn choose(ssid: &str) {
    let network = Network::read();

    if network.joining.is_some() {
        return;
    }

    let Some(point) = network.access_points.iter().find(|point| point.ssid == ssid).cloned() else {
        return;
    };

    let connection = network.name.clone();

    drop(network);

    if point.active {
        disconnect(connection);
    } else if point.saved || !point.secured {
        join(point.ssid, None, point.saved);
    } else {
        crate::resilient::lock(&PASSWORD).clear();

        let mut network = Network::write();

        network.asking = Some((point.ssid, 0));
        network.failure = None;
    }
}

// as teclas enquanto a senha é digitada: Enter confirma, Esc desiste
pub fn key(key: Key) {
    match key {
        Key::Escape => cancel_ask(),
        Key::Enter => submit(),
        Key::Backspace => edit(|password| {
            password.pop();
        }),
        Key::Space => edit(|password| {
            if password.chars().count() < PASSWORD_MAX {
                password.push(' ');
            }
        }),
        Key::Character(letter) if !letter.is_control() => edit(|password| {
            if password.chars().count() < PASSWORD_MAX {
                password.push(letter);
            }
        }),
        _ => {}
    }
}

fn edit(change: impl FnOnce(&mut String)) {
    let typed = {
        let mut password = crate::resilient::lock(&PASSWORD);

        change(&mut password);

        password.chars().count()
    };

    let mut network = Network::write();

    if let Some(ask) = network.asking.as_mut() {
        ask.1 = typed;
    }

    network.failure = None;
}

fn submit() {
    let Some(ssid) = Network::read().asking.as_ref().map(|ask| ask.0.clone()) else {
        return;
    };

    let password = std::mem::take(&mut *crate::resilient::lock(&PASSWORD));

    if password.chars().count() < PASSWORD_MIN {
        // a senha fica onde estava para a pessoa completar
        *crate::resilient::lock(&PASSWORD) = password;

        Network::write().failure = Some((ssid, String::from("mínimo de 8 caracteres")));

        return;
    }

    join(ssid, Some(password), false);
}

// entra na rede em segundo plano; `saved`: já havia um perfil dela antes desta tentativa
fn join(ssid: String, password: Option<String>, saved: bool) {
    // um nome que começa com '-' seria lido pelo nmcli como opção
    if ssid.starts_with('-') {
        let mut network = Network::write();

        network.asking = None;
        network.failure = Some((ssid, String::from("nome de rede não suportado")));

        return;
    }

    {
        let mut network = Network::write();

        network.joining = Some(ssid.clone());
        network.failure = None;
        network.asking = None;
    }

    thread::spawn(move || {
        let result = connect(&ssid, password.as_deref());

        // uma rede nova que falhou não pode ficar salva com a senha errada
        if result.is_err() && !saved {
            let _ = nmcli(&["connection", "delete", "id", &ssid]);
        }

        {
            let mut network = Network::write();

            network.joining = None;
            network.failure = result.err().map(|text| (ssid.clone(), text));
        }

        refresh();
    });
}

// a senha vai pela entrada do nmcli (`--ask`), nunca pela linha de comando, que qualquer
// programa do sistema consegue ler em /proc
fn connect(ssid: &str, password: Option<&str>) -> Result<(), String> {
    let mut command = Command::new("nmcli");

    command.env("LC_ALL", "C");

    if password.is_some() {
        command.arg("--ask");
    }

    command.args(["device", "wifi", "connect", ssid]);

    let input = password.map(|password| format!("{password}\n"));

    let Some(output) = crate::resilient::run(&mut command, input.as_deref().map(str::as_bytes), Duration::from_secs(45)) else {
        return Err(String::from("tempo esgotado"));
    };

    if output.status.success() {
        return Ok(());
    }

    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));

    Err(describe(&text).to_string())
}

// o motivo, em poucas palavras, a partir do que o nmcli escreveu
fn describe(text: &str) -> &'static str {
    let text = text.to_lowercase();

    if text.contains("secrets were required") || text.contains("password") || text.contains("802.1x") {
        "senha incorreta"
    } else if text.contains("no network with ssid") {
        "rede fora de alcance"
    } else if text.contains("timeout") || text.contains("timed out") {
        "tempo esgotado"
    } else {
        "não foi possível conectar"
    }
}

fn disconnect(connection: String) {
    thread::spawn(move || {
        if !connection.is_empty() {
            let _ = nmcli(&["connection", "down", "id", &connection]);
        }

        refresh();
    });
}

// desconecta ou reconecta o cabo (num computador sem Wi-Fi é o único botão da área de rede)
pub fn toggle_wired() {
    let Some((device, connected)) = Network::read().wired.clone() else {
        return;
    };

    thread::spawn(move || {
        let _ = nmcli(&["device", if connected { "disconnect" } else { "connect" }, &device]);

        // o NetworkManager leva um instante para assentar o novo estado
        thread::sleep(Duration::from_secs(2));

        refresh();
    });
}

// apaga o perfil salvo (e a senha dele)
pub fn forget(ssid: &str) {
    let ssid = ssid.to_string();

    thread::spawn(move || {
        let _ = nmcli(&["connection", "delete", "id", &ssid]);

        refresh();
    });
}

// procura redes novas; o resultado aparece alguns segundos depois
pub fn scan() {
    if !Network::read().has_wifi {
        return;
    }

    thread::spawn(|| {
        let _ = nmcli(&["device", "wifi", "rescan"]);

        thread::sleep(Duration::from_secs(3));

        refresh();
    });
}

// lê tudo de novo agora, sem esperar o próximo ciclo (chamado fora da thread da tela)
fn refresh() {
    let mut fresh = read(true);

    let mut network = Network::write();

    fresh.joining = network.joining.clone();
    fresh.failure = network.failure.clone();
    fresh.asking = network.asking.clone();

    *network = fresh;
}

// liga ou desliga o rádio do Wi-Fi
pub fn toggle_wifi() {
    // sem adaptador Wi-Fi não há rádio para ligar
    if !Network::read().has_wifi {
        return;
    }

    let enable = !Network::read().wifi_enabled;

    // a tela já mostra o novo estado; a próxima leitura confirma
    Network::write().wifi_enabled = enable;

    thread::spawn(move || {
        let _ = Command::new("nmcli")
            .args(["radio", "wifi", if enable { "on" } else { "off" }])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_screen_shows_wakes_a_read() {
        let access_point = "org.freedesktop.NetworkManager.AccessPoint";
        let device = "org.freedesktop.NetworkManager.Device";

        // taxa de bits e "visto por último" chegam a toda hora e nada mostra
        assert_eq!(classify(access_point, &["Bitrate", "LastSeen"]), None);
        // só a força do sinal: vale, mas sem pressa
        assert_eq!(classify(access_point, &["Strength", "LastSeen"]), Some(Event::Weak));
        // qualquer outra coisa junto com a força é mudança de verdade
        assert_eq!(classify(access_point, &["Strength", "Flags"]), Some(Event::Strong));
        assert_eq!(classify(device, &["State"]), Some(Event::Strong));
        // "Strength" em outra interface não é a antena
        assert_eq!(classify(device, &["Strength"]), Some(Event::Strong));
    }

    use super::{describe, parse_list, split};

    #[test]
    fn splits_on_unescaped_colons() {
        assert_eq!(split("wifi:connected:Casa"), ["wifi", "connected", "Casa"]);
        assert_eq!(split(r"wifi:connected:Rede\:5G"), ["wifi", "connected", "Rede:5G"]);
    }

    #[test]
    fn merges_antennas_and_orders_the_list() {
        let text = "no:Casa:40:WPA2\nyes:Casa:72:WPA2\nno:Cafe:90:--\nno::55:WPA2\nno:Rede\\:5G:30:WPA3\n";

        let points = parse_list(text);
        let names: Vec<&str> = points.iter().map(|point| point.ssid.as_str()).collect();

        // a ativa primeiro; o nome escondido some; o ':' escapado fica no nome
        assert_eq!(names, ["Casa", "Cafe", "Rede:5G"]);

        assert!(points[0].active && points[0].secured);
        assert_eq!(points[0].signal, 72);
        assert!(!points[1].secured);
    }

    #[test]
    fn explains_why_a_join_failed() {
        assert_eq!(describe("Error: Connection activation failed: (7) Secrets were required, but not provided."), "senha incorreta");
        assert_eq!(describe("Error: No network with SSID 'X' found."), "rede fora de alcance");
        assert_eq!(describe("Error: Timeout expired (90 seconds)"), "tempo esgotado");
        assert_eq!(describe("qualquer outra coisa"), "não foi possível conectar");
    }
}
