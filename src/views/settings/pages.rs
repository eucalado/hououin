// o conteúdo de cada página dos ajustes
use crate::hover::Press;
use amane::{Center, Column, End, TextInput, Padding, Point, Pointer, Rectangle, Row, Service, Start, Widget, children, spawn};

use super::controls::{self, Page, Range, Style};
use crate::settings::{self, Settings, Which};
use crate::state::{self, SettingsPage};
use crate::theme;
use crate::themes;
use crate::views::label;
use crate::wallpaper::{self, Wallpaper};

pub fn build(shown: SettingsPage, page: &mut Page) {
    page.scope(&format!("{shown:?}"));

    match shown {
        SettingsPage::User => user(page),
        SettingsPage::Appearance => appearance(page),
        SettingsPage::Colors => colors(page),
        SettingsPage::Launcher => launcher(page),
        SettingsPage::Wallpaper => wallpaper_page(page),
        SettingsPage::Pill => pill(page),
        SettingsPage::Notifications => notifications(page),
        SettingsPage::Behavior => behavior(page),
        SettingsPage::Weather => weather(page),
        SettingsPage::Integrations => integrations(page),
        SettingsPage::Widgets => widgets(page),
        SettingsPage::About => about(page),
    }
}

fn user(page: &mut Page) {
    page.group("Perfil");
    controls::field(
        page,
        "user_name",
        "Nome exibido",
        "Aparece no painel e na tela de bloqueio; não muda sua conta",
        "nome do sistema",
    );

    controls::field(
        page,
        "user_photo",
        "Foto",
        "Caminho de uma imagem; vazio usa ~/.face, se existir",
        "~/Imagens/eu.png",
    );

    controls::action(page, "Foto padrão", "Volta a usar ~/.face ou a inicial do nome", "Padrão", Style::Plain, || {
        settings::stage("user_photo", "");
        controls::fill();
    });

    page.end_group();
}

// o grupo "Letra": a lista retrátil escolhe a superfície, e o tamanho e a espessura abaixo valem para ela
fn fonts(page: &mut Page) {
    use crate::typography::{MAX_SCALE, MIN_SCALE, Surface};

    let surface = Surface::from_name(Settings::read().staged("font_surface"));

    let (scale, weight) = (surface.scale_key(), surface.weight_key());

    page.group("Letra");

    let surfaces = [("settings", "Ajustes"), ("menus", "Menus"), ("overview", "Overview")];
    let surfaces: Vec<(String, String)> = surfaces.iter().map(|&(value, name)| (value.to_string(), crate::lang::tr(name).into_owned())).collect();

    controls::dropdown(page, "font_surface", "Superfície", "Escolha onde o tamanho e a espessura abaixo valem: Ajustes, Menus (painel, lançador, música, calendário, controle) ou Overview", &surfaces);

    controls::slider(
        page,
        scale,
        "Tamanho da letra",
        "Aumenta ou diminui o texto da superfície escolhida",
        Range { min: MIN_SCALE, max: MAX_SCALE, step: 0.05, label: controls::plain },
    );

    controls::choice(
        page,
        weight,
        "Espessura da letra",
        "O texto principal usa esta espessura; o pequeno, um degrau abaixo",
        &[("light", "Fina"), ("regular", "Normal"), ("medium", "Média"), ("semibold", "Semi"), ("bold", "Negrito")],
    );

    let mut families = vec![(String::new(), crate::lang::tr("Padrão (Poppins)").into_owned())];

    families.extend(crate::typography::installed().into_iter().map(|name| (name.clone(), name)));

    controls::dropdown(page, "font_family", "Fonte do shell", "A família de letra de todo o shell; a lista vem das fontes instaladas", &families);

    controls::slider(
        page,
        "text_light",
        "Clareza do texto",
        "Em tema escuro, puxa o texto para um tom mais claro da paleta; 0 deixa como estava",
        Range { min: 0.0, max: 1.0, step: 0.05, label: controls::plain },
    );

    page.end_group();
}

