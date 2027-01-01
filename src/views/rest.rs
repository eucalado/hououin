use amane::{Center, Parent, Pointer, Rectangle, Row, Service, children};

use super::{bell, label};
use crate::clock::Clock;
use crate::state;
use crate::theme;

pub fn view(unread: u32) -> Rectangle {
    let clock = Clock::read();

    

    if unread > 0 {
        // o sino fica até as notificações serem vistas; clicar abre o histórico
        let bell = Rectangle::new()
            .width(24.0)
            .height(24.0)
            .radius(theme::round_pill(12.0))
            .cursor(Pointer)
            .on_click(|_| if state::still() { state::open_section(state::Section::Notifications) })
            .align_child(Center, Center)
            .child(bell(theme::accent()));

        // um espaço do tamanho do sino do outro lado mantém a hora no meio da pílula
        let balance = Rectangle::new().width(24.0).height(24.0);

        Rectangle::new().width(Parent).height(Parent).align_child(Center, Center).child(
            Row::new(children![balance, label(&clock.long, 15.0), bell])
                .gap(8.0)
                .align(Center),
        )
    } else {
        Rectangle::new()
            .width(Parent)
            .height(Parent)
            .align_child(Center, Center)
            .child(label(&clock.long, 15.0))
    }
}
