// workspaces pelo socket do Umbriel
use std::env;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;

use amane::Service;

use crate::json::{self, Json};
use crate::state;

// quantos workspaces cabem na pill; o resto vira reticências
const SHOWN: usize = 5;
pub const GAP: f32 = 4.0;
// a célula das reticências
const ELLIPSIS: f32 = 18.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Workspace {
    // posição começando em 1, é o que o comando de troca usa
    pub index: u32,
    pub label: String,
    pub output: String,
    pub active: bool,
    pub focused: bool,
    pub occupied: bool,
    pub urgent: bool,
}

impl Workspace {
    pub fn width(&self) -> f32 {
        // só o número, sem fundo
        (self.label.chars().count() as f32 * 9.0 + 8.0).max(18.0)
    }
}

#[derive(Default)]
pub struct Workspaces {
    // só os do monitor em foco, no máximo `SHOWN`
    pub list: Vec<Workspace>,
    // há mais workspaces antes ou depois dos mostrados
    pub before: bool,
    pub after: bool,
}

impl Workspaces {
    pub fn width(&self) -> f32 {
        if self.list.is_empty() {
            // cabe o aviso "sem Umbriel"
            return 80.0;
        }

        let cells = self.list.len() + usize::from(self.before) + usize::from(self.after);
        let dots = f32::from(u8::from(self.before) + u8::from(self.after)) * ELLIPSIS;
        let numbers: f32 = self.list.iter().map(Workspace::width).sum();

        numbers + dots + GAP * (cells - 1) as f32
    }
}

impl Service for Workspaces {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {
        // sem o compositor (ou com a conexão caída) tenta de novo, cada vez mais devagar
        crate::resilient::forever(Duration::from_secs(1), Duration::from_secs(20), || {
            if let Err(error) = subscribe() {
                crate::log::error("umbriel", format!("sem conexão com o Umbriel: {error}"));
            }

            publish(Vec::new());
        })
    }
}

fn connect() -> std::io::Result<UnixStream> {
    let path = env::var("UMBRIEL_SOCKET").unwrap_or_else(|_| {
        let runtime = env::var("XDG_RUNTIME_DIR").unwrap_or_default();
        let display = env::var("WAYLAND_DISPLAY").unwrap_or_default();

        format!("{runtime}/umbriel-{display}.sock")
    });

    UnixStream::connect(path)
}

// cada evento traz a lista inteira; fica aqui até a conexão cair
fn subscribe() -> std::io::Result<()> {
    let mut stream = connect()?;

    stream.write_all(b"{\"cmd\":\"subscribe\",\"events\":[\"workspaces\"]}\n")?;

    for line in BufReader::new(stream).lines() {
        if let Some(list) = parse(&line?) {
            publish(list);
        }
    }

    Ok(())
}

// o workspace ativo da última leitura, para avisar só quando troca
static ACTIVE: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);

// o workspace novo, se o ativo mudou desde a última leitura
fn announce(list: &[Workspace]) -> Option<u32> {
    let now = list.iter().find(|w| w.active && w.focused).or_else(|| list.iter().find(|w| w.active)).map(|w| w.index);

    let now = now?;

    let mut last = ACTIVE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let before = last.replace(now);

    drop(last);

    // a primeira leitura não conta
    before.filter(|before| *before != now).map(|_| now)
}

fn publish(list: Vec<Workspace>) {
    let event = announce(&list);

    let (list, before, after) = fit(list);

    // sem mudança, sem redesenho (só esta thread escreve aqui)
    let width = {
        let current = Workspaces::read();

        if current.list == list && current.before == before && current.after == after {
            drop(current);

            if let Some(index) = event {
                state::osd(state::Osd::Workspace(index));
            }

            return;
        }

        Workspaces { list: list.clone(), before, after }.width()
    };

    {
        let mut workspaces = Workspaces::write();

        workspaces.list = list;
        workspaces.before = before;
        workspaces.after = after;
    }

    // o write acima já foi solto, senão poderia travar com o desenho
    state::set_workspaces_width(width);

    // só agora o aviso: a fileira que ele mostra já é a nova
    if let Some(index) = event {
        state::osd(state::Osd::Workspace(index));
    }
}

// `None` para linhas que não são um evento de workspaces
fn parse(line: &str) -> Option<Vec<Workspace>> {
    let json = Json::parse(line)?;

    if json.get("event")?.text()? != "workspaces" {
        return None;
    }

    let Json::List(entries) = json.get("data")? else {
        return None;
    };

    let all: Vec<Workspace> = entries.iter().filter_map(workspace).collect();

    let output = all
        .iter()
        .find(|w| w.focused)
        .or_else(|| all.first())
        .map(|w| w.output.clone())
        .unwrap_or_default();

    let mut list: Vec<Workspace> = all.into_iter().filter(|w| w.output == output).collect();

    list.sort_by_key(|w| w.index);

    Some(list)
}

fn workspace(entry: &Json) -> Option<Workspace> {
    let flag = |key| entry.get(key).is_some_and(Json::is_true);

    // workspaces sem monitor vêm com índice nulo e ficam de fora
    let index = entry.get("index")?.number()? as u32;

    let label = match entry.get("name").and_then(Json::text) {
        Some(name) if flag("named") => name.chars().take(8).collect(),
        _ => index.to_string(),
    };

    Some(Workspace {
        index,
        label,
        output: entry.get("output")?.text()?.to_string(),
        active: flag("active"),
        focused: flag("focused"),
        occupied: flag("occupied"),
        urgent: flag("urgent"),
    })
}

