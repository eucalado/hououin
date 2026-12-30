// o guia de boas-vindas: um cartão no meio da tela, com fundo escurecido, passo a passo
use amane::{Center, Color, Column, Padding, Parent, Rectangle, Row, Service, Start, Weight, Widget, children};

use crate::fa;
use crate::glyph;
use crate::hello::{self, Check, Hello, Level, Step};
use crate::lang::english;
use crate::liquid;
use crate::settings::Settings;
use crate::theme;
use crate::views::label;
use crate::views::settings::{Style, button};

const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 504.0;
const PAD: f32 = 28.0;
const BODY: f32 = 350.0;
const INNER: f32 = WIDTH - 2.0 * PAD;

// quebra o texto em até `lines` linhas de `max` letras, sem partir palavra; o que passa vira reticências
pub fn wrap(text: &str, max: usize, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();

    for word in text.split_whitespace() {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > max {
            out.push(std::mem::take(&mut current));
        }

        if !current.is_empty() {
            current.push(' ');
        }

        current.push_str(word);
    }

    if !current.is_empty() {
        out.push(current);
    }

    if out.len() > lines {
        out.truncate(lines);

        if let Some(last) = out.last_mut() {
            let keep: String = last.chars().take(max.saturating_sub(1)).collect();

            *last = format!("{}…", keep.trim_end());
        }
    }

    out
}

fn paragraph(text: &str, max: usize, lines: usize, size: f32, muted: bool) -> Column {
    let rows: Vec<Box<dyn Widget>> = wrap(&crate::lang::tr(text), max, lines)
        .into_iter()
        .map(|line| {
            let text = label(&line, size).color(if muted { theme::muted() } else { theme::text() });

            Box::new(Rectangle::new().width(INNER).height(size + 8.0).align_child(Start, Center).child(text)) as Box<dyn Widget>
        })
        .collect();

    Column::new(rows)
}

fn title(text: &str, size: f32) -> Rectangle {
    Rectangle::new().width(INNER).height(size + 10.0).align_child(Start, Center).child(label(text, size).weight(Weight::Bold))
}

fn spacer(height: f32) -> Rectangle {
    Rectangle::new().width(1.0).height(height)
}

// ---------- os passos ----------

fn welcome() -> Column {
    let language = Settings::read().text("language").to_string();
    let english = if language == "auto" { english() } else { language == "en" };

    let pick = |text: &str, choice: &'static str, active: bool| button(text, if active { Style::Accent } else { Style::Plain }, move || hello::set_language(choice));

    Column::new(children![
        Rectangle::new().width(INNER).height(44.0).align_child(Start, Center).child(glyph::fa(fa::ROCKET, 30.0, 30.0, theme::accent())),
        title("Olá! Vamos deixar o hououin pronto", 22.0),
        spacer(8.0),
        paragraph("Este guia rápido confere se o sistema está pronto para o shell e sugere os atalhos de teclado. Nada é alterado sem você pedir, e dá para reabri-lo depois em Ajustes, Sobre.", 82, 3, 13.0, false),
        spacer(18.0),
        Rectangle::new().width(INNER).height(18.0).align_child(Start, Center).child(label("Idioma", 11.0).color(theme::muted())),
        Row::new(children![pick("Português", "pt", !english), pick("English", "en", english)]).gap(8.0),
    ])
}

fn mark(level: Level) -> Rectangle {
    let (icon, color) = match level {
        Level::Ok => (fa::CHECK, theme::accent()),
        Level::Warn => (fa::TRIANGLE_EXCLAMATION, theme::sun()),
    };

    Rectangle::new()
        .width(26.0)
        .height(26.0)
        .radius(13.0)
        .fill(theme::chip_shell(theme::surface()))
        .border(theme::outline_width(), theme::outline())
        .align_child(Center, Center)
        .child(glyph::fa(icon, 12.0, 12.0, color))
}

