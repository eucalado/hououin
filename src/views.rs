// o conteúdo de cada estado
mod alert;
mod osd;
mod calendar;
mod floating;
mod card;
mod context;
mod control;
mod hello;
mod lock;
mod overview;
mod launcher;
mod mixer;
mod notifications;
mod toast;
mod wallpaper;
mod music;
mod player;
mod volume;
mod panel;
mod polkit;
mod peek;
mod rest;
mod scroller;
mod session;
mod settings;
mod tray_menu;
mod umbriel;
mod workspaces;

pub use alert::view as alert;
pub use osd::{view as osd, width as osd_width};
pub use notifications::{bell, view as notifications};
pub use toast::view as toast;
pub use wallpaper::{
    BUILTIN as WALLPAPER_BUILTIN, THEME_ROWS as WALLPAPER_THEME_ROWS, theme_rows as wallpaper_theme_rows,
    theme_rows_total as wallpaper_theme_rows_total, themes_height as wallpaper_themes_height, view as wallpaper,
};
pub use volume::view as volume;
pub use card::card;
pub use hello::window as hello_window;
pub use context::{menu as context_menu, search as context_search, shown as context_shown};
pub use floating::view as floating;
pub use panel::{complete as menu_complete, view as panel};
pub use peek::{tray_bar, view as peek};
pub use polkit::view as polkit;
pub use rest::view as rest;
pub use scroller::view as scroller;
pub use session::view as session;
pub use settings::{PAGES as SETTINGS_PAGES, fill as fill_settings, hits as settings_hits, view as settings};
pub use tray_menu::view as tray_menu;

use amane::{Center, Rectangle, Text};

use crate::theme;

pub fn label(text: &str, size: f32) -> Text {
    // tamanho, espessura e família vêm dos ajustes de letra da superfície que está sendo desenhada
    let line = Text::new(crate::lang::tr(text))
        .size(size * crate::typography::scale())
        .weight(crate::typography::weight(size))
        .color(theme::text());

    match crate::typography::family() {
        Some(family) => line.font(&family),
        None => line,
    }
}

// uma cápsula com texto no meio, no jeito da barra do suzuha
pub fn capsule(text: &str, width: f32) -> Rectangle {
    Rectangle::new()
        .width(width)
        .height(24.0)
        .radius(theme::round_pill(12.0))
        .fill(theme::chip_pill(theme::surface()))
        .align_child(Center, Center)
        .child(label(text, 12.0))
}

pub use lock::view as lock;
