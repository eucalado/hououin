// o menu do Umbriel, com as peças do control center: botões com contorno, o destaque que desliza e cartões.
// À esquerda o layout do workspace e a janela em foco; à direita gap, borda e cantos.
use amane::{
    Center, Color, Column, Padding, Parent, Pointer, Rectangle, Row, Service, Size, Stack, Start, Text, Weight, Widget,
    children,
};

use super::label;
use crate::hover::Press;
use crate::theme;
use crate::umbriel::{self, Compositor, Focus, Look, Window};

const LEFT: f32 = 344.0;
const RIGHT: f32 = 170.0;
const GAP: f32 = 8.0;
const BETWEEN: f32 = 10.0;

const LAYOUT_H: f32 = 46.0;
const FRAME_H: f32 = 40.0;
const WINDOW_H: f32 = 128.0;
const BODY: f32 = LAYOUT_H + FRAME_H + WINDOW_H + 2.0 * GAP;

// a identidade do destaque que desliza entre os layouts
const MARK: u64 = 0x0b_1e01;

const LAYOUTS: [(&str, &str, &str); 4] = [
    ("scrolling", "Scrolling", crate::fa::TABLE_COLUMNS),
    ("dwindle", "Dwindle", crate::fa::TABLE_CELLS_LARGE),
    ("master", "Master", crate::fa::TABLE_LIST),
    ("stacking", "Stacking", crate::fa::LAYER_GROUP),
];

const WIDTHS: [(&str, f64); 4] = [("⅓", 0.333), ("½", 0.5), ("⅔", 0.667), ("100%", 1.0)];

pub fn view() -> Rectangle {
    let compositor = Compositor::read();
    let width = LEFT + BETWEEN + RIGHT;

    let body = match &compositor.focus {
        Some(focus) => Rectangle::new()
            .width(width)
            .height(BODY)
            .child(Row::new(children![left(focus), space(BETWEEN, 1.0), right(compositor.look)]).align(Start)),
        None => card(width, BODY)
            .align_child(Center, Center)
            .child(label("Sem conexão com o Umbriel", 13.0).color(theme::muted())),
    };

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .padding(Padding { top: 18.0, right: 18.0, bottom: 14.0, left: 18.0 })
        .child(body)
}

fn space(width: f32, height: f32) -> Rectangle {
    Rectangle::new().width(width).height(height)
}

fn icon(svg: &str, size: f32, color: Color) -> Rectangle {
    crate::glyph::fa(svg, size, size, color)
}

// um cartão como os do control center
fn card(width: f32, height: f32) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(height)
        .radius(theme::round_menus(18.0))
        .fill(theme::chip_shell(theme::surface()))
        .border(theme::outline_width(), theme::outline())
}

// uma bolha clicável. Acesa no destaque; apagada (e sem clique) quando não se aplica
fn bubble(
    width: f32,
    height: f32,
    base: Color,
    selected: bool,
    content: impl Widget + 'static,
    press: Option<Box<dyn Fn()>>,
) -> Rectangle {
    let fill = if selected { theme::accent() } else { base };

    let bubble = Rectangle::new()
        .width(width)
        .height(height)
        .radius(theme::round_menus(14.0))
        .fill(fill)
        .border(if selected { 0.0 } else { theme::outline_width() }, theme::outline())
        .align_child(Center, Center)
        .child(content);

    match press {
        Some(press) => bubble.cursor(Pointer).press_over(fill, move |_| press()),
        None => bubble,
    }
}

// o ícone em cima e o nome embaixo
fn stacked(width: f32, svg: &str, name: &str, ink: Color, text: Color) -> Column {
    Column::new(children![
        Rectangle::new().width(width).height(18.0).align_child(Center, Center).child(icon(svg, 15.0, ink)),
        Rectangle::new().width(width).height(13.0).align_child(Center, Center).child(label(name, 9.0).color(text)),
    ])
    .gap(2.0)
}

