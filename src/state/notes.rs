// notificações na pílula
use super::*;

// chegou uma: aparece na pílula por um instante e o sino fica
pub fn notified(entry: Entry, unread: u32) {
    let seen = {
        let mut shell = Shell::write();

        shell.unread = unread;

        // com o histórico na tela, já está visto
        let seen = shell.panel && !shell.settings && (shell.tab == Tab::Notifications || (shell.tab == Tab::Sound && shell.section == Section::Notifications));

        let (toasts, seconds) = {
            let settings = Settings::read();

            (settings.flag("notify_toasts") && !notify::quiet(), settings.number("notify_seconds"))
        };

        // com um menu aberto, ou sem avisos, só o sino muda
        if shell.panel || shell.session_menu || shell.wallpaper_menu || !toasts {
            shell.sync();
        } else {
            shell.toast = Some(entry);
            shell.osd = None;
            shell.volume = None;
            show_alert(shell, Duration::from_secs_f32(seconds.clamp(0.5, 10.0)));
        }

        seen
    };

    if seen {
        notify::mark_read();
    }
}

pub fn set_unread(unread: u32) {
    let mut shell = Shell::write();

    shell.unread = unread;
    shell.sync();
}

// a roda do mouse no histórico
pub fn scroll_notes(step: isize) {
    let count = notify::History::read().items.len();
    let mut shell = Shell::write();

    shell.notes_first = shell
        .notes_first
        .saturating_add_signed(step)
        .min(count.saturating_sub(1));
}

// ---------- papel de parede ----------
