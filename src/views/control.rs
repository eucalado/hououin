// as páginas que os botões da overview abrem: notificações, área de transferência, rede e som (com gavetas que abrem e fecham)
use amane::{Audio, Cap, Center, Color, Column, Point, Pointer, Rectangle, Row, ScrollArea, Service, Start, Widget, children};
use crate::glyph::{Arc, Canvas, Shape};

use crate::hover::Press;
use super::label;
use super::mixer::{self as apps, ROW};
use super::overview::mic;
use super::peek::speaker;
use crate::mixer::{self, Mixer};
use crate::network::{self, Link, Network};
use crate::notify::{self, History};
use crate::state::{self, Drawer, Shell};
use crate::theme;

const WIDTH: f32 = 424.0;

// um cartão do mesmo estilo do resto
fn card(width: f32, height: f32) -> Rectangle {
    Rectangle::new().width(width).height(height).radius(theme::card_radius()).fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
}

// ---------- rede ----------

// três arcos e um ponto; os arcos acendem conforme o sinal
pub(super) fn wifi_icon(lit: usize, color: Color, dim: Color) -> Rectangle {
    let mut shapes: Vec<Box<dyn Shape>> = Vec::new();

    for (index, radius) in [14.0, 9.5, 5.0].into_iter().enumerate() {
        // o menor arco é o primeiro a acender
        let on = lit >= 3 - index;

        shapes.push(Box::new(
            Arc::new()
                .center(13.0, 19.0)
                .radius(radius)
                .start(-45.0)
                .sweep(90.0)
                .stroke(1.8, if on { color } else { dim })
                .cap(Cap::Round),
        ));
    }

    shapes.push(Box::new(Arc::new().center(13.0, 19.0).radius(1.2).start(0.0).sweep(360.0).stroke(2.4, color)));

    Canvas::new().width(26.0).height(22.0).shapes(shapes)
}

pub(super) fn cable_icon(color: Color) -> Rectangle {
    // o quadro dos ícones de rede é de 26 por 22; o cabo ocupa o meio
    Rectangle::new().width(26.0).height(22.0).align_child(Center, Center).child(crate::glyph::fa(crate::fa::ETHERNET, 18.0, 18.0, color))
}

// `usable`: sem adaptador Wi-Fi o interruptor aparece apagado e não responde
fn switch(on: bool, usable: bool) -> Rectangle {
    let knob = Rectangle::new().width(18.0).height(18.0).radius(9.0).fill(if on {
        theme::on_accent()
    } else {
        theme::muted()
    });

    let track = Rectangle::new()
        .width(42.0)
        .height(24.0)
        .radius(theme::full_radius(24.0))
        .fill(if on { theme::accent() } else { theme::hover() });

    let track = if usable {
        track.cursor(Pointer).press_over(if on { theme::accent() } else { theme::hover() }, |_| network::toggle_wifi())
    } else {
        track.opacity(0.4)
    };

    if on {
        track.align_child(amane::End, Center).padding(amane::Padding { top: 0.0, right: 3.0, bottom: 0.0, left: 0.0 }).child(knob)
    } else {
        track.align_child(Start, Center).padding(amane::Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 3.0 }).child(knob)
    }
}

fn text(width: f32, size: f32, color: Color, content: &str) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(size + 5.0)
        .align_child(Start, Center)
        .child(label(content, size).color(color).elide())
}

// ---------- som ----------

const TRACK: f32 = 262.0;

fn chevron(open: bool, color: Color) -> Rectangle {
    crate::glyph::fa(if open { crate::fa::CHEVRON_UP } else { crate::fa::CHEVRON_DOWN }, 12.0, 7.0, color)
}

