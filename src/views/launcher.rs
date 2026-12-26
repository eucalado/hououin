// menu de aplicativos: busca em cima, resultados embaixo
use amane::{Center, Color, Column, End, Image, Padding, Pointer, Rectangle, Row, Scroll, Service, Stack, Start, Widget, children};

use crate::hover::Press;
use super::label;
use crate::launcher;
use crate::wallpaper::Wallpaper;
use crate::motion;
use crate::settings::Settings;
use crate::state;
use crate::theme;


pub fn view(query: &str, selected: usize) -> Rectangle {
    build(query, selected, false)
}

// a aparência completa: com a thumb do papel de parede no alto e quatro resultados
pub fn complete(query: &str, selected: usize) -> Rectangle {
    build(query, selected, true)
}

fn build(query: &str, selected: usize, complete: bool) -> Rectangle {
    let (rows_shown, icons, descriptions) = {
        let settings = Settings::read();

        (
            if complete { 4 } else { settings.number("launcher_visible").clamp(3.0, 5.0) as usize },
            settings.flag("launcher_icons"),
            settings.flag("launcher_descriptions"),
        )
    };

    // o texto digitado, com o cursor no fim; vazio mostra a dica
    let typed: Box<dyn Widget> = if query.is_empty() {
        Box::new(label("Buscar aplicativo…", 13.0).color(theme::muted()))
    } else {
        Box::new(label(query, 13.0).color(theme::text()))
    };

    let caret = Rectangle::new().width(1.5).height(16.0).fill(theme::accent());

    let field = Rectangle::new()
        .width(424.0)
        .height(36.0)
        .radius(theme::round_menus(18.0))
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .padding(Padding {
            top: 0.0,
            right: 14.0,
            bottom: 0.0,
            left: 14.0,
        })
        .align_child(Start, Center)
        .child(Row::new(if query.is_empty() {
            vec![Box::new(caret) as Box<dyn Widget>, typed]
        } else {
            vec![typed, Box::new(caret) as Box<dyn Widget>]
        })
        .gap(2.0)
        .align(Center));

    // "!comando": uma linha só, que roda o texto no shell
    if let Some(text) = launcher::shell(query) {
        let text = text.to_string();
        let shown = if text.is_empty() { crate::lang::tr("Digite um comando para executar").into_owned() } else { format!("{} {text}  ↵", crate::lang::tr("Executar:")) };
        let run = text.clone();

        let row = Rectangle::new()
            .width(424.0)
            .height(28.0)
            .radius(theme::round_menus(14.0))
            .cursor(Pointer)
            .press(move |_| state::run_shell(&run))
            .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 14.0 })
            .align_child(Start, Center)
            .child(label(&shown, 12.0).elide());

        let list = marked(vec![Box::new(row) as Box<dyn Widget>], 0, 0, MARK_COMMANDS);

        return Rectangle::new().width(424.0).height(if complete { 260.0 } else { 224.0 }).child(
            Column::new(if complete { children![thumb(), field, list] } else { children![field, list] }).gap(6.0).align(Center),
        );
    }

    // ">comando": os comandos da pílula no lugar dos aplicativos
    if launcher::command(query) {
        let found = launcher::commands(query);
        let selected = selected.min(found.len().saturating_sub(1));

        let mut rows: Vec<Box<dyn Widget>> = found
            .iter()
            
            .map(|&verb| {
                Box::new(
                    Rectangle::new()
                        .width(424.0)
                        .height(28.0)
                        .radius(theme::round_menus(14.0))
                        .cursor(Pointer)
                        .press(move |_| state::run_verb(verb))
                        .padding(Padding {
                            top: 0.0,
                            right: 14.0,
                            bottom: 0.0,
                            left: 14.0,
                        })
                        .align_child(Start, Center)
                        .child(label(&format!("{}  ↵", launcher::describe(verb)), 12.0)),
                ) as Box<dyn Widget>
            })
            .collect();

        if rows.is_empty() {
            rows.push(Box::new(label("Nenhum comando", 12.0).color(theme::muted())));
        }

        let list = marked(rows, selected, 0, MARK_COMMANDS);

        return Rectangle::new().width(424.0).height(if complete { 260.0 } else { 224.0 }).child(
            Column::new(if complete { children![thumb(), field, list] } else { children![field, list] }).gap(6.0).align(Center),
        );
    }

    let apps = launcher::search(query);
    let selected = selected.min(apps.len().saturating_sub(1));

    // a janela de resultados acompanha a seleção
    let first = selected.saturating_sub(rows_shown - 1);

    let mut rows: Vec<Box<dyn Widget>> = apps
        .iter()
        .skip(first)
        .take(rows_shown)
        .map(|app| {
            let icon = match app.icon_path() {
                Some(path) => Rectangle::new()
                    .width(20.0)
                    .height(20.0)
                    .fill(Image::contain(crate::icons::themed(path)).thumbnail(40, 40)),
                // sem ícone no tema: a inicial do nome
                None => Rectangle::new()
                    .width(20.0)
                    .height(20.0)
                    .radius(theme::round_menus(10.0))
                    .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
                    .align_child(Center, Center)
                    .child(
                        label(&app.name().chars().take(1).collect::<String>(), 10.0)
                            .color(theme::accent()),
                    ),
            };

            let name_width = if icons { 370.0 } else { 400.0 };

            let text = match app.description() {
                Some(description) if descriptions && !description.is_empty() => Row::new(children![
                    Rectangle::new().width(name_width * 0.45).height(20.0).align_child(Start, Center).child(label(app.name(), 12.0).elide()),
                    Rectangle::new()
                        .width(name_width * 0.55)
                        .height(20.0)
                        .align_child(Start, Center)
                        .child(label(description, 10.0).color(theme::muted()).elide()),
                ]),
                _ => Row::new(children![Rectangle::new()
                    .width(name_width)
                    .height(20.0)
                    .align_child(Start, Center)
                    .child(label(app.name(), 12.0).elide())]),
            };

            let app = app.clone();

            Box::new(
                Rectangle::new()
                    .width(424.0)
                    .height(28.0)
                    .radius(theme::round_menus(14.0))
                    .cursor(Pointer)
                    .press(move |_| state::launch(&app))
                    .on_scroll(scroll)
                    .padding(Padding {
                        top: 0.0,
                        right: 10.0,
                        bottom: 0.0,
                        left: 10.0,
                    })
                    .align_child(Start, Center)
                    .child(if icons { Row::new(children![icon, text]).gap(10.0).align(Center) } else { text.align(Center) }),
            ) as Box<dyn Widget>
        })
        .collect();

    if rows.is_empty() {
        rows.push(Box::new(
            label("Nenhum aplicativo", 12.0).color(theme::muted()),
        ));
    }

    let list = marked(rows, selected - first, 0, MARK_APPS);

    Rectangle::new().width(424.0).height(if complete { 260.0 } else { 224.0 }).child(
        Column::new(if complete { children![thumb(), field, chips(), list] } else { children![field, chips(), list] }).gap(6.0).align(Center),
    )
}

