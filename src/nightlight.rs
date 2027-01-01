// luz noturna: o tom da tela mais quente, pelo botão da lua na overview.
// O shell não mexe no gama por conta própria: quem faz isso é o gammastep ou o wlsunset (programas
// externos, que pedem o `wlr-gamma-control` ao compositor). Ligar lança o programa; desligar o encerra.
use std::fs;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

// o tom fixo, em kelvin (6500 é a luz do dia)
const TEMPERATURE: &str = "3500";
const PROGRAMS: [&str; 2] = ["gammastep", "wlsunset"];

struct State {
    // `None` até a primeira consulta
    on: Option<bool>,
    child: Option<Child>,
}

static STATE: Mutex<State> = Mutex::new(State { on: None, child: None });

fn lock() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// o programa instalado, se houver
pub fn program() -> Option<&'static str> {
    PROGRAMS.into_iter().find(|name| crate::deps::has(name))
}

pub fn available() -> bool {
    program().is_some()
}

// algum processo com esse nome já roda (um que sobrou de antes de o shell reiniciar)
fn running(name: &str) -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };

    entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().bytes().all(|byte| byte.is_ascii_digit()))
        .any(|entry| fs::read_to_string(entry.path().join("comm")).is_ok_and(|comm| comm.trim() == name))
}

// ligada agora? A /proc só é lida na primeira vez: depois vale o que este módulo fez
pub fn on() -> bool {
    let mut state = lock();

    if let Some(on) = state.on {
        // o programa pode ter saído sozinho (o compositor sem suporte, por exemplo)
        if on && let Some(child) = state.child.as_mut() && child.try_wait().ok().flatten().is_some() {
            state.child = None;
            state.on = Some(false);

            return false;
        }

        return on;
    }

    let found = program().is_some_and(running);

    state.on = Some(found);

    found
}

pub fn toggle() {
    let now = on();
    let mut state = lock();

    if now {
        if let Some(mut child) = state.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }

        // um que sobrou de antes do reinício
        if let Some(name) = program() {
            let _ = Command::new("pkill").args(["-x", name]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }

        state.on = Some(false);

        return;
    }

    let Some(name) = program() else {
        return;
    };

    let mut command = Command::new(name);

    // o wlsunset quer uma faixa de temperaturas e as horas do sol: dois tons quase iguais o deixam fixo
    if name == "wlsunset" {
        command.args(["-t", TEMPERATURE, "-T", "3501", "-s", "07:00", "-S", "19:00"]);
    } else {
        command.args(["-O", TEMPERATURE]);
    }

    match command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(child) => {
            state.child = Some(child);
            state.on = Some(true);
        }
        Err(why) => crate::log::warn("luz noturna", why.to_string()),
    }
}
