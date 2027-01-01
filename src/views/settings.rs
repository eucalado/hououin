// ajustes: barra lateral com as seções, página com rolagem e o botão de aplicar
mod controls;
mod pages;

pub use controls::{button, button_width, Style};

use amane::{
    Service, Center, Color, Column, End, Padding, Parent, Pointer, Rectangle, Row, Scroll, Stack, Start, Widget, children,
};

use crate::hover::Press;
use crate::motion;
use super::label;
use crate::settings::Settings;
use crate::state::{self, SettingsPage, Shell};
use crate::theme;
use crate::wallpaper;

use controls::Page;

pub use controls::fill;

// ---------- busca ----------

// uma linha de ajuste achada pela busca: a página onde está, o título e a explicação (já no idioma de agora)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub page: SettingsPage,
    pub page_title: String,
    pub title: String,
    pub detail: String,
}

// minúsculas e sem acento: "aparencia" acha "Aparência"
fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|letter| match letter {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

// todas as palavras da busca precisam aparecer; quem tem a palavra no título vem antes
fn filter(entries: &[Hit], query: &str) -> Vec<Hit> {
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();

    if words.is_empty() {
        return Vec::new();
    }

    let mut matches: Vec<(bool, &Hit)> = entries
        .iter()
        .filter_map(|hit| {
            let title = fold(&hit.title);
            let all = format!("{title} {} {}", fold(&hit.detail), fold(&hit.page_title));

            if !words.iter().all(|word| all.contains(word.as_str())) {
                return None;
            }

            Some((words.iter().all(|word| title.contains(word.as_str())), hit))
        })
        .collect();

    // estável: dentro de cada grupo vale a ordem das páginas
    matches.sort_by_key(|(in_title, _)| !*in_title);

    matches.into_iter().map(|(_, hit)| hit.clone()).collect()
}

// o índice de todas as linhas de todas as páginas, montado uma vez por idioma
static INDEX: std::sync::Mutex<Option<(bool, Vec<Hit>)>> = std::sync::Mutex::new(None);

fn index() -> Vec<Hit> {
    let english = crate::lang::english();

    if let Ok(cached) = INDEX.lock()
        && let Some((language, entries)) = cached.as_ref()
        && *language == english
    {
        return entries.clone();
    }

    let mut entries = Vec::new();

    for page in PAGES {
        let mut built = Page::new(CONTENT);

        pages::build(page, &mut built);

        let page_title = crate::lang::tr(describe(page).0).into_owned();

        for (title, detail) in built.entries() {
            entries.push(Hit {
                page,
                page_title: page_title.clone(),
                title: crate::lang::tr(&title).into_owned(),
                detail: crate::lang::tr(&detail).into_owned(),
            });
        }
    }

    if let Ok(mut cached) = INDEX.lock() {
        *cached = Some((english, entries.clone()));
    }

    entries
}

pub fn hits(query: &str) -> Vec<Hit> {
    filter(&index(), query)
}

// o corpo ocupa o que o painel tem: 724 × 430
pub const WIDTH: f32 = crate::metrics::SETTINGS_BODY_WIDTH;
pub const HEIGHT: f32 = crate::metrics::SETTINGS_BODY_HEIGHT;

const SIDEBAR: f32 = 176.0;
const GAP: f32 = 12.0;
const CONTENT: f32 = WIDTH - SIDEBAR - GAP;
const HEADER: f32 = 40.0;
const BAR: f32 = 36.0;
const VISIBLE: f32 = HEIGHT - HEADER - BAR - 10.0;
const BROWSER: f32 = CONTENT - 36.0;
const FOLDER_ROWS: usize = 7;

pub const PAGES: [SettingsPage; 12] = [
    SettingsPage::User,
    SettingsPage::Appearance,
    SettingsPage::Colors,
    SettingsPage::Launcher,
    SettingsPage::Wallpaper,
    SettingsPage::Pill,
    SettingsPage::Notifications,
    SettingsPage::Behavior,
    SettingsPage::Weather,
    SettingsPage::Integrations,
    SettingsPage::Widgets,
    SettingsPage::About,
];

// título, explicação e o nome da rolagem de cada página
pub fn describe(page: SettingsPage) -> (&'static str, &'static str, &'static str) {
    match page {
        SettingsPage::User => ("Usuário", "Como você aparece no painel e na tela de bloqueio", "settings-user"),
        SettingsPage::Appearance => ("Aparência", "Tamanho e transparência da pílula e dos menus", "settings-appearance"),
        SettingsPage::Colors => ("Cores", "Esquema, modo e acento; o dinâmico segue o papel de parede", "settings-colors"),
        SettingsPage::Launcher => ("Lançador", "Busca de aplicativos e comandos com >", "settings-launcher"),
        SettingsPage::Wallpaper => ("Papel de parede", "Pasta, transição e troca automática", "settings-wallpaper"),
        SettingsPage::Pill => ("Pílula", "O que aparece na pílula estendida e no relógio", "settings-pill"),
        SettingsPage::Notifications => ("Notificações", "Avisos na pílula e não perturbe", "settings-notifications"),
        SettingsPage::Behavior => ("Comportamento", "Cliques, passar o mouse e animações", "settings-behavior"),
        SettingsPage::Weather => ("Clima", "Lugar, unidade e atualização", "settings-weather"),
        SettingsPage::Integrations => ("Integrações", "Exporta as cores para outros programas", "settings-integrations"),
        SettingsPage::Widgets => ("Widgets flutuantes", "Cartões sobre o papel de parede", "settings-widgets"),
        SettingsPage::About => ("Sobre", "Versão, arquivos e redefinição", "settings-about"),
    }
}

pub fn view(shell: &Shell) -> Rectangle {
    crate::typography::enter(crate::typography::Surface::Settings);

    // o rascunho e o aplicado são lidos antes de montar: as cores são consultadas no meio da montagem
    let changed = Settings::read().changed();

    let right = match (&shell.browse, &shell.find) {
        (Some(folder), _) => browser(folder, shell.browse_first),
        (None, Some(query)) => finder(query, shell.find_selected),
        (None, None) => content(shell, changed),
    };

    Rectangle::new()
        .width(WIDTH)
        .height(HEIGHT)
        .child(Row::new(children![sidebar(shell.page, &shell.find), right]).gap(GAP))
}

const ITEM: f32 = 30.0;
const ITEM_GAP: f32 = 2.0;
const SEARCH: f32 = 28.0;

// a caixa de busca no alto da barra lateral
fn search_box(find: &Option<String>) -> Rectangle {
    let (text, color) = match find {
        Some(query) => (format!("{query}▏"), theme::text()),
        None => (crate::lang::tr("Buscar ajustes…").into_owned(), theme::muted()),
    };

    Rectangle::new()
        .width(SIDEBAR - 16.0)
        .height(SEARCH)
        .radius(theme::full_radius(SEARCH))
        .fill(theme::hover())
        .cursor(Pointer)
        .press(|_| state::find_start())
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        })
        .align_child(Start, Center)
        .child(label(&text, 11.0).color(color).elide())
}

