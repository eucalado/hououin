// GTK 3 e 4: um tema com as cores da pílula, escolhido pelo dconf, mais o esquema claro/escuro
// que os portais repassam aos programas (libadwaita, Firefox, Electron leem dali).
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{config_home, data_home, hex, green, is_light, mix, opaque, run, write_if_changed};
use crate::theme::Colors;

// dois nomes que se alternam: trocar de tema é o que faz os programas abertos relerem o CSS
const NAMES: [&str; 2] = ["HououinA", "HououinB"];

fn ours(name: &str) -> bool {
    NAMES.contains(&name)
}

const INTERFACE: &str = "/org/gnome/desktop/interface";

const MARKER: &str = "/* gerado pelo hououin */";

pub fn export(colors: &Colors) {
    let data = data_home();

    let current = run("dconf", &["read", &format!("{INTERFACE}/gtk-theme")], Duration::from_secs(3))
        .unwrap_or_default()
        .trim()
        .trim_matches('\'')
        .to_string();

    remember(&current);

    let light = is_light(colors);
    let scheme = if light { "prefer-light" } else { "prefer-dark" };

    let sheet3 = stylesheet(colors, true);
    let sheet4 = stylesheet(colors, false);

    // o que já está em uso e igual ao de agora não mexe em nada (nem pisca)
    if let Some(index) = NAMES.iter().position(|name| *name == current) {
        let same3 = fs::read_to_string(format!("{data}/themes/{current}/gtk-3.0/gtk.css")).ok().as_deref() == Some(sheet3.as_str());
        let same4 = fs::read_to_string(format!("{data}/themes/{current}/gtk-4.0/gtk.css")).ok().as_deref() == Some(sheet4.as_str());

        let scheme_now = run("dconf", &["read", &format!("{INTERFACE}/color-scheme")], Duration::from_secs(3)).unwrap_or_default();

        if same3 && same4 && scheme_now.contains(scheme) && libadwaita_points_at(&data, NAMES[index]) {
            return;
        }
    }

    // escreve no nome que não está em uso e troca para ele
    let next = if current == NAMES[0] { NAMES[1] } else { NAMES[0] };

    let folder = format!("{data}/themes/{next}");

    write_if_changed(Path::new(&format!("{folder}/index.theme")), &index(next));
    write_if_changed(Path::new(&format!("{folder}/gtk-3.0/gtk.css")), &sheet3);
    write_if_changed(Path::new(&format!("{folder}/gtk-4.0/gtk.css")), &sheet4);

    link_libadwaita(&data, next);

    let timeout = Duration::from_secs(5);

    run("dconf", &["write", &format!("{INTERFACE}/gtk-theme"), &format!("'{next}'")], timeout);
    run("dconf", &["write", &format!("{INTERFACE}/color-scheme"), &format!("'{scheme}'")], timeout);

    // os portais guardam o esquema: os que estão rodando releem para os diálogos de arquivo
    run(
        "systemctl",
        &["--user", "try-restart", "xdg-desktop-portal-gtk.service", "xdg-desktop-portal-gnome.service"],
        Duration::from_secs(8),
    );
}

// o que valia antes da primeira vez, para o interruptor desligado poder devolver
fn record() -> Option<PathBuf> {
    super::state("gtk-before")
}

fn remember(current: &str) {
    let Some(path) = record() else {
        return;
    };

    // já guardado, ou o tema em uso já é nosso (de uma versão sem registro): nada a guardar
    if path.exists() || ours(current) {
        return;
    }

    let scheme = run("dconf", &["read", &format!("{INTERFACE}/color-scheme")], Duration::from_secs(3)).unwrap_or_default();

    write_if_changed(&path, &format!("gtk-theme={}\ncolor-scheme={}\n", current_raw(current), scheme.trim()));
}

// o gtk-theme chega sem aspas; no dconf ele se escreve com elas
fn current_raw(current: &str) -> String {
    if current.is_empty() { String::new() } else { format!("'{current}'") }
}

