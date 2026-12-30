// cores e medidas num lugar só; as cores mudam com os ajustes (esquema, modo, acento)
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use amane::{Color, Palette, Service};

use crate::settings::{self, Settings};

pub const FONT: &str = "Poppins";

// distância entre a pill e o topo da tela (ajuste "Distância do topo")
pub const MAX_TOP: f32 = 20.0;

pub fn top() -> f32 {
    Settings::read().number("pill_top_gap").clamp(0.0, MAX_TOP)
}

// quanto o espaço reservado passa do pé da pílula (ajuste "Espaço até as janelas"); negativo o encurta
pub const MIN_WINDOW_GAP: f32 = -10.0;
pub const MAX_WINDOW_GAP: f32 = 40.0;

pub fn window_gap() -> f32 {
    Settings::read().number("pill_window_gap").clamp(MIN_WINDOW_GAP, MAX_WINDOW_GAP)
}

// a janela é fixa e maior que a pill; só a área da pill recebe o mouse
pub const WINDOW_WIDTH: f32 = 1000.0;

// altura em repouso e na espiada: no hover a pill só cresce para os lados
pub const HEIGHT: f32 = 34.0;

// a janela precisa caber o painel aberto; só a área da pill recebe o mouse
// o menu da bandeja tem uma janela própria, mais alta
pub const MENU_WINDOW_HEIGHT: f32 = 520.0;
pub const WINDOW_HEIGHT: f32 = 480.0;

// ---------- cores ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub background: Color,
    pub surface: Color,
    pub hover: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub card: Color,
    pub bracket: Color,
    pub lavender: Color,
    pub urgent: Color,
    pub sun: Color,
}

pub fn background() -> Color {
    colors().background
}
pub fn surface() -> Color {
    colors().surface
}
pub fn hover() -> Color {
    colors().hover
}
// o botão sob o mouse (ajuste "destaque ao passar o mouse"): a cor secundária, translúcida para o texto continuar legível
pub fn hover_highlight() -> Color {
    with_opacity(colors().lavender, 0.45)
}
pub fn border() -> Color {
    colors().border
}
pub fn text() -> Color {
    colors().text
}
pub fn muted() -> Color {
    colors().muted
}
pub fn accent() -> Color {
    colors().accent
}
pub fn on_accent() -> Color {
    colors().on_accent
}
pub fn card() -> Color {
    colors().card
}
pub fn bracket() -> Color {
    colors().bracket
}
pub fn lavender() -> Color {
    colors().lavender
}
pub fn urgent() -> Color {
    colors().urgent
}
pub fn sun() -> Color {
    colors().sun
}

// cantos: o raio de sempre vezes o ajuste (0 a 1); a pílula e os menus têm ajustes separados
pub fn round_pill(radius: f32) -> f32 {
    radius * settings::look(0)
}

pub fn round_menus(radius: f32) -> f32 {
    radius * settings::look(1)
}

// os três níveis de canto dos menus: o que se clica, o cartão que agrupa e o painel que contém tudo
const BUTTON_RADIUS: f32 = 12.0;
pub const CARD_RADIUS: f32 = 16.0;
const PANEL_RADIUS: f32 = 28.0;

pub fn button_radius() -> f32 {
    round_menus(BUTTON_RADIUS)
}

pub fn card_radius() -> f32 {
    round_menus(CARD_RADIUS)
}

pub fn panel_radius() -> f32 {
    round_menus(PANEL_RADIUS)
}

// fora dos três níveis: pontas totalmente redondas (cápsulas e botões circulares), pela altura
pub fn full_radius(height: f32) -> f32 {
    round_menus(height / 2.0)
}

// a borda fina: 0 some, 1 é o máximo (63 % de opacidade); o padrão 0,25 é o visual de sempre
fn edge(color: Color, amount: f32) -> Color {
    with_opacity(color, amount.clamp(0.0, 1.0) * 160.0 / 255.0)
}

// a borda da pílula e a dos menus: a superfície é a mesma, a cor muda com o estado
pub fn pill_border() -> Color {
    edge(colors().text, settings::look(2))
}

