// poda das pastas de ~/.cache/hououin que crescem com o uso: capas e letras de música baixadas, cópias
// em PNG de papéis de parede e PNGs dos ícones da bandeja. Some o que não é usado há dias e, passando do limite de tamanho,
// o mais antigo primeiro. Quem usa um arquivo o "toca" (`used`), então o que está em uso não envelhece.
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

const DAY: u64 = 24 * 3600;
const MEGABYTE: u64 = 1024 * 1024;

// restos de um download ou conversão que não terminou
const PARTIAL_AGE: Duration = Duration::from_secs(3600);

// capas: pequenas e fáceis de baixar de novo
const ART_DAYS: u64 = 30;
const ART_LIMIT: u64 = 100 * MEGABYTE;

// cópias de papéis (até 4K): demoram a refazer, então ficam mais tempo
const WALL_DAYS: u64 = 60;
const WALL_LIMIT: u64 = 400 * MEGABYTE;

// letras: pequenas (alguns KB) e fáceis de buscar de novo, mas cada faixa nova custa uma ida à internet
const LYRICS_DAYS: u64 = 90;
const LYRICS_LIMIT: u64 = 20 * MEGABYTE;

// ícones da bandeja: minúsculos e refeitos na hora quando o programa se registra; um programa que troca
// o ícone toda hora (um medidor, um relógio) gera um arquivo novo a cada troca
const TRAY_DAYS: u64 = 14;
const TRAY_LIMIT: u64 = 30 * MEGABYTE;

// `keep`: arquivos que não podem sair de jeito nenhum (a cópia do papel que está aplicado)
pub fn sweep(keep: &[PathBuf]) {
    if let Some(folder) = crate::art::folder() {
        prune(&folder, Duration::from_secs(ART_DAYS * DAY), ART_LIMIT, keep, SystemTime::now());
    }

    if let Some(folder) = crate::lyrics::folder() {
        prune(&folder, Duration::from_secs(LYRICS_DAYS * DAY), LYRICS_LIMIT, keep, SystemTime::now());
    }

    prune(&crate::wallpaper::folder(), Duration::from_secs(WALL_DAYS * DAY), WALL_LIMIT, keep, SystemTime::now());

    if let Some(folder) = crate::tray::cache_folder() {
        prune(&folder, Duration::from_secs(TRAY_DAYS * DAY), TRAY_LIMIT, keep, SystemTime::now());
    }
}

// apaga o que está parado há mais de `max_age` e, se ainda passar de `max_bytes`, os mais antigos;
// devolve quantos arquivos saíram
pub fn prune(folder: &Path, max_age: Duration, max_bytes: u64, keep: &[PathBuf], now: SystemTime) -> usize {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };

    let mut removed = 0;
    let mut files: Vec<(PathBuf, SystemTime, u64)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();

        let Ok(meta) = entry.metadata() else { continue };

        if !meta.is_file() || keep.contains(&path) {
            continue;
        }

        let modified = meta.modified().unwrap_or(now);
        let age = now.duration_since(modified).unwrap_or_default();

        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let partial = name.contains(".part") || name.ends_with(".parcial");

        if age > max_age || (partial && age > PARTIAL_AGE) {
            removed += usize::from(fs::remove_file(&path).is_ok());
        } else {
            files.push((path, modified, meta.len()));
        }
    }

    let mut total: u64 = files.iter().map(|file| file.2).sum();

    // do mais antigo para o mais novo
    files.sort_by_key(|file| file.1);

    for (path, _, size) in files {
        if total <= max_bytes {
            break;
        }

        if fs::remove_file(&path).is_ok() {
            total -= size;
            removed += 1;
        }
    }

    removed
}

static TOUCHED: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

// marca o arquivo como usado agora (uma vez por execução): é o que o mantém fora da poda.
// Chamado pelas telas a cada desenho, por isso a conta é só uma consulta no conjunto
pub fn used(path: &Path) {
    {
        let mut touched = crate::resilient::lock(&TOUCHED);

        if !touched.get_or_insert_with(HashSet::new).insert(path.to_path_buf()) {
            return;
        }
    }

    if let Ok(file) = fs::OpenOptions::new().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("hououin-cache-{name}-{}", std::process::id()));

        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();

        path
    }

    // um arquivo de `size` bytes, parado há `days` dias
    fn file(folder: &Path, name: &str, size: usize, days: u64, now: SystemTime) -> PathBuf {
        let path = folder.join(name);

        fs::write(&path, vec![0u8; size]).unwrap();

        let handle = fs::OpenOptions::new().write(true).open(&path).unwrap();

        handle.set_modified(now - Duration::from_secs(days * DAY)).unwrap();

        path
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();

        names.sort();
        names
    }

    #[test]
    fn removes_what_is_too_old_and_keeps_the_rest() {
        let dir = folder("old");
        let now = SystemTime::now();

        file(&dir, "velho", 10, 40, now);
        file(&dir, "novo", 10, 2, now);

        assert_eq!(prune(&dir, Duration::from_secs(30 * DAY), 1000, &[], now), 1);
        assert_eq!(names(&dir), ["novo"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn over_the_limit_the_oldest_go_first() {
        let dir = folder("size");
        let now = SystemTime::now();

        file(&dir, "a", 400, 5, now);
        file(&dir, "b", 400, 3, now);
        file(&dir, "c", 400, 1, now);

        // 1200 bytes para um limite de 900: sai só o mais antigo
        assert_eq!(prune(&dir, Duration::from_secs(30 * DAY), 900, &[], now), 1);
        assert_eq!(names(&dir), ["b", "c"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_kept_file_survives_age_and_size() {
        let dir = folder("keep");
        let now = SystemTime::now();

        let wallpaper = file(&dir, "papel", 800, 90, now);

        file(&dir, "outro", 800, 1, now);

        prune(&dir, Duration::from_secs(30 * DAY), 500, &[wallpaper], now);

        assert_eq!(names(&dir), ["papel"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn leftover_partials_go_after_an_hour_but_a_fresh_one_stays() {
        let dir = folder("part");
        let now = SystemTime::now();

        file(&dir, "abandonado.part", 10, 1, now);
        file(&dir, "papel.part.png", 10, 1, now);
        file(&dir, "icone.123-0.parcial", 10, 1, now);

        let fresh = dir.join("baixando.part");

        fs::write(&fresh, b"x").unwrap();

        prune(&dir, Duration::from_secs(30 * DAY), 1000, &[], now);

        assert_eq!(names(&dir), ["baixando.part"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn using_a_file_makes_it_young_again() {
        let dir = folder("used");
        let now = SystemTime::now();

        let path = file(&dir, "capa", 10, 40, now);

        used(&path);

        assert_eq!(prune(&dir, Duration::from_secs(30 * DAY), 1000, &[], SystemTime::now()), 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_folder_is_not_an_error() {
        assert_eq!(prune(Path::new("/tmp/hououin-nao-existe-cache"), Duration::from_secs(1), 1, &[], SystemTime::now()), 0);
    }
}
