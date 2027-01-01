// o estado da pill: o que ela mostra e para onde está animando
use std::ops::DerefMut;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use amane::{Animation, DesktopApp, Key, Media, Service};

use crate::motion::Glide;
use crate::mixer::{self, Mixer};

use crate::cava;
use crate::layout;
use crate::metrics;
use crate::settings::{self, Settings};
use crate::clock::Clock;
use crate::dates;
use crate::launcher;
use crate::network;
use crate::notify::{self, Entry};
use crate::wallpaper::{self, Wallpaper};
use crate::session::{self, Session};
use crate::theme;
use crate::tray::{self, TrayMenu};
use crate::views;

// quanto esperar antes de recolher, para um escorregão do mouse não fechar
const LEAVE_DELAY: Duration = Duration::from_millis(220);
const ALERT_TIME: Duration = Duration::from_secs(3);
// a rolagem entre as abas
const SLIDE: Duration = Duration::from_millis(280);
const VOLUME_TIME: Duration = Duration::from_millis(1500);
// a troca de wallpaper no carrossel
const CAROUSEL: Duration = Duration::from_millis(240);

const RESIZE: Duration = Duration::from_millis(300);
const FADE: Duration = Duration::from_millis(220);

// a gota da frente chega antes da pílula, a de trás depois: o líquido estica entre elas
fn lead(value: f32) -> Glide {
    Glide::new(value).duration(motion(RESIZE).mul_f32(0.5))
}

fn trail(value: f32) -> Glide {
    Glide::new(value).duration(motion(RESIZE).mul_f32(1.25))
}

// toda animação respeita "velocidade" e "reduzir movimento" dos ajustes
fn motion(duration: Duration) -> Duration {
    duration.mul_f32(Settings::read().motion())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Rest,
    Peek,
    Alert,
    Panel,
    Session,
    Wallpaper,
    // o pedido de senha do polkit: sai da pílula como os menus, mas ninguém o fecha de fora
    Polkit,
}


// as páginas da tela de ajustes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    User,
    Appearance,
    Colors,
    Launcher,
    Wallpaper,
    Pill,
    Notifications,
    Behavior,
    Weather,
    Integrations,
    Widgets,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    // a primeira aba: a hora, o player, os botões e os mostradores
    Overview,
    // o menu do Umbriel: um painel à parte, mais largo
    Umbriel,
    Apps,
    Music,
    Calendar,
}

// as páginas que os botões da overview abrem (a ordem é a dos botões)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Notifications,
    Clipboard,
    Network,
    Mixer,
}

impl Section {
    pub const ALL: [Section; 4] = [Section::Notifications, Section::Clipboard, Section::Network, Section::Mixer];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

pub struct Shell {
    pub mode: Mode,
    pub tab: Tab,
    // a aba que está saindo enquanto a nova rola para dentro
    pub previous: Tab,
    // de 0 a 1: quanto da rolagem já passou
    pub slide: Glide,
    // mês do calendário; `None` é o mês de hoje
    pub month: Option<(i32, u32)>,
    pub alert: String,
    // quando o aviso é de volume: (nível, mudo)
    pub volume: Option<(u8, bool)>,
    pub query: String,
    pub selected: usize,
    // no mixer: mostrando a entrada (microfone) em vez da saída
    pub mixer_input: bool,
    // a gaveta aberta no control center
    pub drawer: Drawer,
    // a overview mostra a página de um botão no lugar de todo o corpo (`detail`); a página à vista,
    // a anterior e a rolagem entre elas (ou de volta à overview)
    pub detail: bool,
    pub detail_previous: bool,
    pub section: Section,
    pub section_previous: Section,
    pub section_slide: Glide,
    // a linha marcada pelo teclado na área do control center (só aparece depois de uma tecla)
    pub cc_cursor: usize,
    pub cc_keys: bool,
    // as gotas do líquido: uma corre à frente da pílula e outra fica para trás,
    // e entre elas a forma estica enquanto cresce ou encolhe
    pub lead: (Glide, Glide),
    pub trail: (Glide, Glide),
    // no menu de sessão: o botão marcado pelo teclado
    pub cursor: usize,
    // ação de sessão esperando o segundo clique
    pub confirm: Option<Session>,