// o contorno das bolhas dentro dos menus e dos ajustes: o mesmo traço do overview (a força vem de
// "Borda do shell"). Desligado, a espessura é 0 e nada é desenhado
pub fn outline_width() -> f32 {
    if settings::BUBBLES.load(Ordering::Relaxed) { 1.0 } else { 0.0 }
}

pub fn outline() -> Color {
    colors().border
}

// um destaque (as pílulas dentro da pílula e dos menus) com a opacidade do ajuste
pub fn chip_pill(color: Color) -> Color {
    faded(color, settings::look(4))
}

pub fn chip_shell(color: Color) -> Color {
    faded(color, settings::look(5))
}

fn faded(color: Color, opacity: f32) -> Color {
    Color::rgba(color.red(), color.green(), color.blue(), (f32::from(color.alpha()) * opacity.clamp(0.0, 1.0)).round() as u8)
}

// a mesma cor, com outra opacidade
pub fn with_opacity(color: Color, opacity: f32) -> Color {
    Color::rgba(color.red(), color.green(), color.blue(), (opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
}

// o que o usuário escolheu para o acento: nome → cor
pub const ACCENTS: &[(&str, &str, &str)] = &[
    ("blue", "Azul", "#89b4fa"),
    ("lavender", "Lavanda", "#b4befe"),
    ("mauve", "Malva", "#cba6f7"),
    ("rose", "Rosa", "#f38ba8"),
    ("peach", "Pêssego", "#fab387"),
    ("yellow", "Amarelo", "#f9e2af"),
    ("green", "Verde", "#a6e3a1"),
    ("teal", "Turquesa", "#94e2d5"),
];

// o que a tela de ajustes mostra na paleta atual
pub fn swatches() -> [Color; 6] {
    let c = colors();

    [c.background, c.surface, c.hover, c.accent, c.lavender, c.text]
}

// cores calculadas só quando algo muda: os ajustes aplicados ou o papel de parede
type Key = (u64, u32, u32);

static CACHE: Mutex<Option<(Key, Colors)>> = Mutex::new(None);

// as cores que vão para outros programas: as mesmas que a pílula mostra. Num tema fixo (Padrão,
// Catppuccin…) os programas recebem o tema escolhido; só o Dinâmico segue o papel de parede
pub fn exported() -> Colors {
    colors()
}

pub fn colors() -> Colors {
    // sem segurar o lock dos ajustes: estas funções são chamadas de dentro de quase toda tela
    let revision = settings::REVISION.load(Ordering::Relaxed);

    let seed = if settings::DYNAMIC.load(Ordering::Relaxed) {
        let palette = Palette::read();

        pack(palette.accent()) ^ pack(palette.dominant()).rotate_left(7) ^ u32::from(palette.light())
    } else {
        0
    };

    let key = (revision, seed, 0);

    let mut cache = CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    if let Some((cached, colors)) = *cache
        && cached == key
    {
        return colors;
    }

    let colors = build();

    *cache = Some((key, colors));

    colors
}

fn pack(color: Color) -> u32 {
    u32::from(color.red()) << 16 | u32::from(color.green()) << 8 | u32::from(color.blue())
}

fn build() -> Colors {
    let settings = Settings::read();

    let saturation = settings.number("saturation");
    let contrast = settings.number("contrast");

    let mut colors = match settings.text("scheme") {
        "dinamico" => dynamic(&settings),
        // o tema próprio em edição: vale o rascunho que a tela de cores acabou de aplicar
        "custom" => custom(std::array::from_fn(|index| settings.text(crate::themes::KEYS[index]).to_string())),
        other if other.starts_with("custom:") => match crate::themes::find(&other["custom:".len()..]) {
            Some(theme) => custom(theme.colors),
            None => adjust(PADRAO, false, saturation, contrast),
        },
        other => {
            let base = match other {
                "catppuccin" => CATPPUCCIN,
                "gruvbox" => GRUVBOX,
                "nord" => NORD,
                "rosepine" => ROSEPINE,
                _ => PADRAO,
            };

            // os esquemas fixos são escuros: só "claro" os vira ao contrário
            adjust(base, settings.text("color_mode") == "light", saturation, contrast)
        }
    };

    // um acento escolhido à mão vale em qualquer esquema
    if settings.flag("manual_accent") {
        colors.accent = Color::from(settings.text("accent"));
        colors.on_accent = plain_on(colors.accent);
    }

    // a opacidade do fundo da pílula e dos menus
    let alpha = if settings.flag("reduce_transparency") {
        1.0
    } else {
        settings.number("panel_opacity").clamp(0.4, 1.0)
    };

    colors.background = with_opacity(colors.background, alpha);

    brighten_text(&mut colors, settings.number("text_light"));

    colors.border = edge(colors.text, settings::look(3));

    colors
}

// em tema escuro o texto vai para um tom mais claro da própria paleta (branco com um toque do acento);
// o secundário acompanha. Em tema claro nada muda: ali o texto já é o escuro
fn mix(from: Color, to: Color, amount: f32) -> Color {
    let blend = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round().clamp(0.0, 255.0) as u8;

    Color::rgb(blend(from.red(), to.red()), blend(from.green(), to.green()), blend(from.blue(), to.blue()))
}

fn brighten_text(colors: &mut Colors, amount: f32) {
    let background = colors.background;
    let luminance = 0.2126 * f32::from(background.red()) + 0.7152 * f32::from(background.green()) + 0.0722 * f32::from(background.blue());

    if luminance > 127.0 || amount <= 0.0 {
        return;
    }

    let amount = amount.clamp(0.0, 1.0);

    let white = Color::rgb(255, 255, 255);
    let tint = mix(white, colors.accent, 0.14);

    colors.text = mix(colors.text, tint, amount);
    colors.muted = mix(colors.muted, colors.text, amount * 0.6);
}

// as seis cores escolhidas; o resto sai delas
// as seis cores de exemplo de um esquema (fundo, superfície, destaque, acento, lavanda, texto),
// como aparecem na lista de temas do seletor de papel de parede
pub fn preview(scheme: &str) -> [Color; 6] {
    let settings = Settings::read();

    let colors = match scheme {
        other if other.starts_with("custom:") => match crate::themes::find(&other["custom:".len()..]) {
            Some(theme) => return std::array::from_fn(|index| Color::from(theme.colors[index].as_str())),
            None => PADRAO,
        },
        "catppuccin" => CATPPUCCIN,
        "gruvbox" => GRUVBOX,
        "nord" => NORD,
        "rosepine" => ROSEPINE,
        _ => PADRAO,
    };

    let colors = adjust(colors, settings.text("color_mode") == "light", settings.number("saturation"), settings.number("contrast"));

    [colors.background, colors.surface, colors.hover, colors.accent, colors.lavender, colors.text]
}

pub fn custom(hexes: [String; crate::themes::COLORS]) -> Colors {
    let color = |index: usize| Color::from(hexes[index].as_str());
    let (background, surface, hover, accent, lavender, text) = (color(0), color(1), color(2), color(3), color(4), color(5));

    let mix = |from: Color, to: Color, amount: f32| {
        let blend = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;

        Color::rgb(blend(from.red(), to.red()), blend(from.green(), to.green()), blend(from.blue(), to.blue()))
    };

    let reference = scheme(
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (0, 0, 0),
        (243, 139, 168),
        (249, 226, 175),
    );

    Colors {
        background,
        surface,
        hover,
        border: edge(text, 0.25),
        text,
        muted: mix(text, background, 0.45),
        accent,
        on_accent: plain_on(accent),
        card: mix(background, surface, 0.5),
        bracket: with_opacity(text, 120.0 / 255.0),
        lavender,
        urgent: reference.urgent,
        sun: reference.sun,
    }
}

// as seis cores da paleta, no formato "#rrggbb", para começar um tema próprio do que se vê agora
pub fn hexes() -> [String; crate::themes::COLORS] {
    let colors = colors();

    [colors.background, colors.surface, colors.hover, colors.accent, colors.lavender, colors.text]
        .map(|color| crate::themes::hex(color.red(), color.green(), color.blue()))
}

#[allow(clippy::too_many_arguments)] // são as cores de um esquema, uma por parâmetro
const fn scheme(
    background: (u8, u8, u8),
    surface: (u8, u8, u8),
    hover: (u8, u8, u8),
    card: (u8, u8, u8),
    text: (u8, u8, u8),
    muted: (u8, u8, u8),
    accent: (u8, u8, u8),
    lavender: (u8, u8, u8),
    urgent: (u8, u8, u8),
    sun: (u8, u8, u8),
) -> Colors {
    Colors {
        background: Color::rgb(background.0, background.1, background.2),
        surface: Color::rgb(surface.0, surface.1, surface.2),
        hover: Color::rgb(hover.0, hover.1, hover.2),
        border: Color::rgba(text.0, text.1, text.2, 40),
        text: Color::rgb(text.0, text.1, text.2),
        muted: Color::rgb(muted.0, muted.1, muted.2),
        accent: Color::rgb(accent.0, accent.1, accent.2),
        on_accent: Color::rgb(surface.0, surface.1, surface.2),
        card: Color::rgb(card.0, card.1, card.2),
        bracket: Color::rgba(text.0, text.1, text.2, 120),
        lavender: Color::rgb(lavender.0, lavender.1, lavender.2),
        urgent: Color::rgb(urgent.0, urgent.1, urgent.2),
        sun: Color::rgb(sun.0, sun.1, sun.2),
    }
}

// o visual de sempre da pílula
const PADRAO: Colors = scheme(
    (22, 24, 36),
    (35, 38, 55),
    (54, 59, 84),
    (30, 33, 48),
    (214, 219, 247),
    (138, 144, 177),
    (140, 172, 244),
    (198, 194, 252),
    (243, 139, 168),
    (249, 226, 175),
);

const CATPPUCCIN: Colors = scheme(
    (17, 17, 27),
    (30, 30, 46),
    (49, 50, 68),
    (24, 24, 37),
    (205, 214, 244),
    (127, 132, 156),
    (137, 180, 250),
    (180, 190, 254),
    (243, 139, 168),
    (249, 226, 175),
);

const GRUVBOX: Colors = scheme(
    (29, 32, 33),
    (40, 40, 40),
    (60, 56, 54),
    (34, 36, 36),
    (235, 219, 178),
    (146, 131, 116),
    (254, 128, 25),
    (211, 134, 155),
    (251, 73, 52),
    (250, 189, 47),
);

const NORD: Colors = scheme(
    (36, 41, 51),
    (46, 52, 64),
    (59, 66, 82),
    (41, 46, 57),
    (216, 222, 233),
    (130, 141, 160),
    (136, 192, 208),
    (180, 142, 173),
    (191, 97, 106),
    (235, 203, 139),
);

const ROSEPINE: Colors = scheme(
    (25, 23, 36),
    (31, 29, 46),
    (38, 35, 58),
    (28, 26, 41),
    (224, 222, 244),
    (144, 140, 170),
    (196, 167, 231),
    (235, 188, 186),
    (235, 111, 146),
    (246, 193, 119),
);

// ---------- esquema dinâmico: tudo sai da cor mais viva do papel de parede ----------

fn dynamic(settings: &Settings) -> Colors {
    let palette = Palette::read();

    let seed = if settings.flag("manual_accent") {
        Color::from(settings.text("accent"))
    } else {
        dominant_seed(palette.colors()).unwrap_or_else(|| palette.accent())
    };

    let light = match settings.text("color_mode") {
        "light" => true,
        "dark" => false,
        _ => palette.light(),
    };

    from_seed(seed, light, settings.number("saturation"), settings.number("contrast"))
}

// o tom que mais aparece na imagem. As cores chegam em ordem de cobertura, então cada uma pesa pela
// posição (e pela cor que tem: cinza e quase preto não votam). Os tons somam em faixas de 20°, e a
// faixa vencedora (com as vizinhas) dá a cor-semente. A cor mais viva da imagem NÃO decide, porque
// um raio de sol laranja num céu roxo faria o tema inteiro marrom.
pub fn dominant_seed(colors: &[Color]) -> Option<Color> {
    const BINS: usize = 18;

    let mut votes = [0.0_f32; BINS];
    let mut weighted: Vec<(f32, f32, f32, f32)> = Vec::new();

    for (rank, color) in colors.iter().enumerate() {
        let (hue, sat, light) = to_hsl(*color);

        if sat < 0.12 || !(0.08..=0.92).contains(&light) {
            continue;
        }

        // a cobertura cai rápido com a posição; cores muito escuras ou lavadas valem menos
        let tone = (sat / 0.35).min(1.0) * (1.0 - (light - 0.5).abs() * 1.2).clamp(0.2, 1.0);
        let weight = tone / (1.0 + rank as f32 * 0.55);

        votes[((hue.rem_euclid(360.0) / 20.0) as usize).min(BINS - 1)] += weight;
        weighted.push((hue, sat, light, weight));
    }

    // cada faixa recebe um pouco das vizinhas, para um tom não se partir em duas
    let best = (0..BINS).max_by(|a, b| {
        let score = |i: usize| votes[i] + 0.5 * (votes[(i + 1) % BINS] + votes[(i + BINS - 1) % BINS]);

        score(*a).total_cmp(&score(*b))
    })?;

    let center = best as f32 * 20.0 + 10.0;
    let (mut x, mut y, mut sat, mut total) = (0.0, 0.0, 0.0, 0.0);

    for (hue, s, _, weight) in weighted {
        let apart = ((hue - center + 540.0).rem_euclid(360.0) - 180.0).abs();

        if apart <= 30.0 {
            x += weight * hue.to_radians().cos();
            y += weight * hue.to_radians().sin();
            sat += weight * s;
            total += weight;
        }
    }

    if total <= 0.0 {
        return None;
    }

    Some(from_hsl(y.atan2(x).to_degrees().rem_euclid(360.0), (sat / total).clamp(0.3, 0.9), 0.5))
}

// o tom vem do papel de parede; o resto é esse tom reacendido, escuro ou claro
pub fn from_seed(seed: Color, light: bool, saturation: f32, contrast: f32) -> Colors {
    let (hue, vivid, _) = to_hsl(seed);

    let k = saturation.clamp(0.0, 2.0);
    let c = contrast.clamp(0.5, 2.0);

    // um papel de parede quase cinza dá um tema cinza, não avermelhado
    let tint = (vivid / 0.3).clamp(0.0, 1.0);

    let tone = |hue: f32, sat: f32, lightness: f32| from_hsl(hue, (sat * k * tint).clamp(0.0, 0.95), lightness.clamp(0.0, 1.0));

    let accent_sat = if vivid < 0.1 { vivid } else { vivid.clamp(0.45, 0.9) };

    if light {
        let text = tone(hue, 0.4, 0.13);

        return Colors {
            background: tone(hue, 0.35, 0.95),
            surface: tone(hue, 0.32, 0.95 - 0.05 * c),
            hover: tone(hue, 0.30, 0.95 - 0.13 * c),
            border: with_opacity(text, 0.16),
            text,
            // escuro o bastante para ler a 10 pontos (contraste de 4,5 ou mais sobre a superfície)
            muted: tone(hue, 0.18, 0.34),
            accent: tone(hue, accent_sat, 0.42),
            on_accent: Color::WHITE,
            card: tone(hue, 0.35, 0.97 - 0.015 * c),
            bracket: with_opacity(text, 0.45),
            lavender: tone(hue + 30.0, 0.5, 0.40),
            urgent: Color::rgb(200, 50, 80),
            sun: Color::rgb(176, 120, 20),
        };
    }

    let text = tone(hue, 0.55, 0.90);

    Colors {
        background: tone(hue, 0.35, 0.09),
        surface: tone(hue, 0.32, 0.09 + 0.06 * c),
        hover: tone(hue, 0.30, 0.09 + 0.16 * c),
        border: with_opacity(text, 0.16),
        text,
        muted: tone(hue, 0.20, 0.62),
        accent: tone(hue, accent_sat, 0.72),
        on_accent: tone(hue, 0.30, 0.10),
        card: tone(hue, 0.33, 0.09 + 0.03 * c),
        bracket: with_opacity(text, 0.47),
        lavender: tone(hue + 30.0, 0.65, 0.82),
        urgent: Color::rgb(243, 139, 168),
        sun: Color::rgb(249, 226, 175),
    }
}

// modo claro, saturação e contraste sobre um esquema pronto
pub fn adjust(mut colors: Colors, light: bool, saturation: f32, contrast: f32) -> Colors {
    let k = saturation.clamp(0.0, 2.0);
    let c = contrast.clamp(0.5, 2.0);

    if light {
        // fundos e textos trocam de lado; acentos escurecem para ler sobre o claro
        let flip = |color: Color| {
            let (h, s, l) = to_hsl(color);

            from_hsl(h, s * 0.85, 1.0 - l)
        };

        let darken = |color: Color, most: f32| {
            let (h, s, l) = to_hsl(color);

            from_hsl(h, s * 0.85, l.min(most))
        };

        colors.background = flip(colors.background);
        colors.surface = flip(colors.surface);
        colors.hover = flip(colors.hover);
        colors.card = flip(colors.card);
        colors.text = flip(colors.text);
        // o cinza do texto secundário, escuro o bastante para ler a 10 pontos sobre o claro
        colors.muted = {
            let (h, s, l) = to_hsl(flip(colors.muted));

            from_hsl(h, s, l.min(0.35))
        };
        colors.accent = darken(colors.accent, 0.45);
        colors.lavender = darken(colors.lavender, 0.45);
        colors.urgent = darken(colors.urgent, 0.45);
        colors.sun = darken(colors.sun, 0.38);
        colors.on_accent = Color::WHITE;
    }

    // contraste: fundo, superfície e realce se afastam (ou se aproximam) do fundo
    let (_, _, base) = to_hsl(colors.background);

    let spread = |color: Color| {
        let (h, s, l) = to_hsl(color);

        from_hsl(h, s, (base + (l - base) * c).clamp(0.0, 1.0))
    };

    colors.surface = spread(colors.surface);
    colors.hover = spread(colors.hover);
    colors.card = spread(colors.card);

    // e o texto se afasta do meio-termo
    let push = |color: Color| {
        let (h, s, l) = to_hsl(color);

        from_hsl(h, s, (l + (l - 0.5) * (c - 1.0) * 0.4).clamp(0.0, 1.0))
    };

    colors.text = push(colors.text);
    colors.muted = push(colors.muted);

    // saturação em tudo
    let tint = |color: Color| {
        let (h, s, l) = to_hsl(color);

        from_hsl(h, (s * k).clamp(0.0, 1.0), l)
    };

    let alpha = colors.background.alpha();

    colors.background = with_opacity(tint(colors.background), f32::from(alpha) / 255.0);
    colors.surface = tint(colors.surface);
    colors.hover = tint(colors.hover);
    colors.card = tint(colors.card);
    colors.accent = tint(colors.accent);
    colors.lavender = tint(colors.lavender);

    colors.border = with_opacity(colors.text, 40.0 / 255.0);
    colors.bracket = with_opacity(colors.text, 120.0 / 255.0);

    colors
}

// branco ou preto, o que ler melhor sobre a cor
fn plain_on(color: Color) -> Color {
    let luminance = 0.2126 * f32::from(color.red()) + 0.7152 * f32::from(color.green()) + 0.0722 * f32::from(color.blue());

    if luminance > 150.0 { Color::rgb(24, 24, 37) } else { Color::WHITE }
}

// matiz em graus, saturação e luminosidade de 0 a 1
fn to_hsl(color: Color) -> (f32, f32, f32) {
    let r = f32::from(color.red()) / 255.0;
    let g = f32::from(color.green()) / 255.0;
    let b = f32::from(color.blue()) / 255.0;

    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    let delta = max - min;

    if delta < 1e-6 {
        return (0.0, 0.0, lightness);
    }

    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());

    let hue = if max == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };

    (hue * 60.0, saturation, lightness)
}

fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> Color {
    let hue = hue.rem_euclid(360.0);
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let x = chroma * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = lightness - chroma / 2.0;

    let (r, g, b) = match (hue / 60.0) as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };

    let byte = |value: f32| ((value + m).clamp(0.0, 1.0) * 255.0).round() as u8;

    Color::rgb(byte(r), byte(g), byte(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_round_trips() {
        for color in [Color::rgb(140, 172, 244), Color::rgb(243, 139, 168), Color::rgb(30, 200, 30)] {
            let (h, s, l) = to_hsl(color);
            let back = from_hsl(h, s, l);

            assert!((i32::from(back.red()) - i32::from(color.red())).abs() <= 1);
            assert!((i32::from(back.green()) - i32::from(color.green())).abs() <= 1);
            assert!((i32::from(back.blue()) - i32::from(color.blue())).abs() <= 1);
        }
    }

    #[test]
    fn dark_text_is_lighter_than_background() {
        let colors = from_seed(Color::rgb(200, 80, 90), false, 1.0, 1.0);

        assert!(to_hsl(colors.text).2 > to_hsl(colors.background).2 + 0.5);
    }

    #[test]
    fn light_text_is_darker_than_background() {
        let colors = from_seed(Color::rgb(80, 120, 200), true, 1.0, 1.0);

        assert!(to_hsl(colors.text).2 < to_hsl(colors.background).2 - 0.5);
    }

    // a razão de contraste entre duas cores (WCAG): 4,5 é o mínimo para texto pequeno
    fn ratio(first: Color, second: Color) -> f32 {
        let luminance = |color: Color| {
            let linear = |value: u8| {
                let value = f32::from(value) / 255.0;

                if value <= 0.03928 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
            };

            0.2126 * linear(color.red()) + 0.7152 * linear(color.green()) + 0.0722 * linear(color.blue())
        };

        let (light, dark) = (luminance(first).max(luminance(second)), luminance(first).min(luminance(second)));

        (light + 0.05) / (dark + 0.05)
    }

    #[test]
    fn muted_text_reads_on_a_light_theme() {
        for seed in [Color::rgb(80, 120, 200), Color::rgb(60, 180, 90), Color::rgb(220, 120, 40), Color::rgb(170, 70, 190)] {
            let colors = from_seed(seed, true, 1.0, 1.0);

            assert!(ratio(colors.muted, colors.surface) >= 4.5, "sobre a superfície");
            assert!(ratio(colors.muted, colors.background) >= 4.5, "sobre o fundo");
        }

        let flipped = adjust(PADRAO, true, 1.0, 1.0);

        assert!(ratio(flipped.muted, flipped.surface) >= 4.5, "esquema fixo, sobre a superfície");
    }

    #[test]
    fn light_mode_flips_a_fixed_scheme() {
        let light = adjust(PADRAO, true, 1.0, 1.0);

        assert!(to_hsl(light.background).2 > 0.8);
        assert!(to_hsl(light.text).2 < 0.3);
    }

    #[test]
    fn contrast_spreads_surfaces() {
        let low = adjust(PADRAO, false, 1.0, 0.6);
        let high = adjust(PADRAO, false, 1.0, 1.8);

        assert!(to_hsl(high.hover).2 > to_hsl(low.hover).2);
    }

    #[test]
    fn saturation_zero_is_grey() {
        let grey = adjust(PADRAO, false, 0.0, 1.0);

        assert_eq!(grey.surface.red(), grey.surface.blue());
    }

    #[test]
    fn grey_seed_stays_grey() {
        let colors = from_seed(Color::rgb(128, 128, 128), false, 1.0, 1.0);

        assert_eq!(colors.surface.red(), colors.surface.blue());
    }
}

#[cfg(test)]
mod dominant_tests {
    use super::*;

    #[test]
    fn a_purple_sky_beats_one_orange_streak() {
        let colors = [
            from_hsl(275.0, 0.5, 0.35),
            from_hsl(285.0, 0.45, 0.25),
            from_hsl(265.0, 0.5, 0.45),
            from_hsl(320.0, 0.6, 0.5),
            from_hsl(25.0, 0.95, 0.6),
        ];

        let (hue, _, _) = to_hsl(dominant_seed(&colors).unwrap());

        assert!((255.0..300.0).contains(&hue), "hue {hue}");
    }

    #[test]
    fn grey_images_have_no_seed() {
        assert!(dominant_seed(&[Color::rgb(90, 90, 90), Color::rgb(10, 10, 10)]).is_none());
    }
}