fn appearance(page: &mut Page) {
    fonts(page);

    page.group("Tamanho");
    density(page, Which::Pill, "Densidade da pílula", "Tamanho da pílula, dos avisos e da sessão");
    density(page, Which::Menus, "Densidade dos menus", "Tamanho do painel, do seletor de papel de parede e destes ajustes");
    page.end_group();

    page.group("Transparência");
    controls::slider(
        page,
        "panel_opacity",
        "Opacidade do fundo",
        "Quanto o fundo da pílula e dos menus deixa ver o que está atrás",
        Range { min: 0.4, max: 1.0, step: 0.02, label: controls::plain },
    );

    controls::switch(page, "reduce_transparency", "Reduzir transparência", "Fundo sólido, sem ver o que está atrás");

    controls::switch(
        page,
        "hud_decor",
        "Detalhes de painel sci-fi",
        "Cantos chanfrados nos cartões do overview e na tela de bloqueio",
    );

    page.end_group();

    let percent = |step: f32| Range { min: 0.0, max: 1.0, step, label: controls::plain };

    page.group("Destaque e estilo dos menus");
    controls::switch(page, "hover_highlight", "Destaque ao passar o mouse", "O botão sob o ponteiro muda para a cor de destaque secundária, em todos os menus");

    controls::switch(page, "hover_sweep", "Varredura no destaque", "A cor entra da esquerda para a direita, como no menu de sessão do suzuha (usa mais memória de vídeo)");

    controls::choice(
        page,
        "menu_style",
        "Aparência dos menus",
        "Completa: abas com ícones, thumb no lançador, player e control center com mais recursos. Compacta: a versão enxuta",
        &[("complete", "Completa"), ("compact", "Compacta")],
    );

    page.end_group();

    page.group("Arredondamento");
    controls::slider(page, "round_pill", "Cantos da pílula", "Arredondamento da pílula e dos avisos; 100% é o visual de sempre", percent(0.05));
    controls::slider(page, "round_menus", "Cantos dos menus", "Arredondamento dos menus e do overview; 100% é o visual de sempre", percent(0.05));
    page.end_group();

    page.group("Bordas");
    controls::slider(page, "border_pill", "Borda da pílula", "Intensidade do contorno da pílula; 0 remove", percent(0.01));
    controls::slider(page, "border_shell", "Borda do shell", "Intensidade do contorno dos menus e dos cartões; 0 remove", percent(0.01));
    page.end_group();

    page.group("Contorno das bolhas");
    controls::switch(page, "bubble_outline", "Contorno das bolhas", "Traço fino em volta dos cartões e botões dos menus e destes ajustes, com a força de \"Borda do shell\"");
    page.end_group();

    page.group("Opacidade dos destaques");
    controls::slider(page, "chip_pill", "Destaques da pílula", "Opacidade das pílulas de destaque na pílula estendida", percent(0.01));
    controls::slider(page, "chip_shell", "Destaques do shell", "Opacidade das pílulas e cartões de destaque nos menus", percent(0.01));
    page.end_group();
}

// a densidade em passos; tocar no número volta ao tamanho original
fn density(page: &mut Page, which: Which, title: &str, detail: &str) {
    let percent = Settings::read().staged_percent(which);

    let stepper = |text: &str, delta: i32| {
        Rectangle::new()
            .width(28.0)
            .height(28.0)
            .radius(theme::full_radius(28.0))
            .fill(theme::hover())
            .cursor(Pointer)
            .press_over(theme::hover(), move |_| settings::step(which, delta))
            .align_child(Center, Center)
            .child(label(text, 16.0))
    };

    let value = Rectangle::new()
        .width(52.0)
        .height(28.0)
        .radius(theme::button_radius())
        .cursor(Pointer)
        .press(move |_| settings::step(which, 0))
        .align_child(Center, Center)
        .child(label(&format!("{percent}%"), 13.0));

    let control = Row::new(children![stepper("−", -1), value, stepper("+", 1)]).gap(4.0).align(Center);

    page.row(controls::ROW, controls::line(page, controls::ROW, title, detail, control, 28.0 * 2.0 + 52.0 + 8.0));
}

// a edição do tema próprio: qual bolinha está aberta e o RGB em andamento (só vale ao "escolher cor")
#[derive(Default)]
struct Editing {
    target: Option<usize>,
    rgb: (u8, u8, u8),
    message: String,
}

impl Service for Editing {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {}
}

fn editing_theme() -> bool {
    Settings::read().staged("scheme") == "custom"
}

fn staged_hexes() -> [String; themes::COLORS] {
    let settings = Settings::read();

    std::array::from_fn(|index| settings.staged(themes::KEYS[index]).to_string())
}

// começa um tema próprio do que a paleta mostra agora
fn start_theme() {
    for (key, hex) in themes::KEYS.iter().zip(theme::hexes()) {
        settings::stage(key, hex);
    }

    settings::stage("scheme", "custom");

    let mut editing = Editing::write();

    editing.target = None;
    editing.message.clear();
}

fn stop_theme() {
    settings::stage("scheme", "dinamico");

    Editing::write().target = None;
}

fn open_color(index: usize) {
    let hex = Settings::read().staged(themes::KEYS[index]).to_string();

    let mut editing = Editing::write();

    editing.target = Some(index);
    editing.rgb = themes::channels(&hex);

    drop(editing);

    TextInput::set_text(HEX_FIELD, &hex);
}

const HEX_FIELD: &str = "hououin-theme-hex";

// um código colado ("#rrggbb" ou "rrggbb") vira a cor em edição assim que é válido
fn hex_typed(text: String) {
    let text = text.trim().to_string();
    let hex = if text.starts_with('#') { text } else { format!("#{text}") };

    if themes::valid(&hex) {
        Editing::write().rgb = themes::channels(&hex);
    }
}

