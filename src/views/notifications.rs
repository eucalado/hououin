// histórico de notificações, e os desenhos que o aviso da pílula e o sino compartilham
use crate::hover::Press;
use std::path::PathBuf;

use amane::{Center, Column, End, Image, Padding, Pointer, Rectangle, Row, Scroll, Service, Start, Urgency, Widget, children};

use super::label;
use crate::notify::{self, Entry, History};
use crate::state::{self, Shell};
use crate::theme;
use crate::tray;

const ROWS: usize = 3;
pub(super) const ROW: f32 = 50.0;

pub fn view(shell: &Shell) -> Rectangle {
    let history = History::read();

    let count = if history.items.is_empty() {
        String::from("Notificações")
    } else {
        format!("{} ({})", crate::lang::tr("Notificações"), history.items.len())
    };

    let clear = Rectangle::new()
        .width(64.0)
        .height(24.0)
        .radius(theme::round_menus(12.0))
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .cursor(Pointer)
        .press_over(theme::chip_shell(theme::surface()), |_| notify::clear())
        .align_child(Center, Center)
        .child(label("Limpar", 11.0).color(theme::muted()));

    let mut header: Vec<Box<dyn Widget>> = vec![Box::new(
        Rectangle::new()
            .width(if history.items.is_empty() { 424.0 } else { 350.0 })
            .height(24.0)
            .align_child(Start, Center)
            .child(label(&count, 13.0)),
    )];

    if !history.items.is_empty() {
        header.push(Box::new(clear));
    }

    let mut rows: Vec<Box<dyn Widget>> = history
        .items
        .iter()
        .skip(shell.notes_first)
        .take(ROWS)
        .map(|entry| Box::new(row(entry)) as Box<dyn Widget>)
        .collect();

    if rows.is_empty() {
        let message = if history.server {
            "Nenhuma notificação"
        } else {
            "Outro programa (Noctalia, mako, dunst) está com as notificações"
        };

        rows.push(Box::new(
            Rectangle::new()
                .width(424.0)
                .height(120.0)
                .align_child(Center, Center)
                .child(label(message, 12.0).color(theme::muted())),
        ));
    }

    Rectangle::new()
        .width(424.0)
        .height(224.0)
        .on_scroll(scroll)
        .child(
            Column::new(children![
                Row::new(header).align(Center),
                Column::new(rows).gap(3.0),
            ])
            .gap(6.0),
        )
}

fn scroll(scroll: Scroll) {
    state::scroll_notes(if scroll.y > 0.0 { 1 } else { -1 });
}

pub(super) fn row(entry: &Entry) -> Rectangle {
    let id = entry.id;

    let second = if entry.body.is_empty() { &entry.app } else { &entry.body };

    // até dois botões do programa (responder, marcar como lida…), enquanto a notificação segue aberta
    let actions: Vec<(String, String)> = notify::live_actions(entry).into_iter().take(2).collect();
    // os botões e o espaço que a linha põe entre eles e o texto saem da largura do texto
    let count = actions.len() as f32;
    let width = if count == 0.0 { 250.0 } else { 250.0 - (count * 58.0 + (count - 1.0) * 4.0) - 10.0 };

    let buttons: Vec<Box<dyn Widget>> = actions
        .into_iter()
        .map(|(key, name)| {
            Box::new(
                Rectangle::new()
                    .width(58.0)
                    .height(24.0)
                    .radius(theme::round_menus(12.0))
                    .fill(theme::hover())
                    .cursor(Pointer)
                    .press_over(theme::surface(), move |_| notify::invoke(id, &key))
                    .padding(Padding { top: 0.0, right: 6.0, bottom: 0.0, left: 6.0 })
                    .align_child(Center, Center)
                    .child(label(&name, 10.0).color(theme::accent()).elide()),
            ) as Box<dyn Widget>
        })
        .collect();

    let text = Column::new(children![
        Rectangle::new()
            .width(width)
            .height(20.0)
            .align_child(Start, Center)
            .child(label(&entry.summary, 12.0).elide()),
        Rectangle::new()
            .width(width)
            .height(18.0)
            .align_child(Start, Center)
            .child(label(second, 10.0).color(theme::muted()).elide()),
    ]);

    let close = Rectangle::new()
        .width(22.0)
        .height(22.0)
        .radius(theme::round_menus(11.0))
        .cursor(Pointer)
        .press(move |_| notify::remove(id))
        .align_child(Center, Center)
        .child(label("×", 14.0).color(theme::muted()));

    let side = Column::new(children![
        Rectangle::new()
            .width(62.0)
            .height(18.0)
            .align_child(End, Center)
            .child(label(&notify::ago(entry.received), 10.0).color(theme::muted())),
        Rectangle::new()
            .width(62.0)
            .height(22.0)
            .align_child(End, Center)
            .child(close),
    ]);

    Rectangle::new()
        .width(424.0)
        .height(ROW)
        .radius(theme::round_menus(14.0))
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .cursor(Pointer)
        .press_over(theme::chip_shell(theme::surface()), move |_| notify::open(id))
        .padding(Padding {
            top: 4.0,
            right: 10.0,
            bottom: 4.0,
            left: 10.0,
        })
        .align_child(Start, Center)
        .child(
            {
                let mut cells: Vec<Box<dyn Widget>> = vec![Box::new(icon(entry, 32.0)), Box::new(text)];

                if !buttons.is_empty() {
                    cells.push(Box::new(Row::new(buttons).gap(4.0).align(Center)));
                }

                cells.push(Box::new(side));

                Row::new(cells)
            }
                .gap(10.0)
                .align(Center),
        )
}

// a imagem da notificação, o ícone do programa ou a inicial dele
pub fn icon(entry: &Entry, size: f32) -> Rectangle {
    let picture = |path: PathBuf| {
        Rectangle::new()
            .width(size)
            .height(size)
            .radius(size / 4.0)
            .clip()
            .fill(Image::cover(path).thumbnail(96, 96))
    };

    let image = entry.image.strip_prefix("file://").unwrap_or(&entry.image);

    if !image.is_empty() && PathBuf::from(image).is_file() {
        return picture(PathBuf::from(image));
    }

    let named = tray::find_icon(&entry.icon, "");

    if let Some(path) = named {
        return Rectangle::new()
            .width(size)
            .height(size)
            .fill(Image::contain(crate::icons::themed(&path)).thumbnail(96, 96));
    }

    let color = if entry.urgency == Urgency::Critical {
        theme::urgent()
    } else {
        theme::accent()
    };

    let initial: String = entry
        .app
        .chars()
        .next()
        .or_else(|| entry.summary.chars().next())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| String::from("•"));

    Rectangle::new()
        .width(size)
        .height(size)
        .radius(size / 2.0)
        .fill(theme::hover())
        .align_child(Center, Center)
        .child(label(&initial, size * 0.45).color(color))
}

// o sino, num quadro de 16 x 16
pub fn bell(color: amane::Color) -> Rectangle {
    crate::glyph::fa(crate::fa::BELL, 14.0, 14.0, color)
}