// o papel de parede atual numa faixa, com um véu leve por cima;
// os botões de papel de parede e de ajustes ficam sobre ele, no canto
fn thumb() -> Rectangle {
    let wallpaper = Wallpaper::read().current.clone();

    let picture = match wallpaper {
        Some(path) => Rectangle::new().width(424.0).height(58.0).fill(Image::cover(crate::wallpaper::shown(&path)).thumbnail(848, 116)),
        None => Rectangle::new().width(424.0).height(58.0).fill(theme::hover()),
    };

    // um véu leve em cima de tudo
    let veil = Rectangle::new().width(424.0).height(58.0).fill(theme::with_opacity(Color::rgb(0, 0, 0), 0.14));

    let buttons = Rectangle::new()
        .width(424.0)
        .height(58.0)
        .padding(Padding { top: 8.0, right: 10.0, bottom: 0.0, left: 0.0 })
        .align_child(End, Start)
        .child(
            Rectangle::new()
                .width(65.0)
                .height(32.0)
                .radius(theme::round_menus(12.0))
                .fill(theme::with_opacity(theme::background(), 0.7))
                .align_child(Center, Center)
                .child(
                    Row::new(children![
                        super::panel::picture().press(|_| state::open_wallpaper()),
                        super::panel::gear(false).press(|_| state::toggle_settings()),
                    ])
                    .gap(3.0)
                    .align(Center),
                ),
        );

    Rectangle::new().width(424.0).height(58.0).radius(theme::round_menus(18.0)).clip().child(Stack::new(vec![
        Box::new(picture) as Box<dyn Widget>,
        Box::new(veil),
        Box::new(buttons),
    ]))
}

