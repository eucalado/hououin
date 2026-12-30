// as peças da tela de ajustes: grupos em cartões, linhas, interruptor, controle deslizante,
// escolha, campo de texto e botão
use amane::{
    Weight, Center, Column, End, Padding, Parent, Pointer, Point, Rectangle, Row, ScrollArea, Start, TextInput, Widget,
    children,
};

use std::cell::RefCell;

use crate::hover::Press;
use amane::Service;

use crate::settings::{self, Settings};
use crate::theme;
use crate::views::label;

const GROUP_GAP: f32 = 10.0;
const HEADER: f32 = 34.0;

// quais grupos estão recolhidos fica no estado do shell (mudar lá redesenha a página);
// entrar noutra página abre todos de novo
fn toggle_group(key: &str) {
    crate::state::toggle_group(key);
}

pub const ROW: f32 = 54.0;
const CONTROL: f32 = 28.0;

// uma página sendo montada: as linhas vão para o grupo aberto, e o grupo fechado vira um cartão
pub struct Page {
    pub width: f32,
    cards: Vec<Box<dyn Widget>>,
    rows: Vec<Box<dyn Widget>>,
    group_height: f32,
    // a página (para lembrar quais grupos estão recolhidos) e o título do grupo aberto
    scope: String,
    title: Option<String>,
    collapsed: Vec<String>,
    height: f32,
    // o título e a explicação de cada linha, para a busca
    seen: RefCell<Vec<(String, String)>>,
}

impl Page {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            cards: Vec::new(),
            rows: Vec::new(),
            group_height: 0.0,
            scope: String::new(),
            title: None,
            collapsed: Vec::new(),
            height: 0.0,
            seen: RefCell::new(Vec::new()),
        }
    }

    pub fn scope(&mut self, scope: &str) {
        self.scope = scope.to_string();
    }

    pub fn collapsed(&mut self, collapsed: &[String]) {
        self.collapsed = collapsed.to_vec();
    }

    // abre um grupo com nome: o cartão ganha um cabeçalho que recolhe e abre o conteúdo
    pub fn group(&mut self, title: &str) {
        self.end_group();
        self.title = Some(title.to_string());
    }

    pub fn entries(&self) -> Vec<(String, String)> {
        self.seen.borrow().clone()
    }

    // uma linha no grupo aberto, separada da anterior por um fio
    pub fn row(&mut self, height: f32, row: impl Widget + 'static) {
        if !self.rows.is_empty() {
            self.rows.push(Box::new(separator(self.width)));
            self.group_height += 1.0;
        }

        self.rows.push(Box::new(row));
        self.group_height += height;
    }

    // fecha o grupo aberto num cartão
    pub fn end_group(&mut self) {
        let title = self.title.take();

        if self.rows.is_empty() {
            return;
        }

        let mut rows = std::mem::take(&mut self.rows);
        let mut height = self.group_height;

        if let Some(title) = title {
            let key = format!("{}/{title}", self.scope);
            let collapsed = self.collapsed.contains(&key);

            if collapsed {
                rows.clear();
                height = HEADER;
            } else {
                rows.insert(0, Box::new(separator(self.width)));
                height += HEADER + 1.0;
            }

            rows.insert(0, Box::new(header(self.width, &title, collapsed, key)));
        }

        let card = Rectangle::new()
            .width(self.width)
            .height(height)
            .radius(theme::card_radius())
            .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
            .clip()
            .child(Column::new(rows).width(self.width).height(height));

        self.add_card(height, card);
        self.group_height = 0.0;
    }

    // um cartão com altura própria, como a prévia da paleta
    pub fn card(&mut self, height: f32, card: impl Widget + 'static) {
        self.end_group();
        self.add_card(height, card);
    }

    fn add_card(&mut self, height: f32, card: impl Widget + 'static) {
        if !self.cards.is_empty() {
            self.height += GROUP_GAP;
        }

        self.height += height;
        self.cards.push(Box::new(card));
    }

    // a rolagem fica guardada sob `id`: cada página lembra onde parou
    pub fn finish(mut self, id: &'static str, visible: f32) -> ScrollArea {
        self.end_group();

        let column = Column::new(self.cards)
            .width(self.width)
            .height(self.height.max(1.0))
            .gap(GROUP_GAP);

        ScrollArea::new(id, column).width(self.width).height(visible)
    }
}

