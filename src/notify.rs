// histórico de notificações. O amane é o servidor (org.freedesktop.Notifications) e só
// guarda as que ainda estão abertas; aqui fica a cópia de tudo que chegou.
use std::collections::HashMap;
use std::thread;
use std::time::{Duration, SystemTime};

use amane::{Notification, Notifications, Service, Urgency};

use crate::state;

// quantas ficam no histórico
const KEEP: usize = 100;
const POLL: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: u32,
    pub app: String,
    pub summary: String,
    // sem marcação (<b> e afins)
    pub body: String,
    pub icon: String,
    pub image: String,
    pub urgency: Urgency,
    // (chave, texto) dos botões que o programa pediu, sem a ação padrão (que é o clique no cartão)
    pub actions: Vec<(String, String)>,
    pub received: SystemTime,
}

#[derive(Default)]
pub struct History {
    // a mais nova primeiro
    pub items: Vec<Entry>,
    // chegaram depois da última vez que o menu foi aberto
    pub unread: u32,
    // falso quando outro programa (Noctalia, mako, dunst) já é o servidor
    pub server: bool,
}

impl Service for History {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {
        // id → quando chegou, para notar as novas e as substituídas
        let mut seen: HashMap<u32, SystemTime> = HashMap::new();

        loop {
            let (server, current): (bool, Vec<Entry>) = {
                let notifications = Notifications::read();

                (
                    notifications.running(),
                    notifications.list().iter().map(entry).collect(),
                )
            };

            let arrivals: Vec<Entry> = current
                .into_iter()
                .filter(|entry| seen.insert(entry.id, entry.received) != Some(entry.received))
                .collect();

            if arrivals.is_empty() {
                if History::read().server != server {
                    History::write().server = server;
                }
            } else {
                let unread = {
                    let mut history = History::write();

                    history.server = server;

                    for entry in &arrivals {
                        // uma substituição troca a antiga
                        history.items.retain(|old| old.id != entry.id);
                        history.items.insert(0, entry.clone());
                    }

                    history.items.truncate(KEEP);
                    history.unread += arrivals.len() as u32;
                    history.unread
                };

                // o write acima já foi solto
                if let Some(last) = arrivals.last() {
                    state::notified(last.clone(), unread);
                }
            }

            thread::sleep(POLL);
        }
    }
}

fn entry(notification: &Notification) -> Entry {
    Entry {
        id: notification.id(),
        app: notification.app_name().to_string(),
        summary: plain(notification.summary()),
        body: plain(notification.body()),
        icon: notification.icon().to_string(),
        image: notification.image().to_string(),
        urgency: notification.urgency(),
        actions: notification
            .actions()
            .iter()
            .filter(|action| action.key() != "default" && !action.label().trim().is_empty())
            .map(|action| (action.key().to_string(), plain(action.label())))
            .collect(),
        received: notification.received(),
    }
}

// tira as marcações simples (<b>, <i>, <a href=…>) e as entidades
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut tag = false;

    for c in text.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if tag => {}
            '\n' => out.push(' '),
            c => out.push(c),
        }
    }

    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_string()
}

// "agora", "5 min", "2 h", "3 d"
pub fn ago(received: SystemTime) -> String {
    let seconds = SystemTime::now()
        .duration_since(received)
        .map_or(0, |elapsed| elapsed.as_secs());

    match seconds {
        0..=44 => crate::lang::tr("agora").into_owned(),
        45..=3599 => format!("{} min", seconds.div_ceil(60).max(1)),
        3600..=86399 => format!("{} h", seconds / 3600),
        _ => format!("{} d", seconds / 86400),
    }
}

// os botões que ainda valem: depois que o programa fecha a notificação, o botão não faz mais nada
pub fn live_actions(entry: &Entry) -> Vec<(String, String)> {
    if entry.actions.is_empty() || !Notifications::read().list().iter().any(|open| open.id() == entry.id) {
        return Vec::new();
    }

    entry.actions.clone()
}

pub fn invoke(id: u32, key: &str) {
    Notifications::invoke(id, key);
}