fn colors(page: &mut Page) {
    let creating = editing_theme();

    // a prévia mostra as cores que a pílula usa agora; criando um tema, as do rascunho, que se clicam
    let shown: Vec<amane::Color> = if creating {
        staged_hexes().iter().map(|hex| amane::Color::from(hex.as_str())).collect()
    } else {
        theme::swatches().to_vec()
    };

    let target = Editing::read().target;

    let dots: Vec<Box<dyn Widget>> = shown
        .into_iter()
        .enumerate()
        .map(|(index, color)| {
            let dot = Rectangle::new()
                .width(34.0)
                .height(34.0)
                .radius(theme::button_radius())
                .fill(color)
                .border(if target == Some(index) { 2.0 } else { 1.0 }, if target == Some(index) { theme::text() } else { theme::border() });

            Box::new(if creating { dot.cursor(Pointer).press(move |_| open_color(index)) } else { dot }) as Box<dyn Widget>
        })
        .collect();

    let detail = if creating { "Clique numa cor para trocá-la" } else { "As cores que a pílula usa agora" };

    let preview = Rectangle::new()
        .width(page.width)
        .height(64.0)
        .radius(theme::card_radius())
        .fill(theme::surface())
        .padding(Padding {
            top: 0.0,
            right: 16.0,
            bottom: 0.0,
            left: 16.0,
        })
        .align_child(Start, Center)
        .child(
            Row::new(vec![
                Box::new(Column::new(children![
                    Rectangle::new().width(220.0).height(22.0).align_child(Start, Center).child(label("Paleta atual", 13.0)),
                    Rectangle::new().width(220.0).height(16.0).align_child(Start, Center).child(label(detail, 10.0).color(theme::muted())),
                ])) as Box<dyn Widget>,
                Box::new(Rectangle::new().width(amane::Parent).height(1.0)),
                Box::new(Row::new(dots).gap(6.0).align(Center)),
            ])
            .align(Center),
        );

    page.card(64.0, preview);

    if creating {
        theme_editor(page);
    } else {
        page.group("Tema próprio");
        controls::action(
            page,
            "Tema próprio",
            "Libera as cores da paleta para você escolher uma a uma",
            "Criar tema",
            Style::Accent,
            start_theme,
        );

        page.end_group();
    }


    let saved = themes::load();

    let mut options: Vec<(String, String)> = [
        ("padrao", "Padrão"),
        ("dinamico", "Dinâmico"),
        ("catppuccin", "Catppuccin"),
        ("gruvbox", "Gruvbox"),
        ("nord", "Nord"),
        ("rosepine", "Rosé Pine"),
    ]
    .iter()
    .map(|(value, name)| (value.to_string(), name.to_string()))
    .collect();

    options.extend(saved.iter().map(|theme| (format!("custom:{}", theme.name), theme.name.clone())));

    let options: Vec<(&str, &str)> = options.iter().map(|(value, name)| (value.as_str(), name.as_str())).collect();

    page.group("Esquema de cores");
    controls::choice(page, "scheme", "Esquema de cores", "A família de cores da pílula; seus temas salvos aparecem aqui", &options);

    saved_themes(page, &saved);


    page.group("Modo de cor e acento");
    controls::choice(
        page,
        "color_mode",
        "Modo de cor",
        "Claro vira os fundos ao contrário; Automático segue o papel de parede no Dinâmico",
        &[("auto", "Automático"), ("light", "Claro"), ("dark", "Escuro")],
    );

    controls::switch(page, "manual_accent", "Acento manual", "Troca o acento do esquema pela cor escolhida abaixo");

    controls::swatches(page, "accent", "Cor do acento", "Usada quando o acento manual está ligado", theme::ACCENTS);

    page.end_group();

    page.group("Saturação e contraste");
    controls::slider(
        page,
        "saturation",
        "Saturação",
        "Quão coloridas ficam as cores, em qualquer esquema",
        Range { min: 0.0, max: 2.0, step: 0.05, label: controls::times },
    );

    controls::slider(
        page,
        "contrast",
        "Contraste",
        "Separação entre fundo, cartões e texto, em qualquer esquema",
        Range { min: 0.5, max: 2.0, step: 0.05, label: controls::times },
    );

    controls::switch(
        page,
        "follow_wallpaper",
        "Acompanhar o papel de parede",
        "Só no esquema Dinâmico: as cores se refazem quando o papel de parede muda",
    );

    page.end_group();
}

