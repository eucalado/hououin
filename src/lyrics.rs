// letras sincronizadas da música que está tocando, buscadas no LRCLIB (https://lrclib.net) pelo `curl`.
// Só busca quando o ajuste está ligado e uma tela pede a letra (o menu de música aberto); guarda o resultado
// em ~/.cache/hououin/lyrics, então cada faixa vai à internet uma vez
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use amane::Service;

use crate::json::Json;
use crate::settings::Settings;

const SITE: &str = "https://lrclib.net/api";

// quem não achou uma letra só tenta de novo depois disso
const MISS_DAYS: u64 = 3;

// o serviço casa a duração com até 2 s de diferença; a busca é filtrada pelo mesmo critério
const TOLERANCE: f64 = 2.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub at: Duration,
    pub text: String,
}

// o que a tela recebe
#[derive(Clone, Default)]
pub enum Found {
    #[default]
    Nothing,
    Instrumental,
    Lines(Arc<Vec<Line>>),
}

#[derive(Default)]
pub struct Lyrics {
    // a faixa de que `shown` é a letra
    key: String,
    shown: Found,

    // faixas sendo buscadas agora
    started: HashSet<String>,
}

impl Service for Lyrics {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {}
}

// chamado pela tela, a cada desenho: não escreve; o que falta vem de uma thread, que faz a tela redesenhar
pub fn find(title: &str, artist: &str, length: Duration) -> Found {
    if title.is_empty() || artist.is_empty() || length.is_zero() || !Settings::read().flag("lyrics") {
        return Found::Nothing;
    }

    let seconds = length.as_secs_f64().round() as u64;
    let key = key(title, artist, seconds);

    {
        let service = Lyrics::read();

        if service.key == key {
            return service.shown.clone();
        }

        if service.started.contains(&key) {
            return Found::Nothing;
        }
    }

    let (title, artist) = (title.to_string(), artist.to_string());

    std::thread::spawn(move || {
        crate::resilient::guarded(|| load(key, &title, &artist, seconds));
    });

    Found::Nothing
}

// onde ficam as letras guardadas
pub fn folder() -> Option<PathBuf> {
    Some(crate::paths::cache()?.join("lyrics"))
}

fn key(title: &str, artist: &str, seconds: u64) -> String {
    let mut hasher = DefaultHasher::new();

    (title.to_lowercase(), artist.to_lowercase(), seconds).hash(&mut hasher);

    format!("{:x}", hasher.finish())
}

fn load(key: String, title: &str, artist: &str, seconds: u64) {
    if !Lyrics::write().started.insert(key.clone()) {
        return;
    }

    let shown = from_disk(&key).unwrap_or_else(|| fetch(&key, title, artist, seconds));

    let mut service = Lyrics::write();

    service.started.remove(&key);
    service.key = key;
    service.shown = shown;
}

// `None` quando não há nada guardado (ou o "não achei" já venceu)
fn from_disk(key: &str) -> Option<Found> {
    let folder = folder()?;

    let synced = folder.join(format!("{key}.lrc"));

    if let Ok(text) = std::fs::read_to_string(&synced) {
        let lines = parse(&text);

        if !lines.is_empty() {
            crate::cache::used(&synced);

            return Some(Found::Lines(Arc::new(lines)));
        }
    }

    if folder.join(format!("{key}.inst")).is_file() {
        return Some(Found::Instrumental);
    }

    let miss = folder.join(format!("{key}.none"));

    let age = std::fs::metadata(&miss).and_then(|meta| meta.modified()).ok().and_then(|time| SystemTime::now().duration_since(time).ok())?;

    if age < Duration::from_secs(MISS_DAYS * 24 * 3600) {
        return Some(Found::Nothing);
    }

    let _ = std::fs::remove_file(&miss);

    None
}