    pub width: Glide,
    pub height: Glide,
    pub radius: Glide,
    pub fade: Animation,
    // a escala da janela: densidade da pílula ou dos menus, conforme o estado
    pub scale: Glide,
    // a engrenagem do painel está aberta
    pub settings: bool,
    // a página dos ajustes que está à vista
    pub page: SettingsPage,
    // a confirmação de "redefinir ajustes" está na tela
    pub confirm_reset: bool,
    // os grupos recolhidos da página de ajustes (página/título)
    pub collapsed: Vec<String>,
    // a busca nos ajustes: `None` fora dela, `Some(texto)` enquanto se digita; e o resultado escolhido
    pub find: Option<String>,
    pub find_selected: usize,

    // a notificação que está aparecendo na pílula
    pub toast: Option<Entry>,
    // o evento do sistema à vista na pílula (OSD) e o nome do dispositivo do volume
    pub osd: Option<Osd>,
    pub volume_device: String,
    // notificações que chegaram e ainda não foram vistas
    pub unread: u32,
    // seletor de wallpaper: o escolhido e a animação do carrossel (em cartões)
    pub wall_index: usize,
    pub wall_slide: Glide,

    // escolhendo a pasta dos wallpapers nos ajustes: a pasta aberta e a primeira linha
    pub browse: Option<PathBuf>,
    pub browse_first: usize,

    // a espiada acompanha a quantidade de workspaces
    workspaces_width: f32,
    // a pílula da bandeja só existe com ícones (0 = escondida)
    tray_width: f32,
    // a bandeja está aberta (só vale na espiada, ou no módulo dos botões da rolagem)
    pub tray_open: bool,
    // o modo de rolagem: a faixa de módulos e o gesto
    pub scroll: crate::scroller::Scroll,

    hovered: bool,
    polkit: bool,
    panel: bool,
    session_menu: bool,
    wallpaper_menu: bool,
    // o seletor de papel de parede com a lista de temas aberta, a primeira linha visível e quantas cabem
    pub wall_themes: bool,
    pub wall_themes_first: usize,
    pub wall_theme_rows: usize,
    // o menu de um ícone da bandeja está aberto: a espiada fica
    tray_menu: bool,
    // o mouse está em cima do menu de um ícone da bandeja
    menu_hovered: bool,
    alerting: bool,

    // cada mudança ganha um número, para um timer antigo não desfazer a nova
    hover_ticket: u64,
    tab_ticket: u64,
    alert_ticket: u64,
}

impl Service for Shell {
    fn new() -> Self {
        let resize = |value| Glide::new(value).duration(motion(RESIZE));

        Self {
            mode: Mode::Rest,
            tab: Tab::Overview,
            previous: Tab::Overview,
            slide: Glide::new(1.0),
            month: None,
            alert: String::new(),
            volume: None,
            query: String::new(),
            selected: 0,
            mixer_input: false,
            drawer: Drawer::Closed,
            detail: false,
            detail_previous: false,
            section: Section::Mixer,
            section_previous: Section::Mixer,
            section_slide: Glide::new(1.0),
            cc_cursor: 0,
            cc_keys: false,
            lead: (lead(metrics::REST_WIDTH), lead(theme::HEIGHT)),
            trail: (trail(metrics::REST_WIDTH), trail(theme::HEIGHT)),
            cursor: 0,
            confirm: None,
            width: resize(metrics::REST_WIDTH),
            height: resize(theme::HEIGHT),
            radius: resize(theme::HEIGHT / 2.0),
            fade: Animation::new(1.0),
            scale: resize(Settings::read().pill_scale()),
            settings: false,
            page: SettingsPage::User,
            confirm_reset: false,
            collapsed: Vec::new(),
            find: None,
            find_selected: 0,
            toast: None,
            osd: None,
            volume_device: String::new(),
            unread: 0,
            wall_index: 0,
            wall_slide: Glide::new(0.0),
            browse: None,
            browse_first: 0,
            wallpaper_menu: false,
            wall_themes: false,
            wall_themes_first: 0,
            wall_theme_rows: 0,
            workspaces_width: 80.0,
            tray_width: 0.0,
            tray_open: false,
            scroll: crate::scroller::Scroll::new(),
            hovered: false,
            polkit: false,
            panel: false,
            session_menu: false,
            tray_menu: false,
            menu_hovered: false,
            alerting: false,
            hover_ticket: 0,
            tab_ticket: 0,
            alert_ticket: 0,
        }
    }

