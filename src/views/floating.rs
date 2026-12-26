// widgets flutuantes: cartões soltos sobre o papel de parede, no canto escolhido
use amane::{Center, Column, Cpu, End, Memory, Padding, Parent, Rectangle, Service, Start, Text, Weight, Widget};

use super::card;
use crate::clock::Clock;
use crate::settings::Settings;
use crate::system::System;
use crate::theme;
use crate::weather::{self, Status, Weather};

const WIDTH: f32 = 210.0;
const MARGIN: f32 = 48.0;

// `None` quando os widgets estão desligados: o papel de parede fica limpo
pub fn view() -> Option<Rectangle> {
    let (corner, scale, opacity, clock, weather, cpu, memory, temperature) = {
        let settings = Settings::read();

        if settings.text("floating_visibility") != "always" {
            return None;
        }

        (
            settings.text("floating_corner").to_string(),
            settings.number("floating_scale").clamp(0.5, 2.0),
            settings.number("floating_opacity").clamp(0.2, 1.0),
            settings.flag("widget_clock"),
            settings.flag("widget_weather"),
            settings.flag("widget_cpu"),
            settings.flag("widget_memory"),
            settings.flag("widget_temperature"),
        )
    };

    let mut cards: Vec<Box<dyn Widget>> = Vec::new();

    if clock {
        cards.push(Box::new(clock_card(scale)));
    }

    if weather {
        cards.push(Box::new(weather_card(scale)));
    }

    if cpu {
        cards.push(Box::new(stat_card(scale, "CPU", &format!("{}%", Cpu::read().percent()))));
    }

    if memory {
        cards.push(Box::new(stat_card(scale, "MEMÓRIA", &format!("{}%", Memory::read().percent()))));
    }

    if temperature {
        let text = match System::read().temperature {
            Some(degrees) => format!("{degrees}°C"),
            None => String::from("--"),
        };

        cards.push(Box::new(stat_card(scale, "TEMPERATURA", &text)));
    }

    if cards.is_empty() {
        return None;
    }

    let column = Column::new(cards).gap(12.0 * scale);

    let padding = Padding {
        top: MARGIN,
        right: MARGIN,
        bottom: MARGIN,
        left: MARGIN,
    };

    let slot = Rectangle::new().width(Parent).height(Parent).opacity(opacity).padding(padding);

    // cada canto é uma combinação de alinhamento; os tipos de alinhamento são distintos, daí os quatro ramos
    Some(match corner.as_str() {
        "top-left" => slot.align_child(Start, Start).child(column),
        "top-right" => slot.align_child(End, Start).child(column),
        "bottom-left" => slot.align_child(Start, End).child(column),
        _ => slot.align_child(End, End).child(column),
    })
}

fn text(content: &str, size: f32, color: amane::Color) -> Text {
    Text::new(crate::lang::tr(content)).size(size).weight(Weight::Light).color(color)
}

fn line(width: f32, height: f32, content: Text) -> Rectangle {
    Rectangle::new().width(width).height(height).align_child(Start, Center).child(content)
}

fn clock_card(scale: f32) -> Rectangle {
    let clock = Clock::read();
    let width = WIDTH * scale;

    card(
        width,
        92.0 * scale,
        Column::new(vec![
            Box::new(line(width - 28.0 * scale, 48.0 * scale, text(&clock.time, 40.0 * scale, theme::lavender()))) as Box<dyn Widget>,
            Box::new(line(width - 28.0 * scale, 18.0 * scale, text(&clock.date, 12.0 * scale, theme::muted()))),
        ]),
    )
}

fn weather_card(scale: f32) -> Rectangle {
    let weather = Weather::read();
    let width = WIDTH * scale;

    let (big, small) = match (&weather.current, weather.status) {
        (Some(current), _) => (format!("{}°", current.temperature), format!("{} · {}", weather.city, crate::lang::tr(weather::describe(current.code)))),
        (None, Status::Failed) if !crate::deps::has("curl") => (String::from("--"), String::from("instale o curl")),
        (None, Status::Failed) => (String::from("--"), String::from("clima indisponível")),
        (None, Status::NoPlace) => (String::from("--"), String::from("defina o lugar")),
        (None, _) => (String::from("…"), String::from("buscando o clima")),
    };

    card(
        width,
        76.0 * scale,
        Column::new(vec![
            Box::new(line(width - 28.0 * scale, 36.0 * scale, text(&big, 28.0 * scale, theme::text()))) as Box<dyn Widget>,
            Box::new(line(width - 28.0 * scale, 18.0 * scale, text(&small, 10.0 * scale, theme::muted()).elide())),
        ]),
    )
}

fn stat_card(scale: f32, name: &str, value: &str) -> Rectangle {
    let width = WIDTH * scale;

    card(
        width,
        64.0 * scale,
        Column::new(vec![
            Box::new(line(width - 28.0 * scale, 18.0 * scale, text(name, 9.0 * scale, theme::muted()))) as Box<dyn Widget>,
            Box::new(line(width - 28.0 * scale, 32.0 * scale, text(value, 24.0 * scale, theme::accent()))),
        ]),
    )
}
