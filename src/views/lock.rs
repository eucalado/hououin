// a tela de bloqueio: o papel de parede escurecido, duas engrenagens enormes na cor da superfície do
// tema nos cantos de cima à esquerda e de baixo à direita, e tudo o mais centrado: data e hora no alto,
// a foto, o campo de senha em pílula e, embaixo, o player; os botões de sessão ficam no canto
use crate::hover::Press;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use amane::{
    Audio, Center, Color, Full, Image, Keyboard, LayerWindow, Lock, Media, Monitor, Padding, Parent,
    Point, Pointer, Rectangle, Row, Service, Stack, Start, Text, TextInput, Widget, children,
};

use crate::glyph::{Canvas, Path, Shape};

use super::calendar::icon as weather_icon;
use super::music::{Button, icon_sized};
use super::peek::speaker_in;
use super::session::icon as session_icon;
use super::label;
use crate::clock::Clock;
use crate::dates;
use crate::session::{self, Session};
use crate::theme;
use crate::wallpaper::Wallpaper;
use crate::weather::{self, Weather};

const FIELD: &str = "hououin-lock";
// quantas letras já foram digitadas: o campo só alinha ao centro medindo o que está nele
static TYPED: AtomicUsize = AtomicUsize::new(0);
const DANGER: Color = Color::rgb(236, 112, 124);
const WHITE: Color = Color::rgb(255, 255, 255);
// o "papel" da tela de bloqueio no tema claro: o branco da superfície (no escuro, as peças usam a superfície do tema)
const PAPER: Color = Color::rgb(240, 242, 250);
// a tinta escura que se lê sobre o papel
const INK: Color = Color::rgb(34, 42, 78);

// o tema escuro está ativo: as peças da tela (engrenagens, pílula, botões) seguem a superfície do tema
fn dark() -> bool {
    let surface = theme::surface();

    0.299 * f32::from(surface.red()) + 0.587 * f32::from(surface.green()) + 0.114 * f32::from(surface.blue()) < 128.0
}

// as peças: no tema claro o "papel" branco de sempre, no escuro a superfície do tema
fn paper() -> Color {
    if dark() { theme::surface() } else { PAPER }
}

// a tinta que se lê sobre as peças
fn ink() -> Color {
    if dark() { theme::text() } else { INK }
}

// o acento, escurecido quando é claro demais para se ver sobre o papel
fn deep(color: Color) -> Color {
    // sobre uma peça escura o acento já se vê
    if dark() {
        return color;
    }

    let light = (0.299 * f32::from(color.red()) + 0.587 * f32::from(color.green()) + 0.114 * f32::from(color.blue())) / 255.0;
    let k = if light > 0.5 { 0.55 } else { 1.0 };

    Color::rgb((f32::from(color.red()) * k) as u8, (f32::from(color.green()) * k) as u8, (f32::from(color.blue()) * k) as u8)
}

// a ação que espera a segunda confirmação (desligar, reiniciar e sair não disparam num clique só)
#[derive(Default)]
struct Armed(Option<Session>);

impl Service for Armed {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {}
}

// as medidas vêm de um quadro de 1600 x 900; `s` leva tudo para a tela de verdade
struct Frame {
    width: f32,
    height: f32,
    s: f32,
}

impl Frame {
    fn new(width: f32, height: f32) -> Self {
        Self { width, height, s: (width / 1600.0).min(height / 900.0) }
    }

    fn cx(&self) -> f32 {
        self.width / 2.0
    }
}

