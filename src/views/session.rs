// menu de sessão: só os ícones
use amane::{Center, Color, Parent, Pointer, Rectangle, Row, Widget};

use crate::hover::Press;
use crate::session::Session;
use crate::state;
use crate::theme;

pub fn view(confirm: Option<Session>, cursor: usize) -> Rectangle {
    let buttons = Session::ALL
        .iter()
        .enumerate()
        .map(|(index, &action)| Box::new(button(action, confirm == Some(action), index == cursor)) as Box<dyn Widget>)
        .collect();

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .align_child(Center, Center)
        .child(Row::new(buttons).gap(10.0))
}

// vermelho cheio quer dizer "clique de novo para confirmar"
pub(super) fn button(action: Session, waiting: bool, marked: bool) -> Rectangle {
    let (fill, color) = if waiting {
        (theme::urgent(), theme::surface())
    } else if action == Session::PowerOff {
        (theme::hover(), theme::urgent())
    } else {
        (theme::hover(), theme::text())
    };

    Rectangle::new()
        .width(48.0)
        .height(48.0)
        .radius(theme::round_pill(24.0))
        .fill(fill)
        .border(if marked { 2.0 } else { 0.0 }, theme::accent())
        .cursor(Pointer)
        .press_over(fill, move |_| state::choose(action))
        .align_child(Center, Center)
        .child(icon(action, color))
}

// todos num quadro de 22 x 22
pub(super) fn icon(action: Session, color: Color) -> Rectangle {
    let glyph = match action {
        Session::Lock => crate::fa::LOCK,
        Session::Suspend => crate::fa::MOON,
        Session::Logout => crate::fa::RIGHT_FROM_BRACKET,
        Session::Reboot => crate::fa::ROTATE_RIGHT,
        Session::PowerOff => crate::fa::POWER_OFF,
    };

    crate::glyph::fa(glyph, 20.0, 20.0, color)
}
