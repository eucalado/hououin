// seletor de papel de parede e escolha da pasta
use super::*;

pub fn open_wallpaper() {
    let index = Wallpaper::read().position();
    let mut shell = Shell::write();

    shell.wall_index = index;
    shell.wall_slide = Glide::new(0.0);
    shell.wall_themes = false;
    shell.wall_themes_first = 0;
    shell.wallpaper_menu = true;
    shell.panel = false;
    shell.session_menu = false;
    shell.sync();

    drop(shell);

    // a pasta pode ter recebido ou perdido imagens desde a última vez: relê em segundo plano
    thread::spawn(reload_wallpapers);
}

fn reload_wallpapers() {
    // a imagem que o carrossel mostra agora, para continuar nela se a lista mudar
    let selected = {
        let index = Shell::read().wall_index;

        Wallpaper::read().files.get(index).cloned()
    };

    if !wallpaper::refresh() {
        return;
    }

    let files = Wallpaper::read().files.clone();
    let mut shell = Shell::write();

    shell.wall_index = selected
        .and_then(|path| files.iter().position(|file| *file == path))
        .unwrap_or(shell.wall_index)
        .min(files.len().saturating_sub(1));
}

// o carrossel anda; para a frente os cartões deslizam para a esquerda
pub fn wall_move(step: isize) {
    let count = Wallpaper::read().files.len();
    let mut shell = Shell::write();

    if count == 0 {
        return;
    }

    let target = shell.wall_index.saturating_add_signed(step).min(count - 1);
    let moved = target as isize - shell.wall_index as isize;

    if moved == 0 {
        return;
    }

    // recomeça de onde a animação estava, para um giro rápido não dar solavanco
    let from = shell.wall_slide.value() + moved as f32;

    shell.wall_index = target;
    shell.wall_slide = Glide::new(from).duration(motion(CAROUSEL));
    shell.wall_slide.to(0.0);
}

pub fn wall_apply() {
    let (index, file) = {
        let shell = Shell::read();

        (shell.wall_index, Wallpaper::read().files.get(shell.wall_index).cloned())
    };

    let _ = index;

    if let Some(file) = file {
        wallpaper::apply(file);
        close();
    }
}

// um clique num cartão: o do meio aplica, os outros vêm para o meio
pub fn wall_click(index: usize) {
    let current = Shell::read().wall_index;

    if index == current {
        wall_apply();
    } else {
        wall_move(index as isize - current as isize);
    }
}

pub fn browse_start() {
    let start = Wallpaper::read()
        .folder
        .clone()
        .unwrap_or_else(wallpaper::home);

    let mut shell = Shell::write();

    shell.browse = Some(start);
    shell.browse_first = 0;
}

pub fn browse_to(folder: PathBuf) {
    let mut shell = Shell::write();

    shell.browse = Some(folder);
    shell.browse_first = 0;
}

pub fn browse_up() {
    let parent = Shell::read()
        .browse
        .as_ref()
        .and_then(|dir| dir.parent().map(|parent| parent.to_path_buf()));

    if let Some(parent) = parent {
        browse_to(parent);
    }
}

pub fn browse_scroll(step: isize) {
    let mut shell = Shell::write();

    let count = shell
        .browse
        .as_deref()
        .map_or(0, |dir| wallpaper::subfolders(dir).len() + 1);

    shell.browse_first = shell
        .browse_first
        .saturating_add_signed(step)
        .min(count.saturating_sub(1));
}

pub fn browse_cancel() {
    Shell::write().browse = None;
}

// a pasta aberta vira a dos wallpapers
pub fn browse_use() {
    let folder = Shell::write().browse.take();

    if let Some(folder) = folder {
        wallpaper::set_folder(folder);
    }
}

// a lista de temas do sistema desce (ou sobe) sob o carrossel
pub fn wall_toggle_themes() {
    let count = themes_count();
    let mut shell = Shell::write();

    shell.wall_themes = !shell.wall_themes;
    shell.wall_themes_first = 0;
    shell.wall_theme_rows = views::wallpaper_theme_rows(count);
    shell.sync();
}

pub fn wall_scroll_themes(step: isize) {
    let rows = views::wallpaper_theme_rows_total(themes_count());
    let mut shell = Shell::write();

    let last = rows.saturating_sub(views::WALLPAPER_THEME_ROWS);

    shell.wall_themes_first = shell.wall_themes_first.saturating_add_signed(step).min(last);
}

// quantos temas a lista mostra: os do sistema e os salvos (o Dinâmico é o botão de seguir o papel de parede)
fn themes_count() -> usize {
    views::WALLPAPER_BUILTIN.len() + crate::themes::load().len()
}

// seguir o papel de parede é o esquema Dinâmico
pub fn wall_follow() {
    settings::set("scheme", "dinamico");
}

// claro ou escuro; apertar o que já vale volta ao automático
pub fn wall_color_mode(mode: &str) {
    let now = Settings::read().text("color_mode").to_string();

    settings::set("color_mode", if now == mode { "auto" } else { mode });
}

pub fn wall_pick_theme(scheme: String) {
    settings::set("scheme", scheme);
}
