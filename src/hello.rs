// o guia de boas-vindas: uma janela comum (que se move, flutua ou vai para o tiling como qualquer outra),
// aberta sozinha na primeira vez. Cada verificação do sistema tem a sua página, com o que fazer quando
// falta algo (e o comando pronto para copiar). Só o agente polkit tem um interruptor aqui; o resto o guia
// apenas mostra. Pode ser reaberto em Ajustes > Sobre ou com `amane ipc call hello`.
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use amane::{Key, Service};

use crate::deps;
use crate::polkit::AgentState;
use crate::settings::{self, Settings};
use crate::sysbus::{self, Out};

// o nome da janela para o amane
pub const WINDOW: &str = "hello";

// quanto esperar na partida, para o resto do shell já ter subido (o agente polkit, o servidor de notificações)
const DELAY: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Welcome,
    Compositor,
    Notifications,
    Polkit,
    Programs,
    Services,
    Keys,
    Done,
}

impl Step {
    pub const ALL: [Step; 8] = [Step::Welcome, Step::Compositor, Step::Notifications, Step::Polkit, Step::Programs, Step::Services, Step::Keys, Step::Done];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }

    fn at(index: usize) -> Step {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    // a posição da verificação desta página em `evaluate`
    pub fn check(self) -> Option<usize> {
        match self {
            Step::Compositor => Some(0),
            Step::Notifications => Some(1),
            Step::Polkit => Some(2),
            Step::Programs => Some(3),
            Step::Services => Some(4),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub title: &'static str,
    pub detail: String,
    pub level: Level,
    // um comando para a pessoa copiar e rodar, quando há um
    pub command: Option<String>,
}

#[derive(Default)]
pub struct Hello {
    pub step: Step,
    pub checks: Vec<Check>,
    // o que a última verificação achou, para as páginas listarem o que tem e o que falta
    pub facts: Option<Facts>,
    pub scanning: bool,
    // o que aconteceu com o arquivo de atalhos
    pub keys_note: Option<String>,
    // quanto a página foi rolada para baixo, para janelas baixas ou estreitas
    pub scroll: f32,
}

impl Service for Hello {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {}
}

// ---------- abrir, fechar, andar ----------

// na partida: se a pessoa nunca viu o guia, ele abre depois de uns segundos
pub fn start() {
    if Settings::read().flag("hello_done") {
        return;
    }

    thread::spawn(|| {
        thread::sleep(DELAY);

        if !Settings::read().flag("hello_done") {
            open();
            // é uma janela que a pessoa pode fechar pelo botão dela: abrir uma vez já conta como visto
            settings::set("hello_done", true);
        }
    });
}

// abrir de novo com a janela já aberta não faz nada; a verificação é refeita
pub fn open() {
    {
        let mut hello = Hello::write();

        hello.step = Step::Welcome;
        hello.keys_note = None;
        hello.scroll = 0.0;
    }

    amane::open_window(WINDOW, crate::views::hello_window);

    rescan();
}

pub fn close() {
    amane::close_window(WINDOW);
}

pub fn go(step: Step) {
    let mut hello = Hello::write();

    hello.step = step;
    hello.scroll = 0.0;
}

pub fn next() {
    let step = Hello::read().step;

    if step == Step::Done {
        close();
    } else {
        go(Step::at(step.index() + 1));
    }
}

pub fn back() {
    let step = Hello::read().step;

    go(Step::at(step.index().saturating_sub(1)));
}

// a roda do mouse: `max` é até onde a página desta janela pode rolar
pub fn scroll(delta: f32, max: f32) {
    let mut hello = Hello::write();

    hello.scroll = (hello.scroll + delta).clamp(0.0, max.max(0.0));
}

pub fn key(key: Key) {
    match key {
        Key::Escape => close(),
        Key::Right | Key::Enter => next(),
        Key::Left => back(),
        _ => {}
    }
}

// amane ipc call hello
pub fn ipc(_: &[String]) -> String {
    open();

    String::from("aberto")
}

// liga ou desliga o agente polkit daqui mesmo (ele vem desligado); a verificação é refeita quando ele tiver subido
pub fn toggle_polkit() {
    let on = Settings::read().flag("polkit_agent");

    settings::set("polkit_agent", !on);
    crate::polkit::sync();

    thread::spawn(|| {
        thread::sleep(Duration::from_millis(1500));
        rescan();
    });
}

pub fn set_language(choice: &str) {
    settings::set("language", choice);
    crate::lang::sync();
}

// ---------- verificação ----------

// a verificação roda numa thread: falar com o barramento pode demorar e a tela não pode esperar
pub fn rescan() {
    {
        let mut hello = Hello::write();

        if hello.scanning {
            return;
        }

        hello.scanning = true;
    }

    thread::spawn(|| {
        let facts = gather();
        let checks = evaluate(&facts);

        let mut hello = Hello::write();

        hello.checks = checks;
        hello.facts = Some(facts);
        hello.scanning = false;
    });
}

#[derive(Debug, Clone, PartialEq)]
pub enum Owner {
    // este processo
    Us,
    // outro programa, com o nome do processo
    Other(String),
    Nobody,
    Unknown,
}

// o que foi achado no sistema; separado de `evaluate` para ela ser testável sem sistema nenhum
#[derive(Debug, Clone)]
pub struct Facts {
    pub notifications: Owner,
    pub polkit: AgentState,
    pub umbriel: bool,
    // (programa, para que serve) dos que faltam
    pub missing_programs: Vec<(&'static str, &'static str)>,
    // (serviço, o que deixa de funcionar) dos que faltam
    pub missing_services: Vec<(&'static str, &'static str)>,
}

// programa e para que o hououin o usa
pub const PROGRAMS: [(&str, &str); 6] = [
    ("curl", "clima"),
    ("grim", "captura de tela"),
    ("slurp", "captura de uma região"),
    ("wl-copy", "área de transferência"),
    ("pactl", "volume e microfone"),
    ("pkill", "reiniciar programas"),
];

// serviço, para que o hououin o usa
pub const SERVICES: [(&str, &str); 4] = [("NetworkManager", "rede"), ("BlueZ", "bluetooth"), ("UPower", "bateria"), ("PipeWire", "som")];

// o pacote do Arch que traz cada programa de apoio
fn package(program: &str) -> &'static str {
    match program {
        "curl" => "curl",
        "grim" => "grim",
        "slurp" => "slurp",
        "wl-copy" => "wl-clipboard",
        "pactl" => "libpulse",
        "pkill" => "procps-ng",
        _ => "",
    }
}

// o comando do Arch para instalar os programas de apoio que faltam
pub fn programs_command(missing: &[(&'static str, &'static str)]) -> Option<String> {
    let packages: Vec<&str> = missing.iter().map(|(program, _)| package(program)).filter(|name| !name.is_empty()).collect();

    if packages.is_empty() { None } else { Some(format!("sudo pacman -S {}", packages.join(" "))) }
}

// os comandos do Arch para instalar e ligar os serviços que faltam (o PipeWire é do usuário, o resto do sistema)
pub fn services_commands(missing: &[(&'static str, &'static str)]) -> Vec<String> {
    let mut system: Vec<&str> = Vec::new();
    let mut units: Vec<&str> = Vec::new();
    let mut commands = Vec::new();

    for (service, _) in missing {
        match *service {
            "NetworkManager" => {
                system.push("networkmanager");
                units.push("NetworkManager");
            }
            "BlueZ" => {
                system.push("bluez");
                system.push("bluez-utils");
                units.push("bluetooth");
            }
            "UPower" => {
                system.push("upower");
                units.push("upower");
            }
            _ => {}
        }
    }

    if missing.iter().any(|(service, _)| *service == "PipeWire") {
        system.extend(["pipewire", "pipewire-pulse", "wireplumber"]);
    }

    if !system.is_empty() {
        commands.push(format!("sudo pacman -S {}", system.join(" ")));
    }

    if !units.is_empty() {
        commands.push(format!("sudo systemctl enable --now {}", units.join(" ")));
    }

    if missing.iter().any(|(service, _)| *service == "PipeWire") {
        commands.push(String::from("systemctl --user enable --now pipewire pipewire-pulse wireplumber"));
    }

    commands
}

// instalar o Umbriel: pelo repositório do Arch, pela versão de desenvolvimento (AUR) ou compilando do git
pub const UMBRIEL_ARCH: &str = "sudo pacman -S umbriel";
pub const UMBRIEL_AUR: &str = "yay -S umbriel-git";
pub const UMBRIEL_GIT: [&str; 5] = [
    "git clone https://github.com/noctalia-dev/umbriel.git",
    "cd umbriel",
    "just configure release /usr/local",
    "just release",
    "sudo meson install -C build-release --no-rebuild",
];

pub fn evaluate(facts: &Facts) -> Vec<Check> {
    use crate::lang::tr;

    let mut checks = Vec::new();

    checks.push(if facts.umbriel {
        Check { title: "Compositor", detail: tr("Umbriel encontrado; os workspaces aparecem na pílula.").into_owned(), level: Level::Ok, command: None }
    } else {
        Check {
            title: "Compositor",
            detail: tr("Não achei o Umbriel: em outro compositor os workspaces ficam vazios e sair da sessão não funciona.").into_owned(),
            level: Level::Warn,
            command: None,
        }
    });

    checks.push(match &facts.notifications {
        Owner::Us => Check { title: "Notificações", detail: tr("O hououin recebe as notificações.").into_owned(), level: Level::Ok, command: None },
        Owner::Other(name) => Check {
            title: "Notificações",
            detail: format!("{} {name}. {}", tr("Outro programa recebe as notificações:"), tr("Feche-o para elas aparecerem no hououin.")),
            level: Level::Warn,
            command: Some(format!("pkill {name}")),
        },
        Owner::Nobody => Check {
            title: "Notificações",
            detail: tr("Ninguém recebe notificações agora; veja o log do hououin.").into_owned(),
            level: Level::Warn,
            command: None,
        },
        Owner::Unknown => Check {
            title: "Notificações",
            detail: tr("Não deu para verificar quem recebe as notificações.").into_owned(),
            level: Level::Warn,
            command: None,
        },
    });

    checks.push(match &facts.polkit {
        AgentState::Active => Check {
            title: "Agente de senha (polkit)",
            detail: tr("O hououin pede a senha de administrador quando um programa precisa.").into_owned(),
            level: Level::Ok,
            command: None,
        },
        AgentState::Conflict => Check {
            title: "Agente de senha (polkit)",
            detail: tr("Outro agente já está ativo nesta sessão (o do Noctalia ou o polkit-gnome, por exemplo).").into_owned(),
            level: Level::Warn,
            command: None,
        },
        AgentState::Failed(why) => Check {
            title: "Agente de senha (polkit)",
            detail: format!("{} {why}", tr("Não deu para registrar o agente:")),
            level: Level::Warn,
            command: None,
        },
        AgentState::Off | AgentState::Starting => Check {
            title: "Agente de senha (polkit)",
            detail: tr("O agente do hououin está desligado; sem nenhum agente, programas que pedem senha de administrador falham.").into_owned(),
            level: Level::Warn,
            command: None,
        },
    });

    checks.push(if facts.missing_programs.is_empty() {
        Check { title: "Programas de apoio", detail: tr("Todos os programas opcionais estão instalados.").into_owned(), level: Level::Ok, command: None }
    } else {
        let list: Vec<String> = facts.missing_programs.iter().map(|(program, use_)| format!("{program} ({})", tr(use_))).collect();

        Check {
            title: "Programas de apoio",
            detail: format!("{} {}", tr("Faltam:"), list.join(", ")),
            level: Level::Warn,
            command: None,
        }
    });

    checks.push(if facts.missing_services.is_empty() {
        Check { title: "Serviços do sistema", detail: tr("Rede, bluetooth, bateria e som estão no ar.").into_owned(), level: Level::Ok, command: None }
    } else {
        let list: Vec<String> = facts.missing_services.iter().map(|(service, use_)| format!("{service} ({})", tr(use_))).collect();

        Check {
            title: "Serviços do sistema",
            detail: format!("{} {}", tr("Não achei:"), list.join(", ")),
            level: Level::Warn,
            command: None,
        }
    });

    checks
}

fn gather() -> Facts {
    let missing_programs = PROGRAMS.iter().filter(|(program, _)| !deps::has(program)).copied().collect();

    Facts {
        notifications: notification_owner(),
        polkit: crate::polkit::Polkit::read().state.clone(),
        umbriel: crate::umbriel::reachable(),
        missing_programs,
        missing_services: missing_services(),
    }
}

fn session_address() -> Option<String> {
    std::env::var("DBUS_SESSION_BUS_ADDRESS").ok().or_else(|| {
        let runtime = std::env::var("XDG_RUNTIME_DIR").ok()?;

        Some(format!("unix:path={runtime}/bus"))
    })
}

fn bus_call(inbox: &mut sysbus::Inbox, member: &str, name: &str) -> Option<Vec<sysbus::Val>> {
    let mut body = Out::new();

    body.string(name);

    inbox.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", member, "s", &body.finish()).ok()?.ok()?.values()
}

// quem é dono de org.freedesktop.Notifications: o processo é achado pelo pid que o barramento informa
fn notification_owner() -> Owner {
    let Some(address) = session_address() else {
        return Owner::Unknown;
    };

    let Ok((_bus, mut inbox)) = sysbus::connect(&address) else {
        return Owner::Unknown;
    };

    let Some(owner) = bus_call(&mut inbox, "GetNameOwner", "org.freedesktop.Notifications") else {
        return Owner::Nobody;
    };

    let Some(unique) = owner.first().and_then(|value| value.str()).map(str::to_string) else {
        return Owner::Unknown;
    };

    let Some(pid) = bus_call(&mut inbox, "GetConnectionUnixProcessID", &unique).and_then(|values| values.first().and_then(sysbus::Val::uint)) else {
        return Owner::Unknown;
    };

    if pid == u64::from(std::process::id()) {
        return Owner::Us;
    }

    let name = fs::read_to_string(format!("/proc/{pid}/comm")).map(|name| name.trim().to_string()).unwrap_or_default();

    // o nome vai para um comando que a pessoa copia: só letras, números e poucos sinais
    if !name.is_empty() && name.chars().all(|letter| letter.is_ascii_alphanumeric() || "-_.".contains(letter)) { Owner::Other(name) } else { Owner::Unknown }
}

fn missing_services() -> Vec<(&'static str, &'static str)> {
    let mut missing = Vec::new();

    if let Ok((_bus, mut inbox)) = sysbus::system() {
        for (name, label, use_) in [
            ("org.freedesktop.NetworkManager", "NetworkManager", "rede"),
            ("org.bluez", "BlueZ", "bluetooth"),
            ("org.freedesktop.UPower", "UPower", "bateria"),
        ] {
            let present = bus_call(&mut inbox, "NameHasOwner", name).is_some_and(|values| matches!(values.first(), Some(sysbus::Val::Bool(true))));

            if !present {
                missing.push((label, use_));
            }
        }
    }

    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();

    if !(Path::new(&format!("{runtime}/pipewire-0")).exists() || Path::new(&format!("{runtime}/pulse/native")).exists()) {
        missing.push(("PipeWire", "som"));
    }

    missing
}

pub fn summary(checks: &[Check]) -> (usize, usize) {
    let ok = checks.iter().filter(|check| check.level == Level::Ok).count();

    (ok, checks.len() - ok)
}

// ---------- atalhos ----------

// (atalho, argumentos do `amane ipc call`, para que serve)
pub const KEYS: [(&str, &str, &str); 14] = [
    ("Mod+Space", "toggle-launcher", "abrir o launcher"),
    ("Mod+Tab", "panel", "visão geral"),
    ("Mod+C", "control", "central de controle"),
    ("Mod+S", "settings", "ajustes"),
    ("Mod+M", "media", "menu de música"),
    ("Mod+Shift+C", "calendar", "calendário e clima"),
    ("Mod+Shift+E", "session", "menu de sessão"),
    ("Mod+Shift+S", "screenshot", "captura de tela"),
    ("XF86AudioPlay", "media play-pause", "tocar ou pausar"),
    ("XF86AudioNext", "media next", "próxima faixa"),
    ("XF86AudioPrev", "media previous", "faixa anterior"),
    ("XF86AudioRaiseVolume", "volume up", "volume +"),
    ("XF86AudioLowerVolume", "volume down", "volume -"),
    ("XF86AudioMute", "volume mute", "silenciar"),
];

// o arquivo para incluir na configuração do Umbriel: só `[keybinds]`, com as sugestões
pub fn keybinds_toml(include: &str) -> String {
    let mut text = String::from("# Atalhos sugeridos pelo hououin para o Umbriel. Mude à vontade: o hououin não mexe no seu config.toml.\n");

    text.push_str("# Para usar, acrescente ao seu config.toml:\n#\n#   [include.optional]\n");
    text.push_str(&format!("#   files = [\"{include}\"]\n\n[keybinds]\n"));

    for (chord, command, _) in KEYS {
        text.push_str(&format!("\"{chord}\" = \"spawn amane ipc call {command}\"\n"));
    }

    text
}

fn keybinds_path() -> Option<std::path::PathBuf> {
    Some(crate::paths::config()?.join("keybinds-umbriel.toml"))
}

// o caminho como o Umbriel o lê no include: com ~ no lugar da pasta pessoal
pub fn include_path() -> String {
    keybinds_path().map_or_else(String::new, |path| crate::wallpaper::short(&path))
}

pub fn write_keybinds() {
    use crate::lang::tr;

    let note = match keybinds_path() {
        Some(path) => {
            let _ = fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));

            match crate::atomic::write(&path, &keybinds_toml(&include_path())) {
                Ok(()) => format!("{} {}", tr("Arquivo gerado:"), include_path()),
                Err(error) => format!("{} {error}", tr("Não deu para gravar o arquivo:")),
            }
        }
        None => tr("Sem pasta de configuração (HOME não definido).").into_owned(),
    };

    Hello::write().keys_note = Some(note);
}

