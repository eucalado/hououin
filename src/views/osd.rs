// OSD na pílula: um ícone, o que aconteceu e o estado novo; o workspace mostra a fileira com o ativo
use amane::{Center, Color, Column, Parent, Rectangle, Row, Service, Start, Text, Widget, children};

use super::label;
use crate::lang::tr;
use super::music::{self, Button};
use crate::network::Link;
use crate::state::{Lock, MediaKey, Osd};
use crate::theme;
use crate::umbriel::Workspaces;

// as duas linhas de texto de cada aviso (o do workspace é só a fileira)
fn describe(osd: &Osd) -> (String, String) {
    match osd {
        Osd::Output(name) => (tr("Saída de áudio").into_owned(), name.clone()),
        Osd::Mic(muted) => (tr("Microfone").into_owned(), tr(if *muted { "Mudo" } else { "Ativo" }).into_owned()),
        Osd::Lock(key, on) => {
            let name = match key {
                Lock::Caps => "Caps Lock",
                Lock::Num => "Num Lock",
                Lock::Scroll => "Scroll Lock",
            };

            (name.into(), tr(if *on { "Ativado" } else { "Desativado" }).into_owned())
        }
        Osd::Network(link, name) => match link {
            Link::Wifi => ("Wi-Fi".into(), format!("{} {name}", tr("Conectado a"))),
            Link::Wired => (tr("Rede").into_owned(), tr("Cabo conectado").into_owned()),
            Link::None => (tr("Rede").into_owned(), tr("Sem conexão").into_owned()),
        },
        Osd::Workspace(_) => (String::new(), String::new()),
        Osd::Media { title, artist, .. } => (artist.clone(), if title.is_empty() { tr("Sem título").into_owned() } else { title.clone() }),
    }
}

// a largura do texto: o maior das duas linhas, com teto para o resto ganhar reticências
fn text_width(osd: &Osd) -> f32 {
    let (top, bottom) = describe(osd);

    (top.chars().count() as f32 * 6.2).max(bottom.chars().count() as f32 * 8.0).clamp(80.0, 320.0)
}

// a pílula estende só o que o conteúdo pede
pub fn width(osd: &Osd) -> f32 {
    match osd {
        Osd::Workspace(_) => {
            let list = Workspaces::read().list.clone();
            let cells: f32 = list.iter().map(cell).sum();

            (cells + 8.0 * list.len().saturating_sub(1) as f32 + 56.0).max(110.0)
        }
        // vãos das bordas, o ícone, o espaço e o texto
        _ => 44.0 + 36.0 + 14.0 + text_width(osd),
    }
}

fn badge(glyph: impl Widget + 'static) -> Rectangle {
    Rectangle::new()
        .width(36.0)
        .height(36.0)
        .radius(theme::round_pill(18.0))
        .fill(theme::chip_pill(theme::hover()))
        .align_child(Center, Center)
        .child(glyph)
}

fn letter(text: &str, color: Color) -> Text {
    Text::new(text).size(16.0).color(color)
}

// largura fixa para o texto longo ganhar reticências
fn lines(width: f32, top: &str, bottom: &str, bottom_color: Color) -> Rectangle {
    Rectangle::new().width(width).height(40.0).child(
        Column::new(children![
            label(top, 11.0).color(theme::muted()),
            Rectangle::new().width(width).height(22.0).child(label(bottom, 14.0).color(bottom_color).elide()),
        ])
        .align(Start),
    )
}

fn row(icon: Rectangle, text: Rectangle) -> Rectangle {
    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .align_child(Center, Center)
        .child(Row::new(children![icon, text]).gap(14.0).align(Center))
}

// a célula cresce com o nome do workspace
fn cell(workspace: &crate::umbriel::Workspace) -> f32 {
    let chars = workspace.label.chars().count() as f32;

    if workspace.active { (chars * 10.0 + 18.0).max(40.0) } else { (chars * 7.0 + 16.0).max(30.0) }
}

fn workspaces() -> Rectangle {
    let list = Workspaces::read().list.clone();

    let cells: Vec<Box<dyn Widget>> = list
        .iter()
        .map(|workspace| {
            let active = workspace.active;

            Box::new(
                Rectangle::new()
                    .width(cell(workspace))
                    .height(if active { 40.0 } else { 30.0 })
                    .radius(theme::round_pill(20.0))
                    .fill(if active { theme::accent() } else { theme::chip_pill(theme::hover()) })
                    .align_child(Center, Center)
                    .child(label(&workspace.label, if active { 16.0 } else { 12.0 }).color(if active { theme::surface() } else { theme::muted() })),
            ) as Box<dyn Widget>
        })
        .collect();

    Rectangle::new().width(Parent).height(Parent).align_child(Center, Center).child(Row::new(cells).gap(8.0).align(Center))
}

pub fn view(osd: &Osd) -> Rectangle {
    let wide = text_width(osd);
    let accent = theme::accent();
    let urgent = theme::urgent();

    match osd {
        Osd::Output(name) => row(badge(super::mixer::icon(false, false, accent)), lines(wide, "Saída de áudio", name, theme::text())),
        Osd::Mic(muted) => row(
            badge(super::mixer::icon(true, *muted, if *muted { urgent } else { accent })),
            lines(wide, "Microfone", if *muted { "Mudo" } else { "Ativo" }, if *muted { urgent } else { theme::text() }),
        ),
        Osd::Lock(key, on) => {
            let (name, glyph) = match key {
                Lock::Caps => ("Caps Lock", "A"),
                Lock::Num => ("Num Lock", "1"),
                Lock::Scroll => ("Scroll Lock", "S"),
            };

            row(
                badge(letter(glyph, if *on { accent } else { theme::muted() })),
                lines(wide, name, if *on { "Ativado" } else { "Desativado" }, if *on { theme::text() } else { theme::muted() }),
            )
        }
        Osd::Network(link, name) => match link {
            Link::Wifi => row(badge(super::control::wifi_icon(3, accent, theme::muted())), lines(wide, "Wi-Fi", &format!("{} {name}", tr("Conectado a")), theme::text())),
            Link::Wired => row(badge(super::control::cable_icon(accent)), lines(wide, "Rede", "Cabo conectado", theme::text())),
            Link::None => row(badge(super::control::wifi_icon(0, urgent, theme::muted())), lines(wide, "Rede", "Sem conexão", urgent)),
        },
        Osd::Workspace(_) => workspaces(),
        Osd::Media { key, title, artist, playing } => {
            let button = match key {
                MediaKey::Next => Button::Next,
                MediaKey::Previous => Button::Previous,
                MediaKey::PlayPause if *playing => Button::Play,
                MediaKey::PlayPause => Button::Pause,
            };

            let shown = if title.is_empty() { "Sem título" } else { title };

            row(badge(music::icon(button, accent)), lines(wide, artist, shown, theme::text()))
        }
    }
}