const MARK_APPS: u64 = 0x1a_0001;
const MARK_COMMANDS: u64 = 0x1a_0002;
const MARK_GROUP: u64 = 0x1a_0003;

// a lista com a seleção atrás: uma peça só que desliza de uma linha para a outra
fn marked(rows: Vec<Box<dyn Widget>>, position: usize, _unused: usize, key: u64) -> Rectangle {
    let count = rows.len().max(1);

    let slide = motion::follow(key, position as f32 * 30.0, 220);

    let marker = Rectangle::new()
        .width(424.0)
        .height(28.0)
        .radius(theme::round_menus(14.0))
        .fill(theme::hover())
        .translate(0.0, slide);

    let height = count as f32 * 30.0;

    Rectangle::new().width(424.0).height(height).child(Stack::new(vec![
        Box::new(marker) as Box<dyn Widget>,
        Box::new(Column::new(rows).gap(2.0)),
    ]))
}

// ---------- categorias ----------

const CHIP: f32 = 26.0;
const CHIP_GAP: f32 = 4.0;

// só o ícone; o escolhido fica numa pílula quadrada com o acento, que desliza de um para o outro
fn chips() -> Rectangle {
    let available = launcher::groups_available();
    let current = launcher::group();
    let current = if available.contains(&current) { current } else { 0 };

    let position = available.iter().position(|&group| group == current).unwrap_or(0);
    let slide = motion::follow(MARK_GROUP, position as f32 * (CHIP + CHIP_GAP), 260);

    let marker = Rectangle::new()
        .width(CHIP)
        .height(CHIP)
        .radius(theme::round_menus(9.0))
        .fill(theme::accent())
        .translate(slide, 0.0);

    let buttons: Vec<Box<dyn Widget>> = available
        .iter()
        .map(|&group| {
            let color = if group == current { theme::on_accent() } else { theme::muted() };

            Box::new(
                Rectangle::new()
                    .width(CHIP)
                    .height(CHIP)
                    .radius(theme::round_menus(9.0))
                    .cursor(Pointer)
                    .align_child(Center, Center)
                    .child(group_icon(group, color))
                    .press(move |_| state::pick_group(group)),
            ) as Box<dyn Widget>
        })
        .collect();

    Rectangle::new().width(424.0).height(CHIP).child(Stack::new(vec![
        Box::new(marker) as Box<dyn Widget>,
        Box::new(Row::new(buttons).gap(CHIP_GAP)),
    ]))
}

fn group_icon(group: usize, color: Color) -> Rectangle {
    let icon = match group {
        0 => crate::fa::GRIP,
        1 => crate::fa::GLOBE,
        2 => crate::fa::TV,
        3 => crate::fa::MUSIC,
        4 => crate::fa::FILE_LINES,
        5 => crate::fa::CODE,
        6 => crate::fa::IMAGE,
        7 => crate::fa::GAMEPAD,
        _ => crate::fa::GEAR,
    };

    Rectangle::new().width(16.0).height(16.0).align_child(Center, Center).child(crate::glyph::fa(icon, 14.0, 14.0, color))
}

fn scroll(scroll: Scroll) {
    state::move_selection(if scroll.y > 0.0 { 1 } else { -1 });
}