fn sidebar(current: SettingsPage, find: &Option<String>) -> Rectangle {
    let index = PAGES.iter().position(|&page| page == current).unwrap_or(0);
    let slide = motion::follow(SLIDE_KEY, index as f32 * (ITEM + ITEM_GAP), 300);
    let finding = find.is_some();

    let items: Vec<Box<dyn Widget>> = PAGES
        .iter()
        .enumerate()
        .map(|(position, &page)| {
            // o texto vira "sobre o acento" quando o destaque está passando por ele
            let selected = !finding && (slide - position as f32 * (ITEM + ITEM_GAP)).abs() < ITEM / 2.0;
            let (title, _, _) = describe(page);

            Box::new(
                Rectangle::new()
                    .width(SIDEBAR - 16.0)
                    .height(ITEM)
                    .radius(theme::button_radius())
                    .cursor(Pointer)
                    .press(move |_| state::settings_page(page))
                    .padding(Padding {
                        top: 0.0,
                        right: 12.0,
                        bottom: 0.0,
                        left: 12.0,
                    })
                    .align_child(Start, Center)
                    .child(label(title, 12.0).color(if selected { theme::on_accent() } else { theme::text() }).elide()),
            ) as Box<dyn Widget>
        })
        .collect();

    // a seleção é uma peça só, que desliza de um item para o outro (clique, setas ou rolagem)
    let marker = Rectangle::new()
        .width(SIDEBAR - 16.0)
        .height(ITEM)
        .radius(theme::button_radius())
        .fill(if finding { Color::rgba(0, 0, 0, 0) } else { theme::accent() })
        .translate(0.0, slide + SEARCH + ITEM_GAP);

    Rectangle::new()
        .width(SIDEBAR)
        .height(HEIGHT)
        .radius(theme::card_radius())
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .padding(Padding {
            top: 8.0,
            right: 8.0,
            bottom: 8.0,
            left: 8.0,
        })
        .on_scroll(|scroll: Scroll| state::settings_step(if scroll.y > 0.0 { 1 } else { -1 }))
        .child(Stack::new(vec![
            Box::new(marker) as Box<dyn Widget>,
            Box::new(Column::new(vec![Box::new(search_box(find)) as Box<dyn Widget>, Box::new(Column::new(items).gap(ITEM_GAP))]).gap(ITEM_GAP)),
        ]))
}

