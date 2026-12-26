// o retrato do tema para o greeter: quando o tema, o idioma, o relógio, o papel de parede ou a
// foto mudam, monta `/run/hououin-greeter/incoming/` (theme, wall.png, avatar.png) para o
// `hououin-greeter-sync` validar e publicar em `/var/lib/hououin-greeter/live/`.
//
// O formato é o mesmo manifesto `chave=valor` que o greeter lê. Só este módulo conhece o
// contrato: o resto do shell continua lendo o tema e os ajustes como sempre.
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime};

use amane::{Color, Service};

use crate::lang;
use crate::log;
use crate::settings::Settings;
use crate::theme;
use crate::wallpaper::{self, Wallpaper};
use crate::system;

const DEFAULT_INCOMING: &str = "/run/hououin-greeter/incoming";
const ENV_INCOMING: &str = "HOUOUIN_GREETER_INCOMING";

const THEME_NAME: &str = "theme";
const WALLPAPER_NAME: &str = "wall.png";
const AVATAR_NAME: &str = "avatar.png";

// os mesmos limites que o `hououin-greeter-sync` aceita
const MAX_MANIFEST: usize = 64 * 1024;
const MAX_WALLPAPER: u64 = 64 * 1024 * 1024;
const MAX_AVATAR: u64 = 8 * 1024 * 1024;
const MAX_DIMENSION: u32 = 16_384;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const TOOL_TIMEOUT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_secs(1);

// o mesmo `overlay` e `base` do lock: a tinta escura sobre o papel de parede e o fundo sólido
const OVERLAY: Color = Color::rgba(8, 9, 16, 160);
const BASE: Color = Color::rgb(12, 13, 22);

const COLOR_KEYS: [&str; 10] = [
    "background",
    "surface",
    "hover",
    "accent",
    "lavender",
    "text",
    "muted",
    "urgent",
    "overlay",
    "base",
];

pub struct GreeterExport;

impl Service for GreeterExport {
    fn new() -> Self {
        Self
    }

    // o retrato é montado nesta thread, longe do desenho do shell; a pasta pode ainda não
    // existir (sem o sincronizador instalado, não há nada a exportar)
    fn listen() {
        // um pânico aqui (um arquivo estranho na pasta, por exemplo) não pode encerrar a exportação
        // de vez: a thread recomeça depois de uma espera, e o gancho de pânicos já deixou o motivo no registro
        crate::resilient::forever(Duration::from_secs(1), Duration::from_secs(30), export_loop);
    }
}

fn export_loop() {
    let mut applied: Option<Applied> = None;
    let mut last_error: Option<String> = None;

    loop {
        let dir = incoming_dir();

        if prepare_dir(&dir) {
            let inputs = current_inputs();
            let fresh = applied.as_ref().is_some_and(|previous| previous.inputs == inputs && previous.still_present(&dir));

            if !fresh {
                let previous = applied.take();

                match publish(&dir, &inputs, previous.as_ref()) {
                    Ok(published) => {
                        applied = Some(published);
                        last_error = None;
                    }
                    Err(error) => {
                        if last_error.as_deref() != Some(error.as_str()) {
                            log::warn("greeter_export", &error);
                            last_error = Some(error);
                        }
                    }
                }
            }
        } else {
            // a pasta de entrada sumiu: quando voltar, publica de novo
            applied = None;
        }

        thread::sleep(POLL);
    }
}

fn incoming_dir() -> PathBuf {
    std::env::var_os(ENV_INCOMING)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_INCOMING))
}

