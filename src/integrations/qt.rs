// Qt e KDE: um esquema de cores do KDE, que kate, dolphin e todo programa Qt que use a plataforma
// "kde" (ou o kdeglobals) leem; os que estão abertos são avisados pelo D-Bus.
use std::fs;
use std::path::Path;
use std::time::Duration;

use amane::Color;

use super::{config_home, data_home, green, mix, opaque, run, write_if_changed};
use crate::theme::Colors;

const NAME: &str = "Hououin";

pub fn export(colors: &Colors) {
    let groups = groups(colors);

    let scheme = format!("# gerado pelo hououin\n[General]\nColorScheme={NAME}\nName={NAME}\n\n{groups}");

    let changed_scheme = write_if_changed(Path::new(&format!("{}/color-schemes/{NAME}.colors", data_home())), &scheme);

    let path = format!("{}/kdeglobals", config_home());

    let existing = fs::read_to_string(&path).unwrap_or_default();

    let patched = patched(&existing, &groups);

    // a primeira vez guarda o arquivo que a pessoa tinha
    let backup = format!("{path}.antes-do-hououin");

    if !existing.is_empty() && existing != patched && !Path::new(&backup).exists() {
        let _ = fs::write(&backup, &existing);
    }

    let changed_globals = write_if_changed(Path::new(&path), &patched);

    if changed_scheme || changed_globals {
        // "a paleta mudou" para todo programa KDE/Qt em execução
        run(
            "dbus-send",
            &["--session", "--type=signal", "/KGlobalSettings", "org.kde.KGlobalSettings.notifyChange", "int32:0", "int32:0"],
            Duration::from_secs(3),
        );
    }
}

// o interruptor foi desligado: o kdeglobals que a pessoa tinha volta (a cópia feita na primeira
// exportação) e o esquema nosso sai. Sem cópia (não havia arquivo antes) nada é desfeito
pub fn restore() {
    let path = format!("{}/kdeglobals", config_home());
    let backup = format!("{path}.antes-do-hououin");

    if !put_back(Path::new(&path), Path::new(&backup)) {
        return;
    }

    let _ = fs::remove_file(format!("{}/color-schemes/{NAME}.colors", data_home()));

    run(
        "dbus-send",
        &["--session", "--type=signal", "/KGlobalSettings", "org.kde.KGlobalSettings.notifyChange", "int32:0", "int32:0"],
        Duration::from_secs(3),
    );
}

// a cópia volta ao lugar do arquivo; devolve se havia cópia
fn put_back(path: &Path, backup: &Path) -> bool {
    backup.exists() && fs::rename(backup, path).is_ok()
}

fn rgb(color: Color) -> String {
    let color = opaque(color);

    format!("{},{},{}", color.red(), color.green(), color.blue())
}

fn groups(colors: &Colors) -> String {
    let neutral = mix(opaque(colors.accent), opaque(colors.sun), 0.5);
    let visited = mix(opaque(colors.accent), opaque(colors.muted), 0.4);

    // cada grupo: o fundo, o fundo alternado e o texto; o resto vale para todos
    let group = |name: &str, background: Color, alternate: Color, text: Color| {
        format!(
            "[Colors:{name}]\nBackgroundAlternate={}\nBackgroundNormal={}\nDecorationFocus={}\nDecorationHover={}\n\
             ForegroundActive={}\nForegroundInactive={}\nForegroundLink={}\nForegroundNegative={}\nForegroundNeutral={}\n\
             ForegroundNormal={}\nForegroundPositive={}\nForegroundVisited={}\n\n",
            rgb(alternate),
            rgb(background),
            rgb(colors.accent),
            rgb(colors.accent),
            rgb(colors.accent),
            rgb(colors.muted),
            rgb(colors.accent),
            rgb(colors.urgent),
            rgb(neutral),
            rgb(text),
            rgb(green(colors)),
            rgb(visited),
        )
    };

    let mut text = String::new();

    text.push_str(&group("View", colors.background, colors.surface, colors.text));
    text.push_str(&group("Window", colors.surface, colors.background, colors.text));
    text.push_str(&group("Button", colors.hover, colors.surface, colors.text));
    text.push_str(&group("Selection", colors.accent, colors.accent, colors.on_accent));
    text.push_str(&group("Tooltip", colors.surface, colors.background, colors.text));
    text.push_str(&group("Complementary", colors.background, colors.surface, colors.text));
    text.push_str(&group("Header", colors.surface, colors.background, colors.text));

    text.push_str(
        "[ColorEffects:Disabled]\nColor=112,111,110\nColorAmount=0\nColorEffect=0\nContrastAmount=0.65\nContrastEffect=1\nIntensityAmount=0.1\nIntensityEffect=2\n\n\
         [ColorEffects:Inactive]\nChangeSelectionColor=true\nColor=112,111,110\nColorAmount=0.025\nColorEffect=2\nContrastAmount=0.1\nContrastEffect=2\nEnable=false\nIntensityAmount=0\nIntensityEffect=0\n\n",
    );

    text.push_str(&format!(
        "[WM]\nactiveBackground={}\nactiveForeground={}\ninactiveBackground={}\ninactiveForeground={}\n",
        rgb(colors.surface),
        rgb(colors.text),
        rgb(colors.background),
        rgb(colors.muted),
    ));

    text
}

