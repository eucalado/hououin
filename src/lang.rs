// o idioma da interface: português do Brasil (o texto original do código) ou inglês dos EUA.
// Os textos do código estão em português e servem de chave: `tr` devolve o inglês da tabela
// (src/lang/en.rs) quando o idioma é o inglês; sem tradução na tabela, fica o original.
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use amane::Service;

use crate::settings::Settings;

mod en;

static ENGLISH: AtomicBool = AtomicBool::new(false);

fn table() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

    TABLE.get_or_init(|| en::EN.iter().copied().collect())
}

// o idioma do sistema, pela mesma ordem de variáveis que os programas usam
fn system_is_portuguese() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .is_some_and(|value| value.to_lowercase().starts_with("pt"))
}

// "auto" segue o sistema (português para quem usa pt, inglês para o resto)
fn wants_english(choice: &str) -> bool {
    match choice {
        "en" => true,
        "pt" => false,
        _ => !system_is_portuguese(),
    }
}

// lê o ajuste "Idioma"; chamada na partida e a cada Aplicar
pub fn sync() {
    let english = wants_english(Settings::read().text("language"));

    ENGLISH.store(english, Ordering::SeqCst);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::SeqCst)
}

// o texto no idioma de agora
pub fn tr(text: &str) -> Cow<'_, str> {
    if !english() {
        return Cow::Borrowed(text);
    }

    match table().get(text) {
        Some(translated) => Cow::Borrowed(translated),
        None => {
            missing(text);

            Cow::Borrowed(text)
        }
    }
}

// com HOUOUIN_LANG_DEBUG=1 cada texto sem tradução aparece uma vez no terminal
fn missing(text: &str) {
    static SEEN: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);

    if std::env::var_os("HOUOUIN_LANG_DEBUG").is_none() || text.trim().is_empty() {
        return;
    }

    let mut seen = SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    if seen.get_or_insert_with(Default::default).insert(text.to_string()) {
        eprintln!("[lang] sem tradução: {text}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_translated() {
        let mut seen = std::collections::HashSet::new();

        for (key, value) in en::EN {
            assert!(seen.insert(*key), "chave repetida: {key}");
            assert!(!value.trim().is_empty(), "tradução vazia: {key}");
        }
    }

    #[test]
    fn choice_decides_the_language() {
        assert!(wants_english("en"));
        assert!(!wants_english("pt"));
    }
}