// "HH:MM" em minutos desde a meia-noite
pub fn parse_time(text: &str) -> Option<u32> {
    let (hour, minute) = text.trim().split_once(':')?;
    let (hour, minute): (u32, u32) = (hour.trim().parse().ok()?, minute.trim().parse().ok()?);

    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

// a janela vale também quando cruza a meia-noite (22:00 até 07:00); começo igual ao fim é nunca
pub fn in_window(now: u32, from: u32, to: u32) -> bool {
    match from.cmp(&to) {
        std::cmp::Ordering::Equal => false,
        std::cmp::Ordering::Less => now >= from && now < to,
        std::cmp::Ordering::Greater => now >= from || now < to,
    }
}

// o não perturbe vale agora: ligado à mão ou dentro do horário agendado
pub fn quiet() -> bool {
    let settings = crate::settings::Settings::read();

    if settings.flag("notify_dnd") {
        return true;
    }

    if !settings.flag("notify_dnd_schedule") {
        return false;
    }

    match (parse_time(settings.text("notify_dnd_from")), parse_time(settings.text("notify_dnd_to")), crate::clock::minutes_now()) {
        (Some(from), Some(to), Some(now)) => in_window(now, from, to),
        _ => false,
    }
}

// o menu foi aberto: nada mais é novidade
pub fn mark_read() {
    if History::read().unread == 0 {
        return;
    }

    History::write().unread = 0;

    state::set_unread(0);
}

// clicar numa notificação: roda a ação padrão do programa (ele mesmo escolhe a aba ou a conversa) e leva o
// foco à janela dele, no workspace em que estiver
pub fn open(id: u32) {
    let entry = History::read().items.iter().find(|entry| entry.id == id).cloned();

    match entry {
        Some(entry) => goto(entry),
        None => Notifications::click(id),
    }
}

pub fn goto(entry: Entry) {
    Notifications::click(entry.id);

    // fora da thread de desenho, para um socket lento não travar a pílula
    thread::spawn(move || {
        // o ícone, quando é um nome e não um caminho, costuma ser o do programa
        let icon = if entry.icon.contains('/') { "" } else { entry.icon.as_str() };

        if !crate::umbriel::focus_app(&[entry.app.as_str(), icon]) {
            crate::log::warn("notify", format!("não achei a janela de {}", entry.app));
        }
    });
}

pub fn remove(id: u32) {
    Notifications::dismiss(id);

    let unread = {
        let mut history = History::write();

        history.items.retain(|entry| entry.id != id);
        history.unread = history.unread.min(history.items.len() as u32);
        history.unread
    };

    state::set_unread(unread);
}

pub fn clear() {
    Notifications::clear();

    {
        let mut history = History::write();

        history.items.clear();
        history.unread = 0;
    }

    state::set_unread(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_markup() {
        assert_eq!(plain("<b>Olá</b> &amp; <i>tchau</i>"), "Olá & tchau");
        assert_eq!(plain("linha 1\nlinha 2"), "linha 1 linha 2");
        assert_eq!(plain("<a href=\"x\">link</a>"), "link");
    }

    #[test]
    fn quiet_hours_wrap_midnight() {
        let (from, to) = (parse_time("22:00").unwrap(), parse_time("07:30").unwrap());

        assert!(in_window(parse_time("23:10").unwrap(), from, to));
        assert!(in_window(parse_time("00:00").unwrap(), from, to));
        assert!(in_window(parse_time("07:29").unwrap(), from, to));
        assert!(!in_window(parse_time("07:30").unwrap(), from, to));
        assert!(!in_window(parse_time("12:00").unwrap(), from, to));
        assert!(in_window(parse_time("22:00").unwrap(), from, to));

        // no mesmo dia
        assert!(in_window(parse_time("13:00").unwrap(), parse_time("12:00").unwrap(), parse_time("14:00").unwrap()));
        assert!(!in_window(parse_time("15:00").unwrap(), parse_time("12:00").unwrap(), parse_time("14:00").unwrap()));
        assert!(!in_window(100, 600, 600));
    }

    #[test]
    fn parses_times() {
        assert_eq!(parse_time("07:05"), Some(425));
        assert_eq!(parse_time(" 7:5 "), Some(425));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("12:60"), None);
        assert_eq!(parse_time("abc"), None);
        assert_eq!(parse_time(""), None);
    }

    #[test]
    fn says_how_long_ago() {
        let now = SystemTime::now();

        assert_eq!(ago(now), "agora");
        assert_eq!(ago(now - Duration::from_secs(300)), "5 min");
        assert_eq!(ago(now - Duration::from_secs(7300)), "2 h");
        assert_eq!(ago(now - Duration::from_secs(200_000)), "2 d");
    }
}
