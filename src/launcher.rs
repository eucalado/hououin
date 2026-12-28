// busca e abertura de aplicativos
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::{env, fs, thread};

use amane::{Apps, DesktopApp, Service};

use crate::settings::Settings;

// sem acentos e em minúsculas, para "calc" achar "Cálculo"
fn simplify(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

// quanto menor, melhor; `None` não entra na lista
fn rank(query: &str, name: &str, description: &str) -> Option<u8> {
    let query = simplify(query.trim());
    let name = simplify(name);

    if name.starts_with(&query) {
        Some(0)
    } else if name.split_whitespace().any(|word| word.starts_with(&query)) {
        Some(1)
    } else if name.contains(&query) {
        Some(2)
    } else {
        simplify(description).contains(&query).then_some(3)
    }
}

// os comandos da pílula, escritos depois de ">"
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Settings,
    Colors,
    Wallpaper,
    Mixer,
    Lock,
    Session,
}

// nome digitado, texto mostrado e o ajuste que o liga ou desliga
const COMMANDS: [(Verb, &str, &str, &str); 6] = [
    (Verb::Settings, "settings", "Abrir ajustes", "command_settings"),
    (Verb::Colors, "colors", "Abrir cores", "command_colors"),
    (Verb::Wallpaper, "wallpaper", "Escolher papel de parede", "command_wallpaper"),
    (Verb::Mixer, "mixer", "Abrir o mixer de som", "command_mixer"),
    (Verb::Lock, "lock", "Bloquear a tela", "command_lock"),
    (Verb::Session, "session", "Menu de sessão", "command_session"),
];

// os comandos ligados que combinam com o que foi digitado depois do ">"
pub fn commands(query: &str) -> Vec<Verb> {
    let Some(rest) = query.trim().strip_prefix('>') else {
        return Vec::new();
    };

    let rest = simplify(rest.trim());
    let settings = Settings::read();

    if !settings.flag("launcher_commands") {
        return Vec::new();
    }

    COMMANDS
        .iter()
        .filter(|(_, name, _, key)| settings.flag(key) && name.starts_with(&rest))
        .map(|(command, ..)| *command)
        .collect()
}

pub fn describe(command: Verb) -> &'static str {
    COMMANDS
        .iter()
        .find(|(candidate, ..)| *candidate == command)
        .map_or("", |(_, _, text, _)| text)
}

// com ">" e o modo de comandos ligado, a lista são os comandos em vez dos aplicativos
pub fn command(query: &str) -> bool {
    query.trim_start().starts_with('>') && Settings::read().flag("launcher_commands")
}

// "!comando": o que vem depois do "!" roda no shell do usuário (`sh -c`), solto da pílula
pub fn shell(query: &str) -> Option<&str> {
    query.trim_start().strip_prefix('!').map(str::trim)
}

pub fn run_shell(text: &str) {
    if text.is_empty() {
        return;
    }

    spawn("comando", text);
}

// `setsid` solta o programa da pill, para ele não fechar quando ela reinicia
fn spawn(name: &str, exec: &str) {
    let child = Command::new("setsid").args(["-f", "sh", "-c", exec]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();

    match child {
        Ok(mut child) => {
            thread::spawn(move || child.wait());
        }
        Err(error) => crate::log::warn("launcher", format!("não abri {name}: {error}")),
    }
}

// ---------- quantas vezes cada aplicativo foi aberto por aqui ----------

// o programa é reconhecido pelo comando que o abre; guardado em ~/.local/state/hououin/launches
static USES: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();

fn uses_file() -> Option<PathBuf> {
    Some(crate::paths::state()?.join("launches"))
}

fn uses() -> &'static Mutex<HashMap<String, u32>> {
    USES.get_or_init(|| {
        // uma linha por programa: "contagem comando"
        let text = uses_file().and_then(|path| fs::read_to_string(path).ok()).unwrap_or_default();

        let map = text
            .lines()
            .filter_map(|line| {
                let (count, exec) = line.split_once(' ')?;

                Some((exec.to_string(), count.parse().ok()?))
            })
            .collect();

        Mutex::new(map)
    })
}

fn save(map: &HashMap<String, u32>) {
    let Some(path) = uses_file() else {
        return;
    };

    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    let text: String = map.iter().map(|(exec, count)| format!("{count} {exec}\n")).collect();

    let _ = crate::atomic::write(&path, &text);
}

fn count_of(app: &DesktopApp) -> u32 {
    uses().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(app.exec()).copied().unwrap_or(0)
}

// apaga o histórico de uso (o botão nos ajustes)
pub fn forget_uses() {
    let mut map = uses().lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    map.clear();
    save(&map);
}

