// aba de música: capa grande à esquerda; faixa, progresso, controles e cava à direita
use crate::hover::Press;
use std::time::Duration;

use amane::{Center, Column, End, Image, Media, Point, Pointer, Rectangle, Row, Service, Size, Start, Widget, children};

use super::label;
use super::music::{Button, icon};
use crate::art;
use crate::cava::{BARS, Spectrum};
use crate::seek;
use crate::theme;

// a capa tem a altura da coluna da direita, para terminar junto com o cava
const COVER: f32 = 180.0;
const HEIGHT: f32 = 224.0;
const CAVA: f32 = 38.0;
// largura da coluna da direita: o que sobra dos 424, menos o vão
const INFO: f32 = 232.0;

pub fn view() -> Rectangle {
    let body = Rectangle::new().width(424.0).height(HEIGHT);
    let media = Media::read();

    let Some(player) = media.active() else {
        return body
            .radius(theme::round_menus(18.0))
            .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
            .align_child(Center, Center)
            .child(label("Nada tocando", 13.0).color(theme::muted()));
    };

    let cover = Rectangle::new().width(COVER).height(COVER).radius(theme::round_menus(20.0));

    let cover = match art::find(player.art_url()) {
        Some(path) => cover.fill(Image::cover(path).thumbnail(376, 376)).clip(),
        None => cover
            .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
            .align_child(Center, Center)
            .child(label("♪", 48.0).color(theme::accent())),
    };

    let title = if player.title().is_empty() {
        player.identity()
    } else {
        player.title()
    };

    let artist = if player.artist().is_empty() {
        player.identity()
    } else {
        player.artist()
    };

    let controls = Row::new(children![
        control(Button::Previous, false).press_over(theme::hover(), |_| Media::previous()),
        control(
            if player.playing() {
                Button::Pause
            } else {
                Button::Play
            },
            true
        )
        .press_over(theme::accent(), |_| Media::play_pause()),
        control(Button::Next, false).press_over(theme::hover(), |_| Media::next()),
    ])
    .gap(10.0)
    .align(Center);

    let controls = Rectangle::new()
        .width(INFO)
        .height(36.0)
        .align_child(Center, Center)
        .child(controls);

    // centralizada na altura da capa
    let info = Column::new(children![
        line(title, 14.0, theme::text()),
        space(2.0),
        line(artist, 11.0, theme::muted()),
        space(8.0),
        progress(player.name(), player.position(), player.length()),
        space(8.0),
        controls,
    ]);

    let info = Rectangle::new()
        .width(INFO)
        .height(COVER)
        .align_child(Center, Center)
        .child(info);

    // o cava ocupa a largura toda, embaixo da capa e das informações
    body.align_child(Center, Start).child(
        Column::new(children![
            Row::new(children![cover, info]).gap(12.0).align(Start),
            space_wide(HEIGHT - COVER - CAVA),
            spectrum(),
        ]),
    )
}

fn space_wide(height: f32) -> Rectangle {
    Rectangle::new().width(424.0).height(height)
}

fn space(height: f32) -> Rectangle {
    Rectangle::new().width(INFO).height(height)
}

// centralizado quando cabe; com reticências quando não cabe
fn line(text: &str, size: f32, color: amane::Color) -> Rectangle {
    let content = label(text, size).color(color);
    let fits = matches!(content.width(), Size::Fixed(width) if width <= INFO);

    let content = if fits { content } else { content.elide() };

    Rectangle::new()
        .width(INFO)
        .height(size + 6.0)
        .align_child(Center, Center)
        .child(content)
}

// clicar ou arrastar na barra pula para aquele ponto
fn progress(player: &str, position: Duration, length: Duration) -> Rectangle {
    seek_bar(player, position, length, INFO)
}

// a barra de progresso de uma largura qualquer
pub(super) fn seek_bar(player: &str, position: Duration, length: Duration, width: f32) -> Rectangle {
    seek_bar_colored(player, position, length, width, theme::hover(), theme::accent())
}

