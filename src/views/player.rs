// aba de música: capa grande à esquerda; faixa, progresso, controles e cava à direita
use crate::hover::Press;
use std::time::Duration;

use amane::{Center, Column, End, Image, Media, Point, Pointer, Rectangle, Row, Service, Size, Start, Widget, children};

use super::label;
use super::music::{Button, icon};
use crate::art;
use crate::cava::{BARS, Spectrum};
use crate::playback;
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

const C_COVER: f32 = 136.0;
const C_INFO: f32 = 424.0 - C_COVER - 12.0;

pub fn complete() -> Rectangle {
    let body = Rectangle::new().width(424.0).height(260.0);
    let media = Media::read();

    let Some(player) = media.active() else {
        return body
            .radius(theme::round_menus(18.0))
            .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
            .align_child(Center, Center)
            .child(label("Nada tocando", 13.0).color(theme::muted()));
    };

    let name = player.name().to_string();
    let extra = playback::extra(&name);

    let cover = Rectangle::new().width(C_COVER).height(C_COVER).radius(theme::round_menus(20.0));

    let cover = match art::find(player.art_url()) {
        Some(path) => cover.fill(Image::cover(path).thumbnail(272, 272)).clip(),
        None => cover.fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline()).align_child(Center, Center).child(label("♪", 44.0).color(theme::accent())),
    };

    let title = if player.title().is_empty() { player.identity() } else { player.title() };
    let artist = if player.artist().is_empty() { player.identity() } else { player.artist() };

    // o título (e o artista) dão lugar à lista de reprodução quando ela é aberta
    let heading = if playback::list_open() {
        playlist(&extra)
    } else {
        Rectangle::new().width(C_INFO).height(C_COVER - 20.0).align_child(Center, Center).child(
            Column::new(children![wide_line(title, 15.0, theme::text()), wide_line(artist, 11.0, theme::muted())]).gap(2.0),
        )
    };

    let info = Rectangle::new().width(C_INFO).height(C_COVER).child(
        Column::new(vec![
            Box::new(Rectangle::new().width(C_INFO).height(C_COVER - 20.0).child(heading)) as Box<dyn Widget>,
            Box::new(seek_bar(player.name(), player.position(), player.length(), C_INFO)),
        ])
        .align(Center),
    );

    let like = playback::liked(player.title(), player.artist());
    let (liked_title, liked_artist) = (player.title().to_string(), player.artist().to_string());

    let (shuffle_name, repeat_name, list_name) = (name.clone(), name.clone(), name.clone());
    let _ = list_name;

    let controls = Row::new(children![
        tool(shuffle(extra.shuffle == Some(true)), extra.shuffle == Some(true), extra.shuffle.is_some())
            .press_over(tool_base(extra.shuffle == Some(true)), move |_| playback::toggle_shuffle(&shuffle_name)),
        tool(repeat(extra.repeat.as_deref()), extra.repeat.as_deref().is_some_and(|r| r != "None"), extra.repeat.is_some())
            .press_over(tool_base(extra.repeat.as_deref().is_some_and(|r| r != "None")), move |_| playback::cycle_repeat(&repeat_name)),
        control(Button::Previous, false).press_over(theme::hover(), |_| Media::previous()),
        control(if player.playing() { Button::Pause } else { Button::Play }, true).press_over(theme::accent(), |_| Media::play_pause()),
        control(Button::Next, false).press_over(theme::hover(), |_| Media::next()),
        tool(list(), playback::list_open(), true).press_over(tool_base(playback::list_open()), |_| playback::toggle_list()),
        tool(heart(like), like, true).press_over(tool_base(like), move |_| playback::toggle_like(&liked_title, &liked_artist)),
    ])
    .gap(10.0)
    .align(Center);

    let controls = Rectangle::new().width(424.0).height(44.0).align_child(Center, Center).child(controls);

    body.child(
        Column::new(children![
            Row::new(children![cover, info]).gap(12.0).align(Start),
            controls,
            spectrum_tall(),
        ])
        .gap(8.0),
    )
}

