// a entrada da tela de bloqueio: 0 é o começo (tudo ampliado e transparente), 1 é o fim
pub struct Intro {
    pub enter: Animation,
    // a animação só começa quando a tela de bloqueio é desenhada pela primeira vez
    pub waiting: bool,
}

impl Service for Intro {
    fn new() -> Self {
        Self { enter: Animation::new(1.0), waiting: false }
    }

    fn listen() {}
}

// toda forma de bloquear passa por aqui para a animação de entrada recomeçar
// chamada pela view de bloqueio a cada desenho: o primeiro desenho dispara o movimento
pub fn entering() -> f32 {
    if Intro::read().waiting {
        if Settings::read().flag("clipboard_clear_on_lock") {
        crate::clipboard::wipe();
    }

    let mut intro = Intro::write();

        intro.waiting = false;
        intro.enter = Animation::new(0.0).duration(Duration::from_millis(900)).easing(Easing::Out);
        intro.enter.to(1.0);
    }

    Intro::read().enter.value()
}

pub fn start() {
    // o pedido de senha do polkit e a tela de bloqueio disputariam o teclado: o pedido é cancelado
    crate::polkit::cancel();

    let mut intro = Intro::write();

    intro.enter = Animation::new(0.0);
    intro.waiting = true;

    drop(intro);

    Lock::start();
}

// pedidos de bloqueio de fora: `loginctl lock-session`, a tecla de bloqueio e afins chegam como o
// sinal Lock do logind
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;

use std::time::Duration;

use amane::{Animation, Bus, Easing, Lock, Service};

use crate::settings::Settings;

// quanto esperar pela tela de bloqueio aparecer antes de deixar o sistema suspender
const SETTLE: Duration = Duration::from_millis(600);

// só o tempo escolhido nos ajustes bloqueia; "Nunca" (0) não bate com nenhum
fn due(chosen: f32, minutes: u32) -> bool {
    chosen as u32 == minutes && minutes > 0
}

// o amane guarda tempos fixos; um para cada opção, e só o escolhido nos ajustes bloqueia
pub fn idle_timeouts(app: amane::App) -> amane::App {
    fn after<const MINUTES: u32>() {
        if due(Settings::read().number("lock_idle_minutes"), MINUTES) {
            start();
        }
    }

    fn nothing() {}

    app.idle(Duration::from_secs(60), after::<1>, nothing)
        .idle(Duration::from_secs(120), after::<2>, nothing)
        .idle(Duration::from_secs(180), after::<3>, nothing)
        .idle(Duration::from_secs(300), after::<5>, nothing)
        .idle(Duration::from_secs(600), after::<10>, nothing)
        .idle(Duration::from_secs(900), after::<15>, nothing)
        .idle(Duration::from_secs(1800), after::<30>, nothing)
        .idle(Duration::from_secs(3600), after::<60>, nothing)
}

// o bloqueio que atrasa a suspensão (inhibitor "delay" do logind): vive enquanto o processo vive
static HOLD: Mutex<Option<Child>> = Mutex::new(None);

fn hold() {
    let mut held = crate::resilient::lock(&HOLD);

    // um inibidor que já saiu (sem logind, por exemplo) é refeito na próxima vez
    if let Some(child) = held.as_mut()
        && matches!(child.try_wait(), Ok(None)) {
            return;
        }

    *held = Command::new("systemd-inhibit")
        .args(["--what=sleep", "--mode=delay", "--who=hououin", "--why=Bloqueando a tela antes de suspender", "sleep", "infinity"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok();
}

fn release() {
    if let Some(mut child) = crate::resilient::lock(&HOLD).take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

// liga ou desliga o atraso da suspensão conforme o ajuste "bloquear ao suspender"
pub fn sync() {
    if Settings::read().flag("lock_on_suspend") {
        hold();
    } else {
        release();
    }
}

pub fn watch() {
    thread::spawn(|| {
        for _ in Bus::system().signals("org.freedesktop.login1.Session", "Lock") {
            start();
        }
    });

    // PrepareForSleep(true) chega antes de dormir, PrepareForSleep(false) ao acordar
    thread::spawn(|| {
        for signal in Bus::system().signals("org.freedesktop.login1.Manager", "PrepareForSleep") {
            let sleeping = matches!(signal.arguments().first(), Some(amane::Value::Bool(true)));

            if sleeping {
                if Settings::read().flag("lock_on_suspend") {
                    start();
                    // a tela de bloqueio precisa aparecer antes de o sistema dormir
                    thread::sleep(SETTLE);
                }

                release();
            } else {
                sync();
            }
        }
    });

    sync();
}

// amane ipc call lock
pub fn ipc(_: &[String]) -> String {
    start();

    String::from("bloqueando")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_chosen_time_locks_and_never_locks_nothing() {
        for minutes in [1, 2, 3, 5, 10, 15, 30, 60] {
            assert!(due(minutes as f32, minutes));
            assert!(!due(0.0, minutes), "\"Nunca\" não pode bloquear em {minutes} min");
            assert!(!due(minutes as f32 + 1.0, minutes));
        }
    }
}
