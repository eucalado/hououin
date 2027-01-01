// o painel: abrir, fechar, abas, busca e lançador
use super::*;

pub fn open(tab: Tab) {
    open_at(tab, None);
}

// abre a overview já na página de um botão (o sino e o volume da pílula)
pub fn open_section(section: Section) {
    open_at(Tab::Overview, Some(section));
}

fn open_at(tab: Tab, page: Option<Section>) {
    let was_bell = page == Some(Section::Notifications);

    // o menu abre com a busca vazia, a não ser que a opção de lembrar esteja ligada
    let remember = Settings::read().flag("launcher_remember_query");

    let mut shell = Shell::write();

    shell.go(tab);

    // sem página pedida, a overview abre no início
    shell.detail = page.is_some();
    shell.detail_previous = shell.detail;
    shell.section_slide = Glide::new(1.0);
    shell.cc_cursor = 0;
    shell.cc_keys = false;

    if let Some(section) = page {
        shell.section = section;
        shell.section_previous = section;
    }

    if !remember {
        shell.query.clear();
    }

    shell.selected = 0;
    shell.confirm = None;
    shell.panel = true;
    shell.session_menu = false;
    shell.wallpaper_menu = false;
    shell.sync();

    drop(shell);

    if tab == Tab::Umbriel {
        crate::umbriel::read_look();
    }

    // abrir o histórico é ver as novidades
    if was_bell {
        notify::mark_read();
    }
}

// o calendário passa de mês em mês
pub fn shift_month(step: i32) {
    let today = Clock::read().today;
    let mut shell = Shell::write();

    let (year, month) = shell.month.unwrap_or((today.0, today.1));

    shell.month = Some(dates::shift(year, month, step));
}

pub fn reset_month() {
    Shell::write().month = None;
}

pub fn open_session() {
    let mut shell = Shell::write();

    shell.session_menu = true;
    shell.cursor = 0;
    shell.wallpaper_menu = false;
    shell.panel = false;
    shell.confirm = None;
    shell.sync();
}

// o polkit abriu ou fechou um pedido de senha: ele toma o lugar de qualquer menu e,
// ao terminar, a pílula volta ao repouso
pub fn polkit_changed(open: bool) {
    let mut shell = Shell::write();

    shell.polkit = open;

    if open {
        shell.panel = false;
        shell.session_menu = false;
        shell.wallpaper_menu = false;
        shell.confirm = None;
        shell.hovered = false;
    }

    shell.sync();
}

pub fn close() {
    crate::hover::clear();
    // uma senha de Wi-Fi meio digitada não fica esperando o painel abrir de novo
    crate::network::cancel_ask();
    launcher::set_group(0);

    let had_settings = {
        let mut shell = Shell::write();

        shell.panel = false;
        shell.session_menu = false;
        shell.wallpaper_menu = false;
        shell.confirm = None;
        shell.confirm_reset = false;
        shell.find = None;
        // a pill encolhe para longe do mouse, então não dá para esperar o aviso de saída
        shell.hovered = false;
        shell.sync();

        shell.settings
    };

    // o que não foi aplicado se perde ao fechar
    if had_settings {
        settings::discard();
    }
}

// Esc: com a busca escrita e a opção ligada, só apaga a busca
pub fn escape() {
    // na busca dos ajustes, Esc sai da busca e deixa o painel aberto
    let finding = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.settings && shell.find.is_some()
    };

    if finding {
        find_stop();
        return;
    }

    // numa página da overview, Esc volta ao início; o próximo fecha
    let back = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.tab == Tab::Overview && shell.detail && !shell.settings
    };

    if back {
        back_to_overview();
        return;
    }

    let clear = {
        let shell = Shell::read();

        shell.mode == Mode::Panel
            && shell.tab == Tab::Apps
            && !shell.settings
            && !shell.query.is_empty()
            && Settings::read().flag("launcher_escape_clears")
    };

    if clear {
        search_changed(String::new());
    } else {
        close();
    }
}

// um clique no fundo, fora do menu
pub fn outside_click() {
    // um pedido de senha só se resolve por ele mesmo: um clique perdido não o cancela
    if Shell::read().mode == Mode::Polkit {
        return;
    }

    // criando um tema há código colado e cores em edição: um clique fora não pode perder isso
    let creating_theme = {
        let shell = Shell::read();

        shell.mode == Mode::Panel && shell.settings && Settings::read().staged("scheme") == "custom"
    };

    if creating_theme {
        return;
    }

    if Settings::read().flag("click_outside_dismiss") {
        close();
    }
}

// o que apaga trabalho aberto pede um segundo clique
pub fn choose(action: Session) {
    {
        let mut shell = Shell::write();

        if action.needs_confirmation() && shell.confirm != Some(action) {
            shell.confirm = Some(action);
            // o estado não muda de forma, só a cor do botão
            return;
        }
    }

    close();
    session::run(action);
}

pub fn search_changed(query: String) {
    let mut shell = Shell::write();

    shell.query = query;
    shell.selected = 0;
}

// escolhe uma categoria na fileira sob a busca
pub fn pick_group(index: usize) {
    launcher::set_group(index);

    Shell::write().selected = 0;
}

// as setas do menu de apps: na grade andam pelas colunas; na lista (ou numa busca com "!" ou ">"), item a item
pub fn step_selection(down: bool) {
    let query = Shell::read().query.clone();

    if launcher::grid() && launcher::shell(&query).is_none() && !launcher::command(&query) {
        let count = launcher::search(&query).len();

        let mut shell = Shell::write();

        shell.selected = launcher::grid_step(shell.selected.min(count.saturating_sub(1)), count, down);

        return;
    }

    move_selection(if down { 1 } else { -1 });
}

