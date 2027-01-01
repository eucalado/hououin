// o guia de boas-vindas: uma janela comum, que se move, flutua ou vai para o tiling como qualquer outra.
// O conteúdo se ajusta ao tamanho que o compositor der e rola com a roda do mouse quando não cabe
use amane::{Center, Column, Padding, Parent, Rectangle, Row, Service, Start, Weight, Widget, Window, children};

use crate::fa;
use crate::hover::Press;
use crate::glyph;
use crate::hello::{self, Hello, Level, Step};
use crate::lang::english;
use crate::settings::Settings;
use crate::theme;
use crate::views::label;
use crate::views::settings::{Style, button};

// o tamanho em que a janela abre (ela pode ser redimensionada depois)
const WIDTH: f32 = 680.0;
const HEIGHT: f32 = 560.0;
const PAD: f32 = 24.0;
const HEAD: f32 = 40.0;
const FOOT: f32 = 40.0;
const GAP: f32 = 12.0;

pub fn window() -> Window {
    crate::typography::enter(crate::typography::Surface::Menus);

    let hello = Hello::read();

    Window::new().title(&format!("hououin · {}", crate::lang::tr("Boas-vindas"))).size(WIDTH, HEIGHT).on_key(hello::key).child(content(&hello))
}

// ---------- uma página: uma pilha de itens com a altura somada ----------

struct Page {
    width: f32,
    items: Vec<Box<dyn Widget>>,
    height: f32,
}

impl Page {
    fn new(width: f32) -> Self {
        Self { width, items: Vec::new(), height: 0.0 }
    }

    fn push(&mut self, item: impl Widget + 'static, height: f32) {
        self.items.push(Box::new(item));
        self.height += height;
    }

    fn gap(&mut self, height: f32) {
        self.push(Rectangle::new().width(1.0).height(height), height);
    }

    // um texto que quebra na largura da janela
    fn text(&mut self, text: &str, size: f32, muted: bool) {
        let line = label(text, size).wrap().color(if muted { theme::muted() } else { theme::text() });
        let height = line.height_in(self.width);

        self.push(Rectangle::new().width(self.width).height(height).child(line), height);
    }

    fn heading(&mut self, text: &str, size: f32) {
        let line = label(text, size).weight(Weight::Bold).wrap();
        let height = line.height_in(self.width);

        self.push(Rectangle::new().width(self.width).height(height).child(line), height);
    }

    // um comando para copiar: as linhas à esquerda, o botão à direita
    fn command(&mut self, lines: &[&str], copy: &str) {
        let copy = copy.to_string();
        let action = button("Copiar", Style::Plain, move || crate::clipboard::copy(&copy));
        let button_width = crate::views::settings::button_width(&crate::lang::tr("Copiar"));
        let text_width = (self.width - 2.0 * 12.0 - button_width - 10.0).max(60.0);

        let mut height = 0.0;
        let mut rows: Vec<Box<dyn Widget>> = Vec::new();

        for line in lines {
            let text = crate::typography::styled(line, 11.0).wrap().color(theme::text());
            let tall = text.height_in(text_width);

            height += tall + 2.0;
            rows.push(Box::new(Rectangle::new().width(text_width).height(tall + 2.0).child(text)));
        }

        let total = (height + 2.0 * 10.0).max(CONTROL_MIN);

        let body = Rectangle::new()
            .width(self.width)
            .height(total)
            .radius(theme::button_radius())
            .fill(theme::hover())
            .padding(Padding { top: 10.0, right: 12.0, bottom: 10.0, left: 12.0 })
            .child(Row::new(vec![Box::new(Column::new(rows)) as Box<dyn Widget>, Box::new(Rectangle::new().width(10.0).height(1.0)), Box::new(action)]));

        self.push(body, total);
    }

    fn widget(&mut self, item: impl Widget + 'static, height: f32) {
        self.push(item, height);
    }
}

// a altura mínima de uma caixa de comando: cabe o botão
const CONTROL_MIN: f32 = 44.0;

// ---------- peças ----------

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