fn launcher(page: &mut Page) {
    page.group("Aparência da lista");
    controls::choice(
        page,
        "launcher_layout",
        "Formato do menu",
        "Lista mostra nomes e descrições; Grade mostra os ícones com o nome embaixo, com rolagem",
        &[("list", "Lista"), ("grid", "Grade")],
    );

    controls::slider(
        page,
        "launcher_visible",
        "Resultados visíveis",
        "Quantas linhas aparecem antes da lista rolar",
        Range { min: 3.0, max: 6.0, step: 1.0, label: controls::count },
    );

    controls::choice(
        page,
        "launcher_sort",
        "Ordem da lista",
        "Em \"Mais usados\" os programas que você mais abre pelo lançador vêm primeiro",
        &[("alphabet", "A–Z"), ("frequent", "Mais usados")],
    );
    controls::action(
        page,
        "Histórico de uso",
        "Apaga a contagem de quantas vezes cada programa foi aberto",
        "Zerar",
        Style::Plain,
        crate::launcher::forget_uses,
    );
    controls::switch(page, "launcher_icons", "Ícones dos resultados", "Mostra o ícone de cada aplicativo");
    controls::switch(page, "launcher_descriptions", "Descrições", "Mostra o nome genérico ou o comentário ao lado do nome");
    controls::switch(page, "launcher_remember_query", "Lembrar a busca", "Mantém a última busca ao abrir o menu de novo");
    controls::switch(page, "launcher_close_on_launch", "Fechar ao abrir um programa", "Recolhe o painel depois de iniciar o aplicativo");
    controls::switch(page, "launcher_escape_clears", "Esc limpa a busca primeiro", "Com texto na busca, Esc apaga antes de fechar");

    page.end_group();

    page.group("Comandos com >");
    controls::switch(page, "launcher_commands", "Modo de comandos", "O prefixo > abre comandos da pílula no lugar dos aplicativos");
    controls::switch(page, "command_settings", ">settings", "Abre estes ajustes");
    controls::switch(page, "command_colors", ">colors", "Abre as cores");
    controls::switch(page, "command_wallpaper", ">wallpaper", "Abre o seletor de papel de parede");
    controls::switch(page, "command_mixer", ">mixer", "Abre o mixer de som");
    controls::switch(page, "command_lock", ">lock", "Bloqueia a tela");
    controls::switch(page, "command_session", ">session", "Abre o menu de sessão");

    page.end_group();
}

fn wallpaper_page(page: &mut Page) {
    let folder = match Wallpaper::read().folder.clone() {
        Some(folder) => format!("{} • {}", wallpaper::short(&folder), count_images(&folder)),
        None => String::from("nenhuma pasta escolhida"),
    };

    page.group("Pasta e transição");
    controls::action(page, "Pasta dos papéis de parede", &folder, "Escolher", Style::Plain, state::browse_start);

    controls::choice(
        page,
        "wallpaper_transition",
        "Transição",
        "Como o novo papel de parede substitui o atual",
        &[("none", "Nenhuma"), ("fade", "Fade"), ("zoom", "Zoom"), ("circle", "Círculo")],
    );

    controls::slider(
        page,
        "wallpaper_duration",
        "Duração da transição",
        "Quanto dura a transição",
        Range { min: 100.0, max: 2000.0, step: 50.0, label: controls::milliseconds },
    );

    page.end_group();

    page.group("Troca automática");
    controls::switch(page, "wallpaper_shuffle", "Papel de parede aleatório", "Escolhe outra imagem da pasta de tempos em tempos");

    controls::slider(
        page,
        "wallpaper_shuffle_minutes",
        "Intervalo do sorteio",
        "De quanto em quanto tempo uma imagem nova é escolhida",
        Range { min: 1.0, max: 120.0, step: 1.0, label: controls::minutes },
    );

    controls::switch(
        page,
        "follow_wallpaper",
        "Atualizar cores com o papel de parede",
        "Refazer as cores dinâmicas depois de trocar a imagem",
    );

    page.end_group();
}

fn count_images(folder: &std::path::Path) -> String {
    format!("{} {}", wallpaper::scan(folder).len(), crate::lang::tr("imagens"))
}

