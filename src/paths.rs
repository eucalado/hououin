// onde o hououin guarda suas coisas, pela especificação XDG: `XDG_CONFIG_HOME`, `XDG_STATE_HOME`,
// `XDG_CACHE_HOME` e `XDG_DATA_HOME` quando definidas (e absolutas), senão as pastas de sempre em ~
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const NAME: &str = "hououin";

// a variável vale se não está vazia e é um caminho absoluto (a especificação manda ignorar as outras)
fn resolve(variable: Option<OsString>, home: Option<&Path>, fallback: &str) -> Option<PathBuf> {
    match variable.map(PathBuf::from).filter(|path| path.is_absolute()) {
        Some(path) => Some(path),
        None => Some(home?.join(fallback)),
    }
}

pub fn home() -> Option<PathBuf> {
    env::var_os("HOME").filter(|home| !home.is_empty()).map(PathBuf::from)
}

fn base(variable: &str, fallback: &str) -> Option<PathBuf> {
    resolve(env::var_os(variable), home().as_deref(), fallback)
}

pub fn config_home() -> Option<PathBuf> {
    base("XDG_CONFIG_HOME", ".config")
}

pub fn state_home() -> Option<PathBuf> {
    base("XDG_STATE_HOME", ".local/state")
}

pub fn cache_home() -> Option<PathBuf> {
    base("XDG_CACHE_HOME", ".cache")
}

pub fn data_home() -> Option<PathBuf> {
    base("XDG_DATA_HOME", ".local/share")
}

// as pastas do próprio hououin
pub fn config() -> Option<PathBuf> {
    Some(config_home()?.join(NAME))
}

pub fn state() -> Option<PathBuf> {
    Some(state_home()?.join(NAME))
}

pub fn cache() -> Option<PathBuf> {
    Some(cache_home()?.join(NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_variable_when_it_is_absolute() {
        let home = Path::new("/home/ana");

        assert_eq!(resolve(Some("/dados/cfg".into()), Some(home), ".config"), Some(PathBuf::from("/dados/cfg")));
    }

    #[test]
    fn falls_back_to_the_home_folder() {
        let home = Path::new("/home/ana");

        assert_eq!(resolve(None, Some(home), ".config"), Some(PathBuf::from("/home/ana/.config")));
        // vazia ou relativa: ignorada
        assert_eq!(resolve(Some("".into()), Some(home), ".cache"), Some(PathBuf::from("/home/ana/.cache")));
        assert_eq!(resolve(Some("relativo/x".into()), Some(home), ".cache"), Some(PathBuf::from("/home/ana/.cache")));
    }

    #[test]
    fn without_a_home_and_without_a_variable_there_is_no_path() {
        assert_eq!(resolve(None, None, ".config"), None);
        assert_eq!(resolve(Some("/x".into()), None, ".config"), Some(PathBuf::from("/x")));
    }
}
