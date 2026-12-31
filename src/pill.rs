// as janelas: a pill, a faixa reservada e o fundo que fecha o menu
// (a pill fica na camada Top, não na Overlay: assim um programa em tela cheia cobre a pill)
use amane::{
    Center, Color, Column, Full, Image, InputArea, Key, Keyboard, Layer, LayerWindow, Parent, Pointer, Rectangle,
    Service, Stack, Start, Vertical, Zone, children,
};

use crate::context::{Context, Kind as ContextKind};
use crate::liquid;
use crate::settings::{MAX_SCALE, Settings};
use crate::state::{self, Mode, Shell, Tab};
use crate::theme;
use crate::tray::{self, Tray, TrayMenu};
use crate::views;
use crate::wallpaper::Wallpaper;

const NAMESPACE: &str = "hououin";

// até onde duas gotas se fundem enquanto a forma muda
const LIQUID_CONNECTION: f32 = 10.0;

// as janelas nascem com folga para a maior escala
const WINDOW_W: f32 = theme::WINDOW_WIDTH * MAX_SCALE;
const PILL_WINDOW_H: f32 = theme::WINDOW_HEIGHT * MAX_SCALE;
const MENU_WINDOW_H: f32 = theme::MENU_WINDOW_HEIGHT * MAX_SCALE;

// o desenho é feito no tamanho lógico (760 de largura) e a escala o amplia a partir do
// topo central, então a pílula cresce e encolhe sem sair do lugar
fn scaled(content: Rectangle, scale: f32, window_height: f32) -> Rectangle {
    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .align_child(Center, Start)
        .scale(scale)
        .translate(0.0, window_height * (scale - 1.0) / 2.0)
        .child(content)
}

fn menu_mode(mode: Mode) -> bool {
    matches!(mode, Mode::Panel | Mode::Session | Mode::Wallpaper | Mode::Polkit)
}

// a pílula em si (repouso, espiada, avisos) fica na camada Top e some sob janelas em tela cheia
pub fn view() -> LayerWindow {
    pill_window(Layer::Top, !menu_mode(Shell::read().mode))
}

// os menus (painel, sessão, papel de parede) foram chamados por alguém: ficam por cima de tudo.
// são duas janelas fixas, uma por camada, e só a da vez desenha; trocar a camada de uma janela
// só mostrava o resultado depois que o compositor reorganizava a tela
pub fn menus() -> LayerWindow {
    pill_window(Layer::Overlay, menu_mode(Shell::read().mode))
}

