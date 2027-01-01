// overview: a primeira aba dos menus. A hora, o clima e quem é você sobre o papel de parede escurecido, o player,
// seis botões (cada um abre uma página no lugar de todo o corpo), os níveis, a luz noturna, o não perturbe, os
// mostradores e os atalhos. Tem a largura e a altura dos menus completos, qualquer que seja a aparência.
use amane::{Audio, Brightness, Cap, Center, Color, Column, Cpu, End, Image, Media, Memory, Point, Pointer, Rectangle, Row, Service, Size, Stack, Start, Widget, children};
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
use crate::notify::History;
use crate::source;
use crate::state::{self, Section, SettingsPage, Shell, Tab};
use crate::system::System;
use crate::theme;
use crate::weather::{self, Status, Weather};

pub const WIDTH: f32 = 424.0;
// o corpo cabe nos dois painéis: 340 menos o cabeçalho e as margens (272 no compacto, 283 no completo)
pub const HEIGHT: f32 = 272.0;

const GAP: f32 = 10.0;
const LEFT: f32 = 208.0;
const RIGHT: f32 = WIDTH - LEFT - GAP;
const IDENTITY: f32 = 150.0;
const PLAYER: f32 = HEIGHT - IDENTITY - GAP;

// ---------- o que está à vista: o início ou a página de um botão ----------

pub fn view(shell: &Shell) -> Rectangle {
    crate::typography::enter(crate::typography::Surface::Overview);

    let progress = shell.section_slide.value();

    if progress >= 1.0 {
        return frame(show(shell.detail, shell.section, shell));
    }

    // a página nova entra deslizando; ao voltar, é a overview que entra pela esquerda
    let direction = if shell.detail != shell.detail_previous {
        if shell.detail { 1.0 } else { -1.0 }
    } else if shell.section.index() >= shell.section_previous.index() {
        1.0
    } else {
        -1.0
    };

    let old = Rectangle::new()
        .width(WIDTH)
        .height(HEIGHT)
        .translate(-direction * progress * WIDTH, 0.0)
        .opacity(1.0 - progress)
        .child(show(shell.detail_previous, shell.section_previous, shell));

    let new = Rectangle::new()
        .width(WIDTH)
        .height(HEIGHT)
        .translate(direction * (1.0 - progress) * WIDTH, 0.0)
        .opacity(progress)
        .child(show(shell.detail, shell.section, shell));

    frame(Rectangle::new().width(WIDTH).height(HEIGHT).clip().child(Stack::new(vec![Box::new(old), Box::new(new)])))
}

fn show(detail: bool, section: Section, shell: &Shell) -> Rectangle {
    if detail { super::control::page(section, shell) } else { home() }
}

fn frame(inner: Rectangle) -> Rectangle {
    Rectangle::new().width(WIDTH).height(HEIGHT).child(inner)
}

fn home() -> Rectangle {
    let left = Column::new(children![identity(), spacer(1.0, GAP), player()]);

    let right = Column::new(children![
        buttons(),
        spacer(1.0, 6.0),
        levels(),
        spacer(1.0, 6.0),
        gauges(),
        spacer(1.0, 6.0),
        shortcuts(),
    ]);

    Rectangle::new().width(WIDTH).height(HEIGHT).child(Row::new(children![left, spacer(GAP, 1.0), right]).align(Start))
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

// um cartão: fundo escuro e borda na cor de destaque
fn card(width: f32, height: f32) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(height)
        .radius(theme::card_radius())
        .fill(theme::chip_shell(theme::card()))
        .border(1.5, theme::with_opacity(theme::accent(), 0.5))
        .align_child(Center, Center)
}

// o cartão com imagem ao fundo: por baixo uma mescla de cinza escuro com o acento do tema, por cima a imagem
// esmaecida a 45% (se houver; com `blur`, desfocada para o texto ficar legível) e, na frente, o conteúdo
fn backdrop(width: f32, height: f32, art: Option<(std::path::PathBuf, u32)>, blur: u32, content: impl Widget + 'static) -> Rectangle {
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
        let image = Image::cover(path).thumbnail(thumb, thumb);
        let image = if blur > 0 { image.blurred(blur) } else { image };

        // a opacidade vale para a imagem toda, sem tocar no fundo nem no conteúdo
        layers.push(Box::new(Rectangle::new().width(width).height(height).radius(radius).opacity(0.45).fill(image)));
    }

    layers.push(Box::new(frame));
    layers.push(Box::new(top));

    Rectangle::new().width(width).height(height).child(Stack::new(layers))
}