const SLIDE_KEY: u64 = 0x05e7_71e5;

const RESULT: f32 = 46.0;
const RESULTS_SHOWN: usize = 7;

// os resultados da busca no lugar da página
fn finder(query: &str, selected: usize) -> Rectangle {
    let hits = hits(query);

    let heading = Rectangle::new().width(CONTENT).height(HEADER).child(Column::new(children![
        Rectangle::new().width(CONTENT).height(24.0).align_child(Start, Center).child(label("Buscar nos ajustes", 17.0)),
        Rectangle::new().width(CONTENT).height(16.0).align_child(Start, Center).child(
            label("↑ ↓ escolhem • Enter abre a página • Esc sai da busca", 10.0).color(theme::muted()).elide()
        ),
    ]));

    let first = selected.saturating_sub(RESULTS_SHOWN - 1);

    let mut rows: Vec<Box<dyn Widget>> = hits
        .iter()
        .enumerate()
        .skip(first)
        .take(RESULTS_SHOWN)
        .map(|(position, hit)| Box::new(result_row(hit, position == selected)) as Box<dyn Widget>)
        .collect();

    if rows.is_empty() {
        let message = if query.trim().is_empty() { "Digite para buscar" } else { "Nada encontrado" };

        rows.push(Box::new(
            Rectangle::new().width(CONTENT).height(60.0).align_child(Center, Center).child(label(message, 12.0).color(theme::muted())),
        ));
    } else if hits.len() > first + RESULTS_SHOWN {
        rows.push(Box::new(
            Rectangle::new().width(CONTENT).height(20.0).align_child(Center, Center).child(
                label(&format!("+{} {}", hits.len() - first - RESULTS_SHOWN, crate::lang::tr("resultados; refine a busca")), 10.0).color(theme::muted()),
            ),
        ));
    }

    Rectangle::new()
        .width(CONTENT)
        .height(HEIGHT)
        .child(Column::new(vec![Box::new(heading) as Box<dyn Widget>, Box::new(Column::new(rows).gap(2.0))]))
}

fn result_row(hit: &Hit, selected: bool) -> Rectangle {
    let page = hit.page;
    let width = CONTENT - 24.0;
    let fill = if selected { theme::hover() } else { theme::chip_shell(theme::surface()) };

    Rectangle::new()
        .width(CONTENT)
        .height(RESULT)
        .radius(theme::button_radius())
        .fill(fill)
        .border(theme::outline_width(), theme::outline())
        .cursor(Pointer)
        .press_over(theme::hover(), move |_| state::settings_page(page))
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        })
        .align_child(Start, Center)
        .child(Column::new(children![
            Rectangle::new().width(width).height(20.0).align_child(Start, Center).child(label(&hit.title, 13.0).elide()),
            Rectangle::new()
                .width(width)
                .height(16.0)
                .align_child(Start, Center)
                .child(label(&format!("{} › {}", hit.page_title, hit.detail), 10.0).color(theme::muted()).elide()),
        ]))
}

