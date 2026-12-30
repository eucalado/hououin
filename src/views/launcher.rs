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

    let field = search_field(query, 424.0);

    // "!comando": uma linha só, que roda o texto no shell
    if let Some(text) = launcher::shell(query) {
        let text = text.to_string();
        let shown = if text.is_empty() { crate::lang::tr("Digite um comando para executar").into_owned() } else { format!("{} {text}  ↵", crate::lang::tr("Executar:")) };
        let run = text.clone();

        let row = Rectangle::new()
            .width(424.0)
            .height(28.0)
            .radius(theme::full_radius(28.0))
            .cursor(Pointer)
            .press(move |_| state::run_shell(&run))
            .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 14.0 })
            .align_child(Start, Center)
            .child(label(&shown, 12.0).elide());

        let list = marked(vec![Box::new(row) as Box<dyn Widget>], 0, 0, MARK_COMMANDS);

        return Rectangle::new().width(424.0).height(body_height(complete)).child(
            Column::new(if complete { children![thumb(THUMB_LIST), field, list] } else { children![field, list] }).gap(6.0).align(Center),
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
                        .radius(theme::full_radius(28.0))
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

        return Rectangle::new().width(424.0).height(body_height(complete)).child(
            Column::new(if complete { children![thumb(THUMB_LIST), field, list] } else { children![field, list] }).gap(6.0).align(Center),
        );
    }

    let apps = launcher::search(query);
    let selected = selected.min(apps.len().saturating_sub(1));

    if launcher::grid() {
        return grid_view(query, &apps, selected, complete);
    }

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
                    .radius(theme::full_radius(20.0))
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
                    .radius(theme::full_radius(28.0))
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

    Rectangle::new().width(424.0).height(body_height(complete)).child(
        Column::new(if complete { children![thumb(THUMB_LIST), field, chips(), list] } else { children![field, chips(), list] }).gap(6.0).align(Center),
    )
}

// a altura da faixa do papel de parede na lista: o que sobra do corpo depois da busca, das categorias
// e de quatro linhas, para o menu ter a mesma altura dos outros (4 espaços de 6, busca 36, categorias 26, 4 x 30)
const THUMB_LIST: f32 = super::panel::COMPLETE_BODY_HEIGHT - 200.0;
const THUMB_GRID: f32 = 58.0;

fn body_height(complete: bool) -> f32 {
    if complete { super::panel::COMPLETE_BODY_HEIGHT } else { 224.0 }
}

