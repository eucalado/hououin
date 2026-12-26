// Caps, Num e Scroll Lock: os LEDs do teclado em /sys/class/leds avisam quando mudam
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::state::{self, Lock, Osd};

const KEYS: [(&str, Lock); 3] = [("::capslock", Lock::Caps), ("::numlock", Lock::Num), ("::scrolllock", Lock::Scroll)];

// algum LED dessa tecla está aceso? (None: nenhum teclado expõe o LED)
fn lit(suffix: &str) -> Option<bool> {
    lit_in(Path::new("/sys/class/leds"), suffix)
}

fn lit_in(root: &Path, suffix: &str) -> Option<bool> {
    let entries = fs::read_dir(root).ok()?;
    let mut found = false;
    let mut on = false;

    for entry in entries.flatten() {
        let name = entry.file_name();

        if !name.to_string_lossy().ends_with(suffix) {
            continue;
        }

        let Ok(value) = fs::read_to_string(entry.path().join("brightness")) else {
            continue;
        };

        found = true;
        on |= value.trim().parse::<u32>().is_ok_and(|value| value > 0);
    }

    found.then_some(on)
}

pub fn start() {
    thread::spawn(|| {
        let mut last: [Option<bool>; 3] = [None; 3];

        loop {
            let mut any = false;

            for (slot, (suffix, key)) in KEYS.iter().enumerate() {
                let Some(now) = lit(suffix) else {
                    continue;
                };

                any = true;

                // a primeira leitura só guarda o estado
                if last[slot].is_some_and(|before| before != now) {
                    state::osd(Osd::Lock(*key, now));
                }

                last[slot] = Some(now);
            }

            // sem LEDs no sistema (VM, teclado sem LED) quase não gasta nada
            thread::sleep(Duration::from_millis(if any { 250 } else { 5000 }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn led(root: &Path, name: &str, value: &str) {
        fs::create_dir_all(root.join(name)).unwrap();
        fs::write(root.join(name).join("brightness"), value).unwrap();
    }

    #[test]
    fn reads_the_led_of_each_key() {
        let root = std::env::temp_dir().join(format!("hououin-leds-{}", std::process::id()));

        led(&root, "input3::capslock", "1\n");
        led(&root, "input3::numlock", "0\n");
        led(&root, "input7::capslock", "0\n");

        // qualquer teclado aceso conta
        assert_eq!(lit_in(&root, "::capslock"), Some(true));
        assert_eq!(lit_in(&root, "::numlock"), Some(false));
        assert_eq!(lit_in(&root, "::scrolllock"), None);

        let _ = fs::remove_dir_all(&root);
    }
}