fn white() -> Color {
    Color::rgb(255, 255, 255)
}

// ---------- o cartão de cima: a hora, o clima e quem é você, sobre o papel de parede escurecido ----------

const CLOCK: f32 = 108.0;
const SIDE: f32 = LEFT - CLOCK - 12.0;

fn identity() -> Rectangle {
    let wall = crate::wallpaper::Wallpaper::read().current.as_ref().map(|path| (crate::wallpaper::shown(path), 416));

    backdrop(LEFT, IDENTITY, wall, 0, Row::new(children![spacer(8.0, 1.0), clock(), spacer(4.0, 1.0), side()]).align(Center))
}

fn clock() -> Rectangle {
    let now = Clock::read();

    let (hours, minutes) = now.time.split_once(':').unwrap_or(("--", "--"));

    let (year, month, day) = now.today;
    let weekday = dates::weekday(year, month, day) as usize;

    let date = dates::short_date(year, month, day, weekday).to_lowercase();

    let digits = |content: &str| {
        Rectangle::new()
            .width(CLOCK)
            .height(50.0)
            .align_child(Start, Center)
            .child(label(content, 60.0).color(theme::accent()))
    };

    Rectangle::new()
        .width(CLOCK)
        .height(IDENTITY - 16.0)
        .radius(theme::card_radius())
        .cursor(Pointer)
        .press(|_| state::open(Tab::Calendar))
        .child(Column::new(children![
            spacer(1.0, 8.0),
            digits(hours),
            spacer(1.0, -4.0),
            digits(minutes),
            spacer(1.0, 6.0),
            text(CLOCK, 13.0, theme::accent(), &date, false),
        ]))
}

// o clima em cima e o perfil embaixo
fn side() -> Rectangle {
    Rectangle::new().width(SIDE).height(IDENTITY - 16.0).child(Column::new(children![forecast(), spacer(1.0, 8.0), user()]).align(Center))
}

fn forecast() -> Rectangle {
    let weather = Weather::read();
    let muted = theme::with_opacity(white(), 0.75);

    let Some(current) = &weather.current else {
        let message = match weather.status {
            Status::Failed if !crate::deps::has("curl") => "Instale o curl para ver o clima",
            Status::Failed => "Sem conexão com o clima",
            Status::NoPlace => "Defina o lugar em Ajustes > Clima",
            _ => "Carregando o clima…",
        };

        return Rectangle::new().width(SIDE).height(62.0).align_child(Center, Center).child(label(message, 9.0).color(muted).wrap());
    };

    let main = Row::new(children![
        weather_icon(weather::icon(current.code), 24.0),
        label(&format!("{}°", current.temperature), 22.0).color(theme::accent()),
    ])
    .gap(6.0)
    .align(Center);

    Rectangle::new()
        .width(SIDE)
        .height(62.0)
        .radius(theme::card_radius())
        .cursor(Pointer)
        .press(|_| state::open(Tab::Calendar))
        .child(Column::new(children![
            main,
            text(SIDE, 12.0, theme::accent(), weather::describe(current.code), true),
            text(SIDE, 8.0, muted, &format!("{} {}° · {} {}%", crate::lang::tr("sensação"), current.feels_like, crate::lang::tr("umidade"), current.humidity), true),
        ])
        .align(Center))
}

fn user() -> Rectangle {
    let system = System::read();
    let name = crate::system::display_name();
    let muted = theme::with_opacity(white(), 0.75);

    Rectangle::new()
        .width(SIDE)
        .height(52.0)
        .radius(theme::card_radius())
        .cursor(Pointer)
        .press(|_| state::open_settings(SettingsPage::About))
        .child(Column::new(children![
            text(SIDE, 13.0, theme::accent(), &name, true),
            text(SIDE, 10.0, theme::accent(), &system.session.to_lowercase(), true),
            text(SIDE, 8.0, muted, &system.uptime, true),
        ])
        .align(Center))
}

// ---------- o player ----------

const COVER: f32 = 76.0;
const INFO: f32 = LEFT - COVER - 8.0 * 3.0;