// a mesma barra, com as cores do trilho e do preenchimento à escolha
pub(super) fn seek_bar_colored(player: &str, position: Duration, length: Duration, width: f32, track: amane::Color, fill: amane::Color) -> Rectangle {
    let area = Rectangle::new()
        .width(width)
        .height(14.0)
        .align_child(Start, Center);

    // transmissões ao vivo não têm duração
    if length.is_zero() {
        return area;
    }

    let level = (position.as_secs_f32() / length.as_secs_f32()).clamp(0.0, 1.0);
    let player = player.to_string();

    area.cursor(Pointer)
        .on_drag(move |point: Point| {
            let target = length.mul_f32((point.x / width).clamp(0.0, 1.0));

            seek::to(&player, position, target);
        })
        .child(
            Rectangle::new()
                .width(width)
                .height(5.0)
                .radius(2.5)
                .fill(track)
                .child(
                    Rectangle::new()
                        .width((width * level).max(5.0))
                        .height(5.0)
                        .radius(2.5)
                        .fill(fill),
                ),
        )
}

pub(super) fn control(kind: Button, main: bool) -> Rectangle {
    let (size, fill, color) = if main {
        (36.0, theme::accent(), theme::surface())
    } else {
        (30.0, theme::hover(), theme::text())
    };

    Rectangle::new()
        .width(size)
        .height(size)
        .radius(size / 2.0)
        .fill(fill)
        .cursor(Pointer)
        .align_child(Center, Center)
        .child(icon(kind, color))
}

// uma fileira de pontos que sobem com o som
fn spectrum() -> Rectangle {
    let spectrum = Spectrum::read();

    let card = Rectangle::new()
        .width(424.0)
        .height(CAVA)
        .radius(CAVA / 2.0)
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .align_child(Center, Center);

    if spectrum.missing {
        return card.child(label("Instale o cava", 11.0).color(theme::muted()));
    }

    let bars = (0..BARS)
        .map(|index| {
            let level = f32::from(spectrum.bars.get(index).copied().unwrap_or(0).min(100));

            let bar = Rectangle::new()
                .width(7.0)
                .height((level / 100.0 * 26.0).max(7.0))
                .radius(3.5)
                .fill(theme::accent());

            Box::new(bar) as Box<dyn Widget>
        })
        .collect();

    card.child(
        Rectangle::new()
            .width(396.0)
            .height(28.0)
            .align_child(Center, End)
            .child(Row::new(bars).gap(4.0).align(End)),
    )
}

// ---------- aparência completa ----------

const C_WIDTH: f32 = 424.0;
const C_HEIGHT: f32 = super::panel::COMPLETE_BODY_HEIGHT;
const C_COVER: f32 = 137.0;
const C_MARGIN: f32 = 19.0;
// a coluna da direita: começa depois da capa e vai até a margem de lá
const C_LEFT: f32 = 176.0;
const C_INFO: f32 = 227.0;
// o espectro: da margem da capa ao fim da barra, apoiado perto do pé do cartão
const C_SPECTRUM: f32 = 383.0;
const C_BAR: f32 = 6.0;
const C_BARS_HEIGHT: f32 = 77.0;
const C_FLOOR: f32 = 267.0;