fn tool_base(on: bool) -> amane::Color {
    if on { theme::hover() } else { amane::Color::TRANSPARENT }
}

// um botão sem fundo; aceso (mais claro, com o acento) quando ligado e apagado quando o player não tem o recurso
fn tool(icon: Vec<Box<dyn crate::glyph::Shape>>, on: bool, available: bool) -> Rectangle {
    let _ = (on, available);

    Rectangle::new()
        .width(30.0)
        .height(30.0)
        .radius(theme::round_pill(15.0))
        .fill(tool_base(on))
        .cursor(Pointer)
        .align_child(Center, Center)
        .opacity(if available { 1.0 } else { 0.35 })
        .child(Rectangle::new().width(18.0).height(18.0).child(crate::glyph::Canvas::new().width(18.0).height(18.0).shapes(icon)))
}

fn wide_line(text: &str, size: f32, color: amane::Color) -> Rectangle {
    let content = label(text, size).color(color);
    let fits = matches!(content.width(), Size::Fixed(width) if width <= C_INFO);

    Rectangle::new().width(C_INFO).height(size + 6.0).align_child(Center, Center).child(if fits { content } else { content.elide() })
}

// as faixas da lista (a atual é a que toca); sem lista, o motivo
fn playlist(extra: &playback::Extra) -> Rectangle {
    let area = Rectangle::new().width(C_INFO).height(C_COVER - 20.0);

    if extra.tracks.is_empty() {
        return area.align_child(Center, Center).child(label("Este player não expõe a lista de reprodução", 11.0).color(theme::muted()).elide());
    }

    let rows: Vec<Box<dyn Widget>> = extra
        .tracks
        .iter()
        .map(|track| {
            let (player, id) = (extra.player.clone(), track.id.clone());

            Box::new(
                Rectangle::new()
                    .width(C_INFO)
                    .height(22.0)
                    .radius(theme::round_menus(8.0))
                    .cursor(Pointer)
                    .padding(amane::Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 })
                    .align_child(Start, Center)
                    .child(label(if track.title.is_empty() { "(sem título)" } else { &track.title }, 11.0).color(theme::text()).elide())
                    .press(move |_| playback::go_to(&player, &id)),
            ) as Box<dyn Widget>
        })
        .collect();

    area.clip().child(amane::ScrollArea::new("playlist", Column::new(rows).gap(2.0)).width(C_INFO).height(C_COVER - 20.0))
}

// o espectro com a altura da faixa de baixo
fn spectrum_tall() -> Rectangle {
    spectrum()
}

fn glyph(svg: &str, color: amane::Color) -> Vec<Box<dyn crate::glyph::Shape>> {
    use crate::glyph::Shape as _;

    vec![Box::new(crate::glyph::Icon::new(svg).fill(color))]
}

fn shuffle(on: bool) -> Vec<Box<dyn crate::glyph::Shape>> {
    glyph(crate::fa::SHUFFLE, if on { theme::accent() } else { theme::text() })
}

fn repeat(mode: Option<&str>) -> Vec<Box<dyn crate::glyph::Shape>> {
    use crate::glyph::Shape as _;

    let color = if mode.is_some_and(|mode| mode != "None") { theme::accent() } else { theme::text() };

    let mut shapes = glyph(crate::fa::REPEAT, color);

    // repetir a faixa: um "1" no meio
    if mode == Some("Track") {
        shapes.push(Box::new(crate::glyph::Icon::new(crate::fa::ONE).within(7.0, 6.0, 4.0, 6.0).fill(color)));
    }

    shapes
}

fn list() -> Vec<Box<dyn crate::glyph::Shape>> {
    glyph(crate::fa::LIST, theme::text())
}

fn heart(on: bool) -> Vec<Box<dyn crate::glyph::Shape>> {
    let color = if on { theme::accent() } else { theme::text() };

    glyph(if on { crate::fa::HEART } else { crate::fa::HEART_REGULAR }, color)
}
