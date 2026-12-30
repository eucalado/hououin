// overview: o painel à parte dos menus. Mesma altura dos outros, mais largo.
use amane::{Audio, Cap, Center, Color, Column, Cpu, End, Image, Media, Memory, Point, Pointer, Rectangle, Row, Service, Size, Stack, Start, Widget, children};
use crate::glyph::{Arc, Canvas, Line, Shape};

use crate::hover::Press;
use super::calendar::icon as weather_icon;
use super::music::{Button, icon_sized};
use super::panel::{gear, picture};
use super::peek::speaker;
use super::player::seek_bar_colored;
use super::label;
use crate::art;
use crate::cava::{BARS, Spectrum};
use crate::clock::Clock;
use crate::dates;
use crate::source;
use crate::state::{self, SettingsPage, Shell, Tab};
use crate::system::System;
use crate::theme;
use crate::weather::{self, Status, Weather};

pub const WIDTH: f32 = crate::metrics::OVERVIEW_WIDTH;
pub const HEIGHT: f32 = crate::metrics::PANEL_HEIGHT;

const GAP: f32 = 10.0;
const RIGHT: f32 = 147.0;
const MAIN: f32 = 549.0;
// a fileira de cima: a hora e o player
const TOP: f32 = 212.0;
// a fileira de baixo
const BOTTOM: f32 = 80.0;
const CLOCK: f32 = 144.0;
const PLAYER: f32 = MAIN - CLOCK;
const COVER: f32 = 159.0;
const INFO: f32 = 188.0;

pub fn view(_: &Shell) -> Rectangle {
    crate::typography::enter(crate::typography::Surface::Overview);

    // com os menus completos o painel é mais alto: a fileira de cima cresce e a de baixo desce
    if super::menu_complete() {
        return tall();
    }

    let main = Column::new(children![
        Row::new(children![clock(false), player(false)]).align(Start),
        bottom(),
    ]);

    // a coluna da direita tem a mesma altura da principal (80 dos mostradores + a fileira de cima),
    // assim o perfil começa sempre na mesma linha, não importa como a fileira distribui a folga
    let right = Rectangle::new().width(RIGHT).height(TOP + BOTTOM).child(
        Column::new(children![spacer(1.0, 6.0), user(), spacer(1.0, GAP), forecast(), spacer(1.0, GAP), actions()]).align(Start),
    );

    Rectangle::new()
        .width(WIDTH)
        .height(HEIGHT)
        .child(
            Column::new(children![
                spacer(WIDTH, 9.0),
                Row::new(children![spacer(12.0, 1.0), main, spacer(GAP, 1.0), right]).align(Start),
            ]),
        )
}

// a mesma altura do corpo dos menus completos (state.rs: 340)
const TALL: f32 = crate::metrics::PANEL_TALL;
// a fileira de cima no painel alto: a hora, o player e os cartões da direita
const TOP_TALL: f32 = 232.0;

fn tall() -> Rectangle {
    let main = Column::new(children![
        Row::new(children![clock(true), player(true)]).align(Start),
        spacer(1.0, TALL - 15.0 - TOP_TALL - BOTTOM),
        bottom(),
    ]);

    // o perfil e o clima ficam sob a mesma linha do player; os três botões descem para a fileira dos mostradores
    let right = Column::new(children![
        user(),
        spacer(1.0, GAP),
        forecast(),
        spacer(1.0, TALL - 15.0 - TOP_TALL - BOTTOM + TOP_TALL - 125.0 - GAP - 99.0),
        buttons(),
    ])
    .align(Start);

    Rectangle::new().width(WIDTH).height(TALL).child(Column::new(children![
        spacer(WIDTH, 15.0),
        Row::new(children![spacer(12.0, 1.0), main, spacer(GAP, 1.0), Rectangle::new().width(RIGHT).height(TALL - 15.0).child(right)]).align(Start),
    ]))
}

fn spacer(width: f32, height: f32) -> Rectangle {
    Rectangle::new().width(width).height(height)
}

fn text(width: f32, size: f32, color: Color, content: &str, align: bool) -> Rectangle {
    let label = label(content, size).color(color);
    let fits = matches!(label.width(), Size::Fixed(fixed) if fixed <= width);

    let label = if fits { label } else { label.elide() };
    let row = Rectangle::new().width(width).height(size + 5.0);

    if align {
        row.align_child(Center, Center).child(label)
    } else {
        row.align_child(Start, Center).child(label)
    }
}

