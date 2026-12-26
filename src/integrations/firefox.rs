// Firefox pela extensão Pywalfox: ela lê o colors.json do pywal e o programa `pywalfox` avisa o navegador.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{GREEN, hex, home_dir as home, mix, opaque, run, write_if_changed};
use crate::theme::Colors;

pub fn export(colors: &Colors, wallpaper: Option<&Path>) {
    let o = |color| opaque(color);

    // a paleta do pywal: fundo, acentos, texto no fim (não a ordem ANSI dos terminais)
    let palette = [
        o(colors.background),
        o(colors.accent),
        o(colors.lavender),
        GREEN,
        o(colors.urgent),
        o(colors.hover),
        o(colors.muted),
        o(colors.text),
        o(colors.surface),
        mix(o(colors.accent), o(colors.text), 0.25),
        mix(o(colors.lavender), o(colors.text), 0.25),
        mix(GREEN, o(colors.text), 0.25),
        mix(o(colors.urgent), o(colors.text), 0.25),
        o(colors.border),
        o(colors.muted),
        o(colors.text),
    ];

    let entries: Vec<String> = palette.iter().enumerate().map(|(index, color)| format!("    \"color{index}\": \"{}\"", hex(*color))).collect();

    // aspas ou barra invertida quebrariam o JSON, e o Pywalfox só mostra o caminho
    let wallpaper = wallpaper.map(|path| path.to_string_lossy().replace(['"', '\\'], "")).unwrap_or_default();

    let text = format!(
        "{{\n  \"wallpaper\": \"{wallpaper}\",\n  \"alpha\": \"100\",\n  \"special\": {{\n    \"background\": \"{}\",\n    \"foreground\": \"{}\",\n    \"cursor\": \"{}\"\n  }},\n  \"colors\": {{\n{}\n  }}\n}}\n",
        hex(o(colors.background)),
        hex(o(colors.text)),
        hex(o(colors.accent)),
        entries.join(",\n"),
    );

    let changed = write_if_changed(&crate::paths::cache_home().unwrap_or_else(|| home().join(".cache")).join("wal/colors.json"), &text);

    if !changed {
        return;
    }

    // o Firefox só acha o Pywalfox por um manifesto; se ele aponta para um programa que sumiu, conserta antes
    if !host_works() {
        run("pywalfox", &["install"], Duration::from_secs(20));
    }

    run("pywalfox", &["update"], Duration::from_secs(20));
}

fn manifest() -> PathBuf {
    home().join(".mozilla/native-messaging-hosts/pywalfox.json")
}

fn host_works() -> bool {
    let Ok(text) = fs::read_to_string(manifest()) else {
        return false;
    };

    let program = text.split("\"path\"").nth(1).and_then(|rest| rest.split('"').nth(1)).unwrap_or_default();

    Path::new(program).exists()
}
