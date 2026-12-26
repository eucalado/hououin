// registro em arquivo: ~/.local/state/hououin/hououin.log (ou $XDG_STATE_HOME/hououin).
// Pelo `amane run` ou pelo autostart não há terminal para ler, então o que só ia para o stderr se perdia.
// Cada linha leva data, nível e origem; passado do limite, o arquivo vira hououin.log.1 (só um
// antigo é guardado), então o total não passa de uns 1 MB.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 512 * 1024;

// a mesma linha repetida em seguida (um erro que volta a cada tentativa) entra uma vez por minuto
const REPEAT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
enum Level {
    Warn,
    Error,
}

impl Level {
    fn name(self) -> &'static str {
        match self {
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }
}

// algo deu errado, mas o shell segue
pub fn warn(origin: &str, text: impl AsRef<str>) {
    eprintln!("[{origin}] {}", text.as_ref());

    record(Level::Warn, origin, text.as_ref());
}

// uma função inteira parou de funcionar
pub fn error(origin: &str, text: impl AsRef<str>) {
    eprintln!("[{origin}] {}", text.as_ref());

    record(Level::Error, origin, text.as_ref());
}

// só no arquivo: para quem já escreve no terminal por conta própria (o gancho de pânico)
pub fn panic(text: &str) {
    record(Level::Error, "pânico", text);
}

fn path() -> Option<PathBuf> {
    // os testes não sujam o registro de quem os roda
    if cfg!(test) {
        return None;
    }

    Some(crate::paths::state()?.join("hououin.log"))
}

static LAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn record(level: Level, origin: &str, text: &str) {
    let Some(path) = path() else { return };

    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0));
    let body = format!("{:<5} {origin}: {}", level.name(), text.replace('\n', " | "));

    {
        let mut last = crate::resilient::lock(&LAST);

        if last.as_ref().is_some_and(|(line, at)| *line == body && at.elapsed() < REPEAT) {
            return;
        }

        *last = Some((body.clone(), Instant::now()));
    }

    append(&path, &format!("{} {body}\n", crate::clock::stamp(seconds)), MAX_BYTES);
}

fn append(path: &Path, line: &str, max_bytes: u64) {
    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    if fs::metadata(path).is_ok_and(|meta| meta.len() > max_bytes) {
        let _ = fs::rename(path, path.with_extension("log.1"));
    }

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_keeping_one_old_file() {
        let folder = std::env::temp_dir().join(format!("hououin-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);

        let log = folder.join("hououin.log");

        append(&log, "um\n", 10);
        append(&log, "dois\n", 10);

        assert_eq!(fs::read_to_string(&log).unwrap(), "um\ndois\n");

        // passou de 10 bytes: o arquivo velho vira .1 e o novo recomeça
        append(&log, "tres\n", 5);

        assert_eq!(fs::read_to_string(folder.join("hououin.log.1")).unwrap(), "um\ndois\n");
        assert_eq!(fs::read_to_string(&log).unwrap(), "tres\n");

        // a próxima rotação troca o .1, sem acumular arquivos
        append(&log, "quatro\n", 3);

        assert_eq!(fs::read_to_string(folder.join("hououin.log.1")).unwrap(), "tres\n");
        assert_eq!(fs::read_to_string(&log).unwrap(), "quatro\n");

        let _ = fs::remove_dir_all(&folder);
    }
}