fn pill(page: &mut Page) {
    page.group("Modo da pílula");
    controls::choice(
        page,
        "pill_behavior",
        "Comportamento",
        "Expansão estende ao passar o mouse; rolagem mostra um módulo por vez e desliza ao segurar e puxar para os lados",
        &[("expand", "Expansão"), ("scroll", "Rolagem")],
    );

    controls::slider(
        page,
        "pill_scroll_return",
        "Voltar ao relógio",
        "Na rolagem, quanto tempo a pílula espera (com o mouse fora dela) antes de voltar ao relógio",
        Range { min: 1.0, max: 30.0, step: 1.0, label: controls::seconds },
    );

    page.end_group();

    page.group("Itens da pílula");
    controls::switch(page, "pill_music", "Música", "Nome da faixa à esquerda da pílula estendida");
    controls::switch(page, "pill_date", "Data", "Dia da semana e data ao lado da música");
    controls::switch(page, "pill_workspaces", "Workspaces", "Indicador de workspaces");
    controls::switch(page, "pill_volume", "Volume", "Botão de volume (clique abre o mixer)");
    controls::switch(page, "pill_tray", "Bandeja", "Botão da bandeja de ícones, quando há ícones");

    page.end_group();

    page.group("Relógio");
    controls::switch(page, "clock_24_hour", "Relógio de 24 horas", "Desligado mostra 12 horas com AM/PM");
    controls::switch(page, "clock_seconds", "Mostrar segundos", "Inclui os segundos no relógio da pílula");

    page.end_group();

    page.group("Espaço e tempo");
    controls::slider(
        page,
        "pill_extend_delay",
        "Atraso para estender",
        "Quanto tempo o mouse fica sobre a pílula até ela estender; 0 é na hora",
        Range { min: 0.0, max: 2.0, step: 0.1, label: controls::seconds },
    );

    controls::slider(
        page,
        "pill_top_gap",
        "Distância do topo",
        "Vão até a borda da tela; com 0 a pílula encosta",
        Range { min: 0.0, max: theme::MAX_TOP, step: 1.0, label: controls::pixels },
    );

    controls::slider(
        page,
        "pill_window_gap",
        "Espaço até as janelas",
        "Soma ao gap do compositor; negativo aproxima",
        Range { min: theme::MIN_WINDOW_GAP, max: theme::MAX_WINDOW_GAP, step: 1.0, label: controls::pixels },
    );

    page.end_group();
}

fn notifications(page: &mut Page) {
    page.group("Avisos e não perturbe");
    controls::switch(page, "notify_toasts", "Avisos na pílula", "Mostra cada notificação nova na pílula por um instante");
    controls::switch(page, "notify_dnd", "Não perturbe", "Guarda as notificações no histórico sem mostrar na pílula");
    controls::switch(page, "notify_dnd_schedule", "Não perturbe agendado", "Liga sozinho no horário abaixo, todo dia; vale também se passar da meia-noite");
    controls::field(page, "notify_dnd_from", "Começa às", "Hora no formato 24 h, como 22:00", "22:00");
    controls::field(page, "notify_dnd_to", "Termina às", "Hora no formato 24 h, como 07:00", "07:00");

    controls::slider(
        page,
        "notify_seconds",
        "Duração do aviso",
        "Quanto tempo a notificação fica à vista na pílula",
        Range { min: 0.5, max: 8.0, step: 0.5, label: controls::seconds },
    );

    controls::action(page, "Notificação de teste", "Envia uma notificação para ver como fica", "Enviar", Style::Plain, || {
        spawn("notify-send -a Pílula 'Notificação de teste' 'Assim os avisos aparecem na pílula'");
    });

    page.end_group();

    // OSD: a pílula mostra o evento por um instante e volta ao relógio
    page.group("Indicadores na tela (OSD)");
    controls::switch(page, "osd_volume", "Volume e saída de áudio", "Barra de volume com o dispositivo; avisa quando a saída padrão muda");
    controls::switch(page, "osd_mic", "Microfone", "Mudo ou ativo");
    controls::switch(page, "osd_keys", "Caps, Num e Scroll Lock", "Lê os LEDs do teclado");
    controls::switch(page, "osd_network", "Conectividade", "Conectou, trocou de rede ou ficou sem conexão");
    controls::switch(page, "osd_workspace", "Workspace", "Mostra o workspace novo ao trocar");
    controls::switch(page, "osd_media", "Teclas de mídia", "Tocar, pausar, próxima e anterior, com o título da faixa");

    page.end_group();
}