fn fetch(key: &str, title: &str, artist: &str, seconds: u64) -> Found {
    let Some(folder) = folder() else {
        return Found::Nothing;
    };

    let _ = std::fs::create_dir_all(&folder);

    match lookup(title, artist, seconds) {
        // sem rede: não vale marcar a faixa como "sem letra"
        Err(()) => Found::Nothing,

        Ok(Some(Reply::Instrumental)) => {
            let _ = crate::atomic::write(&folder.join(format!("{key}.inst")), "");

            Found::Instrumental
        }

        Ok(Some(Reply::Synced(text))) => {
            let _ = crate::atomic::write(&folder.join(format!("{key}.lrc")), &text);

            Found::Lines(Arc::new(parse(&text)))
        }

        Ok(None) => {
            let _ = crate::atomic::write(&folder.join(format!("{key}.none")), "");

            Found::Nothing
        }
    }
}

#[derive(Debug, PartialEq)]
enum Reply {
    Synced(String),
    Instrumental,
}

// primeiro o título como veio, depois sem "(Remastered)" e afins; por fim a busca, que não exige o álbum.
// `Err` quando a internet falhou (diferente de "esse serviço não conhece a faixa")
fn lookup(title: &str, artist: &str, seconds: u64) -> Result<Option<Reply>, ()> {
    let cleaned = clean_title(title);

    let mut titles = vec![title];

    if cleaned != title && !cleaned.is_empty() {
        titles.push(&cleaned);
    }

    for name in &titles {
        if let Some(body) = request("get", name, artist, Some(seconds))?
            && let Some(reply) = Json::parse(&body).and_then(|json| from_get(&json))
        {
            return Ok(Some(reply));
        }
    }

    let name = titles.last().copied().unwrap_or(title);

    let Some(body) = request("search", name, artist, None)? else {
        return Ok(None);
    };

    Ok(Json::parse(&body).and_then(|json| from_search(&json, seconds as f64)))
}

// `Ok(None)`: o serviço respondeu que não tem (404); `Err`: não deu para falar com ele
fn request(endpoint: &str, title: &str, artist: &str, seconds: Option<u64>) -> Result<Option<String>, ()> {
    let agent = format!("hououin/{} (https://github.com/eucalado/hououin)", env!("CARGO_PKG_VERSION"));

    let mut command = Command::new("curl");

    command.args(["-sf", "--max-time", "10", "-A", &agent, "--get", &format!("{SITE}/{endpoint}")]);
    command.args(["--data-urlencode", &format!("track_name={title}"), "--data-urlencode", &format!("artist_name={artist}")]);

    if let Some(seconds) = seconds {
        command.args(["--data-urlencode", &format!("duration={seconds}")]);
    }

    let output = crate::resilient::output(&mut command, Duration::from_secs(14)).ok_or(())?;

    match output.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned())),
        // 22: o servidor respondeu com erro (404 quando a faixa não existe)
        Some(22) => Ok(None),
        _ => Err(()),
    }
}

fn reply_of(entry: &Json) -> Option<Reply> {
    if entry.get("instrumental").is_some_and(Json::is_true) {
        return Some(Reply::Instrumental);
    }

    let text = entry.get("syncedLyrics")?.text()?;

    (!parse(text).is_empty()).then(|| Reply::Synced(text.to_string()))
}

fn from_get(json: &Json) -> Option<Reply> {
    reply_of(json)
}

// a busca devolve uma lista: vale a primeira com a duração da faixa que toca
fn from_search(json: &Json, seconds: f64) -> Option<Reply> {
    json.list()?
        .iter()
        .filter(|entry| entry.get("duration").and_then(Json::number).is_some_and(|duration| (duration - seconds).abs() <= TOLERANCE))
        .find_map(reply_of)
}

// tira "(Remastered 2011)", "[Live]" e o "- Remastered" do fim, que o serviço não conhece
pub fn clean_title(title: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;

    for letter in title.chars() {
        match letter {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(letter),
            _ => {}
        }
    }

    let mut out = out.split_whitespace().collect::<Vec<_>>().join(" ");

    if let Some(at) = out.find(" - ") {
        let tail = out[at + 3..].to_lowercase();

        if ["remaster", "live", "mono", "stereo", "version", "edit", "mix", "single", "radio"].iter().any(|word| tail.contains(word)) {
            out.truncate(at);
        }
    }

    out
}

// ---------- o formato LRC ----------