fn prepare_dir(dir: &Path) -> bool {
    match fs::metadata(dir) {
        Ok(meta) => meta.is_dir(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir_all(dir).is_ok() && dir.is_dir(),
        Err(_) => false,
    }
}

// um arquivo fonte (papel de parede ou foto) e a marca do seu conteúdo, para notar trocas
#[derive(Debug, Clone, PartialEq, Eq)]
struct Source {
    path: PathBuf,
    len: u64,
    modified: Option<SystemTime>,
}

fn source_of(path: &Path) -> Option<Source> {
    let meta = fs::metadata(path).ok()?;

    meta.is_file().then(|| Source {
        path: path.to_path_buf(),
        len: meta.len(),
        modified: meta.modified().ok(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Inputs {
    colors: [String; 10],
    language: &'static str,
    clock_24_hour: bool,
    wallpaper: Option<Source>,
    avatar: Option<Source>,
}

impl Inputs {
    fn manifest(&self, wallpaper: bool, avatar: bool) -> String {
        let mut out = String::from("version=1\n");

        for (key, color) in COLOR_KEYS.iter().zip(&self.colors) {
            out.push_str(key);
            out.push('=');
            out.push_str(color);
            out.push('\n');
        }

        out.push_str("language=");
        out.push_str(self.language);
        out.push_str("\nclock_24_hour=");
        out.push_str(if self.clock_24_hour { "true" } else { "false" });
        out.push('\n');

        if wallpaper {
            out.push_str("wallpaper=");
            out.push_str(WALLPAPER_NAME);
            out.push('\n');
        }
        if avatar {
            out.push_str("avatar=");
            out.push_str(AVATAR_NAME);
            out.push('\n');
        }

        out
    }
}

// o que está na tela agora, sem tocar em arquivo nenhum
fn current_inputs() -> Inputs {
    let colors = theme::colors();

    Inputs {
        colors: [
            colors.background.hex(),
            colors.surface.hex(),
            colors.hover.hex(),
            colors.accent.hex(),
            colors.lavender.hex(),
            colors.text.hex(),
            colors.muted.hex(),
            colors.urgent.hex(),
            OVERLAY.hex(),
            BASE.hex(),
        ],
        language: if lang::english() { "en" } else { "pt" },
        clock_24_hour: Settings::read().flag("clock_24_hour"),
        wallpaper: Wallpaper::read()
            .current
            .as_deref()
            .map(wallpaper::shown)
            .as_deref()
            .and_then(source_of),
        avatar: system::photo().as_deref().and_then(source_of),
    }
}

// o último retrato publicado com sucesso e o que ainda está na pasta de entrada
struct Applied {
    inputs: Inputs,
    manifest: String,
    wallpaper_published: bool,
    avatar_published: bool,
}

impl Applied {
    fn still_present(&self, dir: &Path) -> bool {
        let theme_path = dir.join(THEME_NAME);

        if fs::read(&theme_path).ok().as_deref() != Some(self.manifest.as_bytes()) {
            return false;
        }

        if self.wallpaper_published && !usable_png_file(&dir.join(WALLPAPER_NAME), ImageKind::Wallpaper.limit()) {
            return false;
        }

        if self.avatar_published && !usable_png_file(&dir.join(AVATAR_NAME), ImageKind::Avatar.limit()) {
            return false;
        }

        true
    }
}

#[derive(Debug, Clone, Copy)]
enum ImageKind {
    Wallpaper,
    Avatar,
}

impl ImageKind {
    fn limit(self) -> u64 {
        match self {
            Self::Wallpaper => MAX_WALLPAPER,
            Self::Avatar => MAX_AVATAR,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Wallpaper => "wallpaper",
            Self::Avatar => "avatar",
        }
    }

    fn magick_resize(self) -> &'static str {
        match self {
            Self::Wallpaper => "3840x2160>",
            Self::Avatar => "512x512>",
        }
    }

    fn ffmpeg_scale(self) -> &'static str {
        match self {
            Self::Wallpaper => "scale='min(3840,iw)':'min(2160,ih)':force_original_aspect_ratio=decrease",
            Self::Avatar => "scale='min(512,iw)':'min(512,ih)':force_original_aspect_ratio=decrease",
        }
    }
}

// monta e publica um retrato. As imagens vão para arquivos temporários e o `theme` é renomeado
// por último, para o sincronizador nunca ler um manifesto apontando para uma imagem que ainda
// não chegou.
fn publish(dir: &Path, inputs: &Inputs, previous: Option<&Applied>) -> Result<Applied, String> {
    let pid = std::process::id();
    let wallpaper_tmp = dir.join(format!(".greeter-export-{pid}-wall.png"));
    let avatar_tmp = dir.join(format!(".greeter-export-{pid}-avatar.png"));
    let theme_tmp = dir.join(format!(".greeter-export-{pid}-theme"));

    let _ = fs::remove_file(&wallpaper_tmp);
    let _ = fs::remove_file(&avatar_tmp);
    let _ = fs::remove_file(&theme_tmp);

    let result = publish_inner(dir, inputs, previous, &wallpaper_tmp, &avatar_tmp, &theme_tmp);

    if result.is_err() {
        let _ = fs::remove_file(&wallpaper_tmp);
        let _ = fs::remove_file(&avatar_tmp);
        let _ = fs::remove_file(&theme_tmp);
    }

    result
}

fn publish_inner(
    dir: &Path,
    inputs: &Inputs,
    previous: Option<&Applied>,
    wallpaper_tmp: &Path,
    avatar_tmp: &Path,
    theme_tmp: &Path,
) -> Result<Applied, String> {
    let wallpaper_reuse = inputs.wallpaper.is_some()
        && previous.is_some_and(|prev| prev.wallpaper_published && prev.inputs.wallpaper == inputs.wallpaper)
        && usable_png_file(&dir.join(WALLPAPER_NAME), ImageKind::Wallpaper.limit());

    let wallpaper_new = match (&inputs.wallpaper, wallpaper_reuse) {
        (Some(source), false) => prepare_image(&source.path, ImageKind::Wallpaper, wallpaper_tmp),
        _ => false,
    };
    let wallpaper_published = wallpaper_reuse || wallpaper_new;

    let avatar_reuse = inputs.avatar.is_some()
        && previous.is_some_and(|prev| prev.avatar_published && prev.inputs.avatar == inputs.avatar)
        && usable_png_file(&dir.join(AVATAR_NAME), ImageKind::Avatar.limit());

    let avatar_new = match (&inputs.avatar, avatar_reuse) {
        (Some(source), false) => prepare_image(&source.path, ImageKind::Avatar, avatar_tmp),
        _ => false,
    };
    let avatar_published = avatar_reuse || avatar_new;

    let manifest = inputs.manifest(wallpaper_published, avatar_published);

    if manifest.len() > MAX_MANIFEST {
        return Err(format!("manifesto do greeter passou de {MAX_MANIFEST} bytes"));
    }

    write_new_file(theme_tmp, manifest.as_bytes()).map_err(|error| format!("não consegui escrever {}: {error}", theme_tmp.display()))?;

    if wallpaper_new {
        fs::rename(wallpaper_tmp, dir.join(WALLPAPER_NAME))
            .map_err(|error| format!("não consegui publicar {}: {error}", dir.join(WALLPAPER_NAME).display()))?;
    }
    if !wallpaper_published {
        let _ = fs::remove_file(dir.join(WALLPAPER_NAME));
    }

    if avatar_new {
        fs::rename(avatar_tmp, dir.join(AVATAR_NAME))
            .map_err(|error| format!("não consegui publicar {}: {error}", dir.join(AVATAR_NAME).display()))?;
    }
    if !avatar_published {
        let _ = fs::remove_file(dir.join(AVATAR_NAME));
    }

    fs::rename(theme_tmp, dir.join(THEME_NAME))
        .map_err(|error| format!("não consegui publicar {}: {error}", dir.join(THEME_NAME).display()))?;

    // o rename é atômico; forçar a pasta ao disco só ajuda a sobreviver a uma queda
    let _ = File::open(dir).and_then(|folder| folder.sync_all());

    Ok(Applied {
        inputs: inputs.clone(),
        manifest,
        wallpaper_published,
        avatar_published,
    })
}

fn write_new_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;

    file.write_all(bytes)?;
    file.sync_all()
}

// confere só o começo de um PNG (assinatura, IHDR e dimensões): o `hououin-greeter-sync` faz a
// validação completa antes de publicar
fn usable_png_file(path: &Path, limit: u64) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };

    if !meta.is_file() || meta.len() < 24 || meta.len() > limit {
        return false;
    }

    let Ok(mut file) = File::open(path) else {
        return false;
    };

    let mut head = [0u8; 24];

    if file.read_exact(&mut head).is_err() || &head[..8] != PNG_SIGNATURE {
        return false;
    }

    if &head[12..16] != b"IHDR" || u32::from_be_bytes([head[8], head[9], head[10], head[11]]) != 13 {
        return false;
    }

    let width = u32::from_be_bytes([head[16], head[17], head[18], head[19]]);
    let height = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);

    width > 0 && height > 0 && width <= MAX_DIMENSION && height <= MAX_DIMENSION
}

