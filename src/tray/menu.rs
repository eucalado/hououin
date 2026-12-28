// o menu de contexto (dbusmenu) de um item
use super::*;

pub(super) const MENU: &str = "com.canonical.dbusmenu";

pub const MENU_WIDTH: f32 = 224.0;
pub const ROW: f32 = 26.0;
pub const SEPARATOR: f32 = 9.0;
pub const MENU_PADDING: f32 = 6.0;
// abaixo da pill
pub fn menu_top() -> f32 {
    theme::top() + theme::HEIGHT + 6.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    None,
    Check,
    Radio,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    pub toggle: Toggle,
    pub checked: bool,
    pub children: Vec<Entry>,
}

#[derive(Default)]
pub struct TrayMenu {
    pub open: bool,
    // posição horizontal na janela
    pub x: f32,
    // quem dono do menu: serviço e caminho do dbusmenu
    service: String,
    path: String,
    pub entries: Vec<Entry>,
    // submenus abertos, do mais externo ao mais interno
    pub trail: Vec<i32>,
    pub hovered: Option<i32>,
}

impl Service for TrayMenu {
    fn new() -> Self {
        Self::default()
    }

    // só muda por clique
    fn listen() {}
}

impl TrayMenu {
    // o que aparece agora: o nível dos submenus abertos
    pub fn current(&self) -> &[Entry] {
        let mut level = self.entries.as_slice();

        for id in &self.trail {
            match level.iter().find(|entry| entry.id == *id) {
                Some(entry) => level = &entry.children,
                None => break,
            }
        }

        level
    }

    pub fn height(&self) -> f32 {
        let header = if self.trail.is_empty() { 0.0 } else { ROW };

        let rows: f32 = self
            .current()
            .iter()
            .map(|entry| if entry.separator { SEPARATOR } else { ROW })
            .sum();

        MENU_PADDING * 2.0 + header + rows
    }
}

pub(super) fn open_menu(item: &Item, x: f32) {
    let item = item.clone();

    thread::spawn(move || {
        let bus = Bus::session();

        let menu = bus.property(&item.service, &item.path, ITEM, "Menu");
        let path = menu.text().to_string();

        let entries = if path.is_empty() { Vec::new() } else { read_menu(&bus, &item.service, &path) };

        // sem dbusmenu (ou vazio): o programa mostra o menu dele
        if entries.is_empty() {
            call(&item, "ContextMenu");

            return;
        }

        let x = x - MENU_WIDTH / 2.0;

        {
            let mut menu = TrayMenu::write();

            menu.open = true;
            menu.x = x.clamp(4.0, theme::WINDOW_WIDTH - MENU_WIDTH - 4.0);
            menu.service = item.service;
            menu.path = path;
            menu.entries = entries;
            menu.trail.clear();
            menu.hovered = None;
        }

        state::set_tray_menu(true);
    });
}

pub(super) fn read_menu(bus: &Bus, service: &str, path: &str) -> Vec<Entry> {
    // alguns programas só montam o menu quando avisados
    bus.call(service, path, MENU, "AboutToShow", &[Argument::Int(0)]);

    let layout = bus.call(
        service,
        path,
        MENU,
        "GetLayout",
        &[Argument::Int(0), Argument::Int(-1), Argument::TextList(Vec::new())],
    );

    // (revisão, (id, propriedades, filhos))
    let Some(root) = layout.list().get(1) else {
        return Vec::new();
    };

    parse_children(root.list().get(2))
}

pub(super) fn parse_children(children: Option<&Value>) -> Vec<Entry> {
    children
        .map(|value| value.list().iter().filter_map(parse_entry).collect())
        .unwrap_or_default()
}

pub(super) fn parse_entry(value: &Value) -> Option<Entry> {
    let fields = value.list();
    let id = fields.first()?.number() as i32;
    let props = fields.get(1)?;

    // ausente quer dizer verdadeiro
    let flag = |name: &str| !matches!(props.get(name), Value::Bool(false));

    if !flag("visible") {
        return None;
    }

    let separator = props.get("type").text() == "separator";

    let toggle = match props.get("toggle-type").text() {
        "checkmark" => Toggle::Check,
        "radio" => Toggle::Radio,
        _ => Toggle::None,
    };

    Some(Entry {
        id,
        label: clean(props.get("label").text()),
        enabled: flag("enabled"),
        separator,
        toggle,
        checked: props.get("toggle-state").number() as i32 == 1,
        children: parse_children(fields.get(2)),
    })
}

// "_Abrir" marca uma tecla de atalho; "__" é um sublinhado de verdade
pub(super) fn clean(label: &str) -> String {
    let mut text = String::new();
    let mut chars = label.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '_' {
            if chars.peek() == Some(&'_') {
                text.push('_');
                chars.next();
            }
        } else {
            text.push(c);
        }
    }

    text
}

pub fn hover(id: Option<i32>) {
    let mut menu = TrayMenu::write();

    if menu.hovered != id {
        menu.hovered = id;
    }
}

pub fn click(id: i32) {
    let (service, path, submenu) = {
        let mut menu = TrayMenu::write();

        let submenu = menu
            .current()
            .iter()
            .find(|entry| entry.id == id)
            .is_some_and(|entry| !entry.children.is_empty());

        if submenu {
            menu.trail.push(id);
            menu.hovered = None;
        }

        (menu.service.clone(), menu.path.clone(), submenu)
    };

    if submenu {
        thread::spawn(move || {
            Bus::session().call(&service, &path, MENU, "AboutToShow", &[Argument::Int(id)]);
        });

        return;
    }

    close_menu();

    thread::spawn(move || {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_secs() as u32);

        Bus::session().call(
            &service,
            &path,
            MENU,
            "Event",
            &[
                Argument::Int(id),
                Argument::from("clicked"),
                Argument::Variant(Box::new(Argument::Int(0))),
                Argument::Unsigned(seconds),
            ],
        );
    });
}

pub fn back() {
    let mut menu = TrayMenu::write();

    menu.trail.pop();
    menu.hovered = None;
}

pub fn close_menu() {
    {
        let mut menu = TrayMenu::write();

        if !menu.open {
            return;
        }

        menu.open = false;
        menu.trail.clear();
        menu.entries.clear();
        menu.hovered = None;
    }

    state::set_tray_menu(false);
}

/*
 * ícones por nome: a pasta do próprio item, depois os temas instalados.
 * Os "-symbolic" são escuros e somem na barra, então só entram se não houver outro.
 */