// o que a verificação achou desta página, com a marca e o botão de verificar de novo
fn status(page: &mut Page, hello: &Hello) {
    let Some(check) = hello.step.check().and_then(|index| hello.checks.get(index)) else {
        let text = if hello.scanning { "Verificando…" } else { "Ainda não verifiquei." };

        page.text(text, 12.0, true);
        page.gap(6.0);
        rescan_button(page);

        return;
    };

    let text_width = page.width - 26.0 - 12.0;
    let detail = label(&check.detail, 11.0).wrap().color(theme::muted());
    let detail_height = detail.height_in(text_width);
    let height = (20.0 + detail_height).max(26.0);

    let words = Column::new(vec![
        Box::new(Rectangle::new().width(text_width).height(20.0).child(label(check.title, 12.0).weight(Weight::Bold))) as Box<dyn Widget>,
        Box::new(Rectangle::new().width(text_width).height(detail_height).child(detail)),
    ]);

    page.widget(Rectangle::new().width(page.width).height(height).child(Row::new(vec![Box::new(mark(check.level)) as Box<dyn Widget>, Box::new(Rectangle::new().width(12.0).height(1.0)), Box::new(words)])), height);
    page.gap(8.0);

    if hello.scanning {
        page.text("Verificando…", 11.0, true);
    } else {
        rescan_button(page);
    }
}

fn rescan_button(page: &mut Page) {
    page.widget(button("Verificar de novo", Style::Plain, hello::rescan), 30.0);
}

fn ok(hello: &Hello) -> bool {
    hello.step.check().and_then(|index| hello.checks.get(index)).is_some_and(|check| check.level == Level::Ok)
}

// uma linha de lista: marca pequena, nome e para que serve
fn item(page: &mut Page, present: bool, name: &str, use_: &str) {
    let (icon, color) = if present { (fa::CHECK, theme::accent()) } else { (fa::TRIANGLE_EXCLAMATION, theme::sun()) };

    let row = Row::new(children![
        Rectangle::new().width(18.0).height(18.0).align_child(Center, Center).child(glyph::fa(icon, 11.0, 11.0, color)),
        label(name, 12.0).weight(Weight::Bold),
        label(&format!("· {}", crate::lang::tr(use_)), 11.0).color(theme::muted()).elide(),
    ])
    .gap(8.0)
    .align(Center);

    page.widget(Rectangle::new().width(page.width).height(24.0).align_child(Start, Center).child(row), 24.0);
}

// um interruptor de uma linha, que age na hora (sem o rascunho dos ajustes)
fn toggle(page: &mut Page, on: bool, title: &str, detail: &str, action: fn()) {
    let knob = Rectangle::new().width(16.0).height(16.0).radius(8.0).translate(if on { 18.0 } else { 0.0 }, 0.0).fill(if on { theme::on_accent() } else { theme::muted() });

    let track = Rectangle::new()
        .width(40.0)
        .height(22.0)
        .radius(theme::full_radius(22.0))
        .fill(if on { theme::accent() } else { theme::hover() })
        .padding(Padding { top: 0.0, right: 3.0, bottom: 0.0, left: 3.0 })
        .align_child(Start, Center)
        .child(knob);

    let text_width = page.width - 40.0 - 2.0 * 14.0 - 12.0;
    let detail = label(detail, 11.0).wrap().color(theme::muted());
    let detail_height = detail.height_in(text_width);
    let height = (20.0 + detail_height + 2.0 * 10.0).max(52.0);

    let words = Column::new(vec![
        Box::new(Rectangle::new().width(text_width).height(20.0).child(label(title, 12.0).weight(Weight::Bold))) as Box<dyn Widget>,
        Box::new(Rectangle::new().width(text_width).height(detail_height).child(detail)),
    ]);

    let row = Rectangle::new()
        .width(page.width)
        .height(height)
        .radius(theme::button_radius())
        .fill(theme::hover())
        .cursor(amane::Pointer)
        .press(move |_| action())
        .padding(Padding { top: 10.0, right: 14.0, bottom: 10.0, left: 14.0 })
        .align_child(Start, Center)
        .child(Row::new(vec![Box::new(words) as Box<dyn Widget>, Box::new(Rectangle::new().width(12.0).height(1.0)), Box::new(track)]).align(Center));

    page.widget(row, height);
}

// ---------- os passos ----------