fn player() -> Rectangle {
    let media = Media::read();

    let Some(player) = media.active() else {
        return card(LEFT, PLAYER).child(label("Nada tocando", 13.0).color(theme::muted()));
    };

    let cover = Rectangle::new()
        .width(COVER)
        .height(COVER)
        .radius(COVER / 2.0)
        .border(2.0, theme::accent())
        .cursor(Pointer)
        .press(|_| source::open_player());

    let art = art::find(player.art_url());
    let thumb = 240;

    let cover = match &art {
        Some(path) => cover.fill(Image::cover(path.clone()).thumbnail(thumb, thumb)).clip(),
        None => cover
            .fill(theme::chip_shell(theme::surface()))
            .align_child(Center, Center)
            .child(label("♪", 32.0).color(theme::accent())),
    };

    // sobre o fundo escuro do cartão: textos, cava e botões em branco, detalhes no acento
    let white = white();

    let title = if player.title().is_empty() { player.identity() } else { player.title() };

    let control = |kind: Button, main: bool| {
        let (size, fill, color) = if main { (28.0, white, theme::accent()) } else { (22.0, theme::with_opacity(white, 0.28), white) };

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
    .gap(8.0)
    .align(Center);

    let controls = Rectangle::new().width(INFO).height(28.0).align_child(Center, Center).child(controls);

    let info = Column::new(children![
        waveform(20.0, white),
        spacer(1.0, 4.0),
        text(INFO, 11.0, white, title, true),
        text(INFO, 9.0, theme::with_opacity(white, 0.8), player.identity(), true),
        seek_bar_colored(player.name(), player.position(), player.length(), INFO, theme::with_opacity(white, 0.3), white),
        controls,
    ]);

    let inside = Row::new(children![spacer(8.0, 1.0), cover, spacer(8.0, 1.0), info]).align(Center);

    // o fundo da capa sai desfocado: o título e o artista ficam legíveis, mesmo sobre capas cheias de detalhe
    backdrop(LEFT, PLAYER, art.map(|path| (path, 160)), 8, inside)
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

            Box::new(Rectangle::new().width(1.8).height((level / 100.0 * (height - 2.0)).max(2.0)).radius(0.9).fill(color)) as Box<dyn Widget>
        })
        .collect();

    area.child(Row::new(bars).gap(1.4).align(Center))
}

// ---------- os seis botões ----------

const BUTTON_W: f32 = (RIGHT - 2.0 * 7.0) / 3.0;
const BUTTON_H: f32 = 40.0;

// um botão: o ícone no acento; `None` no gesto deixa o botão apagado e sem resposta
fn tile(icon: &str, color: Color, action: Option<Box<dyn Fn() + Send + Sync>>, badge: bool) -> Rectangle {
    let base = Rectangle::new()
        .width(BUTTON_W)
        .height(BUTTON_H)
        .radius(theme::button_radius())
        .fill(theme::chip_shell(theme::surface()))
        .border(theme::outline_width(), theme::outline())
        .align_child(Center, Center)
        .child(crate::glyph::fa(icon, 19.0, 19.0, color));

    let base = match action {
        Some(action) => base.cursor(Pointer).press_over(theme::hover(), move |_| action()),
        None => return base.opacity(0.45),
    };

    if !badge {
        return base;
    }

    // uma bolinha no canto: há notificações que você ainda não viu
    let dot = Rectangle::new()
        .width(BUTTON_W)
        .height(BUTTON_H)
        .align_child(End, Start)
        .padding(amane::Padding { top: 6.0, right: 7.0, bottom: 0.0, left: 0.0 })
        .child(Rectangle::new().width(7.0).height(7.0).radius(3.5).fill(theme::urgent()));

    Rectangle::new().width(BUTTON_W).height(BUTTON_H).child(Stack::new(vec![Box::new(base), Box::new(dot)]))
}

fn page(section: Section) -> Option<Box<dyn Fn() + Send + Sync>> {
    Some(Box::new(move || state::pick_section(section)))
}

