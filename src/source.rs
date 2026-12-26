// abre o programa que está tocando (clicar na capa do player)
use std::process::{Command, Stdio};
use std::thread;

use amane::{Media, Service};

const OBJECT: &str = "/org/mpris/MediaPlayer2";
const ROOT: &str = "org.mpris.MediaPlayer2";

// o valor de uma propriedade do MPRIS na saída do busctl ("b true", "s \"firefox\"")
fn property(player: &str, name: &str) -> Option<String> {
    let output = crate::resilient::output(
        Command::new("busctl").args(["--user", "get-property", player, OBJECT, ROOT, name]),
        std::time::Duration::from_secs(3),
    )?;

    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

// o que vem entre aspas
fn quoted(value: &str) -> Option<String> {
    let start = value.find('"')? + 1;
    let end = value.rfind('"')?;

    (end > start).then(|| value[start..end].to_string())
}

fn launch(entry: &str) -> bool {
    let run = |program: &str, argument: &str| {
        Command::new(program)
            .arg(argument)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    };

    run("gtk-launch", entry) || run("gio", &format!("launch /usr/share/applications/{entry}.desktop"))
}

// pede ao player para aparecer (MPRIS Raise); sem esse recurso, abre o programa pelo arquivo .desktop
pub fn open_player() {
    thread::spawn(|| {
        let Some(name) = Media::read().active().map(|player| player.name().to_string()) else {
            return;
        };

        let can_raise = property(&name, "CanRaise").is_some_and(|value| value.ends_with("true"));

        if can_raise {
            let raised = Command::new("busctl")
                .args(["--user", "call", &name, OBJECT, ROOT, "Raise"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success());

            if raised {
                return;
            }
        }

        let entry = property(&name, "DesktopEntry").and_then(|value| quoted(&value));

        // sem DesktopEntry o nome do barramento costuma ser o do programa (org.mpris.MediaPlayer2.vlc)
        let guess = name.rsplit('.').next().unwrap_or_default().to_string();

        if !launch(&entry.unwrap_or(guess)) {
            crate::log::warn("source", format!("não consegui abrir o programa de {name}"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::quoted;

    #[test]
    fn reads_the_quoted_value() {
        assert_eq!(quoted("s \"firefox\"").as_deref(), Some("firefox"));
        assert_eq!(quoted("b true"), None);
    }
}