fn pill_window(layer: Layer, active: bool) -> LayerWindow {
    crate::hover::begin();
    crate::typography::enter(crate::typography::Surface::Menus);

    let shell = Shell::read();
    let mode = shell.mode;

    if !active {
        let window = LayerWindow::new();

        // a janela dos menus é sempre do tamanho da tela (ela também pega o clique de fora)
        let window = if layer == Layer::Overlay {
            window.width(Full).height(Full)
        } else {
            window.width(WINDOW_W).height(PILL_WINDOW_H)
        };

        return window
            .anchor_vertical(Vertical::Top)
            .layer(layer)
            .space(Zone::Ignore)
            .namespace(if layer == Layer::Overlay { "hououin-menus" } else { NAMESPACE })
            .keyboard(Keyboard::None)
            .click_through()
            .child(Rectangle::new().width(Parent).height(Parent));
    }

    let width = shell.width.value();
    let height = shell.height.value();
    let target_width = shell.target_width();
    let target_height = shell.target_height();

    // na rolagem o repouso é uma faixa de módulos que corre sob a pílula
    let scrolling = mode == Mode::Rest && crate::scroller::enabled();

    // o conteúdo já nasce no tamanho final e é recortado, sem se espremer
    let content = Rectangle::new()
        .width(if scrolling { width } else { target_width })
        .height(target_height)
        .opacity(shell.fade.value())
        .child(match mode {
            Mode::Rest if scrolling => views::scroller(&shell, width),
            Mode::Rest => views::rest(shell.unread),
            Mode::Peek => views::peek(&shell),
            Mode::Alert => match (&shell.osd, shell.volume, &shell.toast) {
                (Some(event), _, _) => views::osd(event),
                (None, Some((volume, muted)), _) => views::volume(volume, muted, &shell.volume_device),
                (None, None, Some(entry)) => views::toast(entry),
                (None, None, None) => views::alert(&shell.alert),
            },
            Mode::Panel => views::panel(&shell),
            Mode::Wallpaper => views::wallpaper(&shell),
            Mode::Session => views::session(shell.confirm, shell.cursor),
            Mode::Polkit => views::polkit(),
        });

    let radius = shell.radius.value();

    let top = theme::top();

    // o líquido: a pílula e duas gotas (a da frente e a de trás) que a esticam enquanto muda de tamanho
    let blob = |width: f32, height: f32| liquid::Blob {
        x: (theme::WINDOW_WIDTH - width) / 2.0,
        y: top,
        width,
        height,
        radius,
    };


    let trail = (shell.trail.0.value(), shell.trail.1.value());

    // sem diferença entre as gotas não há o que fundir (e a fusão incharia a forma alguns pixels)
    let stretch = [trail.0 - width, trail.1 - height]
        .into_iter()
        .fold(0.0_f32, |most, gap| most.max(gap.abs()));

    let connection = LIQUID_CONNECTION * (stretch / 6.0).min(1.0);

    let surface = liquid::surface(
        theme::background(),
        // a pílula (repouso, espiada, aviso, sessão) tem a borda dela; os menus, a do shell
        if matches!(mode, Mode::Panel | Mode::Wallpaper | Mode::Polkit) { theme::border() } else { theme::pill_border() },
        &[blob(width, height), blob(trail.0, trail.1)],
        connection,
    );

    let pill = Rectangle::new()
        .width(width)
        .height(height)
        .radius(radius)
        .fill(Color::TRANSPARENT)
        .clip()
        .align_child(Center, Start)
        .child(content);

    // quem sente o mouse vai da borda da tela até o pé da pílula: a folga de cima também conta,
    // senão jogar o ponteiro contra a borda passa por cima dela
    let reach = Rectangle::new()
        .width(width)
        .height(top + height)
        .padding(amane::Padding { top, right: 0.0, bottom: 0.0, left: 0.0 })
        .align_child(Center, Start)
        .on_hover(state::hover)
        .child(pill);

    let gestures = scrolling;

    let reach = match mode {
        // na rolagem quem clica é a faixa de gesto por baixo
        Mode::Rest if gestures => reach.on_scroll(|scroll| state::scroll_wheel(scroll.y > 0.0)),
        Mode::Rest => reach.cursor(Pointer).on_click(|_| state::open(Tab::Overview)),
        Mode::Peek => reach.cursor(Pointer).on_click(|_| state::peek_click()),
        Mode::Alert => reach.cursor(Pointer).on_click(|_| state::alert_click()),
        // clicar no menu em si não faz nada; clicar fora dele (o fundo) fecha
        // no seletor de papel de parede, uma área vazia volta ao painel
        Mode::Wallpaper => reach.on_click(|_| state::back_to_panel()),
        Mode::Panel | Mode::Session | Mode::Polkit => reach.on_click(|_| {}),
    };

    // a área do mouse é o tamanho final: assim ela não treme durante a animação
    let target_scale = shell.target_scale();

    // puxando, o mouse pode sair da pílula: a janela inteira escuta até soltar
    let pulling = scrolling && shell.scroll.dragging;

    let area = InputArea {
        x: if pulling { 0 } else { ((WINDOW_W - target_width * target_scale) / 2.0) as i32 },
        y: 0,
        width: if pulling { WINDOW_W as i32 } else { (target_width * target_scale).ceil() as i32 },
        height: ((top + target_height) * target_scale).ceil() as i32,
    };

    let mut areas = vec![area];

    // a bandeja de ícones, logo abaixo da espiada
    let bar = if (mode == Mode::Peek || (scrolling && shell.scroll.module == crate::scroller::Module::Group)) && shell.tray_open {
        views::tray_bar()
    } else {
        None
    };
    let count = Tray::read().items.len();

    // a pílula e, abaixo dela, a bandeja (a coluna só existe com a bandeja aberta)
    let bar_left = bar.is_some().then(|| tray::bar_left(target_width, count));

    if let Some(left) = bar_left {
        areas.push(InputArea {
            x: (WINDOW_W / 2.0 + (left - theme::WINDOW_WIDTH / 2.0) * target_scale) as i32,
            y: (tray::bar_top() * target_scale) as i32,
            width: (tray::width_of(count) * target_scale).ceil() as i32,
            height: (tray::BAR_HEIGHT * target_scale).ceil() as i32,
        });
    }

    let slot = Rectangle::new().width(theme::WINDOW_WIDTH);

    let slot = if bar.is_some() { slot.height(tray::bar_top()) } else { slot.height(Parent) };

    // a faixa de gesto tem largura fixa (a pílula muda de tamanho enquanto se puxa, e o ponto do mouse
    // precisa de uma régua que não ande); fica por baixo, os botões dos módulos ficam por cima
    let reach = if gestures {
        let surface = Rectangle::new()
            .width(theme::WINDOW_WIDTH)
            .height(Parent)
            .on_scroll(|scroll| state::scroll_wheel(scroll.y > 0.0))
            .on_drag(|point: amane::Point| state::scroll_drag(point.x))
            .on_click(|_| state::scroll_click());

        let centered = Rectangle::new().width(theme::WINDOW_WIDTH).height(Parent).align_child(Center, Start).child(reach);

        Rectangle::new()
            .width(theme::WINDOW_WIDTH)
            .height(Parent)
            .child(Stack::new(vec![Box::new(surface) as Box<dyn amane::Widget>, Box::new(centered)]).width(Parent).height(Parent))
    } else {
        reach
    };

    let pill_slot = slot.align_child(Center, Start).child(reach);

    let stage = match bar {
        Some(bar) => Rectangle::new().width(theme::WINDOW_WIDTH).height(Parent).child(Column::new(children![
            pill_slot,
            Rectangle::new()
                .width(theme::WINDOW_WIDTH)
                .height(tray::BAR_HEIGHT)
                .padding(amane::Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: bar_left.unwrap_or(0.0),
                })
                .align_child(Start, Start)
                .child(bar),
        ])),
        None => pill_slot,
    };

    let keyboard = if menu_mode(mode) {
        Keyboard::Exclusive
    } else {
        Keyboard::None
    };

    let menus = layer == Layer::Overlay;

    let window = LayerWindow::new();

    let window = if menus {
        // tela inteira: sem região de entrada, tudo recebe o mouse
        window.width(Full).height(Full)
    } else {
        window.width(WINDOW_W).height(PILL_WINDOW_H).input_region(areas)
    };

    let window = window
        .anchor_vertical(Vertical::Top)
        .layer(layer)
        .space(Zone::Ignore)
        .namespace(if menus { "hououin-menus" } else { NAMESPACE })
        .keyboard(keyboard)
        .on_key(state::key);

    // o líquido fica atrás de tudo, do tamanho da janela
    let stage = Rectangle::new().width(theme::WINDOW_WIDTH).height(Parent).child(
        Stack::new(vec![Box::new(surface) as Box<dyn amane::Widget>, Box::new(stage)]).width(Parent).height(Parent),
    );

    let stage = scaled(stage, shell.scale.value(), PILL_WINDOW_H);

    if !menus {
        return window.child(stage);
    }

    // o fundo transparente fecha o menu; o menu fica no topo, no centro
    window.child(
        Rectangle::new()
            .width(Parent)
            .height(Parent)
            .fill(Color::TRANSPARENT)
            .on_click(|_| state::outside_click())
            .align_child(Center, Start)
            .child(Rectangle::new().width(WINDOW_W).height(PILL_WINDOW_H).child(stage)),
    )
}