fn welcome(page: &mut Page) {
    let language = Settings::read().text("language").to_string();
    let english = if language == "auto" { english() } else { language == "en" };

    let pick = |text: &str, choice: &'static str, active: bool| button(text, if active { Style::Accent } else { Style::Plain }, move || hello::set_language(choice));

    page.widget(Rectangle::new().width(page.width).height(44.0).align_child(Start, Center).child(glyph::fa(fa::ROCKET, 30.0, 30.0, theme::accent())), 44.0);
    page.heading("Olá! Vamos deixar o hououin pronto", 20.0);
    page.gap(8.0);
    page.text("Este guia confere, uma página por vez, se o sistema está pronto para o shell, diz o que fazer quando algo falta e sugere os atalhos de teclado. Nada é alterado sem você pedir, e dá para reabri-lo depois em Ajustes, Sobre.", 13.0, false);
    page.gap(8.0);
    page.text("Ele é uma janela comum: mova, flutue ou encaixe-a ao lado de outras (no tiling) para fazer as mudanças enquanto confere.", 13.0, false);
    page.gap(16.0);
    page.text("Idioma", 11.0, true);
    page.gap(4.0);
    page.widget(Row::new(children![pick("Português", "pt", !english), pick("English", "en", english)]).gap(8.0), 30.0);
}

fn compositor(page: &mut Page, hello: &Hello) {
    status(page, hello);
    page.gap(16.0);

    if ok(hello) {
        page.text("Nada a fazer aqui.", 12.0, true);

        return;
    }

    page.heading("Como instalar o Umbriel", 13.0);
    page.gap(8.0);
    page.text("Arch Linux (repositório oficial):", 11.0, true);
    page.gap(4.0);
    page.command(&[hello::UMBRIEL_ARCH], hello::UMBRIEL_ARCH);
    page.gap(10.0);
    page.text("Versão de desenvolvimento (AUR):", 11.0, true);
    page.gap(4.0);
    page.command(&[hello::UMBRIEL_AUR], hello::UMBRIEL_AUR);
    page.gap(10.0);
    page.text("Pelo repositório git (precisa de compilador C++23, Meson, Ninja, just e libxkbcommon 1.10 ou mais nova; a lista completa está no PACKAGING.md do repositório):", 11.0, true);
    page.gap(4.0);
    page.command(&hello::UMBRIEL_GIT, &hello::UMBRIEL_GIT.join("\n"));
    page.gap(10.0);
    page.text("Depois de instalar, escolha a sessão do Umbriel na tela de login e entre de novo. Passo a passo: docs.noctalia.dev/umbriel/installation", 11.0, true);
}

fn notifications(page: &mut Page, hello: &Hello) {
    status(page, hello);
    page.gap(16.0);

    let Some(check) = hello.step.check().and_then(|index| hello.checks.get(index)) else {
        return;
    };

    if check.level == Level::Ok {
        page.text("Nada a fazer aqui.", 12.0, true);

        return;
    }

    match &check.command {
        Some(command) => {
            page.text("Só um programa por vez pode receber as notificações. Feche o outro para elas aparecerem no hououin; o comando abaixo o fecha desta vez. Para ele não voltar, tire-o da inicialização da sua sessão.", 11.0, true);
            page.gap(8.0);
            page.command(&[command], command);
            page.gap(8.0);
            page.text("Depois de fechá-lo, clique em Verificar de novo.", 11.0, true);
        }
        None => {
            page.text("Se ninguém aparece como dono, o servidor de notificações do hououin pode não ter subido. O motivo costuma estar no log: ~/.local/state/hououin/hououin.log", 11.0, true);
        }
    }
}

fn polkit(page: &mut Page, hello: &Hello) {
    status(page, hello);
    page.gap(16.0);

    let on = Settings::read().flag("polkit_agent");

    toggle(page, on, "Agente de senha do hououin", if on { "Ligado: o hououin pede a senha numa janela do shell." } else { "Desligado (é o padrão)." }, hello::toggle_polkit);
    page.gap(12.0);
    page.text("Ele vem desligado para não disputar o lugar com outro agente (o do Noctalia ou o polkit-gnome, por exemplo). Sem nenhum agente, programas que pedem senha de administrador (pkexec, gerenciadores de pacote, montar discos) falham.", 11.0, true);
    page.gap(8.0);
    page.text("Se já houver outro agente ativo, feche-o antes de ligar este. Você pode mudar isso a qualquer hora em Ajustes, Comportamento, Agente polkit.", 11.0, true);
}

