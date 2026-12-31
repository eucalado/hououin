// a pílula em repouso e na espiada: passar o mouse e a bandeja
use super::*;

pub fn toggle_tray() {
    let mut shell = Shell::write();

    shell.tray_open = !shell.tray_open;
    shell.sync();
}

// clicar na pílula estendida fecha primeiro o menu de um ícone, depois a bandeja;
// sem nenhum dos dois, abre o menu de aplicativos
pub fn peek_click() {
    if TrayMenu::read().open {
        tray::close_menu();
        return;
    }

    {
        let mut shell = Shell::write();

        if shell.tray_open {
            shell.tray_open = false;
            shell.sync();
            return;
        }
    }

    open(Tab::Overview);
}

// o mouse entra ou sai do menu de um ícone: sair (sem ir para a pílula) fecha o menu e a pílula
pub fn menu_hover(inside: bool) {
    let ticket = {
        let mut shell = Shell::write();

        shell.hover_ticket += 1;

        if inside {
            shell.menu_hovered = true;
            shell.hovered = true;
            return;
        }

        shell.menu_hovered = false;
        shell.hover_ticket
    };

    leave_later(ticket);
}

pub fn set_tray_menu(open: bool) {
    let mut shell = Shell::write();

    shell.tray_menu = open;

    // com o menu de um ícone aberto, a bandeja some
    if open {
        shell.tray_open = false;
    } else {
        shell.menu_hovered = false;
    }

    shell.sync();
}

pub fn set_tray_width(width: f32) {
    let mut shell = Shell::write();

    shell.tray_width = width;
    shell.sync();
}

pub fn hover(inside: bool) {
    // na rolagem a pílula não estende: o mouse em cima só segura a contagem de volta
    if crate::scroller::enabled() {
        scroll_hover(inside);
        return;
    }

    let ticket = {
        let mut shell = Shell::write();

        shell.hover_ticket += 1;

        if inside {
            let delay = Settings::read().number("pill_extend_delay").clamp(0.0, 3.0);

            // com atraso, só estende se o mouse continuar em cima até o fim da espera
            if delay > 0.0 {
                let ticket = shell.hover_ticket;

                drop(shell);
                extend_later(ticket, Duration::from_secs_f32(delay));
                return;
            }

            extend(&mut shell);
            return;
        }

        shell.hover_ticket
    };

    leave_later(ticket);
}

fn extend(shell: &mut Shell) {
    shell.hovered = true;

    // o mouse em cima troca o aviso de volume pela espiada
    if shell.volume.is_some() {
        shell.alerting = false;
    }

    shell.sync();
}

fn extend_later(ticket: u64, delay: Duration) {
    thread::spawn(move || {
        thread::sleep(delay);

        let mut shell = Shell::write();

        // o mouse saiu (ou entrou de novo) nesse meio-tempo: esta espera não vale mais
        if shell.hover_ticket == ticket {
            extend(&mut shell);
        }
    });
}

// um instante depois de o mouse sair, a pílula (e um menu de ícone aberto) se fecham
pub(super) fn leave_later(ticket: u64) {
    thread::spawn(move || {
        thread::sleep(LEAVE_DELAY);

        let menu = {
            let mut shell = Shell::write();

            if shell.hover_ticket != ticket {
                return;
            }

            shell.hovered = false;
            shell.sync();
            shell.tray_menu
        };

        if menu {
            tray::close_menu();
        }
    });
}