pub fn reserve() -> LayerWindow {
    // o espaço reservado acompanha a densidade da pílula
    let scale = Settings::read().pill_scale();

    LayerWindow::new()
        .width(Full)
        .height(((theme::top() + theme::HEIGHT + theme::window_gap()) * scale).ceil())
        .anchor_vertical(Vertical::Top)
        .layer(Layer::Bottom)
        .space(Zone::Reserve)
        .namespace("hououin-reserve")
        .click_through()
        .child(Rectangle::new().width(Parent).height(Parent).fill(Color::TRANSPARENT))
}

// janela do menu de contexto da bandeja: só existe com o menu aberto
pub fn tray_menu() -> LayerWindow {
    crate::typography::enter(crate::typography::Surface::Menus);
    crate::hover::begin();

    let menu = TrayMenu::read();
    let scale = Settings::read().pill_scale();

    // x lógico → pixel: a janela é centrada e a escala parte do centro
    let area = InputArea {
        x: (WINDOW_W / 2.0 + (menu.x - theme::WINDOW_WIDTH / 2.0) * scale) as i32,
        y: (tray::menu_top() * scale) as i32,
        width: (tray::MENU_WIDTH * scale).ceil() as i32,
        height: (menu.height() * scale).ceil() as i32,
    };

    let window = LayerWindow::new()
        .width(WINDOW_W)
        .height(MENU_WINDOW_H)
        .anchor_vertical(Vertical::Top)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .namespace("hououin-tray-menu")
        .keyboard(if menu.open { Keyboard::Exclusive } else { Keyboard::None })
        // fechada, a janela continua aberta mas não recebe o mouse
        .input_region(if menu.open { vec![area] } else { Vec::new() })
        .on_key(|key| {
            if key == Key::Escape {
                tray::close_menu();
                state::close();
            }
        });

    // fechado, a janela fica vazia
    if !menu.open {
        return window.child(Rectangle::new().width(Parent).height(Parent));
    }

    window.child(scaled(
        Rectangle::new()
            .width(theme::WINDOW_WIDTH)
            .height(Parent)
            .padding(amane::Padding {
                top: tray::menu_top(),
                right: 0.0,
                bottom: 0.0,
                left: menu.x,
            })
            .align_child(Start, Start)
            .child(views::tray_menu(&menu)),
        scale,
        MENU_WINDOW_H,
    ))
}

