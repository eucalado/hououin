// as ações do menu de sessão
use std::process::Command;
use std::thread;
use std::time::Duration;

use crate::{resilient, state, umbriel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    Lock,
    Suspend,
    Logout,
    Reboot,
    PowerOff,
}

impl Session {
    pub const ALL: [Session; 5] = [
        Session::Lock,
        Session::Suspend,
        Session::Logout,
        Session::Reboot,
        Session::PowerOff,
    ];

    // usado nas mensagens de erro
    pub fn name(self) -> &'static str {
        match self {
            Session::Lock => "Bloquear",
            Session::Suspend => "Suspender",
            Session::Logout => "Sair",
            Session::Reboot => "Reiniciar",
            Session::PowerOff => "Desligar",
        }
    }

    pub fn needs_confirmation(self) -> bool {
        matches!(self, Session::Logout | Session::Reboot | Session::PowerOff)
    }
}

pub fn run(action: Session) {
    // fora da thread de desenho
    thread::spawn(move || {
        let result = match action {
            Session::Lock => {
                crate::lock::start();
                Ok(())
            }
            Session::Suspend => command("systemctl", &["suspend"]),
            Session::Logout => {
                if umbriel::quit() {
                    Ok(())
                } else {
                    Err(String::new())
                }
            }
            Session::Reboot => command("systemctl", &["reboot"]),
            Session::PowerOff => command("systemctl", &["poweroff"]),
        };

        if let Err(error) = result {
            let what = crate::lang::tr(action.name());

            // um programa que inibe a ação: diz quem, em vez de só "não consegui"
            state::alert(match inhibitor(&error) {
                Some((who, why)) => format!("{what}: {} {who}{why}", crate::lang::tr("bloqueado por")),
                None => format!("{}: {what}", crate::lang::tr("Não consegui")),
            });
        }
    });
}

// roda o comando; em caso de falha devolve o que ele escreveu no stderr
fn command(program: &str, arguments: &[&str]) -> Result<(), String> {
    let output = resilient::output(Command::new(program).args(arguments), Duration::from_secs(30)).ok_or_else(String::new)?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

// o logind recusa com: Operation inhibited by "Firefox" (PID 12 "firefox", user a, UID 1000), reason is "Tocando áudio".
// devolve quem inibe e, se houver, o motivo já formatado (" (motivo)")
fn inhibitor(error: &str) -> Option<(String, String)> {
    let rest = &error[error.find("inhibited by \"")? + "inhibited by ".len()..];
    let who = quoted(rest)?;

    let why = match rest.find("reason is ") {
        Some(at) => quoted(&rest[at + "reason is ".len()..]).filter(|why| !why.is_empty()),
        None => None,
    };

    Some((who.to_string(), why.map(|why| format!(" ({why})")).unwrap_or_default()))
}

// o texto entre as primeiras aspas
fn quoted(text: &str) -> Option<&str> {
    let start = text.find('"')? + 1;
    let length = text[start..].find('"')?;

    Some(&text[start..start + length])
}

#[cfg(test)]
mod tests {
    use super::inhibitor;

    #[test]
    fn names_who_and_why() {
        let text = "Failed to suspend system via logind: Operation inhibited by \"Firefox\" (PID 12 \"firefox\", user a, UID 1000), reason is \"Tocando áudio\".\n";

        assert_eq!(inhibitor(text), Some(("Firefox".to_string(), " (Tocando áudio)".to_string())));
    }

    #[test]
    fn works_without_a_reason() {
        let text = "Operation inhibited by \"Backup\" (PID 3 \"b\", user a, UID 1000).";

        assert_eq!(inhibitor(text), Some(("Backup".to_string(), String::new())));
    }

    #[test]
    fn other_errors_are_not_inhibitors() {
        assert_eq!(inhibitor("Failed to connect to bus"), None);
        assert_eq!(inhibitor(""), None);
    }
}