fn programs(page: &mut Page, hello: &Hello) {
    status(page, hello);
    page.gap(16.0);

    let missing = hello.facts.as_ref().map(|facts| facts.missing_programs.clone()).unwrap_or_default();

    if hello.facts.is_some() {
        for (program, use_) in hello::PROGRAMS {
            item(page, !missing.iter().any(|(name, _)| *name == program), program, use_);
        }
    }

    let Some(command) = hello::programs_command(&missing) else {
        return;
    };

    page.gap(12.0);
    page.text("Para instalar os que faltam no Arch Linux:", 11.0, true);
    page.gap(4.0);
    page.command(&[&command], &command);
    page.gap(8.0);
    page.text("Em outras distribuições, procure os pacotes equivalentes. Todos são opcionais: cada um só liga uma função. Depois de instalar, clique em Verificar de novo.", 11.0, true);
}

fn services(page: &mut Page, hello: &Hello) {
    status(page, hello);
    page.gap(16.0);

    let missing = hello.facts.as_ref().map(|facts| facts.missing_services.clone()).unwrap_or_default();

    if hello.facts.is_some() {
        for (service, use_) in hello::SERVICES {
            item(page, !missing.iter().any(|(name, _)| *name == service), service, use_);
        }
    }

    let commands = hello::services_commands(&missing);

    if commands.is_empty() {
        return;
    }

    let lines: Vec<&str> = commands.iter().map(String::as_str).collect();

    page.gap(12.0);
    page.text("Para instalar e ligar os que faltam no Arch Linux:", 11.0, true);
    page.gap(4.0);
    page.command(&lines, &commands.join("\n"));
    page.gap(8.0);
    page.text("Sem eles o shell continua funcionando, só que a parte correspondente fica vazia. Depois de instalar, clique em Verificar de novo.", 11.0, true);
}

fn key_cell(chord: &str, command: &str, width: f32) -> Rectangle {
    let chip = Rectangle::new().width(150.0).height(18.0).radius(9.0).fill(theme::hover()).align_child(Center, Center).child(label(chord, 10.0));

    Rectangle::new().width(width).height(22.0).align_child(Start, Center).child(Row::new(children![chip, label(command, 11.0).elide()]).gap(8.0).align(Center))
}

fn keys(page: &mut Page, hello: &Hello) {
    page.text("Sugestões para o Umbriel. O hououin grava um arquivo só dele e você o inclui no seu config.toml; o seu arquivo não é tocado.", 11.0, true);
    page.gap(8.0);

    // em duas colunas quando a janela é larga; numa só quando é estreita
    let two = page.width >= 560.0;
    let cell = if two { page.width / 2.0 - 6.0 } else { page.width };

    if two {
        let half = hello::KEYS.len().div_ceil(2);

        let column = |range: std::ops::Range<usize>| Column::new(hello::KEYS[range].iter().map(|(chord, _, what)| Box::new(key_cell(chord, what, cell)) as Box<dyn Widget>).collect::<Vec<_>>());

        page.widget(Row::new(children![column(0..half), column(half..hello::KEYS.len())]).gap(12.0), half as f32 * 22.0);
    } else {
        for (chord, _, what) in hello::KEYS {
            page.widget(key_cell(chord, what, cell), 22.0);
        }
    }

    page.gap(12.0);
    page.widget(
        Row::new(children![
            button("Gerar arquivo", Style::Accent, hello::write_keybinds),
            button("Copiar linha do include", Style::Plain, || crate::clipboard::copy(&hello::include_line())),
        ])
        .gap(8.0),
        30.0,
    );

    if let Some(note) = &hello.keys_note {
        page.gap(8.0);
        page.text(note, 10.0, true);
    }
}

fn done(page: &mut Page, hello: &Hello) {
    page.widget(Rectangle::new().width(page.width).height(44.0).align_child(Start, Center).child(glyph::fa(fa::CHECK, 30.0, 30.0, theme::accent())), 44.0);
    page.heading("Tudo pronto", 20.0);
    page.gap(8.0);

    if !hello.checks.is_empty() {
        let (ok, warn) = hello::summary(&hello.checks);

        page.text(&format!("{ok} {} · {warn} {}", crate::lang::tr("ok"), crate::lang::tr("pedem atenção")), 12.0, true);
        page.gap(8.0);
    }

    page.text("Um clique direito na área de trabalho abre o menu rápido: lançar app, papel de parede, tema, central de controle e ajustes.", 13.0, false);
    page.gap(8.0);
    page.text("Este guia fica em Ajustes, Sobre, e abre com amane ipc call hello. O README tem a lista completa de comandos.", 13.0, false);
}

