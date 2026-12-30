// seletor de papel de parede: um carrossel que desliza para a esquerda ao avançar
use crate::hover::Press;
use amane::{Center, Color, Column, End, Padding, Parent, Pointer, Rectangle, Row, Service, Stack, Start, Widget, children};

use super::label;
use crate::settings::Settings;
use crate::state::{self, Shell};
use crate::themes;
use crate::theme;
use crate::wallpaper::{self, Wallpaper};

// o escolhido é grande; os vizinhos ficam atrás dele, menores e mais apagados (como no suzuha)
const CARD_W: f32 = 236.0;
const CARD_H: f32 = 150.0;
// o deslocamento do centro de cada posição ao centro do escolhido
const REACH: [f32; 6] = [0.0, 152.0, 258.0, 338.0, 398.0, 440.0];
// quantos cartões ficam visíveis de cada lado
const SIDE: isize = 4;
const VIEW: f32 = 880.0;

// onde fica o centro de um cartão a `distance` posições do escolhido (fracionária durante o deslize)
fn reach(distance: f32) -> f32 {
    let at = distance.abs().min((REACH.len() - 1) as f32);
    let low = at.floor() as usize;
    let high = (low + 1).min(REACH.len() - 1);

    let x = REACH[low] + (REACH[high] - REACH[low]) * (at - low as f32);

    x * distance.signum()
}

pub fn view(shell: &Shell) -> Rectangle {
    let wallpaper = Wallpaper::read();

    if wallpaper.files.is_empty() {
        let folder = wallpaper.folder.as_deref().map_or_else(
            || String::from("Nenhuma pasta escolhida"),
            |folder| format!("{} {}", crate::lang::tr("Nenhuma imagem em"), wallpaper::short(folder)),
        );

        return Rectangle::new()
            .width(Parent)
            .height(Parent)
            .align_child(Center, Center)
            .child(
                Column::new(children![
                    label(&folder, 13.0),
                    label("Escolha a pasta nos ajustes (engrenagem do painel)", 11.0)
                        .color(theme::muted()),
                ])
                .gap(6.0)
                .align(Center),
            );
    }

    let selected = shell.wall_index as isize;
    let slide = shell.wall_slide.value();

    // os mais distantes primeiro: o escolhido é desenhado por último, por cima dos vizinhos
    let mut visible: Vec<(f32, usize, &std::path::PathBuf)> = Vec::new();

    for k in -SIDE..=SIDE {
        let Some(file) = usize::try_from(selected + k).ok().and_then(|index| wallpaper.files.get(index)) else {
            continue;
        };

        visible.push((k as f32 + slide, usize::try_from(selected + k).unwrap_or(0), file));
    }

    visible.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));

    let layers: Vec<Box<dyn Widget>> = visible
        .into_iter()
        .map(|(distance, index, file)| {
            let far = distance.abs();
            let size = (1.0 - 0.17 * far).max(0.4);
            let focus = (1.0 - far).clamp(0.0, 1.0);

            let card = Rectangle::new()
                .width(CARD_W)
                .height(CARD_H)
                .radius(theme::card_radius())
                .clip()
                .border(2.0, if focus > 0.5 { theme::accent() } else { theme::border() })
                .fill(amane::Image::cover(wallpaper::shown(file)).thumbnail(wallpaper::thumb(CARD_W), wallpaper::thumb(CARD_H)));

            // a névoa sobre os que estão longe
            let veil = Rectangle::new()
                .width(CARD_W)
                .height(CARD_H)
                .radius(theme::card_radius())
                .fill(theme::with_opacity(theme::background(), (far * 0.28).clamp(0.0, 0.7)));

            let face = Rectangle::new()
                .width(CARD_W)
                .height(CARD_H)
                .child(amane::Stack::new(vec![Box::new(card) as Box<dyn Widget>, Box::new(veil)]).width(CARD_W).height(CARD_H));

            Box::new(
                Rectangle::new()
                    .width(Parent)
                    .height(Parent)
                    .align_child(Center, Center)
                    .child(
                        Rectangle::new()
                            .width(CARD_W)
                            .height(CARD_H)
                            .translate(reach(distance), 0.0)
                            .scale(size)
                            .opacity((1.0 - 0.18 * far).clamp(0.3, 1.0))
                            .cursor(Pointer)
                            .press(move |_| state::wall_click(index))
                            .child(face),
                    ),
            ) as Box<dyn Widget>
        })
        .collect();

    let viewport = Rectangle::new()
        .width(VIEW)
        .height(CARD_H + 20.0)
        .clip()
        .on_scroll(|scroll| state::wall_move(if scroll.y > 0.0 { 1 } else { -1 }))
        .child(amane::Stack::new(layers).width(VIEW).height(CARD_H + 20.0));

    let name = wallpaper.files.get(shell.wall_index).map_or_else(String::new, |file| wallpaper::name(file));

    let hint = format!(
        "{} {} {}   •   ← →  {}   ↵  {}   esc  {}",
        shell.wall_index + 1,
        crate::lang::tr("de"),
        wallpaper.files.len(),
        crate::lang::tr("escolher"),
        crate::lang::tr("aplicar"),
        crate::lang::tr("fechar")
    );

    let top = Rectangle::new().width(Parent).height(crate::metrics::WALLPAPER_HEIGHT).child(
        Stack::new(vec![
            Box::new(
                Rectangle::new().width(Parent).height(Parent).align_child(Center, Center).child(
                    Column::new(children![viewport, label(&name, 12.0), label(&hint, 10.0).color(theme::muted())])
                        .gap(4.0)
                        .align(Center),
                ),
            ) as Box<dyn Widget>,
            Box::new(tools(shell.wall_themes)),
        ])
        .width(Parent)
        .height(Parent),
    );

    let mut parts: Vec<Box<dyn Widget>> = vec![Box::new(top)];

    if shell.wall_themes {
        parts.push(Box::new(theme_list(shell)));
    }

    Rectangle::new().width(Parent).height(Parent).child(Column::new(parts))
}

