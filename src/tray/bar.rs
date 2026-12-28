// a barra de ícones abaixo da pílula: medidas e cliques
use super::*;

pub fn width_of(count: usize) -> f32 {
    if count == 0 {
        return 0.0;
    }

    count as f32 * SLOT + PADDING * 2.0
}

// clique: abre o programa (ou o menu, se o item só tem menu)
pub fn activate(item: &Item, x: f32) {
    close_menu();

    if item.menu_only {
        open_menu(item, x);
    } else {
        call(item, "Activate");
    }
}

// botão direito: o menu do item, desenhado pela própria pill
pub fn context_menu(item: &Item, x: f32) {
    open_menu(item, x);
}

pub fn secondary(item: &Item) {
    close_menu();
    call(item, "SecondaryActivate");
}

pub(super) fn call(item: &Item, method: &'static str) {
    let (service, path) = (item.service.clone(), item.path.clone());

    // alguns programas só respondem depois de mostrar a janela
    thread::spawn(move || {
        Bus::session().call(&service, &path, ITEM, method, &[Argument::Int(0), Argument::Int(0)]);
    });
}

// a bandeja: uma pílula pequena abaixo da estendida, centrada no botão da bandeja
pub const BAR_HEIGHT: f32 = 30.0;
pub const BAR_GAP: f32 = 6.0;
pub fn bar_top() -> f32 {
    theme::top() + theme::HEIGHT + BAR_GAP
}

// a borda esquerda da bandeja, na janela da pill (a espiada centralizada)
pub fn bar_left(target_width: f32, count: usize) -> f32 {
    let pill_left = (theme::WINDOW_WIDTH - target_width) / 2.0;
    let end = pill_left + target_width - layout::PADDING;
    // do fim: o botão de sessão, o vão e o botão da bandeja
    let button = end - layout::BUTTON - layout::gap() - layout::BUTTON / 2.0;
    let width = width_of(count);

    (button - width / 2.0).min(pill_left + target_width - width)
}

// onde fica o centro de um ícone
pub fn icon_x(index: usize, count: usize) -> f32 {
    let target = Shell::read().target_width();

    bar_left(target, count) + PADDING + index as f32 * SLOT + SLOT / 2.0
}

// ---------- o menu de contexto (com.canonical.dbusmenu) ----------
