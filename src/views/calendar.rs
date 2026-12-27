// aba de calendário e clima: o mês à esquerda, o tempo à direita
use amane::{Center, Color, Column, Pointer, Rectangle, Row, Service, Widget, children};

use crate::hover::Press;
use super::label;
use crate::clock::Clock;
use crate::dates;
use crate::state::{self, Shell};
use crate::theme;
use crate::weather::{self, Icon, Status, Weather};

const CELL_WIDTH: f32 = 30.0;
const CELL_HEIGHT: f32 = 21.0;
const CALENDAR: f32 = 232.0;
const FORECAST: f32 = 54.0;

pub fn view(shell: &Shell) -> Rectangle {
    let today = Clock::read().today;
    let (year, month) = shell.month.unwrap_or((today.0, today.1));

    Rectangle::new()
        .width(424.0)
        .height(224.0)
        .child(Row::new(children![calendar(year, month, today), forecast()]).gap(8.0))
}

fn calendar(year: i32, month: u32, today: dates::Date) -> Rectangle {
    let title = Rectangle::new()
        .width(150.0)
        .height(24.0)
        .radius(theme::round_menus(12.0))
        .cursor(Pointer)
        // clicar no título volta para o mês de hoje
        .press(|_| state::reset_month())
        .align_child(Center, Center)
        .child(label(&format!("{} {year}", dates::month_name(month)), 12.0));

    let header = Row::new(children![
        chevron(false).press(|_| state::shift_month(-1)),
        title,
        chevron(true).press(|_| state::shift_month(1)),
    ])
    .align(Center);

    let names: Vec<Box<dyn Widget>> = (0..7)
        .map(|index| {
            let initial: String = dates::weekday_name(index).chars().take(1).collect();

            Box::new(cell().child(label(&initial, 10.0).color(theme::muted()))) as Box<dyn Widget>
        })
        .collect();

    let mut rows: Vec<Box<dyn Widget>> = vec![Box::new(header), Box::new(Row::new(names))];

    for week in dates::grid(year, month) {
        let days: Vec<Box<dyn Widget>> = week
            .iter()
            .map(|day| {
                let cell = cell();

                let cell = match day {
                    Some(day) if (year, month, *day) == today => cell.child(
                        Rectangle::new()
                            .width(24.0)
                            .height(CELL_HEIGHT - 1.0)
                            .radius(theme::round_menus(10.0))
                            .fill(theme::accent())
                            .align_child(Center, Center)
                            .child(label(&day.to_string(), 11.0).color(theme::surface())),
                    ),
                    Some(day) => cell.child(label(&day.to_string(), 11.0)),
                    None => cell,
                };

                Box::new(cell) as Box<dyn Widget>
            })
            .collect();

        rows.push(Box::new(Row::new(days)));
    }

    Rectangle::new()
        .width(CALENDAR)
        .height(224.0)
        .radius(theme::round_menus(18.0))
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        // a roda do mouse passa os meses
        .on_scroll(|scroll| state::shift_month(if scroll.y > 0.0 { 1 } else { -1 }))
        .align_child(Center, Center)
        .child(Column::new(rows).align(Center))
}

fn cell() -> Rectangle {
    Rectangle::new()
        .width(CELL_WIDTH)
        .height(CELL_HEIGHT)
        .align_child(Center, Center)
}

// ---------- aparência completa ----------

const C_HEIGHT: f32 = super::panel::COMPLETE_BODY_HEIGHT;
const C_MONTH: f32 = 269.0;
const C_WEATHER: f32 = 146.0;
const C_COLUMN: f32 = 35.5;
const C_DAY: f32 = 27.0;
// o que os dias ocupam, seja o mês de cinco ou de seis semanas
const C_WEEKS: f32 = 210.0;
const C_ROW: f32 = 124.0;

pub fn complete(shell: &Shell) -> Rectangle {
    let today = Clock::read().today;
    let (year, month) = shell.month.unwrap_or((today.0, today.1));

    Rectangle::new()
        .width(424.0)
        .height(C_HEIGHT)
        .child(Row::new(children![month_card(year, month, today), weather_card()]).gap(9.0))
}

fn card(width: f32) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(C_HEIGHT)
        .radius(theme::round_menus(16.0))
        .fill(theme::chip_shell(theme::surface()))
        .border(theme::outline_width(), theme::outline())
}