    // só muda por entrada ou ipc
    fn listen() {}
}

impl Shell {
    // prioridade: menus (painel ou sessão) > aviso > espiada > repouso
    fn wanted(&self) -> Mode {
        if self.polkit {
            Mode::Polkit
        } else if self.session_menu {
            Mode::Session
        } else if self.wallpaper_menu {
            Mode::Wallpaper
        } else if self.panel {
            Mode::Panel
        } else if self.alerting {
            Mode::Alert
        } else if (self.hovered || self.tray_menu) && !crate::scroller::enabled() {
            Mode::Peek
        } else {
            Mode::Rest
        }
    }

    // troca de aba; com o menu já aberto, o conteúdo rola para a esquerda
    fn go(&mut self, tab: Tab) {
        if tab != self.tab {
            // de ou para o Umbriel o painel muda de largura; com os menus compactos, a overview também muda de
            // altura: só o fade, sem rolar
            let apart = [tab, self.tab].iter().any(|tab| tab == &Tab::Umbriel || (tab == &Tab::Overview && !views::menu_complete()));

            if self.panel && !apart {
                self.previous = self.tab;
                self.slide = Glide::new(0.0).duration(motion(SLIDE));
                self.slide.to(1.0);
            } else {
                // ao abrir o menu o conteúdo já aparece com o fade
                self.previous = tab;
                self.slide = Glide::new(1.0);
            }

            self.tab = tab;
        }

        self.month = None;
        self.settings = false;
        self.browse = None;
    }

    // menus do painel seguem a densidade dos menus; o resto, a da pílula
    pub fn target_scale(&self) -> f32 {
        let settings = Settings::read();

        match self.mode {
            Mode::Panel | Mode::Wallpaper | Mode::Polkit => settings.menus_scale(),
            _ => settings.pill_scale(),
        }
    }

    // a geometria da espiada: relógio no centro, o resto dos dois lados
    pub fn peek_layout(&self) -> layout::Peek {
        let settings = Settings::read();

        let show = layout::Show {
            music: settings.flag("pill_music"),
            date: settings.flag("pill_date"),
            workspaces: settings.flag("pill_workspaces"),
            volume: settings.flag("pill_volume"),
            clock: layout::clock_width(settings.flag("clock_24_hour"), settings.flag("clock_seconds")),
        };

        let toggle = self.tray_width > 0.0 && settings.flag("pill_tray");

        layout::peek(self.workspaces_width, toggle, show)
    }