// um cartão como o da imagem: fundo escuro e borda na cor de destaque
fn card(width: f32, height: f32) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(height)
        .radius(theme::card_radius())
        .fill(theme::chip_shell(theme::card()))
        .border(1.5, theme::with_opacity(theme::accent(), 0.5))
        .align_child(Center, Center)
}

// ---------- a hora ----------

fn clock(tall: bool) -> Rectangle {
    let now = Clock::read();

    let (hours, minutes) = now.time.split_once(':').unwrap_or(("--", "--"));

    let (year, month, day) = now.today;
    let weekday = dates::weekday(year, month, day) as usize;

    let date = dates::short_date(year, month, day, weekday).to_lowercase();

    // no painel alto os números crescem e a data também
    let (size, box_height, date_size, total) = if tall { (104.0, 96.0, 15.0, TOP_TALL) } else { (92.0, 80.0, 15.0, TOP) };

    let digits = |content: &str| {
        Rectangle::new()
            .width(CLOCK)
            .height(box_height)
            .align_child(Start, Center)
            .child(label(content, size).color(theme::accent()))
    };

    Rectangle::new()
        .width(CLOCK)
        .height(total)
        .radius(theme::card_radius())
        .cursor(Pointer)
        .press(|_| state::open(Tab::Calendar))
        .child(Column::new(children![
            spacer(1.0, 4.0),
            Row::new(children![spacer(6.0, 1.0), digits(hours)]),
            spacer(1.0, -6.0),
            Row::new(children![spacer(6.0, 1.0), digits(minutes)]),
            spacer(1.0, if tall { 6.0 } else { 0.0 }),
            Row::new(children![spacer(8.0, 1.0), text(CLOCK - 8.0, date_size, theme::accent(), &date, false)]),
        ]))
}

// ---------- o player ----------

fn player(tall: bool) -> Rectangle {
    let media = Media::read();

    // a caixa mais alta leva o conteúdo junto, na mesma proporção
    let (card_height, cover_size, wave, (main_size, side_size), (title_size, name_size), top, total) = if tall {
        (TOP_TALL, 176.0, 78.0, (40.0, 32.0), (14.0, 11.0), 0.0, TOP_TALL)
    } else {
        (197.0, COVER, 64.0, (36.0, 28.0), (13.0, 10.0), 6.0, TOP)
    };

    let Some(player) = media.active() else {
        return Rectangle::new().width(PLAYER).height(total).child(Column::new(children![
            spacer(1.0, top),
            card(PLAYER, card_height).child(label("Nada tocando", 13.0).color(theme::muted())),
        ]));
    };

    let cover = Rectangle::new()
        .width(cover_size)
        .height(cover_size)
        .radius(cover_size / 2.0)
        .border(2.5, theme::accent())
        .cursor(Pointer)
        .press(|_| source::open_player());

    let art = art::find(player.art_url());
    let thumb = (cover_size * 2.0) as u32;

    let cover = match &art {
        Some(path) => cover.fill(Image::cover(path.clone()).thumbnail(thumb, thumb)).clip(),
        None => cover
            .fill(theme::chip_shell(theme::surface()))
            .align_child(Center, Center)
            .child(label("♪", 56.0).color(theme::accent())),
    };

    // sobre o fundo escuro do cartão: textos, cava e botões em branco, detalhes no acento
    let white = Color::rgb(255, 255, 255);

    let title = if player.title().is_empty() { player.identity() } else { player.title() };

    let control = |kind: Button, main: bool| {
        let (size, fill, color) = if main {
            (main_size, white, theme::accent())
        } else {
            (side_size, theme::with_opacity(white, 0.28), white)
        };

        Rectangle::new()
            .width(size)
            .height(size)
            .radius(size / 2.0)
            .fill(fill)
            .cursor(Pointer)
            .align_child(Center, Center)
            .child(icon_sized(kind, color, 10.0 * size / if main { 36.0 } else { 28.0 }))
    };

    let controls = Row::new(children![
        control(Button::Previous, false).press_over(theme::with_opacity(white, 0.45), |_| Media::previous()),
        control(if player.playing() { Button::Pause } else { Button::Play }, true).press_over(white, |_| Media::play_pause()),
        control(Button::Next, false).press_over(theme::with_opacity(white, 0.45), |_| Media::next()),
    ])
    .gap(12.0)
    .align(Center);

    // a fileira só ocupa o que os botões pedem: uma caixa da largura da coluna a centraliza
    let controls = Rectangle::new().width(INFO).height(main_size).align_child(Center, Center).child(controls);

    let info = Column::new(children![
        waveform(wave, white),
        spacer(1.0, 8.0),
        text(INFO, title_size, white, title, true),
        text(INFO, name_size, theme::with_opacity(white, 0.8), player.identity(), true),
        spacer(1.0, 2.0),
        seek_bar_colored(player.name(), player.position(), player.length(), INFO, theme::with_opacity(white, 0.3), white),
        spacer(1.0, 4.0),
        controls,
    ]);

    let inside = Row::new(children![cover, spacer(if tall { 20.0 } else { 22.0 }, 1.0), info]).align(Center);

    Rectangle::new()
        .width(PLAYER)
        .height(total)
        .child(Column::new(children![spacer(1.0, top), backdrop(PLAYER, card_height, art.map(|path| (path, thumb)), inside)]))
}

