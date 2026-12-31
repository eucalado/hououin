// a pílula no modo de rolagem: uma faixa com todos os módulos, da qual a pílula mostra um trecho
use amane::{Center, Row, Rectangle, Service, Widget};

use super::peek::{bell_button, power, slot, toggle, volume};
use super::{label, music, rest, workspaces};
use crate::clock::Clock;
use crate::layout;
use crate::scroller::Module;
use crate::settings::Settings;
use crate::state::Shell;
use crate::theme;
use crate::tray::Tray;

// `width` é a largura que a pílula tem neste quadro; a faixa corre para deixar o ponto `x` no meio dela
pub fn view(shell: &Shell, width: f32) -> Rectangle {
    let cells = shell.scroll_cells();
    let total: f32 = cells.iter().map(|(_, cell)| cell).sum();

    let (has_tray, workspaces_on, volume_on) = {
        let settings = Settings::read();

        (settings.flag("pill_tray") && !Tray::read().items.is_empty(), settings.flag("pill_workspaces"), settings.flag("pill_volume"))
    };

    let modules: Vec<Box<dyn Widget>> = cells
        .iter()
        .map(|&(module, cell)| {
            let content: Rectangle = match module {
                Module::Music => music::view(),
                Module::Date => slot(label(&Clock::read().date, 11.0), layout::DATE, Center),
                Module::Clock => rest(shell.unread),
                Module::Workspaces => {
                    let mut parts: Vec<Box<dyn Widget>> = Vec::new();

                    if workspaces_on {
                        parts.push(Box::new(workspaces::view()));
                    }

                    if workspaces_on && volume_on {
                        parts.push(Box::new(Rectangle::new().width(layout::SPREAD).height(1.0)));
                    }

                    if volume_on {
                        parts.push(Box::new(volume()));
                    }

                    Rectangle::new().width(cell).height(theme::HEIGHT).align_child(Center, Center).child(Row::new(parts).align(Center))
                }
                Module::Group => {
                    let mut buttons: Vec<Box<dyn Widget>> = vec![Box::new(bell_button(shell.unread)), Box::new(Rectangle::new().width(layout::gap()).height(1.0))];

                    if has_tray {
                        buttons.push(Box::new(toggle(shell.tray_open)));
                        buttons.push(Box::new(Rectangle::new().width(layout::gap()).height(1.0)));
                    }

                    buttons.push(Box::new(power()));

                    Rectangle::new().width(cell).height(theme::HEIGHT).align_child(Center, Center).child(Row::new(buttons).align(Center))
                }
            };

            Box::new(Rectangle::new().width(cell).height(theme::HEIGHT).align_child(Center, Center).child(content)) as Box<dyn Widget>
        })
        .collect();

    // o ponto da faixa que fica no meio da pílula: o que a animação diz
    let x = shell.scroll.x.value();

    // a faixa é posta pelo espaço à esquerda e não por `translate`: o recorte da pílula só vale para o clique
    // onde a área ainda está (o `translate` a deixaria fora, e os botões dos módulos de fora não clicariam)
    let strip = Rectangle::new().width(total).height(theme::HEIGHT).child(Row::new(modules));

    Rectangle::new()
        .width(width)
        .height(theme::HEIGHT)
        .padding(amane::Padding { top: 0.0, right: 0.0, bottom: 0.0, left: width / 2.0 - x })
        .align_child(amane::Start, Center)
        .child(strip)
}
