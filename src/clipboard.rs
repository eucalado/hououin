// histórico da área de transferência: `wl-paste --watch` avisa a cada cópia (precisa do pacote wl-clipboard)
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::thread;

const LIMIT: usize = 40;
// uma cópia maior que isso não entra no histórico (um arquivo inteiro, um despejo de log)
const MAX_BYTES: usize = 1_000_000;

// as entradas são compartilhadas: ler o histórico a cada quadro copia só ponteiros, não o texto
static ITEMS: Mutex<Vec<Arc<str>>> = Mutex::new(Vec::new());
static MISSING: AtomicBool = AtomicBool::new(false);
static START: Once = Once::new();

fn items() -> std::sync::MutexGuard<'static, Vec<Arc<str>>> {
    ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// sobe o vigia uma vez; chamar de novo não faz nada
pub fn start() {
    START.call_once(|| {
        thread::spawn(watch);
    });
}

// (entradas do mais novo para o mais velho, wl-clipboard instalado)
pub fn history() -> (Vec<Arc<str>>, bool) {
    start();

    (items().clone(), !MISSING.load(Ordering::Relaxed))
}

// o que o vigia manda: cada cópia seguida de um byte NUL
fn push(text: &str) {
    let text = text.trim_end_matches('\n');

    if text.trim().is_empty() || text.len() > MAX_BYTES {
        return;
    }

    let mut items = items();

    items.retain(|item| &**item != text);
    items.insert(0, Arc::from(text));
    items.truncate(LIMIT);

    drop(items);

    amane::request_frame();
}

pub fn parse(chunk: &[u8]) -> Vec<String> {
    chunk
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).to_string())
        .collect()
}

fn watch() {
    let child = Command::new("wl-paste")
        .args(["--type", "text", "--watch", "sh", "-c", "cat; printf '\\0'"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();

    let Ok(mut child) = child else {
        MISSING.store(true, Ordering::Relaxed);
        return;
    };

    let Some(mut out) = child.stdout.take() else {
        return;
    };

    let mut pending: Vec<u8> = Vec::new();
    let mut buffer = [0u8; 4096];

    while let Ok(count) = out.read(&mut buffer) {
        if count == 0 {
            break;
        }

        pending.extend_from_slice(&buffer[..count]);

        // só entrega o que já terminou em NUL
        while let Some(end) = pending.iter().position(|byte| *byte == 0) {
            let entry: Vec<u8> = pending.drain(..=end).collect();

            for text in parse(&entry) {
                push(&text);
            }
        }
    }
}

// põe o texto de volta na área de transferência
pub fn copy(text: &str) {
    let Ok(mut child) = Command::new("wl-copy").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return;
    };

    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(text.as_bytes());
    }

    // o wl-copy fica em segundo plano segurando a seleção
    thread::spawn(move || {
        let _ = child.wait();
    });
}

// tira uma entrada do histórico (a seleção atual do sistema não muda)
pub fn remove(text: &str) {
    items().retain(|item| &**item != text);

    amane::request_frame();
}

// ao bloquear: some com o histórico e com o que está copiado agora (uma senha continuaria
// colável por quem sentasse na frente da tela bloqueada)
pub fn wipe() {
    clear();

    thread::spawn(|| {
        let _ = crate::resilient::output(Command::new("wl-copy").arg("--clear"), std::time::Duration::from_secs(5));
    });
}

pub fn clear() {
    items().clear();

    amane::request_frame();
}

#[cfg(test)]
mod tests {
    use super::*;

    // os testes mexem no mesmo histórico global: um de cada vez
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn shown() -> Vec<String> {
        items().iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn huge_copies_stay_out_of_the_history() {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        items().clear();

        push(&"a".repeat(MAX_BYTES + 1));
        assert!(items().is_empty());

        push("cabe");
        assert_eq!(shown(), ["cabe"]);

        items().clear();
    }

    #[test]
    fn remove_and_clear_drop_entries() {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        items().clear();

        push("um");
        push("dois");
        push("um\n");

        // repetir sobe a entrada em vez de duplicar
        assert_eq!(shown(), ["um", "dois"]);

        remove("um");
        assert_eq!(shown(), ["dois"]);

        clear();
        assert!(items().is_empty());
    }

    #[test]
    fn entries_split_on_nul() {
        assert_eq!(parse(b"um\0dois\0"), vec!["um".to_string(), "dois".to_string()]);
    }
}