fn buttons() -> Rectangle {
    let unread = History::read().unread > 0;

    // a captura fecha o menu antes: a seleção da região não pode pegar o próprio painel
    let capture: Option<Box<dyn Fn() + Send + Sync>> = if crate::deps::has("grim") && crate::deps::has("slurp") {
        Some(Box::new(|| {
            state::close();
            crate::screenshot::ipc(&[String::from("regiao")]);
        }))
    } else {
        None
    };

    let accent = theme::accent();

    let row = |items: Vec<Box<dyn Widget>>| Row::new(items).gap(7.0);

    Rectangle::new().width(RIGHT).height(2.0 * BUTTON_H + 7.0).child(
        Column::new(vec![
            Box::new(row(vec![
                Box::new(tile(crate::fa::BELL, accent, page(Section::Notifications), unread)),
                Box::new(tile(crate::fa::CLIPBOARD, accent, page(Section::Clipboard), false)),
                Box::new(tile(crate::fa::WIFI, accent, page(Section::Network), false)),
            ])) as Box<dyn Widget>,
            Box::new(spacer(1.0, 7.0)),
            // o Bluetooth ainda não tem página: o botão fica apagado
            Box::new(row(vec![
                Box::new(tile(crate::fa::BLUETOOTH, accent, None, false)),
                Box::new(tile(crate::fa::CAMERA, accent, capture, false)),
                Box::new(tile(crate::fa::SLIDERS, accent, page(Section::Mixer), false)),
            ])),
        ]),
    )
}

// ---------- os níveis, a luz noturna e o não perturbe ----------

const TRACK_H: f32 = 62.0;
const TRACK_W: f32 = 26.0;
const LEVELS_H: f32 = 96.0;

// uma barra vertical: arrastar ou clicar escolhe o nível, a roda ajusta de cinco em cinco; embaixo, o botão do ícone
fn slider(level: u8, set: Option<fn(u8)>, muted: bool, icon: Rectangle, toggle: Option<fn()>) -> Rectangle {
    let filled = (TRACK_H * f32::from(level.min(100)) / 100.0).max(TRACK_W);

    let fill = Rectangle::new()
        .width(TRACK_W)
        .height(filled)
        .radius(TRACK_W / 2.0)
        .fill(if muted { theme::muted() } else { theme::accent() });

    let track = Rectangle::new().width(TRACK_W).height(TRACK_H).radius(TRACK_W / 2.0).fill(theme::hover()).align_child(Center, End);

    let track = match set {
        Some(set) => track
            .cursor(Pointer)
            .on_drag(move |point: Point| set(((1.0 - point.y / TRACK_H).clamp(0.0, 1.0) * 100.0).round() as u8))
            .on_scroll(move |scroll| {
                let step: i16 = if scroll.y < 0.0 { 5 } else { -5 };

                set((i16::from(level) + step).clamp(0, 100) as u8);
            })
            .child(fill),
        None => track.child(fill),
    };

    let mark = Rectangle::new()
        .width(TRACK_W)
        .height(TRACK_W)
        .radius(theme::full_radius(TRACK_W))
        .align_child(Center, Center)
        .child(icon);

    let mark = match toggle {
        Some(toggle) => mark.cursor(Pointer).press_over(theme::hover(), move |_| toggle()),
        None => mark,
    };

    let column = Column::new(children![track, spacer(1.0, 6.0), mark]).align(Center);

    let whole = Rectangle::new().width(TRACK_W).height(TRACK_H + 6.0 + TRACK_W).child(column);

    // sem resposta (a tela sem brilho controlável): apagado
    if set.is_none() { whole.opacity(0.4) } else { whole }
}

// um ícone grande que liga e desliga; `usable` falso o deixa apagado
fn toggle(icon: &str, on: bool, usable: bool, action: fn()) -> Rectangle {
    let button = Rectangle::new()
        .width(48.0)
        .height(48.0)
        .radius(theme::button_radius())
        .align_child(Center, Center)
        .child(crate::glyph::fa(icon, 34.0, 34.0, if on { theme::accent() } else { theme::muted() }));

    if usable { button.cursor(Pointer).press_over(theme::hover(), move |_| action()) } else { button.opacity(0.4) }
}

fn levels() -> Rectangle {
    let audio = Audio::read();
    let brightness = Brightness::read();

    let (volume, muted) = (audio.volume(), audio.muted());
    let (microphone, microphone_muted) = (audio.microphone_volume(), audio.microphone_muted());

    let sun = crate::glyph::fa(crate::fa::SUN, 15.0, 15.0, theme::text());

    let sliders = Row::new(children![
        // o brilho só responde com uma luz de fundo que o sistema deixe mudar
        slider(brightness.percent(), brightness.present().then_some(Brightness::set as fn(u8)), false, sun, None),
        slider(
            microphone,
            Some(Audio::set_microphone_volume as fn(u8)),
            microphone_muted,
            mic(if microphone_muted { theme::muted() } else { theme::text() }),
            Some(Audio::toggle_microphone_mute as fn()),
        ),
        slider(volume, Some(Audio::set_volume as fn(u8)), muted, speaker(muted), Some(Audio::toggle_mute as fn())),
    ])
    .gap(8.0)
    .align(Start);

    let dnd = crate::settings::Settings::read().flag("notify_dnd");

    let switches = Row::new(children![
        toggle(crate::fa::MOON, crate::nightlight::on(), crate::nightlight::available(), crate::nightlight::toggle),
        toggle(if dnd { crate::fa::BELL_SLASH } else { crate::fa::BELL }, dnd, true, toggle_dnd),
    ])
    .gap(4.0)
    .align(Start);

    Rectangle::new().width(RIGHT).height(LEVELS_H).child(Row::new(children![sliders, spacer(12.0, 1.0), switches]).align(Start))
}