// um cartão só: capa, título, barra com os tempos, três botões e o espectro embaixo
pub fn complete() -> Rectangle {
    let card = Rectangle::new()
        .width(C_WIDTH)
        .height(C_HEIGHT)
        .radius(theme::round_menus(16.0))
        .fill(theme::chip_shell(theme::surface()))
        .border(theme::outline_width(), theme::outline());

    let media = Media::read();

    let Some(player) = media.active() else {
        return card.align_child(Center, Center).child(label("Nada tocando", 13.0).color(theme::muted()));
    };

    let cover = Rectangle::new().width(C_COVER).height(C_COVER).radius(theme::round_menus(16.0));

    let cover = match art::find(player.art_url()) {
        Some(path) => cover.fill(Image::cover(path).thumbnail(274, 274)).clip(),
        None => cover
            .fill(theme::hover())
            .align_child(Center, Center)
            .child(crate::glyph::fa(crate::fa::MUSIC, 44.0, 44.0, theme::surface())),
    };

    let title = if player.title().is_empty() { player.identity() } else { player.title() };
    let artist = if player.artist().is_empty() { player.identity() } else { player.artist() };

    let (position, length) = (player.position(), player.length());

    // transmissões ao vivo não têm duração: ficam sem os tempos
    let (elapsed, total) = if length.is_zero() { (String::new(), String::new()) } else { (time(position), time(length)) };

    let times = Row::new(children![
        Rectangle::new().width(C_INFO / 2.0).height(12.0).align_child(Start, Center).child(label(&elapsed, 9.0).color(theme::muted())),
        Rectangle::new().width(C_INFO / 2.0).height(12.0).align_child(amane::End, Center).child(label(&total, 9.0).color(theme::muted())),
    ]);

    let buttons = Row::new(children![
        round_button(Button::Previous, 31.0, false).press_over(theme::hover(), |_| Media::previous()),
        round_button(if player.playing() { Button::Pause } else { Button::Play }, 40.0, true)
            .press_over(theme::accent(), |_| Media::play_pause()),
        round_button(Button::Next, 31.0, false).press_over(theme::hover(), |_| Media::next()),
    ])
    .gap(11.0)
    .align(Center);

    let layers: Vec<Box<dyn Widget>> = vec![
        Box::new(cover.translate(C_MARGIN, C_MARGIN)),
        Box::new(track_line(title, 13.0, theme::text()).translate(C_LEFT, 40.0)),
        Box::new(track_line(artist, 11.0, theme::muted()).translate(C_LEFT, 62.0)),
        Box::new(seek_bar(player.name(), position, length, C_INFO).translate(C_LEFT, 90.0)),
        Box::new(Rectangle::new().width(C_INFO).height(12.0).child(times).translate(C_LEFT, 105.0)),
        Box::new(Rectangle::new().width(C_INFO).height(40.0).align_child(Center, Center).child(buttons).translate(C_LEFT, 124.0)),
        Box::new(bars().translate(C_MARGIN, C_FLOOR - C_BARS_HEIGHT)),
    ];

    card.child(amane::Stack::new(layers))
}

fn time(duration: Duration) -> String {
    let seconds = duration.as_secs();

    if seconds < 3600 {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    } else {
        format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
    }
}

// título e artista vêm do player: não passam pela tradução
fn track_line(content: &str, size: f32, color: amane::Color) -> Rectangle {
    let text = amane::Text::new(content).size(size).weight(amane::Weight::Light).color(color);
    let fits = matches!(text.width(), Size::Fixed(width) if width <= C_INFO);

    Rectangle::new()
        .width(C_INFO)
        .height(size + 6.0)
        .align_child(Start, Center)
        .child(if fits { text } else { text.elide() })
}

fn round_button(kind: Button, size: f32, main: bool) -> Rectangle {
    let (fill, color) = if main { (theme::accent(), theme::surface()) } else { (theme::hover(), theme::text()) };

    Rectangle::new()
        .width(size)
        .height(size)
        .radius(size / 2.0)
        .fill(fill)
        .cursor(Pointer)
        .align_child(Center, Center)
        .child(icon(kind, color))
}

// as barras do espectro, alternando o acento e o tom suave
fn bars() -> Rectangle {
    let spectrum = Spectrum::read();
    let area = Rectangle::new().width(C_SPECTRUM).height(C_BARS_HEIGHT);

    if spectrum.missing {
        return area.align_child(Center, Center).child(label("Instale o cava", 11.0).color(theme::muted()));
    }

    let bars = (0..BARS)
        .map(|index| {
            let level = f32::from(spectrum.bars.get(index).copied().unwrap_or(0).min(100));

            let bar = Rectangle::new()
                .width(C_BAR)
                .height((level / 100.0 * C_BARS_HEIGHT).max(C_BAR * 2.0))
                .radius(C_BAR / 2.0)
                .fill(if index % 2 == 0 { theme::hover() } else { theme::accent() });

            Box::new(bar) as Box<dyn Widget>
        })
        .collect();

    let gap = (C_SPECTRUM - BARS as f32 * C_BAR) / (BARS as f32 - 1.0);

    area.align_child(Start, End).child(Row::new(bars).gap(gap).align(End))
}