fn layouts(current: &str) -> Rectangle {
    let cell = (LEFT - 3.0 * GAP) / 4.0;
    let index = LAYOUTS.iter().position(|&(id, _, _)| id == current);
    let x = crate::motion::follow(MARK, index.unwrap_or(0) as f32 * (cell + GAP), 260);

    let marker = Rectangle::new()
        .width(cell)
        .height(LAYOUT_H)
        .radius(theme::round_menus(16.0))
        // um layout que o menu não conhece não acende nenhum botão
        .fill(if index.is_some() { theme::accent() } else { Color::TRANSPARENT })
        .translate(x, 0.0);

    let buttons = LAYOUTS
        .iter()
        .map(|&(id, name, svg)| {
            let selected = id == current;
            let fill = if selected { Color::TRANSPARENT } else { theme::chip_shell(theme::surface()) };
            let (ink, text) = if selected { (theme::on_accent(), theme::on_accent()) } else { (theme::accent(), theme::text()) };

            Box::new(
                Rectangle::new()
                    .width(cell)
                    .height(LAYOUT_H)
                    .radius(theme::round_menus(16.0))
                    .fill(fill)
                    .border(if selected { 0.0 } else { theme::outline_width() }, theme::outline())
                    .cursor(Pointer)
                    .press_over(fill, move |_| umbriel::action("workspace-set-layout", format!(",\"layout\":\"{id}\"")))
                    .align_child(Center, Center)
                    .child(stacked(cell, svg, name, ink, text)),
            ) as Box<dyn Widget>
        })
        .collect();

    Rectangle::new()
        .width(LEFT)
        .height(LAYOUT_H)
        .child(Stack::new(vec![Box::new(marker), Box::new(Row::new(buttons).gap(GAP))]))
}

// o workspace em foco e, na mesma moldura, o que só existe no layout dele
fn workspace(focus: &Focus) -> Rectangle {
    let name = LAYOUTS.iter().find(|&&(id, _, _)| id == focus.layout).map_or(focus.layout.as_str(), |&(_, name, _)| name);

    let info = Column::new(children![
        line(150.0, 11.0, theme::text(), &format!("Workspace {}", focus.name)),
        line(150.0, 9.0, theme::muted(), name),
    ]);

    let small = |width: f32, content: Rectangle, action: &'static str| {
        Box::new(bubble(width, 28.0, theme::hover(), false, content, Some(Box::new(move || umbriel::action(action, String::new())))))
            as Box<dyn Widget>
    };

    let actions: Vec<Box<dyn Widget>> = match focus.layout.as_str() {
        "master" => vec![
            Box::new(Rectangle::new().width(58.0).height(28.0).align_child(Center, Center).child(label("Mestres", 10.0).color(theme::muted()))),
            small(32.0, icon(crate::fa::MINUS, 11.0, theme::accent()), "layout-master-count-decrease"),
            small(32.0, icon(crate::fa::PLUS, 11.0, theme::accent()), "layout-master-count-increase"),
        ],
        "scrolling" => {
            let text = Rectangle::new().width(130.0).height(28.0).align_child(Center, Center).child(label("Centralizar coluna", 10.0));

            vec![small(130.0, text, "column-center")]
        },
        _ => Vec::new(),
    };

    let actions = Rectangle::new()
        .width(LEFT - 24.0 - 150.0)
        .height(FRAME_H)
        .align_child(amane::End, Center)
        .child(Row::new(actions).gap(6.0).align(Center));

    Rectangle::new()
        .width(LEFT)
        .height(FRAME_H)
        .radius(theme::round_menus(14.0))
        .fill(theme::chip_shell(theme::card()))
        .border(1.5, theme::with_opacity(theme::accent(), 0.5))
        .align_child(Center, Center)
        .child(Row::new(children![info, actions]).align(Center))
}

// um texto de uma linha, cortado se não couber; vem pronto, sem passar pela tradução
fn line(width: f32, size: f32, color: Color, content: &str) -> Rectangle {
    let text = Text::new(content).size(size).weight(Weight::Light).color(color);
    let text = if matches!(text.width(), Size::Fixed(wide) if wide <= width) { text } else { text.elide() };

    Rectangle::new().width(width).height(size + 5.0).align_child(Start, Center).child(text)
}

