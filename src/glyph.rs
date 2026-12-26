// desenhos pequenos (ícones, setas, medidores, colchetes) feitos como SVG e entregues ao amane como
// imagem. O `Canvas` do amane passa cada traço pelo vello, e o vello reserva uns 160 MB de memória de
// vídeo na primeira vez que é usado; uma imagem não precisa dele. A interface é a mesma do amane
// (`Canvas`, `Line`, `Arc`, `Path`, `Shape`, `shapes!`), então um desenho continua sendo escrito do
// mesmo jeito, em coordenadas do próprio desenho. Ângulos em graus, 0 é o alto e crescem no sentido do
// relógio.
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Mutex;
use std::fs;

use amane::{Cap, Color, Image, Rectangle};

pub struct Style {
    fill: Color,
    thickness: f32,
    color: Color,
    cap: Cap,
}

impl Default for Style {
    fn default() -> Self {
        Self { fill: Color::TRANSPARENT, thickness: 0.0, color: Color::TRANSPARENT, cap: Cap::Butt }
    }
}

// algo que o desenho traça; todas as formas ganham os mesmos métodos de aparência
pub trait Shape {
    // o contorno em coordenadas do desenho, para um desenho deste tamanho
    fn outline(&self, width: f32, height: f32) -> Option<String>;

    // uma transformação SVG para o contorno, quando ele vem em coordenadas de outro tamanho (os ícones do
    // Font Awesome trazem as suas); as demais formas já estão nas coordenadas do desenho
    fn transform(&self, _width: f32, _height: f32) -> Option<String> {
        None
    }

    fn style(&self) -> &Style;

    fn style_mut(&mut self) -> &mut Style;

    fn fill(mut self, color: impl Into<Color>) -> Self
    where
        Self: Sized,
    {
        self.style_mut().fill = color.into();

        self
    }

    fn stroke(mut self, thickness: f32, color: impl Into<Color>) -> Self
    where
        Self: Sized,
    {
        self.style_mut().thickness = thickness;
        self.style_mut().color = color.into();

        self
    }

    fn cap(mut self, cap: Cap) -> Self
    where
        Self: Sized,
    {
        self.style_mut().cap = cap;

        self
    }
}

macro_rules! styled {
    () => {
        fn style(&self) -> &Style {
            &self.style
        }

        fn style_mut(&mut self) -> &mut Style {
            &mut self.style
        }
    };
}

// o ponto do círculo a este ângulo
fn point_at(center: (f32, f32), radius: f32, angle: f32) -> (f32, f32) {
    let radians = angle.to_radians();

    (center.0 + radius * radians.sin(), center.1 - radius * radians.cos())
}

// ---- formas ----

pub struct Line {
    start: (f32, f32),
    end: (f32, f32),
    style: Style,
}

impl Line {
    pub fn new() -> Self {
        Self { start: (0.0, 0.0), end: (0.0, 0.0), style: Style::default() }
    }

    pub fn from(mut self, x: f32, y: f32) -> Self {
        self.start = (x, y);

        self
    }

    pub fn to(mut self, x: f32, y: f32) -> Self {
        self.end = (x, y);

        self
    }
}

impl Default for Line {
    fn default() -> Self {
        Self::new()
    }
}

impl Shape for Line {
    fn outline(&self, _: f32, _: f32) -> Option<String> {
        Some(format!("M{} {}L{} {}", num(self.start.0), num(self.start.1), num(self.end.0), num(self.end.1)))
    }

    styled!();
}

pub struct Arc {
    center: Option<(f32, f32)>,
    radius: Option<f32>,
    start: f32,
    sweep: f32,
    style: Style,
}

impl Arc {
    // uma volta inteira no meio do desenho, do tamanho que couber
    pub fn new() -> Self {
        Self { center: None, radius: None, start: 0.0, sweep: 360.0, style: Style::default() }
    }

    pub fn center(mut self, x: f32, y: f32) -> Self {
        self.center = Some((x, y));

        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);

        self
    }

    pub fn start(mut self, angle: f32) -> Self {
        self.start = angle;

        self
    }

    // quanto o arco anda a partir do início; negativo vai no sentido anti-horário
    pub fn sweep(mut self, angle: f32) -> Self {
        self.sweep = angle;

        self
    }
}

impl Default for Arc {
    fn default() -> Self {
        Self::new()
    }
}

