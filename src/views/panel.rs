// painel: relógio, abas e o conteúdo da aba
use amane::{Center, Column, Padding, Parent, Pointer, Rectangle, Row, Stack, Start, Widget, children};

use crate::hover::Press;
use crate::motion;
use super::{calendar, control, label, launcher, notifications, overview, player, settings, umbriel};
use crate::state::{self, Shell, Tab};
use crate::theme;

const TABS: [(Tab, &str); 4] = [
    (Tab::Apps, "launcher"),
    (Tab::Music, "media"),
    (Tab::Calendar, "calendar"),
    (Tab::Sound, "control"),
];

const BODY_WIDTH: f32 = 424.0;
const BODY_HEIGHT: f32 = 224.0;
// a aparência completa tem o corpo mais alto: o menu continua mais largo que alto
pub const COMPLETE_BODY_HEIGHT: f32 = 260.0;
const COMPLETE_HEADER: f32 = 40.0;
const TAB_MARK: u64 = 0x7a_0001;

// a aparência dos menus: completa (padrão) ou compacta
pub fn complete() -> bool {
    use amane::Service;

    crate::settings::Settings::read().text("menu_style") != "compact"
}
const TAB_WIDTH: f32 = 73.0;

fn content(tab: Tab, shell: &Shell) -> Rectangle {
    match tab {
        Tab::Apps => launcher::view(&shell.query, shell.selected),
        Tab::Overview => overview::view(shell),
        Tab::Umbriel => umbriel::view(),
        Tab::Music => player::view(),
        Tab::Calendar => calendar::view(shell),
        Tab::Sound => control::view(shell),
        Tab::Notifications => notifications::view(shell),
    }
}

// os dois conteúdos lado a lado, deslocados e recortados na área do corpo
fn slide(old: Rectangle, new: Rectangle, progress: f32, height: f32) -> Rectangle {
    let old = Rectangle::new()
        .width(BODY_WIDTH)
        .height(height)
        .translate(-progress * BODY_WIDTH, 0.0)
        .opacity(1.0 - progress)
        .align_child(Center, Start)
        .child(old);

    let new = Rectangle::new()
        .width(BODY_WIDTH)
        .height(height)
        .translate((1.0 - progress) * BODY_WIDTH, 0.0)
        .opacity(progress)
        .align_child(Center, Start)
        .child(new);

    Rectangle::new()
        .width(BODY_WIDTH)
        .height(height)
        .clip()
        .child(Stack::new(vec![Box::new(old), Box::new(new)]))
}

pub fn view(shell: &Shell) -> Rectangle {
    let current = shell.tab;

    // a overview é um painel à parte: sem cabeçalho de abas
    if current == Tab::Overview && !shell.settings {
        return overview::view(shell);
    }
    if current == Tab::Umbriel && !shell.settings {
        return umbriel::view();
    }

    let inner = shell.target_width() - 36.0;

    if complete() && !shell.settings {
        return complete_view(shell);
    }

    // no alto: as abas à esquerda como texto (a atual em destaque) e, à direita, papéis de parede e ajustes
    let tabs: Vec<Box<dyn Widget>> = TABS
        .iter()
        .map(|&(tab, name)| {
            Box::new(
                tab_button(name, tab == current && !shell.settings)
                    // só o clique, as setas e a rolagem trocam de aba; passar o mouse não
                    .press(move |_| state::open(tab)),
            ) as Box<dyn Widget>
        })
        .collect();

    let side = Row::new(children![
        picture().on_hover(state::hover_wallpaper),
        gear(shell.settings).press(|_| state::toggle_settings()),
    ])
    .gap(3.0)
    .align(Center);

    let tabs_width = TABS.len() as f32 * TAB_WIDTH;
    let side_width = 59.0;

    let header = Row::new(if shell.settings {
        vec![
            Box::new(Rectangle::new().width((inner - side_width).max(0.0)).height(28.0)) as Box<dyn Widget>,
            Box::new(side),
        ]
    } else {
        vec![
            Box::new(Row::new(tabs).align(Center)) as Box<dyn Widget>,
            Box::new(Rectangle::new().width((inner - tabs_width - side_width).max(0.0)).height(1.0)),
            Box::new(side),
        ]
    })
    .align(Center);

    // rolar sobre a faixa das abas passa de aba em aba
    let header = Rectangle::new()
        .width(inner)
        .height(28.0)
        .on_scroll(|scroll: amane::Scroll| state::step_tab(if scroll.y > 0.0 { 1 } else { -1 }))
        .align_child(Start, Center)
        .child(header);

    // com a troca em andamento, o conteúdo antigo sai e o novo entra pela direita
    let progress = shell.slide.value();

    let sliding = progress < 1.0 && shell.previous != current;

    // enquanto o painel muda de tamanho os ajustes esperam: redesenhar tudo a cada quadro travava
    let settled = (shell.width.value() - shell.target_width()).abs() < 2.0
        && (shell.height.value() - shell.target_height()).abs() < 2.0;

    let body = if shell.settings && !settled {
        Rectangle::new().width(settings::WIDTH).height(settings::HEIGHT)
    } else if shell.settings {
        settings::view(shell)
    } else if sliding {
        slide(content(shell.previous, shell), content(current, shell), progress, BODY_HEIGHT)
    } else {
        content(current, shell)
    };

    let rows: Vec<Box<dyn Widget>> = vec![Box::new(header), Box::new(body)];

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .padding(Padding {
            top: if shell.settings { 16.0 } else { 18.0 },
            right: 18.0,
            bottom: 14.0,
            left: 18.0,
        })
        .child(Column::new(rows).gap(8.0).align(Center))
}

