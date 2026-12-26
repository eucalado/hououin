use amane::{Center, Column, Parent, Rectangle, Row, Start, Text, children};

use super::label;
use crate::theme;

pub fn view(message: &str) -> Rectangle {
    let icon = Rectangle::new()
        .width(36.0)
        .height(36.0)
        .radius(theme::round_pill(18.0))
        .fill(theme::accent())
        .align_child(Center, Center)
        .child(Text::new("!").size(18.0).color(theme::surface()));

    // largura fixa para o texto longo ganhar reticências
    let text = Rectangle::new().width(270.0).height(40.0).child(
        Column::new(children![
            label("Aviso", 11.0).color(theme::muted()),
            Rectangle::new()
                .width(270.0)
                .height(22.0)
                .child(label(message, 14.0).elide()),
        ])
        .align(Start),
    );

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .align_child(Center, Center)
        .child(Row::new(children![icon, text]).gap(14.0).align(Center))
}
