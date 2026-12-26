// OSD: eventos do sistema que aparecem na pílula por um instante e voltam ao relógio
use super::*;

const OSD_TIME: Duration = Duration::from_millis(1800);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    Caps,
    Num,
    Scroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKey {
    PlayPause,
    Next,
    Previous,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Osd {
    // a saída de áudio padrão mudou
    Output(String),
    // o microfone padrão ficou mudo (true) ou ativo (false)
    Mic(bool),
    Lock(Lock, bool),
    // a conexão mudou; Link::None é "sem rede"
    Network(network::Link, String),
    Workspace(u32),
    Media { key: MediaKey, title: String, artist: String, playing: bool },
}

impl Osd {
    // a chave do ajuste que liga este aviso
    fn setting(&self) -> &'static str {
        match self {
            Osd::Output(_) => "osd_volume",
            Osd::Mic(_) => "osd_mic",
            Osd::Lock(..) => "osd_keys",
            Osd::Network(..) => "osd_network",
            Osd::Workspace(_) => "osd_workspace",
            Osd::Media { .. } => "osd_media",
        }
    }
}

// com o mouse em cima ou um menu aberto, o evento já está à vista
fn busy(shell: &Shell) -> bool {
    shell.hovered || shell.panel || shell.session_menu || shell.wallpaper_menu || shell.tray_menu
}

pub fn osd(event: Osd) {
    // o aviso pode ser desligado nos ajustes
    if !Settings::read().flag(event.setting()) {
        return;
    }

    let mut shell = Shell::write();

    if busy(&shell) {
        return;
    }

    // um aviso de texto ou uma notificação na tela não são interrompidos
    if shell.alerting && shell.osd.is_none() && shell.volume.is_none() {
        return;
    }

    shell.osd = Some(event);
    shell.volume = None;
    shell.toast = None;
    show_alert(shell, OSD_TIME);
}

// o microfone, sem depender do evento do servidor de áudio chegar
pub fn mic_changed(muted: bool) {
    osd(Osd::Mic(muted));
}

// o que o player mostra agora: (título, artista, tocando)
fn now() -> Option<(String, String, bool)> {
    let media = Media::read();
    let player = media.active()?;

    let artist = if player.artist().is_empty() { player.name().to_string() } else { player.artist().to_string() };

    Some((player.title().to_string(), artist, player.playing()))
}

// uma tecla de mídia: espera o player reagir (o título novo, ou o estado novo) e mostra a faixa que começa.
// `before` é o que o player mostrava antes do comando
pub fn media_key(key: MediaKey, before: Option<(String, bool)>) {
    thread::spawn(move || {
        let waited = Duration::from_millis(100);

        // players demoram para trocar de faixa: espera até 2,5 s pela mudança
        for _ in 0..25 {
            thread::sleep(waited);

            let (Some((title, _, playing)), Some((old_title, old_playing))) = (now(), before.as_ref()) else {
                continue;
            };

            let changed = match key {
                MediaKey::PlayPause => playing != *old_playing,
                _ => title != *old_title,
            };

            if changed {
                break;
            }
        }

        let Some((title, artist, playing)) = now() else {
            return;
        };

        osd(Osd::Media { key, title, artist, playing });
    });
}
