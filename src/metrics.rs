// o tamanho final da pílula em cada estado: um só lugar para ajustar, usado pelo estado e pelas telas
// (as medidas internas de cada tela continuam nela; aqui ficam só as que duas partes precisam combinar)

// repouso: sem e com o sino de notificações novas
pub const REST_WIDTH: f32 = 132.0;
pub const REST_UNREAD_WIDTH: f32 = 164.0;

// avisos: o padrão, o aviso de notificação e a altura comum
pub const ALERT_WIDTH: f32 = 360.0;
pub const ALERT_TOAST_WIDTH: f32 = 420.0;
pub const ALERT_HEIGHT: f32 = 64.0;

// menus: compacto, e completo (mais alto); a overview é mais larga que os outros
pub const PANEL_WIDTH: f32 = 460.0;
pub const PANEL_HEIGHT: f32 = 300.0;
pub const PANEL_TALL: f32 = 340.0;
pub const OVERVIEW_WIDTH: f32 = 728.0;
pub const UMBRIEL_WIDTH: f32 = 560.0;
pub const UMBRIEL_HEIGHT: f32 = 262.0;

// ajustes: o painel é o corpo (724 × 430) mais a margem em volta
pub const SETTINGS_MARGIN_X: f32 = 36.0;
pub const SETTINGS_MARGIN_Y: f32 = 70.0;
pub const SETTINGS_BODY_WIDTH: f32 = 724.0;
pub const SETTINGS_BODY_HEIGHT: f32 = 430.0;
pub const SETTINGS_WIDTH: f32 = SETTINGS_BODY_WIDTH + SETTINGS_MARGIN_X;
pub const SETTINGS_HEIGHT: f32 = SETTINGS_BODY_HEIGHT + SETTINGS_MARGIN_Y;

// seletor de papel de parede (a altura cresce com a lista de temas)
pub const WALLPAPER_WIDTH: f32 = 920.0;
pub const WALLPAPER_HEIGHT: f32 = 250.0;

// sessão: cinco botões de 48, quatro vãos de 10 e as bordas
pub const SESSION_WIDTH: f32 = 312.0;
pub const SESSION_HEIGHT: f32 = 76.0;

// pedido de senha do polkit
pub const POLKIT_WIDTH: f32 = 320.0;
pub const POLKIT_HEIGHT: f32 = 128.0;

// as relações que as telas supõem: se alguém mudar um número e quebrar uma delas, a compilação para aqui
const _: () = {
    assert!(PANEL_TALL > PANEL_HEIGHT);
    assert!(OVERVIEW_WIDTH > PANEL_WIDTH);
    assert!(REST_UNREAD_WIDTH > REST_WIDTH);
    assert!(ALERT_TOAST_WIDTH > ALERT_WIDTH);
};