fn window(window: Option<&Window>, layout: &str) -> Rectangle {
    let inner = LEFT - 20.0;

    let Some(window) = window else {
        return card(LEFT, WINDOW_H)
            .align_child(Center, Center)
            .child(label("Nenhuma janela em foco", 12.0).color(theme::muted()));
    };

    let name = if window.title.is_empty() { &window.app } else { &window.title };

    let cell = (inner - 3.0 * 6.0) / 4.0;
    let widths = WIDTHS
        .iter()
        .map(|&(text, fraction)| {
            let press: Box<dyn Fn()> =
                Box::new(move || umbriel::action("window-set-primary-extent", format!(",\"fraction\":{fraction}")));

            Box::new(bubble(cell, 28.0, theme::hover(), false, label(text, 11.0), Some(press))) as Box<dyn Widget>
        })
        .collect();

    let cell = (inner - 4.0 * 6.0) / 5.0;
    let toggle = |svg: &str, text: &str, on: bool, enabled: bool, action: &'static str| {
        let selected = on && enabled;

        let (ink, color) = if !enabled {
            (theme::muted(), theme::muted())
        } else if selected {
            (theme::on_accent(), theme::on_accent())
        } else {
            (theme::accent(), theme::text())
        };

        let press = enabled.then(|| Box::new(move || umbriel::action(action, String::new())) as Box<dyn Fn()>);

        Box::new(bubble(cell, 40.0, theme::hover(), selected, stacked(cell, svg, text, ink, color), press)) as Box<dyn Widget>
    };

    let toggles = vec![
        // no stacking toda janela já flutua
        toggle(crate::fa::WINDOW_RESTORE, "Flutuar", window.floating, layout != "stacking", "window-toggle-floating"),
        toggle(crate::fa::THUMBTACK, "Fixar", window.pinned, true, "window-toggle-pinned"),
        toggle(crate::fa::EXPAND, "Tela cheia", window.fullscreen, true, "window-toggle-fullscreen"),
        toggle(crate::fa::WINDOW_MAXIMIZE, "Maximizar", window.maximized, true, "window-toggle-maximize"),
        toggle(crate::fa::CROSSHAIRS, "Centralizar", false, window.floating, "window-center"),
    ];

    card(LEFT, WINDOW_H).align_child(Center, Center).child(
        Column::new(children![
            line(inner, 11.0, theme::text(), name),
            Row::new(widths).gap(6.0),
            Row::new(toggles).gap(6.0),
        ])
        .gap(9.0),
    )
}

fn left(focus: &Focus) -> Rectangle {
    Rectangle::new().width(LEFT).height(BODY).child(
        Column::new(children![layouts(&focus.layout), workspace(focus), window(focus.window.as_ref(), &focus.layout)]).gap(GAP),
    )
}

fn right(look: [Option<i64>; 3]) -> Rectangle {
    let inner = RIGHT - 20.0;

    let stepper = |name: &str, which: Look, value: Option<i64>| {
        let text = value.map_or_else(|| String::from("--"), |value| value.to_string());

        let button = |svg: &str, direction: i64| {
            let ink = if value.is_some() { theme::accent() } else { theme::muted() };
            let press = value.is_some().then(|| Box::new(move || umbriel::nudge(which, direction)) as Box<dyn Fn()>);

            bubble(30.0, 30.0, theme::hover(), false, icon(svg, 11.0, ink), press)
        };

        let controls = Row::new(children![
            button(crate::fa::MINUS, -1),
            Rectangle::new().width(34.0).height(30.0).align_child(Center, Center).child(label(&text, 13.0)),
            button(crate::fa::PLUS, 1),
        ])
        .align(Center);

        Box::new(
            Column::new(children![
                Rectangle::new().width(inner).height(13.0).align_child(Center, Center).child(label(name, 10.0).color(theme::muted())),
                Rectangle::new().width(inner).height(30.0).align_child(Center, Center).child(controls),
            ])
            .gap(2.0),
        ) as Box<dyn Widget>
    };

    let restore = Row::new(children![icon(crate::fa::ROTATE_LEFT, 12.0, theme::accent()), label("Restaurar", 11.0)])
        .gap(7.0)
        .align(Center);

    card(RIGHT, BODY).align_child(Center, Center).child(
        Column::new(vec![
            Box::new(Rectangle::new().width(inner).height(18.0).align_child(Center, Center).child(label("Aparência", 12.0)))
                as Box<dyn Widget>,
            stepper("Gap", Look::Gap, look[0]),
            stepper("Borda", Look::Border, look[1]),
            stepper("Cantos", Look::Radius, look[2]),
            Box::new(bubble(inner, 32.0, theme::hover(), false, restore, Some(Box::new(umbriel::restore_look)))),
        ])
        .gap(7.0),
    )
}