    // a largura final de cada estado
    pub fn target_width(&self) -> f32 {
        match self.mode {
            // com notificações novas o sino ganha lugar ao lado da hora
            // na rolagem a largura é a do módulo à vista (ou o ponto do puxão)
            Mode::Rest if crate::scroller::enabled() => self.scroll_width(),
            Mode::Rest if self.unread > 0 => metrics::REST_UNREAD_WIDTH,
            Mode::Rest => metrics::REST_WIDTH,
            Mode::Peek => self.peek_layout().width,
            Mode::Alert if self.osd.is_some() => self.osd.as_ref().map_or(metrics::ALERT_WIDTH, views::osd_width),
            Mode::Alert if self.toast.is_some() && self.volume.is_none() => metrics::ALERT_TOAST_WIDTH,
            Mode::Alert => metrics::ALERT_WIDTH,
            Mode::Wallpaper => metrics::WALLPAPER_WIDTH,
            Mode::Panel if self.settings => metrics::SETTINGS_WIDTH,
            Mode::Panel if self.tab == Tab::Umbriel => metrics::UMBRIEL_WIDTH,
            Mode::Panel => metrics::PANEL_WIDTH,
            // cinco botões de 48, quatro vãos de 10 e as bordas
            Mode::Session => metrics::SESSION_WIDTH,
            Mode::Polkit => metrics::POLKIT_WIDTH,
        }
    }

    // repouso e espiada têm a mesma altura; aviso e painel abrem para baixo
    pub fn target_height(&self) -> f32 {
        match self.mode {
            Mode::Rest | Mode::Peek => theme::HEIGHT,
            Mode::Alert => metrics::ALERT_HEIGHT,
            Mode::Panel if self.settings => metrics::SETTINGS_HEIGHT,
            Mode::Panel if self.tab == Tab::Umbriel => metrics::UMBRIEL_HEIGHT,
            // a overview tem a altura dos menus completos, qualquer que seja a aparência
            Mode::Panel if views::menu_complete() || self.tab == Tab::Overview => metrics::PANEL_TALL,
            Mode::Panel => metrics::PANEL_HEIGHT,
            Mode::Session => metrics::SESSION_HEIGHT,
            Mode::Polkit => metrics::POLKIT_HEIGHT,
            Mode::Wallpaper if self.wall_themes => metrics::WALLPAPER_HEIGHT + views::wallpaper_themes_height(self.wall_theme_rows),
            Mode::Wallpaper => metrics::WALLPAPER_HEIGHT,
        }
    }

    fn target_radius(&self) -> f32 {
        match self.mode {
            Mode::Rest | Mode::Peek => theme::round_pill(theme::HEIGHT / 2.0),
            Mode::Alert => theme::round_pill(24.0),
            Mode::Session => theme::round_pill(28.0),
            Mode::Panel | Mode::Wallpaper | Mode::Polkit => theme::panel_radius(),
        }
    }

    // chamado depois de qualquer mudança: anima até o novo estado
    fn sync(&mut self) {
        let mode = self.wanted();

        if mode != self.mode {
            self.mode = mode;

            // o conteúdo novo aparece aos poucos
            self.fade = Animation::new(0.0).duration(motion(FADE));
            self.fade.to(1.0);
        }

        // a bandeja só fica aberta na espiada (ou, na rolagem, com os botões à vista)
        if self.mode != Mode::Peek && !(self.mode == Mode::Rest && self.scroll.module == crate::scroller::Module::Group && crate::scroller::enabled()) {
            self.tray_open = false;
        }

        self.sync_scroll();

        self.width.to(self.target_width());
        self.height.to(self.target_height());
        self.lead.0.to(self.target_width());
        self.lead.1.to(self.target_height());
        self.trail.0.to(self.target_width());
        self.trail.1.to(self.target_height());
        self.radius.to(self.target_radius());
        self.scale.to(self.target_scale());

        // o cava só roda com a aba de música na tela
        cava::set_wanted(self.mode == Mode::Panel && matches!(self.tab, Tab::Music | Tab::Overview));
    }
}

mod prefs;
mod peek;
mod panel;
mod alert;
mod osd;
mod ipc;
mod notes;
mod wall;
mod keys;
mod scroll;

pub use prefs::*;
pub use peek::*;
pub use panel::*;
pub use alert::*;
pub use osd::*;
pub use ipc::*;
pub use notes::*;
pub use wall::*;
pub use keys::*;
pub use scroll::*;
