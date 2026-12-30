// o guia de boas-vindas: aparece sozinho na primeira vez, mostra o que o shell achou de estranho no
// sistema (outro servidor de notificações, outro agente polkit, o Noctalia rodando...) e sugere atalhos.
// Nada é alterado sem a pessoa pedir; ele pode ser reaberto em Ajustes > Sobre ou com `amane ipc call hello`.
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use amane::{Key, Service};

use crate::deps;
use crate::motion::Glide;
use crate::polkit::AgentState;
use crate::settings::{self, Settings};
use crate::sysbus::{self, Out};

// o tempo da abertura e da saída; "velocidade" e "reduzir movimento" dos ajustes valem aqui também
const OPENING: Duration = Duration::from_millis(280);
const LEAVING: Duration = Duration::from_millis(180);
// quanto esperar na partida, para o resto do shell já ter subido (o agente polkit, o servidor de notificações)
const DELAY: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Welcome,
    Checks,
    Keys,
    Done,
}

impl Step {
    pub const ALL: [Step; 4] = [Step::Welcome, Step::Checks, Step::Keys, Step::Done];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }

    fn at(index: usize) -> Step {
        Self::ALL[index.min(Self::ALL.len() - 1)]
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
    pub open: bool,
    pub step: Step,
    pub checks: Vec<Check>,
    pub scanning: bool,
    // o que aconteceu com o arquivo de atalhos
    pub keys_note: Option<String>,
    // 0 quando acabou de abrir, 1 quando já está no lugar
    appear: Option<Glide>,
    leaving: bool,
}

impl Hello {
    pub fn opened(&self) -> f32 {
        self.appear.as_ref().map_or(1.0, Glide::value)
    }

    // desenhado na tela: aberto, ou ainda sumindo
    pub fn visible(&self) -> bool {
        self.open && (!self.leaving || self.opened() > 0.001)
    }

    // aberto de verdade: recebe clique e tecla
    pub fn active(&self) -> bool {
        self.open && !self.leaving
    }

    fn animate(&mut self, to: f32, time: Duration) {
        let from = self.opened();
        let mut glide = Glide::new(from).duration(time.mul_f32(Settings::read().motion()));

        glide.to(to);
        self.appear = Some(glide);
    }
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
        }
    });
}

pub fn open() {
    {
        let mut hello = Hello::write();

        if hello.active() {
            return;
        }

        hello.open = true;
        hello.leaving = false;
        hello.step = Step::Welcome;
        hello.keys_note = None;
        // aparece do nada, não de onde estava
        hello.appear = Some(Glide::new(0.0));
        hello.animate(1.0, OPENING);
    }

    rescan();
}

// fechar (por "agora não" ou por concluir) conta como visto: ele não volta sozinho
pub fn close() {
    if !Hello::read().active() {
        return;
    }

    settings::set("hello_done", true);

    let mut hello = Hello::write();

    hello.leaving = true;
    hello.animate(0.0, LEAVING);
}

pub fn go(step: Step) {
    Hello::write().step = step;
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

pub fn key(key: Key) {
    if !Hello::read().active() {
        return;
    }

    match key {
        Key::Escape => close(),
        Key::Right | Key::Enter => next(),
        Key::Left => back(),
        _ => {}
    }
}

// amane ipc call hello
pub fn ipc(_: &[String]) -> String {
    if Hello::read().active() {
        close();

        String::from("fechado")
    } else {
        open();

        String::from("aberto")
    }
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
        let checks = evaluate(&gather());

        let mut hello = Hello::write();

        hello.checks = checks;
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
    pub noctalia: bool,
    pub umbriel: bool,
    // (programa, para que serve) dos que faltam
    pub missing_programs: Vec<(&'static str, &'static str)>,
    // (serviço, o que deixa de funcionar) dos que faltam
    pub missing_services: Vec<(&'static str, &'static str)>,
}

// programa e para que o hououin o usa
const PROGRAMS: [(&str, &str); 6] = [
    ("curl", "clima"),
    ("grim", "captura de tela"),
    ("slurp", "captura de uma região"),
    ("wl-copy", "área de transferência"),
    ("pactl", "volume e microfone"),
    ("pkill", "reiniciar programas"),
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

    checks.push(if facts.noctalia {
        Check {
            title: "Noctalia",
            detail: tr("O Noctalia está rodando: barra, papel de parede, bloqueio ou notificações podem aparecer em dobro.").into_owned(),
            level: Level::Warn,
            command: None,
        }
    } else {
        Check { title: "Noctalia", detail: tr("Sem o Noctalia rodando, nada aparece em dobro.").into_owned(), level: Level::Ok, command: None }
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
    let (missing_programs, noctalia) = (PROGRAMS.iter().filter(|(program, _)| !deps::has(program)).copied().collect(), process_running("noctalia"));

    Facts {
        notifications: notification_owner(),
        polkit: crate::polkit::Polkit::read().state.clone(),
        noctalia,
        umbriel: crate::umbriel::reachable(),
        missing_programs,
        missing_services: missing_services(),
    }
}

// algum processo cujo nome (comm) começa com isto
fn process_running(prefix: &str) -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };

    entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().bytes().all(|byte| byte.is_ascii_digit()))
        .any(|entry| fs::read_to_string(entry.path().join("comm")).is_ok_and(|name| name.trim().starts_with(prefix)))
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
            noctalia: false,
            umbriel: true,
            missing_programs: Vec::new(),
            missing_services: Vec::new(),
        }
    }

    #[test]
    fn a_clean_system_has_nothing_to_warn_about() {
        let checks = evaluate(&quiet());

        assert_eq!(checks.len(), 6);
        assert!(checks.iter().all(|check| check.level == Level::Ok));
        assert_eq!(summary(&checks), (6, 0));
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
            noctalia: true,
            umbriel: false,
            missing_programs: vec![("grim", "captura de tela")],
            missing_services: vec![("BlueZ", "bluetooth")],
        });

        assert_eq!(summary(&checks), (0, 6));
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
        assert_eq!(Step::Keys.index(), 2);
    }
}