// o cartão do player: por baixo uma mescla de cinza escuro com o acento do tema, por cima a capa
// esmaecida a 45% (se houver) e, na frente, o conteúdo
fn backdrop(width: f32, height: f32, art: Option<(std::path::PathBuf, u32)>, content: impl Widget + 'static) -> Rectangle {
    let radius = theme::card_radius();

    // 30% de acento sobre um cinza escuro: escuro o bastante para o texto branco, ainda no tom do tema
    let (gray, accent) = ((38.0_f32, 38.0_f32, 42.0_f32), theme::accent());
    let mix = |base: f32, tint: u8| (base * 0.7 + f32::from(tint) * 0.3).round() as u8;
    let base = Color::rgb(mix(gray.0, accent.red()), mix(gray.1, accent.green()), mix(gray.2, accent.blue()));

    let ground = Rectangle::new().width(width).height(height).radius(radius).fill(base);

    let top = Rectangle::new().width(width).height(height).align_child(Center, Center).child(content);

    let frame = Rectangle::new().width(width).height(height).radius(radius).border(1.5, theme::with_opacity(theme::accent(), 0.5));

    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(ground)];

    if let Some((path, thumb)) = art {
        // a opacidade vale para a imagem toda, sem tocar no fundo nem no conteúdo
        layers.push(Box::new(
            Rectangle::new()
                .width(width)
                .height(height)
                .radius(radius)
                .opacity(0.45)
                .fill(Image::cover(path).thumbnail(thumb, thumb)),
        ));
    }

    layers.push(Box::new(frame));
    layers.push(Box::new(top));

    Rectangle::new().width(width).height(height).child(Stack::new(layers))
}

// as barras do cava espelhadas no meio, como uma onda de áudio
fn waveform(height: f32, color: Color) -> Rectangle {
    let area = Rectangle::new().width(INFO).height(height).align_child(Center, Center);

    let spectrum = Spectrum::read();

    if spectrum.missing {
        return area;
    }

    let bars = (0..BARS)
        .map(|index| {
            let level = f32::from(spectrum.bars.get(index).copied().unwrap_or(0).min(100));

            Box::new(
                Rectangle::new()
                    .width(3.5)
                    .height((level / 100.0 * (height - 2.0)).max(3.0))
                    .radius(1.75)
                    .fill(color),
            ) as Box<dyn Widget>
        })
        .collect();

    area.child(Row::new(bars).gap(2.0).align(Center))
}

// ---------- embaixo: os mostradores e o som ----------

fn bottom() -> Rectangle {
    let cpu = Cpu::read().percent();
    let memory = Memory::read().percent();

    let (temperature, degrees) = match System::read().temperature {
        Some(degrees) => (degrees as f32, format!("{degrees}°")),
        None => (0.0, String::from("--")),
    };

    // 90 °C é o fim da escala
    let gauges = Row::new(children![
        gauge("cpu", &format!("{cpu}%"), f32::from(cpu) / 100.0),
        gauge("ram", &format!("{memory}%"), f32::from(memory) / 100.0),
        gauge("temp", &degrees, (temperature / 90.0).clamp(0.0, 1.0)),
    ])
    .gap(22.0)
    .align(Start);

    Rectangle::new().width(MAIN).height(BOTTOM).child(
        Row::new(children![spacer(10.0, 1.0), gauges, spacer(14.0, 1.0), sliders()]).align(Center),
    )
}

const GAUGE: f32 = 66.0;
// o arco vai de -110° a +110° (0° é o alto, no sentido do relógio)
const SPAN: f32 = 220.0;