pub fn view(monitor: &Monitor) -> LayerWindow {
    crate::hover::begin();

    let frame = Frame::new(monitor.width as f32, monitor.height as f32);

    let wallpaper = Wallpaper::read().current.clone();

    let base = Rectangle::new().width(Parent).height(Parent).fill(Color::rgb(12, 13, 22));

    // mesmo tamanho de miniatura do papel de parede do fundo (pill.rs): a imagem já está decodificada,
    // senão o bloqueio esperaria a decodificação de uma imagem grande
    // a entrada: o papel de parede e o resto chegam ampliados e transparentes e assentam juntos
    let enter = crate::lock::entering();

    let picture = match wallpaper {
        Some(path) => base.fill(Image::cover(crate::wallpaper::shown(&path))),
        None => base,
    }
    .scale(1.0 + 0.18 * (1.0 - enter));

    // o papel de parede escurecido: o texto branco precisa de fundo escuro, seja qual for o tema
    let tint = Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(8, 9, 16, 160));

    let ui: Vec<Box<dyn Widget>> = vec![
        Box::new(gears(&frame)),
        Box::new(clock(&frame)),
        Box::new(user(&frame)),
        Box::new(status(&frame)),
        Box::new(player(&frame)),
        Box::new(forecast(&frame)),
        Box::new(sessions(&frame)),
    ];

    let ui = Rectangle::new()
        .width(Parent)
        .height(Parent)
        .scale(1.0 + 0.12 * (1.0 - enter))
        .opacity(enter)
        .child(Stack::new(ui).width(Parent).height(Parent));

    let layers: Vec<Box<dyn Widget>> = vec![Box::new(picture), Box::new(tint), Box::new(ui)];

    LayerWindow::new()
        .width(Full)
        .height(Full)
        .keyboard(Keyboard::Exclusive)
        .child(Rectangle::new().width(Parent).height(Parent).child(Stack::new(layers).width(Parent).height(Parent)))
}

// ---------- as engrenagens ----------

// uma engrenagem em anel, de dentes para fora e furo no meio, com o centro no canto (0, 0) do desenho;
// só o quarto de dentro da tela aparece, o resto cai fora do desenho
const HOLE: f32 = 345.0;
const ROOT: f32 = 470.0;
const TIP: f32 = 550.0;
const TEETH: usize = 12;

fn gear_path(s: f32, corner: (f32, f32), phase: f32) -> Path {
    let at = |radius: f32, degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();

        // 0° é a direita e cresce no sentido do relógio (o y da tela desce)
        (corner.0 + radius * s * cos, corner.1 + radius * s * sin)
    };

    let step = 360.0 / TEETH as f32;
    let mut points: Vec<(f32, f32)> = Vec::new();

    for tooth in 0..TEETH {
        let center = phase + tooth as f32 * step;

        points.push(at(ROOT, center - 8.0));
        points.push(at(TIP, center - 4.5));
        points.push(at(TIP, center + 4.5));
        points.push(at(ROOT, center + 8.0));

        // o fundo entre este dente e o seguinte, em arco
        let mut angle = center + 8.0 + 4.0;

        while angle < center + step - 8.0 - 1.0 {
            points.push(at(ROOT, angle));
            angle += 4.0;
        }
    }

    let mut path = polygon_open(&points);

    // o furo, no sentido contrário: o preenchimento o deixa vazio
    let hole: Vec<(f32, f32)> = (0..72).map(|index| at(HOLE, -(index as f32) * 5.0)).collect();

    path = path_extend(path, &hole);

    path
}

fn polygon_open(points: &[(f32, f32)]) -> Path {
    path_extend(Path::new(), points)
}

// mais uma peça fechada no mesmo caminho
fn path_extend(mut path: Path, points: &[(f32, f32)]) -> Path {
    path = path.move_to(points[0].0, points[0].1);

    for point in &points[1..] {
        path = path.line_to(point.0, point.1);
    }

    path.close()
}

// as duas engrenagens: sem degradê, sem contorno, só a cor da superfície do tema
fn gears(frame: &Frame) -> Rectangle {
    let s = frame.s;
    let side = (TIP + 4.0) * s;
    let color = paper();

    let top_left = Canvas::new().width(side).height(side).shapes(vec![Box::new(gear_path(s, (0.0, 0.0), -4.0).fill(color)) as Box<dyn Shape>]);
    let bottom_right = Canvas::new().width(side).height(side).shapes(vec![Box::new(gear_path(s, (side, side), 10.0).fill(color)) as Box<dyn Shape>]);

    Rectangle::new().width(Parent).height(Parent).child(Stack::new(vec![
        Box::new(place(0.0, 0.0, top_left)) as Box<dyn Widget>,
        Box::new(place(frame.width - side, frame.height - side, bottom_right)),
    ])
    .width(Parent)
    .height(Parent))
}

