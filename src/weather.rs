// clima pelo Open-Meteo (gratuito, sem chave); o `curl` faz as requisições
use std::env;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use amane::Service;

use crate::dates::{self, Date};
use crate::json::Json;
use crate::settings::Settings;

const RETRY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Loading,
    Ready,
    Failed,
    // nenhum lugar escolhido ainda: nada é buscado até o usuário informar
    NoPlace,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Current {
    pub temperature: i32,
    pub feels_like: i32,
    pub humidity: u32,
    pub wind: u32,
    pub code: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub date: Date,
    pub code: u32,
    pub max: i32,
    pub min: i32,
}

#[derive(Default)]
pub struct Weather {
    pub status: Status,
    pub city: String,
    pub current: Option<Current>,
    // hoje e os próximos dias
    pub days: Vec<Day>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Sun,
    PartlyCloudy,
    Cloud,
    Fog,
    Rain,
    Snow,
    Storm,
}

// códigos WMO que o Open-Meteo devolve
pub fn icon(code: u32) -> Icon {
    match code {
        0 | 1 => Icon::Sun,
        2 => Icon::PartlyCloudy,
        45 | 48 => Icon::Fog,
        51..=67 | 80..=82 => Icon::Rain,
        71..=77 | 85 | 86 => Icon::Snow,
        95..=99 => Icon::Storm,
        _ => Icon::Cloud,
    }
}

pub fn describe(code: u32) -> &'static str {
    match code {
        0 => "Céu limpo",
        1 => "Quase limpo",
        2 => "Parcialmente nublado",
        3 => "Nublado",
        45 | 48 => "Neblina",
        51..=55 => "Garoa",
        56 | 57 | 66 | 67 => "Chuva gelada",
        61 | 63 | 80 | 81 => "Chuva",
        65 | 82 => "Chuva forte",
        71..=77 | 85 | 86 => "Neve",
        95 => "Trovoadas",
        96 | 99 => "Trovoadas com granizo",
        _ => "Tempo instável",
    }
}

impl Service for Weather {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {
        let mut wanted = Wanted::read();
        let mut place: Option<(String, f64, f64)> = None;
        let mut next = Instant::now();

        loop {
            let now = Wanted::read();

            // o local ou a unidade mudaram nos ajustes: busca de novo já
            if now != wanted {
                wanted = now;
                place = None;
                next = Instant::now();
            }

            if REFRESH.swap(false, Ordering::Relaxed) {
                next = Instant::now();
            }

            if Instant::now() >= next && wanted.city.is_empty() && wanted.coordinates.is_none() {
                // primeira execução: pede o lugar em vez de adivinhar um
                publish(Status::NoPlace, String::new(), None, Vec::new());
                next = Instant::now() + wanted.interval;
            } else if Instant::now() >= next {
                if place.is_none() {
                    place = wanted.resolve();
                }

                let report = place
                    .as_ref()
                    .and_then(|(_, latitude, longitude)| forecast(*latitude, *longitude, wanted.fahrenheit));

                next = Instant::now()
                    + match (report, &place) {
                        (Some((current, days)), Some((name, _, _))) => {
                            publish(Status::Ready, name.clone(), Some(current), days);
                            wanted.interval
                        }
                        _ => {
                            // com dados antigos na tela, só marca a falha
                            publish_failure(wanted.city.clone());
                            RETRY
                        }
                    };
            }

            wait(next.saturating_duration_since(Instant::now()));
        }
    }
}

// "atualizar agora" dos ajustes
static REFRESH: AtomicBool = AtomicBool::new(false);

pub fn refresh_now() {
    REFRESH.store(true, Ordering::Relaxed);
    wake();
}

// há algo novo para olhar: o pedido de atualizar ou uma mudança nos ajustes
static WOKEN: Mutex<bool> = Mutex::new(false);
static WAKE: Condvar = Condvar::new();

pub fn wake() {
    *crate::resilient::lock(&WOKEN) = true;
    WAKE.notify_all();
}

// dorme até a próxima busca, ou até `wake`; um aviso que chegou antes não se perde
fn wait(timeout: Duration) {
    let woken = crate::resilient::lock(&WOKEN);

    let (mut woken, _) = WAKE
        .wait_timeout_while(woken, timeout, |woken| !*woken)
        .unwrap_or_else(PoisonError::into_inner);

    *woken = false;
}

// o que os ajustes pedem: o nome do lugar, as coordenadas (se escritas), a unidade e o intervalo
#[derive(Debug, Clone, PartialEq)]
struct Wanted {
    city: String,
    coordinates: Option<(f64, f64)>,
    fahrenheit: bool,
    interval: Duration,
}

impl Wanted {
    fn read() -> Self {
        let settings = Settings::read();

        let name = settings.text("weather_place").trim().to_string();

        let city = if !name.is_empty() {
            name
        } else {
            env::var("HOUOUIN_CITY").unwrap_or_default()
        };

        let coordinates = settings
            .text("weather_latitude")
            .trim()
            .parse::<f64>()
            .ok()
            .zip(settings.text("weather_longitude").trim().parse::<f64>().ok())
            .filter(|(latitude, longitude)| latitude.abs() <= 90.0 && longitude.abs() <= 180.0);

        Self {
            city,
            coordinates,
            fahrenheit: settings.text("weather_unit") == "fahrenheit",
            interval: Duration::from_secs(60 * settings.number("weather_minutes").clamp(1.0, 240.0) as u64),
        }
    }

