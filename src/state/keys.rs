// o teclado
use super::*;

pub(super) const VOLUME_STEP: i32 = 5;

// todas as teclas dos menus passam por aqui: cada menu usa as suas
pub fn key(key: Key) {
    // o pedido de senha cuida das próprias teclas (Esc cancela, Enter confirma)
    if Shell::read().mode == Mode::Polkit {
        crate::polkit::key(key);
        return;
    }

    // a senha de uma rede Wi-Fi é digitada aqui: Esc só desiste dela, e Tab e números são letras da senha
    if crate::network::asking() {
        crate::network::key(key);
        return;
    }

    if key == Key::Escape {
        escape();
        return;
    }

    let (mode, tab, in_settings) = {
        let shell = Shell::read();

        (shell.mode, shell.tab, shell.settings)
    };

    match mode {
        Mode::Wallpaper => match key {
            Key::Left | Key::Character('h') => wall_move(-1),
            Key::Right | Key::Character('l') => wall_move(1),
            Key::Enter | Key::Space => wall_apply(),
            _ => {}
        },
        Mode::Session => session_key(key),
        Mode::Panel if in_settings => settings_key(key),
        Mode::Panel => panel_key(tab, key),
        _ => {}
    }
}

pub(super) fn session_key(key: Key) {
    let last = Session::ALL.len() - 1;

    let mut picked = None;

    {
        let mut shell = Shell::write();

        match key {
            Key::Left | Key::Up => shell.cursor = shell.cursor.saturating_sub(1),
            Key::Right | Key::Down | Key::Tab => shell.cursor = (shell.cursor + 1).min(last),
            Key::Home => shell.cursor = 0,
            Key::End => shell.cursor = last,
            Key::Enter | Key::Space => return_cursor(&shell, &mut picked),
            _ => {}
        }
    }

    if let Some(action) = picked {
        choose(action);
    }
}

pub(super) fn return_cursor(shell: &Shell, picked: &mut Option<Session>) {
    *picked = Session::ALL.get(shell.cursor).copied();
}

pub(super) fn panel_key(tab: Tab, key: Key) {
    // a busca do lançador: o texto é digitado aqui mesmo, sem campo de texto do amane, porque um campo
    // focado engole as setas e o Enter mesmo depois de sair da aba
    if tab == Tab::Apps {
        let mut query = Shell::read().query.clone();

        match key {
            Key::Up => step_selection(false),
            Key::Down => step_selection(true),
            Key::Tab => move_selection(1),
            Key::Left => step_tab(-1),
            Key::Right => step_tab(1),
            Key::Enter => launch_selected(),
            Key::Backspace => {
                query.pop();
                search_changed(query);
            }
            Key::Space => {
                query.push(' ');
                search_changed(query);
            }
            Key::Character(letter) => {
                query.push(letter);
                search_changed(query);
            }
            _ => {}
        }

        return;
    }

    match key {
        Key::Left => step_tab(-1),
        Key::Right => step_tab(1),
        _ => match tab {
            Tab::Calendar => match key {
                Key::Up => shift_month(-1),
                Key::Down => shift_month(1),
                Key::Enter | Key::Space => reset_month(),
                _ => {}
            },
            Tab::Notifications => match key {
                Key::Up => scroll_notes(-1),
                Key::Down => scroll_notes(1),
                _ => {}
            },
            Tab::Sound if views::menu_complete() => control_key(key),
            Tab::Sound => match key {
                Key::Up => nudge_volume(VOLUME_STEP),
                Key::Down => nudge_volume(-VOLUME_STEP),
                Key::Enter | Key::Space | Key::Character('m') => toggle_master_mute(),
                Key::Tab if views::menu_complete() => step_section(1),
                Key::Tab => {
                    let input = Shell::read().mixer_input;

                    show_input(!input);
                }
                // a gaveta do que está selecionado (saída ou entrada)
                Key::Character('e') => {
                    let input = Shell::read().mixer_input;

                    toggle_drawer(if input { Drawer::Input } else { Drawer::Output });
                }
                _ => {}
            },
            // visão geral e música: o player e o volume
            _ => match key {
                Key::Up => nudge_volume(VOLUME_STEP),
                Key::Down => nudge_volume(-VOLUME_STEP),
                Key::Enter | Key::Space => Media::play_pause(),
                Key::Character('n') => Media::next(),
                Key::Character('p') => Media::previous(),
                _ => {}
            },
        },
    }
}

