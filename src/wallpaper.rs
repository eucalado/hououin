// papel de parede: a pasta, a lista de imagens e o que está aplicado
use std::path::{Path, PathBuf};
use std::{env, fs};

use std::sync::Mutex;
use std::thread;

use amane::{Animation, Easing, Palette, Service};

use crate::settings::Settings;

const EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "bmp"];

pub struct Wallpaper {
    pub folder: Option<PathBuf>,
    // as imagens da pasta, em ordem alfabética
    pub files: Vec<PathBuf>,
    pub current: Option<PathBuf>,
    // a imagem de antes, enquanto a troca anima, e o andamento dela (0 a 1)
    pub previous: Option<PathBuf>,
    pub fade: Animation,
}

impl Service for Wallpaper {
    fn new() -> Self {
        let (folder, current) = load();

        let folder = folder.or_else(default_folder);
        let files = folder.as_deref().map(scan).unwrap_or_default();

        prepare(files.clone());

        Self {
            folder,
            files,
            current,
            previous: None,
            fade: Animation::new(1.0),
        }
    }

    // o sorteio: de tempos em tempos escolhe outra imagem da pasta
    fn listen() {
        let mut last = std::time::Instant::now();

        loop {
            thread::sleep(std::time::Duration::from_secs(5));

            let (on, minutes) = {
                let settings = Settings::read();

                (settings.flag("wallpaper_shuffle"), settings.number("wallpaper_shuffle_minutes").clamp(1.0, 600.0))
            };

            if !on {
                last = std::time::Instant::now();
                continue;
            }

            if last.elapsed().as_secs_f32() < minutes * 60.0 {
                continue;
            }

            last = std::time::Instant::now();

            refresh();

            let pick = {
                let wallpaper = Wallpaper::read();

                random_other(&wallpaper.files, wallpaper.current.as_deref())
            };

            if let Some(path) = pick {
                apply(path);
            }
        }
    }
}

// uma imagem qualquer da lista que não seja a de agora
fn random_other(files: &[PathBuf], current: Option<&Path>) -> Option<PathBuf> {
    let others: Vec<&PathBuf> = files.iter().filter(|file| Some(file.as_path()) != current).collect();

    if others.is_empty() {
        return None;
    }

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos() as usize);

    Some(others[nanos % others.len()].clone())
}

impl Wallpaper {
    // onde a imagem aplicada está na lista (ou 0)
    pub fn position(&self) -> usize {
        self.current
            .as_ref()
            .and_then(|current| self.files.iter().position(|file| file == current))
            .unwrap_or(0)
    }
}

// o nome que aparece embaixo do cartão
pub fn name(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| EXTENSIONS.contains(&extension.to_lowercase().as_str()))
}

// o amane só decodifica PNG e JPEG (pela assinatura, não pela extensão)
fn native(path: &Path) -> bool {
    use std::io::Read;

    let mut head = [0u8; 8];

    fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut head))
        .is_ok_and(|()| head.starts_with(&[0x89, b'P', b'N', b'G']) || head.starts_with(&[0xFF, 0xD8, 0xFF]))
}

// onde fica a cópia em PNG de uma imagem que o amane não lê (WebP, BMP, AVIF...)
fn converted(path: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();

    path.hash(&mut hasher);

    if let Ok(meta) = fs::metadata(path) {
        meta.len().hash(&mut hasher);
        meta.modified().ok().hash(&mut hasher);
    }

    folder().join(format!("{:016x}.png", hasher.finish()))
}

// o fator das miniaturas guardadas em memória: 1.0 pede a cópia no tamanho em que a imagem aparece (tela de
// escala 1); 2.0 dobra, para telas de escala 2, ao custo de quatro vezes a memória. O amane não solta as cópias
const THUMB: f32 = 1.0;

// pixels de uma miniatura que aparece com `shown` unidades de tela
pub fn thumb(shown: f32) -> u32 {
    (shown * THUMB).round().max(1.0) as u32
}