fn behavior(page: &mut Page) {
    // o aviso de conflito (outro agente já registrado) aparece junto do interruptor
    let detail = match crate::polkit::Polkit::read().note() {
        Some(note) => format!("{}; {}", crate::lang::tr("Pede a senha numa janela do shell para ações de administrador"), crate::lang::tr(note)),
        None => String::from("Pede a senha numa janela do shell para ações de administrador (pkexec, gerenciadores); desligue outros agentes antes"),
    };

    page.group("Idioma");
    controls::choice(
        page,
        "language",
        "Idioma",
        "Língua da interface; Automático segue o idioma do sistema",
        &[("auto", "Automático"), ("pt", "Português (Brasil)"), ("en", "English (US)")],
    );

    page.end_group();

    page.group("Bloqueio e privacidade");
    controls::choice(
        page,
        "lock_idle_minutes",
        "Bloquear após inatividade",
        "Minutos sem mexer no mouse ou teclado; exige que o compositor ofereça ext-idle-notify",
        &[("0", "Nunca"), ("1", "1 min"), ("2", "2 min"), ("3", "3 min"), ("5", "5 min"), ("10", "10 min"), ("15", "15 min"), ("30", "30 min"), ("60", "60 min")],
    );
    controls::switch(page, "lock_on_suspend", "Bloquear ao suspender", "A tela já volta bloqueada depois de suspender");
    controls::switch(page, "clipboard_clear_on_lock", "Limpar a área de transferência ao bloquear", "Apaga o histórico e o que está copiado, para uma senha não ficar colável com a tela bloqueada");

    page.end_group();

    page.group("Interação");
    controls::switch(page, "polkit_agent", "Agente polkit", &detail);
    controls::switch(page, "click_outside_dismiss", "Clicar fora fecha", "Um clique fora do painel ou do menu o fecha");
    controls::switch(page, "hover_wallpaper", "Abrir papéis de parede ao passar o mouse", "Parar o ponteiro no ícone de imagem abre o seletor");

    page.end_group();

    page.group("Movimento");
    controls::slider(
        page,
        "animation_speed",
        "Velocidade das animações",
        "Multiplicador de velocidade de toda animação",
        Range { min: 0.5, max: 2.0, step: 0.1, label: controls::times },
    );

    controls::switch(page, "reduce_motion", "Reduzir movimento", "Tira as animações e mantém só a troca de estado");

    page.end_group();

}

fn weather(page: &mut Page) {
    page.group("Localização");
    controls::field(page, "weather_place", "Nome do lugar", "A cidade buscada, e o nome mostrado nos cartões", "Recife");
    controls::field(page, "weather_latitude", "Latitude", "Norte é positivo, como -8.05 para Recife", "-8.05");
    controls::field(page, "weather_longitude", "Longitude", "Leste é positivo, como -34.88 para Recife", "-34.88");

    page.end_group();

    page.group("Atualização");
    controls::choice(
        page,
        "weather_unit",
        "Unidade de temperatura",
        "Como as temperaturas são mostradas",
        &[("celsius", "Celsius"), ("fahrenheit", "Fahrenheit")],
    );

    controls::slider(
        page,
        "weather_minutes",
        "Intervalo de atualização",
        "De quanto em quanto tempo o clima é buscado de novo",
        Range { min: 5.0, max: 60.0, step: 5.0, label: controls::minutes },
    );

    controls::action(page, "Atualizar agora", "Busca o clima sem esperar o intervalo", "Atualizar", Style::Plain, crate::weather::refresh_now);

    page.end_group();
}

fn integrations(page: &mut Page) {
    // "arquivo em ~/.local/state/hououin; dica"
    let files = |file: &str, hint: &str| format!("{file} {}; {}", crate::lang::tr("em ~/.local/state/hououin"), crate::lang::tr(hint));

    page.group("Sistema e navegador");
    controls::switch(page, "integration_gtk", "GTK 3 e 4", "Tema Hououin no dconf (e esquema claro/escuro para os portais); libadwaita pelo ~/.config/gtk-4.0/gtk.css");
    controls::switch(page, "integration_qt", "Qt e KDE", "Esquema Hououin em ~/.local/share/color-schemes e no kdeglobals; Qt precisa de QT_QPA_PLATFORMTHEME=kde");
    controls::switch(page, "integration_qtct", "Qt (qt5ct e qt6ct)", "Paleta hououin em ~/.config/qt5ct e qt6ct/colors; escolha-a na aba Paleta do qt5ct/qt6ct");
    controls::switch(
        page,
        "integration_luciole",
        "Luciole",
        "Paleta em ~/.config/luciole/colors.toml (o arquivo anterior fica guardado); desative o modelo do Luciole no Noctalia",
    );
    controls::switch(page, "integration_firefox", "Firefox (Pywalfox)", "Escreve ~/.cache/wal/colors.json e roda `pywalfox update`; precisa da extensão Pywalfox");

    page.end_group();

    page.group("Letras de música");
    controls::switch(
        page,
        "lyrics",
        "Letra sincronizada (LRCLIB)",
        "Mostra a linha atual no menu de música. Só busca com o menu aberto, e envia título, artista e duração da faixa ao lrclib.net; a letra fica em cache",
    );

    page.end_group();

    page.group("Terminais e programas");
    controls::switch(page, "integration_kitty", "Kitty", &files("hououin-kitty.conf", "use include no kitty.conf"));
    controls::switch(page, "integration_foot", "Foot", &files("hououin-foot.ini", "use include no foot.ini"));
    controls::switch(page, "integration_tmux", "Tmux", &files("hououin-tmux.conf", "use source-file no tmux.conf"));
    controls::switch(page, "integration_btop", "Btop", "Escreve ~/.config/btop/themes/hououin.theme");
    controls::switch(page, "integration_cava", "Cava", "Escreve ~/.config/cava/themes/hououin");
    controls::switch(page, "integration_neovim", "Neovim", &files("hououin-palette.lua", "devolve a paleta numa tabela"));
    controls::switch(page, "integration_css", "CSS (Vesktop, Spotify)", &files("hououin.css", "variáveis --hououin-* para importar"));

    page.end_group();
}