fn check_row(check: &Check) -> Rectangle {
    let has_command = check.command.is_some();
    let detail = wrap(&check.detail, if has_command { 70 } else { 88 }, 2);

    let mut lines: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(Parent).height(18.0).align_child(Start, Center).child(label(check.title, 12.0).weight(Weight::Bold)))];

    for line in detail {
        lines.push(Box::new(Rectangle::new().width(Parent).height(14.0).align_child(Start, Center).child(label(&line, 10.0).color(theme::muted()))));
    }

    let mut row: Vec<Box<dyn Widget>> = vec![Box::new(mark(check.level)), Box::new(Column::new(lines).width(Parent))];

    if let Some(command) = check.command.clone() {
        row.push(Box::new(button("Copiar comando", Style::Plain, move || crate::clipboard::copy(&command))));
    }

    Rectangle::new().width(INNER).height(52.0).align_child(Start, Center).child(Row::new(row).gap(12.0).align(Center))
}

fn checks(hello: &Hello) -> Column {
    let (ok, warn) = hello::summary(&hello.checks);

    let status = if hello.scanning {
        crate::lang::tr("Verificando…").into_owned()
    } else if hello.checks.is_empty() {
        String::new()
    } else {
        format!("{ok} {} · {warn} {}", crate::lang::tr("ok"), crate::lang::tr("pedem atenção"))
    };

    let head = Rectangle::new().width(INNER).height(30.0).align_child(Start, Center).child(
        Row::new(children![
            Rectangle::new().width(INNER - 150.0).height(20.0).align_child(Start, Center).child(label(&status, 11.0).color(theme::muted())),
            button("Verificar de novo", Style::Plain, hello::rescan),
        ])
        .gap(8.0)
        .align(Center),
    );

    let mut rows: Vec<Box<dyn Widget>> = vec![Box::new(head)];

    for check in &hello.checks {
        rows.push(Box::new(check_row(check)));
    }

    Column::new(rows)
}

fn key_cell(chord: &str, command: &str) -> Rectangle {
    let chip = Rectangle::new()
        .width(150.0)
        .height(18.0)
        .radius(9.0)
        .fill(theme::hover())
        .align_child(Center, Center)
        .child(label(chord, 10.0));

    Rectangle::new()
        .width(INNER / 2.0 - 6.0)
        .height(22.0)
        .align_child(Start, Center)
        .child(Row::new(children![chip, label(command, 11.0).elide()]).gap(8.0).align(Center))
}

fn keys(hello: &Hello) -> Column {
    let half = hello::KEYS.len().div_ceil(2);

    let column = |range: std::ops::Range<usize>| {
        Column::new(hello::KEYS[range].iter().map(|(chord, _, what)| Box::new(key_cell(chord, what)) as Box<dyn Widget>).collect::<Vec<_>>())
    };

    let mut rows: Vec<Box<dyn Widget>> = vec![
        Box::new(paragraph("Sugestões para o Umbriel. O hououin grava um arquivo só dele e você o inclui no seu config.toml; o seu arquivo não é tocado.", 84, 2, 11.0, true)),
        Box::new(spacer(6.0)),
        Box::new(Row::new(children![column(0..half), column(half..hello::KEYS.len())]).gap(12.0)),
        Box::new(spacer(12.0)),
        Box::new(Row::new(children![
            button("Gerar arquivo", Style::Accent, hello::write_keybinds),
            button("Copiar linha do include", Style::Plain, || crate::clipboard::copy(&hello::include_line())),
        ])
        .gap(8.0)),
        Box::new(spacer(8.0)),
    ];

    if let Some(note) = &hello.keys_note {
        rows.push(Box::new(paragraph(note, 84, 2, 10.0, true)));
    }

    Column::new(rows)
}

fn done() -> Column {
    Column::new(children![
        Rectangle::new().width(INNER).height(44.0).align_child(Start, Center).child(glyph::fa(fa::CHECK, 30.0, 30.0, theme::accent())),
        title("Tudo pronto", 22.0),
        spacer(8.0),
        paragraph("Um clique direito na área de trabalho abre o menu rápido: lançar app, papel de parede, tema, central de controle e ajustes.", 82, 2, 13.0, false),
        spacer(8.0),
        paragraph("Este guia fica em Ajustes, Sobre, e abre com amane ipc call hello. O README tem a lista completa de comandos.", 82, 2, 13.0, false),
    ])
}