// nos ajustes: cima e baixo trocam de página, Enter aplica
pub(super) fn settings_key(key: Key) {
    // "/" abre a busca; com ela aberta, as teclas são do texto e dos resultados
    if find_or(key) {
        return;
    }

    let page = Shell::read().page;

    let index = views::SETTINGS_PAGES.iter().position(|p| *p == page).unwrap_or(0);
    let last = views::SETTINGS_PAGES.len() - 1;

    match key {
        Key::Up => settings_page(views::SETTINGS_PAGES[index.saturating_sub(1)]),
        Key::Down | Key::Tab => settings_page(views::SETTINGS_PAGES[(index + 1).min(last)]),
        Key::Enter => settings_apply(),
        _ => {}
    }
}

// o volume geral da saída (ou da entrada, na aba Som mostrando o microfone)
pub(super) fn master_channel() -> Option<mixer::Channel> {
    let input = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.tab == Tab::Sound && shell.mixer_input
    };

    let mixer = Mixer::read();

    if input {
        mixer.input.first().cloned()
    } else {
        mixer.master().cloned()
    }
}

pub(super) fn nudge_volume(step: i32) {
    let Some(channel) = master_channel() else {
        return;
    };

    let volume = (i32::from(channel.volume) + step).clamp(0, 100) as u8;

    mixer::set_volume(channel.kind, channel.index, volume);
}

pub(super) fn toggle_master_mute() {
    if let Some(channel) = master_channel() {
        mixer::toggle_mute(channel.kind, channel.index);
    }
}

// devolve o volume novo
pub(super) fn nudge_volume_of(channel: &mixer::Channel, step: i32) -> u8 {
    let volume = (i32::from(channel.volume) + step).clamp(0, 100) as u8;

    mixer::set_volume(channel.kind, channel.index, volume);

    volume
}

// ---------- o control center completo ----------
//
// Tab e 1 a 6 trocam de área; Cima e Baixo andam pela lista da área e Enter age na linha marcada.
// A primeira tecla de navegação só mostra a marca (para quem usa o mouse não ver uma linha marcada à toa).

// quantas linhas a área tem agora
fn section_len(section: Section) -> usize {
    match section {
        Section::Notifications => notify::History::read().items.len(),
        Section::Clipboard => crate::clipboard::history().0.len(),
        Section::Wallpaper => Wallpaper::read().files.len(),
        Section::Session => Session::ALL.len(),
        Section::Network => network::Network::read().access_points.len(),
        Section::Mixer => 0,
    }
}

fn control_key(key: Key) {
    let section = Shell::read().section;

    // trocar de área
    let jump = match key {
        Key::Tab => Some((section.index() + 1) % Section::ALL.len()),
        Key::Character(digit @ '1'..='6') => Some(digit as usize - '1' as usize),
        _ => None,
    };

    if let Some(index) = jump {
        let target = Section::ALL[index];

        pick_section(target);

        // no papel de parede a marca começa na imagem atual
        let start = if target == Section::Wallpaper { Wallpaper::read().position() } else { 0 };
        let mut shell = Shell::write();

        shell.cc_keys = true;
        shell.cc_cursor = start;
        return;
    }

    match section {
        Section::Mixer => match key {
            Key::Up => nudge_volume(VOLUME_STEP),
            Key::Down => nudge_volume(-VOLUME_STEP),
            Key::Enter | Key::Space | Key::Character('m') => toggle_master_mute(),
            // alterna o que as setas controlam: saída ou entrada
            Key::Character('i') => {
                let input = Shell::read().mixer_input;

                show_input(!input);
            }
            Key::Character('e') => {
                let input = Shell::read().mixer_input;

                toggle_drawer(if input { Drawer::Input } else { Drawer::Output });
            }
            _ => {}
        },
        Section::Network => match key {
            Key::Character('w') => network::toggle_wifi(),
            Key::Character('s') => network::scan(),
            // sem adaptador Wi-Fi a área só tem o botão do cabo
            Key::Enter | Key::Space if !network::Network::read().has_wifi => network::toggle_wired(),
            _ => list_key(section, key),
        },
        _ => list_key(section, key),
    }
}