    // coordenadas escritas valem mais que o nome
    fn resolve(&self) -> Option<(String, f64, f64)> {
        match self.coordinates {
            Some((latitude, longitude)) => Some((if self.city.is_empty() { "Local".to_string() } else { self.city.clone() }, latitude, longitude)),
            None => locate(&self.city),
        }
    }
}

fn publish(status: Status, city: String, current: Option<Current>, days: Vec<Day>) {
    {
        let weather = Weather::read();

        if weather.status == status
            && weather.city == city
            && weather.current == current
            && weather.days == days
        {
            return;
        }
    }

    let mut weather = Weather::write();

    weather.status = status;
    weather.city = city;
    weather.current = current;
    weather.days = days;
}

fn publish_failure(city: String) {
    let (current, days) = {
        let weather = Weather::read();

        (weather.current.clone(), weather.days.clone())
    };

    publish(Status::Failed, city, current, days);
}

fn get(url: &str) -> Option<Json> {
    let output = Command::new("curl")
        .args(["-sf", "--max-time", "10", "--", url])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    Json::parse(String::from_utf8_lossy(&output.stdout).trim())
}

fn locate(city: &str) -> Option<(String, f64, f64)> {
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=pt&format=json",
        encode(city)
    );

    let json = get(&url)?;
    let first = json.get("results")?.list()?.first()?;

    Some((
        first.get("name")?.text()?.to_string(),
        first.get("latitude")?.number()?,
        first.get("longitude")?.number()?,
    ))
}

fn forecast(latitude: f64, longitude: f64, fahrenheit: bool) -> Option<(Current, Vec<Day>)> {
    let unit = if fahrenheit { "&temperature_unit=fahrenheit" } else { "" };

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=4{unit}"
    );

    parse(&get(&url)?)
}

fn parse(json: &Json) -> Option<(Current, Vec<Day>)> {
    let now = json.get("current")?;
    let number = |key| now.get(key)?.number();

    let current = Current {
        temperature: number("temperature_2m")?.round() as i32,
        feels_like: number("apparent_temperature")?.round() as i32,
        humidity: number("relative_humidity_2m")?.round() as u32,
        wind: number("wind_speed_10m")?.round() as u32,
        code: number("weather_code")? as u32,
    };

    let daily = json.get("daily")?;
    let column = |key| daily.get(key)?.list();

    let (dates_, codes) = (column("time")?, column("weather_code")?);
    let (highs, lows) = (column("temperature_2m_max")?, column("temperature_2m_min")?);

    let days = (0..dates_.len())
        .filter_map(|i| {
            Some(Day {
                date: dates::parse(dates_.get(i)?.text()?)?,
                code: codes.get(i)?.number()? as u32,
                max: highs.get(i)?.number()?.round() as i32,
                min: lows.get(i)?.number()?.round() as i32,
            })
        })
        .collect();

    Some((current, days))
}

// o nome da cidade vai na URL: tudo que não é letra simples vira %XX
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (byte as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_names() {
        assert_eq!(encode("São Paulo"), "S%C3%A3o%20Paulo");
        assert_eq!(encode("Recife"), "Recife");
    }

    #[test]
    fn reads_a_forecast() {
        let json = Json::parse(
            r#"{"current":{"temperature_2m":27.6,"apparent_temperature":30.1,
            "relative_humidity_2m":71,"weather_code":2,"wind_speed_10m":12.4},
            "daily":{"time":["2026-12-11","2026-12-12"],"weather_code":[2,61],
            "temperature_2m_max":[31.2,30.4],"temperature_2m_min":[24.1,23.5]}}"#,
        )
        .unwrap();

        let (current, days) = parse(&json).unwrap();

        assert_eq!((current.temperature, current.feels_like, current.wind), (28, 30, 12));
        assert_eq!(days.len(), 2);
        assert_eq!((days[1].date, days[1].code, days[1].max), ((2026, 12, 12), 61, 30));
    }

    #[test]
    fn broken_answers_are_refused() {
        assert!(parse(&Json::parse(r#"{"current":{}}"#).unwrap()).is_none());
    }

    #[test]
    fn typed_coordinates_need_no_name_and_nothing_is_guessed() {
        let wanted = Wanted { city: String::new(), coordinates: Some((-8.05, -34.88)), fahrenheit: false, interval: Duration::from_secs(60) };

        assert_eq!(wanted.resolve(), Some(("Local".to_string(), -8.05, -34.88)));
    }

    #[test]
    fn a_wake_before_the_wait_is_not_lost() {
        wake();

        let started = Instant::now();
        wait(Duration::from_secs(30));

        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn codes_map_to_icons() {
        assert_eq!(icon(0), Icon::Sun);
        assert_eq!(icon(63), Icon::Rain);
        assert_eq!(icon(95), Icon::Storm);
        assert_eq!(icon(3), Icon::Cloud);
    }
}
