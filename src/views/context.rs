// o menu de contexto da área de trabalho e a busca rápida de aplicativos
use amane::{Center, Color, Column, Image, Padding, Parent, Pointer, Rectangle, Row, Scroll, Service, Stack, Start, Widget, children};

use crate::context::{self, Context};
use crate::glyph;
use crate::hover::Press;
use crate::liquid;
use crate::theme;
use crate::views::label;
use crate::wallpaper::Wallpaper;

const WIDTH: f32 = 224.0;
const PAD: f32 = 6.0;
const ROW: f32 = 34.0;
const SEPARATION: f32 = 10.0;
// a cabeça mostra a metade de cima do papel de parede, nunca menos que isto nem mais que aquilo
const HEAD_MIN: f32 = 44.0;
const HEAD_MAX: f32 = 88.0;

fn head_height() -> f32 {
    let inner = WIDTH - 2.0 * PAD;

    let (width, tall) = Wallpaper::read()
        .current
        .as_ref()
        .and_then(|path| crate::wallpaper::size(&crate::wallpaper::shown(path)))
        .map_or((16.0, 9.0), |(width, tall)| (width as f32, tall as f32));

    (inner * tall / width / 2.0).clamp(HEAD_MIN, HEAD_MAX)
}

fn height() -> f32 {
    2.0 * PAD + head_height() + PAD + 6.0 * ROW + SEPARATION
}

// a tela inteira, transparente: um clique esquerdo fecha, um direito reabre o menu onde caiu
fn catcher(monitor: &str) -> Rectangle {
    let monitor = monitor.to_string();

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(Color::TRANSPARENT)
        .on_move(context::moved)
        .on_click(move |button| match button {
            amane::Button::Right => context::open_menu(&monitor),
            _ => context::close(),
        })
}

// o papel de parede, de cima até a metade, com um véu leve
fn head() -> Rectangle {
    let width = WIDTH - 2.0 * PAD;
    let height = head_height();

    let picture = match Wallpaper::read().current.clone() {
        Some(path) => {
            let file = crate::wallpaper::shown(&path);
            let (w, t) = crate::wallpaper::size(&file).map_or((16.0, 9.0), |(w, t)| (w as f32, t as f32));
            let full = (width * t / w).round().max(height);

            let image = Rectangle::new().width(width).height(full).fill(Image::cover(file).thumbnail(crate::wallpaper::thumb(width), crate::wallpaper::thumb(full)));

            Rectangle::new().width(width).height(height).clip().align_child(Start, Start).child(image)
        }
        None => Rectangle::new().width(width).height(height).fill(theme::hover()),
    };

    let veil = Rectangle::new().width(width).height(height).fill(theme::with_opacity(Color::rgb(0, 0, 0), 0.12));

    Rectangle::new()
        .width(width)
        .height(height)
        .radius(theme::button_radius())
        .clip()
        .child(Stack::new(vec![Box::new(picture) as Box<dyn Widget>, Box::new(veil)]))
}

// o item entra um pouco depois do anterior, deslizando da esquerda
fn item(icon: &str, text: &str, action: fn(), index: usize, opened: f32) -> Rectangle {
    let shown = ((opened - 0.06 * index as f32) / 0.55).clamp(0.0, 1.0);

    Rectangle::new()
        .width(WIDTH - 2.0 * PAD)
        .height(ROW)
        .opacity(shown)
        .translate(-10.0 * (1.0 - shown), 0.0)
        .radius(theme::button_radius())
        .cursor(Pointer)
        .press(move |_| action())
        .padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 12.0 })
        .align_child(Start, Center)
        .child(
            Row::new(children![
                Rectangle::new().width(18.0).height(18.0).align_child(Center, Center).child(glyph::fa(icon, 15.0, 15.0, theme::accent())),
                label(text, 13.0),
            ])
            .gap(12.0)
            .align(Center),
        )
}

// o cartão do menu, no ponto do clique
pub fn menu(monitor: &amane::Monitor, context: &Context) -> Rectangle {
    let (x, y) = context::place(context.x, context.y, WIDTH, height(), (monitor.width as f32, monitor.height as f32));

    let opened = context.opened();

    // o cartão cresce a partir do canto mais perto do clique, enquanto aparece
    let grow = 0.88 + 0.12 * opened;
    let (anchor_x, anchor_y) = (if x < context.x { 1.0 } else { 0.0 }, if y < context.y { 1.0 } else { 0.0 });

    let rows = Column::new(vec![
        Box::new(item(crate::fa::ROCKET, "lançar app", context::search, 0, opened)) as Box<dyn Widget>,
        Box::new(item(crate::fa::IMAGE, "papel de parede", context::open_wallpaper_settings, 1, opened)),
        Box::new(item(crate::fa::PALETTE, "criar tema", context::open_colors_settings, 2, opened)),
        Box::new(item(crate::fa::SLIDERS, "controle central", context::open_control, 3, opened)),
        Box::new(item(crate::fa::SHAPES, "widgets", context::open_widgets_settings, 4, opened)),
        Box::new(Rectangle::new().width(1.0).height(SEPARATION)),
        Box::new(item(crate::fa::GEAR, "ajustes", context::open_settings_home, 5, opened)),
    ]);

    let content = Rectangle::new()
        .width(WIDTH)
        .height(height())
        .radius(theme::card_radius())
        .clip()
        .padding(Padding { top: PAD, right: PAD, bottom: PAD, left: PAD })
        .child(Column::new(vec![Box::new(head()) as Box<dyn Widget>, Box::new(Rectangle::new().width(1.0).height(PAD)), Box::new(rows)]));

    // o fundo, a borda e a sombra são os mesmos da pílula e dos menus (o cartão cresce a folga da sombra)
    let card = liquid::card(WIDTH, height(), theme::card_radius(), content)
        .opacity((opened * 1.6).min(1.0))
        .scale(grow)
        .translate(WIDTH * (1.0 - grow) * (anchor_x - 0.5), height() * (1.0 - grow) * (anchor_y - 0.5))
        // clicar na parte sem botão (cabeça, margens) não fecha o menu
        .on_click(|_| {});

    catcher(&context.monitor)
        .padding(Padding { top: y - liquid::MARGIN, right: 0.0, bottom: 0.0, left: x - liquid::MARGIN })
        .align_child(Start, Start)
        .child(card)
}

