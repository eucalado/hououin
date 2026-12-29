// exporta as cores da pílula para outros programas. Cada integração é opcional (ajustes → Integrações)
// e só escreve arquivos próprios da pílula; os arquivos dos programas ficam como estão,
// quem usa decide incluir o arquivo gerado (a linha de include está no README)
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use std::{env, fs};

use amane::{Color, Service};

use crate::settings::Settings;
use crate::theme::{self, Colors};

// verde e ciano que o tema da pílula não tem, para as 16 cores de um terminal
const GREEN: Color = Color::rgb(166, 227, 161);
const TEAL: Color = Color::rgb(148, 226, 213);
// os mesmos tons, escuros o bastante para ler sobre um fundo claro
const GREEN_ON_LIGHT: Color = Color::rgb(30, 130, 55);
const TEAL_ON_LIGHT: Color = Color::rgb(10, 120, 125);
const YELLOW_ON_LIGHT: Color = Color::rgb(145, 95, 0);

mod firefox;
mod gtk;
mod luciole;
mod qt;
mod qtct;

// as integrações com o sistema (GTK, Qt/KDE, Firefox) rodam comandos e levam segundos:
// uma de cada vez, para duas exportações seguidas não se atropelarem
static SYSTEM: Mutex<()> = Mutex::new(());

pub fn export() {
    export_files();
    export_system();
}

// GTK, Qt/KDE, Luciole e Firefox: só os que estão ligados, e só mexem em algo quando as cores mudaram
fn export_system() {
    let (gtk, qt, qtct, firefox, luciole) = {
        let settings = Settings::read();

        (
            settings.flag("integration_gtk"),
            settings.flag("integration_qt"),
            settings.flag("integration_qtct"),
            settings.flag("integration_firefox"),
            settings.flag("integration_luciole"),
        )
    };

    if home().is_none() {
        return;
    }

    let _one_at_a_time = SYSTEM.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    // um interruptor desligado desfaz o que ele tinha mudado (sem rastro nosso, não faz nada)
    if !gtk {
        gtk::restore();
    }

    if !qt {
        qt::restore();
    }

    if !luciole {
        luciole::restore();
    }

    if !(gtk || qt || qtct || firefox || luciole) {
        return;
    }

    let colors = theme::exported();

    if gtk {
        gtk::export(&colors);
    }

    if qt {
        qt::export(&colors);
    }

    if qtct {
        qtct::export(&colors);
    }

    if luciole {
        luciole::export(&colors);
    }

    if firefox {
        firefox::export(&colors, crate::wallpaper::Wallpaper::read().current.as_deref());
    }
}

fn export_files() {
    let enabled: Vec<&'static str> = {
        let settings = Settings::read();

        KINDS.iter().copied().filter(|kind| settings.flag(&format!("integration_{kind}"))).collect()
    };

    if enabled.is_empty() {
        return;
    }

    let colors = theme::exported();

    for kind in enabled {
        let Some((path, text)) = render(kind, &colors) else {
            continue;
        };

        // escrever só quando muda: o programa que vigia o arquivo não recarrega à toa
        if write_if_changed(&path, &text) && kind == "kitty" {
            reload_kitty();
        }
    }
}