// ---------- os quatro botões do canto ----------

const TOOL: f32 = 30.0;

fn tools(open: bool) -> Rectangle {
    let (scheme, mode) = {
        let settings = Settings::read();

        (settings.text("scheme").to_string(), settings.text("color_mode").to_string())
    };

    let tool = |active: bool, icon: &dyn Fn(Color) -> Rectangle, tip: fn()| {
        let base = if active { theme::accent() } else { theme::hover() };
        let color = if active { theme::on_accent() } else { theme::text() };

        Rectangle::new()
            .width(TOOL)
            .height(TOOL)
            .radius(theme::round_pill(TOOL / 2.0))
            .fill(base)
            .cursor(Pointer)
            .align_child(Center, Center)
            .child(icon(color))
            .press_over(base, move |_| tip())
    };

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .align_child(Start, End)
        .padding(Padding { top: 0.0, right: 0.0, bottom: 16.0, left: 18.0 })
        .child(
            Row::new(children![
                tool(open, &swatches_icon, state::wall_toggle_themes),
                tool(scheme == "dinamico", &picture_icon, state::wall_follow),
                tool(mode == "dark", &moon_icon, || state::wall_color_mode("dark")),
                tool(mode == "light", &sun_icon, || state::wall_color_mode("light")),
            ])
            .gap(6.0)
            .align(Center),
        )
}

fn icon(glyph: &str, color: Color) -> Rectangle {
    Rectangle::new().width(16.0).height(16.0).align_child(Center, Center).child(crate::glyph::fa(glyph, 14.0, 14.0, color))
}

fn swatches_icon(color: Color) -> Rectangle {
    icon(crate::fa::PALETTE, color)
}

// a moldura com montanhas: o papel de parede
fn picture_icon(color: Color) -> Rectangle {
    icon(crate::fa::IMAGE, color)
}

fn sun_icon(color: Color) -> Rectangle {
    icon(crate::fa::SUN, color)
}