// o nome do grupo e uma seta: tocar recolhe ou abre
fn header(width: f32, title: &str, collapsed: bool, key: String) -> Rectangle {
    let arrow = crate::glyph::fa(if collapsed { crate::fa::CHEVRON_DOWN } else { crate::fa::CHEVRON_UP }, 12.0, 7.0, theme::muted());

    Rectangle::new()
        .width(width)
        .height(HEADER)
        .padding(Padding {
            top: 0.0,
            right: 16.0,
            bottom: 0.0,
            left: 16.0,
        })
        .align_child(Start, Center)
        .cursor(Pointer)
        .press(move |_| toggle_group(&key))
        .child(
            Row::new(children![label(title, 13.0).weight(Weight::Bold), Rectangle::new().width(Parent).height(1.0), arrow])
                .gap(12.0)
                .align(Center),
        )
}

fn separator(width: f32) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(1.0)
        .padding(Padding {
            top: 0.0,
            right: 16.0,
            bottom: 0.0,
            left: 16.0,
        })
        .child(Rectangle::new().width(Parent).height(1.0).fill(theme::border()))
}

// o título e a explicação à esquerda, o controle à direita
pub fn line(page: &Page, height: f32, title: &str, detail: &str, control: impl Widget + 'static, control_width: f32) -> Rectangle {
    page.seen.borrow_mut().push((title.to_string(), detail.to_string()));

    let text_width = (page.width - 32.0 - control_width - 12.0).max(80.0);

    let text = Column::new(children![
        Rectangle::new()
            .width(text_width)
            .height(20.0)
            .align_child(Start, Center)
            .child(label(title, 13.0).elide()),
        Rectangle::new()
            .width(text_width)
            .height(16.0)
            .align_child(Start, Center)
            .child(label(detail, 10.0).color(theme::muted()).elide()),
    ]);

    Rectangle::new()
        .width(page.width)
        .height(height)
        .padding(Padding {
            top: 0.0,
            right: 16.0,
            bottom: 0.0,
            left: 16.0,
        })
        .align_child(Start, Center)
        .child(
            Row::new(children![text, Rectangle::new().width(Parent).height(1.0), control])
                .gap(12.0)
                .align(Center),
        )
}

// ---------- interruptor ----------

pub fn switch(page: &mut Page, key: &'static str, title: &str, detail: &str) {
    let on = Settings::read().staged_flag(key);

    let knob = Rectangle::new()
        .width(16.0)
        .height(16.0)
        .radius(8.0)
        .translate(if on { 18.0 } else { 0.0 }, 0.0)
        .fill(if on { theme::on_accent() } else { theme::muted() });

    let track = Rectangle::new()
        .width(40.0)
        .height(22.0)
        .radius(theme::full_radius(22.0))
        .fill(if on { theme::accent() } else { theme::hover() })
        .padding(Padding {
            top: 0.0,
            right: 3.0,
            bottom: 0.0,
            left: 3.0,
        })
        .align_child(Start, Center)
        .child(knob);

    let row = line(page, ROW, title, detail, track, 40.0)
        .radius(theme::button_radius())
        .cursor(Pointer)
        .press(move |_| settings::stage_toggle(key));

    page.row(ROW, row);
}

// ---------- controle deslizante ----------

pub struct Range {
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub label: fn(f32) -> String,
}