// a linha que vai no config.toml do Umbriel
pub fn include_line() -> String {
    format!("files = [\"{}\"]", include_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet() -> Facts {
        Facts {
            notifications: Owner::Us,
            polkit: AgentState::Active,
            umbriel: true,
            missing_programs: Vec::new(),
            missing_services: Vec::new(),
        }
    }

    #[test]
    fn a_clean_system_has_nothing_to_warn_about() {
        let checks = evaluate(&quiet());

        assert_eq!(checks.len(), 5);
        assert!(checks.iter().all(|check| check.level == Level::Ok));
        assert_eq!(summary(&checks), (5, 0));
    }

    #[test]
    fn another_notification_server_is_named_with_a_command_to_stop_it() {
        let checks = evaluate(&Facts { notifications: Owner::Other(String::from("mako")), ..quiet() });
        let notifications = checks.iter().find(|check| check.title == "Notificações").unwrap();

        assert_eq!(notifications.level, Level::Warn);
        assert!(notifications.detail.contains("mako"));
        assert_eq!(notifications.command.as_deref(), Some("pkill mako"));
    }

    #[test]
    fn each_problem_shows_up_on_its_own_line() {
        let checks = evaluate(&Facts {
            notifications: Owner::Nobody,
            polkit: AgentState::Conflict,
            umbriel: false,
            missing_programs: vec![("grim", "captura de tela")],
            missing_services: vec![("BlueZ", "bluetooth")],
        });

        assert_eq!(summary(&checks), (0, 5));
        assert!(checks.iter().any(|check| check.detail.contains("grim")));
        assert!(checks.iter().any(|check| check.detail.contains("BlueZ")));
    }

    #[test]
    fn the_keybinds_file_is_valid_toml_shaped_and_has_no_repeats() {
        let text = keybinds_toml("~/.config/hououin/keybinds-umbriel.toml");

        assert!(text.contains("[keybinds]\n"));
        assert!(text.contains("files = [\"~/.config/hououin/keybinds-umbriel.toml\"]"));

        let lines: Vec<&str> = text.lines().filter(|line| line.starts_with('"')).collect();

        assert_eq!(lines.len(), KEYS.len());

        for line in &lines {
            let (chord, command) = line.split_once(" = ").unwrap();

            assert!(chord.starts_with('"') && chord.ends_with('"'));
            assert!(command.starts_with("\"spawn amane ipc call ") && command.ends_with('"'));
        }

        let mut chords: Vec<&str> = KEYS.iter().map(|(chord, _, _)| *chord).collect();

        chords.sort_unstable();
        chords.dedup();

        assert_eq!(chords.len(), KEYS.len());
    }

    #[test]
    fn every_suggested_command_is_a_real_ipc_call() {
        let main = include_str!("main.rs");

        for (_, command, _) in KEYS {
            let name = command.split(' ').next().unwrap();

            assert!(main.contains(&format!(".ipc(\"{name}\"")), "{name} não está registrado em main.rs");
        }
    }

    #[test]
    fn steps_walk_forward_and_stop_at_the_ends() {
        assert_eq!(Step::at(0), Step::Welcome);
        assert_eq!(Step::at(99), Step::Done);
        assert_eq!(Step::Keys.index(), 6);
        // cada verificação tem uma página, e só ela
        let pages: Vec<usize> = Step::ALL.iter().filter_map(|step| step.check()).collect();

        assert_eq!(pages, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn the_install_commands_name_the_arch_packages() {
        assert_eq!(programs_command(&[]), None);
        assert_eq!(programs_command(&[("wl-copy", "área de transferência"), ("pactl", "som")]).as_deref(), Some("sudo pacman -S wl-clipboard libpulse"));

        let commands = services_commands(&[("BlueZ", "bluetooth"), ("PipeWire", "som")]);

        assert_eq!(commands[0], "sudo pacman -S bluez bluez-utils pipewire pipewire-pulse wireplumber");
        assert_eq!(commands[1], "sudo systemctl enable --now bluetooth");
        assert_eq!(commands[2], "systemctl --user enable --now pipewire pipewire-pulse wireplumber");
        assert!(services_commands(&[]).is_empty());
    }
}