// o menu de contexto da área de trabalho e a busca rápida: uma janela por monitor, só com o monitor
// do clique desenhando; fechada, não recebe o mouse
pub fn context(monitor: &amane::Monitor) -> LayerWindow {
    crate::typography::enter(crate::typography::Surface::Menus);
    crate::hover::begin();

    let context = Context::read();
    let open = views::context_shown(&context, monitor);
    // sumindo, ele ainda aparece mas não segura mais o mouse nem o teclado
    let active = open && context.active();
    let searching = active && context.kind == ContextKind::Search;

    let window = LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .namespace("hououin-context")
        .keyboard(if searching { Keyboard::Exclusive } else { Keyboard::None })
        .on_key(crate::context::key);

    if !open {
        return window.click_through().child(Rectangle::new().width(Parent).height(Parent));
    }

    let window = if active { window } else { window.click_through() };

    window.child(if context.kind == ContextKind::Search { views::context_search(monitor, &context) } else { views::context_menu(monitor, &context) })
}

// o guia de boas-vindas: uma janela por monitor, cobrindo a tela; fechada, não recebe o mouse
pub fn hello(_monitor: &amane::Monitor) -> LayerWindow {
    crate::typography::enter(crate::typography::Surface::Menus);
    let hello = crate::hello::Hello::read();

    let window = LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .namespace("hououin-hello")
        .keyboard(if hello.active() { Keyboard::Exclusive } else { Keyboard::None })
        .on_key(crate::hello::key);

    if !hello.visible() {
        return window.click_through().child(Rectangle::new().width(Parent).height(Parent));
    }

    let window = if hello.active() { window } else { window.click_through() };

    window.child(views::hello_card(&hello))
}