pub fn plain(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

pub fn times(value: f32) -> String {
    format!("{value:.1}×")
}

pub fn count(value: f32) -> String {
    format!("{value:.0}")
}

pub fn milliseconds(value: f32) -> String {
    format!("{value:.0} ms")
}

pub fn minutes(value: f32) -> String {
    format!("{value:.0} min")
}

pub fn pixels(value: f32) -> String {
    // somar zero tira o sinal de um "-0"
    format!("{:.0} px", value + 0.0)
}

pub fn seconds(value: f32) -> String {
    format!("{value:.1} s")
}

pub const TRACK: f32 = 150.0;

pub fn slider(page: &mut Page, key: &'static str, title: &str, detail: &str, range: Range) {
    let value = Settings::read().staged_number(key).clamp(range.min, range.max);
    let level = (value - range.min) / (range.max - range.min);

    let track = Rectangle::new()
        .width(TRACK)
        .height(6.0)
        .radius(3.0)
        .fill(theme::hover())
        .align_child(Start, Center)
        .child(Rectangle::new().width((TRACK * level).max(6.0)).height(6.0).radius(3.0).fill(theme::accent()));

    let Range { min, max, step, label: text } = range;

    // a área de arrasto é mais alta que o traço, para ser fácil de pegar
    let drag = Rectangle::new()
        .width(TRACK)
        .height(24.0)
        .cursor(Pointer)
        .on_drag(move |point: Point| {
            let level = (point.x / TRACK).clamp(0.0, 1.0);
            let raw = min + level * (max - min);
            let snapped = (raw / step).round() * step;

            settings::stage(key, trim(snapped.clamp(min, max)));
        })
        .align_child(Start, Center)
        .child(track);

    let number = Rectangle::new()
        .width(56.0)
        .height(20.0)
        .align_child(End, Center)
        .child(label(&text(value), 11.0).color(theme::muted()));

    let control = Row::new(children![drag, number]).gap(8.0).align(Center);

    page.row(ROW, line(page, ROW, title, detail, control, TRACK + 8.0 + 56.0));
}

// 0.30000001 vira 0.3: o que fica guardado no arquivo é legível
pub fn trim(value: f32) -> String {
    let text = format!("{value:.3}");

    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

// ---------- escolha ----------

pub fn choice(page: &mut Page, key: &'static str, title: &str, detail: &str, options: &[(&str, &str)]) {
    let current = Settings::read().staged(key).to_string();

    let chips: Vec<Box<dyn Widget>> = options
        .iter()
        .map(|&(value, name)| {
            let selected = current == value;
            let value = value.to_string();
            let width = chip_width(&crate::lang::tr(name));

            Box::new(
                Rectangle::new()
                    .width(width)
                    .height(CONTROL)
                    .radius(CONTROL / 2.0)
                    .fill(if selected { theme::accent() } else { theme::hover() })
                    .cursor(Pointer)
                    .press_over(if selected { theme::accent() } else { theme::hover() }, move |_| settings::stage(key, &value))
                    .align_child(Center, Center)
                    .child(label(name, 11.0).color(if selected { theme::on_accent() } else { theme::text() })),
            ) as Box<dyn Widget>
        })
        .collect();

    let total: f32 = options.iter().map(|(_, name)| chip_width(&crate::lang::tr(name))).sum::<f32>() + 4.0 * (options.len() as f32 - 1.0);

    // muitas opções não cabem ao lado do título: vão para linhas embaixo, quantas forem precisas
    if total > 280.0 {
        let room = page.width - 32.0;

        let mut lines: Vec<Vec<Box<dyn Widget>>> = vec![Vec::new()];
        let mut used = 0.0;

        for (chip, &(_, name)) in chips.into_iter().zip(options) {
            let width = chip_width(&crate::lang::tr(name));

            if used > 0.0 && used + width > room {
                lines.push(Vec::new());
                used = 0.0;
            }

            used += width + 4.0;
            if let Some(line) = lines.last_mut() { line.push(chip) }
        }

        let count = lines.len() as f32;
        let block = count * (CONTROL + 4.0) + 6.0;
        let height = ROW - 6.0 + block;

        let head = line(page, ROW - 6.0, title, detail, Rectangle::new().width(1.0).height(1.0), 1.0);

        let rows: Vec<Box<dyn Widget>> = lines
            .into_iter()
            .map(|chips| Box::new(Row::new(chips).gap(4.0).align(Center)) as Box<dyn Widget>)
            .collect();

        let row = Rectangle::new().width(page.width).height(height).child(Column::new(children![
            head,
            Rectangle::new()
                .width(page.width)
                .height(block)
                .padding(Padding {
                    top: 0.0,
                    right: 16.0,
                    bottom: 0.0,
                    left: 16.0,
                })
                .align_child(Start, Start)
                .child(Column::new(rows).gap(4.0)),
        ]));

        page.row(height, row);

        return;
    }

    let chips = Row::new(chips).gap(4.0).align(Center);

    page.row(ROW, line(page, ROW, title, detail, chips, total));
}

// uma lista retrátil: o botão mostra a escolha atual e, aberto, as opções aparecem em linhas logo abaixo
pub fn dropdown(page: &mut Page, key: &'static str, title: &str, detail: &str, options: &[(String, String)]) {
    const WIDTH: f32 = 210.0;
    const OPTION: f32 = 30.0;

    let current = Settings::read().staged(key).to_string();
    let id = format!("{}/lista/{key}", page.scope);
    let open = page.collapsed.contains(&id);

    let name = options.iter().find(|(value, _)| *value == current).map_or_else(|| current.clone(), |(_, name)| name.clone());

    let arrow = crate::glyph::fa(if open { crate::fa::CHEVRON_UP } else { crate::fa::CHEVRON_DOWN }, 12.0, 7.0, theme::muted());

    let toggle = id.clone();

    let button = Rectangle::new()
        .width(WIDTH)
        .height(CONTROL)
        .radius(CONTROL / 2.0)
        .fill(theme::hover())
        .cursor(Pointer)
        .press_over(theme::hover(), move |_| toggle_group(&toggle))
        .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 14.0 })
        .align_child(Start, Center)
        .child(Row::new(children![
            Rectangle::new().width(WIDTH - 52.0).height(CONTROL).align_child(Start, Center).child(label(&name, 11.0).elide()),
            arrow,
        ]).gap(8.0).align(Center));

    page.row(ROW, line(page, ROW, title, detail, button, WIDTH));

    if !open {
        return;
    }

    for (value, name) in options {
        let selected = *value == current;
        let value = value.clone();
        let close = id.clone();
        let fill = if selected { theme::with_opacity(theme::accent(), 0.28) } else { theme::with_opacity(theme::hover(), 0.0) };

        let row = Rectangle::new()
            .width(page.width)
            .height(OPTION)
            .fill(fill)
            .cursor(Pointer)
            .press_over(theme::hover(), move |_| {
                settings::stage(key, &value);
                toggle_group(&close);
            })
            .padding(Padding { top: 0.0, right: 16.0, bottom: 0.0, left: 32.0 })
            .align_child(Start, Center)
            .child(label(name, 11.0).elide());

        page.row(OPTION, row);
    }
}

