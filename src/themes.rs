// os temas próprios salvos: ~/.config/hououin/themes, uma linha "nome|fundo|superfície|hover|acento|lavanda|texto"
use std::{fs, path::PathBuf};

pub const COLORS: usize = 6;

// os nomes dos campos de cor, na ordem em que ficam no arquivo e na paleta
pub const KEYS: [&str; COLORS] = [
    "custom_background",
    "custom_surface",
    "custom_hover",
    "custom_accent",
    "custom_lavender",
    "custom_text",
];

pub const NAMES: [&str; COLORS] = ["Fundo", "Superfície", "Destaque", "Acento", "Lavanda", "Texto"];

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: String,
    pub colors: [String; COLORS],
}

fn path() -> Option<PathBuf> {
    Some(crate::paths::config()?.join("themes"))
}

pub fn load() -> Vec<Theme> {
    parse(&fs::read_to_string(path().unwrap_or_default()).unwrap_or_default())
}

pub fn find(name: &str) -> Option<Theme> {
    load().into_iter().find(|theme| theme.name == name)
}

// salva (ou troca, se o nome já existe); falha só quando o nome não serve
pub fn save(name: &str, colors: [String; COLORS]) -> Result<(), &'static str> {
    let name = name.trim();

    if name.is_empty() {
        return Err("dê um nome ao tema");
    }

    if name.contains(['|', '\n', ':']) {
        return Err("o nome não pode ter | : nem quebra de linha");
    }

    let mut themes = load();

    themes.retain(|theme| theme.name != name);
    themes.push(Theme { name: name.to_string(), colors });

    let Some(path) = path() else {
        return Err("sem pasta de configuração");
    };

    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    crate::atomic::write(&path, &serialize(&themes)).map_err(|_| "não consegui gravar o arquivo")
}

pub fn remove(name: &str) {
    let mut themes = load();

    themes.retain(|theme| theme.name != name);

    if let Some(path) = path() {
        let _ = crate::atomic::write(&path, &serialize(&themes));
    }
}

fn serialize(themes: &[Theme]) -> String {
    themes.iter().map(|theme| format!("{}|{}\n", theme.name, theme.colors.join("|"))).collect()
}

fn parse(text: &str) -> Vec<Theme> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('|');
            let name = parts.next()?.trim();
            let colors: Vec<String> = parts.map(|part| part.trim().to_string()).collect();

            let colors: [String; COLORS] = colors.try_into().ok()?;

            if name.is_empty() || !colors.iter().all(|color| valid(color)) {
                return None;
            }

            Some(Theme { name: name.to_string(), colors })
        })
        .collect()
}

// "#rrggbb"
pub fn valid(hex: &str) -> bool {
    hex.len() == 7 && hex.starts_with('#') && hex[1..].chars().all(|digit| digit.is_ascii_hexdigit())
}

pub fn hex(red: u8, green: u8, blue: u8) -> String {
    format!("#{red:02x}{green:02x}{blue:02x}")
}

pub fn channels(hex: &str) -> (u8, u8, u8) {
    let part = |from: usize| hex.get(from..from + 2).and_then(|digits| u8::from_str_radix(digits, 16).ok()).unwrap_or(0);

    (part(1), part(3), part(5))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Theme {
        Theme {
            name: String::from("Meu tema"),
            colors: ["#000000", "#111111", "#222222", "#ff0000", "#00ff00", "#ffffff"].map(String::from),
        }
    }

    #[test]
    fn round_trips() {
        let themes = vec![sample()];

        assert_eq!(parse(&serialize(&themes)), themes);
    }

    #[test]
    fn bad_lines_are_skipped() {
        assert!(parse("sem|cores\nnome|#12|#000000|#000000|#000000|#000000|#000000\n").is_empty());
    }

    #[test]
    fn hex_and_channels() {
        assert_eq!(hex(255, 0, 16), "#ff0010");
        assert_eq!(channels("#ff0010"), (255, 0, 16));
        assert!(!valid("ff0010"));
    }
}