fn content(shell: &Shell, changed: bool) -> Rectangle {
    let (title, detail, id) = describe(shell.page);

    let heading = Rectangle::new().width(CONTENT).height(HEADER).child(Column::new(children![
        Rectangle::new().width(CONTENT).height(24.0).align_child(Start, Center).child(label(title, 17.0)),
        Rectangle::new()
            .width(CONTENT)
            .height(16.0)
            .align_child(Start, Center)
            .child(label(detail, 10.0).color(theme::muted()).elide()),
    ]));

    let mut page = Page::new(CONTENT);

    page.collapsed(&shell.collapsed);

    pages::build(shell.page, &mut page);

    let scroll = page.finish(id, VISIBLE);

    let shown: Box<dyn Widget> = if shell.confirm_reset {
        Box::new(Stack::new(vec![Box::new(scroll), Box::new(reset_dialog())]).width(CONTENT).height(VISIBLE))
    } else {
        Box::new(scroll)
    };

    Rectangle::new().width(CONTENT).height(HEIGHT).child(
        Column::new(vec![
            Box::new(heading) as Box<dyn Widget>,
            shown,
            Box::new(Rectangle::new().width(CONTENT).height(10.0)),
            Box::new(bar(changed)),
        ]),
    )
}

// embaixo: o estado do rascunho e os botões
fn bar(changed: bool) -> Rectangle {
    let status = if changed { "Há alterações para aplicar" } else { "Tudo aplicado" };

    let apply = Rectangle::new()
        .width(controls::button_width(&crate::lang::tr("Aplicar")))
        .height(30.0)
        .radius(theme::full_radius(30.0))
        .fill(if changed { theme::accent() } else { theme::hover() })
        .cursor(Pointer)
        .press_over(if changed { theme::accent() } else { theme::hover() }, |_| state::settings_apply())
        .align_child(Center, Center)
        .child(label("Aplicar", 12.0).color(if changed { theme::on_accent() } else { theme::muted() }));

    let discard = controls::button("Descartar", Style::Plain, state::settings_discard);

    Rectangle::new().width(CONTENT).height(BAR).child(
        Row::new(children![
            Rectangle::new()
                .width(260.0)
                .height(30.0)
                .align_child(Start, Center)
                .child(label(status, 11.0).color(if changed { theme::accent() } else { theme::muted() })),
            Rectangle::new().width(Parent).height(1.0),
            discard,
            apply,
        ])
        .gap(8.0)
        .align(Center),
    )
}

// a confirmação para redefinir tudo, sobre a página
fn reset_dialog() -> Rectangle {
    let card = Rectangle::new()
        .width(330.0)
        .height(126.0)
        .radius(theme::card_radius())
        .fill(theme::chip_shell(theme::card())).border(theme::outline_width(), theme::outline())
        .border(1.0, theme::border())
        .on_click(|_| {})
        .padding(Padding {
            top: 16.0,
            right: 18.0,
            bottom: 16.0,
            left: 18.0,
        })
        .child(Column::new(children![
            Rectangle::new().width(294.0).height(22.0).align_child(Start, Center).child(label("Redefinir todos os ajustes?", 14.0)),
            Rectangle::new()
                .width(294.0)
                .height(32.0)
                .align_child(Start, Start)
                .child(label("Tudo volta ao padrão e é aplicado na hora.", 11.0).color(theme::muted())),
            Rectangle::new().width(294.0).height(36.0).align_child(End, Center).child(
                Row::new(children![
                    controls::button("Cancelar", Style::Plain, state::cancel_reset),
                    controls::button("Redefinir", Style::Danger, state::reset_settings),
                ])
                .gap(8.0),
            ),
        ]));

    Rectangle::new()
        .width(CONTENT)
        .height(VISIBLE)
        .radius(theme::card_radius())
        .fill(Color::rgba(0, 0, 0, 150))
        .on_click(|_| {})
        .align_child(Center, Center)
        .child(card)
}