// o interruptor foi desligado: o tema e o esquema voltam ao que eram, o link dos programas libadwaita
// sai (o gtk.css que a pessoa tinha volta) e os temas Hououin são apagados
pub fn restore() {
    let data = data_home();
    let record = record();

    let themes: Vec<String> = NAMES.iter().map(|name| format!("{data}/themes/{name}")).collect();
    let link_is_ours = fs::read_link(libadwaita_file()).is_ok_and(|target| { let target = target.to_string_lossy(); target.contains("/themes/Hououin") });
    let recorded = record.as_ref().is_some_and(|path| path.exists());

    if !link_is_ours && !recorded && !themes.iter().any(|folder| Path::new(folder).exists()) {
        return;
    }

    let timeout = Duration::from_secs(5);

    let current = run("dconf", &["read", &format!("{INTERFACE}/gtk-theme")], Duration::from_secs(3)).unwrap_or_default();
    let current = current.trim().trim_matches('\'');

    // só se o tema em uso ainda é o nosso: quem já escolheu outro depois mantém a escolha
    if ours(current) {
        let before = record.as_ref().and_then(|path| fs::read_to_string(path).ok()).unwrap_or_default();

        for key in ["gtk-theme", "color-scheme"] {
            let value = before.lines().find_map(|line| line.strip_prefix(&format!("{key}="))).unwrap_or("").trim();
            let key = format!("{INTERFACE}/{key}");

            if value.is_empty() {
                run("dconf", &["reset", &key], timeout);
            } else {
                run("dconf", &["write", &key, value], timeout);
            }
        }
    }

    if link_is_ours {
        let _ = fs::remove_file(libadwaita_file());
    }

    let original = libadwaita_file().with_file_name("gtk.css.antes-do-hououin");

    if libadwaita_file().symlink_metadata().is_err() && original.symlink_metadata().is_ok() {
        let _ = fs::rename(original, libadwaita_file());
    }

    for folder in themes {
        let _ = fs::remove_dir_all(folder);
    }

    if let Some(path) = record {
        let _ = fs::remove_file(path);
    }

    run(
        "systemctl",
        &["--user", "try-restart", "xdg-desktop-portal-gtk.service", "xdg-desktop-portal-gnome.service"],
        Duration::from_secs(8),
    );
}

fn libadwaita_file() -> PathBuf {
    PathBuf::from(config_home()).join("gtk-4.0/gtk.css")
}

fn libadwaita_points_at(data: &str, name: &str) -> bool {
    fs::read_link(libadwaita_file()).map(|target| target == Path::new(&format!("{data}/themes/{name}/gtk-4.0/gtk.css"))).unwrap_or(false)
}

/*
 * programas libadwaita ignoram o tema: só leem ~/.config/gtk-4.0/gtk.css. O link para o tema nosso;
 * um arquivo que a pessoa já tinha ali vai para gtk.css.antes-do-hououin (uma vez) em vez de se perder
 */
fn link_libadwaita(data: &str, name: &str) {
    let path = libadwaita_file();

    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    let target = format!("{data}/themes/{name}/gtk-4.0/gtk.css");

    if let Ok(existing) = fs::read_link(&path) {
        // um link nosso é só refeito; o de outro tema é guardado
        if existing.to_string_lossy().contains("/themes/Hououin") {
            let _ = fs::remove_file(&path);
        } else {
            keep_original(&path);
        }
    } else if path.exists() {
        keep_original(&path);
    }

    if !path.exists() && path.symlink_metadata().is_err() {
        let _ = symlink(&target, &path);
    }
}

fn keep_original(path: &Path) {
    let backup = path.with_file_name("gtk.css.antes-do-hououin");

    if backup.symlink_metadata().is_err() {
        let _ = fs::rename(path, backup);
    }
}

fn index(name: &str) -> String {
    format!("[Desktop Entry]\nType=X-GNOME-Metatheme\nName={name}\nComment=Cores da pílula\nEncoding=UTF-8\n\n[X-GNOME-Metatheme]\nGtkTheme={name}\n")
}

