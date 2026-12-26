// avisos e volume na pílula
use super::*;

pub fn alert(message: String) {
    let mut shell = Shell::write();

    shell.alert = message;
    shell.osd = None;
    shell.volume = None;
    shell.toast = None;
    show_alert(shell, ALERT_TIME);
}

// o volume mudou por fora (teclado, outro programa)
pub fn volume_changed(volume: u8, muted: bool) {
    // o nome do dispositivo, lido antes de pegar o estado da pílula
    let device = Mixer::read().device.clone();

    if !Settings::read().flag("osd_volume") {
        return;
    }

    let mut shell = Shell::write();

    // com o mouse em cima ou um menu aberto o volume já está à vista
    if shell.hovered || shell.panel || shell.session_menu || shell.wallpaper_menu || shell.tray_menu {
        return;
    }

    // um aviso de texto na tela não é interrompido
    if shell.alerting && shell.volume.is_none() && shell.osd.is_none() {
        return;
    }

    shell.volume = Some((volume, muted));
    shell.volume_device = device;
    shell.osd = None;
    shell.toast = None;
    show_alert(shell, VOLUME_TIME);
}

pub(super) fn show_alert(mut shell: impl DerefMut<Target = Shell>, time: Duration) {
    shell.alert_ticket += 1;
    shell.alerting = true;
    // um aviso novo por cima de outro só troca o conteúdo
    shell.sync();

    let ticket = shell.alert_ticket;

    drop(shell);

    thread::spawn(move || {
        thread::sleep(time);

        let mut shell = Shell::write();

        if shell.alert_ticket == ticket {
            shell.alerting = false;
            shell.sync();
        }
    });
}

// clicar na bolha: se for uma notificação, leva ao programa que a mandou
pub fn alert_click() {
    let entry = {
        let shell = Shell::read();

        if shell.osd.is_none() && shell.volume.is_none() { shell.toast.clone() } else { None }
    };

    dismiss_alert();

    if let Some(entry) = entry {
        crate::notify::goto(entry);
    }
}

pub fn dismiss_alert() {
    let mut shell = Shell::write();

    shell.alerting = false;
    shell.sync();
}

// amane ipc call alert "uma mensagem"
pub fn ipc_alert(arguments: &[String]) -> String {
    let message = if arguments.is_empty() {
        String::from("Aviso de teste")
    } else {
        arguments.join(" ")
    };

    alert(message);

    String::from("ok")
}

// ---------- notificações ----------

// amane ipc call volume up|down|mute|mic-mute|<0-100>: para as teclas de volume do compositor
pub fn ipc_volume(arguments: &[String]) -> String {
    // o microfone padrão: liga ou desliga e avisa o novo estado na pílula
    if matches!(arguments.first().map(String::as_str), Some("mic-mute" | "mic")) {
        let Some(microphone) = Mixer::read().input.first().filter(|c| c.kind == mixer::Kind::Source).cloned() else {
            return String::from("sem microfone");
        };

        mixer::toggle_mute(microphone.kind, microphone.index);

        mic_changed(!microphone.muted);

        return String::from("ok");
    }

    let Some(channel) = Mixer::read().master().cloned() else {
        return String::from("sem saída de áudio");
    };

    // o que o volume vai ser: a leitura do servidor só volta depois e não avisa mudança que a própria
    // pílula fez, então o aviso sai daqui (e também no limite, em 0% ou 100%)
    let (volume, muted) = match arguments.first().map(String::as_str) {
        Some("up") => (nudge_volume_of(&channel, VOLUME_STEP), channel.muted),
        Some("down") => (nudge_volume_of(&channel, -VOLUME_STEP), channel.muted),
        Some("mute") | Some("toggle-mute") => {
            mixer::toggle_mute(channel.kind, channel.index);

            (channel.volume, !channel.muted)
        }
        Some(number) => match number.parse::<u8>() {
            Ok(volume) => {
                mixer::set_volume(channel.kind, channel.index, volume);

                (volume.min(100), false)
            }
            Err(_) => return format!("comando desconhecido: {number}"),
        },
        None => return format!("{}%", channel.volume),
    };

    volume_changed(volume, muted);

    String::from("ok")
}

