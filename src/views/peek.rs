// espiada: música, relógio, workspaces, volume, bandeja e sessão
// espiada: o relógio fica no centro; música e data à esquerda; workspaces, volume,
// bandeja e sessão à direita
use amane::{Button, Center, End, Image, Parent, Pointer, Rectangle, Row, Service, Text, Widget, children};

use super::{label, music, workspaces};
use crate::clock::Clock;
use crate::layout::{self, BUTTON, DATE, SPREAD};
use crate::settings::Settings;
use crate::mixer::{self, Mixer};
use crate::state::{self, Shell, Tab};
use crate::theme;
use crate::tray::{self, Tray};

pub fn view(shell: &Shell) -> Rectangle {
    let clock = Clock::read();
    let geometry = shell.peek_layout();

    let (show_music, show_date, show_workspaces, show_volume, show_tray, twenty_four, seconds) = {
        let settings = Settings::read();

        (
            settings.flag("pill_music"),
            settings.flag("pill_date"),
            settings.flag("pill_workspaces"),
            settings.flag("pill_volume"),
            settings.flag("pill_tray"),
            settings.flag("clock_24_hour"),
            settings.flag("clock_seconds"),
        )
    };

    let has_tray = show_tray && !Tray::read().items.is_empty();

    // girar a roda sobre a música abre a aba dela; clicar no nome também
    let music = music::view().on_scroll(|_| state::open(Tab::Music));

    let mut left_items: Vec<Box<dyn Widget>> = Vec::new();

    if show_music {
        left_items.push(Box::new(music));
    }

    left_items.push(Box::new(space(geometry.left_space)));

    if show_date {
        left_items.push(Box::new(slot(label(&clock.date, 11.0), DATE, End)));
    }

    let left = Row::new(left_items);

    let mut group: Vec<Box<dyn Widget>> = vec![
        Box::new(bell_button(shell.unread)),
        Box::new(space(layout::gap())),
    ];

    // o botão fica sempre no mesmo lugar e só existe com ícones na bandeja
    if has_tray {
        group.push(Box::new(toggle(shell.tray_open)));
        group.push(Box::new(space(layout::gap())));
    }

    group.push(Box::new(power()));

    let mut right_items: Vec<Box<dyn Widget>> = vec![Box::new(space(SPREAD))];

    if show_workspaces {
        right_items.push(Box::new(workspaces::view()));
        right_items.push(Box::new(space(SPREAD)));
    }

    if show_volume {
        right_items.push(Box::new(volume()));
    }

    right_items.push(Box::new(space(geometry.right_space)));
    right_items.push(Box::new(Row::new(group).align(Center)));

    let right = Row::new(right_items).align(Center);

    let row = Row::new(children![
        zone(left, geometry.zone),
        time(&clock, layout::clock_width(twenty_four, seconds)),
        zone(right, geometry.zone),
    ])
    .align(Center);

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .align_child(Center, Center)
        .child(row)
}

fn zone(row: Row, width: f32) -> Rectangle {
    Rectangle::new().width(width).height(24.0).child(row.align(Center))
}

fn space(width: f32) -> Rectangle {
    Rectangle::new().width(width.max(0.0)).height(1.0)
}

// clicar ou girar a roda sobre o relógio abre o menu de aplicativos
fn time(clock: &Clock, width: f32) -> Rectangle {
    slot(label(&clock.long, 15.0), width, Center)
        .cursor(Pointer)
        .on_click(|_| state::open(Tab::Apps))
        .on_scroll(|_| state::open(Tab::Apps))
}

// clique abre o mixer; a roda do mouse muda o volume geral
pub(super) fn volume() -> Rectangle {
    let master = Mixer::read().master().cloned();

    let (muted, text) = match &master {
        Some(c) if c.muted => (true, format!("{}%", c.volume)),
        Some(c) => (false, format!("{}%", c.volume)),
        None => (false, String::from("--")),
    };

    let color = if muted { theme::muted() } else { theme::text() };

    let row = Row::new(children![
        speaker(muted),
        slot(label(&text, 12.0).color(color), 34.0, Center),
    ])
    .gap(4.0)
    .align(Center);

    let button = Rectangle::new()
        .width(64.0)
        .height(24.0)
        .radius(theme::round_pill(12.0))
        .fill(theme::chip_pill(theme::surface()))
        .cursor(Pointer)
        .on_click(|_| if state::still() { state::open_section(state::Section::Mixer) })
        .align_child(Center, Center)
        .child(row);

    let Some(master) = master else {
        return button;
    };

    button.on_scroll(move |scroll| {
        let step = if scroll.y < 0.0 { 5 } else { -5 };
        let volume = (i16::from(master.volume) + step).clamp(0, 100) as u8;

        mixer::set_volume(master.kind, master.index, volume);
    })
}

