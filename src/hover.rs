// destaque de hover: com o ajuste ligado, o botão sob o mouse ganha a cor de destaque secundária
use std::collections::HashMap;
use std::panic::Location;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use std::fs;
use std::path::PathBuf;

use amane::{Button, Color, Rectangle, Service};

use crate::settings::Settings;
use crate::motion::{self, Curve};
use crate::theme;

const SWEEP_SHADER: &str = include_str!("sweep.wgsl");

fn shader_path() -> PathBuf {
    crate::paths::cache().unwrap_or_else(|| PathBuf::from("/tmp/hououin")).join("sweep.wgsl")
}

// o amane lê o shader de um arquivo: ele é gravado antes da primeira tela, como o do liquid
pub fn install() {
    let path = shader_path();

    if fs::read_to_string(&path).is_ok_and(|current| current == SWEEP_SHADER) {
        return;
    }

    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    if let Err(error) = fs::write(&path, SWEEP_SHADER) {
        crate::log::error("hover", format!("não consegui gravar o shader em {}: {error}", path.display()));
    }
}

// quem está sob o mouse agora (0 = ninguém)
static CURRENT: AtomicU64 = AtomicU64::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
// o destaque entra varrendo da esquerda (como o menu de sessão do suzuha) ou aparece de uma vez, só na cor
static SWEEP: AtomicBool = AtomicBool::new(false);

// quantas vezes cada linha de código já montou um botão nesta montagem de janela:
// um botão dentro de um laço é "linha + posição", e a mesma montagem dá sempre os mesmos números
type Spot = (&'static str, u32, u32);

static SEEN: Mutex<Option<HashMap<Spot, u64>>> = Mutex::new(None);

// cada montagem de janela começa daqui, para os números recomeçarem do zero
pub fn begin() {
    let settings = Settings::read();

    ENABLED.store(settings.flag("hover_highlight"), Ordering::Relaxed);
    SWEEP.store(settings.flag("hover_sweep"), Ordering::Relaxed);

    *SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(HashMap::new());
}

// ao fechar um menu, ninguém está mais sob o mouse
pub fn clear() {
    CURRENT.store(0, Ordering::Relaxed);

    motion::forget();
}

fn next_id(place: &'static Location<'static>) -> u64 {
    let mut seen = SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    let count = seen.get_or_insert_with(HashMap::new).entry((place.file(), place.line(), place.column())).or_insert(0);

    *count += 1;

    // nunca 0, que significa "ninguém"
    (u64::from(place.line()) << 40) ^ (u64::from(place.column()) << 32) ^ (*count << 8) ^ file_hash(place.file()) | 1
}

fn file_hash(file: &str) -> u64 {
    file.bytes().fold(5381u64, |hash, byte| hash.wrapping_mul(33) ^ u64::from(byte)) & 0xff
}

pub trait Press {
    // `on_click` que também destaca o botão quando o mouse está em cima
    fn press(self, handler: impl Fn(Button) + 'static) -> Self;

    // o mesmo, para um botão que já tem cor própria: o destaque varre por cima dela, sem apagá-la
    fn press_over(self, base: Color, handler: impl Fn(Button) + 'static) -> Self;
}

impl Press for Rectangle {
    #[track_caller]
    fn press(self, handler: impl Fn(Button) + 'static) -> Self {
        press(self, Color::TRANSPARENT, handler, Location::caller())
    }

    #[track_caller]
    fn press_over(self, base: Color, handler: impl Fn(Button) + 'static) -> Self {
        press(self, base, handler, Location::caller())
    }
}

// a cor de destaque por cima da cor do botão (como se desenhada por cima)
fn over(base: Color) -> Color {
    let high = theme::hover_highlight();

    let (ha, ba) = (f32::from(high.alpha()) / 255.0, f32::from(base.alpha()) / 255.0);

    let alpha = ha + ba * (1.0 - ha);

    if alpha <= 0.0 {
        return high;
    }

    let mix = |h: u8, b: u8| ((f32::from(h) * ha + f32::from(b) * ba * (1.0 - ha)) / alpha).round() as u8;

    Color::rgba(mix(high.red(), base.red()), mix(high.green(), base.green()), mix(high.blue(), base.blue()), (alpha * 255.0).round() as u8)
}

// a cor "de fora" do destaque: a do botão, ou, sem cor, transparente com o tom do destaque
// (assim a borda da varredura não passa por um cinza)
fn rest(base: Color) -> Color {
    if base.alpha() == 0 {
        theme::with_opacity(theme::lavender(), 0.0)
    } else {
        base
    }
}

fn channels(color: Color) -> [f32; 4] {
    [f32::from(color.red()) / 255.0, f32::from(color.green()) / 255.0, f32::from(color.blue()) / 255.0, f32::from(color.alpha()) / 255.0]
}

fn press(rectangle: Rectangle, base: Color, handler: impl Fn(Button) + 'static, place: &'static Location<'static>) -> Rectangle {
    let id = next_id(place);

    let button = rectangle.on_click(handler);

    if !ENABLED.load(Ordering::Relaxed) {
        return button;
    }

    let button = button.on_hover(move |inside| {
        if inside {
            CURRENT.store(id, Ordering::Relaxed);
        } else {
            // só apaga se ainda for o dele: o botão vizinho já pode ter assumido
            let _ = CURRENT.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
        }
    });

    let hovered = CURRENT.load(Ordering::Relaxed) == id;

    let sweep = SWEEP.load(Ordering::Relaxed);

    // sem a varredura, o botão só troca de cor enquanto o mouse está em cima: nada de animação nem de textura extra
    if !sweep {
        return match (hovered, base.alpha() == 0) {
            (true, _) => button.fill(over(base)),
            (false, true) => button,
            (false, false) => button.fill(base),
        };
    }

    // entra e sai deslizando; quem perdeu o mouse termina de sair sozinho
    let amount = motion::fade(id, hovered, SWEEP_MS, Curve::Spatial);

    // o botão já tinha cor: sem destaque ele continua exatamente como era
    if amount < 0.004 {
        return if base.alpha() == 0 { button } else { button.fill(base) };
    }

    let color = over(base);
    let outside = rest(base);

    if amount > 0.998 {
        return button.fill(color);
    }

    // a frente da cor anda da esquerda para a direita, com a borda bem suave
    let front = amount * (1.0 + SOFT);

    // desenhada por um shader: o degradê do vello reservaria uns 160 MB de buffers na placa de vídeo
    button.shader(shader_path()).shader_values(vec![channels(color), channels(outside), [front, SOFT, 0.0, 0.0]])
}

// o tempo e a suavidade da borda da varredura (o menu de sessão do suzuha leva 340 ms)
const SWEEP_MS: u64 = 340;
const SOFT: f32 = 0.3;