// copia se a origem já for um PNG dentro dos limites; senão converte e redimensiona com
// ImageMagick ou ffmpeg (os mesmos que o papel de parede usa para formatos que o Amane não lê)
fn prepare_image(source: &Path, kind: ImageKind, temp: &Path) -> bool {
    let limit = kind.limit();

    if usable_png_file(source, limit) && copy_bounded(source, temp, limit) && usable_png_file(temp, limit) {
        return true;
    }

    let _ = fs::remove_file(temp);

    if convert_to_png(source, kind, temp) && usable_png_file(temp, limit) {
        return true;
    }

    let _ = fs::remove_file(temp);
    log::warn(
        "greeter_export",
        format!("não consegui preparar o {} de {} (instale imagemagick ou ffmpeg, ou use PNG/JPEG)", kind.label(), source.display()),
    );

    false
}

fn copy_bounded(source: &Path, dest: &Path, limit: u64) -> bool {
    let Ok(input) = File::open(source) else {
        return false;
    };
    let Ok(mut output) = File::create(dest) else {
        return false;
    };

    let copied = io::copy(&mut input.take(limit + 1), &mut output);

    match copied {
        Ok(bytes) if bytes <= limit => output.sync_all().is_ok(),
        _ => false,
    }
}

fn convert_to_png(source: &Path, kind: ImageKind, temp: &Path) -> bool {
    let mut first = source.as_os_str().to_os_string();

    first.push("[0]");

    let input = source.as_os_str();
    let output = temp.as_os_str();
    let resize = kind.magick_resize();
    let scale = kind.ffmpeg_scale();
    let limit = kind.limit();

    let done = run_tool(
        "magick",
        &[first.as_os_str(), OsStr::new("-resize"), OsStr::new(resize), output],
        temp,
        limit,
    ) || run_tool(
        "convert",
        &[first.as_os_str(), OsStr::new("-resize"), OsStr::new(resize), output],
        temp,
        limit,
    ) || run_tool(
        "ffmpeg",
        &[
            OsStr::new("-y"),
            OsStr::new("-v"),
            OsStr::new("error"),
            OsStr::new("-i"),
            input,
            OsStr::new("-frames:v"),
            OsStr::new("1"),
            OsStr::new("-vf"),
            OsStr::new(scale),
            output,
        ],
        temp,
        limit,
    );

    if done {
        let _ = File::open(temp).and_then(|file| file.sync_all());
    }

    done
}