// uma aba: só texto; a atual na cor do texto do tema (contrasta em claro e escuro), as outras no acento
fn tab_button(text: &str, selected: bool) -> Rectangle {
    let color = if selected { theme::text() } else { theme::accent() };

    Rectangle::new()
        .width(TAB_WIDTH)
        .height(28.0)
        .radius(theme::round_menus(14.0))
        .cursor(Pointer)
        .align_child(Center, Center)
        .child(label(text, 13.0).color(color))
}

// o ícone de imagens, no acento; abre o seletor de papel de parede
pub(super) fn picture() -> Rectangle {
    corner_icon(crate::fa::IMAGE, theme::accent(), true)
}

// a engrenagem, no acento; branca com os ajustes abertos
pub(super) fn gear(selected: bool) -> Rectangle {
    corner_icon(crate::fa::GEAR, if selected { theme::text() } else { theme::accent() }, false)
}

// o botão de 28 pontos com um ícone de 17 no meio
fn corner_icon(icon: &str, color: amane::Color, round: bool) -> Rectangle {
    let button = Rectangle::new().width(28.0).height(28.0);

    let button = if round { button.radius(theme::round_menus(14.0)) } else { button };

    button.cursor(Pointer).align_child(Center, Center).child(crate::glyph::fa(icon, 17.0, 17.0, color))
}

// ---------- aparência completa ----------

// o conteúdo de uma aba na aparência completa
fn complete_content(tab: Tab, shell: &Shell) -> Rectangle {
    let body = match tab {
        Tab::Apps => launcher::complete(&shell.query, shell.selected),
        Tab::Music => player::complete(),
        Tab::Calendar => calendar::view(shell),
        Tab::Sound | Tab::Notifications => control::complete(shell),
        Tab::Overview => overview::view(shell),
        Tab::Umbriel => umbriel::view(),
    };

    // o que tem a altura do compacto fica no meio do corpo mais alto
    Rectangle::new().width(BODY_WIDTH).height(COMPLETE_BODY_HEIGHT).align_child(Center, Center).child(body)
}

fn complete_view(shell: &Shell) -> Rectangle {
    let current = shell.tab;
    let inner = BODY_WIDTH;
    let cell = inner / TABS.len() as f32;

    let index = TABS.iter().position(|&(tab, _)| tab == current || (current == Tab::Notifications && tab == Tab::Sound)).unwrap_or(0);

    // a seleção é uma peça só, que desliza de uma aba para a outra
    let slide_x = motion::follow(TAB_MARK, index as f32 * cell, 260);

    let marker = Rectangle::new()
        .width(cell - 18.0)
        .height(COMPLETE_HEADER - 4.0)
        .radius(theme::round_menus(14.0))
        .fill(theme::hover())
        .translate(slide_x + 9.0, 2.0);

    let buttons: Vec<Box<dyn Widget>> = TABS
        .iter()
        .enumerate()
        .map(|(position, &(tab, _))| {
            let selected = position == index;
            let color = if selected { theme::text() } else { theme::accent() };

            // o destaque do mouse tem o tamanho do marcador da aba em foco; a célula inteira continua clicável
            let pill = Rectangle::new()
                .width(cell - 18.0)
                .height(COMPLETE_HEADER - 4.0)
                .radius(theme::round_menus(14.0))
                .cursor(Pointer)
                .align_child(Center, Center)
                .child(tab_icon(tab, color))
                .press(move |_| state::open(tab));

            Box::new(
                Rectangle::new()
                    .width(cell)
                    .height(COMPLETE_HEADER)
                    .cursor(Pointer)
                    .align_child(Center, Center)
                    .on_click(move |_| state::open(tab))
                    .child(pill),
            ) as Box<dyn Widget>
        })
        .collect();

    // linhas finas entre as abas, na cor do acento do tema
    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(marker), Box::new(Row::new(buttons))];

    for division in 1..TABS.len() {
        layers.push(Box::new(
            Rectangle::new()
                .width(1.0)
                .height(COMPLETE_HEADER - 6.0)
                .fill(theme::with_opacity(theme::accent(), 0.55))
                .translate(division as f32 * cell - 0.5, 3.0),
        ));
    }

    // rolar sobre a faixa das abas passa de aba em aba
    let header = Rectangle::new()
        .width(inner)
        .height(COMPLETE_HEADER)
        .on_scroll(|scroll: amane::Scroll| state::step_tab(if scroll.y > 0.0 { 1 } else { -1 }))
        .child(Stack::new(layers));

    let progress = shell.slide.value();
    let sliding = progress < 1.0 && shell.previous != current;

    let body = if sliding {
        slide(complete_content(shell.previous, shell), complete_content(current, shell), progress, COMPLETE_BODY_HEIGHT)
    } else {
        complete_content(current, shell)
    };

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .padding(Padding { top: 18.0, right: 18.0, bottom: 14.0, left: 18.0 })
        .child(Column::new(vec![Box::new(header) as Box<dyn Widget>, Box::new(body)]).gap(8.0).align(Center))
}

// os ícones das abas: entrar na caixa (lançador), tocar, calendário e mixer
fn tab_icon(tab: Tab, color: amane::Color) -> Rectangle {
    let icon = match tab {
        Tab::Apps => crate::fa::RIGHT_TO_BRACKET,
        Tab::Music => crate::fa::CIRCLE_PLAY,
        Tab::Calendar => crate::fa::CALENDAR_DAYS,
        _ => crate::fa::SLIDERS,
    };

    Rectangle::new().width(26.0).height(26.0).align_child(Center, Center).child(crate::glyph::fa(icon, 19.0, 19.0, color))
}