/*
 * o kdeglobals com os grupos de cor trocados pelos nossos e o nome do esquema posto;
 * todo o resto do arquivo fica como a pessoa deixou
 */
fn patched(existing: &str, groups: &str) -> String {
    let mut kept = String::new();
    let mut skipping = false;
    let mut in_general = false;
    let mut named = false;

    for line in existing.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with('[') {
            skipping = trimmed.starts_with("[Colors:") || trimmed.starts_with("[ColorEffects:") || trimmed == "[WM]";
            in_general = trimmed == "[General]";
        }

        if skipping {
            continue;
        }

        if in_general && trimmed.starts_with("ColorScheme=") {
            kept.push_str(&format!("ColorScheme={NAME}\n"));
            named = true;

            continue;
        }

        kept.push_str(line);
        kept.push('\n');

        // um [General] sem o nome ganha a linha logo abaixo
        if trimmed == "[General]" && !existing.contains("ColorScheme=") {
            kept.push_str(&format!("ColorScheme={NAME}\n"));
            named = true;
        }
    }

    if !named {
        kept.push_str(&format!("\n[General]\nColorScheme={NAME}\n"));
    }

    format!("{}\n\n{groups}", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patching_keeps_other_groups_and_is_stable() {
        let old = "[General]\nColorScheme=BreezeDark\nfixed=Hack\n\n[Colors:View]\nBackgroundNormal=1,2,3\n\n[Icons]\nTheme=breeze\n\n[WM]\nactiveBackground=9,9,9\n";

        let once = patched(old, "[Colors:View]\nX=1\n\n");

        assert!(once.contains("ColorScheme=Hououin"));
        assert!(once.contains("fixed=Hack") && once.contains("[Icons]\nTheme=breeze"));
        assert!(!once.contains("BackgroundNormal=1,2,3") && !once.contains("activeBackground=9"));
        assert_eq!(once.matches("[Colors:View]").count(), 1);

        // aplicar de novo não muda nada
        assert_eq!(patched(&once, "[Colors:View]\nX=1\n\n"), once);
    }

    #[test]
    fn restoring_puts_the_original_back() {
        let folder = std::env::temp_dir().join(format!("hououin-qt-{}", std::process::id()));
        let _ = fs::create_dir_all(&folder);

        let (path, backup) = (folder.join("kdeglobals"), folder.join("kdeglobals.antes-do-hououin"));

        // sem cópia não há o que desfazer
        fs::write(&path, "gerado").unwrap();
        assert!(!put_back(&path, &backup));
        assert_eq!(fs::read_to_string(&path).unwrap(), "gerado");

        fs::write(&backup, "original").unwrap();
        assert!(put_back(&path, &backup));
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        assert!(!backup.exists());

        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_file_without_general_gets_one() {
        assert!(patched("", "").contains("[General]\nColorScheme=Hououin"));
    }
}