impl Shape for Arc {
    fn outline(&self, width: f32, height: f32) -> Option<String> {
        // um arco vazio ainda desenharia as pontas como um ponto
        if self.sweep == 0.0 {
            return None;
        }

        let center = self.center.unwrap_or((width / 2.0, height / 2.0));
        let radius = self.radius.unwrap_or_else(|| width.min(height) / 2.0);

        let mut out = String::new();

        arc_to(&mut out, center, radius, self.start, self.sweep);

        Some(out)
    }

    styled!();
}

// um arco em pedaços de no máximo um quarto de volta, que o SVG desenha sem ambiguidade
fn arc_to(out: &mut String, center: (f32, f32), radius: f32, start: f32, sweep: f32) {
    let (x, y) = point_at(center, radius, start);

    let _ = write!(out, "M{} {}", num(x), num(y));

    let pieces = (sweep.abs() / 90.0).ceil().max(1.0) as u32;
    let piece = sweep / pieces as f32;

    for index in 1..=pieces {
        let (x, y) = point_at(center, radius, start + piece * index as f32);

        let _ = write!(out, "A{r} {r} 0 0 {} {} {}", u8::from(sweep > 0.0), num(x), num(y), r = num(radius));
    }
}

pub struct Path {
    steps: String,
    style: Style,
}

impl Path {
    pub fn new() -> Self {
        Self { steps: String::new(), style: Style::default() }
    }

    // levanta a caneta e a põe aqui, sem desenhar
    pub fn move_to(mut self, x: f32, y: f32) -> Self {
        let _ = write!(self.steps, "M{} {}", num(x), num(y));

        self
    }

    pub fn line_to(mut self, x: f32, y: f32) -> Self {
        let _ = write!(self.steps, "L{} {}", num(x), num(y));

        self
    }

    // uma linha reta de volta ao começo desta peça
    pub fn close(mut self) -> Self {
        self.steps.push('Z');

        self
    }
}

impl Default for Path {
    fn default() -> Self {
        Self::new()
    }
}

impl Shape for Path {
    fn outline(&self, _: f32, _: f32) -> Option<String> {
        if self.steps.is_empty() { None } else { Some(self.steps.clone()) }
    }

    styled!();
}

#[macro_export]
macro_rules! shapes {
    ($($shape:expr),* $(,)?) => {
        vec![
            $(
                Box::new($shape) as Box<dyn $crate::glyph::Shape>
            ),*
        ]
    };
}

// ---- ícones do Font Awesome ----

// um ícone do Font Awesome Free (assets/fontawesome): o SVG inteiro entra como texto e daqui saem o
// quadro (`viewBox`) e o contorno. Ele cabe no desenho sem deformar e fica no meio; só o preenchimento vale.
pub struct Icon {
    outline: String,
    view: (f32, f32, f32, f32),
    // o retângulo do desenho onde ele deve caber (x, y, largura, altura); sem isso, o desenho todo
    within: Option<(f32, f32, f32, f32)>,
    style: Style,
}

impl Icon {
    pub fn new(svg: &str) -> Self {
        let view = attribute(svg, "viewBox=\"")
            .map(|text| text.split_whitespace().filter_map(|part| part.parse::<f32>().ok()).collect::<Vec<f32>>())
            .filter(|numbers| numbers.len() == 4 && numbers[2] > 0.0 && numbers[3] > 0.0)
            .map_or((0.0, 0.0, 1.0, 1.0), |numbers| (numbers[0], numbers[1], numbers[2], numbers[3]));

        // todos os contornos do arquivo, juntos num só (os ícones gratuitos têm um só)
        let mut outline = String::new();
        let mut rest = svg;

        while let Some(found) = attribute(rest, " d=\"") {
            outline.push_str(found);

            // segue depois deste valor
            let start = rest.find(" d=\"").map_or(0, |at| at + 4);

            rest = &rest[start + found.len()..];
        }

        Self { outline, view, within: None, style: Style::default() }
    }

    // põe o ícone só neste retângulo do desenho, para juntar dois (um número dentro de uma seta, por exemplo)
    pub fn within(mut self, x: f32, y: f32, width: f32, height: f32) -> Self {
        self.within = Some((x, y, width, height));

        self
    }
}

// o valor de `name="` até as aspas seguintes
fn attribute<'a>(svg: &'a str, name: &str) -> Option<&'a str> {
    let start = svg.find(name)? + name.len();
    let end = start + svg[start..].find('"')?;

    Some(&svg[start..end])
}

impl Shape for Icon {
    fn outline(&self, _: f32, _: f32) -> Option<String> {
        if self.outline.is_empty() { None } else { Some(self.outline.clone()) }
    }