fn month_card(year: i32, month: u32, today: dates::Date) -> Rectangle {
    let title = Rectangle::new()
        .width(130.0)
        .height(24.0)
        .radius(theme::round_menus(12.0))
        .cursor(Pointer)
        // clicar no título volta para o mês de hoje
        .press(|_| state::reset_month())
        .align_child(Center, Center)
        .child(label(&format!("{} {year}", dates::month_name(month)), 12.0));

    let header = Row::new(children![
        chevron(false).press(|_| state::shift_month(-1)),
        title,
        chevron(true).press(|_| state::shift_month(1)),
    ])
    .gap(6.0)
    .align(Center);

    let names: Vec<Box<dyn Widget>> = (0..7)
        .map(|index| {
            let initial: String = dates::weekday_name(index).chars().take(1).collect();

            Box::new(
                Rectangle::new()
                    .width(C_COLUMN)
                    .height(16.0)
                    .align_child(Center, Center)
                    .child(label(&initial, 10.0).color(theme::muted())),
            ) as Box<dyn Widget>
        })
        .collect();

    let weeks: Vec<[Option<u32>; 7]> = dates::grid(year, month).into_iter().filter(|week| week.iter().any(Option::is_some)).collect();
    let height = C_WEEKS / weeks.len().max(5) as f32;

    let rows: Vec<Box<dyn Widget>> = weeks
        .iter()
        .map(|week| {
            let days: Vec<Box<dyn Widget>> = week
                .iter()
                .map(|day| {
                    let cell = Rectangle::new().width(C_COLUMN).height(height).align_child(Center, Center);

                    let cell = match day {
                        Some(day) if (year, month, *day) == today => cell.child(
                            Rectangle::new()
                                .width(C_DAY)
                                .height(C_DAY)
                                .radius(theme::round_menus(C_DAY / 2.0))
                                .fill(theme::accent())
                                .align_child(Center, Center)
                                .child(label(&day.to_string(), 11.0).color(theme::on_accent())),
                        ),
                        Some(day) => cell.child(label(&day.to_string(), 11.0)),
                        None => cell,
                    };

                    Box::new(cell) as Box<dyn Widget>
                })
                .collect();

            Box::new(Row::new(days)) as Box<dyn Widget>
        })
        .collect();

    card(C_MONTH)
        // a roda do mouse passa os meses
        .on_scroll(|scroll| state::shift_month(if scroll.y > 0.0 { 1 } else { -1 }))
        .padding(amane::Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 })
        .align_child(Center, amane::Start)
        .child(Column::new(children![header, Row::new(names), Column::new(rows)]).gap(8.0).align(Center))
}

fn centered(height: f32, content: impl Widget + 'static) -> Rectangle {
    Rectangle::new().width(C_WEATHER).height(height).align_child(Center, Center).child(content)
}

fn weather_card() -> Rectangle {
    let weather = Weather::read();
    let card = card(C_WEATHER);

    let (Some(current), false) = (&weather.current, weather.days.is_empty()) else {
        let message = match weather.status {
            Status::Failed if !crate::deps::has("curl") => "Instale o curl para ver o clima",
            Status::Failed => "Sem conexão com o clima",
            Status::NoPlace => "Defina o lugar em Ajustes > Clima",
            _ => "Carregando o clima…",
        };

        // o cartão é estreito: a frase vai em duas linhas
        let (first, second) = two_lines(&crate::lang::tr(message));

        let lines = Column::new(children![
            centered(16.0, amane::Text::new(first).size(10.0).weight(amane::Weight::Light).color(theme::muted())),
            centered(16.0, amane::Text::new(second).size(10.0).weight(amane::Weight::Light).color(theme::muted())),
        ]);

        return card.align_child(Center, Center).child(lines);
    };

    // a primeira data é hoje; mostra os três dias seguintes
    let next: Vec<Box<dyn Widget>> = weather
        .days
        .iter()
        .skip(1)
        .take(3)
        .map(|day| {
            let (year, month, number) = day.date;
            let name: String = dates::weekday_name(dates::weekday(year, month, number) as usize).chars().take(3).collect();

            let content = Row::new(children![
                Rectangle::new().width(48.0).height(16.0).align_child(amane::Start, Center).child(label(&name, 10.0)),
                Rectangle::new()
                    .width(C_ROW - 48.0 - 22.0)
                    .height(16.0)
                    .align_child(amane::End, Center)
                    .child(label(&format!("{}° / {}°", day.max, day.min), 10.0).color(theme::muted())),
            ]);

            Box::new(
                Rectangle::new()
                    .width(C_ROW)
                    .height(33.0)
                    .radius(theme::round_menus(9.0))
                    .fill(theme::chip_shell(theme::card()))
                    .border(theme::outline_width(), theme::outline())
                    .align_child(Center, Center)
                    .child(content),
            ) as Box<dyn Widget>
        })
        .collect();

    let layers: Vec<Box<dyn Widget>> = vec![
        Box::new(centered(40.0, crate::glyph::fa(weather_glyph(weather::icon(current.code)), 38.0, 38.0, theme::accent())).translate(0.0, 30.0)),
        Box::new(centered(36.0, label(&format!("{}°", current.temperature), 27.0)).translate(0.0, 80.0)),
        Box::new(centered(16.0, label(weather::describe(current.code), 10.0).color(theme::muted())).translate(0.0, 121.0)),
        Box::new(
            Rectangle::new()
                .width(C_WEATHER)
                .height(113.0)
                .align_child(Center, amane::Start)
                .child(Column::new(next).gap(7.0))
                .translate(0.0, 152.0),
        ),
    ];

    card.child(amane::Stack::new(layers))
}

// corta no espaço mais perto do meio
fn two_lines(text: &str) -> (String, String) {
    let middle = text.len() / 2;
    let cut = text.match_indices(' ').map(|(at, _)| at).min_by_key(|at| at.abs_diff(middle));

    match cut {
        Some(at) => (text[..at].to_string(), text[at + 1..].to_string()),
        None => (text.to_string(), String::new()),
    }
}

