// Luciole (gerenciador de arquivos): ~/.config/luciole/colors.toml, que ele relê sozinho quando muda.
// O Noctalia tem um modelo que escreve o mesmo arquivo: o que havia antes fica em
// `colors.toml.antes-do-hououin` e volta quando o interruptor é desligado.
use std::fs;
use std::path::Path;

use amane::Color;

use super::{config_home, contrast, hex, is_light, mix, opaque, write_if_changed};
use crate::theme::Colors;

const MARKER: &str = "# gerado pelo hououin";

fn path() -> String {
    format!("{}/luciole/colors.toml", config_home())
}

pub fn export(colors: &Colors) {
    let path = path();
    let backup = format!("{path}.antes-do-hououin");

    // a primeira vez guarda o arquivo que a pessoa (ou o Noctalia) tinha
    if let Ok(existing) = fs::read_to_string(&path)
        && !existing.starts_with(MARKER)
        && !Path::new(&backup).exists()
    {
        let _ = fs::write(&backup, existing);
    }

    write_if_changed(Path::new(&path), &palette(colors));
}

// o interruptor foi desligado: o arquivo de antes volta; se não havia nenhum, o nosso sai
// (o Luciole volta à paleta que ele traz)
pub fn restore() {
    let path = path();

    put_back(Path::new(&path), Path::new(&format!("{path}.antes-do-hououin")));
}

fn put_back(path: &Path, backup: &Path) {
    if backup.exists() {
        let _ = fs::rename(backup, path);
    } else if fs::read_to_string(path).is_ok_and(|text| text.starts_with(MARKER)) {
        let _ = fs::remove_file(path);
    }
}

// preto ou branco, o que ler melhor sobre a cor
fn ink(ground: Color) -> Color {
    let dark = Color::rgb(24, 24, 37);
    let light = Color::rgb(255, 255, 255);

    if contrast(dark, ground) >= contrast(light, ground) { dark } else { light }
}

// os 28 papéis do Luciole; o que o hououin não tem (os "container") sai da mistura do fundo com a cor
fn palette(colors: &Colors) -> String {
    let [background, surface, card, hover, text, muted, accent, lavender, sun, urgent] = [
        colors.background,
        colors.surface,
        colors.card,
        colors.hover,
        colors.text,
        colors.muted,
        colors.accent,
        colors.lavender,
        colors.sun,
        colors.urgent,
    ]
    .map(opaque);

    let black = Color::rgb(0, 0, 0);

    let mut roles: Vec<(String, Color)> = Vec::new();

    let mut group = |name: &str, color: Color, on: Color| {
        let container = mix(surface, color, 0.3);

        roles.push((name.to_string(), color));
        roles.push((format!("on_{name}"), on));
        roles.push((format!("{name}_container"), container));
        roles.push((format!("on_{name}_container"), ink(container)));
    };

    group("primary", accent, opaque(colors.on_accent));
    group("secondary", lavender, ink(lavender));
    group("tertiary", sun, ink(sun));
    group("error", urgent, ink(urgent));

    roles.extend([
        ("surface".to_string(), background),
        ("on_surface".to_string(), text),
        ("on_surface_variant".to_string(), muted),
        ("surface_container_low".to_string(), mix(background, surface, 0.5)),
        ("surface_container".to_string(), surface),
        ("surface_container_high".to_string(), card),
        ("surface_container_highest".to_string(), hover),
        ("outline_variant".to_string(), mix(background, text, 0.2)),
        ("shadow".to_string(), black),
        ("scrim".to_string(), black),
        ("hover".to_string(), hover),
        ("on_hover".to_string(), text),
    ]);

    let body: String = roles.iter().map(|(name, color)| format!("{name} = \"{}\"\n", hex(*color))).collect();

    // [colors] vale no modo automático; a tabela do mesmo modo, quando a pessoa fixa claro ou escuro
    let mode = if is_light(colors) { "light" } else { "dark" };

    format!("{MARKER}\n# [colors] segue o hououin; [{mode}] vale quando o esquema de cores do Luciole é fixado em {mode}.\n\n[colors]\n{body}\n[{mode}]\n{body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(light: bool) -> String {
        palette(&crate::theme::from_seed(Color::rgb(120, 160, 240), light, 1.0, 1.0))
    }

    #[test]
    fn has_the_twenty_eight_roles_in_two_tables() {
        for light in [false, true] {
            let text = text(light);
            let mode = if light { "[light]" } else { "[dark]" };

            assert!(text.starts_with(MARKER));
            assert!(text.contains("[colors]\n") && text.contains(&format!("\n{mode}\n")));

            let values: Vec<&str> = text.lines().filter(|line| line.contains(" = ")).collect();

            assert_eq!(values.len(), 56);

            for line in values {
                let value = line.split(" = ").nth(1).unwrap();

                assert!(value.len() == 9 && value.starts_with("\"#") && value.ends_with('"'), "{line}");
            }

            let names: Vec<&str> = text.lines().filter_map(|line| line.split(" = ").next().filter(|_| line.contains(" = "))).collect();
            let first = &names[..28];

            assert!(first.iter().all(|name| first.iter().filter(|other| other == &name).count() == 1));
        }
    }

    #[test]
    fn text_roles_read_on_their_backgrounds() {
        for light in [false, true] {
            let text = text(light);
            let value = |name: &str| {
                let line = text.lines().find(|line| line.starts_with(&format!("{name} = "))).unwrap();
                let digits = line.split('#').nth(1).unwrap().trim_end_matches('"');
                let byte = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).unwrap();

                Color::rgb(byte(0), byte(2), byte(4))
            };

            for (on, ground) in [
                ("on_primary", "primary"),
                ("on_secondary", "secondary"),
                ("on_tertiary", "tertiary"),
                ("on_error", "error"),
                ("on_primary_container", "primary_container"),
                ("on_error_container", "error_container"),
                ("on_surface", "surface"),
                ("on_surface_variant", "surface"),
                ("on_hover", "hover"),
            ] {
                assert!(contrast(value(on), value(ground)) >= 3.0, "{on} sobre {ground} (claro: {light})");
            }
        }
    }

    #[test]
    fn restoring_puts_the_original_back_or_removes_ours() {
        let folder = std::env::temp_dir().join(format!("hououin-luciole-{}", std::process::id()));
        let _ = fs::create_dir_all(&folder);

        let (path, backup) = (folder.join("colors.toml"), folder.join("colors.toml.antes-do-hououin"));

        // havia um arquivo antes: ele volta
        fs::write(&path, format!("{MARKER}\nx")).unwrap();
        fs::write(&backup, "do noctalia").unwrap();
        put_back(&path, &backup);
        assert_eq!(fs::read_to_string(&path).unwrap(), "do noctalia");
        assert!(!backup.exists());

        // não havia: o nosso sai
        fs::write(&path, format!("{MARKER}\nx")).unwrap();
        put_back(&path, &backup);
        assert!(!path.exists());

        // um arquivo que não é nosso e sem cópia fica como está
        fs::write(&path, "da pessoa").unwrap();
        put_back(&path, &backup);
        assert_eq!(fs::read_to_string(&path).unwrap(), "da pessoa");

        let _ = fs::remove_dir_all(&folder);
    }
}