// "[01:23.45] texto"; várias marcas na mesma linha valem para o mesmo texto; "[offset:+500]" desloca tudo
pub fn parse(text: &str) -> Vec<Line> {
    let mut offset: f64 = 0.0;
    let mut lines: Vec<Line> = Vec::new();

    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps: Vec<f64> = Vec::new();

        while let Some(inner) = rest.strip_prefix('[') {
            let Some(end) = inner.find(']') else {
                break;
            };

            let tag = &inner[..end];

            if let Some(value) = tag.strip_prefix("offset:") {
                offset = value.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
            } else if let Some(seconds) = stamp(tag) {
                stamps.push(seconds);
            } else if !tag.contains(':') {
                // não é marca nenhuma: o resto é texto
                break;
            }

            rest = inner[end + 1..].trim_start();
        }

        if stamps.is_empty() {
            continue;
        }

        let text = without_word_marks(rest);

        for seconds in stamps {
            // no padrão, deslocamento positivo adianta a letra
            let at = (seconds - offset).max(0.0);

            lines.push(Line { at: Duration::from_secs_f64(at), text: text.clone() });
        }
    }

    lines.sort_by_key(|line| line.at);

    lines
}

// "mm:ss", "mm:ss.xx" ou "mm:ss.xxx"; marcas de metadados ("ar:", "ti:") não passam
fn stamp(tag: &str) -> Option<f64> {
    let (minutes, seconds) = tag.split_once(':')?;

    if !minutes.chars().all(|c| c.is_ascii_digit()) || minutes.is_empty() {
        return None;
    }

    let minutes: f64 = minutes.parse().ok()?;
    let seconds: f64 = seconds.parse().ok().filter(|seconds: &f64| seconds.is_finite() && *seconds >= 0.0)?;

    Some(minutes * 60.0 + seconds)
}

// tira as marcas por palavra ("<00:12.50>") que algumas letras trazem
fn without_word_marks(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;

    for letter in text.chars() {
        match letter {
            '<' => inside = true,
            '>' if inside => inside = false,
            _ if !inside => out.push(letter),
            _ => {}
        }
    }

    out.trim().to_string()
}

