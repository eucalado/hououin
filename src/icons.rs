// ícones de temas que seguem o esquema de cores (FollowsColorScheme=true, como o YAMIS):
// o SVG traz as cores gravadas num <style id="current-color-scheme">, que o KDE troca na hora de
// desenhar. O amane desenha o arquivo como está, então aqui a troca é feita antes: uma cópia do SVG com
// as cores da pílula vai para o cache e o amane recebe o caminho da cópia.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use std::{env, fs};

use amane::Color;

use crate::theme;

// as cores que as classes .ColorScheme-* podem receber
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Palette {
    text: u32,
    background: u32,
    accent: u32,
    on_accent: u32,
    muted: u32,
    negative: u32,
    neutral: u32,
}

fn pack(color: Color) -> u32 {
    u32::from(color.red()) << 16 | u32::from(color.green()) << 8 | u32::from(color.blue())
}

impl Palette {
    fn current() -> Self {
        Self {
            text: pack(theme::text()),
            background: pack(theme::background()),
            accent: pack(theme::accent()),
            on_accent: pack(theme::on_accent()),
            muted: pack(theme::muted()),
            negative: pack(theme::urgent()),
            neutral: pack(theme::sun()),
        }
    }

    // a cor de uma classe .ColorScheme-<nome>; as que não conheço ficam como o tema as fez
    fn of(&self, name: &str) -> Option<u32> {
        if name.starts_with("Disabled") {
            return Some(self.muted);
        }

        Some(match name {
            "Text" | "ViewText" | "ButtonText" | "WindowText" | "ToolTipText" | "ComplementaryText" => self.text,
            "Background" | "ViewBackground" | "ButtonBackground" | "WindowBackground" | "ToolTipBackground" => self.background,
            "Highlight" | "ViewFocus" | "ButtonFocus" | "ViewHover" | "ButtonHover" => self.accent,
            "HighlightedText" => self.on_accent,
            "NegativeText" => self.negative,
            "NeutralText" => self.neutral,
            _ => return None,
        })
    }
}

// ---- reescrita do SVG ----

// o SVG com as cores da paleta; `None` se não há o que trocar (ou se já está igual)
fn rewrite(svg: &str, palette: &Palette) -> Option<String> {
    let marker = svg.find("id=\"current-color-scheme\"");

    let Some(marker) = marker else {
        return inject(svg, palette);
    };

    let open = svg[..marker].rfind("<style")?;
    let start = open + svg[open..].find('>')? + 1;
    let end = start + svg[start..].find("</style>")?;

    let css = &svg[start..end];

    let mut out = String::with_capacity(css.len());

    for rule in css.split_inclusive('}') {

        out.push_str(&rule_with(rule, palette));
    }

    if out == css {
        return None;
    }

    Some(format!("{}{}{}", &svg[..start], out, &svg[end..]))
}

