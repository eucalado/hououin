// capas: arquivo local direto, endereço da internet é baixado uma vez
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::process::Command;
use std::thread;

use amane::Service;

#[derive(Default)]
pub struct Downloads {
    started: HashSet<String>,
    // muda quando uma capa chega, para a tela redesenhar
    finished: u32,
}

impl Service for Downloads {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {}
}

// `None` enquanto não há capa para mostrar. Chamado pela tela: não pode escrever
pub fn find(url: &str) -> Option<PathBuf> {
    // ler aqui faz a janela redesenhar quando um download terminar
    let _ = Downloads::read().finished;

    if let Some(path) = url.strip_prefix("file://") {
        return Some(PathBuf::from(decode(path))).filter(|path| path.is_file());
    }

    if !url.starts_with("https://") && !url.starts_with("http://") {
        return None;
    }

    let path = cache_path(url)?;

    if path.is_file() {
        // o que está em uso não envelhece para a poda do cache
        crate::cache::used(&path);

        return Some(path);
    }

    // a tela chama isto a cada desenho: sem pedido novo, não há nem thread
    if Downloads::read().started.contains(url) {
        return None;
    }

    let url = url.to_string();

    // a escrita acontece em outra thread, fora do desenho
    thread::spawn(move || download(url, path));

    None
}

// onde ficam as capas baixadas
pub fn folder() -> Option<PathBuf> {
    Some(crate::paths::cache()?.join("art"))
}

fn cache_path(url: &str) -> Option<PathBuf> {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);

    Some(folder()?.join(format!("{:x}", hasher.finish())))
}

fn download(url: String, path: PathBuf) {
    if !Downloads::write().started.insert(url.clone()) {
        return;
    }

    let partial = path.with_extension("part");

    let done = path.parent().is_some_and(|folder| std::fs::create_dir_all(folder).is_ok())
        && Command::new("curl")
            .args(["-sfL", "--max-time", "15", "--max-filesize", "5000000", "-o"])
            .arg(&partial)
            .arg("--")
            .arg(&url)
            .status()
            .is_ok_and(|status| status.success())
        && std::fs::rename(&partial, &path).is_ok();

    if done {
        Downloads::write().finished += 1;
    }
}

// caminhos vêm com %20 no lugar de espaço, e assim por diante
fn decode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| path.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());

        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_paths() {
        assert_eq!(decode("/tmp/M%C3%BAsica%20boa%.png"), "/tmp/Música boa%.png");
    }
}