fn widgets(page: &mut Page) {
    page.group("Posição e aparência");
    controls::choice(
        page,
        "floating_visibility",
        "Visibilidade",
        "Mostrar os cartões sobre o papel de parede",
        &[("never", "Nunca"), ("always", "Sempre")],
    );

    controls::choice(
        page,
        "floating_corner",
        "Canto",
        "Onde os cartões ficam na tela",
        &[
            ("top-left", "Cima à esquerda"),
            ("top-right", "Cima à direita"),
            ("bottom-left", "Baixo à esquerda"),
            ("bottom-right", "Baixo à direita"),
        ],
    );

    controls::slider(
        page,
        "floating_scale",
        "Tamanho",
        "Escala dos cartões",
        Range { min: 0.6, max: 1.6, step: 0.1, label: controls::times },
    );

    controls::slider(
        page,
        "floating_opacity",
        "Opacidade",
        "Opacidade de todos os cartões",
        Range { min: 0.3, max: 1.0, step: 0.05, label: controls::plain },
    );

    page.end_group();

    page.group("Widgets exibidos");
    controls::switch(page, "widget_clock", "Relógio", "Hora grande");
    controls::switch(page, "widget_weather", "Clima", "Resumo do tempo agora");
    controls::switch(page, "widget_cpu", "Processador", "Uso da CPU");
    controls::switch(page, "widget_memory", "Memória", "Uso da memória");
    controls::switch(page, "widget_temperature", "Temperatura", "Temperatura do processador");

    page.end_group();
}

fn about(page: &mut Page) {
    let path = settings::path().map_or_else(String::new, |path| wallpaper::short(&path));

    page.group("Sobre o hououin");
    controls::info(page, "hououin", "Shell em Rust com o amane, tudo pela pílula", env!("CARGO_PKG_VERSION"));
    controls::info(page, "Arquivo de ajustes", "Onde as opções ficam guardadas", &path);

    controls::action(page, "Pasta de configuração", "Abre ~/.config/hououin no gerenciador de arquivos", "Abrir", Style::Plain, || {
        if let Some(folder) = crate::paths::config() {
            let _ = std::fs::create_dir_all(&folder);
            spawn(&format!("xdg-open '{}'", folder.display().to_string().replace('\'', "'\\''")));
        }
    });

    controls::action(page, "Guia de boas-vindas", "Confere o sistema e sugere atalhos de teclado", "Abrir", Style::Plain, crate::hello::open);

    controls::action(page, "Redefinir ajustes", "Volta todas as opções ao padrão de fábrica", "Redefinir", Style::Danger, state::ask_reset);

    page.end_group();
}