// ---------- colocar coisas ----------

// um widget com a ponta de cima à esquerda em (x, y)
fn place(x: f32, y: f32, child: impl Widget + 'static) -> Rectangle {
    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .align_child(Start, Start)
        .padding(Padding { top: y.max(0.0), right: 0.0, bottom: 0.0, left: x.max(0.0) })
        .child(child)
}

// um retângulo de tamanho fixo com o conteúdo no meio
fn boxed(width: f32, height: f32) -> Rectangle {
    Rectangle::new().width(width).height(height).align_child(Center, Center)
}

fn space(width: f32, height: f32) -> Rectangle {
    Rectangle::new().width(width).height(height)
}


// ---------- no alto: a data e a hora ----------

fn clock(frame: &Frame) -> Rectangle {
    let s = frame.s;
    let now = Clock::read();

    let (year, month, day) = now.today;
    let weekday = dates::weekday(year, month, day) as usize;

    let date = dates::short_date(year, month, day, weekday);

    let width = 700.0 * s;

    Rectangle::new().width(Parent).height(Parent).child(Stack::new(vec![
        Box::new(place(frame.cx() - width / 2.0, 88.0 * s, boxed(width, 56.0 * s).child(label(&date, 42.0 * s).color(WHITE)))) as Box<dyn Widget>,
        Box::new(place(frame.cx() - width / 2.0, 118.0 * s, boxed(width, 180.0 * s).child(label(&now.time, 150.0 * s).color(WHITE)))),
    ])
    .width(Parent)
    .height(Parent))
}

// ---------- o estado do bloqueio, sob o campo de senha ----------

fn status(frame: &Frame) -> Rectangle {
    let s = frame.s;
    let lock = Lock::read();
    let armed = Armed::read().0;

    // o estado normal é um cadeado; só os avisos viram palavra
    let (word, color) = if lock.checking() {
        (Some("verificando"), WHITE)
    } else if lock.failed() {
        (Some("incorreta"), DANGER)
    } else if let Some(action) = armed {
        (Some(match action {
            Session::Logout => "sair?",
            Session::Reboot => "reiniciar?",
            _ => "desligar?",
        }), DANGER)
    } else {
        (None, WHITE)
    };

    let width = 240.0 * s;
    let row = boxed(width, 40.0 * s);

    let row = match word {
        Some(word) => row.child(label(word, 19.0 * s).color(color).elide()),
        None => row.child(padlock(s, color)),
    };

    place(frame.cx() - width / 2.0, 652.0 * s, row)
}

// o cadeado: argola em arco e corpo com o furo da chave
fn padlock(s: f32, color: Color) -> Rectangle {
    crate::glyph::fa(crate::fa::LOCK, 24.0 * s, 26.0 * s, color)
}

// ---------- os botões de sessão, no canto de baixo à direita ----------

fn sessions(frame: &Frame) -> Rectangle {
    let s = frame.s;
    let armed = Armed::read().0;

    let button = |action: Session| {
        let hot = armed == Some(action);
        let size = 34.0 * s;

        Rectangle::new()
            .width(size)
            .height(size)
            .radius(size / 2.0)
            .fill(if hot { DANGER } else { paper() })
            .cursor(Pointer)
            .press_over(if hot { DANGER } else { paper() }, move |_| press(action))
            .align_child(Center, Center)
            .child(
                Rectangle::new()
                    .width(22.0)
                    .height(22.0)
                    .scale(0.62 * s.max(0.7) * 1.25)
                    .child(session_icon(action, if hot { WHITE } else { ink() })),
            )
    };

    let row = Row::new(
        [Session::Suspend, Session::Logout, Session::Reboot, Session::PowerOff]
            .into_iter()
            .map(|action| Box::new(button(action)) as Box<dyn Widget>)
            .collect(),
    )
    .gap(8.0 * s)
    .align(Center);

    let (width, height) = (4.0 * 34.0 * s + 3.0 * 8.0 * s, 34.0 * s);

    place(frame.width - 24.0 * s - width, frame.height - 24.0 * s - height, boxed(width, height).child(row))
}

