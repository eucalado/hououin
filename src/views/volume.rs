// aviso de volume: barra e porcentagem
use amane::{Center, Column, Parent, Rectangle, Row, Start, children};

use super::label;
use crate::theme;

const BAR: f32 = 220.0;

pub fn view(volume: u8, muted: bool, device: &str) -> Rectangle {
    let (name, color) = if muted {
        ("Mudo", theme::urgent())
    } else {
        ("Volume", theme::accent())
    };

    let level = f32::from(volume.min(100)) / 100.0;

    let bar = Rectangle::new()
        .width(BAR)
        .height(8.0)
        .radius(4.0)
        .fill(theme::chip_pill(theme::hover()))
        .align_child(Start, Center)
        .child(
            Rectangle::new()
                .width((BAR * level).max(8.0))
                .height(8.0)
                .radius(4.0)
                .fill(color),
        );

    let title = Rectangle::new()
        .width(52.0)
        .height(20.0)
        .align_child(Start, Center)
        .child(label(name, 12.0));

    let percent = Rectangle::new()
        .width(36.0)
        .height(20.0)
        .align_child(Center, Center)
        .child(label(&format!("{volume}%"), 11.0).color(theme::muted()));

    let row = Row::new(children![title, bar, percent]).gap(10.0).align(Center);

    // o dispositivo de saída fica acima da barra
    let device = Rectangle::new()
        .width(BAR + 52.0 + 36.0 + 20.0)
        .height(14.0)
        .align_child(Center, Center)
        .child(label(device, 10.0).color(theme::muted()).elide());

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .align_child(Center, Center)
        .child(Column::new(children![device, row]).gap(4.0).align(Center))
}