// o não perturbe: as notificações vão para o histórico sem aparecer na pílula (o mesmo ajuste de Ajustes > Notificações)
fn toggle_dnd() {
    let on = crate::settings::Settings::read().flag("notify_dnd");

    crate::settings::set("notify_dnd", !on);
}

pub(super) fn mic(color: Color) -> Rectangle {
    crate::glyph::fa(crate::fa::MICROPHONE, 12.0, 16.0, color)
}

// ---------- os mostradores ----------

const GAUGE: f32 = 64.0;
const GAUGE_H: f32 = 40.0;
// o arco vai de -110° a +110° (0° é o alto, no sentido do relógio)
const SPAN: f32 = 220.0;

fn gauges() -> Rectangle {
    let cpu = Cpu::read().percent();
    let memory = Memory::read().percent();

    let (temperature, degrees) = match System::read().temperature {
        Some(degrees) => (degrees as f32, format!("{degrees}°")),
        None => (0.0, String::from("--")),
    };

    // 90 °C é o fim da escala
    Rectangle::new().width(RIGHT).height(GAUGE_H).align_child(Center, Center).child(
        Row::new(children![
            gauge(&format!("{cpu}%"), f32::from(cpu) / 100.0),
            gauge(&format!("{memory}%"), f32::from(memory) / 100.0),
            gauge(&degrees, (temperature / 90.0).clamp(0.0, 1.0)),
        ])
        .gap(7.0)
        .align(Center),
    )
}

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

fn gauge(value: &str, level: f32) -> Rectangle {
    let (center, radius) = (GAUGE / 2.0, 23.0);
    let origin = (center, 27.0);

    let mut shapes: Vec<Box<dyn Shape>> = Vec::new();

    const PIECES: usize = 28;

    for piece in 0..PIECES {
        let fraction = piece as f32 / (PIECES - 1) as f32;

        shapes.push(Box::new(
            Arc::new()
                .center(origin.0, origin.1)
                .radius(radius)
                .start(-SPAN / 2.0 + piece as f32 * SPAN / PIECES as f32)
                // um pouco a mais para as peças se emendarem
                .sweep(SPAN / PIECES as f32 + 0.8)
                .stroke(5.0, gradient(fraction))
                .cap(Cap::Butt),
        ));
    }

    // o ponteiro
    let angle = (-SPAN / 2.0 + level.clamp(0.0, 1.0) * SPAN).to_radians();
    let (sin, cos) = angle.sin_cos();

    shapes.push(Box::new(
        Line::new()
            .from(origin.0 + 8.0 * sin, origin.1 - 8.0 * cos)
            .to(origin.0 + (radius + 2.0) * sin, origin.1 - (radius + 2.0) * cos)
            .stroke(1.6, theme::text())
            .cap(Cap::Round),
    ));

    let dial = Rectangle::new().width(GAUGE).height(GAUGE_H).child(Canvas::new().width(GAUGE).height(GAUGE_H).shapes(shapes));

    let reading = Rectangle::new().width(GAUGE).height(GAUGE_H).align_child(Center, Center).child(label(value, 10.0));

    Rectangle::new().width(GAUGE).height(GAUGE_H).child(Stack::new(vec![Box::new(dial) as Box<dyn Widget>, Box::new(reading)]))
}

// ---------- embaixo: sessão, Umbriel, papéis de parede e ajustes ----------

fn shortcuts() -> Rectangle {
    Rectangle::new().width(RIGHT).height(28.0).align_child(Center, Center).child(
        Row::new(children![
            power(),
            umbriel(),
            picture().on_hover(state::hover_wallpaper).on_click(|_| state::open_wallpaper()),
            gear(false).press(|_| state::toggle_settings()),
        ])
        .gap(22.0)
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