// uma regra "seletor { declarações }": troca as cores da classe .ColorScheme-<nome>
fn rule_with(rule: &str, palette: &Palette) -> String {
    let Some((selector, body)) = rule.split_once('{') else {
        return rule.to_string();
    };

    let Some(at) = selector.find("ColorScheme-") else {
        return rule.to_string();
    };

    let name: String = selector[at + "ColorScheme-".len()..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();

    let Some(color) = palette.of(&name) else {
        return rule.to_string();
    };

    let mut out = format!("{selector}{{");

    for declaration in body.split_inclusive(';') {

        out.push_str(&declaration_with(declaration, color));
    }

    out
}

// "color:#d8dee9" → "color:#<nova>"; só cor, preenchimento e traço com valor em hexadecimal
fn declaration_with(declaration: &str, color: u32) -> String {
    let Some((property, value)) = declaration.split_once(':') else {
        return declaration.to_string();
    };

    if !matches!(property.trim().trim_start_matches('{'), "color" | "fill" | "stroke") || !value.trim_start().starts_with('#') {
        return declaration.to_string();
    }

    // preserva o que vem depois do valor (o ';' ou o '}')
    let rest: String = value.trim_start().chars().skip_while(|c| *c == '#' || c.is_ascii_hexdigit()).collect();

    format!("{}:#{color:06x}{rest}", property)
}

// o SVG não tem o bloco de cores: usa currentColor ou a classe, então a cor entra num bloco novo
fn inject(svg: &str, palette: &Palette) -> Option<String> {
    if !svg.contains("currentColor") && !svg.contains("ColorScheme-") {
        return None;
    }

    let open = svg.find("<svg")?;
    let end = open + svg[open..].find('>')? + 1;

    // um svg que se fecha ali mesmo não tem nada dentro para colorir
    if svg[..end].ends_with("/>") {
        return None;
    }

    let block = format!(
        "<style id=\"current-color-scheme\" type=\"text/css\">svg{{color:#{text:06x}}}.ColorScheme-Text{{color:#{text:06x}}}</style>",
        text = palette.text
    );

    Some(format!("{}{}{}", &svg[..end], block, &svg[end..]))
}

// ---- tema que segue o esquema ----

// a pasta do tema é a primeira acima do arquivo que tem um index.theme
fn follows(path: &Path) -> bool {
    static CACHE: Mutex<Option<HashMap<PathBuf, bool>>> = Mutex::new(None);

    let Some(root) = path.ancestors().skip(1).find(|dir| dir.join("index.theme").is_file()) else {
        return false;
    };

    let mut cache = CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    *cache.get_or_insert_with(HashMap::new).entry(root.to_path_buf()).or_insert_with(|| {
        fs::read_to_string(root.join("index.theme")).is_ok_and(|text| {
            text.lines().any(|line| {
                let line = line.trim().to_ascii_lowercase().replace(' ', "");

                line == "followscolorscheme=true"
            })
        })
    })
}

// ---- o caminho que o amane recebe ----

type Memo = Mutex<Option<HashMap<(PathBuf, Palette), PathBuf>>>;

static MEMO: Memo = Mutex::new(None);

/*
 * o ícone para mostrar: o mesmo arquivo, ou uma cópia recolorida quando ele é um SVG de um tema que
 * segue o esquema. PNG e o resto passam sem mudar. Barato depois da primeira vez.
 */
pub fn themed(path: &Path) -> PathBuf {
    if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("svg")) {
        return path.to_path_buf();
    }

    let palette = Palette::current();
    let key = (path.to_path_buf(), palette);

    if let Some(found) = MEMO.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get_or_insert_with(HashMap::new).get(&key) {
        return found.clone();
    }

    let made = make(path, &palette).unwrap_or_else(|| path.to_path_buf());

    MEMO.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get_or_insert_with(HashMap::new).insert(key, made.clone());

    made
}

fn make(path: &Path, palette: &Palette) -> Option<PathBuf> {
    if !follows(path) {
        return None;
    }

    let svg = fs::read_to_string(path).ok()?;
    let recolored = rewrite(&svg, palette)?;

    let folder = crate::paths::cache()?.join("icons");

    let mut hash: u64 = 0xcbf29ce484222325;

    for byte in path.to_string_lossy().bytes().chain(recolored.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }

    let copy = folder.join(format!("{hash:016x}.svg"));

    if !copy.is_file() {
        fs::create_dir_all(&folder).ok()?;
        prune(&folder);

        let partial = folder.join(format!("{hash:016x}.parcial"));

        fs::write(&partial, recolored).ok()?;
        fs::rename(&partial, &copy).ok()?;
    }

    Some(copy)
}

// as cópias de paletas antigas somem depois de uma semana (uma vez por execução)
pub(crate) fn prune(folder: &Path) {
    static DONE: std::sync::Once = std::sync::Once::new();

    DONE.call_once(|| {
        let Ok(entries) = fs::read_dir(folder) else { return };

        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|modified| SystemTime::now().duration_since(modified).ok())
                .is_some_and(|age| age > Duration::from_secs(7 * 24 * 3600));

            if old {
                let _ = fs::remove_file(entry.path());
            }
        }
    });
}

// ---- o tema de ícones do usuário (para o tray escolher os arquivos dele primeiro) ----