// ---------- a janela ----------

fn heading(step: Step) -> (&'static str, &'static str) {
    match step {
        Step::Welcome => ("Boas-vindas", "Primeiros passos"),
        Step::Compositor => ("Compositor", "O Umbriel, que o shell usa para os workspaces"),
        Step::Notifications => ("Notificações", "Quem recebe os avisos dos programas"),
        Step::Polkit => ("Agente de senha (polkit)", "Pedir a senha de administrador"),
        Step::Programs => ("Programas de apoio", "Pequenos programas que o shell usa"),
        Step::Services => ("Serviços do sistema", "Rede, bluetooth, bateria e som"),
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

fn footer(step: Step, width: f32) -> Rectangle {
    let first = step == Step::Welcome;
    let last = step == Step::Done;

    let mut right: Vec<Box<dyn Widget>> = Vec::new();

    if !first {
        right.push(Box::new(button("Voltar", Style::Plain, hello::back)));
    }

    right.push(Box::new(button(if last { "Concluir" } else if first { "Começar" } else { "Avançar" }, Style::Accent, hello::next)));

    let left: Box<dyn Widget> = if last { Box::new(Rectangle::new().width(80.0).height(1.0)) } else { Box::new(button("Agora não", Style::Plain, hello::close)) };

    let mut row: Vec<Box<dyn Widget>> = vec![left, Box::new(Rectangle::new().width(Parent).height(1.0))];

    // as bolinhas só cabem numa janela larga
    if width >= 480.0 {
        row.push(Box::new(dots(step.index())));
        row.push(Box::new(Rectangle::new().width(Parent).height(1.0)));
    }

    row.push(Box::new(Row::new(right).gap(8.0)));

    Rectangle::new().width(width).height(FOOT).align_child(Start, Center).child(Row::new(row).align(Center))
}

fn content(hello: &Hello) -> Rectangle {
    let (mut width, mut height) = amane::window_size();

    // antes de o compositor dizer o tamanho
    if width < 1.0 || height < 1.0 {
        (width, height) = (WIDTH, HEIGHT);
    }

    let inner = (width - 2.0 * PAD).max(260.0);
    let body_height = (height - 2.0 * PAD - HEAD - FOOT - 2.0 * GAP).max(80.0);

    let mut page = Page::new(inner);

    match hello.step {
        Step::Welcome => welcome(&mut page),
        Step::Compositor => compositor(&mut page, hello),
        Step::Notifications => notifications(&mut page, hello),
        Step::Polkit => polkit(&mut page, hello),
        Step::Programs => programs(&mut page, hello),
        Step::Services => services(&mut page, hello),
        Step::Keys => keys(&mut page, hello),
        Step::Done => done(&mut page, hello),
    }

    let (name, subtitle) = heading(hello.step);

    let head = Column::new(children![
        Rectangle::new().width(inner).height(22.0).align_child(Start, Center).child(label(name, 13.0).color(theme::accent())),
        Rectangle::new().width(inner).height(18.0).align_child(Start, Center).child(label(subtitle, 11.0).color(theme::muted())),
    ]);

    // a página maior que a janela rola; o espaço vem do preenchimento de cima (negativo), não de um deslocamento,
    // porque um deslocamento deixaria os botões de fora sem receber o clique
    let room = (page.height - body_height).max(0.0);
    let offset = hello.scroll.clamp(0.0, room);

    let body = Rectangle::new()
        .width(inner)
        .height(body_height)
        .clip()
        .on_scroll(move |scroll| hello::scroll(if scroll.y > 0.0 { 48.0 } else { -48.0 }, room))
        .padding(Padding { top: -offset, right: 0.0, bottom: 0.0, left: 0.0 })
        .align_child(Start, Start)
        .child(Column::new(page.items));

    Rectangle::new().width(Parent).height(Parent).fill(theme::background()).padding(Padding { top: PAD, right: PAD, bottom: PAD, left: PAD }).child(Column::new(vec![
        Box::new(head) as Box<dyn Widget>,
        Box::new(Rectangle::new().width(1.0).height(GAP)),
        Box::new(body),
        Box::new(Rectangle::new().width(1.0).height(GAP)),
        Box::new(footer(hello.step, inner)),
    ]))
}