// desligar, reiniciar e sair pedem um segundo clique no mesmo botão
fn press(action: Session) {
    if !action.needs_confirmation() {
        session::run(action);
        return;
    }

    if Armed::read().0 == Some(action) {
        Armed::write().0 = None;
        session::run(action);
        return;
    }

    Armed::write().0 = Some(action);

    // se ninguém confirmar, o aviso se desfaz
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(4));

        let mut armed = Armed::write();

        if armed.0 == Some(action) {
            armed.0 = None;
        }
    });
}

// ---------- a foto no centro, e o campo de senha em pílula ----------

fn user(frame: &Frame) -> Rectangle {
    let s = frame.s;
    let lock = Lock::read();

    let diameter = 235.0 * s;

    let avatar = Rectangle::new()
        .width(diameter)
        .height(diameter)
        .radius(diameter / 2.0)
        .border(3.0 * s.max(0.7), if lock.failed() { DANGER } else { paper() });

    let avatar = match crate::system::photo() {
        Some(path) => avatar.fill(Image::cover(path).thumbnail(470, 470)).clip(),
        None => {
            let name = crate::system::display_name();
            let initial: String = name.chars().take(1).collect::<String>().to_uppercase();

            avatar
                .fill(paper())
                .align_child(Center, Center)
                .child(label(&initial, 90.0 * s).color(deep(theme::accent())))
        }
    };

    Rectangle::new().width(Parent).height(Parent).child(Stack::new(vec![
        Box::new(place(frame.cx() - diameter / 2.0, 332.0 * s, avatar)) as Box<dyn Widget>,
        Box::new(password(frame, 620.0 * s, lock.failed())),
    ])
    .width(Parent)
    .height(Parent))
}

// a pílula com o campo de senha no meio, sem botão: Enter confirma
fn password(frame: &Frame, y: f32, failed: bool) -> Rectangle {
    let s = frame.s;
    let (width, height) = (220.0 * s, 40.0 * s);

    let size = (15.0 * s).max(11.0);
    let most = width - 44.0 * s;

    // o campo não tem alinhamento: ele ganha a largura do que está escrito (os pontinhos, ou o aviso
    // "senha" quando vazio) e a caixa o centraliza
    let typed = TYPED.load(Ordering::Relaxed);
    let content = if typed == 0 { crate::lang::tr("senha").into_owned() } else { "•".repeat(typed) };

    let measured = match Text::new(content).size(size).width() {
        amane::Size::Fixed(width) => width,
        amane::Size::Parent => most,
    };

    let field = (measured + 4.0).min(most);

    let input = TextInput::new(FIELD)
        .width(field)
        .size(size)
        .color(ink())
        .placeholder(crate::lang::tr("senha"))
        .password()
        .focused()
        .on_change(|text| TYPED.store(text.chars().count(), Ordering::Relaxed))
        .on_submit(|password| {
            if !password.is_empty() {
                Lock::unlock(&password);
            }

            TextInput::set_text(FIELD, "");
            TYPED.store(0, Ordering::Relaxed);
        });

    let pill = boxed(width, height)
        .radius(height / 2.0)
        .fill(paper())
        .border(2.0, if failed { DANGER } else { paper() })
        .child(input);

    place(frame.cx() - width / 2.0, y - height / 2.0, pill)
}

// ---------- embaixo: o player e o volume ----------

