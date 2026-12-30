// workspaces, janela em foco e aparência pelo socket do Umbriel
use std::env;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;

use amane::Service;

use crate::json::{self, Json};
use crate::settings::{self, Settings};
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
            publish_focus(None);
        })
    }
}

// o compositor responde neste socket? (o guia de boas-vindas pergunta)
pub fn reachable() -> bool {
    connect().is_ok()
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

    stream.write_all(b"{\"cmd\":\"subscribe\",\"events\":[\"workspaces\",\"windows\"]}\n")?;

    // os valores escolhidos no menu valem só até o compositor fechar: a cada conexão vão de novo
    thread::spawn(reapply);

    let mut seen = Seen::default();

    for line in BufReader::new(stream).lines() {
        let line = line?;

        if let Some(list) = parse(&line) {
            publish(list);
        }

        if seen.read(&line) {
            publish_focus(seen.focus());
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

    // trocar de workspace fecha o menu de contexto da área de trabalho
    if event.is_some() {
        crate::context::close();
    }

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

// um pedido e a linha que o Umbriel respondeu
fn exchange(request: &str) -> std::io::Result<String> {
    let mut stream = connect()?;

    stream.write_all(request.as_bytes())?;

    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;

    Ok(reply)
}

// manda um pedido e devolve a resposta inteira quando o Umbriel aceitou
fn ask(request: &str) -> Option<String> {
    match exchange(request) {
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

// ---------- o menu do Umbriel: layout e janela em foco ----------

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Window {
    pub app: String,
    pub title: String,
    pub floating: bool,
    pub pinned: bool,
    pub fullscreen: bool,
    pub maximized: bool,
}

// o workspace em foco e a janela em foco nele
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Focus {
    pub name: String,
    pub layout: String,
    pub window: Option<Window>,
}

// o último workspace em foco e a última lista de janelas: chegam em eventos separados
#[derive(Default)]
struct Seen {
    workspace: Option<(String, String, String)>,
    windows: Vec<(String, Window)>,
}

impl Seen {
    // `true` se a linha era um evento de workspaces ou de janelas
    fn read(&mut self, line: &str) -> bool {
        let Some(json) = Json::parse(line) else {
            return false;
        };

        let (Some(event), Some(entries)) = (json.get("event").and_then(Json::text), json.get("data").and_then(Json::list)) else {
            return false;
        };

        let text = |entry: &Json, key: &str| entry.get(key).and_then(Json::text).unwrap_or_default().to_string();
        let flag = |entry: &Json, key: &str| entry.get(key).is_some_and(Json::is_true);

        match event {
            "workspaces" => {
                self.workspace = entries
                    .iter()
                    .find(|entry| flag(entry, "focused"))
                    .map(|entry| (text(entry, "name"), text(entry, "layout"), text(entry, "focused_window")));
            }
            "windows" => {
                self.windows = entries
                    .iter()
                    .map(|entry| {
                        let window = Window {
                            app: text(entry, "app_id"),
                            title: text(entry, "title"),
                            floating: flag(entry, "floating"),
                            pinned: flag(entry, "pinned"),
                            fullscreen: flag(entry, "fullscreen"),
                            maximized: flag(entry, "maximized"),
                        };

                        (text(entry, "id"), window)
                    })
                    .collect();
            }
            _ => return false,
        }

        true
    }

    fn focus(&self) -> Option<Focus> {
        let (name, layout, id) = self.workspace.as_ref()?;
        let window = self.windows.iter().find(|(known, _)| !id.is_empty() && known == id).map(|(_, window)| window.clone());

        Some(Focus { name: name.clone(), layout: layout.clone(), window })
    }
}

#[derive(Default)]
pub struct Compositor {
    // `None` sem conexão com o Umbriel
    pub focus: Option<Focus>,
    // o que vale agora de cada item de aparência, na ordem de `Look::ALL`
    pub look: [Option<i64>; 3],
}

impl Service for Compositor {
    fn new() -> Self {
        Self::default()
    }

    // quem escreve é a thread dos workspaces e o próprio menu
    fn listen() {}
}

fn publish_focus(focus: Option<Focus>) {
    if Compositor::read().focus == focus {
        return;
    }

    Compositor::write().focus = focus;
}

// uma ação da lista do Umbriel; `fields` são os campos a mais, já em JSON (`,"layout":"master"`)
pub fn action(name: &'static str, fields: String) {
    thread::spawn(move || {
        send(&format!("{{\"cmd\":\"action\",\"action\":\"{name}\"{fields}}}\n"));
    });
}

// ---------- o menu do Umbriel: borda, cantos e gap ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Gap,
    Border,
    Radius,
}

impl Look {
    pub const ALL: [Look; 3] = [Look::Gap, Look::Border, Look::Radius];

    // a chave na configuração do Umbriel
    pub fn key(self) -> &'static str {
        match self {
            Look::Gap => "layout.gap",
            Look::Border => "appearance.border_width",
            Look::Radius => "appearance.corner_radius",
        }
    }

    // a chave nos ajustes do hououin; vazia é "o que o config.toml disser"
    pub fn setting(self) -> &'static str {
        match self {
            Look::Gap => "umbriel_gap",
            Look::Border => "umbriel_border",
            Look::Radius => "umbriel_radius",
        }
    }

    pub fn step(self) -> i64 {
        match self {
            Look::Border => 1,
            Look::Gap | Look::Radius => 2,
        }
    }

    // o teto do menu; o Umbriel aceita mais pelo arquivo
    fn max(self) -> i64 {
        match self {
            Look::Gap => 64,
            Look::Border => 20,
            Look::Radius => 40,
        }
    }

    // um valor do arquivo acima do teto não pula para o teto no primeiro "menos"
    pub fn next(self, current: i64, direction: i64) -> i64 {
        (current + direction * self.step()).clamp(0, self.max().max(current))
    }
}

fn request(cmd: &str, key: &str, value: Option<i64>) -> String {
    let value = value.map(|value| format!(",\"{value}\"")).unwrap_or_default();

    format!("{{\"cmd\":\"{cmd}\",\"args\":[{}{value}]}}\n", json::quote(key))
}

// o valor que vale agora, vindo do arquivo, do padrão ou do próprio menu
fn get(look: Look) -> Option<i64> {
    parse_value(&ask(&request("config-get", look.key(), None))?)
}

fn parse_value(reply: &str) -> Option<i64> {
    Some(Json::parse(reply)?.get("ok")?.get("value")?.number()? as i64)
}

// lê os três valores; chamada ao abrir o menu, fora da thread de desenho
pub fn read_look() {
    thread::spawn(refresh_look);
}

fn refresh_look() {
    let look = Look::ALL.map(get);

    if Compositor::read().look != look {
        Compositor::write().look = look;
    }
}

// os pedidos de aparência saem um de cada vez, sempre com o último valor escolhido
static SENDING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn saved(look: Look) -> Option<i64> {
    Settings::read().text(look.setting()).parse().ok()
}

// manda o que está guardado; `false` se o Umbriel recusou
fn push(look: Look) -> bool {
    let _turn = crate::resilient::lock(&SENDING);

    saved(look).is_none_or(|value| send(&request("config-set", look.key(), Some(value))))
}

fn reapply() {
    for look in Look::ALL {
        push(look);
    }

    refresh_look();
}

// um clique em "menos" ou "mais"; vem da thread de entrada
pub fn nudge(look: Look, direction: i64) {
    let slot = Look::ALL.iter().position(|&each| each == look).unwrap_or(0);

    let Some(current) = Compositor::read().look[slot] else {
        return;
    };

    let value = look.next(current, direction);

    if value == current {
        return;
    }

    Compositor::write().look[slot] = Some(value);
    settings::set(look.setting(), value);

    thread::spawn(move || {
        if !push(look) {
            // o que o Umbriel não aceita não fica guardado
            settings::set(look.setting(), "");
            state::alert(crate::lang::tr("O Umbriel recusou o ajuste").into_owned());
            refresh_look();
        }
    });
}

// volta ao que o config.toml diz
pub fn restore_look() {
    for look in Look::ALL {
        settings::set(look.setting(), "");
    }

    thread::spawn(|| {
        {
            let _turn = crate::resilient::lock(&SENDING);

            for look in Look::ALL {
                // sem override para desfazer o Umbriel responde erro, o que aqui é normal
                let _ = exchange(&request("config-unset", look.key(), None));
            }
        }

        refresh_look();
    });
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
    fn joins_the_focused_workspace_and_its_window() {
        let mut seen = Seen::default();

        assert!(seen.read(r#"{"event":"workspaces","data":[{"name":"2","focused":true,"layout":"master","focused_window":"b"}]}"#));
        assert_eq!(seen.focus().unwrap().window, None);

        assert!(seen.read(r#"{"event":"windows","data":[{"id":"a","app_id":"kitty"},{"id":"b","app_id":"firefox","title":"x","floating":true}]}"#));

        let focus = seen.focus().unwrap();
        let window = focus.window.unwrap();

        assert_eq!((focus.layout.as_str(), window.app.as_str()), ("master", "firefox"));
        assert!(window.floating && !window.pinned);
        assert!(!seen.read(r#"{"ok":null}"#));
    }

    #[test]
    fn writes_and_reads_config_requests() {
        assert_eq!(request("config-set", "layout.gap", Some(8)), "{\"cmd\":\"config-set\",\"args\":[\"layout.gap\",\"8\"]}\n");
        assert_eq!(request("config-unset", "layout.gap", None), "{\"cmd\":\"config-unset\",\"args\":[\"layout.gap\"]}\n");
        assert_eq!(parse_value(r#"{"ok":{"value":12,"override":false}}"#), Some(12));
        assert_eq!(parse_value(r#"{"err":"unknown config key"}"#), None);
    }

    #[test]
    fn steps_stay_in_range_without_jumping() {
        assert_eq!(Look::Gap.next(0, -1), 0);
        assert_eq!(Look::Gap.next(64, 1), 64);
        assert_eq!(Look::Gap.next(100, -1), 98);
        assert_eq!(Look::Border.next(2, 1), 3);
    }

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
