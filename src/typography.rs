// a letra do shell: tamanho, espessura e família, separados por superfície (Ajustes, Menus, Overview)
use std::cell::Cell;
use std::sync::Mutex;

use amane::{Service, Weight};

use crate::settings::Settings;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Settings,
    Menus,
    Overview,
}

impl Surface {
    pub fn scale_key(self) -> &'static str {
        match self {
            Self::Settings => "font_scale_settings",
            Self::Menus => "font_scale_menus",
            Self::Overview => "font_scale_overview",
        }
    }

    pub fn weight_key(self) -> &'static str {
        match self {
            Self::Settings => "font_weight_settings",
            Self::Menus => "font_weight_menus",
            Self::Overview => "font_weight_overview",
        }
    }

    // o que o seletor guarda em "font_surface"
    pub fn from_name(name: &str) -> Self {
        match name {
            "menus" => Self::Menus,
            "overview" => Self::Overview,
            _ => Self::Settings,
        }
    }
}

// as espessuras que o ajuste oferece, da mais fina à mais grossa
const WEIGHTS: [(&str, Weight); 5] = [
    ("light", Weight::Light),
    ("regular", Weight::Regular),
    ("medium", Weight::Medium),
    ("semibold", Weight::SemiBold),
    ("bold", Weight::Bold),
];

pub const MIN_SCALE: f32 = 0.8;
pub const MAX_SCALE: f32 = 1.3;

thread_local! {
    // a superfície que está sendo desenhada agora; cada tela diz qual é ao começar
    static CURRENT: Cell<Surface> = const { Cell::new(Surface::Menus) };
}

pub fn enter(surface: Surface) {
    CURRENT.with(|current| current.set(surface));
}

pub fn current() -> Surface {
    CURRENT.with(Cell::get)
}

// o fator de tamanho da superfície atual (1.0 = o tamanho de sempre)
pub fn scale() -> f32 {
    Settings::read().number(current().scale_key()).clamp(MIN_SCALE, MAX_SCALE)
}

// a espessura do texto principal; o texto pequeno (até 10 pontos) usa um degrau a menos, nunca abaixo do normal
pub fn weight(size: f32) -> Weight {
    let settings = Settings::read();
    let name = settings.text(current().weight_key());

    let index = WEIGHTS.iter().position(|&(key, _)| key == name).unwrap_or(2);

    let index = if size <= 10.0 { index.saturating_sub(1).max(1) } else { index };

    WEIGHTS[index].1
}

// a família escolhida para o shell; `None` é a de sempre
pub fn family() -> Option<String> {
    let settings = Settings::read();
    let name = settings.text("font_family");

    (!name.is_empty() && name != crate::theme::FONT).then(|| name.to_string())
}

// um texto que não passa pelo `label` (vem pronto, sem tradução) com a letra da superfície
pub fn styled(content: &str, size: f32) -> amane::Text {
    let text = amane::Text::new(content).size(size * scale()).weight(weight(size));

    match family() {
        Some(family) => text.font(&family),
        None => text,
    }
}

// ---------- as famílias instaladas ----------

static INSTALLED: Mutex<Vec<String>> = Mutex::new(Vec::new());

// lê a lista do fontconfig numa thread, para não travar o desenho
pub fn start() {
    std::thread::spawn(|| {
        let mut command = std::process::Command::new("fc-list");

        command.args([":", "family"]);

        let Some(output) = crate::resilient::output(&mut command, std::time::Duration::from_secs(8)) else {
            return;
        };

        let found = families(&String::from_utf8_lossy(&output.stdout));

        *crate::resilient::lock(&INSTALLED) = found;
    });
}

pub fn installed() -> Vec<String> {
    crate::resilient::lock(&INSTALLED).clone()
}

// cada linha do fc-list pode trazer vários nomes ("Inter,Inter Display"): vale o primeiro
fn families(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text
        .lines()
        .filter_map(|line| line.split(',').next())
        .map(|name| name.trim().replace("\\-", "-"))
        .filter(|name| !name.is_empty() && !name.starts_with('.'))
        .collect();

    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();

    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_first_name_of_each_family_sorted_and_unique() {
        let list = families("Inter Display,Inter Display Thin\nPoppins\nPoppins\nabel\n.hidden\n\n");

        assert_eq!(list, ["abel", "Inter Display", "Poppins"]);
    }

    #[test]
    fn the_selector_names_map_to_surfaces() {
        assert_eq!(Surface::from_name("menus"), Surface::Menus);
        assert_eq!(Surface::from_name("overview"), Surface::Overview);
        assert_eq!(Surface::from_name("qualquer"), Surface::Settings);
    }

    #[test]
    fn small_text_is_one_step_lighter_but_never_thin() {
        // sem nenhum ajuste salvo o padrão é "medium": 11 pontos ficam em Medium e 10 em Regular
        enter(Surface::Menus);

        assert_eq!(weight(11.0), Weight::Medium);
        assert_eq!(weight(10.0), Weight::Regular);
    }
}