fn gradient(fraction: f32) -> Color {
    // verde, amarelo, laranja, vermelho
    const STOPS: [(f32, f32, f32); 4] = [(10.0, 180.0, 34.0), (240.0, 220.0, 20.0), (250.0, 140.0, 20.0), (240.0, 56.0, 40.0)];

    let position = fraction.clamp(0.0, 1.0) * 3.0;
    let index = (position.floor() as usize).min(2);
    let mix = position - index as f32;

    let (from, to) = (STOPS[index], STOPS[index + 1]);
    let channel = |a: f32, b: f32| (a + (b - a) * mix).round() as u8;

    Color::rgb(channel(from.0, to.0), channel(from.1, to.1), channel(from.2, to.2))
}

fn gauge(name: &str, value: &str, level: f32) -> Rectangle {
    let (center, radius) = (GAUGE / 2.0, 26.0);

    let mut shapes: Vec<Box<dyn Shape>> = Vec::new();

    const PIECES: usize = 28;

    for piece in 0..PIECES {
        let fraction = piece as f32 / (PIECES - 1) as f32;

        shapes.push(Box::new(
            Arc::new()
                .center(center, center - 3.0)
                .radius(radius)
                .start(-SPAN / 2.0 + piece as f32 * SPAN / PIECES as f32)
                // um pouco a mais para as peças se emendarem
                .sweep(SPAN / PIECES as f32 + 0.8)
                .stroke(6.0, gradient(fraction))
                .cap(Cap::Butt),
        ));
    }

    // o ponteiro
    let angle = (-SPAN / 2.0 + level.clamp(0.0, 1.0) * SPAN).to_radians();
    let (sin, cos) = angle.sin_cos();
    let origin = (center, center - 3.0);

    shapes.push(Box::new(
        Line::new()
            .from(origin.0 + 9.0 * sin, origin.1 - 9.0 * cos)
            .to(origin.0 + (radius + 2.0) * sin, origin.1 - (radius + 2.0) * cos)
            .stroke(1.6, theme::text())
            .cap(Cap::Round),
    ));

    let dial = Rectangle::new()
        .width(GAUGE)
        .height(46.0)
        .child(Canvas::new().width(GAUGE).height(46.0).shapes(shapes));

    let reading = Rectangle::new()
        .width(GAUGE)
        .height(46.0)
        .align_child(Center, Center)
        .child(label(value, 11.0));

    Rectangle::new().width(GAUGE).height(70.0).child(Column::new(children![
        Stack::new(vec![Box::new(dial) as Box<dyn Widget>, Box::new(reading)]).width(GAUGE).height(46.0),
        text(GAUGE, 12.0, theme::muted(), name, true),
    ]))
}

const TRACK: f32 = 240.0;

// uma barra horizontal: arrastar ou clicar escolhe o nível, a roda ajusta de cinco em cinco
fn bar(level: u8, set: fn(u8), muted: bool) -> Rectangle {
    let fill = Rectangle::new()
        .width((TRACK * f32::from(level) / 100.0).max(17.0))
        .height(17.0)
        .radius(8.5)
        .fill(if muted { theme::muted() } else { theme::accent() });

    Rectangle::new()
        .width(TRACK)
        .height(17.0)
        .radius(8.5)
        .fill(theme::hover())
        .cursor(Pointer)
        .on_drag(move |point: Point| set(((point.x / TRACK).clamp(0.0, 1.0) * 100.0).round() as u8))
        .on_scroll(move |scroll| {
            let step: i16 = if scroll.y < 0.0 { 5 } else { -5 };

            set((i16::from(level) + step).clamp(0, 100) as u8);
        })
        .child(fill)
}

fn sliders() -> Rectangle {
    let audio = Audio::read();

    let (volume, muted) = (audio.volume(), audio.muted());
    let (microphone, microphone_muted) = (audio.microphone_volume(), audio.microphone_muted());

    let icon = || Rectangle::new().width(26.0).height(22.0).radius(theme::button_radius()).cursor(Pointer).align_child(Center, Center);

    let output = Row::new(children![
        icon().press(|_| Audio::toggle_mute()).child(speaker(muted)),
        bar(volume, Audio::set_volume, muted),
    ])
    .gap(4.0)
    .align(Center);

    let input = Row::new(children![
        icon().press(|_| Audio::toggle_microphone_mute()).child(mic(if microphone_muted { theme::muted() } else { theme::text() })),
        bar(microphone, Audio::set_microphone_volume, microphone_muted),
    ])
    .gap(4.0)
    .align(Center);

    Rectangle::new()
        .width(270.0)
        .height(60.0)
        .child(Column::new(children![output, spacer(1.0, 6.0), input]))
}

pub(super) fn mic(color: Color) -> Rectangle {
    crate::glyph::fa(crate::fa::MICROPHONE, 12.0, 16.0, color)
}