// a largura e a altura de um PNG ou JPEG, lidas só do cabeçalho; a última consultada fica guardada,
// porque a faixa do menu pergunta a cada quadro
pub fn size(path: &Path) -> Option<(u32, u32)> {
    type Known = Option<(PathBuf, Option<(u32, u32)>)>;

    static LAST: Mutex<Known> = Mutex::new(None);

    let mut last = LAST.lock().ok()?;

    if let Some((_, size)) = last.as_ref().filter(|(known, _)| known == path) {
        return *size;
    }

    let size = fs::read(path).ok().and_then(|bytes| read_size(&bytes));

    *last = Some((path.to_path_buf(), size));

    size
}

fn read_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let be32 = |at: usize| bytes.get(at..at + 4).map(|part| u32::from_be_bytes([part[0], part[1], part[2], part[3]]));
    let be16 = |at: usize| bytes.get(at..at + 2).map(|part| u32::from(u16::from_be_bytes([part[0], part[1]])));

    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some((be32(16)?, be32(20)?)).filter(|&(width, height)| width > 0 && height > 0);
    }

    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }

    // JPEG: anda pelos blocos até o de quadro (SOF), que traz a altura e a largura
    let mut at = 2;

    while at + 4 <= bytes.len() {
        if bytes[at] != 0xFF {
            return None;
        }

        let marker = bytes[at + 1];

        if marker == 0xFF {
            at += 1;
            continue;
        }

        let length = be16(at + 2)? as usize;

        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            return Some((be16(at + 7)?, be16(at + 5)?)).filter(|&(width, height)| width > 0 && height > 0);
        }

        at += 2 + length;
    }

    None
}

// onde ficam as cópias em PNG
pub fn folder() -> PathBuf {
    crate::paths::cache().unwrap_or_else(|| PathBuf::from("/tmp/hououin")).join("wall")
}

// a cópia do papel aplicado: a poda do cache não pode apagá-la
pub fn kept() -> Vec<PathBuf> {
    Wallpaper::read().current.iter().filter(|path| !native(path)).map(|path| converted(path)).collect()
}

// o arquivo que o amane consegue desenhar: o próprio, ou a cópia em PNG se já existir
pub fn shown(path: &Path) -> PathBuf {
    if native(path) {
        return path.to_path_buf();
    }

    let copy = converted(path);

    if copy.exists() {
        crate::cache::used(&copy);

        copy
    } else {
        path.to_path_buf()
    }
}

// faz a cópia em PNG (ImageMagick ou ffmpeg); devolve se deu certo
fn convert(path: &Path) -> bool {
    use std::process::Command;

    if native(path) {
        return true;
    }

    let copy = converted(path);

    if copy.exists() {
        crate::cache::used(&copy);

        return true;
    }

    if let Some(parent) = copy.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let partial = copy.with_extension("part.png");

    let run = |program: &str, args: &[&std::ffi::OsStr]| {
        // uma conversão que não termina em um minuto é abandonada
        crate::resilient::output(Command::new(program).args(args), std::time::Duration::from_secs(60))
            .is_some_and(|output| output.status.success())
    };

    let input = path.as_os_str();
    let output = partial.as_os_str();
    let first = std::ffi::OsString::from(format!("{}[0]", path.display()));

    let done = run("magick", &[first.as_os_str(), "-resize".as_ref(), "3840x2160>".as_ref(), output])
        || run("convert", &[first.as_os_str(), "-resize".as_ref(), "3840x2160>".as_ref(), output])
        || run(
            "ffmpeg",
            &["-y".as_ref(), "-v".as_ref(), "error".as_ref(), "-i".as_ref(), input, "-frames:v".as_ref(), "1".as_ref(), "-vf".as_ref(), "scale='min(3840,iw)':-2".as_ref(), output],
        );

    if done && fs::rename(&partial, &copy).is_ok() {
        return true;
    }

    let _ = fs::remove_file(&partial);

    crate::log::warn("wallpaper", format!("não consegui ler {} (instale imagemagick ou ffmpeg, ou use PNG/JPEG)", path.display()));

    false
}

