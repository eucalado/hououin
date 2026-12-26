// o que o MPRIS tem além de tocar/pausar/pular: aleatório, repetir, lista de reprodução e curtir.
// Tudo por D-Bus (o amane só expõe o básico). As leituras vêm de uma thread que só roda enquanto o
// player está à vista, para a interface nunca esperar o D-Bus.
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, Once};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use amane::{Argument, Bus};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const TRACKLIST: &str = "org.mpris.MediaPlayer2.TrackList";

#[derive(Clone, Default, PartialEq)]
pub struct Track {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Default, PartialEq)]
pub struct Extra {
    pub player: String,
    // None: o player não tem a propriedade
    pub shuffle: Option<bool>,
    // "None", "Track" ou "Playlist"
    pub repeat: Option<String>,
    // vazia quando o player não expõe a lista (a maioria não expõe)
    pub tracks: Vec<Track>,
}

static CACHE: Mutex<Option<Extra>> = Mutex::new(None);
static WANT: Mutex<String> = Mutex::new(String::new());
static VIEWED: AtomicU64 = AtomicU64::new(0);
static START: Once = Once::new();
static LIST: AtomicBool = AtomicBool::new(false);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64)
}

// a lista de reprodução está no lugar do título?
pub fn list_open() -> bool {
    LIST.load(Ordering::Relaxed)
}

pub fn toggle_list() {
    LIST.fetch_xor(true, Ordering::Relaxed);

    amane::request_frame();
}

// o estado do player; chamado a cada desenho, barato
pub fn extra(player: &str) -> Extra {
    *WANT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = player.to_string();

    let first = VIEWED.swap(now(), Ordering::Relaxed) == 0;

    START.call_once(|| {
        thread::spawn(poll);
    });

    if first {
        // a primeira leitura não espera o segundo da thread
        refresh(player);
    }

    match CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone() {
        Some(extra) if extra.player == player => extra,
        _ => Extra { player: player.to_string(), ..Extra::default() },
    }
}

fn poll() {
    loop {
        thread::sleep(Duration::from_millis(1200));

        // só enquanto alguém olha
        if now().saturating_sub(VIEWED.load(Ordering::Relaxed)) > 3000 {
            continue;
        }

        let player = WANT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();

        if !player.is_empty() && refresh(&player) {
            amane::request_frame();
        }
    }
}

// lê tudo e guarda; `true` se mudou
fn refresh(player: &str) -> bool {
    let bus = Bus::session();

    let shuffle = match bus.property(player, PATH, PLAYER, "Shuffle") {
        amane::Value::Bool(on) => Some(on),
        _ => None,
    };

    let repeat = match bus.property(player, PATH, PLAYER, "LoopStatus") {
        amane::Value::Text(text) if !text.is_empty() => Some(text),
        _ => None,
    };

    let ids: Vec<String> = bus
        .property(player, PATH, TRACKLIST, "Tracks")
        .list()
        .iter()
        .map(|id| id.text().to_string())
        .filter(|id| !id.is_empty())
        .collect();

    let mut guard = CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    let known = guard.as_ref().filter(|extra| extra.player == player);

    // os títulos só se pedem quando a lista muda
    let tracks = match known {
        Some(extra) if extra.tracks.iter().map(|track| &track.id).eq(ids.iter()) => extra.tracks.clone(),
        _ => {
            drop(guard);

            let tracks = titles(player, &ids);

            guard = CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

            tracks
        }
    };

    let next = Extra { player: player.to_string(), shuffle, repeat, tracks };

    let changed = guard.as_ref() != Some(&next);

    *guard = Some(next);

    changed
}

// os títulos de uma lista de faixas (o amane não sabe mandar uma lista de caminhos; o busctl sabe)
fn titles(player: &str, ids: &[String]) -> Vec<Track> {
    if ids.is_empty() {
        return Vec::new();
    }

    let mut command = Command::new("busctl");

    command
        .args(["--user", "--json=short", "call", player, PATH, TRACKLIST, "GetTracksMetadata", "ao"])
        .arg(ids.len().to_string())
        .args(ids);

    let output = command.output().ok().filter(|output| output.status.success());

    let text = output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();

    // cada faixa traz "xesam:title":{"type":"s","data":"..."} na ordem que foi pedida
    let mut titles = Vec::new();

    for piece in text.split("\"xesam:title\"").skip(1) {
        titles.push(first_string(piece));
    }

    ids.iter()
        .enumerate()
        .map(|(index, id)| Track { id: id.clone(), title: titles.get(index).cloned().unwrap_or_default() })
        .collect()
}

// o texto de "data":"..." logo depois do ponto, com as aspas escapadas do JSON
fn first_string(piece: &str) -> String {
    let Some(rest) = piece.split("\"data\":\"").nth(1) else {
        return String::new();
    };

    let mut text = String::new();
    let mut chars = rest.chars();

    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => text.push(' '),
                Some(other) => text.push(other),
                None => break,
            },
            other => text.push(other),
        }
    }

    text
}

pub fn toggle_shuffle(player: &str) {
    let on = Bus::session().property(player, PATH, PLAYER, "Shuffle");

    if let amane::Value::Bool(on) = on {
        Bus::session().set_property(player, PATH, PLAYER, "Shuffle", Argument::Bool(!on));
    }

    refresh(player);
    amane::request_frame();
}

// nenhum → lista → faixa → nenhum
pub fn cycle_repeat(player: &str) {
    let now = Bus::session().property(player, PATH, PLAYER, "LoopStatus");

    let next = match now.text() {
        "None" => "Playlist",
        "Playlist" => "Track",
        _ => "None",
    };

    Bus::session().set_property(player, PATH, PLAYER, "LoopStatus", Argument::Text(next.to_string()));

    refresh(player);
    amane::request_frame();
}

pub fn go_to(player: &str, id: &str) {
    Bus::session().call(player, PATH, TRACKLIST, "GoTo", &[Argument::Path(id.to_string())]);
}

// ---- curtir: uma marcação do hououin (o MPRIS não tem curtir) ----

fn liked_file() -> Option<PathBuf> {
    Some(crate::paths::state()?.join("liked"))
}

fn key(title: &str, artist: &str) -> String {
    format!("{artist} — {title}").replace('\n', " ")
}

fn load() -> HashSet<String> {
    liked_file().and_then(|path| fs::read_to_string(path).ok()).map(|text| text.lines().map(str::to_string).collect()).unwrap_or_default()
}

pub fn liked(title: &str, artist: &str) -> bool {
    load().contains(&key(title, artist))
}

pub fn toggle_like(title: &str, artist: &str) {
    let Some(path) = liked_file() else { return };

    let mut all = load();
    let key = key(title, artist);

    if !all.remove(&key) {
        all.insert(key);
    }

    let mut lines: Vec<_> = all.into_iter().collect();

    lines.sort();

    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    let partial = path.with_extension("parcial");

    if fs::write(&partial, lines.join("\n") + "\n").is_ok() {
        let _ = fs::rename(partial, path);
    }

    amane::request_frame();
}

#[cfg(test)]
mod tests {
    use super::first_string;

    #[test]
    fn titles_are_read_in_order() {
        let text = r#"{"data":[[{"xesam:title":{"type":"s","data":"Um \"bom\" som"}},{"xesam:title":{"type":"s","data":"Dois"}}]]}"#;

        let found: Vec<String> = text.split("\"xesam:title\"").skip(1).map(first_string).collect();

        assert_eq!(found, ["Um \"bom\" som", "Dois"]);
    }
}