// o papel de parede atual numa faixa, com um véu leve por cima, mostrando o alto da imagem (o rosto,
// num retrato); os botões de papel de parede e de ajustes ficam sobre ele, no canto
fn thumb(height: f32) -> Rectangle {
    let wallpaper = Wallpaper::read().current.clone();

    let picture = match wallpaper {
        Some(path) => {
            let file = crate::wallpaper::shown(&path);

            // a imagem inteira na largura da faixa, encostada em cima; o que passa da altura é cortado embaixo.
            // sem saber a proporção, supõe 16:9
            let (width, tall) = crate::wallpaper::size(&file).map_or((16.0, 9.0), |(width, tall)| (width as f32, tall as f32));
            let full = (424.0 * tall / width).round().max(height);

            let image = Rectangle::new().width(424.0).height(full).fill(Image::cover(file).thumbnail(crate::wallpaper::thumb(424.0), crate::wallpaper::thumb(full)));

            Rectangle::new().width(424.0).height(height).clip().align_child(Start, Start).child(image)
        }
        None => Rectangle::new().width(424.0).height(height).fill(theme::hover()),
    };

    // um véu leve em cima de tudo
    let veil = Rectangle::new().width(424.0).height(height).fill(theme::with_opacity(Color::rgb(0, 0, 0), 0.14));

    let buttons = Rectangle::new()
        .width(424.0)
        .height(height)
        .padding(Padding { top: 8.0, right: 10.0, bottom: 0.0, left: 0.0 })
        .align_child(End, Start)
        .child(
            Rectangle::new()
                .width(65.0)
                .height(32.0)
                .radius(theme::button_radius())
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

    Rectangle::new().width(424.0).height(height).radius(theme::card_radius()).clip().child(Stack::new(vec![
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
        .radius(theme::full_radius(28.0))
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
        .radius(theme::full_radius(CHIP))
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
                    .radius(theme::full_radius(CHIP))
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
    sized_group_icon(group, color, 14.0)
}

fn sized_group_icon(group: usize, color: Color, size: f32) -> Rectangle {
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

    Rectangle::new().width(16.0).height(16.0).align_child(Center, Center).child(crate::glyph::fa(icon, size, size, color))
}

fn scroll(scroll: Scroll) {
    state::move_selection(if scroll.y > 0.0 { 1 } else { -1 });
}

// o campo de busca: o texto com o cursor no fim, ou a dica quando vazio
fn search_field(query: &str, width: f32) -> Rectangle {
    // o texto digitado, com o cursor no fim; vazio mostra a dica
    let typed: Box<dyn Widget> = if query.is_empty() {
        Box::new(label("Buscar aplicativo…", 13.0).color(theme::muted()))
    } else {
        Box::new(label(query, 13.0).color(theme::text()))
    };

    let caret = Rectangle::new().width(1.5).height(16.0).fill(theme::accent());

    Rectangle::new()
        .width(width)
        .height(36.0)
        .radius(theme::full_radius(36.0))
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
        .align(Center))
}

// ---------- grade ----------

const GRID_PAD: f32 = 8.0;
const SIDE: f32 = 22.0;
const SIDE_GAP: f32 = 2.0;
const MARK_SIDE: u64 = 0x1a_0004;

// as categorias numa coluna estreita, à esquerda; a escolhida tem o quadrado com o acento, que desliza
fn side_chips() -> Rectangle {
    let available = launcher::groups_available();
    let current = launcher::group();
    let current = if available.contains(&current) { current } else { 0 };

    let position = available.iter().position(|&group| group == current).unwrap_or(0);
    let slide = motion::follow(MARK_SIDE, position as f32 * (SIDE + SIDE_GAP), 260);

    let marker = Rectangle::new()
        .width(SIDE)
        .height(SIDE)
        .radius(theme::button_radius())
        .fill(theme::accent())
        .translate(0.0, slide);

    let buttons: Vec<Box<dyn Widget>> = available
        .iter()
        .map(|&group| {
            let color = if group == current { theme::on_accent() } else { theme::muted() };

            Box::new(
                Rectangle::new()
                    .width(SIDE)
                    .height(SIDE)
                    .radius(theme::button_radius())
                    .cursor(Pointer)
                    .align_child(Center, Center)
                    .child(sized_group_icon(group, color, 12.0))
                    .press(move |_| state::pick_group(group)),
            ) as Box<dyn Widget>
        })
        .collect();

    let height = available.len() as f32 * SIDE + available.len().saturating_sub(1) as f32 * SIDE_GAP;

    Rectangle::new().width(SIDE).height(height).child(Stack::new(vec![
        Box::new(marker) as Box<dyn Widget>,
        Box::new(Column::new(buttons).gap(SIDE_GAP)),
    ]))
}

// o menu em grade: os ícones com o nome embaixo, seis por linha; a roda anda uma linha por vez e a seta
// para baixo desce pela coluna
fn grid_view(query: &str, apps: &[amane::DesktopApp], selected: usize, complete: bool) -> Rectangle {
    if !complete {
        // compacto: busca, categorias em linha e a grade no resto da altura
        let card = grid_card(apps, selected, 424.0, 224.0 - 36.0 - CHIP - 12.0);

        return Rectangle::new().width(424.0).height(224.0).child(Column::new(children![search_field(query, 424.0), chips(), card]).gap(6.0).align(Center));
    }

    // completo: a faixa do papel de parede, e embaixo as categorias de um lado e a busca com a grade do outro
    let right = 424.0 - SIDE - 8.0;
    let card_height = super::panel::COMPLETE_BODY_HEIGHT - THUMB_GRID - 36.0 - 12.0;

    let right_column = Column::new(children![search_field(query, right), grid_card(apps, selected, right, card_height)]).gap(6.0);

    Rectangle::new().width(424.0).height(super::panel::COMPLETE_BODY_HEIGHT).child(
        Column::new(children![thumb(THUMB_GRID), Row::new(children![side_chips(), right_column]).gap(8.0)]).gap(6.0),
    )
}

// o cartão da grade: as linhas que cabem, a partir da que a seleção pede, e um traço de rolagem na borda
fn grid_card(apps: &[amane::DesktopApp], selected: usize, width: f32, height: f32) -> Rectangle {
    const ROWS: usize = 3;

    let columns = launcher::GRID_COLUMNS;
    let cell_width = ((width - 2.0 * GRID_PAD) / columns as f32).floor();
    let cell_height = ((height - 2.0 * GRID_PAD) / ROWS as f32).floor();
    let icon_size = (cell_width.min(cell_height) - 16.0).clamp(20.0, 34.0);

    let card = Rectangle::new()
        .width(width)
        .height(height)
        .radius(theme::card_radius())
        .fill(theme::chip_shell(theme::surface()))
        .border(theme::outline_width(), theme::outline());

    if apps.is_empty() {
        return card.align_child(Center, Center).child(label("Nenhum aplicativo", 12.0).color(theme::muted()));
    }

    let first = launcher::first_row(selected, ROWS);
    let total_rows = apps.len().div_ceil(columns);

    let rows: Vec<Box<dyn Widget>> = apps
        .chunks(columns)
        .skip(first)
        .take(ROWS)
        .enumerate()
        .map(|(row, chunk)| {
            let cells: Vec<Box<dyn Widget>> = chunk
                .iter()
                .enumerate()
                .map(|(column, app)| {
                    let index = (first + row) * columns + column;
                    let launched = app.clone();

                    // o nome, pequeno, embaixo do ícone: cabe na sobra da célula sem mexer no ícone
                    let name = Rectangle::new()
                        .width(cell_width - 4.0)
                        .height(12.0)
                        .align_child(Center, Center)
                        .child(label(&short_name(app.name(), cell_width), 10.0).color(theme::text()));

                    let cell = Rectangle::new()
                        .width(cell_width)
                        .height(cell_height)
                        .radius(theme::button_radius())
                        .cursor(Pointer)
                        .align_child(Center, Center)
                        .child(Column::new(children![app_icon(app, icon_size), name]).gap(2.0).align(Center))
                        .press(move |_| state::launch(&launched))
                        .on_scroll(scroll_grid);

                    Box::new(if index == selected { cell.fill(theme::hover()) } else { cell }) as Box<dyn Widget>
                })
                .collect();

            Box::new(Row::new(cells)) as Box<dyn Widget>
        })
        .collect();

    let content = Rectangle::new()
        .width(width)
        .height(height)
        .padding(Padding { top: GRID_PAD, right: GRID_PAD, bottom: GRID_PAD, left: GRID_PAD })
        .child(Column::new(rows));

    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(content)];

    // o traço de rolagem, só quando há mais linhas do que cabem
    if total_rows > ROWS {
        let track = height - 2.0 * GRID_PAD;
        let thumb_height = (track * ROWS as f32 / total_rows as f32).max(14.0);
        let offset = (track - thumb_height) * first as f32 / (total_rows - ROWS) as f32;

        layers.push(Box::new(
            Rectangle::new()
                .width(width)
                .height(height)
                .padding(Padding { top: GRID_PAD, right: 3.0, bottom: 0.0, left: 0.0 })
                .align_child(End, Start)
                .child(Rectangle::new().width(3.0).height(thumb_height).radius(1.5).fill(theme::with_opacity(theme::muted(), 0.5)).translate(0.0, offset)),
        ));
    }

    card.clip().child(Stack::new(layers))
}

// o nome cortado com reticências para caber sob o ícone (cerca de 5,8 pontos por letra a 10 de fonte);
// cortado aqui, e não pelo `elide`, para o texto ficar centrado
fn short_name(name: &str, width: f32) -> String {
    let fits = ((width - 4.0) / 5.8) as usize;

    if name.chars().count() <= fits {
        return name.to_string();
    }

    let kept: String = name.chars().take(fits.saturating_sub(1)).collect();

    format!("{}…", kept.trim_end_matches(|letter: char| !letter.is_alphanumeric()))
}

// o ícone do aplicativo, ou a inicial do nome quando o tema não tem um
fn app_icon(app: &amane::DesktopApp, size: f32) -> Rectangle {
    match app.icon_path() {
        Some(path) => Rectangle::new()
            .width(size)
            .height(size)
            .fill(Image::contain(crate::icons::themed(path)).thumbnail(size as u32 * 2, size as u32 * 2)),
        None => Rectangle::new()
            .width(size)
            .height(size)
            .radius(theme::full_radius(size))
            .fill(theme::chip_shell(theme::surface()))
            .border(theme::outline_width(), theme::outline())
            .align_child(Center, Center)
            .child(label(&app.name().chars().take(1).collect::<String>(), size * 0.45).color(theme::accent())),
    }
}

fn scroll_grid(scroll: Scroll) {
    let step = launcher::GRID_COLUMNS as isize;

    state::move_selection(if scroll.y > 0.0 { step } else { -step });
}

#[cfg(test)]
mod tests {
    use super::short_name;

    #[test]
    fn long_names_are_cut_with_an_ellipsis() {
        assert_eq!(short_name("Files", 63.0), "Files");
        assert_eq!(short_name("LibreOffice Writer", 63.0), "LibreOffi…");
        assert_eq!(short_name("Spotify (Launcher)", 63.0), "Spotify…");
    }
}