// ---- categorias ----

// os grupos da fileira de ícones; o primeiro é "todos"
pub const GROUPS: [&str; 9] = ["Todos", "Internet", "Mídia", "Áudio", "Texto e escritório", "Desenvolvimento", "Gráficos", "Jogos", "Sistema"];

static GROUP: AtomicUsize = AtomicUsize::new(0);

pub fn group() -> usize {
    GROUP.load(Ordering::Relaxed)
}

pub fn set_group(index: usize) {
    GROUP.store(index.min(GROUPS.len() - 1), Ordering::Relaxed);
}

// em quais grupos cai uma lista de categorias do .desktop (um bit por grupo)
fn groups_of(categories: &str) -> u16 {
    let mut bits = 0;

    for category in categories.split(';') {
        let group: &[usize] = match category {
            "Network" | "WebBrowser" | "Email" | "Chat" | "InstantMessaging" | "FileTransfer" | "P2P" | "IRCClient" => &[1],
            "Video" | "TV" | "AudioVideo" | "Player" => &[2],
            "Audio" | "Music" | "Midi" | "Mixer" | "Recorder" => &[3],
            "Office" | "TextEditor" | "WordProcessor" | "Spreadsheet" | "Presentation" | "Calendar" | "ContactManagement" => &[4],
            "Development" | "IDE" | "Debugger" | "RevisionControl" | "WebDevelopment" => &[5],
            "Graphics" | "Photography" | "2DGraphics" | "3DGraphics" | "RasterGraphics" | "VectorGraphics" => &[6],
            "Game" => &[7],
            "System" | "Settings" | "Utility" | "TerminalEmulator" | "FileManager" | "Monitor" | "PackageManager" | "Archiving" => &[8],
            _ => &[],
        };

        for &index in group {
            bits |= 1 << index;
        }
    }

    // um programa de áudio puro não é "mídia" de vídeo
    if bits & (1 << 3) != 0 && !categories.split(';').any(|c| matches!(c, "Video" | "TV")) {
        bits &= !(1 << 2);
    }

    bits
}

// nome do programa → grupos, lido dos .desktop (o amane não entrega as categorias)
fn table() -> &'static HashMap<String, u16> {
    static TABLE: OnceLock<HashMap<String, u16>> = OnceLock::new();

    TABLE.get_or_init(|| {
        let home = env::var("HOME").unwrap_or_default();

        let data_home = env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
        let data_dirs = env::var("XDG_DATA_DIRS").unwrap_or_else(|_| String::from("/usr/local/share:/usr/share"));

        let mut folders = vec![data_home];

        folders.extend(data_dirs.split(':').filter(|dir| !dir.is_empty()).map(str::to_string));
        folders.push(String::from("/var/lib/flatpak/exports/share"));
        folders.push(format!("{home}/.local/share/flatpak/exports/share"));

        let mut table = HashMap::new();

        for folder in folders {
            let Ok(entries) = fs::read_dir(format!("{folder}/applications")) else { continue };

            for entry in entries.flatten() {
                let path = entry.path();

                if path.extension().is_none_or(|extension| extension != "desktop") {
                    continue;
                }

                let Ok(text) = fs::read_to_string(&path) else { continue };

                let (mut name, mut categories, mut inside) = (None, None, false);

                for line in text.lines() {
                    let line = line.trim();

                    if line.starts_with('[') {
                        // só vale a seção principal
                        if inside {
                            break;
                        }

                        inside = line == "[Desktop Entry]";
                    } else if inside && let Some(value) = line.strip_prefix("Name=") {
                        name.get_or_insert(value.to_string());
                    } else if inside && let Some(value) = line.strip_prefix("Categories=") {
                        categories.get_or_insert(value.to_string());
                    }
                }

                if let (Some(name), Some(categories)) = (name, categories) {
                    table.entry(name).or_insert_with(|| groups_of(&categories));
                }
            }
        }

        table
    })
}

fn in_group(app: &DesktopApp, group: usize) -> bool {
    group == 0 || table().get(app.name()).is_some_and(|bits| bits & (1 << group) != 0)
}

// os grupos que têm algum programa (o "todos" sempre)
pub fn groups_available() -> Vec<usize> {
    let apps = Apps::read();

    (0..GROUPS.len()).filter(|&group| group == 0 || apps.list().iter().any(|app| in_group(app, group))).collect()
}

// o formato do menu de aplicativos: lista (padrão) ou grade só de ícones
pub const GRID_COLUMNS: usize = 6;

pub fn grid() -> bool {
    Settings::read().text("launcher_layout") == "grid"
}

