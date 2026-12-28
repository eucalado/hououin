// volume geral e por aplicativo, na saída ou na entrada
use amane::{Center, Color, Point, Pointer, Rectangle, Row, Start, children};

use crate::hover::Press;
use super::label;
use crate::mixer::{self, Channel};
use crate::theme;

const SLIDER: f32 = 204.0;
pub(super) const ROW: f32 = 34.0;

pub(super) fn row(channel: &Channel, input: bool) -> Rectangle {
    let (kind, index) = (channel.kind, channel.index);

    let color = if channel.muted {
        theme::urgent()
    } else {
        theme::text()
    };

    let mute = Rectangle::new()
        .width(26.0)
        .height(26.0)
        .radius(theme::full_radius(26.0))
        .fill(theme::hover())
        .cursor(Pointer)
        .press_over(theme::hover(), move |_| mixer::toggle_mute(kind, index))
        .align_child(Center, Center)
        .child(icon(input, channel.muted, color));

    let name = Rectangle::new()
        .width(106.0)
        .height(20.0)
        .align_child(Start, Center)
        .child(label(&channel.name, 11.0).elide());

    let level = f32::from(channel.volume.min(100)) / 100.0;

    let track = Rectangle::new()
        .width(SLIDER)
        .height(6.0)
        .radius(3.0)
        .fill(theme::hover())
        .align_child(Start, Center)
        .child(
            Rectangle::new()
                .width((SLIDER * level).max(6.0))
                .height(6.0)
                .radius(3.0)
                .fill(if channel.muted {
                    theme::muted()
                } else {
                    theme::accent()
                }),
        );

    // a área de arrasto é mais alta que o traço, para ser fácil de pegar
    let slider = Rectangle::new()
        .width(SLIDER)
        .height(24.0)
        .cursor(Pointer)
        .on_drag(move |point: Point| {
            let level = (point.x / SLIDER).clamp(0.0, 1.0);

            mixer::set_volume(kind, index, (level * 100.0).round() as u8);
        })
        .align_child(Start, Center)
        .child(track);

    let percent = Rectangle::new()
        .width(40.0)
        .height(20.0)
        .align_child(Center, Center)
        .child(label(&format!("{}%", channel.volume), 11.0).color(theme::muted()));

    Rectangle::new()
        .width(408.0)
        .height(ROW)
        .align_child(Center, Center)
        .child(
            Row::new(children![mute, name, slider, percent])
                .gap(8.0)
                .align(Center),
        )
}

// alto-falante ou microfone, riscado quando mudo
pub(super) fn icon(input: bool, muted: bool, color: Color) -> Rectangle {
    let glyph = match (input, muted) {
        (true, false) => crate::fa::MICROPHONE,
        (true, true) => crate::fa::MICROPHONE_SLASH,
        (false, false) => crate::fa::VOLUME_HIGH,
        (false, true) => crate::fa::VOLUME_XMARK,
    };

    crate::glyph::fa(glyph, 14.0, 14.0, color)
}