// ---------- a coluna da direita ----------

fn user() -> Rectangle {
    let system = System::read();

    let name = crate::system::display_name();
    let initial: String = name.chars().take(1).collect::<String>().to_uppercase();

    let avatar = Rectangle::new().width(62.0).height(62.0).radius(31.0);

    let avatar = match crate::system::photo() {
        Some(path) => avatar.fill(Image::cover(path).thumbnail(124, 124)).clip(),
        None => avatar
            .fill(theme::chip_shell(theme::surface()))
            .border(1.0, theme::lavender())
            .align_child(Center, Center)
            .child(label(&initial, 24.0).color(theme::lavender())),
    };

    let inner = RIGHT - 12.0;

    card(RIGHT, 125.0)
        .cursor(Pointer)
        .press_over(theme::chip_shell(theme::card()), |_| state::open_settings(SettingsPage::About))
        .child(Column::new(children![
            avatar,
            spacer(1.0, 4.0),
            text(inner, 14.0, theme::text(), &name, true),
            text(inner, 9.0, theme::muted(), &format!("on {}", system.session.to_lowercase()), true),
            text(inner, 9.0, theme::muted(), &system.uptime, true),
        ])
        .align(Center))
}

fn forecast() -> Rectangle {
    let weather = Weather::read();
    let inner = RIGHT - 12.0;

    let Some(current) = &weather.current else {
        let message = match weather.status {
            Status::Failed if !crate::deps::has("curl") => "Instale o curl para ver o clima",
            Status::Failed => "Sem conexão com o clima",
            Status::NoPlace => "Defina o lugar em Ajustes > Clima",
            _ => "Carregando o clima…",
        };

        return card(RIGHT, 99.0).child(label(message, 10.0).color(theme::muted()));
    };

    let main = Row::new(children![
        weather_icon(weather::icon(current.code), 28.0),
        label(&format!("{}°", current.temperature), 26.0).color(theme::accent()),
    ])
    .gap(8.0)
    .align(Center);

    card(RIGHT, 99.0)
        .cursor(Pointer)
        .press_over(theme::chip_shell(theme::card()), |_| state::open(Tab::Calendar))
        .child(Column::new(children![
            main,
            text(inner, 12.0, theme::text(), weather::describe(current.code), true),
            text(
                inner,
                8.0,
                theme::muted(),
                &format!("{} {}° · {} {}%", crate::lang::tr("sensação"), current.feels_like, crate::lang::tr("umidade"), current.humidity),
                true,
            ),
        ])
        .align(Center))
}

// sessão, papéis de parede e ajustes, na fileira de baixo do painel alto
fn buttons() -> Rectangle {
    Rectangle::new().width(RIGHT).height(BOTTOM).align_child(Center, Center).child(
        Row::new(children![
            power(),
            umbriel(),
            picture().on_hover(state::hover_wallpaper).on_click(|_| state::open_wallpaper()),
            gear(false).press(|_| state::toggle_settings()),
        ])
        .gap(10.0)
        .align(Center),
    )
}

// o botão de sessão: um disco no destaque com o símbolo de ligar; abre o menu de sessão
fn power() -> Rectangle {
    let disc = Rectangle::new()
        .width(20.0)
        .height(20.0)
        .radius(10.0)
        .fill(theme::accent())
        .align_child(Center, Center)
        .child(crate::glyph::fa(crate::fa::POWER_OFF, 10.0, 10.0, theme::surface()));

    Rectangle::new()
        .width(28.0)
        .height(28.0)
        .radius(theme::full_radius(28.0))
        .cursor(Pointer)
        .align_child(Center, Center)
        .press(|_| state::open_session())
        .child(disc)
}

// o menu do Umbriel
fn umbriel() -> Rectangle {
    Rectangle::new()
        .width(28.0)
        .height(28.0)
        .radius(theme::full_radius(28.0))
        .cursor(Pointer)
        .align_child(Center, Center)
        .press(|_| state::open(Tab::Umbriel))
        .child(crate::glyph::fa(crate::fa::TABLE_COLUMNS, 16.0, 16.0, theme::accent()))
}

// papéis de parede e ajustes, no canto de baixo
fn actions() -> Rectangle {
    Rectangle::new().width(RIGHT).height(30.0).align_child(End, Center).child(
        Row::new(children![
            power(),
            umbriel(),
            picture().on_hover(state::hover_wallpaper).on_click(|_| state::open_wallpaper()),
            gear(false).press(|_| state::toggle_settings()),
        ])
        .gap(4.0)
        .align(Center),
    )
}