// alto-falante desenhado; no mudo fica apagado e um traço o corta na diagonal
pub(super) fn speaker(muted: bool) -> Rectangle {
    speaker_in(muted, if muted { theme::muted() } else { theme::text() })
}

// o mesmo alto-falante numa cor à escolha (a tela de bloqueio o quer branco)
pub(super) fn speaker_in(muted: bool, color: amane::Color) -> Rectangle {
    crate::glyph::fa(if muted { crate::fa::VOLUME_XMARK } else { crate::fa::VOLUME_HIGH }, 17.0, 14.0, color)
}

// a bandeja abaixo da pílula, do tamanho exato dos ícones: clique abre o programa,
// botão direito mostra o menu, o do meio ativa em segundo plano
pub fn tray_bar() -> Option<Rectangle> {
    let items = Tray::read().items.clone();

    if items.is_empty() {
        return None;
    }

    let count = items.len();

    let icons: Vec<Box<dyn Widget>> = items
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            let slot = Rectangle::new()
                .width(tray::SLOT)
                .height(22.0)
                .radius(theme::round_pill(11.0))
                .cursor(Pointer)
                .align_child(Center, Center);

            let slot = match &item.icon {
                Some(path) => slot.child(
                    Rectangle::new()
                        .width(16.0)
                        .height(16.0)
                        .fill(Image::contain(crate::icons::themed(path))),
                ),
                // sem ícone: uma bolinha com a inicial
                None => slot.child(label(&item.title.chars().take(1).collect::<String>(), 11.0)),
            };

            Box::new(slot.on_click(move |button| match button {
                Button::Left => tray::activate(&item, tray::icon_x(index, count)),
                Button::Right => tray::context_menu(&item, tray::icon_x(index, count)),
                Button::Middle => tray::secondary(&item),
            })) as Box<dyn Widget>
        })
        .collect();

    Some(
        Rectangle::new()
            .width(tray::width_of(icons.len()))
            .height(tray::BAR_HEIGHT)
            .radius(tray::BAR_HEIGHT / 2.0)
            .fill(theme::background())
            .border(1.0, theme::border())
            .on_hover(state::hover)
            .align_child(Center, Center)
            .child(Row::new(icons).align(Center)),
    )
}

// ícone desenhado, para não depender de fonte de ícones
pub(super) fn power() -> Rectangle {
    let icon = crate::glyph::fa(crate::fa::POWER_OFF, 12.0, 12.0, theme::urgent());

    Rectangle::new()
        .width(24.0)
        .height(24.0)
        .radius(theme::round_pill(12.0))
        .fill(theme::chip_pill(theme::surface()))
        .cursor(Pointer)
        .on_click(|_| if state::still() { state::open_session() })
        .align_child(Center, Center)
        .child(icon)
}

pub(super) fn slot(text: Text, width: f32, align: impl Into<amane::Align>) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(24.0)
        .align_child(align, Center)
        .child(text)
}

// o botão da bandeja: três controles deslizantes; clicar abre ou fecha a bandeja
pub(super) fn toggle(open: bool) -> Rectangle {
    Rectangle::new()
        .width(BUTTON)
        .height(BUTTON)
        .radius(BUTTON / 2.0)
        .fill(theme::chip_pill(if open { theme::hover() } else { theme::surface() }))
        .cursor(Pointer)
        .on_click(|_| if state::still() { state::toggle_tray() })
        .align_child(Center, Center)
        .child(crate::glyph::fa(crate::fa::SLIDERS, 14.0, 14.0, theme::urgent()))
}

// o sino: azul com notificações novas, apagado sem elas; clicar abre o histórico
pub(super) fn bell_button(unread: u32) -> Rectangle {
    let color = if unread > 0 { theme::accent() } else { theme::muted() };

    Rectangle::new()
        .width(BUTTON)
        .height(BUTTON)
        .radius(BUTTON / 2.0)
        .fill(theme::chip_pill(theme::surface()))
        .cursor(Pointer)
        .on_click(|_| if state::still() { state::open_section(state::Section::Notifications) })
        .align_child(Center, Center)
        .child(super::bell(color))
}
