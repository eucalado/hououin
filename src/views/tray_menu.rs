// o menu de contexto de um ícone da bandeja
use amane::{Center, Color, Column, Padding, Pointer, Rectangle, Row, Start, Widget, children};

use super::label;
use crate::theme;
use crate::tray::{self, Entry, MENU_PADDING, MENU_WIDTH, ROW, SEPARATOR, Toggle, TrayMenu};

const INNER: f32 = MENU_WIDTH - MENU_PADDING * 2.0;
const MARK: f32 = 14.0;
const TEXT: f32 = INNER - MARK - 14.0 - 12.0 - 16.0;

pub fn view(menu: &TrayMenu) -> Rectangle {
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    if !menu.trail.is_empty() {
        rows.push(Box::new(back()));
    }

    for entry in menu.current() {
        rows.push(if entry.separator {
            Box::new(separator())
        } else {
            Box::new(row(entry, menu.hovered == Some(entry.id)))
        });
    }

    Rectangle::new()
        .width(MENU_WIDTH)
        .height(menu.height())
        .radius(theme::card_radius())
        .fill(theme::background())
        .border(1.0, theme::border())
        .clip()
        .on_hover(crate::state::menu_hover)
        .padding(Padding {
            top: MENU_PADDING,
            right: MENU_PADDING,
            bottom: MENU_PADDING,
            left: MENU_PADDING,
        })
        .child(Column::new(rows))
}

fn separator() -> Rectangle {
    Rectangle::new()
        .width(INNER)
        .height(SEPARATOR)
        .align_child(Center, Center)
        .child(Rectangle::new().width(INNER - 12.0).height(1.0).fill(theme::border()))
}

fn back() -> Rectangle {
    Rectangle::new()
        .width(INNER)
        .height(ROW)
        .radius(theme::button_radius())
        .cursor(Pointer)
        .on_click(|_| tray::back())
        .align_child(Start, Center)
        .child(
            Row::new(children![
                slot(chevron(false, theme::muted()), MARK),
                label("Voltar", 12.0).color(theme::muted()),
            ])
            .gap(6.0)
            .align(Center),
        )
}

fn row(entry: &Entry, hovered: bool) -> Rectangle {
    let color = if entry.enabled { theme::text() } else { theme::muted() };
    let id = entry.id;

    let mark = match (entry.toggle, entry.checked) {
        (Toggle::Check, true) => slot(check(color), MARK),
        (Toggle::Radio, true) => slot(
            Rectangle::new().width(6.0).height(6.0).radius(3.0).fill(color),
            MARK,
        ),
        _ => slot(Rectangle::new().width(1.0).height(1.0), MARK),
    };

    let arrow = if entry.children.is_empty() {
        Rectangle::new().width(14.0).height(14.0)
    } else {
        slot(chevron(true, color), 14.0)
    };

    let text = Rectangle::new()
        .width(TEXT + 12.0)
        .height(ROW)
        .align_child(Start, Center)
        .child(label(&entry.label, 12.0).color(color).elide());

    let fill = if hovered && entry.enabled { theme::hover() } else { Color::TRANSPARENT };

    let row = Rectangle::new()
        .width(INNER)
        .height(ROW)
        .radius(theme::button_radius())
        .fill(fill)
        .align_child(Start, Center)
        .child(Row::new(children![mark, text, arrow]).gap(6.0).align(Center));

    if !entry.enabled {
        return row;
    }

    row.cursor(Pointer)
        .on_hover(move |inside| tray::hover(inside.then_some(id)))
        .on_click(move |_| tray::click(id))
}

fn slot(child: impl Widget + 'static, size: f32) -> Rectangle {
    Rectangle::new()
        .width(size)
        .height(size)
        .align_child(Center, Center)
        .child(child)
}

fn check(color: Color) -> Rectangle {
    crate::glyph::fa(crate::fa::CHECK, 11.0, 9.0, color)
}

fn chevron(right: bool, color: Color) -> Rectangle {
    crate::glyph::fa(if right { crate::fa::CHEVRON_RIGHT } else { crate::fa::CHEVRON_LEFT }, 7.0, 10.0, color)
}