fn run_tool(program: &str, args: &[&OsStr], output: &Path, limit: u64) -> bool {
    let _ = fs::remove_file(output);

    let finished = crate::resilient::output(Command::new(program).args(args), TOOL_TIMEOUT)
        .is_some_and(|result| result.status.success());

    finished && usable_png_file(output, limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn temp_dir(tag: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!("hououin-greeter-export-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }

    // um PNG mínimo só com cabeçalho válido: o exportador confere assinatura/IHDR/dimensões e
    // copia os bytes; a validação completa de chunks é do hououin-greeter-sync
    fn fake_png(width: u32, height: u32, tail: &[u8]) -> Vec<u8> {
        let mut out = PNG_SIGNATURE.to_vec();

        out.extend_from_slice(&13u32.to_be_bytes());
        out.extend_from_slice(b"IHDR");
        out.extend_from_slice(&width.to_be_bytes());
        out.extend_from_slice(&height.to_be_bytes());
        out.extend_from_slice(&[8, 2, 0, 0, 0]);
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(tail);
        out
    }

    fn sample_inputs() -> Inputs {
        Inputs {
            colors: [
                "#161824".into(),
                "#232637".into(),
                "#363b54".into(),
                "#8cacf4".into(),
                "#c6c2fc".into(),
                "#d6dbf7".into(),
                "#8a90b1".into(),
                "#f38ba8".into(),
                "#080910a0".into(),
                "#0c0d16".into(),
            ],
            language: "pt",
            clock_24_hour: true,
            wallpaper: None,
            avatar: None,
        }
    }

    fn inode(path: &Path) -> u64 {
        use std::os::unix::fs::MetadataExt;

        fs::metadata(path).unwrap().ino()
    }

    #[test]
    fn colors_use_the_same_hex_the_greeter_reads() {
        assert_eq!(Color::rgb(22, 24, 36).hex(), "#161824");
        assert_eq!(Color::rgba(8, 9, 16, 160).hex(), "#080910a0");
        assert_eq!(BASE.hex(), "#0c0d16");
        assert_eq!(OVERLAY.hex(), "#080910a0");
        assert_eq!(Color::rgb(255, 255, 255).hex(), "#ffffff");
    }

    #[test]
    fn manifest_has_every_required_key_and_only_published_images() {
        let inputs = sample_inputs();
        let plain = inputs.manifest(false, false);

        assert!(plain.starts_with("version=1\n"));
        assert!(plain.contains("background=#161824\n"));
        assert!(plain.contains("surface=#232637\n"));
        assert!(plain.contains("hover=#363b54\n"));
        assert!(plain.contains("accent=#8cacf4\n"));
        assert!(plain.contains("lavender=#c6c2fc\n"));
        assert!(plain.contains("text=#d6dbf7\n"));
        assert!(plain.contains("muted=#8a90b1\n"));
        assert!(plain.contains("urgent=#f38ba8\n"));
        assert!(plain.contains("overlay=#080910a0\n"));
        assert!(plain.contains("base=#0c0d16\n"));
        assert!(plain.contains("language=pt\n"));
        assert!(plain.contains("clock_24_hour=true\n"));
        assert!(!plain.contains("wallpaper="));
        assert!(!plain.contains("avatar="));
        assert!(plain.len() <= MAX_MANIFEST);

        let both = inputs.manifest(true, true);

        assert!(both.ends_with("wallpaper=wall.png\navatar=avatar.png\n"));
        assert_eq!(both.matches("wallpaper=").count(), 1);
        assert_eq!(both.matches("avatar=").count(), 1);
        assert_eq!(both.matches("background=").count(), 1);

        let mut english = sample_inputs();
        english.language = "en";
        english.clock_24_hour = false;
        let en = english.manifest(false, false);

        assert!(en.contains("language=en\nclock_24_hour=false\n"));
    }

    #[test]
    fn publishes_manifest_and_images_and_reuses_them_on_color_changes() {
        let base = temp_dir("publish");
        let incoming = base.path().join("incoming");
        let sources = base.path().join("sources");

        fs::create_dir_all(&incoming).unwrap();
        fs::create_dir_all(&sources).unwrap();

        let wall = sources.join("wall.png");
        let avatar = sources.join("avatar.png");
        let wall_bytes = fake_png(160, 90, b"parede");
        let avatar_bytes = fake_png(64, 64, b"foto");

        fs::write(&wall, &wall_bytes).unwrap();
        fs::write(&avatar, &avatar_bytes).unwrap();

        let mut inputs = sample_inputs();
        inputs.wallpaper = source_of(&wall);
        inputs.avatar = source_of(&avatar);

        let first = publish(&incoming, &inputs, None).unwrap();

        assert_eq!(fs::read_to_string(incoming.join(THEME_NAME)).unwrap(), inputs.manifest(true, true));
        assert_eq!(first.manifest, inputs.manifest(true, true));
        assert!(first.wallpaper_published && first.avatar_published);
        assert!(first.still_present(&incoming));
        assert_eq!(fs::read(incoming.join(WALLPAPER_NAME)).unwrap(), wall_bytes);
        assert_eq!(fs::read(incoming.join(AVATAR_NAME)).unwrap(), avatar_bytes);
        assert_eq!(fs::read_dir(&incoming).unwrap().count(), 3);

        let wall_inode = inode(&incoming.join(WALLPAPER_NAME));
        let avatar_inode = inode(&incoming.join(AVATAR_NAME));

        // só a cor mudou: o manifesto é reescrito, mas as imagens não são recriadas
        let mut recolored = inputs.clone();
        recolored.colors[0] = "#000000".into();

        let second = publish(&incoming, &recolored, Some(&first)).unwrap();

        assert_eq!(fs::read_to_string(incoming.join(THEME_NAME)).unwrap(), recolored.manifest(true, true));
        assert!(second.still_present(&incoming));
        assert_eq!(inode(&incoming.join(WALLPAPER_NAME)), wall_inode);
        assert_eq!(inode(&incoming.join(AVATAR_NAME)), avatar_inode);
        assert!(!second.inputs.colors[0].is_empty());
        assert_eq!(second.inputs, recolored);

        // a foto foi trocada: só o avatar é refeito
        let new_avatar_bytes = fake_png(32, 32, b"foto nova");
        fs::write(&avatar, &new_avatar_bytes).unwrap();

        let mut changed = recolored.clone();
        changed.avatar = source_of(&avatar);

        let third = publish(&incoming, &changed, Some(&second)).unwrap();

        assert!(third.still_present(&incoming));
        assert_eq!(inode(&incoming.join(WALLPAPER_NAME)), wall_inode);
        assert_ne!(inode(&incoming.join(AVATAR_NAME)), avatar_inode);
        assert_eq!(fs::read(incoming.join(AVATAR_NAME)).unwrap(), new_avatar_bytes);
        assert_eq!(fs::read_dir(&incoming).unwrap().count(), 3);
    }

    #[test]
    fn omits_images_that_cannot_be_prepared_and_cleans_them_up_later() {
        let base = temp_dir("missing");
        let incoming = base.path().join("incoming");
        let sources = base.path().join("sources");

        fs::create_dir_all(&incoming).unwrap();
        fs::create_dir_all(&sources).unwrap();

        let wall = sources.join("wall.png");
        let avatar = sources.join("avatar.png");

        fs::write(&wall, fake_png(16, 9, b"a")).unwrap();
        fs::write(&avatar, fake_png(8, 8, b"b")).unwrap();

        let mut inputs = sample_inputs();
        inputs.wallpaper = source_of(&wall);
        inputs.avatar = source_of(&avatar);

        let published = publish(&incoming, &inputs, None).unwrap();

        assert!(published.wallpaper_published && published.avatar_published);

        // a origem do papel de parede sumiu: o tema é publicado sem wallpaper, e a imagem
        // antiga não fica referenciada nem para trás
        let missing_wall = sources.join("sumiu.png");

        let mut without_wall = inputs.clone();
        without_wall.wallpaper = Some(Source {
            path: missing_wall,
            len: 10,
            modified: None,
        });

        let second = publish(&incoming, &without_wall, Some(&published)).unwrap();

        assert!(!second.wallpaper_published);
        assert!(second.avatar_published);
        assert_eq!(fs::read_to_string(incoming.join(THEME_NAME)).unwrap(), without_wall.manifest(false, true));
        assert!(!incoming.join(WALLPAPER_NAME).exists());
        assert!(incoming.join(AVATAR_NAME).exists());
        assert!(second.still_present(&incoming));
        assert_eq!(fs::read_dir(&incoming).unwrap().count(), 2);

        // sem imagem nenhuma: só o manifesto
        let mut plain = sample_inputs();
        plain.avatar = None;

        let third = publish(&incoming, &plain, Some(&second)).unwrap();

        assert!(!third.wallpaper_published && !third.avatar_published);
        assert_eq!(fs::read_to_string(incoming.join(THEME_NAME)).unwrap(), plain.manifest(false, false));
        assert_eq!(fs::read_dir(&incoming).unwrap().count(), 1);
    }

    #[test]
    fn detects_a_theme_file_changed_or_removed_from_incoming() {
        let base = temp_dir("stale");
        let incoming = base.path().join("incoming");

        fs::create_dir_all(&incoming).unwrap();

        let inputs = sample_inputs();
        let applied = publish(&incoming, &inputs, None).unwrap();

        assert!(applied.still_present(&incoming));

        fs::write(incoming.join(THEME_NAME), "outra coisa\n").unwrap();

        assert!(!applied.still_present(&incoming));

        fs::remove_file(incoming.join(THEME_NAME)).unwrap();

        assert!(!applied.still_present(&incoming));
    }

    #[test]
    fn source_stamp_changes_when_the_file_changes() {
        let base = temp_dir("stamp");
        let file = base.path().join("wall.png");

        fs::write(&file, fake_png(1, 1, b"a")).unwrap();

        let first = source_of(&file).unwrap();

        fs::write(&file, fake_png(1, 1, b"b")).unwrap();

        let second = source_of(&file).unwrap();

        assert_ne!(first, second);
        assert!(source_of(&base.path().join("nao-existe.png")).is_none());
    }
}