    fn transform(&self, width: f32, height: f32) -> Option<String> {
        let (x, y, view_width, view_height) = self.view;
        let (box_x, box_y, box_width, box_height) = self.within.unwrap_or((0.0, 0.0, width, height));

        let scale = (box_width / view_width).min(box_height / view_height);

        let left = box_x + (box_width - view_width * scale) / 2.0 - x * scale;
        let top = box_y + (box_height - view_height * scale) / 2.0 - y * scale;

        Some(format!("translate({} {}) scale({})", num(left), num(top), fine(scale)))
    }

    styled!();
}

// o ícone do tamanho dado, na cor dada
pub fn fa(svg: &str, width: f32, height: f32, color: Color) -> Rectangle {
    Canvas::new().width(width).height(height).shapes(vec![Box::new(Icon::new(svg).fill(color)) as Box<dyn Shape>])
}

// ---- o desenho ----

pub struct Canvas {
    width: f32,
    height: f32,
}

pub struct CanvasNeedsWidth;

pub struct CanvasNeedsHeight {
    width: f32,
}

impl Canvas {
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> CanvasNeedsWidth {
        CanvasNeedsWidth
    }
}

impl CanvasNeedsWidth {
    pub fn width(self, width: f32) -> CanvasNeedsHeight {
        CanvasNeedsHeight { width }
    }
}

impl CanvasNeedsHeight {
    pub fn height(self, height: f32) -> Canvas {
        Canvas { width: self.width, height }
    }
}

impl Canvas {
    // as formas, a de trás primeiro; o resultado é um retângulo do tamanho do desenho com a imagem dentro
    pub fn shapes(self, shapes: Vec<Box<dyn Shape>>) -> Rectangle {
        let (width, height) = (self.width, self.height);

        let blank = Rectangle::new().width(width).height(height);

        let svg = document(width, height, &shapes);

        let Some(svg) = svg else { return blank };
        let Some(path) = store(&svg) else { return blank };

        // o dobro do tamanho, e nunca menos de 64 pontos no lado maior: nítido em tela com escala e ainda
        // pequeno na memória
        let longest = width.max(height).max(1.0);
        let grow = ((longest * 2.0).clamp(64.0, 256.0) / longest).max(1.0);

        let (wide, tall) = ((width * grow).ceil().max(1.0) as u32, (height * grow).ceil().max(1.0) as u32);

        Rectangle::new().width(width).height(height).fill(Image::contain(path).thumbnail(wide, tall))
    }
}

// o SVG das formas; `None` se nenhuma desenha alguma coisa
fn document(width: f32, height: f32, shapes: &[Box<dyn Shape>]) -> Option<String> {
    let mut body = String::new();

    for shape in shapes {
        let Some(outline) = shape.outline(width, height) else { continue };

        let style = shape.style();

        let filled = style.fill.alpha() > 0;
        let stroked = style.thickness > 0.0 && style.color.alpha() > 0;

        if !filled && !stroked {
            continue;
        }

        let _ = write!(body, "<path d=\"{outline}\"");

        if let Some(transform) = shape.transform(width, height) {
            let _ = write!(body, " transform=\"{transform}\"");
        }

        if filled {
            let _ = write!(body, " fill=\"{}\"{}", hex(style.fill), alpha("fill-opacity", style.fill));
        } else {
            body.push_str(" fill=\"none\"");
        }

        if stroked {
            let cap = match style.cap {
                Cap::Butt => "butt",
                Cap::Round => "round",
                _ => "square",
            };

            let _ = write!(
                body,
                " stroke=\"{}\"{} stroke-width=\"{}\" stroke-linecap=\"{cap}\" stroke-linejoin=\"round\"",
                hex(style.color),
                alpha("stroke-opacity", style.color),
                num(style.thickness)
            );
        }

        body.push_str("/>");
    }

    if body.is_empty() {
        return None;
    }

    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">{body}</svg>",
        w = num(width),
        h = num(height)
    ))
}

// "#rrggbb"; a opacidade vai em separado, que é como o SVG a entende
fn hex(value: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", value.red(), value.green(), value.blue())
}

fn alpha(name: &str, value: Color) -> String {
    if value.alpha() == 255 {
        return String::new();
    }

    format!(" {name}=\"{}\"", num(f32::from(value.alpha()) / 255.0))
}

// a escala de um ícone é pequena (10 em 640 dá 0,0156), então duas casas estragariam o tamanho
fn fine(value: f32) -> String {
    let text = format!("{value:.6}");

    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

// números curtos: duas casas, sem zeros sobrando
fn num(value: f32) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');

    if text.is_empty() || text == "-0" { "0".to_string() } else { text.to_string() }
}