// a seta para baixo na grade desce pela coluna e, no fim dela, passa ao começo da próxima; a seta para
// cima faz o caminho de volta (do alto de uma coluna ao pé da anterior). Nas pontas, fica onde está
pub fn grid_step(selected: usize, count: usize, down: bool) -> usize {
    let column = selected % GRID_COLUMNS;

    if down {
        if selected + GRID_COLUMNS < count {
            return selected + GRID_COLUMNS;
        }

        return if column + 1 < GRID_COLUMNS && column + 1 < count { column + 1 } else { selected };
    }

    if selected >= GRID_COLUMNS {
        return selected - GRID_COLUMNS;
    }

    if column == 0 {
        return selected;
    }

    // o último item da coluna anterior
    let previous = column - 1;

    previous + GRID_COLUMNS * ((count - 1 - previous) / GRID_COLUMNS)
}

// a primeira linha da grade que aparece: a janela acompanha a seleção, como na lista
pub fn first_row(selected: usize, rows_shown: usize) -> usize {
    (selected / GRID_COLUMNS).saturating_sub(rows_shown.saturating_sub(1))
}

pub fn search(query: &str) -> Vec<DesktopApp> {
    let apps = Apps::read();

    // um grupo que sumiu (programa desinstalado) volta para "todos" em vez de mostrar uma lista vazia
    let group = group();

    let mut found: Vec<(u8, &DesktopApp)> = apps
        .list()
        .iter()
        .filter(|app| in_group(app, group))
        .filter_map(|app| {
            rank(query, app.name(), app.description().unwrap_or_default()).map(|r| (r, app))
        })
        .collect();

    // a lista já vem em ordem alfabética, e a ordenação mantém isso; "mais usados" põe
    // quem foi aberto mais vezes primeiro, dentro de cada grau de combinação
    if Settings::read().text("launcher_sort") == "frequent" {
        found.sort_by_key(|(rank, app)| (*rank, std::cmp::Reverse(count_of(app))));
    } else {
        found.sort_by_key(|(rank, _)| *rank);
    }

    found.into_iter().map(|(_, app)| app.clone()).collect()
}

pub fn launch(app: &DesktopApp) {
    {
        let mut map = uses().lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        *map.entry(app.exec().to_string()).or_insert(0) += 1;

        save(&map);
    }

    spawn(app.name(), app.exec());
}

#[cfg(test)]
mod tests {
    #[test]
    fn grid_arrows_run_down_the_columns() {
        // 14 apps: duas linhas cheias e uma de duas (colunas 0 e 1 têm 3 itens; as outras, 2)
        assert_eq!(super::grid_step(0, 14, true), 6);
        assert_eq!(super::grid_step(6, 14, true), 12);
        // o pé da coluna 0 passa ao alto da coluna 1
        assert_eq!(super::grid_step(12, 14, true), 1);
        // o pé da coluna 2 (índice 8) passa ao alto da coluna 3
        assert_eq!(super::grid_step(8, 14, true), 3);
        // a última coluna não tem para onde ir
        assert_eq!(super::grid_step(11, 14, true), 11);
        // com poucos apps, a coluna seguinte pode nem existir
        assert_eq!(super::grid_step(2, 3, true), 2);

        // para cima: de volta pela coluna e, no alto, ao pé da anterior
        assert_eq!(super::grid_step(12, 14, false), 6);
        assert_eq!(super::grid_step(1, 14, false), 12);
        assert_eq!(super::grid_step(3, 14, false), 8);
        assert_eq!(super::grid_step(0, 14, false), 0);
    }

    #[test]
    fn grid_window_follows_the_selection() {
        assert_eq!(super::first_row(0, 3), 0);
        assert_eq!(super::first_row(17, 3), 0);
        assert_eq!(super::first_row(18, 3), 1);
        assert_eq!(super::first_row(60, 3), 8);
    }

    use super::*;

    #[test]
    fn bang_runs_a_shell_command() {
        assert_eq!(shell("!ls -l"), Some("ls -l"));
        assert_eq!(shell("  ! htop "), Some("htop"));
        assert_eq!(shell("!"), Some(""));
        assert_eq!(shell("firefox"), None);
        assert_eq!(shell(">lock"), None);
    }

    #[test]
    fn better_matches_come_first() {
        assert_eq!(rank("calc", "Cálculo", ""), Some(0));
        assert_eq!(rank("code", "Visual Studio Code", ""), Some(1));
        assert_eq!(rank("fox", "Firefox", ""), Some(2));
        assert_eq!(rank("web", "Brave", "Navegador Web"), Some(3));
        assert_eq!(rank("zzz", "Brave", ""), None);
    }
}