pub fn move_selection(step: isize) {
    let query = Shell::read().query.clone();
    let count = if launcher::shell(&query).is_some() {
        1
    } else if launcher::command(&query) {
        launcher::commands(&query).len()
    } else {
        launcher::search(&query).len()
    };

    let mut shell = Shell::write();

    shell.selected = shell
        .selected
        .saturating_add_signed(step)
        .min(count.saturating_sub(1));
}

pub fn launch(app: &DesktopApp) {
    if Settings::read().flag("launcher_close_on_launch") {
        close();
    }

    launcher::launch(app);
}

// "!comando": roda no shell e fecha como um aplicativo aberto
pub fn run_shell(text: &str) {
    if text.is_empty() {
        return;
    }

    if Settings::read().flag("launcher_close_on_launch") {
        close();
    }

    launcher::run_shell(text);
}

pub fn launch_selected() {
    let (query, selected) = {
        let shell = Shell::read();

        (shell.query.clone(), shell.selected)
    };

    if let Some(text) = launcher::shell(&query) {
        run_shell(text);

        return;
    }

    // ">comando": o comando escolhido roda no lugar de um aplicativo
    if launcher::command(&query) {
        if let Some(command) = launcher::commands(&query).get(selected) {
            run_verb(*command);
        }

        return;
    }

    if let Some(app) = launcher::search(&query).get(selected) {
        launch(app);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawer {
    Closed,
    // os aplicativos tocando
    Output,
    // todas as entradas de áudio
    Input,
}

// abre a gaveta, ou fecha se já era ela
pub fn toggle_drawer(drawer: Drawer) {
    let mut shell = Shell::write();

    shell.drawer = if shell.drawer == drawer { Drawer::Closed } else { drawer };
}

// um botão da overview: a página nova toma o lugar de todo o corpo, deslizando para dentro
pub fn pick_section(section: Section) {
    {
        let mut shell = Shell::write();

        if shell.detail && shell.section == section {
            return;
        }

        shell.detail_previous = shell.detail;
        shell.section_previous = shell.section;
        shell.detail = true;
        shell.section = section;
        shell.section_slide = Glide::new(0.0).duration(motion(SLIDE));
        shell.section_slide.to(1.0);
        shell.confirm = None;
        shell.cc_cursor = 0;
        shell.cc_keys = false;
    }

    crate::network::cancel_ask();

    if section == Section::Notifications {
        notify::mark_read();
    }

    // ao abrir a página de rede, procura redes novas
    if section == Section::Network {
        crate::network::scan();
    }
}

// o botão de voltar: a página sai e a overview volta
pub fn back_to_overview() {
    {
        let mut shell = Shell::write();

        if !shell.detail {
            return;
        }

        shell.detail_previous = true;
        shell.section_previous = shell.section;
        shell.detail = false;
        shell.section_slide = Glide::new(0.0).duration(motion(SLIDE));
        shell.section_slide.to(1.0);
        shell.confirm = None;
        shell.cc_cursor = 0;
        shell.cc_keys = false;
    }

    crate::network::cancel_ask();
}

pub fn show_input(input: bool) {
    Shell::write().mixer_input = input;
}

// as setas passam de menu em menu (para o lado, em volta)
pub fn step_tab(step: isize) {
    const ORDER: [Tab; 4] = [Tab::Overview, Tab::Apps, Tab::Music, Tab::Calendar];

    let current = {
        let shell = Shell::read();

        // o menu do Umbriel não faz parte da fila de abas; numa página da overview as setas são da página
        if shell.mode != Mode::Panel || shell.settings || shell.tab == Tab::Umbriel || (shell.tab == Tab::Overview && shell.detail) {
            return;
        }

        shell.tab
    };

    let index = ORDER.iter().position(|tab| *tab == current).unwrap_or(0) as isize;
    let next = ORDER[(index + step).rem_euclid(ORDER.len() as isize) as usize];

    let mut shell = Shell::write();

    shell.go(next);
    shell.query.clear();
    shell.selected = 0;
    shell.sync();
}

// do seletor de papel de parede de volta ao painel
pub fn back_to_panel() {
    let tab = Shell::read().tab;

    open(tab);
}

// parar o ponteiro no ícone de imagem abre o seletor de papel de parede
pub fn hover_wallpaper(inside: bool) {
    let ticket = {
        let mut shell = Shell::write();

        shell.tab_ticket += 1;

        if !inside || !Settings::read().flag("hover_wallpaper") {
            return;
        }

        shell.tab_ticket
    };

    thread::spawn(move || {
        thread::sleep(Duration::from_millis(250));

        let ready = {
            let shell = Shell::read();

            shell.tab_ticket == ticket && shell.panel
        };

        if ready {
            open_wallpaper();
        }
    });
}

pub fn run_verb(command: launcher::Verb) {
    use launcher::Verb as Command;

    match command {
        Command::Settings => open_settings(SettingsPage::User),
        Command::Colors => open_settings(SettingsPage::Colors),
        Command::Wallpaper => open_wallpaper(),
        Command::Mixer => open_section(Section::Mixer),
        Command::Lock => {
            close();
            crate::lock::start();
        }
        Command::Session => open_session(),
    }
}


// ---------- teclado ----------