fn player(frame: &Frame) -> Rectangle {
    let s = frame.s;
    let media = Media::read();

    // sem nada tocando, o player e a barra de volume não aparecem
    let Some(active) = media.active() else {
        return Rectangle::new().width(Parent).height(Parent);
    };

    let width = 320.0 * s;
    let cx = frame.cx();
    let centered = move |center_y: f32, height: f32, child: Rectangle| place(cx - width / 2.0, center_y - height / 2.0, boxed(width, height).child(child));

    let title = if active.title().is_empty() { active.identity() } else { active.title() };

    // os mesmos botões do player do menu e da overview: círculo cinza para anterior e próxima, e o do
    // meio no acento
    let control = |kind: Button, main: bool| {
        let size = if main { 46.0 * s } else { 36.0 * s };

        // botões brancos: o do meio com o ícone no acento, os outros com a tinta escura
        let (fill, color) = if main { (paper(), deep(theme::accent())) } else { (paper(), ink()) };

        Rectangle::new()
            .width(size)
            .height(size)
            .radius(size / 2.0)
            .fill(fill)
            .cursor(Pointer)
            .align_child(Center, Center)
            .child(icon_sized(kind, color, size * 0.31))
    };

    let play = if active.playing() { Button::Pause } else { Button::Play };

    let controls = Rectangle::new().width(width).height(46.0 * s).align_child(Center, Center).child(
        Row::new(children![
            control(Button::Previous, false).press(|_| Media::previous()),
            control(play, true).press(|_| Media::play_pause()),
            control(Button::Next, false).press(|_| Media::next()),
        ])
        .gap(16.0 * s)
        .align(Center),
    );

    let layers: Vec<Box<dyn Widget>> = vec![
        Box::new(centered(738.0 * s, 36.0 * s, title_box(width, 36.0 * s, title, 20.0 * s))),
        Box::new(centered(790.0 * s, 46.0 * s, controls)),
        Box::new(volume(frame, 840.0 * s)),
    ];

    Rectangle::new().width(Parent).height(Parent).child(Stack::new(layers).width(Parent).height(Parent))
}

// o título no meio: só encurta com reticências quando não cabe, senão o texto encosta à esquerda
fn title_box(width: f32, height: f32, title: &str, size: f32) -> Rectangle {
    let text = label(title, size).color(WHITE);
    let fits = matches!(text.width(), amane::Size::Fixed(fixed) if fixed <= width);

    boxed(width, height).child(if fits { text } else { text.elide() })
}

// o volume: o alto-falante e uma barra deitada
fn volume(frame: &Frame, center_y: f32) -> Rectangle {
    let s = frame.s;
    let audio = Audio::read();

    let (level, muted) = (audio.volume(), audio.muted());

    let (width, height) = (130.0 * s, 14.0 * s);

    let fill = Rectangle::new()
        .width((width * f32::from(level.min(100)) / 100.0).max(height))
        .height(height)
        .radius(height / 2.0)
        .fill(if muted { theme::muted() } else { theme::lavender() });

    let track = Rectangle::new()
        .width(width)
        .height(height)
        .radius(height / 2.0)
        .fill(theme::hover())
        .cursor(Pointer)
        .on_drag(move |point: Point| Audio::set_volume(((point.x / width).clamp(0.0, 1.0) * 100.0).round() as u8))
        .child(fill);

    let icon = Rectangle::new()
        .width(30.0 * s)
        .height(26.0 * s)
        .radius(theme::round_menus(10.0 * s))
        .cursor(Pointer)
        .press(|_| Audio::toggle_mute())
        .align_child(Center, Center)
        .child(Rectangle::new().width(17.0).height(14.0).translate(1.5 * 1.25 * s.max(0.7), 0.0).scale(1.25 * s.max(0.7)).child(speaker_in(muted, if muted { Color::rgba(255, 255, 255, 140) } else { WHITE })));

    let total = 30.0 * s + 8.0 * s + width;

    place(frame.cx() - total / 2.0, center_y - 13.0 * s, Row::new(children![icon, space(8.0 * s, 1.0), track]).align(Center))
}

// ---------- o clima, no canto de baixo à esquerda ----------

fn forecast(frame: &Frame) -> Rectangle {
    let s = frame.s;
    let weather = Weather::read();

    let Some(current) = &weather.current else {
        return space(1.0, 1.0);
    };

    let content = Row::new(children![
        label(&format!("{}°", current.temperature), 22.0 * s).color(WHITE),
        space(10.0 * s, 1.0),
        weather_icon(weather::icon(current.code), 34.0 * s),
    ])
    .align(Center);

    place(28.0 * s, frame.height - 28.0 * s - 50.0 * s, boxed(110.0 * s, 50.0 * s).child(content))
}
