// os ajustes da pill: ficam em ~/.config/hououin/settings, uma linha "chave=valor" cada.
// a tela de ajustes mexe num rascunho; o resto da pill só enxerga o que foi aplicado
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;
use std::{fs, path::PathBuf, thread};

use amane::Service;

use crate::state;

// as densidades possíveis, em fração do original
pub const STEPS: [f32; 7] = [0.7, 0.8, 0.9, 1.0, 1.1, 1.25, 1.4];

pub const DEFAULT: usize = 3;

// a maior escala: as janelas já nascem com folga para ela
pub const MAX_SCALE: f32 = 1.4;

// todo ajuste e o valor que tem até ser mudado
const DEFAULTS: &[(&str, &str)] = &[
    // usuário
    ("user_name", ""),
    ("user_photo", ""),
    // aparência
    ("pill", "100"),
    ("menus", "100"),
    ("panel_opacity", "0.96"),
    // cantos (1 = como era), bordas e destaques (0 a 1)
    ("round_pill", "1"),
    ("round_menus", "1"),
    ("border_pill", "0.25"),
    ("border_shell", "0.25"),
    ("chip_pill", "1"),
    ("chip_shell", "1"),
    // contorno das bolhas dentro dos menus e dos ajustes
    ("bubble_outline", "true"),
    ("reduce_transparency", "false"),
    ("hud_decor", "true"),
    // cores
    ("scheme", "dinamico"),
    // versão do esquema padrão: quem ainda tem o "padrao" antigo salvo passa a seguir o papel de parede
    ("scheme_rev", "2"),
    ("color_mode", "auto"),
    ("manual_accent", "false"),
    ("accent", "#89b4fa"),
    ("saturation", "1"),
    ("contrast", "1"),
    ("follow_wallpaper", "true"),
    // tema próprio: as seis cores que a paleta deixa escolher, e o nome para salvar
    ("custom_background", "#16182a"),
    ("custom_surface", "#232637"),
    ("custom_hover", "#363b54"),
    ("custom_accent", "#8caef4"),
    ("custom_lavender", "#c6c2fc"),
    ("custom_text", "#d6dbf7"),
    ("custom_name", ""),
    // lançador
    ("launcher_visible", "6"),
    ("launcher_sort", "alphabet"),
    // "list" (nomes) ou "grid" (só os ícones, em grade)
    ("launcher_layout", "list"),
    // OSD: eventos do sistema na pílula
    ("osd_volume", "true"),
    ("osd_mic", "true"),
    ("osd_keys", "true"),
    ("osd_network", "true"),
    ("osd_workspace", "true"),
    ("osd_media", "true"),
    ("hover_highlight", "true"),
    ("hover_sweep", "false"),
    ("menu_style", "complete"),
    ("launcher_descriptions", "false"),
    ("launcher_icons", "true"),
    ("launcher_remember_query", "false"),
    ("launcher_close_on_launch", "true"),
    ("launcher_escape_clears", "false"),
    ("launcher_commands", "true"),
    ("command_settings", "true"),
    ("command_colors", "true"),
    ("command_wallpaper", "true"),
    ("command_mixer", "true"),
    ("command_lock", "true"),
    ("command_session", "true"),
    // papel de parede
    ("wallpaper_transition", "fade"),
    ("wallpaper_duration", "700"),
    ("wallpaper_shuffle", "false"),
    ("wallpaper_shuffle_minutes", "30"),
    // pílula: "expand" estende ao passar o mouse; "scroll" mostra um módulo por vez e rola ao puxar
    ("pill_behavior", "expand"),
    // segundos até a rolagem voltar ao relógio
    ("pill_scroll_return", "5"),
    ("pill_music", "true"),
    ("pill_date", "true"),
    ("pill_workspaces", "true"),
    ("pill_volume", "true"),
    ("pill_tray", "true"),
    ("clock_24_hour", "true"),
    // segundos de mouse parado sobre a pílula antes de ela estender (0 é na hora)
    ("pill_extend_delay", "0"),
    // pixels entre a pílula e a borda de cima da tela
    ("pill_top_gap", "6"),
    // pixels a mais (ou a menos) no espaço reservado, entre a pílula e as janelas
    ("pill_window_gap", "0"),
    ("clock_seconds", "false"),
    // notificações
    ("notify_toasts", "true"),
    ("notify_dnd", "false"),
    ("notify_dnd_schedule", "false"),
    ("notify_dnd_from", "22:00"),
    ("notify_dnd_to", "07:00"),
    ("notify_seconds", "1.5"),
    // comportamento
    ("click_outside_dismiss", "true"),
    // o agente de autenticação do polkit é opt-in: o do Noctalia, se estiver ligado, disputaria o lugar
    ("polkit_agent", "false"),
    // bloqueio automático: minutos sem mexer ("0" é nunca) e bloquear antes de suspender
    ("lock_idle_minutes", "0"),
    ("lock_on_suspend", "false"),
    ("clipboard_clear_on_lock", "false"),
    ("language", "auto"),
    // o guia de boas-vindas já foi visto (ou dispensado)
    ("hello_done", "false"),
    // a letra da música no menu de música (busca no LRCLIB; desligado até a pessoa pedir)
    ("lyrics", "false"),
    // letra: a superfície que o seletor mostra, o tamanho e a espessura de cada uma, a família e o quanto o texto clareia
    ("font_surface", "settings"),
    ("font_scale_settings", "1"),
    ("font_scale_menus", "1"),
    ("font_scale_overview", "1"),
    ("font_weight_settings", "medium"),
    ("font_weight_menus", "medium"),
    ("font_weight_overview", "medium"),
    ("font_family", ""),
    ("text_light", "0.3"),
    // menu do Umbriel: vazio é "o que o config.toml disser"
    ("umbriel_gap", ""),
    ("umbriel_border", ""),
    ("umbriel_radius", ""),
    ("hover_wallpaper", "true"),
    ("animation_speed", "1"),
    ("reduce_motion", "false"),
    // clima
    ("weather_place", ""),
    ("weather_latitude", ""),
    ("weather_longitude", ""),
    ("weather_unit", "celsius"),
    ("weather_minutes", "15"),
    // integrações (cores exportadas para outros programas)
    ("integration_gtk", "false"),
    ("integration_qt", "false"),
    ("integration_qtct", "false"),
    ("integration_firefox", "false"),
    ("integration_luciole", "false"),
    ("integration_kitty", "false"),
    ("integration_foot", "false"),
    ("integration_tmux", "false"),
    ("integration_btop", "false"),
    ("integration_cava", "false"),
    ("integration_neovim", "false"),
    ("integration_css", "false"),
    // widgets flutuantes na área de trabalho
    ("floating_visibility", "never"),
    ("floating_corner", "bottom-right"),
    ("floating_scale", "1"),
    ("floating_opacity", "1"),
    ("widget_clock", "true"),
    ("widget_weather", "true"),
    ("widget_cpu", "true"),
    ("widget_memory", "true"),
    ("widget_temperature", "true"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Pill,
    Menus,
}

impl Which {
    fn key(self) -> &'static str {
        match self {
            Which::Pill => "pill",
            Which::Menus => "menus",
        }
    }
}

