// qt5ct e qt6ct: um arquivo de paleta em ~/.config/qt{5,6}ct/colors/hououin.conf.
// A pessoa escolhe "hououin" na aba Paleta (com "Personalizar paleta" marcado); nada é escolhido sozinho.
use std::path::Path;

use amane::Color;

use super::{config_home, hex, mix, opaque, write_if_changed};
use crate::theme::Colors;

pub fn export(colors: &Colors) {
    let text = scheme(colors);

    for tool in ["qt5ct", "qt6ct"] {
        write_if_changed(Path::new(&format!("{}/{tool}/colors/hououin.conf", config_home())), &text);
    }
}

// "#aarrggbb", a ordem que o Qt usa
fn argb(color: Color) -> String {
    format!("#ff{}", &hex(color)[1..])
}

fn scheme(colors: &Colors) -> String {
    let [text, surface, background, hover, accent, on_accent, muted] =
        [colors.text, colors.surface, colors.background, colors.hover, colors.accent, colors.on_accent, colors.muted].map(opaque);

    let white = Color::rgb(255, 255, 255);
    let black = Color::rgb(0, 0, 0);

    let visited = mix(accent, muted, 0.4);

    // os 21 papéis do QPalette, na ordem do Qt; `ink` é a cor do texto, que o estado desativado apaga
    let roles = |ink: Color, placeholder: Color| -> String {
        [
            ink,                     // WindowText
            hover,                   // Button
            mix(hover, white, 0.25), // Light
            mix(hover, white, 0.12), // Midlight
            mix(hover, black, 0.40), // Dark
            mix(hover, black, 0.20), // Mid
            ink,                     // Text
            white,                   // BrightText
            ink,                     // ButtonText
            background,              // Base
            surface,                 // Window
            black,                   // Shadow
            accent,                  // Highlight
            on_accent,               // HighlightedText
            accent,                  // Link
            visited,                 // LinkVisited
            surface,                 // AlternateBase
            surface,                 // NoRole
            surface,                 // ToolTipBase
            text,                    // ToolTipText
            placeholder,             // PlaceholderText
        ]
        .map(argb)
        .join(", ")
    };

    let active = roles(text, muted);
    let disabled = roles(muted, muted);

    format!("# gerado pelo hououin\n[ColorScheme]\nactive_colors={active}\ninactive_colors={active}\ndisabled_colors={disabled}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_states_of_twenty_one_colors() {
        let colors = crate::theme::from_seed(Color::rgb(120, 160, 240), false, 1.0, 1.0);

        let text = scheme(&colors);

        for key in ["active_colors=", "inactive_colors=", "disabled_colors="] {
            let line = text.lines().find(|line| line.starts_with(key)).unwrap();

            let list = line.trim_start_matches(key);

            assert_eq!(list.split(", ").count(), 21);
            assert!(list.split(", ").all(|color| color.len() == 9 && color.starts_with("#ff")));
        }
    }
}
