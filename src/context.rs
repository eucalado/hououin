// o menu de contexto da área de trabalho (clique direito no papel de parede) e a busca rápida de aplicativos
// que um dos itens abre no centro da tela
use std::sync::Mutex;
use std::time::Duration;

use amane::{Key, Point, Service};

use crate::launcher;
use crate::motion::Glide;
use crate::settings::Settings;
use crate::state::{self, SettingsPage, Tab};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Closed,
    Menu,
    Search,
}

// o tempo da abertura; "velocidade" e "reduzir movimento" dos ajustes valem aqui também
const OPENING: Duration = Duration::from_millis(260);
// a saída é mais curta: quem fecha não quer esperar
const LEAVING: Duration = Duration::from_millis(170);

#[derive(Default)]
pub struct Context {
    pub kind: Kind,
    // em qual monitor ele está
    pub monitor: String,
    // onde o clique caiu
    pub x: f32,
    pub y: f32,
    pub query: String,
    pub selected: usize,
    // 0 quando acabou de abrir, 1 quando já está no lugar
    appear: Option<Glide>,
    // fechando: ainda aparece enquanto some, mas já não recebe clique nem tecla
    leaving: bool,
}

impl Context {
    // quanto da abertura já foi feito (1 sem animação)
    pub fn opened(&self) -> f32 {
        self.appear.as_ref().map_or(1.0, Glide::value)
    }

    // desenhado na tela: aberto, ou ainda sumindo
    pub fn visible(&self) -> bool {
        self.kind != Kind::Closed && (!self.leaving || self.opened() > 0.001)
    }

    // aberto de verdade: recebe clique e tecla
    pub fn active(&self) -> bool {
        self.kind != Kind::Closed && !self.leaving
    }

    // a abertura recomeça: o menu que muda de lugar também "brota" de novo; se ainda estava sumindo,
    // continua de onde estava, sem salto
    fn restart(&mut self) {
        let from = if self.leaving { self.opened() } else { 0.0 };
        let duration = OPENING.mul_f32(Settings::read().motion());
        let mut appear = Glide::new(from).duration(duration);

        appear.to(1.0);
        self.appear = Some(appear);
        self.leaving = false;
    }

    fn leave(&mut self) {
        let duration = LEAVING.mul_f32(Settings::read().motion());
        let mut appear = Glide::new(self.opened()).duration(duration);

        appear.to(0.0);
        self.appear = Some(appear);
        self.leaving = true;
    }
}

impl Service for Context {
    fn new() -> Self {
        Self::default()
    }

    // só muda por clique, tecla ou troca de workspace
    fn listen() {}
}

// onde o ponteiro está sobre o papel de parede: o clique do botão direito não traz a posição
static POINTER: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));

pub fn moved(point: Point) {
    *POINTER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = (point.x, point.y);
}

// o botão direito na área de trabalho: abre o menu ali, fechando o que estivesse aberto
pub fn open_menu(monitor: &str) {
    let (x, y) = *POINTER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    let mut context = Context::write();

    context.kind = Kind::Menu;
    context.monitor = monitor.to_string();
    context.x = x;
    context.y = y;
    context.query.clear();
    context.selected = 0;
    context.restart();
}

pub fn close() {
    if !Context::read().active() {
        return;
    }

    Context::write().leave();
}

pub fn search() {
    let mut context = Context::write();

    context.kind = Kind::Search;
    context.query.clear();
    context.selected = 0;
    context.restart();
}

// os itens do menu
pub fn open_wallpaper_settings() {
    close();
    state::open_settings(SettingsPage::Wallpaper);
}

pub fn open_colors_settings() {
    close();
    state::open_settings(SettingsPage::Colors);
}

pub fn open_widgets_settings() {
    close();
    state::open_settings(SettingsPage::Widgets);
}

pub fn open_settings_home() {
    close();
    state::open_settings(SettingsPage::User);
}

pub fn open_control() {
    close();
    state::open(Tab::Overview);
}

// ---------- busca rápida ----------

pub fn results() -> Vec<amane::DesktopApp> {
    let query = Context::read().query.clone();

    // sem texto, só a barra
    if query.trim().is_empty() { Vec::new() } else { launcher::search(&query) }
}

pub fn move_selection(step: isize) {
    let count = results().len();

    let mut context = Context::write();

    context.selected = context.selected.saturating_add_signed(step).min(count.saturating_sub(1));
}

pub fn launch_selected() {
    let selected = Context::read().selected;

    if let Some(app) = results().get(selected) {
        launch(app);
    }
}

pub fn launch(app: &amane::DesktopApp) {
    close();
    launcher::launch(app);
}

fn typed(change: impl FnOnce(&mut String)) {
    let mut context = Context::write();

    change(&mut context.query);
    context.selected = 0;
}

pub fn key(key: Key) {
    {
        let context = Context::read();

        if !context.active() || context.kind != Kind::Search {
            return;
        }
    }

    match key {
        Key::Escape => close(),
        Key::Up => move_selection(-1),
        Key::Down | Key::Tab => move_selection(1),
        Key::Enter => launch_selected(),
        Key::Backspace => typed(|query| {
            query.pop();
        }),
        Key::Space => typed(|query| query.push(' ')),
        Key::Character(letter) => typed(|query| query.push(letter)),
        _ => {}
    }
}

// onde o menu fica: no ponto do clique, empurrado para dentro quando não cabe
pub fn place(x: f32, y: f32, width: f32, height: f32, screen: (f32, f32)) -> (f32, f32) {
    const EDGE: f32 = 8.0;

    (x.min(screen.0 - width - EDGE).max(EDGE), y.min(screen.1 - height - EDGE).max(EDGE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_stays_inside_the_screen() {
        let screen = (1600.0, 900.0);

        assert_eq!(place(100.0, 100.0, 220.0, 300.0, screen), (100.0, 100.0));
        // perto das bordas direita e de baixo, ele sobe e vai para a esquerda
        assert_eq!(place(1590.0, 890.0, 220.0, 300.0, screen), (1372.0, 592.0));
        // nunca passa da borda esquerda ou do topo
        assert_eq!(place(-5.0, -5.0, 220.0, 300.0, screen), (8.0, 8.0));
    }
}
