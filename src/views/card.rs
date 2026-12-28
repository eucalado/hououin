// o cartão do painel: fundo, borda fina e colchetes chanfrados nos quatro cantos
use amane::{Cap, Center, Color, Rectangle, Service, Stack, Widget};
use crate::glyph::{Canvas, Line, Shape};

use crate::settings::Settings;

use crate::theme;

#[derive(Clone, Copy)]
struct Corners {
    inset: f32,
    length: f32,
    chamfer: f32,
}

const NORMAL: Corners = Corners { inset: 5.0, length: 16.0, chamfer: 7.0 };

pub fn card(width: f32, height: f32, content: impl Widget + 'static) -> Rectangle {
    build(width, height, content, theme::chip_shell(theme::card()), theme::CARD_RADIUS, NORMAL)
}

fn build(width: f32, height: f32, content: impl Widget + 'static, fill: Color, radius: f32, corners: Corners) -> Rectangle {
    let back = Rectangle::new()
        .width(width)
        .height(height)
        .radius(theme::round_menus(radius))
        .fill(fill)
        .border(1.0, theme::border());

    let content = Rectangle::new()
        .width(width)
        .height(height)
        .align_child(Center, Center)
        .child(content);

    Rectangle::new().width(width).height(height).child(
        Stack::new(vec![
            Box::new(back) as Box<dyn Widget>,
            Box::new(brackets(width, height, corners)),
            Box::new(content),
        ])
        .width(width)
        .height(height),
    )
}

fn brackets(width: f32, height: f32, corners: Corners) -> Rectangle {
    let (inset, length, chamfer) = (corners.inset, corners.length, corners.chamfer);

    if !Settings::read().flag("hud_decor") {
        return Canvas::new().width(width).height(height).shapes(Vec::new());
    }

    let mut shapes: Vec<Box<dyn Shape>> = Vec::new();

    let mut line = |from: (f32, f32), to: (f32, f32)| {
        shapes.push(Box::new(
            Line::new()
                .from(from.0, from.1)
                .to(to.0, to.1)
                .stroke(1.2, theme::bracket())
                .cap(Cap::Round),
        ));
    };

    // (sinal em x, sinal em y) de cada canto: o desenho do canto de cima à esquerda, espelhado
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let x = if sx > 0.0 { inset } else { width - inset };
        let y = if sy > 0.0 { inset } else { height - inset };

        line((x, y + sy * length), (x, y + sy * chamfer));
        line((x, y + sy * chamfer), (x + sx * chamfer, y));
        line((x + sx * chamfer, y), (x + sx * length, y));
    }

    Canvas::new().width(width).height(height).shapes(shapes)
}
