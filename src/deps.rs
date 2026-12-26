// programas externos de que o shell depende: avisa na tela em vez de ficar mudo quando faltam
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

static FOUND: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|dir| Path::new(&dir).join(program).is_file()))
}

// o programa está no PATH? (a resposta fica guardada, porque as telas perguntam a cada desenho)
pub fn has(program: &str) -> bool {
    let mut found = FOUND.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    *found.get_or_insert_with(HashMap::new).entry(program.to_string()).or_insert_with(|| on_path(program))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_common_program_and_not_a_made_up_one() {
        assert!(has("sh"));
        assert!(!has("hououin-no-such-program"));
    }
}