// ---------- busca rápida ----------

const BOX: f32 = 440.0;
const FIELD: f32 = 36.0;
const RESULT: f32 = 32.0;
const SHOWN: usize = 6;

fn field(query: &str) -> Rectangle {
    let typed: Box<dyn Widget> = if query.is_empty() {
        Box::new(label("Buscar aplicativo…", 13.0).color(theme::muted()))
    } else {
        Box::new(label(query, 13.0).color(theme::text()))
    };

    let caret = Rectangle::new().width(1.5).height(16.0).fill(theme::accent());

    Rectangle::new()
        .width(BOX - 2.0 * PAD)
        .height(FIELD)
        .radius(theme::full_radius(FIELD))
        .fill(theme::chip_shell(theme::surface()))
        .border(theme::outline_width(), theme::outline())
        .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 14.0 })
        .align_child(Start, Center)
        .child(
            Row::new(if query.is_empty() { vec![Box::new(caret) as Box<dyn Widget>, typed] } else { vec![typed, Box::new(caret) as Box<dyn Widget>] })
                .gap(2.0)
                .align(Center),
        )
}

fn result(app: &amane::DesktopApp, selected: bool) -> Rectangle {
    let ink = if selected { theme::on_accent() } else { theme::text() };

    let icon = match app.icon_path() {
        Some(path) => Rectangle::new().width(20.0).height(20.0).fill(Image::contain(crate::icons::themed(path)).thumbnail(40, 40)),
        None => Rectangle::new()
            .width(20.0)
            .height(20.0)
            .radius(theme::full_radius(20.0))
            .fill(theme::chip_shell(theme::surface()))
            .border(theme::outline_width(), theme::outline())
            .align_child(Center, Center)
            .child(label(&app.name().chars().take(1).collect::<String>(), 10.0).color(theme::accent())),
    };

    let launched = app.clone();

    Rectangle::new()
        .width(BOX - 2.0 * PAD)
        .height(RESULT)
        .radius(theme::full_radius(RESULT))
        .fill(if selected { theme::accent() } else { Color::TRANSPARENT })
        .cursor(Pointer)
        .on_click(move |_| context::launch(&launched))
        .on_scroll(|scroll: Scroll| context::move_selection(if scroll.y > 0.0 { 1 } else { -1 }))
        .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 })
        .align_child(Start, Center)
        .child(Row::new(children![icon, label(app.name(), 12.0).color(ink).elide()]).gap(10.0).align(Center))
}

// a barra no centro da tela e os resultados logo abaixo
pub fn search(monitor: &amane::Monitor, context: &Context) -> Rectangle {
    let apps = context::results();
    let selected = context.selected.min(apps.len().saturating_sub(1));
    let first = selected.saturating_sub(SHOWN - 1);

    let mut rows: Vec<Box<dyn Widget>> = vec![Box::new(field(&context.query))];

    let mut shown = apps.iter().enumerate().skip(first).take(SHOWN).peekable();

    if !context.query.trim().is_empty() {
        if shown.peek().is_none() {
            rows.push(Box::new(Rectangle::new().width(BOX - 2.0 * PAD).height(RESULT).align_child(Center, Center).child(label("Nenhum aplicativo", 12.0).color(theme::muted()))));
        }

        for (position, app) in shown {
            rows.push(Box::new(result(app, position == selected)));
        }
    }

    let count = rows.len();
    let opened = context.opened();
    let height = 2.0 * PAD + FIELD + (count.saturating_sub(1)) as f32 * RESULT + count.saturating_sub(1) as f32 * 2.0;

    let content = Rectangle::new()
        .width(BOX)
        .height(height)
        .radius(theme::card_radius())
        .clip()
        .padding(Padding { top: PAD, right: PAD, bottom: PAD, left: PAD })
        .child(Column::new(rows).gap(2.0));

    let card = liquid::card(BOX, height, theme::card_radius(), content)
        // a barra cresce do centro e sobe um pouco, enquanto aparece
        .opacity((opened * 1.6).min(1.0))
        .scale(0.94 + 0.06 * opened)
        .translate(0.0, 14.0 * (1.0 - opened))
        .on_click(|_| {});

    // a barra fica na altura do meio da tela e a lista cresce para baixo
    catcher(&context.monitor)
        .padding(Padding { top: (monitor.height as f32 / 2.0 - (PAD + FIELD / 2.0) - liquid::MARGIN).max(0.0), right: 0.0, bottom: 0.0, left: 0.0 })
        .align_child(Center, Start)
        .child(card)
}

// desenhado neste monitor (aberto ou ainda sumindo)
pub fn shown(context: &Context, monitor: &amane::Monitor) -> bool {
    context.visible() && context.monitor == monitor.name
}
