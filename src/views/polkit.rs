// o pedido de senha do polkit, desenhado dentro da pílula como os outros menus: só o título,
// a pílula da senha e uma dica pequena. Sem botões: Enter confirma e Esc cancela. A tela só sabe
// quantas letras há, nunca quais (veja polkit.rs).
use amane::{Center, Column, Padding, Parent, Rectangle, Service, Start, Text, Weight, Widget};

use crate::lang::tr;
use crate::polkit::{Polkit, PromptUi};
use crate::theme;

// o tamanho final da pílula neste estado
pub const WIDTH: f32 = crate::metrics::POLKIT_WIDTH;
pub const HEIGHT: f32 = crate::metrics::POLKIT_HEIGHT;

const PAD_X: f32 = 20.0;
const PAD_Y: f32 = 14.0;
const FIELD: f32 = 36.0;

// o conteúdo ocupa o tamanho final e a pílula o recorta enquanto cresce
pub fn view() -> Rectangle {
    // acorda a janela quando o pedido muda (letras digitadas, erro, verificando)
    let polkit = Polkit::read();

    let Some(prompt) = polkit.prompt.as_ref() else {
        return Rectangle::new().width(Parent).height(Parent);
    };

    let inner = WIDTH - PAD_X * 2.0;

    let title = Rectangle::new()
        .width(inner)
        .height(30.0)
        .align_child(Center, Center)
        .child(Text::new(tr("autenticação")).size(20.0).weight(Weight::Bold).color(theme::text()));

    let content: Vec<Box<dyn Widget>> =
        vec![Box::new(title), Box::new(field(prompt, inner)), Box::new(footer(prompt, inner))];

    Rectangle::new()
        .width(WIDTH)
        .height(HEIGHT)
        .padding(Padding { top: PAD_Y, right: PAD_X, bottom: PAD_Y, left: PAD_X })
        .align_child(Start, Start)
        .child(Column::new(content).gap(8.0))
}

// a pílula da senha: só pontinhos (ou "verificando…")
fn field(prompt: &PromptUi, width: f32) -> Rectangle {
    let content = if prompt.busy {
        Text::new(tr("verificando…")).size(12.0).weight(Weight::Light).color(theme::muted())
    } else {
        Text::new("•".repeat(prompt.typed)).size(16.0).weight(Weight::Light).color(theme::text())
    };

    let border = if prompt.error.is_some() { theme::urgent() } else { theme::accent() };

    Rectangle::new()
        .width(width)
        .height(FIELD)
        .radius(theme::round_pill(FIELD / 2.0))
        .fill(theme::hover())
        .border(2.0, border)
        .align_child(Center, Center)
        .child(content)
}

// uma linha pequena: "esc / enter", ou o erro / aviso do PAM quando há
fn footer(prompt: &PromptUi, width: f32) -> Rectangle {
    let (text, color) = match (&prompt.error, &prompt.info) {
        (Some(error), _) => (error.clone(), theme::urgent()),
        (None, Some(info)) => (info.clone(), theme::muted()),
        (None, None) => (String::from("esc / enter"), theme::muted()),
    };

    Rectangle::new()
        .width(width)
        .height(16.0)
        .align_child(Center, Center)
        .child(Text::new(tr(&text)).size(10.0).weight(Weight::Regular).color(color))
}
