// o que o painel mostra do sistema e o amane não traz pronto: usuário, tempo ligado e temperatura
use std::fs;
use std::time::Duration;

use std::path::PathBuf;

use amane::Service;

use crate::settings::Settings;

pub struct System {
    pub user: String,
    pub session: String,
    pub uptime: String,
    // em graus, quando algum sensor responde
    pub temperature: Option<u8>,
}

impl Service for System {
    fn new() -> Self {
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_else(|_| String::from("usuário"));

        let session = std::env::var("XDG_CURRENT_DESKTOP")
            .ok()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| String::from("Umbriel"));

        Self {
            user,
            session,
            uptime: uptime(),
            temperature: temperature(),
        }
    }

    fn interval() -> Duration {
        Duration::from_secs(5)
    }

    fn update(&mut self) -> bool {
        let (uptime, temperature) = (uptime(), temperature());
        let changed = uptime != self.uptime || temperature != self.temperature;

        self.uptime = uptime;
        self.temperature = temperature;

        changed
    }
}

// "up 16 hours, 22 minutes"
fn uptime() -> String {
    let seconds = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|text| text.split_whitespace().next().and_then(|n| n.parse::<f64>().ok()))
        .unwrap_or(0.0) as u64;

    describe(seconds)
}

pub fn describe(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3_600 % 24, seconds / 60 % 60);

    let unit = |count: u64, one: &str, many: &str| format!("{count} {}", if count == 1 { one } else { many });

    let mut parts = Vec::new();

    if days > 0 {
        parts.push(unit(days, "day", "days"));
    }

    if hours > 0 || days > 0 {
        parts.push(unit(hours, "hour", "hours"));
    }

    parts.push(unit(minutes, "minute", "minutes"));

    format!("up {}", parts.join(", "))
}

// o sensor da CPU, pelos nomes conhecidos; senão a primeira zona térmica
fn temperature() -> Option<u8> {
    let read = |path: String| -> Option<u8> {
        let millidegrees: i64 = fs::read_to_string(path).ok()?.trim().parse().ok()?;

        (millidegrees > 0).then(|| (millidegrees / 1000).min(255) as u8)
    };

    for entry in fs::read_dir("/sys/class/hwmon").ok()?.flatten() {
        let path = entry.path();
        let name = fs::read_to_string(path.join("name")).unwrap_or_default();

        if matches!(name.trim(), "coretemp" | "k10temp" | "zenpower" | "cpu_thermal") {
            for input in ["temp1_input", "temp2_input"] {
                if let Some(value) = read(path.join(input).display().to_string()) {
                    return Some(value);
                }
            }
        }
    }

    (0..8).find_map(|zone| read(format!("/sys/class/thermal/thermal_zone{zone}/temp")))
}

// o nome que a pílula mostra: o dos ajustes, ou o do sistema
pub fn display_name() -> String {
    let name = Settings::read().text("user_name").trim().to_string();

    if name.is_empty() { System::read().user.clone() } else { name }
}

// a foto: a dos ajustes (com ~), ou ~/.face
pub fn photo() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let chosen = Settings::read().text("user_photo").trim().to_string();

    let path = match chosen.strip_prefix("~/") {
        Some(rest) => PathBuf::from(&home).join(rest),
        None if chosen.is_empty() => PathBuf::from(&home).join(".face"),
        None => PathBuf::from(chosen),
    };

    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_reads_like_the_uptime_command() {
        assert_eq!(describe(59), "up 0 minutes");
        assert_eq!(describe(60), "up 1 minute");
        assert_eq!(describe(16 * 3600 + 22 * 60), "up 16 hours, 22 minutes");
        assert_eq!(describe(86_400 + 3600), "up 1 day, 1 hour, 0 minutes");
    }
}