// um nível: o ícone silencia, a barra se arrasta, a seta abre a gaveta com o resto
#[allow(clippy::too_many_arguments)] // ícone, nível e os quatro gestos da linha
fn slider_row(
    icon: Rectangle,
    level: u8,
    muted: bool,
    set: fn(u8),
    toggle: fn(),
    drawer: Drawer,
    open: bool,
    height: f32,
) -> Rectangle {
    let mute = Rectangle::new()
        .width(30.0)
        .height(30.0)
        .radius(theme::full_radius(30.0))
        .fill(theme::hover())
        .cursor(Pointer)
        .press_over(theme::hover(), move |_| toggle())
        .align_child(Center, Center)
        .child(icon);

    let fill = Rectangle::new()
        .width((TRACK * f32::from(level.min(100)) / 100.0).max(14.0))
        .height(14.0)
        .radius(7.0)
        .fill(if muted { theme::muted() } else { theme::accent() });

    let track = Rectangle::new()
        .width(TRACK)
        .height(30.0)
        .cursor(Pointer)
        .on_drag(move |point: Point| set(((point.x / TRACK).clamp(0.0, 1.0) * 100.0).round() as u8))
        .align_child(Start, Center)
        .child(
            Rectangle::new()
                .width(TRACK)
                .height(14.0)
                .radius(7.0)
                .fill(theme::hover())
                .align_child(Start, Center)
                .child(fill),
        );

    let percent = Rectangle::new()
        .width(34.0)
        .height(20.0)
        .align_child(Center, Center)
        .child(label(&format!("{level}%"), 11.0).color(theme::muted()));

    let arrow = Rectangle::new()
        .width(30.0)
        .height(30.0)
        .radius(theme::full_radius(30.0))
        .cursor(Pointer)
        .press(move |_| state::toggle_drawer(drawer))
        .align_child(Center, Center)
        .child(chevron(open, if open { theme::accent() } else { theme::muted() }));

    card(WIDTH, height)
        .align_child(Center, Center)
        .child(Row::new(children![mute, track, percent, arrow]).gap(6.0).align(Center))
}

// ---------- gavetas ----------

fn drawer_card_in(id: &'static str, rows: Vec<Box<dyn Widget>>, top: f32) -> Rectangle {
    let height = (rows.len() as f32 * ROW).max(ROW);
    let list = Column::new(rows).height(height);

    card(WIDTH, top).align_child(Center, Center).child(
        Rectangle::new()
            .width(WIDTH - 16.0)
            .height(top - 12.0)
            .clip()
            .child(ScrollArea::new(id, list).width(WIDTH - 16.0).height(top - 12.0)),
    )
}

fn message(content: &str) -> Box<dyn Widget> {
    Box::new(
        Rectangle::new()
            .width(WIDTH - 16.0)
            .height(ROW)
            .align_child(Center, Center)
            .child(label(content, 11.0).color(theme::muted())),
    )
}

// os aplicativos tocando (ou gravando): a lista que a aba antiga mostrava
fn drawer_apps_in(input: bool, top: f32) -> Rectangle {
    let mixer = Mixer::read();
    let channels = if input { &mixer.input } else { &mixer.output };

    let mut rows: Vec<Box<dyn Widget>> = channels
        .iter()
        .skip(1)
        .map(|channel| Box::new(apps::row(channel, input)) as Box<dyn Widget>)
        .collect();

    if rows.is_empty() && !crate::deps::has("pactl") {
        rows.push(message("Instale o pactl (pacote libpulse) para ver os aplicativos"));
    } else if rows.is_empty() {
        rows.push(message(if input { "Nenhum aplicativo gravando" } else { "Nenhum aplicativo tocando" }));
    }

    drawer_card_in(if input { "cc-apps-in" } else { "cc-apps-out" }, rows, top)
}

// todas as entradas de áudio; tocar em uma a torna a padrão
fn drawer_inputs_in(top: f32) -> Rectangle {
    let mixer = Mixer::read();

    let mut rows: Vec<Box<dyn Widget>> = mixer
        .sources
        .iter()
        .map(|source| {
            let name = source.name.clone();

            let dot = Rectangle::new()
                .width(14.0)
                .height(14.0)
                .radius(7.0)
                .border(1.5, if source.default { theme::accent() } else { theme::muted() })
                .align_child(Center, Center)
                .child(
                    Rectangle::new()
                        .width(6.0)
                        .height(6.0)
                        .radius(3.0)
                        .fill(if source.default { theme::accent() } else { Color::TRANSPARENT }),
                );

            Box::new(
                Rectangle::new()
                    .width(WIDTH - 16.0)
                    .height(ROW)
                    .radius(theme::button_radius())
                    .cursor(Pointer)
                    .press(move |_| mixer::set_default_source(name.clone()))
                    .align_child(Start, Center)
                    .padding(amane::Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 10.0 })
                    .child(
                        Row::new(children![
                            dot,
                            Rectangle::new()
                                .width(WIDTH - 62.0)
                                .height(20.0)
                                .align_child(Start, Center)
                                .child(label(&source.description, 12.0).color(if source.default {
                                    theme::text()
                                } else {
                                    theme::muted()
                                }).elide()),
                        ])
                        .gap(10.0)
                        .align(Center),
                    ),
            ) as Box<dyn Widget>
        })
        .collect();

    if rows.is_empty() {
        rows.push(message("Nenhuma entrada de áudio"));
    }

    drawer_card_in("cc-inputs", rows, top)
}

include!("control_complete.rs");