// ---- o arquivo ----

// o mesmo cache dos ícones de tema; as cópias de cores antigas somem sozinhas depois de uma semana
fn store(svg: &str) -> Option<PathBuf> {
    static MEMO: Mutex<Option<HashMap<u64, PathBuf>>> = Mutex::new(None);

    let mut hash: u64 = 0xcbf29ce484222325;

    for byte in svg.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }

    if let Some(found) = MEMO.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get_or_insert_with(HashMap::new).get(&hash) {
        return Some(found.clone());
    }

    let folder = crate::paths::cache()?.join("icons");
    let file = folder.join(format!("desenho-{hash:016x}.svg"));

    if !file.is_file() {
        fs::create_dir_all(&folder).ok()?;
        crate::icons::prune(&folder);

        let partial = folder.join(format!("desenho-{hash:016x}.parcial"));

        fs::write(&partial, svg).ok()?;
        fs::rename(&partial, &file).ok()?;
    }

    MEMO.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get_or_insert_with(HashMap::new).insert(hash, file.clone());

    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short() {
        assert_eq!(num(3.0), "3");
        assert_eq!(num(1.5), "1.5");
        assert_eq!(num(0.126), "0.13");
        assert_eq!(num(-0.001), "0");
    }

    #[test]
    fn angle_zero_is_up_and_grows_clockwise() {
        let up = point_at((10.0, 10.0), 5.0, 0.0);
        let right = point_at((10.0, 10.0), 5.0, 90.0);

        assert!((up.0 - 10.0).abs() < 1e-4 && (up.1 - 5.0).abs() < 1e-4);
        assert!((right.0 - 15.0).abs() < 1e-4 && (right.1 - 10.0).abs() < 1e-4);
    }

    #[test]
    fn a_full_turn_is_four_pieces() {
        let outline = Arc::new().center(5.0, 5.0).radius(4.0).outline(10.0, 10.0).expect("arc");

        assert_eq!(outline.matches('A').count(), 4);
        assert!(outline.starts_with("M5 1"));
    }

    #[test]
    fn counterclockwise_flips_the_sweep_flag() {
        let forward = Arc::new().center(5.0, 5.0).radius(4.0).sweep(90.0).outline(10.0, 10.0).expect("arc");
        let back = Arc::new().center(5.0, 5.0).radius(4.0).sweep(-90.0).outline(10.0, 10.0).expect("arc");

        assert!(forward.contains("0 0 1 "));
        assert!(back.contains("0 0 0 "));
    }

    #[test]
    fn a_font_awesome_icon_keeps_its_proportion_and_is_centered() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 512"><!-- licença --><path fill="currentColor" d="M0 0L640 512"/></svg>"#;
        let icon = Icon::new(svg);

        assert_eq!(icon.outline(10.0, 10.0).as_deref(), Some("M0 0L640 512"));

        // 10 de largura: escala 10/640, e sobra espaço em cima e embaixo para centralizar
        let transform = icon.transform(10.0, 10.0).expect("transform");

        assert!(transform.starts_with("translate(0 1)"));
        assert!(transform.ends_with("scale(0.015625)"));
    }

    #[test]
    fn every_bundled_icon_has_a_frame_and_an_outline() {
        let icon = Icon::new(crate::fa::GEAR);

        assert!(icon.outline(8.0, 8.0).is_some());
        assert!(icon.transform(8.0, 8.0).is_some());
        assert!(Icon::new("não é um svg").outline(8.0, 8.0).is_none());
    }

    #[test]
    fn a_shape_without_fill_or_stroke_draws_nothing() {
        let shapes = crate::shapes![Line::new().from(0.0, 0.0).to(4.0, 4.0)];

        assert!(document(4.0, 4.0, &shapes).is_none());
    }

    #[test]
    fn stroke_and_translucent_color_become_attributes() {
        let shapes = crate::shapes![Line::new().from(1.0, 1.0).to(3.0, 3.0).stroke(1.5, Color::rgba(255, 0, 0, 128)).cap(Cap::Round)];
        let svg = document(4.0, 4.0, &shapes).expect("svg");

        assert!(svg.contains("stroke=\"#ff0000\""));
        assert!(svg.contains("stroke-opacity=\"0.5\""));
        assert!(svg.contains("stroke-linecap=\"round\""));
        assert!(svg.contains("fill=\"none\""));
    }
}