// mostra `SHOWN` workspaces em volta do ativo; o resto vira reticências
fn fit(list: Vec<Workspace>) -> (Vec<Workspace>, bool, bool) {
    if list.len() <= SHOWN {
        return (list, false, false);
    }

    let active = list.iter().position(|w| w.active).unwrap_or(0);
    let start = active.saturating_sub(2).min(list.len() - SHOWN);

    let before = start > 0;
    let after = start + SHOWN < list.len();

    (list.into_iter().skip(start).take(SHOWN).collect(), before, after)
}

pub fn switch(index: u32, output: String) {
    // fora da thread de desenho, para um socket lento não travar a pill
    thread::spawn(move || {
        let request = format!(
            "{{\"cmd\":\"action\",\"action\":\"workspace-switch\",\"workspace\":{index},\"output\":{}}}\n",
            json::quote(&output)
        );

        send(&request);
    });
}

// encerra a sessão; a confirmação já foi feita no menu
pub fn quit() -> bool {
    send("{\"cmd\":\"action\",\"action\":\"session-quit\",\"skip_confirmation\":true}\n")
}

fn send(request: &str) -> bool {
    ask(request).is_some()
}

// manda um pedido e devolve a resposta inteira quando o Umbriel aceitou
fn ask(request: &str) -> Option<String> {
    let reply = connect().and_then(|mut stream| {
        stream.write_all(request.as_bytes())?;

        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply)?;

        Ok(reply)
    });

    match reply {
        Ok(reply) if reply.contains("\"ok\"") => Some(reply),
        other => {
            crate::log::warn("umbriel", format!("o Umbriel não aceitou o pedido: {other:?}"));
            None
        }
    }
}

// minúsculas e só letras e números: "Telegram Desktop" e "org.telegram.desktop" se parecem
fn simple(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

// o programa que mandou a notificação é o dono da janela? Compara com o nome inteiro do app_id
// ("org.mozilla.firefox") e com a última parte dele ("firefox")
pub fn same_app(names: &[&str], app_id: &str) -> bool {
    let last = app_id.rsplit('.').next().unwrap_or(app_id);
    let (full, last) = (simple(app_id), simple(last));

    if full.len() < 3 {
        return false;
    }

    names.iter().map(|name| simple(name)).filter(|name| name.len() >= 3).any(|name| name == full || name == last || name.contains(&last) && last.len() >= 4 || full.contains(&name))
}

// leva o foco à janela do programa (e o Umbriel mostra o workspace dela): o id vem da lista de janelas
pub fn focus_app(names: &[&str]) -> bool {
    let Some(reply) = ask("{\"cmd\":\"windows\"}\n") else {
        return false;
    };

    let Some(reply) = Json::parse(&reply) else {
        return false;
    };

    // a lista pode vir direto em "ok" ou dentro dele
    let list = reply.get("ok").and_then(|ok| ok.list().or_else(|| ok.get("windows").and_then(Json::list)));

    let Some(list) = list else {
        return false;
    };

    let window = list.iter().find(|window| {
        let app = ["app_id", "appid", "app"].iter().find_map(|key| window.get(key).and_then(Json::text));

        app.is_some_and(|app| same_app(names, app))
    });

    let Some(id) = window.and_then(|window| window.get("id")) else {
        return false;
    };

    // o id é mandado como veio: número ou texto
    let id = match id.number() {
        Some(number) => format!("{}", number as u64),
        None => json::quote(id.text().unwrap_or_default()),
    };

    send(&format!("{{\"cmd\":\"action\",\"action\":\"window-focus\",\"window\":{id}}}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVENT: &str = r#"{"event":"workspaces","data":[
        {"index":2,"name":"2","named":false,"output":"DP-1","active":true,"focused":true,"occupied":true},
        {"index":1,"name":"web","named":true,"output":"DP-1","active":false,"focused":false},
        {"index":1,"name":"1","named":false,"output":"DP-2","active":true,"focused":false},
        {"index":null,"name":"solto","named":true,"output":null}]}"#;

    #[test]
    fn keeps_the_focused_monitor_in_order() {
        let list = parse(EVENT).unwrap();
        let labels: Vec<&str> = list.iter().map(|w| w.label.as_str()).collect();

        assert_eq!(labels, ["web", "2"]);
    }

    #[test]
    fn finds_the_app_behind_a_notification() {
        assert!(same_app(&["Firefox"], "firefox"));
        assert!(same_app(&["Firefox"], "org.mozilla.firefox"));
        assert!(same_app(&["Telegram Desktop"], "org.telegram.desktop"));
        assert!(same_app(&["discord"], "discord"));
        assert!(!same_app(&["Firefox"], "kitty"));
        assert!(!same_app(&["notify-send"], "org.gnome.Nautilus"));
        assert!(!same_app(&["a"], "a"));
    }

    fn numbered(count: u32, active: u32) -> Vec<Workspace> {
        (1..=count)
            .map(|index| Workspace {
                index,
                label: index.to_string(),
                output: String::new(),
                active: index == active,
                focused: false,
                occupied: false,
                urgent: false,
            })
            .collect()
    }

    #[test]
    fn few_workspaces_show_everything() {
        let (list, before, after) = fit(numbered(5, 3));

        assert_eq!(list.len(), 5);
        assert!(!before && !after);
    }

    #[test]
    fn many_workspaces_show_five_with_dots() {
        let (list, before, after) = fit(numbered(30, 1));

        assert_eq!(list.len(), 5);
        assert!(!before && after);

        let (list, before, after) = fit(numbered(30, 15));

        assert!(list.iter().any(|w| w.active));
        assert!(before && after);

        let (list, before, after) = fit(numbered(30, 30));

        assert!(list.iter().any(|w| w.active));
        assert!(before && !after);
    }
}
