// os comandos `amane ipc call` que abrem painéis
use super::*;

// amane ipc call overview (e "panel", o nome antigo)
pub fn ipc_panel(_: &[String]) -> String {
    let open_now = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.tab == Tab::Overview && !shell.settings
    };

    if open_now {
        close();
        String::from("fechado")
    } else {
        open(Tab::Overview);
        String::from("aberto")
    }
}

// amane ipc call umbriel: layouts, janela em foco, gap, borda e cantos
pub fn ipc_umbriel(_: &[String]) -> String {
    let showing = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.tab == Tab::Umbriel && !shell.settings
    };

    if showing {
        close();
        String::from("fechado")
    } else {
        open(Tab::Umbriel);
        String::from("aberto")
    }
}

// amane ipc call control: o control center (rede, avisos e som)
pub fn ipc_control(_: &[String]) -> String {
    let showing = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.tab == Tab::Sound && !shell.settings
    };

    if showing {
        close();
        String::from("fechado")
    } else {
        open(Tab::Sound);
        String::from("aberto")
    }
}

// amane ipc call toggle-launcher: o lançador de programas
pub fn ipc_launcher(_: &[String]) -> String {
    let showing = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.tab == Tab::Apps && !shell.settings
    };

    if showing {
        close();
        String::from("fechado")
    } else {
        open(Tab::Apps);
        String::from("aberto")
    }
}

// abre o menu de uma aba, ou fecha se ele já é o que está na tela (para os comandos de uma aba só)
fn toggle_menu(tab: Tab) -> String {
    let showing = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.tab == tab && !shell.settings
    };

    if showing {
        close();
        String::from("fechado")
    } else {
        open(tab);
        String::from("aberto")
    }
}

// amane ipc call calendar: o calendário com o clima
pub fn ipc_calendar(_: &[String]) -> String {
    toggle_menu(Tab::Calendar)
}

// amane ipc call session
pub fn ipc_session(_: &[String]) -> String {
    let open_now = Shell::read().mode == Mode::Session;

    if open_now {
        close();
        String::from("fechado")
    } else {
        open_session();
        String::from("aberto")
    }
}

// amane ipc call wallpaper
pub fn ipc_wallpaper(_: &[String]) -> String {
    let open_now = Shell::read().mode == Mode::Wallpaper;

    if open_now {
        close();
        String::from("fechado")
    } else {
        open_wallpaper();
        String::from("aberto")
    }
}

// ---------- escolher a pasta dos wallpapers (nos ajustes) ----------

// amane ipc call media: o menu da música (abre ou fecha)
// amane ipc call media play-pause|next|previous: para as teclas de mídia do compositor
pub fn ipc_media(arguments: &[String]) -> String {
    let playing = Media::read().playing();
    // o que o player mostra antes do comando, para o OSD esperar a faixa nova
    let before = {
        let media = Media::read();

        media.active().map(|player| (player.title().to_string(), player.playing()))
    };

    match arguments.first().map(String::as_str) {
        Some("next") => {
            Media::next();
            media_key(MediaKey::Next, before.clone());
        }
        Some("previous" | "prev") => {
            Media::previous();
            media_key(MediaKey::Previous, before.clone());
        }
        Some("play") if !playing => {
            Media::play_pause();
            media_key(MediaKey::PlayPause, before.clone());
        }
        Some("pause" | "stop") if playing => {
            Media::play_pause();
            media_key(MediaKey::PlayPause, before.clone());
        }
        Some("play" | "pause" | "stop") => {}
        // sem argumento, o comando é o menu da música, não uma tecla de mídia
        None => return toggle_menu(Tab::Music),
        Some("play-pause" | "toggle") => {
            Media::play_pause();
            media_key(MediaKey::PlayPause, before.clone());
        }
        Some(other) => return format!("comando desconhecido: {other}"),
    }

    String::from("ok")
}
