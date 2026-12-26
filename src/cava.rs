// o espectro vem do `cava`, que só roda enquanto a aba de música está aberta
use std::env;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use amane::Service;

pub const BARS: usize = 34;

static WANTED: Mutex<bool> = Mutex::new(false);
static OPENED: Condvar = Condvar::new();

pub fn set_wanted(wanted: bool) {
    *crate::resilient::lock(&WANTED) = wanted;

    if wanted {
        OPENED.notify_all();
    }
}

fn wanted() -> bool {
    *crate::resilient::lock(&WANTED)
}

// dorme, sem acordar à toa, até alguém querer o espectro
fn wait_until_wanted() {
    let wanted = crate::resilient::lock(&WANTED);

    drop(OPENED.wait_while(wanted, |wanted| !*wanted).unwrap_or_else(PoisonError::into_inner));
}

#[derive(Default)]
pub struct Spectrum {
    // de 0 a 100, uma por barra
    pub bars: Vec<u8>,
    pub missing: bool,
}

impl Service for Spectrum {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {
        let mut backoff = crate::resilient::Backoff::new(Duration::from_secs(1), Duration::from_secs(30));

        loop {
            wait_until_wanted();

            let started = std::time::Instant::now();
            let failed = !run();

            publish(Vec::new(), failed);

            // o cava que some ou cai de novo e de novo não é reaberto a cada instante
            if failed {
                backoff.pause(started.elapsed());
            }
        }
    }
}

fn start() -> Option<Child> {
    let folder = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"));
    let config = format!("{folder}/hououin-cava.conf");

    std::fs::write(
        &config,
        format!(
            "[general]\nbars = {BARS}\nframerate = 30\n\n[output]\nmethod = raw\n\
             raw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = 100\n\
             channels = mono\n"
        ),
    )
    .ok()?;

    Command::new("cava")
        .args(["-p", &config])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

// `false` quando o cava não existe ou saiu sozinho
fn run() -> bool {
    let Some(mut child) = start() else {
        return false;
    };

    let Some(stdout) = child.stdout.take() else {
        return false;
    };

    let (sender, lines) = mpsc::channel();

    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });

    let mut alive = true;

    while wanted() {
        match lines.recv_timeout(Duration::from_millis(150)) {
            Ok(line) => publish(parse(&line), false),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                alive = false;
                break;
            }
        }
    }

    let _ = child.kill();
    let _ = child.wait();

    alive
}

fn parse(line: &str) -> Vec<u8> {
    line.split(';')
        .filter_map(|value| value.trim().parse().ok())
        .take(BARS)
        .collect()
}

fn publish(bars: Vec<u8>, missing: bool) {
    {
        let spectrum = Spectrum::read();

        // em silêncio nada muda, então nada é redesenhado
        if spectrum.bars == bars && spectrum.missing == missing {
            return;
        }
    }

    let mut spectrum = Spectrum::write();

    spectrum.bars = bars;
    spectrum.missing = missing;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_one_frame() {
        assert_eq!(parse("0;50;100;"), [0, 50, 100]);
    }
}