// a linha que está valendo na posição `at`: a última cujo tempo já passou
pub fn current(lines: &[Line], at: Duration) -> Option<usize> {
    lines.partition_point(|line| line.at <= at).checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(value: f64) -> Duration {
        Duration::from_secs_f64(value)
    }

    #[test]
    fn reads_stamps_with_hundredths_and_thousandths() {
        let lines = parse("[00:12.50] Hello\n[01:02.345]It's me\n[10:00]end");

        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], Line { at: secs(12.5), text: "Hello".into() });
        assert_eq!(lines[1].at, secs(62.345));
        assert_eq!(lines[1].text, "It's me");
        assert_eq!(lines[2].at, secs(600.0));
    }

    #[test]
    fn several_stamps_share_one_text_and_the_result_is_sorted() {
        let lines = parse("[01:00.00][00:10.00]chorus\n[00:30.00]verse");

        let times: Vec<f64> = lines.iter().map(|line| line.at.as_secs_f64()).collect();

        assert_eq!(times, [10.0, 30.0, 60.0]);
        assert_eq!(lines[0].text, "chorus");
        assert_eq!(lines[2].text, "chorus");
    }

    #[test]
    fn metadata_and_garbage_lines_are_skipped() {
        let lines = parse("[ar:Adele]\n[ti:Hello]\n[length: 04:55]\n\nsem marca\n[00:05.00]ok\n[xx:yy]quebrado\n[00:07");

        assert_eq!(lines, [Line { at: secs(5.0), text: "ok".into() }]);
    }

    #[test]
    fn an_empty_text_is_kept_to_blank_the_screen_in_instrumental_breaks() {
        let lines = parse("[00:10.00]a\n[00:20.00]\n[00:30.00]b");

        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].text, "");
    }

    #[test]
    fn a_positive_offset_brings_the_lyrics_forward() {
        let lines = parse("[offset:+500]\n[00:10.00]a");

        assert_eq!(lines[0].at, secs(9.5));

        // nunca antes do começo
        assert_eq!(parse("[offset:+5000]\n[00:01.00]a")[0].at, Duration::ZERO);
    }

    #[test]
    fn word_marks_are_dropped() {
        assert_eq!(parse("[00:01.00]<00:01.00>Hel<00:01.50>lo <00:02.00>you")[0].text, "Hello you");
    }

    #[test]
    fn the_current_line_is_the_last_one_already_reached() {
        let lines = parse("[00:10.00]a\n[00:20.00]b\n[00:30.00]c");

        assert_eq!(current(&lines, secs(0.0)), None);
        assert_eq!(current(&lines, secs(9.9)), None);
        assert_eq!(current(&lines, secs(10.0)), Some(0));
        assert_eq!(current(&lines, secs(25.0)), Some(1));
        assert_eq!(current(&lines, secs(500.0)), Some(2));
        assert_eq!(current(&[], secs(5.0)), None);
    }

    #[test]
    fn titles_lose_the_remaster_noise_but_keep_real_dashes() {
        assert_eq!(clean_title("Hello (Remastered 2011)"), "Hello");
        assert_eq!(clean_title("Hello [Live at Wembley]"), "Hello");
        assert_eq!(clean_title("Hello - Remastered 2011"), "Hello");
        assert_eq!(clean_title("Hello - Radio Edit"), "Hello");
        assert_eq!(clean_title("Nome - Parte Dois"), "Nome - Parte Dois");
        assert_eq!(clean_title("  Duas   palavras (x) "), "Duas palavras");
        assert_eq!(clean_title("(só parênteses)"), "");
    }

    #[test]
    fn the_key_ignores_case_and_changes_with_the_track() {
        assert_eq!(key("Hello", "Adele", 295), key("HELLO", "adele", 295));
        assert_ne!(key("Hello", "Adele", 295), key("Hello", "Adele", 200));
        assert_ne!(key("Hello", "Adele", 295), key("Hello", "Lionel Richie", 295));
    }

    #[test]
    fn a_get_answer_with_synced_lyrics_is_used() {
        let json = Json::parse(r#"{"id":1,"instrumental":false,"duration":296.0,"plainLyrics":"x","syncedLyrics":"[00:01.00]oi"}"#).unwrap();

        assert_eq!(from_get(&json), Some(Reply::Synced("[00:01.00]oi".into())));
    }

    #[test]
    fn plain_lyrics_alone_are_not_enough_and_instrumental_is_recognised() {
        let plain = Json::parse(r#"{"instrumental":false,"plainLyrics":"x","syncedLyrics":null}"#).unwrap();
        let empty = Json::parse(r#"{"instrumental":false,"syncedLyrics":""}"#).unwrap();
        let instrumental = Json::parse(r#"{"instrumental":true,"syncedLyrics":null}"#).unwrap();

        assert_eq!(from_get(&plain), None);
        assert_eq!(from_get(&empty), None);
        assert_eq!(from_get(&instrumental), Some(Reply::Instrumental));
    }

    #[test]
    fn the_search_takes_the_entry_with_the_right_duration() {
        let json = Json::parse(
            r#"[
                {"duration":180.0,"syncedLyrics":"[00:01.00]curta"},
                {"duration":236.0,"syncedLyrics":null},
                {"duration":235.0,"syncedLyrics":"[00:01.00]certa"}
            ]"#,
        )
        .unwrap();

        assert_eq!(from_search(&json, 235.0), Some(Reply::Synced("[00:01.00]certa".into())));
        // nenhuma com a duração: melhor sem letra do que a letra de outra versão
        assert_eq!(from_search(&json, 300.0), None);
        assert_eq!(from_search(&Json::parse("[]").unwrap(), 235.0), None);
        assert_eq!(from_search(&Json::parse(r#"{"x":1}"#).unwrap(), 235.0), None);
    }

    #[test]
    fn nothing_is_asked_while_the_setting_is_off_or_the_track_is_incomplete() {
        assert!(matches!(find("Hello", "Adele", Duration::from_secs(295)), Found::Nothing));
        assert!(matches!(find("", "Adele", Duration::from_secs(295)), Found::Nothing));
        assert!(matches!(find("Hello", "", Duration::from_secs(295)), Found::Nothing));
        assert!(matches!(find("Hello", "Adele", Duration::ZERO), Found::Nothing));
    }
}