fn list_key(section: Section, key: Key) {
    let total = section_len(section);

    let (cursor, shown) = {
        let shell = Shell::read();

        (shell.cc_cursor, shell.cc_keys)
    };

    // a lista pode ter encolhido (uma entrada apagada)
    let cursor = cursor.min(total.saturating_sub(1));

    let mut next = cursor;

    match key {
        Key::Up if shown => next = cursor.saturating_sub(1),
        Key::Down if shown => next = (cursor + 1).min(total.saturating_sub(1)),
        Key::Home => next = 0,
        Key::End => next = total.saturating_sub(1),
        Key::Up | Key::Down => {
            // a primeira tecla só mostra a marca; no papel de parede ela cai no atual
            next = if section == Section::Wallpaper { Wallpaper::read().position() } else { cursor };
        }
        _ => {}
    }

    {
        let mut shell = Shell::write();

        if matches!(key, Key::Up | Key::Down | Key::Home | Key::End) {
            shell.cc_keys = true;
            shell.cc_cursor = next;
            return;
        }

        shell.cc_cursor = cursor;
    }

    if !shown || total == 0 {
        // 'c' limpa mesmo sem marca; o resto precisa de uma linha marcada
        if key == Key::Character('c') {
            clear_section(section);
        }

        return;
    }

    match key {
        Key::Enter | Key::Space => act_on(section, cursor),
        Key::Backspace | Key::Character('x') => remove_from(section, cursor),
        Key::Character('c') => clear_section(section),
        _ => {}
    }
}

fn act_on(section: Section, cursor: usize) {
    match section {
        Section::Notifications => {
            if let Some(entry) = notify::History::read().items.get(cursor) {
                notify::open(entry.id);
            }
        }
        Section::Clipboard => {
            if let Some(text) = crate::clipboard::history().0.get(cursor) {
                crate::clipboard::copy(text);
            }
        }
        Section::Wallpaper => {
            let path = Wallpaper::read().files.get(cursor).cloned();

            if let Some(path) = path {
                wallpaper::apply(path);
            }
        }
        Section::Session => {
            if let Some(action) = Session::ALL.get(cursor).copied() {
                choose(action);
            }
        }
        Section::Network => {
            let ssid = network::Network::read().access_points.get(cursor).map(|point| point.ssid.clone());

            if let Some(ssid) = ssid {
                network::choose(&ssid);
            }
        }
        Section::Mixer => {}
    }
}

fn remove_from(section: Section, cursor: usize) {
    match section {
        Section::Notifications => {
            let id = notify::History::read().items.get(cursor).map(|entry| entry.id);

            if let Some(id) = id {
                notify::remove(id);
            }
        }
        Section::Clipboard => {
            if let Some(text) = crate::clipboard::history().0.get(cursor) {
                crate::clipboard::remove(text);
            }
        }
        // esquecer a rede salva sob a marca (uma rede sem perfil não tem o que esquecer)
        Section::Network => {
            let saved = network::Network::read().access_points.get(cursor).filter(|point| point.saved).map(|point| point.ssid.clone());

            if let Some(ssid) = saved {
                network::forget(&ssid);
            }
        }
        _ => {}
    }
}

fn clear_section(section: Section) {
    match section {
        Section::Notifications => notify::clear(),
        Section::Clipboard => crate::clipboard::clear(),
        _ => {}
    }
}
