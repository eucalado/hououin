// pular para um ponto da faixa (o amane não tem isso pronto)
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

pub fn to(player: &str, from: Duration, to: Duration) {
    // o MPRIS recebe o deslocamento em microssegundos
    let offset = to.as_micros() as i64 - from.as_micros() as i64;
    let player = player.to_string();

    // arrastando chegam muitos pedidos: só o último, depois de parar, é enviado
    static LAST: AtomicU64 = AtomicU64::new(0);

    let ticket = LAST.fetch_add(1, Ordering::Relaxed) + 1;

    thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));

        if LAST.load(Ordering::Relaxed) != ticket {
            return;
        }

        let _ = Command::new("busctl")
            .args(["--user", "call", &player, "/org/mpris/MediaPlayer2"])
            .args(["org.mpris.MediaPlayer2.Player", "Seek", "x", "--"])
            .arg(offset.to_string())
            .status();
    });
}