// o papel de parede: uma janela atrás de tudo (transparente enquanto não há um escolhido)
pub fn background(monitor: &amane::Monitor) -> LayerWindow {
    crate::typography::enter(crate::typography::Surface::Menus);
    let wallpaper = Wallpaper::read();

    let window = LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Background)
        .space(Zone::Ignore)
        .namespace("hououin-wallpaper");

    let Some(current) = wallpaper.current.clone() else {
        // sem wallpaper escolhido, a janela fica transparente e deixa o fundo de antes aparecer
        let empty = Rectangle::new().width(Parent).height(Parent).fill(Color::TRANSPARENT);

        return with_widgets(window, vec![Box::new(empty)], views::floating(), monitor);
    };

    let image = |path: std::path::PathBuf| {
        Rectangle::new()
            .width(Parent)
            .height(Parent)
            .fill(Image::cover(crate::wallpaper::shown(&path)))
    };

    let progress = wallpaper.fade.value();

    let floating = views::floating();

    let style = Settings::read().text("wallpaper_transition").to_string();

    // durante a troca a imagem nova aparece por cima da antiga
    match (&wallpaper.previous, progress < 1.0) {
        (Some(previous), true) if style != "none" => {
            // o círculo nasce na pílula, no topo da tela, e cresce até cobrir tudo
            if style == "circle" {
                let circle = circle_reveal(&current, monitor, progress);

                return with_widgets(window, vec![Box::new(image(previous.clone())), Box::new(circle)], floating, monitor);
            }

            let fresh = image(current).opacity(progress);

            let fresh = if style == "zoom" { fresh.scale(1.08 - 0.08 * progress) } else { fresh };

            with_widgets(window, vec![Box::new(image(previous.clone())), Box::new(fresh)], floating, monitor)
        }
        _ => with_widgets(window, vec![Box::new(image(current))], floating, monitor),
    }
}

// de onde o círculo nasce: o centro da pílula, no topo da tela
const CIRCLE_ORIGIN_Y: f32 = 24.0;

// o raio do círculo que mostra a imagem nova: de 0 até alcançar o canto mais distante da origem
fn circle_radius(width: f32, height: f32, progress: f32) -> f32 {
    let (x, y) = (width / 2.0, CIRCLE_ORIGIN_Y);
    let farthest = (x.max(width - x)).hypot((y).max(height - y));

    farthest * progress.clamp(0.0, 1.0)
}

// a imagem nova só aparece dentro do círculo; a imagem em si fica parada na tela, só o recorte cresce
fn circle_reveal(path: &std::path::Path, monitor: &amane::Monitor, progress: f32) -> Rectangle {
    let (width, height) = (monitor.width as f32, monitor.height as f32);
    let radius = circle_radius(width, height, progress).max(1.0);
    let (x, y) = (width / 2.0 - radius, CIRCLE_ORIGIN_Y - radius);

    let picture = Rectangle::new()
        .width(width)
        .height(height)
        .fill(Image::cover(crate::wallpaper::shown(path)))
        .translate(-x, -y);

    Rectangle::new().width(radius * 2.0).height(radius * 2.0).radius(radius).clip().translate(x, y).child(picture)
}

// o papel de parede e, por cima, os widgets flutuantes (quando ligados)
fn with_widgets(window: LayerWindow, mut layers: Vec<Box<dyn amane::Widget>>, floating: Option<Rectangle>, monitor: &amane::Monitor) -> LayerWindow {
    if let Some(floating) = floating {
        layers.push(Box::new(floating));
    }

    let name = monitor.name.clone();

    // o botão direito na área de trabalho abre o menu de contexto; o resto do clique não faz nada
    window.child(
        Rectangle::new()
            .width(Parent)
            .height(Parent)
            .on_move(crate::context::moved)
            .on_click(move |button| {
                if button == amane::Button::Right {
                    crate::context::open_menu(&name);
                }
            })
            .child(Stack::new(layers).width(Parent).height(Parent)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_circle_grows_from_nothing_to_the_farthest_corner() {
        assert_eq!(circle_radius(1600.0, 900.0, 0.0), 0.0);

        let full = circle_radius(1600.0, 900.0, 1.0);

        // o canto de baixo (800, 900) a partir de (800, 24) é o mais distante: o círculo cobre a tela toda
        assert!(full >= (800.0f32).hypot(876.0) - 0.01);
        assert!(circle_radius(1600.0, 900.0, 0.5) < full);
        // fora do intervalo não passa do cheio
        assert_eq!(circle_radius(1600.0, 900.0, 3.0), full);
    }
}