// o tema consulta estes dois sem pegar o lock dos ajustes
pub static REVISION: AtomicU64 = AtomicU64::new(0);
pub static DYNAMIC: AtomicBool = AtomicBool::new(false);
// o contorno das bolhas dentro dos menus e dos ajustes (ligado ou desligado)
pub static BUBBLES: AtomicBool = AtomicBool::new(true);

// cantos, bordas e destaques, lidos o tempo todo pelo tema sem pegar o lock dos ajustes
pub const LOOK: [&str; 6] = ["round_pill", "round_menus", "border_pill", "border_shell", "chip_pill", "chip_shell"];

static LOOK_VALUES: [AtomicU32; 6] = [
    AtomicU32::new(0x3f80_0000),
    AtomicU32::new(0x3f80_0000),
    AtomicU32::new(0x3e80_0000),
    AtomicU32::new(0x3e80_0000),
    AtomicU32::new(0x3f80_0000),
    AtomicU32::new(0x3f80_0000),
];

// 0 round_pill, 1 round_menus, 2 border_pill, 3 border_shell, 4 chip_pill, 5 chip_shell
pub fn look(index: usize) -> f32 {
    f32::from_bits(LOOK_VALUES[index].load(Ordering::Relaxed))
}

fn publish(values: &HashMap<String, String>, revision: u64) {
    // o clima dorme até a próxima busca: o lugar, a unidade ou o intervalo podem ter mudado
    crate::weather::wake();

    for (index, key) in LOOK.iter().enumerate() {
        let value: f32 = values.get(*key).and_then(|text| text.parse().ok()).unwrap_or(1.0);

        LOOK_VALUES[index].store(value.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    DYNAMIC.store(values.get("scheme").is_some_and(|scheme| scheme == "dinamico"), Ordering::Relaxed);
    BUBBLES.store(values.get("bubble_outline").is_none_or(|value| value == "true"), Ordering::Relaxed);
    REVISION.store(revision, Ordering::Relaxed);
}

pub struct Settings {
    // o que a pill usa
    values: HashMap<String, String>,
    // o que a tela de ajustes mostra, aplicado ou não
    draft: HashMap<String, String>,
    // sobe a cada Aplicar: quem guarda cálculos em cima dos ajustes sabe quando refazer
    revision: u64,
}

impl Service for Settings {
    fn new() -> Self {
        let values = parse(&fs::read_to_string(path().unwrap_or_default()).unwrap_or_default());

        publish(&values, 0);

        Self {
            draft: values.clone(),
            values,
            revision: 0,
        }
    }

    // muda por clique, e quando o arquivo é editado à mão
    fn listen() {
        crate::resilient::forever(Duration::from_secs(1), Duration::from_secs(30), watch_file);
    }
}

// de quanto em quanto tempo o arquivo é relido à procura de edição externa
const WATCH: Duration = Duration::from_secs(1);

// o arquivo mudou por fora (editor, dotfiles, backup restaurado): vale depois de ficar igual por uma
// leitura inteira, para um editor que grava aos poucos não aplicar o meio do caminho
fn watch_file() {
    let mut pending: Option<String> = None;

    loop {
        thread::sleep(WATCH);

        // sem arquivo (apagado, ou ainda não salvo) não é pedido para voltar aos padrões
        let Some(text) = path().and_then(|path| fs::read_to_string(path).ok()) else {
            pending = None;
            continue;
        };

        let differs = changed_outside(&text, &Settings::read().values);

        if !differs {
            pending = None;
            continue;
        }

        if pending.as_deref() != Some(text.as_str()) {
            pending = Some(text);
            continue;
        }

        pending = None;

        {
            let mut settings = Settings::write();

            // relido já com o lock: um Aplicar no meio-tempo grava o arquivo sob este mesmo lock
            let Some(text) = path().and_then(|path| fs::read_to_string(path).ok()) else {
                continue;
            };

            if !changed_outside(&text, &settings.values) {
                continue;
            }

            let values = parse(&text);

            // um rascunho sem mudanças acompanha; com mudanças em andamento na tela, elas ficam
            if settings.draft == settings.values {
                settings.draft = values.clone();
            }

            settings.values = values;
            settings.revision += 1;

            publish(&settings.values, settings.revision);
        }

        state::settings_applied();
    }
}

// o texto do arquivo diz algo diferente do que está em uso
fn changed_outside(text: &str, values: &HashMap<String, String>) -> bool {
    &parse(text) != values
}

impl Settings {
    // ---- o que a pill usa ----

    pub fn text(&self, key: &str) -> &str {
        self.values.get(key).map_or("", String::as_str)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.text(key) == "true"
    }

    // um número que não lê cai em 1, que todos os números daqui aceitam
    pub fn number(&self, key: &str) -> f32 {
        self.text(key).parse().unwrap_or(1.0)
    }

    pub fn pill_scale(&self) -> f32 {
        STEPS[nearest(self.number("pill"))]
    }

    pub fn menus_scale(&self) -> f32 {
        STEPS[nearest(self.number("menus"))]
    }

    // multiplica toda duração de animação: 0 com "reduzir movimento"
    pub fn motion(&self) -> f32 {
        if self.flag("reduce_motion") {
            0.0
        } else {
            1.0 / self.number("animation_speed").clamp(0.25, 4.0)
        }
    }

    // ---- o que a tela de ajustes mostra ----

    pub fn staged(&self, key: &str) -> &str {
        self.draft.get(key).map_or("", String::as_str)
    }

    pub fn staged_flag(&self, key: &str) -> bool {
        self.staged(key) == "true"
    }

    pub fn staged_number(&self, key: &str) -> f32 {
        self.staged(key).parse().unwrap_or(1.0)
    }

    pub fn staged_percent(&self, which: Which) -> u32 {
        (STEPS[nearest(self.staged_number(which.key()))] * 100.0).round() as u32
    }

    // o rascunho tem algo que a pill ainda não usa
    pub fn changed(&self) -> bool {
        self.draft != self.values
    }
}

// ---- mudanças ----

// só no rascunho; vale depois de aplicar
pub fn stage(key: &str, value: impl ToString) {
    let mut settings = Settings::write();

    if let Some(slot) = settings.draft.get_mut(key) {
        *slot = value.to_string();
    }
}

pub fn stage_toggle(key: &str) {
    let on = Settings::read().staged_flag(key);

    stage(key, !on);
}

// uma densidade um passo para cima ou para baixo; 0 volta ao padrão
pub fn step(which: Which, delta: i32) {
    let current = nearest(Settings::read().staged_number(which.key()));

    let next = if delta == 0 {
        DEFAULT
    } else {
        (current as i32 + delta).clamp(0, STEPS.len() as i32 - 1) as usize
    };

    stage(which.key(), (STEPS[next] * 100.0).round() as u32);
}

// todos os ajustes voltam ao padrão, ainda por aplicar
pub fn stage_defaults() {
    let mut settings = Settings::write();
    let mut draft = defaults();

    // o que foi escolhido no menu do Umbriel só sai pelo botão Restaurar de lá
    for look in crate::umbriel::Look::ALL {
        if let Some(value) = settings.values.get(look.setting()) {
            draft.insert(look.setting().to_string(), value.clone());
        }
    }

    settings.draft = draft;
}

// direto na pill e no arquivo, para chaves mexidas fora da tela de ajustes
pub fn set(key: &str, value: impl ToString) {
    {
        let mut settings = Settings::write();
        let value = value.to_string();

        settings.values.insert(key.to_string(), value.clone());
        settings.draft.insert(key.to_string(), value);
        settings.revision += 1;

        publish(&settings.values, settings.revision);
        save(&settings.values);
    }

    state::settings_applied();
}

pub fn apply() {
    {
        let mut settings = Settings::write();

        settings.values = settings.draft.clone();
        settings.revision += 1;

        publish(&settings.values, settings.revision);
        save(&settings.values);
    }

    state::settings_applied();
}

// o rascunho recomeça do que a pill usa
pub fn discard() {
    let mut settings = Settings::write();

    settings.draft = settings.values.clone();
}

fn defaults() -> HashMap<String, String> {
    DEFAULTS
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

pub fn path() -> Option<PathBuf> {
    Some(crate::paths::config()?.join("settings"))
}

// perder o arquivo só significa que a próxima partida usa os padrões
fn save(values: &HashMap<String, String>) {
    let Some(path) = path() else {
        return;
    };

    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    let _ = crate::atomic::write(&path, &serialize(values));
}

fn serialize(values: &HashMap<String, String>) -> String {
    let mut text = String::new();

    for (key, fallback) in DEFAULTS {
        let value = values.get(*key).map_or(*fallback, String::as_str);

        text.push_str(&format!("{key}={value}\n"));
    }

    text
}

// chaves que não existem mais são ignoradas; as que faltam ficam no padrão
fn parse(text: &str) -> HashMap<String, String> {
    let mut values = defaults();

    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };

        if let Some(slot) = values.get_mut(key.trim()) {
            *slot = value.trim().to_string();
        }
    }

    // arquivo antigo: o esquema fixo "padrao" era só o valor de fábrica, e o padrão agora é seguir o papel de parede
    let old = !text.lines().any(|line| line.trim_start().starts_with("scheme_rev=")) && !text.trim().is_empty();

    if old && values.get("scheme").is_some_and(|scheme| scheme == "padrao") {
        values.insert(String::from("scheme"), String::from("dinamico"));
    }

    values
}

// o passo de densidade mais perto de uma porcentagem qualquer
fn nearest(percent: f32) -> usize {
    let wanted = percent / 100.0;

    (0..STEPS.len())
        .min_by(|a, b| (STEPS[*a] - wanted).abs().total_cmp(&(STEPS[*b] - wanted).abs()))
        .unwrap_or(DEFAULT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_old_file() {
        let values = parse("pill=125\nmenus=80\n");

        assert_eq!(nearest(values["pill"].parse().unwrap()), 5);
        assert_eq!(nearest(values["menus"].parse().unwrap()), 1);
    }

    #[test]
    fn missing_keys_use_the_default() {
        let values = parse("");

        assert_eq!(values["scheme"], "dinamico");
        assert_eq!(values.len(), DEFAULTS.len());
    }

    #[test]
    fn an_old_fixed_default_follows_the_wallpaper_now() {
        // salvo antes de existir a versão do esquema: o "padrao" de fábrica vira dinâmico
        assert_eq!(parse("scheme=padrao\npill=100\n")["scheme"], "dinamico");
        // escolhido depois (com a versão gravada): vale
        assert_eq!(parse("scheme=padrao\nscheme_rev=2\n")["scheme"], "padrao");
        assert_eq!(parse("scheme=nord\n")["scheme"], "nord");
    }

    #[test]
    fn spots_an_outside_edit_but_not_its_own_file() {
        let values = defaults();

        // o que a pill salva não conta como edição externa
        assert!(!changed_outside(&serialize(&values), &values));
        // faltar chave (arquivo curto) também dá os padrões
        assert!(!changed_outside("", &values));
        assert!(changed_outside("user_name=Ana\n", &values));
        assert!(!changed_outside("banana=1\n", &values));
    }

    #[test]
    fn the_file_on_disk_comes_back_as_it_was_saved() {
        let folder = std::env::temp_dir().join(format!("hououin-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("settings");

        let mut values = defaults();
        // um "=" e espaços dentro do valor não podem quebrar a linha
        values.insert(String::from("user_photo"), String::from("~/fotos/a=b c.png"));
        values.insert(String::from("user_name"), String::from("Ana"));

        crate::atomic::write(&file, &serialize(&values)).unwrap();
        let back = parse(&fs::read_to_string(&file).unwrap());

        assert_eq!(back, values);
        // gravar de novo por cima não deixa lixo ao lado
        crate::atomic::write(&file, &serialize(&back)).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);

        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn hand_edited_files_are_forgiven() {
        // linhas em branco, sem "=", espaços em volta e fim de linha do Windows
        let values = parse("\r\n  user_name = Ana \r\nlixo sem igual\r\n\r\npill_scale\r\n");

        assert_eq!(values["user_name"], "Ana");
        assert_eq!(values.len(), DEFAULTS.len());
    }

    #[test]
    fn unknown_keys_are_dropped() {
        assert!(!parse("banana=1\n").contains_key("banana"));
    }

    #[test]
    fn round_trips() {
        let mut values = defaults();

        values.insert(String::from("user_name"), String::from("Ana"));

        assert_eq!(parse(&serialize(&values))["user_name"], "Ana");
    }

    #[test]
    fn snaps_to_the_nearest_step() {
        assert_eq!(nearest(104.0), 3);
        assert_eq!(nearest(500.0), STEPS.len() - 1);
        assert_eq!(nearest(1.0), 0);
    }

    #[test]
    fn largest_step_is_the_window_margin() {
        assert_eq!(STEPS[STEPS.len() - 1], MAX_SCALE);
    }

    #[test]
    fn look_keys_exist_and_default_to_the_old_look() {
        let values = defaults();

        for key in LOOK {
            assert!(values.contains_key(key));
        }

        assert_eq!(values["round_pill"], "1");
    }

    #[test]
    fn keys_are_unique() {
        let mut keys: Vec<_> = DEFAULTS.iter().map(|(key, _)| *key).collect();

        keys.sort_unstable();
        keys.dedup();

        assert_eq!(keys.len(), DEFAULTS.len());
    }
}