// ---------- o cartão ----------

fn heading(step: Step) -> (&'static str, &'static str) {
    match step {
        Step::Welcome => ("Boas-vindas", "Primeiros passos"),
        Step::Checks => ("Verificação do sistema", "O que o shell achou por aqui"),
        Step::Keys => ("Atalhos de teclado", "Os comandos do shell, prontos para ligar às suas teclas"),
        Step::Done => ("Concluído", "O guia terminou"),
    }
}

fn dots(current: usize) -> Row {
    Row::new(
        (0..Step::ALL.len())
            .map(|index| {
                let on = index == current;

                Box::new(Rectangle::new().width(if on { 18.0 } else { 6.0 }).height(6.0).radius(3.0).fill(if on { theme::accent() } else { theme::hover() })) as Box<dyn Widget>
            })
            .collect::<Vec<_>>(),
    )
    .gap(5.0)
    .align(Center)
}

fn footer(step: Step) -> Rectangle {
    let first = step == Step::Welcome;
    let last = step == Step::Done;

    let mut right: Vec<Box<dyn Widget>> = Vec::new();

    if !first {
        right.push(Box::new(button("Voltar", Style::Plain, hello::back)));
    }

    right.push(Box::new(button(
        if last {
            "Concluir"
        } else if first {
            "Começar"
        } else {
            "Avançar"
        },
        Style::Accent,
        hello::next,
    )));

    let left: Box<dyn Widget> = if last { Box::new(Rectangle::new().width(80.0).height(1.0)) } else { Box::new(button("Agora não", Style::Plain, hello::close)) };

    Rectangle::new().width(INNER).height(40.0).align_child(Start, Center).child(
        Row::new(vec![
            left,
            Box::new(Rectangle::new().width(Parent).height(1.0)),
            Box::new(dots(step.index())),
            Box::new(Rectangle::new().width(Parent).height(1.0)),
            Box::new(Row::new(right).gap(8.0)),
        ])
        .align(Center),
    )
}

pub fn card(hello: &Hello) -> Rectangle {
    let step = hello.step;
    let opened = hello.opened();
    let (name, subtitle) = heading(step);

    let body = match step {
        Step::Welcome => welcome(),
        Step::Checks => checks(hello),
        Step::Keys => keys(hello),
        Step::Done => done(),
    };

    let head = Column::new(children![
        Rectangle::new().width(INNER).height(22.0).align_child(Start, Center).child(label(name, 12.0).color(theme::accent())),
        Rectangle::new().width(INNER).height(18.0).align_child(Start, Center).child(label(subtitle, 11.0).color(theme::muted())),
    ]);

    let content = Rectangle::new()
        .width(WIDTH)
        .height(HEIGHT)
        .radius(theme::panel_radius())
        .clip()
        .padding(Padding { top: PAD, right: PAD, bottom: PAD, left: PAD })
        .child(Column::new(vec![
            Box::new(head) as Box<dyn Widget>,
            Box::new(spacer(10.0)),
            Box::new(Rectangle::new().width(INNER).height(BODY).clip().child(body)),
            Box::new(footer(step)),
        ]));

    // o fundo, a borda e a sombra são os mesmos da pílula e dos menus
    let card = liquid::card(WIDTH, HEIGHT, theme::panel_radius(), content)
        .opacity((opened * 1.6).min(1.0))
        .scale(0.94 + 0.06 * opened)
        .translate(0.0, 14.0 * (1.0 - opened))
        .on_click(|_| {});

    // o fundo escurece enquanto o cartão aparece; clicar nele não fecha (é um guia, não um menu)
    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .fill(theme::with_opacity(Color::rgb(0, 0, 0), 0.4 * opened))
        .on_click(|_| {})
        .align_child(Center, Center)
        .child(card)
}
