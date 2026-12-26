// captura de tela: `amane ipc call screenshot [tela|regiao]`, com `grim` e `slurp` (programas externos).
// A imagem vai para a pasta de capturas e para a área de transferência, e a pílula confirma.
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::lang::tr;
use crate::{clock, deps, resilient, state};

// uma captura de cada vez: a seleção de região espera o usuário, e um segundo pedido empilharia seletores
static BUSY: AtomicBool = AtomicBool::new(false);

// quanto o seletor de região espera a pessoa; passado isso é como um Esc, e uma nova captura volta a funcionar
const SELECT_TIMEOUT: Duration = Duration::from_secs(120);

// o `wl-copy` deixa o pai sair logo, então isto só dá prazo para recolhê-lo
const COPY_TIMEOUT: Duration = Duration::from_secs(30);

// a vez da captura: solta ao sair da thread, mesmo que a captura dê pânico ou termine por qualquer caminho
struct Turn;

impl Turn {
    fn take() -> Option<Self> {
        (!BUSY.swap(true, Ordering::AcqRel)).then_some(Self)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Area {
    Screen,
    Region,
}

fn area(arguments: &[String]) -> Option<Area> {
    match arguments.first().map(|word| word.trim().to_lowercase()).as_deref() {
        None | Some("") | Some("regiao") | Some("região") | Some("region") => Some(Area::Region),
        Some("tela") | Some("screen") => Some(Area::Screen),
        _ => None,
    }
}

// ~/Pictures/Screenshots (ou ~/Imagens/Screenshots, se a pasta de imagens da pessoa tem esse nome)
fn folder(home: &Path) -> PathBuf {
    let pictures = if home.join("Pictures").is_dir() || !home.join("Imagens").is_dir() { "Pictures" } else { "Imagens" };

    home.join(pictures).join("Screenshots")
}

// "Captura 2026-12-24 17-09-30.png" (ou "Screenshot ..." em inglês): sem ":" para não dar problema em outros
// sistemas de arquivos
fn file_name(epoch: i64) -> String {
    format!("{} {}.png", tr("Captura"), clock::stamp(epoch).replace(':', "-"))
}

// as respostas são para quem chamou (um terminal ou um script) e seguem o idioma do shell
pub fn ipc(arguments: &[String]) -> String {
    let Some(area) = area(arguments) else {
        return tr("uso: screenshot [regiao|tela]").into_owned();
    };

    if !deps::has("grim") || (area == Area::Region && !deps::has("slurp")) {
        state::alert(tr("Instale o grim e o slurp para capturar a tela").into_owned());

        return tr("grim ou slurp não instalado").into_owned();
    }

    let Some(turn) = Turn::take() else {
        return tr("ocupado").into_owned();
    };

    thread::spawn(move || {
        let result = capture(area);

        drop(turn);

        match result {
            Ok(Some(_)) => state::alert(tr("Captura salva").into_owned()),
            // Esc na seleção, ou ninguém escolheu a tempo: sem aviso
            Ok(None) => {}
            Err(why) => {
                state::alert(tr("A captura falhou").into_owned());
                crate::log::warn("captura", why);
            }
        }
    });

    tr("capturando").into_owned()
}

fn capture(area: Area) -> Result<Option<PathBuf>, String> {
    let home = std::env::var_os("HOME").map(PathBuf::from).ok_or("sem HOME")?;
    let folder = folder(&home);

    fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;

    let epoch = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0));
    let path = folder.join(file_name(epoch));

    let mut command = Command::new("grim");

    if area == Area::Region {
        // o seletor espera a pessoa, então o prazo é longo; Esc devolve erro (desistência)
        let Some(chosen) = resilient::output(&mut Command::new("slurp"), SELECT_TIMEOUT) else {
            crate::log::warn("captura", String::from("o slurp não respondeu a tempo"));

            return Ok(None);
        };

        if !chosen.status.success() {
            return Ok(None);
        }

        let geometry = String::from_utf8_lossy(&chosen.stdout).trim().to_string();

        if geometry.is_empty() {
            return Ok(None);
        }

        command.args(["-g", &geometry]);
    }

    let output = resilient::output(command.arg("--").arg(&path), Duration::from_secs(30)).ok_or("grim não respondeu")?;

    if !output.status.success() || !path.is_file() {
        let _ = fs::remove_file(&path);

        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    copy(&path);

    Ok(Some(path))
}

// a imagem também fica na área de transferência (se o wl-clipboard estiver instalado)
fn copy(path: &Path) {
    if !deps::has("wl-copy") {
        return;
    }

    let Ok(file) = File::open(path) else { return };

    let spawned = Command::new("wl-copy").args(["--type", "image/png"]).stdin(file).stdout(Stdio::null()).stderr(Stdio::null()).spawn();

    // o processo que sai precisa ser recolhido, senão fica como zumbi até o shell fechar
    if let Ok(child) = spawned {
        thread::spawn(move || {
            reap(child, COPY_TIMEOUT);
        });
    }
}

// espera o processo acabar; passado o prazo, mata e recolhe. Devolve se ele terminou sozinho
fn reap(mut child: std::process::Child, timeout: Duration) -> bool {
    let started = std::time::Instant::now();

    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();

                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn picks_the_area_from_the_word() {
        assert_eq!(area(&[]), Some(Area::Region));
        assert_eq!(area(&words(&["tela"])), Some(Area::Screen));
        assert_eq!(area(&words(&["Screen"])), Some(Area::Screen));
        assert_eq!(area(&words(&["regiao"])), Some(Area::Region));
        assert_eq!(area(&words(&["banana"])), None);
    }

    #[test]
    fn names_have_no_colon_and_end_in_png() {
        let name = file_name(1_766_606_970);

        assert!(name.starts_with(&format!("{} ", tr("Captura"))));
        assert!(name.ends_with(".png"));
        assert!(!name.contains(':'));
    }

    #[test]
    fn only_one_capture_runs_and_the_turn_comes_back_when_it_ends() {
        let first = Turn::take().expect("free");

        assert!(Turn::take().is_none());

        drop(first);

        assert!(Turn::take().is_some());
    }

    #[test]
    fn a_finished_child_is_reaped_and_a_stuck_one_is_killed() {
        let quick = Command::new("true").spawn().expect("true");

        assert!(reap(quick, Duration::from_secs(5)));

        let stuck = Command::new("sleep").arg("30").spawn().expect("sleep");
        let started = std::time::Instant::now();

        assert!(!reap(stuck, Duration::from_millis(100)));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn the_folder_follows_the_pictures_folder_name() {
        let home = std::env::temp_dir().join(format!("hououin-shot-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("Imagens")).unwrap();

        assert_eq!(folder(&home), home.join("Imagens/Screenshots"));

        fs::create_dir_all(home.join("Pictures")).unwrap();
        assert_eq!(folder(&home), home.join("Pictures/Screenshots"));

        let _ = fs::remove_dir_all(&home);
    }
}
