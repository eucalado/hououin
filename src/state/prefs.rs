// os ajustes: abrir, aplicar, descartar e redefinir
use super::*;

pub fn set_workspaces_width(width: f32) {
    let mut shell = Shell::write();

    shell.workspaces_width = width;
    shell.sync();
}

// os ajustes foram aplicados: as animações pegam a velocidade nova e tudo se acomoda
pub fn settings_applied() {
    // o idioma vale já nesta pintura
    crate::lang::sync();

    // ligar ou desligar o agente do polkit
    crate::polkit::sync();

    // o atraso da suspensão acompanha "bloquear ao suspender"
    crate::lock::sync();

    // as integrações recebem as cores novas (a thread espera o papel de parede, se for o caso)
    thread::spawn(crate::integrations::export);

    // ligar "acompanhar o papel de parede" pega a imagem de agora
    if Settings::read().flag("follow_wallpaper") {
        thread::spawn(wallpaper::sync_palette);
    }

    let mut shell = Shell::write();

    let again = |animation: &Glide| Glide::new(animation.value()).duration(motion(RESIZE));

    shell.lead = (lead(shell.lead.0.value()), lead(shell.lead.1.value()));
    shell.trail = (trail(shell.trail.0.value()), trail(shell.trail.1.value()));
    shell.width = again(&shell.width);
    shell.height = again(&shell.height);
    shell.radius = again(&shell.radius);
    shell.scale = again(&shell.scale);

    shell.sync();
}

pub fn toggle_settings() {
    let opened = {
        let mut shell = Shell::write();

        shell.settings = !shell.settings;
        shell.query.clear();
        shell.confirm_reset = false;
        shell.browse = None;
        // a tela de ajustes tem tamanho próprio
        shell.sync();

        shell.settings
    };

    if opened {
        views::fill_settings();
    } else {
        settings::discard();
    }
}

// abre o painel direto numa página dos ajustes (ipc, comandos do lançador)
pub fn open_settings(page: SettingsPage) {
    {
        let mut shell = Shell::write();

        shell.panel = true;
        shell.session_menu = false;
        shell.wallpaper_menu = false;
        shell.settings = true;
        shell.page = page;
        shell.collapsed.clear();
        shell.confirm_reset = false;
        shell.browse = None;
        shell.sync();
    }

    settings::discard();
    views::fill_settings();
}

// recolhe ou abre um grupo da página de ajustes
pub fn toggle_group(key: &str) {
    let mut shell = Shell::write();

    match shell.collapsed.iter().position(|one| one == key) {
        Some(at) => {
            shell.collapsed.remove(at);
        }
        None => shell.collapsed.push(key.to_string()),
    }
}

pub fn settings_page(page: SettingsPage) {
    {
        let mut shell = Shell::write();

        shell.collapsed.clear();

        shell.page = page;
        shell.confirm_reset = false;
        shell.find = None;
    }

    // os campos de texto mostram o rascunho
    views::fill_settings();
}

// ---------- busca nos ajustes ----------

pub fn find_start() {
    let mut shell = Shell::write();

    shell.find = Some(String::new());
    shell.find_selected = 0;
}

pub fn find_stop() {
    Shell::write().find = None;
}

fn find_text(text: String) {
    let mut shell = Shell::write();

    shell.find = Some(text);
    shell.find_selected = 0;
}

// o resultado de cima ou de baixo
pub fn find_move(step: isize) {
    let query = Shell::read().find.clone().unwrap_or_default();
    let count = views::settings_hits(&query).len();

    let mut shell = Shell::write();

    shell.find_selected = shell.find_selected.saturating_add_signed(step).min(count.saturating_sub(1));
}

// abre a página do resultado escolhido
pub fn find_open() {
    let (query, selected) = {
        let shell = Shell::read();

        (shell.find.clone().unwrap_or_default(), shell.find_selected)
    };

    if let Some(hit) = views::settings_hits(&query).get(selected) {
        settings_page(hit.page);
    }
}

// as teclas enquanto a busca está aberta
fn find_key(key: Key) {
    let text = Shell::read().find.clone().unwrap_or_default();

    match key {
        Key::Up => find_move(-1),
        Key::Down | Key::Tab => find_move(1),
        Key::Enter => find_open(),
        Key::Backspace => {
            let mut text = text;

            text.pop();
            find_text(text);
        }
        Key::Space => find_text(format!("{text} ")),
        Key::Character(letter) => find_text(format!("{text}{letter}")),
        _ => {}
    }
}

pub(super) fn find_or(key: Key) -> bool {
    if Shell::read().find.is_some() {
        find_key(key);

        return true;
    }

    if key == Key::Character('/') {
        find_start();

        return true;
    }

    false
}

// uma página adiante ou atrás (rolagem sobre a barra lateral)
pub fn settings_step(direction: i32) {
    let pages = views::SETTINGS_PAGES;

    let index = pages.iter().position(|&page| page == Shell::read().page).unwrap_or(0);

    let next = (index as i32 + direction).clamp(0, pages.len() as i32 - 1) as usize;

    if next != index {
        settings_page(pages[next]);
    }
}

pub fn settings_apply() {
    settings::apply();
}

pub fn settings_discard() {
    settings::discard();
    views::fill_settings();
}

pub fn ask_reset() {
    Shell::write().confirm_reset = true;
}

pub fn cancel_reset() {
    Shell::write().confirm_reset = false;
}

pub fn reset_settings() {
    Shell::write().confirm_reset = false;

    settings::stage_defaults();
    settings::apply();
    views::fill_settings();
}

// amane ipc call settings [usuario|aparencia|cores|...]
pub fn ipc_settings(arguments: &[String]) -> String {
    let page = match arguments.first().map(String::as_str) {
        Some("aparencia" | "appearance") => SettingsPage::Appearance,
        Some("cores" | "colors") => SettingsPage::Colors,
        Some("lancador" | "launcher") => SettingsPage::Launcher,
        Some("wallpaper" | "papel") => SettingsPage::Wallpaper,
        Some("pilula" | "pill") => SettingsPage::Pill,
        Some("notificacoes" | "notifications") => SettingsPage::Notifications,
        Some("comportamento" | "behavior") => SettingsPage::Behavior,
        Some("clima" | "weather") => SettingsPage::Weather,
        Some("integracoes" | "integrations") => SettingsPage::Integrations,
        Some("widgets") => SettingsPage::Widgets,
        Some("sobre" | "about") => SettingsPage::About,
        Some("usuario" | "user") | None => SettingsPage::User,
        Some(other) => return format!("página desconhecida: {other}"),
    };

    let showing = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.settings && shell.page == page
    };

    if showing {
        close();
        String::from("fechado")
    } else {
        open_settings(page);
        String::from("aberto")
    }
}
