// a notificação que aparece na pílula por um instante
use amane::{Center, Column, Parent, Rectangle, Row, Start, children};

use super::{label, notifications};
use crate::notify::Entry;
use crate::theme;

pub fn view(entry: &Entry) -> Rectangle {
    let second = if entry.body.is_empty() { &entry.app } else { &entry.body };

    // largura fixa para o texto longo ganhar reticências
    let text = Column::new(children![
        Rectangle::new()
            .width(330.0)
            .height(22.0)
            .align_child(Start, Center)
            .child(label(&entry.summary, 14.0).elide()),
        Rectangle::new()
            .width(330.0)
            .height(18.0)
            .align_child(Start, Center)
            .child(label(second, 11.0).color(theme::muted()).elide()),
    ]);

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .align_child(Center, Center)
        .child(
            Row::new(children![notifications::icon(entry, 36.0), text])
                .gap(14.0)
                .align(Center),
        )
}