// o tema do gtk e os que ele herda, do mais próximo ao mais distante
pub fn theme_chain() -> Vec<String> {
    let Some(first) = user_theme() else {
        return Vec::new();
    };

    let home = env::var("HOME").unwrap_or_default();

    let roots = [
        PathBuf::from(format!("{home}/.local/share/icons")),
        PathBuf::from(format!("{home}/.icons")),
        PathBuf::from("/usr/share/icons"),
    ];

    let mut themes = vec![first];
    let mut next = 0;

    while next < themes.len() {
        let current = themes[next].clone();

        next += 1;

        let inherits = roots.iter().find_map(|root| fs::read_to_string(root.join(&current).join("index.theme")).ok());

        let Some(text) = inherits else { continue };

        for line in text.lines() {
            if let Some(list) = line.trim().strip_prefix("Inherits=") {
                for parent in list.split(',').map(str::trim).filter(|name| !name.is_empty()) {
                    if !themes.iter().any(|known| known == parent) {
                        themes.push(parent.to_string());
                    }
                }

                break;
            }
        }
    }

    themes
}

fn user_theme() -> Option<String> {
    let config = crate::paths::config_home()?;

    let settings = fs::read_to_string(config.join("gtk-3.0/settings.ini")).unwrap_or_default();

    for line in settings.lines() {
        if let Some((key, value)) = line.split_once('=')
            && key.trim() == "gtk-icon-theme-name"
            && !value.trim().is_empty()
        {
            return Some(value.trim().to_string());
        }
    }

    let output = std::process::Command::new("dconf")
        .args(["read", "/org/gnome/desktop/interface/icon-theme"])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;

    let text = String::from_utf8(output.stdout).ok()?;
    let theme = text.trim().trim_matches('\'');

    (!theme.is_empty()).then(|| theme.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> Palette {
        Palette { text: 0x112233, background: 0x000001, accent: 0xaa0000, on_accent: 0xffffff, muted: 0x777777, negative: 0xff0000, neutral: 0xffff00 }
    }

    #[test]
    fn replaces_the_scheme_color_only() {
        let svg = r##"<svg><defs><style id="current-color-scheme" type="text/css">.ColorScheme-Text {color:#d8dee9}</style></defs><path class="ColorScheme-Text" fill="currentColor" d="M0 0"/><path fill="#ff0000"/></svg>"##;

        let out = rewrite(svg, &palette()).unwrap();

        assert!(out.contains(".ColorScheme-Text {color:#112233}"));
        assert!(out.contains("fill=\"#ff0000\""));
        assert!(out.contains("d=\"M0 0\""));
    }

    #[test]
    fn maps_several_classes_and_keeps_unknown_ones() {
        let svg = r##"<svg><style id="current-color-scheme">.ColorScheme-Text{color:#111111}.ColorScheme-Highlight{color:#222222}.ColorScheme-Other{color:#333333}</style></svg>"##;

        let out = rewrite(svg, &palette()).unwrap();

        assert!(out.contains(".ColorScheme-Text{color:#112233}"));
        assert!(out.contains(".ColorScheme-Highlight{color:#aa0000}"));
        assert!(out.contains(".ColorScheme-Other{color:#333333}"));
    }

    #[test]
    fn a_plain_colored_svg_is_untouched() {
        assert_eq!(rewrite(r##"<svg width="1"><rect fill="#00ff00"/></svg>"##, &palette()), None);
    }

    #[test]
    fn a_current_color_svg_without_a_block_gets_one() {
        let out = rewrite(r#"<svg width="1"><path fill="currentColor"/></svg>"#, &palette()).unwrap();

        assert!(out.starts_with("<svg width=\"1\"><style"));
        assert!(out.contains("svg{color:#112233}"));
    }

    #[test]
    fn the_same_palette_gives_the_same_output() {
        let svg = r##"<svg><style id="current-color-scheme">.ColorScheme-Text {color:#112233}</style></svg>"##;

        // já está na cor certa: nada a gravar
        assert_eq!(rewrite(svg, &palette()), None);
    }
}
