// a música do player ativo (qualquer um que fale MPRIS)
use amane::{Center, Color, Media, Pointer, Rectangle, Row, Service, Start, children};

use super::{capsule, label};
use crate::state::{self, Tab};
use crate::theme;

const WIDTH: f32 = 190.0;

#[derive(Clone, Copy)]
pub enum Button {
    Previous,
    Play,
    Pause,
    Next,
}

pub fn view() -> Rectangle {
    let media = Media::read();

    let Some(player) = media.active() else {
        return capsule("Sem música", WIDTH);
    };

    // alguns players não informam o título
    let title = if player.title().is_empty() {
        player.identity()
    } else {
        player.title()
    };

    let toggle = if player.playing() {
        Button::Pause
    } else {
        Button::Play
    };

    let name = Rectangle::new()
        .width(104.0)
        .height(20.0)
        .cursor(Pointer)
        .on_click(|_| if state::still() { state::open(Tab::Music) })
        .align_child(Start, Center)
        .child(label(title, 11.0).elide());

    let row = Row::new(children![
        name,
        button(Button::Previous).on_click(|_| if state::still() { Media::previous() }),
        button(toggle).on_click(|_| if state::still() { Media::play_pause() }),
        button(Button::Next).on_click(|_| if state::still() { Media::next() }),
    ])
    .gap(2.0)
    .align(Center);

    Rectangle::new()
        .width(WIDTH)
        .height(24.0)
        .radius(theme::full_radius(24.0))
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .align_child(Center, Center)
        .child(row)
}

fn button(kind: Button) -> Rectangle {
    Rectangle::new()
        .width(24.0)
        .height(24.0)
        .radius(theme::full_radius(24.0))
        .cursor(Pointer)
        .align_child(Center, Center)
        .child(icon(kind, theme::text()))
}

pub fn icon(kind: Button, color: Color) -> Rectangle {
    icon_sized(kind, color, 10.0)
}

// o mesmo ícone num desenho de `side` por `side`: o traço cresce junto, e fica nítido em vez de esticado
pub fn icon_sized(kind: Button, color: Color, side: f32) -> Rectangle {
    let glyph = match kind {
        Button::Play => crate::fa::PLAY,
        Button::Pause => crate::fa::PAUSE,
        Button::Previous => crate::fa::BACKWARD_STEP,
        Button::Next => crate::fa::FORWARD_STEP,
    };

    crate::glyph::fa(glyph, side, side, color)
}
