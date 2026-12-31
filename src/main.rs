// pill: um shell inteiro dentro de uma pill (etapa 7)
mod art;
mod panics;
mod paths;
mod atomic;
mod cache;
mod cava;
mod clipboard;
mod clock;
mod context;
mod deps;
mod lockkeys;
mod dates;
mod source;
mod integrations;
mod greeter_export;
mod hello;
mod lyrics;
mod typography;
mod hover;
mod icons;
mod fa;
mod glyph;
mod motion;
mod json;
mod launcher;
mod liquid;
mod resilient;
mod themes;
mod lock;
mod notify;
mod wallpaper;
mod layout;
mod metrics;
mod mixer;
mod network;
mod pill;
mod lang;
mod log;
mod polkit;
mod screenshot;
mod scroller;
mod seek;
mod session;
mod settings;
mod state;
mod theme;
mod system;
mod sysbus;
mod tray;
mod umbriel;
mod weather;
mod views;

use amane::{App, Apps, Service};

fn main() {
    panics::install();
    liquid::install();
    hover::install();

    // os ajustes primeiro: o tema consulta o que eles publicam
    drop(settings::Settings::read());
    // poda o cache em segundo plano, poupando a cópia do papel que está aplicado
    {
        let keep = wallpaper::kept();

        std::thread::spawn(move || cache::sweep(&keep));
    }

    wallpaper::sync_palette();

    // começa a ouvir o Umbriel antes do primeiro hover
    drop(umbriel::Workspaces::read());
    // a primeira varredura de aplicativos leva alguns segundos
    drop(Apps::read());
    drop(mixer::Mixer::read());
    drop(network::Network::read());
    drop(cava::Spectrum::read());
    // busca o clima já na partida, para a aba abrir com os dados
    drop(weather::Weather::read());
    // sobe a bandeja cedo, os programas procuram o watcher ao abrir
    drop(tray::Tray::read());
    // o servidor de notificações sobe junto com o histórico
    drop(notify::History::read());
    drop(system::System::read());
    clipboard::start();
    lockkeys::start();
    // o agente do polkit sobe só com o ajuste ligado
    polkit::sync();
    lang::sync();
    // o retrato do tema para o greeter, quando a pasta de entrada existir
    drop(greeter_export::GreeterExport::read());
    hello::start();
    typography::start();

    lock::watch();

    lock::idle_timeouts(App::new())
        .font(theme::FONT)
        // faixa invisível que reserva o espaço da pill em repouso
        .window(pill::reserve)
        .window(pill::view)
        .window(pill::menus)
        // o papel de parede, atrás de tudo
        .window_per_monitor(pill::background)
        // o menu dos ícones da bandeja, acima da pill
        .window(pill::tray_menu)
        // o menu de contexto da área de trabalho e a busca rápida
        .window_per_monitor(pill::context)
        // o guia de boas-vindas da primeira execução
        .window_per_monitor(pill::hello)
        .ipc("overview", state::ipc_panel)
        .ipc("panel", state::ipc_panel)
        .ipc("control", state::ipc_control)
        .ipc("umbriel", state::ipc_umbriel)
        .ipc("settings", state::ipc_settings)
        .ipc("toggle-launcher", state::ipc_launcher)
        .ipc("session", state::ipc_session)
        .ipc("alert", state::ipc_alert)
        .ipc("media", state::ipc_media)
        .ipc("calendar", state::ipc_calendar)
        .ipc("hello", hello::ipc)
        .ipc("tray", tray::ipc)
        .ipc("volume", state::ipc_volume)
        .ipc("lock", lock::ipc)
        .ipc("screenshot", screenshot::ipc)
        .lock(views::lock)
        .ipc("wallpaper", state::ipc_wallpaper)
        .run();
}