fn moon_icon(color: Color) -> Rectangle {
    icon(crate::fa::MOON, color)
}

// ---------- a lista de temas ----------

// os esquemas que já vêm com o shell (o Dinâmico é o botão de seguir o papel de parede)
pub const BUILTIN: [(&str, &str); 5] =
    [("padrao", "Padrão"), ("catppuccin", "Catppuccin"), ("gruvbox", "Gruvbox"), ("nord", "Nord"), ("rosepine", "Rosé Pine")];

pub const THEME_ROWS: usize = 3;
const COLUMNS: usize = 3;
const ROW: f32 = 44.0;
const GAP: f32 = 8.0;
const MARGIN: f32 = 18.0;

pub fn theme_rows_total(count: usize) -> usize {
    count.div_ceil(COLUMNS)
}

// quantas linhas a lista mostra de uma vez
pub fn theme_rows(count: usize) -> usize {
    theme_rows_total(count).min(THEME_ROWS)
}

// quanto o seletor cresce para baixo com a lista aberta
pub fn themes_height(rows: usize) -> f32 {
    rows.max(1) as f32 * (ROW + GAP) + MARGIN - GAP + 4.0
}

fn theme_list(shell: &Shell) -> Rectangle {
    let current = Settings::read().text("scheme").to_string();

    let mut all: Vec<(String, String)> = BUILTIN.iter().map(|&(value, name)| (value.to_string(), name.to_string())).collect();

    all.extend(themes::load().into_iter().map(|theme| (format!("custom:{}", theme.name), theme.name)));

    let total = theme_rows_total(all.len());
    let first = shell.wall_themes_first.min(total.saturating_sub(THEME_ROWS));
    let width = (crate::metrics::WALLPAPER_WIDTH - 2.0 * MARGIN - GAP * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;

    let rows: Vec<Box<dyn Widget>> = all
        .chunks(COLUMNS)
        .skip(first)
        .take(THEME_ROWS)
        .map(|chunk| {
            let cards: Vec<Box<dyn Widget>> = chunk
                .iter()
                .map(|(value, name)| {
                    let selected = *value == current;
                    let value = value.clone();

                    let dots: Vec<Box<dyn Widget>> = theme::preview(&value)
                        .into_iter()
                        .map(|color| {
                            Box::new(
                                Rectangle::new()
                                    .width(14.0)
                                    .height(14.0)
                                    .radius(theme::round_pill(7.0))
                                    .fill(color)
                                    .border(1.0, theme::with_opacity(theme::text(), 0.35)),
                            ) as Box<dyn Widget>
                        })
                        .collect();

                    let base = theme::chip_shell(theme::surface());

                    Box::new(
                        Rectangle::new()
                            .width(width)
                            .height(ROW)
                            .radius(theme::button_radius())
                            .fill(base)
                            .border(if selected { 2.0 } else { 1.0 }, if selected { theme::accent() } else { theme::border() })
                            .cursor(Pointer)
                            .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 14.0 })
                            .align_child(Start, Center)
                            .child(
                                Row::new(children![
                                    Rectangle::new().width(width - 14.0 - 12.0 - 6.0 * 14.0 - 5.0 * 4.0 - 8.0).height(20.0).align_child(Start, Center).child(label(name, 12.0).elide()),
                                    Row::new(dots).gap(4.0).align(Center),
                                ])
                                .gap(8.0)
                                .align(Center),
                            )
                            .press_over(base, move |_| state::wall_pick_theme(value.clone())),
                    ) as Box<dyn Widget>
                })
                .collect();

            Box::new(Row::new(cards).gap(GAP)) as Box<dyn Widget>
        })
        .collect();

    Rectangle::new()
        .width(Parent)
        .height(themes_height(THEME_ROWS))
        .padding(Padding { top: 0.0, right: MARGIN, bottom: 0.0, left: MARGIN })
        .on_scroll(|scroll| state::wall_scroll_themes(if scroll.y > 0.0 { 1 } else { -1 }))
        .child(Column::new(rows).gap(GAP))
}