// converte em segundo plano as imagens da pasta que o amane não lê, para as miniaturas aparecerem
fn prepare(files: Vec<PathBuf>) {
    thread::spawn(move || {
        let mut any = false;

        for file in files.iter().filter(|file| !native(file)) {
            any |= convert(file);
        }

        if any {
            // acorda a tela para desenhar as miniaturas novas
            drop(Wallpaper::write());
        }
    });
}

pub fn scan(folder: &Path) -> Vec<PathBuf> {
    scan_checked(folder).unwrap_or_default()
}

// `None` quando a pasta não pode ser lida (sumiu, desmontada): a lista de antes vale
fn scan_checked(folder: &Path) -> Option<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_image(path))
        .collect();

    files.sort_by_key(|path| name(path).to_lowercase());

    Some(files)
}

// relê a pasta: imagens que chegaram ou saíram depois do início aparecem sem reiniciar o shell.
// Diz se a lista mudou; só nesse caso o estado é escrito (e a tela redesenhada).
pub fn refresh() -> bool {
    let Some(folder) = Wallpaper::read().folder.clone() else {
        return false;
    };

    let Some(files) = scan_checked(&folder) else {
        return false;
    };

    if Wallpaper::read().files == files {
        return false;
    }

    let mut wallpaper = Wallpaper::write();

    // a pessoa pode ter trocado de pasta enquanto a leitura corria
    if wallpaper.folder.as_deref() != Some(folder.as_path()) {
        return false;
    }

    wallpaper.files = files;

    prepare(wallpaper.files.clone());

    true
}

// as subpastas, sem as escondidas
pub fn subfolders(folder: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with('.'))
        })
        .collect();

    folders.sort_by_key(|path| name_of(path).to_lowercase());

    folders
}

pub fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

// "/home/eu/Imagens" vira "~/Imagens"
pub fn short(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();

    match env::var("HOME") {
        Ok(home) if !home.is_empty() => match text.strip_prefix(&home) {
            Some(rest) => format!("~{rest}"),
            None => text,
        },
        _ => text,
    }
}

pub fn home() -> PathBuf {
    PathBuf::from(env::var("HOME").unwrap_or_else(|_| String::from("/")))
}

fn default_folder() -> Option<PathBuf> {
    let home = home();

    ["Pictures/Wallpapers", "Imagens/Wallpapers", "Pictures", "Imagens"]
        .iter()
        .map(|name| home.join(name))
        .find(|path| path.is_dir())
}

// escolhe a pasta e guarda
pub fn set_folder(folder: PathBuf) {
    {
        let mut wallpaper = Wallpaper::write();

        wallpaper.files = scan(&folder);
        wallpaper.folder = Some(folder);

        prepare(wallpaper.files.clone());

        save(wallpaper.folder.as_deref(), wallpaper.current.as_deref());
    }
}

// aplica a imagem na tela e guarda
pub fn apply(path: PathBuf) {
    // formato que o amane não lê: converte antes de trocar (fora da thread da tela)
    if !native(&path) && !converted(&path).exists() {
        thread::spawn(move || {
            if convert(&path) {
                apply(path);
            }
        });

        return;
    }

    {
        let mut wallpaper = Wallpaper::write();

        let (milliseconds, none) = {
            let settings = Settings::read();

            (
                settings.number("wallpaper_duration").clamp(0.0, 5000.0) * settings.motion(),
                settings.text("wallpaper_transition") == "none",
            )
        };

        wallpaper.previous = wallpaper.current.take();
        wallpaper.current = Some(path);

        // sem transição a troca é na hora
        let duration = std::time::Duration::from_millis(if none { 0 } else { milliseconds as u64 });

        wallpaper.fade = Animation::new(0.0).duration(duration).easing(Easing::Out);
        wallpaper.fade.to(1.0);

        save(wallpaper.folder.as_deref(), wallpaper.current.as_deref());
    }

    if Settings::read().flag("follow_wallpaper") {
        thread::spawn(sync_palette);
    }
}