fn stylesheet(colors: &Colors, gtk3: bool) -> String {
    let background = hex(opaque(colors.background));
    let surface = hex(opaque(colors.surface));
    let hover = hex(opaque(colors.hover));
    let border = hex(opaque(colors.border));
    let text = hex(opaque(colors.text));
    let muted = hex(opaque(colors.muted));
    let accent = hex(opaque(colors.accent));
    let on_accent = hex(opaque(colors.on_accent));
    let red = hex(opaque(colors.urgent));
    let yellow = hex(opaque(colors.sun));
    let green = hex(green(colors));

    // o botão com o mouse em cima: a superfície puxada para o acento
    let lift = hex(mix(opaque(colors.surface), opaque(colors.accent), 0.18));

    // o GTK 3 não tem estrutura própria num tema solto: parte do Adwaita embutido
    let base = if gtk3 { "@import url(\"resource:///org/gtk/libgtk/theme/Adwaita/gtk.css\");\n" } else { "" };

    format!(
        "{MARKER}\n{base}\n\
@define-color accent_color {accent};\n@define-color accent_bg_color {accent};\n@define-color accent_fg_color {on_accent};\n\
@define-color destructive_color {red};\n@define-color destructive_bg_color {red};\n@define-color destructive_fg_color {on_accent};\n\
@define-color success_color {green};\n@define-color success_bg_color {green};\n@define-color success_fg_color {on_accent};\n\
@define-color warning_color {yellow};\n@define-color warning_bg_color {yellow};\n@define-color warning_fg_color {on_accent};\n\
@define-color error_color {red};\n@define-color error_bg_color {red};\n@define-color error_fg_color {on_accent};\n\
@define-color window_bg_color {background};\n@define-color window_fg_color {text};\n\
@define-color view_bg_color {background};\n@define-color view_fg_color {text};\n\
@define-color headerbar_bg_color {surface};\n@define-color headerbar_fg_color {text};\n@define-color headerbar_border_color {border};\n\
@define-color card_bg_color {surface};\n@define-color card_fg_color {text};\n\
@define-color dialog_bg_color {background};\n@define-color dialog_fg_color {text};\n\
@define-color popover_bg_color {surface};\n@define-color popover_fg_color {text};\n\
@define-color sidebar_bg_color {surface};\n@define-color sidebar_fg_color {text};\n\
@define-color theme_bg_color {background};\n@define-color theme_fg_color {text};\n\
@define-color theme_base_color {background};\n@define-color theme_text_color {text};\n\
@define-color theme_selected_bg_color {accent};\n@define-color theme_selected_fg_color {on_accent};\n\
@define-color insensitive_bg_color {surface};\n@define-color insensitive_fg_color {muted};\n\
@define-color borders {border};\n\n\
window, .background {{ background-color: {background}; color: {text}; }}\n\
headerbar, .titlebar, toolbar {{ background-color: {surface}; color: {text}; box-shadow: none; }}\n\
button {{ background-color: {surface}; color: {text}; border-color: transparent; box-shadow: none; }}\n\
button:hover {{ background-color: {lift}; }}\n\
button:checked, button:active, button.suggested-action {{ background-color: {accent}; color: {on_accent}; }}\n\
button.destructive-action {{ background-color: {red}; color: {on_accent}; }}\n\
entry, spinbutton, searchentry, textview text {{ background-color: {surface}; color: {text}; border-color: transparent; box-shadow: none; }}\n\
entry:focus-within {{ outline-color: {accent}; }}\n\
selection, *:selected, row:selected {{ background-color: {accent}; color: {on_accent}; }}\n\
row:hover {{ background-color: {hover}; }}\n\
popover, popover.background, menu, .menu {{ background-color: {surface}; color: {text}; }}\n\
menuitem:hover, modelbutton:hover {{ background-color: {lift}; }}\n\
notebook > header, tabbar {{ background-color: {background}; }}\n\
notebook > header tab:checked {{ background-color: {surface}; color: {accent}; }}\n\
switch, scale trough, progressbar trough, scrollbar trough {{ background-color: {border}; border-color: transparent; }}\n\
switch:checked, scale highlight, progressbar progress {{ background-color: {accent}; color: {on_accent}; }}\n\
scrollbar slider {{ background-color: {muted}; }}\n\
scrollbar slider:hover {{ background-color: {accent}; }}\n\
check:checked, radio:checked {{ background-color: {accent}; color: {on_accent}; }}\n\
tooltip, tooltip.background {{ background-color: {surface}; color: {text}; }}\n\
separator {{ background-color: {border}; }}\n\
.dim-label, :disabled {{ color: {muted}; }}\n\
.success {{ color: {green}; }}\n.warning {{ color: {yellow}; }}\n.error {{ color: {red}; }}\n"
    )
}