pub(super) fn chevron(right: bool) -> Rectangle {
    let icon = crate::glyph::fa(if right { crate::fa::CHEVRON_RIGHT } else { crate::fa::CHEVRON_LEFT }, 9.0, 11.0, theme::muted());

    Rectangle::new()
        .width(26.0)
        .height(24.0)
        .radius(theme::round_menus(12.0))
        .cursor(Pointer)
        .align_child(Center, Center)
        .child(icon)
}

fn forecast() -> Rectangle {
    let card = Rectangle::new()
        .width(184.0)
        .height(224.0)
        .radius(theme::round_menus(18.0))
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .align_child(Center, Center);

    let weather = Weather::read();

    let (Some(current), false) = (&weather.current, weather.days.is_empty()) else {
        let message = match weather.status {
            Status::Failed if !crate::deps::has("curl") => "Instale o curl para ver o clima",
            Status::Failed => "Sem conexão com o clima",
            Status::NoPlace => "Defina o lugar em Ajustes > Clima",
            _ => "Carregando o clima…",
        };

        return card.child(label(message, 11.0).color(theme::muted()));
    };

    let line = |text: &str, size: f32, color: Color| {
        Rectangle::new()
            .width(168.0)
            .height(size + 6.0)
            .align_child(Center, Center)
            .child(label(text, size).color(color).elide())
    };

    let main = Row::new(children![
        icon(weather::icon(current.code), 40.0),
        label(&format!("{}°", current.temperature), 30.0),
    ])
    .gap(8.0)
    .align(Center);

    // a primeira data é hoje; mostra os três dias seguintes
    let next: Vec<Box<dyn Widget>> = weather
        .days
        .iter()
        .skip(1)
        .take(3)
        .map(|day| {
            let (year, month, number) = day.date;
            let name = dates::weekday_name(dates::weekday(year, month, number) as usize);

            let column = Column::new(children![
                label(name, 10.0).color(theme::muted()),
                icon(weather::icon(day.code), 20.0),
                label(&format!("{}°/{}°", day.max, day.min), 10.0),
            ])
            .gap(2.0)
            .align(Center);

            Box::new(
                Rectangle::new()
                    .width(FORECAST)
                    .height(52.0)
                    .align_child(Center, Center)
                    .child(column),
            ) as Box<dyn Widget>
        })
        .collect();

    // "Sem conexão" fica discreto quando há dados antigos na tela
    let city = if weather.status == Status::Failed {
        format!("{} • {}", weather.city, crate::lang::tr("desatualizado"))
    } else {
        weather.city.clone()
    };

    let details = format!(
        "{} {}° • {}% • {} km/h",
        crate::lang::tr("Sens."), current.feels_like, current.humidity, current.wind
    );

    card.child(
        Column::new(children![
            line(&city, 10.0, theme::muted()),
            main,
            line(weather::describe(current.code), 12.0, theme::text()),
            line(&details, 10.0, theme::muted()),
            Rectangle::new().width(168.0).height(6.0),
            Row::new(next),
        ])
        .gap(3.0)
        .align(Center),
    )
}

fn weather_glyph(kind: Icon) -> &'static str {
    match kind {
        Icon::Sun => crate::fa::SUN,
        Icon::PartlyCloudy => crate::fa::CLOUD_SUN,
        Icon::Cloud => crate::fa::CLOUD,
        Icon::Fog => crate::fa::SMOG,
        Icon::Rain => crate::fa::CLOUD_RAIN,
        Icon::Snow => crate::fa::SNOWFLAKE,
        Icon::Storm => crate::fa::CLOUD_BOLT,
    }
}

// o ícone do tempo, numa cor só: o sol amarelo, a chuva no acento, o resto no texto
pub(super) fn icon(kind: Icon, size: f32) -> Rectangle {
    let (glyph, color) = match kind {
        Icon::Sun => (crate::fa::SUN, theme::sun()),
        Icon::PartlyCloudy => (crate::fa::CLOUD_SUN, theme::sun()),
        Icon::Cloud => (crate::fa::CLOUD, theme::text()),
        Icon::Fog => (crate::fa::SMOG, theme::muted()),
        Icon::Rain => (crate::fa::CLOUD_RAIN, theme::accent()),
        Icon::Snow => (crate::fa::SNOWFLAKE, theme::text()),
        Icon::Storm => (crate::fa::CLOUD_BOLT, theme::sun()),
    };

    // um pouco menor que o quadro, como os desenhos de antes, que deixavam uma folga
    crate::glyph::fa(glyph, size * 0.86, size * 0.86, color)
}

#[cfg(test)]
mod tests {
    use super::two_lines;

    #[test]
    fn splits_a_message_near_the_middle() {
        assert_eq!(two_lines("Defina o lugar em Ajustes > Clima"), ("Defina o lugar em".into(), "Ajustes > Clima".into()));
        assert_eq!(two_lines("Clima"), ("Clima".into(), String::new()));
    }
}