// o kitty só lê o arquivo incluído ao abrir: um SIGUSR1 faz as janelas já abertas relerem a configuração
fn reload_kitty() {
    if crate::deps::has("pkill") {
        let _ = Command::new("pkill").args(["-USR1", "-x", "kitty"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

const KINDS: [&str; 7] = ["kitty", "foot", "tmux", "btop", "cava", "neovim", "css"];

// ---------- o que as integrações do sistema dividem ----------

fn home_dir() -> PathBuf {
    home().unwrap_or_default()
}

fn config_home() -> String {
    crate::paths::config_home().unwrap_or_else(|| home_dir().join(".config")).display().to_string()
}

fn data_home() -> String {
    crate::paths::data_home().unwrap_or_else(|| home_dir().join(".local/share")).display().to_string()
}

// "#rrggbb"
fn hex(color: Color) -> String {
    let color = opaque(color);

    format!("#{:02x}{:02x}{:02x}", color.red(), color.green(), color.blue())
}

fn opaque(color: Color) -> Color {
    Color::rgb(color.red(), color.green(), color.blue())
}

// `amount` de `b` misturado em `a`
fn mix(a: Color, b: Color, amount: f32) -> Color {
    let part = |from: u8, to: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * amount).round().clamp(0.0, 255.0) as u8;

    Color::rgb(part(a.red(), b.red()), part(a.green(), b.green()), part(a.blue(), b.blue()))
}

// o verde fixo é pastel: em fundo claro escurece para o texto continuar legível
fn green(colors: &Colors) -> Color {
    if is_light(colors) { mix(GREEN, Color::rgb(0, 0, 0), 0.45) } else { GREEN }
}

// o fundo é claro? decide entre "prefer-light" e "prefer-dark"
fn is_light(colors: &Colors) -> bool {
    let background = colors.background;

    let luminance = 0.2126 * f32::from(background.red()) + 0.7152 * f32::from(background.green()) + 0.0722 * f32::from(background.blue());

    luminance > 127.0
}

// o texto que o comando imprimiu; `None` se não existe, falhou ou passou do prazo
fn run(program: &str, args: &[&str], timeout: Duration) -> Option<String> {
    let output = crate::resilient::output(std::process::Command::new(program).args(args), timeout)?;

    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

// escreve só quando muda (o programa que vigia o arquivo não recarrega à toa) e devolve se mudou
fn write_if_changed(path: &Path, text: &str) -> bool {
    if fs::read_to_string(path).ok().as_deref() == Some(text) {
        return false;
    }

    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    // ao lado e renomeado: quem lê nunca vê meio arquivo
    let partial = path.with_extension("parcial");

    if fs::write(&partial, text).is_ok() {
        return fs::rename(&partial, path).is_ok();
    }

    false
}

fn home() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

fn state(name: &str) -> Option<PathBuf> {
    Some(crate::paths::state()?.join(name))
}

// o fundo do terminal é a superfície do tema, com o mesmo tom do shell (roxo no tema roxo), claro ou escuro
fn kitty_background(colors: &Colors) -> Color {
    Color::rgb(colors.surface.red(), colors.surface.green(), colors.surface.blue())
}

// razão de contraste (WCAG) entre duas cores
fn contrast(a: Color, b: Color) -> f32 {
    let luminance = |color: Color| {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;

            if value <= 0.03928 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };

        0.2126 * channel(color.red()) + 0.7152 * channel(color.green()) + 0.0722 * channel(color.blue())
    };

    let (high, low) = (luminance(a).max(luminance(b)), luminance(a).min(luminance(b)));

    (high + 0.05) / (low + 0.05)
}

// escurece a cor, aos poucos e mantendo o tom, até ela ler sobre o fundo (contraste mínimo de 3,2)
fn readable(color: Color, ground: Color) -> Color {
    let mut color = color;

    for _ in 0..24 {
        if contrast(color, ground) >= 3.2 {
            break;
        }

        let darker = |value: u8| (f32::from(value) * 0.93) as u8;

        color = Color::rgb(darker(color.red()), darker(color.green()), darker(color.blue()));
    }

    color
}

// as 16 cores do terminal: preto, vermelho, verde, amarelo, azul, magenta, ciano, branco (e as brilhantes).
// O "preto" e o "preto brilhante" (cinza dos comentários e sugestões) precisam ler sobre o fundo do terminal.
// Sobre fundo escuro: preto um pouco acima do fundo e cinza médio. Sobre fundo claro: as cores viram tons escuros
// dos acentos, o preto é o texto, o cinza é o tom apagado, e o "branco" fica um pouco abaixo do fundo.
fn terminal_palette(colors: &Colors) -> ([Color; 8], [Color; 8]) {
    if is_light(colors) {
        let ground = kitty_background(colors);
        let ink = |color: Color| readable(color, ground);

        let accents = [ink(colors.urgent), ink(GREEN_ON_LIGHT), ink(YELLOW_ON_LIGHT), ink(colors.accent), ink(colors.lavender), ink(TEAL_ON_LIGHT)];

        let normal = [colors.text, accents[0], accents[1], accents[2], accents[3], accents[4], accents[5], colors.hover];
        let bright = [ink(colors.muted), accents[0], accents[1], accents[2], accents[3], accents[4], accents[5], colors.hover];

        return (normal, bright);
    }

    let normal = [colors.hover, colors.urgent, GREEN, colors.sun, colors.accent, colors.lavender, TEAL, colors.text];
    let bright = [colors.muted, colors.urgent, GREEN, colors.sun, colors.accent, colors.lavender, TEAL, colors.text];

    (normal, bright)
}

// o caminho e o texto de cada arquivo gerado
fn render(kind: &str, colors: &Colors) -> Option<(PathBuf, String)> {
    let opaque = |color: Color| Color::rgb(color.red(), color.green(), color.blue());

    let background = opaque(colors.background);
    let surface = colors.surface;

    let (normal, bright) = terminal_palette(colors);

    match kind {
        "kitty" => {
            // o fundo do terminal é a superfície do tema
            let ground = kitty_background(colors);

            let mut text = format!(
                "foreground {}\nbackground {}\nselection_foreground {}\nselection_background {}\ncursor {}\nurl_color {}\n",
                colors.text.hex(),
                ground.hex(),
                ground.hex(),
                colors.accent.hex(),
                colors.accent.hex(),
                colors.accent.hex(),
            );

            for (index, color) in normal.iter().chain(bright.iter()).enumerate() {
                text.push_str(&format!("color{index} {}\n", color.hex()));
            }

            Some((state("hououin-kitty.conf")?, text))
        }
        "foot" => {
            let bare = |color: Color| color.hex().trim_start_matches('#').to_string();

            let mut text = format!(
                "[colors]\nforeground={}\nbackground={}\nselection-foreground={}\nselection-background={}\n",
                bare(colors.text),
                bare(background),
                bare(background),
                bare(colors.accent),
            );

            for (index, color) in normal.iter().enumerate() {
                text.push_str(&format!("regular{index}={}\n", bare(*color)));
            }

            for (index, color) in bright.iter().enumerate() {
                text.push_str(&format!("bright{index}={}\n", bare(*color)));
            }

            Some((state("hououin-foot.ini")?, text))
        }
        "tmux" => Some((
            state("hououin-tmux.conf")?,
            format!(
                "set -g status-style \"bg={},fg={}\"\nset -g pane-border-style \"fg={}\"\nset -g pane-active-border-style \"fg={}\"\n\
                 set -g message-style \"bg={},fg={}\"\nset -g window-status-current-style \"bg={},fg={}\"\n",
                surface.hex(),
                colors.text.hex(),
                colors.hover.hex(),
                colors.accent.hex(),
                colors.hover.hex(),
                colors.text.hex(),
                colors.accent.hex(),
                background.hex(),
            ),
        )),
        "btop" => {
            let line = |key: &str, color: Color| format!("theme[{key}]=\"{}\"\n", color.hex());

            let mut text = String::from("# gerado pela pílula\n");

            for (key, color) in [
                ("main_bg", background),
                ("main_fg", colors.text),
                ("title", colors.text),
                ("hi_fg", colors.accent),
                ("selected_bg", colors.hover),
                ("selected_fg", colors.text),
                ("inactive_fg", colors.muted),
                ("graph_text", colors.text),
                ("meter_bg", colors.hover),
                ("proc_misc", colors.accent),
                ("cpu_box", colors.accent),
                ("mem_box", colors.lavender),
                ("net_box", colors.accent),
                ("proc_box", colors.lavender),
                ("div_line", colors.hover),
                ("temp_start", GREEN),
                ("temp_mid", colors.sun),
                ("temp_end", colors.urgent),
                ("cpu_start", colors.accent),
                ("cpu_mid", colors.lavender),
                ("cpu_end", colors.urgent),
                ("free_start", GREEN),
                ("cached_start", colors.accent),
                ("used_start", colors.sun),
                ("download_start", colors.accent),
                ("upload_start", colors.lavender),
            ] {
                text.push_str(&line(key, color));
            }

            Some((PathBuf::from(config_home()).join("btop/themes/hououin.theme"), text))
        }
        "cava" => Some((
            PathBuf::from(config_home()).join("cava/themes/hououin"),
            format!(
                "# gerado pela pílula\n[color]\ngradient = 1\ngradient_color_1 = '{}'\ngradient_color_2 = '{}'\ngradient_color_3 = '{}'\n",
                colors.accent.hex(),
                colors.lavender.hex(),
                colors.urgent.hex(),
            ),
        )),
        "neovim" => Some((
            state("hououin-palette.lua")?,
            format!(
                "-- gerado pela pílula\nreturn {{\n  background = \"{}\",\n  surface = \"{}\",\n  hover = \"{}\",\n  text = \"{}\",\n  muted = \"{}\",\n  accent = \"{}\",\n  lavender = \"{}\",\n  urgent = \"{}\",\n  sun = \"{}\",\n}}\n",
                background.hex(),
                surface.hex(),
                colors.hover.hex(),
                colors.text.hex(),
                colors.muted.hex(),
                colors.accent.hex(),
                colors.lavender.hex(),
                colors.urgent.hex(),
                colors.sun.hex(),
            ),
        )),
        "css" => Some((
            state("hououin.css")?,
            format!(
                ":root {{\n  --hououin-background: {};\n  --hououin-surface: {};\n  --hououin-hover: {};\n  --hououin-text: {};\n  --hououin-muted: {};\n  --hououin-accent: {};\n  --hououin-lavender: {};\n  --hououin-urgent: {};\n}}\n",
                background.hex(),
                surface.hex(),
                colors.hover.hex(),
                colors.text.hex(),
                colors.muted.hex(),
                colors.accent.hex(),
                colors.lavender.hex(),
                colors.urgent.hex(),
            ),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_renders() {
        let colors = theme::from_seed(Color::rgb(120, 160, 240), false, 1.0, 1.0);

        // sem HOME não há para onde escrever
        if home().is_none() {
            return;
        }

        for kind in KINDS {
            let (path, text) = render(kind, &colors).expect(kind);

            assert!(!text.is_empty());
            assert!(path.to_string_lossy().contains("hououin"));
        }
    }

    #[test]
    fn the_kitty_background_is_the_surface_in_both_modes() {
        for light in [false, true] {
            let colors = theme::from_seed(Color::rgb(160, 90, 220), light, 1.0, 1.0);
            let surface = Color::rgb(colors.surface.red(), colors.surface.green(), colors.surface.blue());

            assert_eq!(kitty_background(&colors).hex(), surface.hex());
            assert_ne!(kitty_background(&colors).hex(), colors.background.hex());
        }
    }

    #[test]
    fn terminal_colors_read_on_the_terminal_background_in_both_modes() {
        for light in [false, true] {
            for seed in [Color::rgb(120, 160, 240), Color::rgb(160, 90, 220), Color::rgb(220, 120, 60), Color::rgb(120, 120, 120)] {
                let colors = theme::from_seed(seed, light, 1.0, 1.0);
                let ground = kitty_background(&colors);
                let (normal, bright) = terminal_palette(&colors);

                // vermelho, verde, amarelo, azul, magenta, ciano, e o cinza dos comentários
                for (index, color) in normal.iter().enumerate().take(7).skip(1) {
                    let ratio = contrast(*color, ground);
                    assert!(ratio >= 3.0, "luz={light} cor{index} contraste {ratio:.2}");
                }

                let ratio = contrast(bright[0], ground);
                assert!(ratio >= 3.0, "luz={light} cinza contraste {ratio:.2}");

                // o "preto" também precisa aparecer
                let ratio = contrast(normal[0], ground);
                assert!(ratio >= 1.15, "luz={light} preto contraste {ratio:.2}");
            }
        }
    }

    #[test]
    fn kitty_has_sixteen_colors() {
        let colors = theme::from_seed(Color::rgb(120, 160, 240), false, 1.0, 1.0);

        if home().is_none() {
            return;
        }

        let (_, text) = render("kitty", &colors).unwrap();

        assert_eq!(text.lines().filter(|line| line.starts_with("color")).count(), 16);
    }
}