// as três barras do RGB, a prévia e os botões "Escolher cor" e "Cancelar"; depois, o nome e o botão de salvar
fn theme_editor(page: &mut Page) {
    let editing = Editing::read();
    let (target, rgb) = (editing.target, editing.rgb);
    let message = editing.message.clone();

    drop(editing);

    page.group("Editor de tema");

    if let Some(index) = target {
        let channel = |name: &'static str, value: u8, set: fn(&mut (u8, u8, u8), u8)| {
            let level = f32::from(value) / 255.0;

            let track = Rectangle::new()
                .width(controls::TRACK)
                .height(6.0)
                .radius(3.0)
                .fill(theme::hover())
                .align_child(Start, Center)
                .child(Rectangle::new().width((controls::TRACK * level).max(6.0)).height(6.0).radius(3.0).fill(theme::accent()));

            let drag = Rectangle::new()
                .width(controls::TRACK)
                .height(22.0)
                .cursor(Pointer)
                .on_drag(move |point: Point| {
                    let level = (point.x / controls::TRACK).clamp(0.0, 1.0);

                    set(&mut Editing::write().rgb, (level * 255.0).round() as u8);
                })
                .align_child(Start, Center)
                .child(track);

            Row::new(children![
                Rectangle::new().width(16.0).height(22.0).align_child(Start, Center).child(label(name, 11.0).color(theme::muted())),
                drag,
                Rectangle::new().width(34.0).height(22.0).align_child(End, Center).child(label(&value.to_string(), 11.0).color(theme::muted())),
            ])
            .gap(6.0)
            .align(Center)
        };

        let hex = themes::hex(rgb.0, rgb.1, rgb.2);

        let sliders = Column::new(children![
            channel("R", rgb.0, |rgb, value| rgb.0 = value),
            channel("G", rgb.1, |rgb, value| rgb.1 = value),
            channel("B", rgb.2, |rgb, value| rgb.2 = value),
        ]);

        let choose = controls::button("Escolher cor", Style::Accent, move || {
            let rgb = Editing::read().rgb;

            settings::stage(themes::KEYS[index], themes::hex(rgb.0, rgb.1, rgb.2));

            Editing::write().target = None;
        });

        let cancel = controls::button("Cancelar", Style::Plain, || Editing::write().target = None);

        let side = Column::new(children![
            Rectangle::new()
                .width(96.0)
                .height(34.0)
                .radius(theme::button_radius())
                .fill(amane::Color::from(hex.as_str()))
                .border(1.0, theme::border())
                .align_child(Center, Center)
                .child(label(&hex, 11.0).color(plain_text_on(rgb))),
            Rectangle::new().width(96.0).height(4.0),
            controls::field_box(
                TextInput::new(HEX_FIELD)
                    .size(11.0)
                    .color(theme::text())
                    .placeholder("#rrggbb")
                    .on_change(hex_typed),
                96.0,
            ),
            Rectangle::new().width(96.0).height(4.0),
            Row::new(children![choose]).align(Center),
        ])
        .gap(0.0)
        .align(Center);

        let card = Rectangle::new()
            .width(page.width)
            .height(152.0)
            .radius(theme::card_radius())
            .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
            .padding(Padding { top: 8.0, right: 16.0, bottom: 8.0, left: 16.0 })
            .align_child(Start, Center)
            .child(Row::new(children![
                Column::new(children![
                    Rectangle::new()
                        .width(220.0)
                        .height(22.0)
                        .align_child(Start, Center)
                        .child(label(themes::NAMES[index], 12.0)),
                    sliders,
                ]),
                Rectangle::new().width(amane::Parent).height(1.0),
                Column::new(children![side, Rectangle::new().width(1.0).height(4.0), cancel]).align(Center),
            ])
            .align(Center));

        page.card(152.0, card);
    }

    controls::field(page, "custom_name", "Nome do tema", "Como o tema aparece na lista de esquemas", "meu tema");

    let status = if message.is_empty() { "Salva as cores acima como um esquema" } else { message.as_str() };

    controls::action(page, "Salvar custom set", status, "Salvar", Style::Accent, || {
        let name = Settings::read().staged("custom_name").to_string();

        match themes::save(&name, staged_hexes()) {
            Ok(()) => {
                settings::stage("scheme", format!("custom:{}", name.trim()));

                let mut editing = Editing::write();

                editing.target = None;
                editing.message = format!("{} \"{}\" {}", crate::lang::tr("Tema"), name.trim(), crate::lang::tr("salvo; aplique para usá-lo"));
            }
            Err(reason) => Editing::write().message = reason.to_string(),
        }
    });

    controls::action(page, "Sair da edição", "Volta ao esquema dinâmico sem salvar o rascunho", "Sair", Style::Plain, stop_theme);

    page.end_group();
}

fn plain_text_on(rgb: (u8, u8, u8)) -> amane::Color {
    let luminance = 0.299 * f32::from(rgb.0) + 0.587 * f32::from(rgb.1) + 0.114 * f32::from(rgb.2);

    if luminance > 140.0 { amane::Color::rgb(20, 20, 24) } else { amane::Color::rgb(240, 240, 244) }
}

// os temas salvos, cada um com as cores e um botão de excluir
fn saved_themes(page: &mut Page, saved: &[themes::Theme]) {
    if !saved.is_empty() {
        page.group("Temas salvos");
    }

    for saved_theme in saved {
        let name = saved_theme.name.clone();

        let dots: Vec<Box<dyn Widget>> = saved_theme
            .colors
            .iter()
            .map(|hex| {
                Box::new(
                    Rectangle::new()
                        .width(14.0)
                        .height(14.0)
                        .radius(theme::round_menus(4.0))
                        .fill(amane::Color::from(hex.as_str()))
                        .border(1.0, theme::border()),
                ) as Box<dyn Widget>
            })
            .collect();

        let remove = controls::button("Excluir", Style::Danger, move || {
            themes::remove(&name);

            if Settings::read().staged("scheme") == format!("custom:{name}") {
                settings::stage("scheme", "dinamico");
            }

            // se ele está aplicado agora, o esquema só muda quando se aplica; o arquivo já não o tem
            Editing::write().message = format!("{} \"{name}\" {}", crate::lang::tr("Tema"), crate::lang::tr("excluído"));
        });

        let control = Row::new(vec![Box::new(Row::new(dots).gap(3.0).align(Center)) as Box<dyn Widget>, Box::new(remove)])
            .gap(12.0)
            .align(Center);

        let width = 6.0 * 14.0 + 5.0 * 3.0 + 12.0 + controls::button_width(&crate::lang::tr("Excluir"));

        page.row(
            controls::ROW,
            controls::line(page, controls::ROW, &saved_theme.name, "Tema salvo", control, width),
        );
    }

    if !saved.is_empty() {
        page.end_group();
    }
}