// o navegador de pastas: desce por clique, sobe pelo "..", e "usar esta" escolhe
fn browser(folder: &std::path::Path, first: usize) -> Rectangle {
    let subfolders = wallpaper::subfolders(folder);
    let images = wallpaper::scan(folder).len();

    // a primeira linha é sempre o ".." (quando dá para subir)
    let mut entries: Vec<Box<dyn Widget>> = Vec::new();

    if folder.parent().is_some() {
        entries.push(Box::new(entry("..", "subir", state::browse_up)));
    }

    for path in &subfolders {
        let target = path.clone();
        let name = wallpaper::name_of(path);

        entries.push(Box::new(entry(&name, "", move || state::browse_to(target.clone()))));
    }

    let total = entries.len();

    let mut rows: Vec<Box<dyn Widget>> = entries.into_iter().skip(first).take(FOLDER_ROWS).collect();

    if total == 0 {
        rows.push(Box::new(
            Rectangle::new()
                .width(BROWSER)
                .height(30.0)
                .align_child(Center, Center)
                .child(label("sem subpastas", 11.0).color(theme::muted())),
        ));
    }

    let list = Rectangle::new()
        .width(BROWSER)
        .height(FOLDER_ROWS as f32 * 32.0)
        .on_scroll(|scroll: Scroll| state::browse_scroll(if scroll.y > 0.0 { 1 } else { -1 }))
        .child(Column::new(rows).gap(2.0));

    let use_it = Rectangle::new()
        .width(236.0)
        .height(32.0)
        .radius(theme::full_radius(32.0))
        .fill(theme::accent())
        .cursor(Pointer)
        .press_over(theme::accent(), |_| state::browse_use())
        .align_child(Center, Center)
        .child(label(&format!("{} • {images} {}", crate::lang::tr("Usar esta pasta"), crate::lang::tr("imagens")), 12.0).color(theme::surface()));

    let cancel = Rectangle::new()
        .width(80.0)
        .height(32.0)
        .radius(theme::full_radius(32.0))
        .fill(theme::hover())
        .cursor(Pointer)
        .press_over(theme::hover(), |_| state::browse_cancel())
        .align_child(Center, Center)
        .child(label("cancelar", 12.0));

    panel(
        Column::new(children![
            title("Pasta dos papéis de parede"),
            Rectangle::new()
                .width(BROWSER)
                .height(18.0)
                .align_child(Start, Center)
                .child(label(&wallpaper::short(folder), 11.0).color(theme::muted()).elide()),
            list,
            Row::new(children![use_it, cancel]).gap(10.0).align(Center),
        ])
        .gap(6.0),
    )
}

fn entry(name: &str, hint: &str, action: impl Fn() + 'static) -> Rectangle {
    let text = if hint.is_empty() {
        format!("▸  {name}")
    } else {
        format!("↑  {name}  ({hint})")
    };

    Rectangle::new()
        .width(BROWSER)
        .height(30.0)
        .radius(theme::button_radius())
        .fill(theme::hover())
        .cursor(Pointer)
        .press_over(theme::hover(), move |_| action())
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        })
        .align_child(Start, Center)
        .child(label(&text, 12.0).elide())
}

fn panel(content: impl Widget + 'static) -> Rectangle {
    Rectangle::new()
        .width(CONTENT)
        .height(HEIGHT)
        .radius(theme::card_radius())
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .padding(Padding {
            top: 12.0,
            right: 18.0,
            bottom: 12.0,
            left: 18.0,
        })
        .child(content)
}

fn title(text: &str) -> Rectangle {
    Rectangle::new()
        .width(BROWSER)
        .height(24.0)
        .align_child(Start, Center)
        .child(label(text, 15.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(page: SettingsPage, title: &str, detail: &str) -> Hit {
        Hit { page, page_title: String::from("Página"), title: title.to_string(), detail: detail.to_string() }
    }

    #[test]
    fn search_ignores_case_and_accents_and_needs_every_word() {
        let entries = vec![
            hit(SettingsPage::Appearance, "Opacidade do fundo", "Transparência da pílula"),
            hit(SettingsPage::Pill, "Relógio de 24 horas", "Mostra a hora"),
            hit(SettingsPage::Behavior, "Animações", "Velocidade das animações e transparência"),
        ];

        assert_eq!(filter(&entries, "OPACIDADE").len(), 1);
        assert_eq!(filter(&entries, "animacoes").len(), 1);
        assert_eq!(filter(&entries, "transparencia").len(), 2);
        assert_eq!(filter(&entries, "transparencia pilula").len(), 1);
        assert!(filter(&entries, "").is_empty());
        assert!(filter(&entries, "   ").is_empty());
        assert!(filter(&entries, "xyz").is_empty());
    }

    #[test]
    fn a_word_in_the_title_comes_before_one_only_in_the_details() {
        let entries = vec![
            hit(SettingsPage::Behavior, "Animações", "Velocidade e transparência"),
            hit(SettingsPage::Appearance, "Transparência", "Do fundo"),
        ];

        let found = filter(&entries, "transparencia");

        assert_eq!(found[0].title, "Transparência");
        assert_eq!(found[1].title, "Animações");
    }
}