fn chip_width(name: &str) -> f32 {
    (name.chars().count() as f32 * 6.4 + 22.0).max(44.0)
}

// ---------- acentos: bolinhas de cor ----------

pub fn swatches(page: &mut Page, key: &'static str, title: &str, detail: &str, options: &[(&'static str, &'static str, &'static str)]) {
    let current = Settings::read().staged(key).to_string();

    let dots: Vec<Box<dyn Widget>> = options
        .iter()
        .map(|&(_, _, hex)| {
            let selected = current.eq_ignore_ascii_case(hex);
            let color = amane::Color::from(hex);

            // a bolinha escolhida ganha um anel
            Box::new(
                Rectangle::new()
                    .width(24.0)
                    .height(24.0)
                    .radius(theme::full_radius(24.0))
                    .border(2.0, if selected { theme::text() } else { theme::with_opacity(theme::text(), 0.0) })
                    .cursor(Pointer)
                    .press(move |_| settings::stage(key, hex))
                    .align_child(Center, Center)
                    .child(Rectangle::new().width(16.0).height(16.0).radius(8.0).fill(color)),
            ) as Box<dyn Widget>
        })
        .collect();

    let total = options.len() as f32 * 24.0 + 4.0 * (options.len() as f32 - 1.0);

    page.row(ROW, line(page, ROW, title, detail, Row::new(dots).gap(4.0).align(Center), total));
}

// ---------- campo de texto ----------

const FIELD: f32 = 220.0;

// o campo tem o nome da chave; mostra o rascunho (veja `fill`)
pub fn field(page: &mut Page, key: &'static str, title: &str, detail: &str, hint: &str) {
    let input = TextInput::new(key)
        .size(12.0)
        .color(theme::text())
        .placeholder(crate::lang::tr(hint))
        .on_change(move |text| settings::stage(key, text));

    page.row(ROW, line(page, ROW, title, detail, field_box(input, FIELD), FIELD));
}

pub fn field_box(input: TextInput, width: f32) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(CONTROL + 2.0)
        .radius(theme::full_radius(CONTROL + 2.0))
        .fill(theme::hover())
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        })
        .align_child(Start, Center)
        .child(input)
}

// as chaves digitadas: os campos mostram o rascunho, não o que foi digitado antes de descartar
pub const TYPED: [&str; 8] = ["user_name", "user_photo", "weather_place", "weather_latitude", "weather_longitude", "custom_name", "notify_dnd_from", "notify_dnd_to"];

pub fn fill() {
    let settings = Settings::read();

    for key in TYPED {
        TextInput::set_text(key, settings.staged(key));
    }
}

// ---------- botão ----------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Plain,
    Accent,
    Danger,
}

pub fn button(text: &str, style: Style, action: impl Fn() + 'static) -> Rectangle {
    let (fill, color) = match style {
        Style::Plain => (theme::hover(), theme::text()),
        Style::Accent => (theme::accent(), theme::on_accent()),
        Style::Danger => (theme::urgent(), theme::on_accent()),
    };

    Rectangle::new()
        .width(button_width(&crate::lang::tr(text)))
        .height(CONTROL)
        .radius(CONTROL / 2.0)
        .fill(fill)
        .cursor(Pointer)
        .press_over(fill, move |_| action())
        .align_child(Center, Center)
        .child(label(text, 11.0).color(color))
}

pub fn button_width(text: &str) -> f32 {
    (text.chars().count() as f32 * 6.4 + 28.0).max(64.0)
}

// uma linha só com título, explicação e um botão
pub fn action(page: &mut Page, title: &str, detail: &str, text: &str, style: Style, on_click: impl Fn() + 'static) {
    let control = button(text, style, on_click);

    page.row(ROW, line(page, ROW, title, detail, control, button_width(&crate::lang::tr(text))));
}

// uma linha só de informação, com o valor à direita
pub fn info(page: &mut Page, title: &str, detail: &str, value: &str) {
    let control = Rectangle::new()
        .width(150.0)
        .height(20.0)
        .align_child(End, Center)
        .child(label(value, 12.0).color(theme::muted()).elide());

    page.row(ROW, line(page, ROW, title, detail, control, 150.0));
}