// a imagem da última paleta lida, para não decodificar a mesma duas vezes
static PALETTE_OF: Mutex<Option<PathBuf>> = Mutex::new(None);

// as cores dinâmicas saem da imagem aplicada (16 cores bastam para um tema inteiro)
pub fn sync_palette() {
    let Some(path) = Wallpaper::read().current.clone() else {
        return;
    };

    {
        let mut last = PALETTE_OF.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        if last.as_ref() == Some(&path) {
            return;
        }

        *last = Some(path.clone());
    }

    Palette::write().open(&shown(&path).to_string_lossy(), 16);

    // as cores dinâmicas mudaram: os programas exportados acompanham
    crate::integrations::export();
}

fn config() -> PathBuf {
    crate::paths::config().unwrap_or_else(|| home().join(".config/hououin")).join("wallpaper")
}

fn save(folder: Option<&Path>, current: Option<&Path>) {
    let path = config();

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let line = |key: &str, value: Option<&Path>| {
        value.map_or(String::new(), |value| format!("{key}={}\n", value.display()))
    };

    let _ = crate::atomic::write(&path, &(line("folder", folder) + &line("current", current)));
}

fn load() -> (Option<PathBuf>, Option<PathBuf>) {
    parse(&fs::read_to_string(config()).unwrap_or_default())
}

fn parse(text: &str) -> (Option<PathBuf>, Option<PathBuf>) {
    let find = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .map(PathBuf::from)
            .filter(|path| path.exists())
    };

    (find("folder"), find("current"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_vanishes_keeps_the_old_list() {
        let folder = std::env::temp_dir().join(format!("hououin-wall-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);

        assert_eq!(scan_checked(&folder), None);

        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("b.png"), b"x").unwrap();
        fs::write(folder.join("A.jpg"), b"x").unwrap();
        fs::write(folder.join("nota.txt"), b"x").unwrap();

        let found: Vec<String> = scan_checked(&folder).unwrap().iter().map(|path| name(path)).collect();

        assert_eq!(found, vec!["A", "b"]);

        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn recognizes_images() {
        assert!(is_image(Path::new("/a/b.PNG")));
        assert!(is_image(Path::new("c.jpeg")));
        assert!(!is_image(Path::new("d.txt")));
        assert!(!is_image(Path::new("noextension")));
    }

    #[test]
    fn reads_the_config() {
        assert_eq!(parse("folder=/nonexistent/x\n"), (None, None));
        assert_eq!(parse("folder=/tmp\ncurrent=/tmp\n"), (Some("/tmp".into()), Some("/tmp".into())));
    }

    #[test]
    fn shuffle_never_repeats_the_current_image() {
        let files: Vec<PathBuf> = vec!["/a.png".into(), "/b.png".into()];

        for _ in 0..20 {
            assert_eq!(random_other(&files, Some(Path::new("/a.png"))), Some(PathBuf::from("/b.png")));
        }

        assert_eq!(random_other(&files[..1], Some(Path::new("/a.png"))), None);
    }

    #[test]
    fn shortens_home() {
        // sem HOME conhecido o caminho fica como está
        assert_eq!(name_of(Path::new("/a/b")), "b");
    }
}

#[cfg(test)]
mod size_tests {
    use super::read_size;

    #[test]
    fn reads_png_and_jpeg_headers() {
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        png.extend_from_slice(&1920u32.to_be_bytes());
        png.extend_from_slice(&1080u32.to_be_bytes());

        assert_eq!(read_size(&png), Some((1920, 1080)));

        // SOI, um bloco APP0 de 4 bytes, depois o SOF0 com 1080 de altura e 1920 de largura
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x04, 0x38, 0x07, 0x80, 0x03];

        assert_eq!(read_size(&jpeg), Some((1920, 1080)));
        assert_eq!(read_size(b"GIF89a"), None);
        assert_eq!(read_size(&[]), None);
    }
}
