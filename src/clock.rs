use std::ffi::c_char;
use std::time::{SystemTime, UNIX_EPOCH};

use amane::Service;

use crate::settings::Settings;

use crate::dates::{self, Date};

pub struct Clock {
    // hora e minuto (24 ou 12 horas): os mostradores grandes dividem em ":"
    pub time: String,
    // o que a pílula mostra: com segundos e AM/PM, conforme os ajustes
    pub long: String,
    pub date: String,
    // ano, mês e dia de hoje
    pub today: Date,
}

impl Service for Clock {
    fn new() -> Self {
        let (time, long, date, today) = now();

        Self { time, long, date, today }
    }

    fn update(&mut self) -> bool {
        let (time, long, date, today) = now();
        let changed = time != self.time || long != self.long || date != self.date || today != self.today;

        self.time = time;
        self.long = long;
        self.date = date;
        self.today = today;

        changed
    }
}

// a hora local vem da libc que o próprio std já liga (a mesma conta do comando `date`),
// sem criar um processo por segundo
#[repr(C)]
struct Tm {
    second: i32,
    minute: i32,
    hour: i32,
    day: i32,
    month: i32,
    year: i32,
    weekday: i32,
    yearday: i32,
    summer: i32,
    offset: i64,
    zone: *const c_char,
}

unsafe extern "C" {
    fn tzset();
    fn localtime_r(seconds: *const i64, out: *mut Tm) -> *mut Tm;
}

struct Local {
    date: Date,
    hour: u32,
    minute: u32,
    second: u32,
}

// o horário local de um instante (segundos desde 1970); `None` se a libc recusar
fn local(seconds: i64) -> Option<Local> {
    let mut tm = Tm {
        second: 0,
        minute: 0,
        hour: 0,
        day: 0,
        month: 0,
        year: 0,
        weekday: 0,
        yearday: 0,
        summer: 0,
        offset: 0,
        zone: std::ptr::null(),
    };

    // SAFETY: `tm` tem o mesmo desenho do `struct tm` da glibc e da musl no Linux, e vive até o fim da chamada;
    // `localtime_r` só escreve nele. `tzset` relê TZ e /etc/localtime, então uma troca de fuso vale na hora
    let filled = unsafe {
        tzset();
        localtime_r(&seconds, &mut tm)
    };

    if filled.is_null() {
        return None;
    }

    Some(Local {
        date: (tm.year + 1900, u32::try_from(tm.month + 1).ok()?, u32::try_from(tm.day).ok()?),
        hour: u32::try_from(tm.hour).ok()?,
        minute: u32::try_from(tm.minute).ok()?,
        second: u32::try_from(tm.second).ok()?,
    })
}

// (hora e minuto, o texto da pílula): 24 h, ou 12 h com AM/PM; segundos só na pílula
fn format(hour: u32, minute: u32, second: u32, twenty_four: bool, seconds: bool) -> (String, String) {
    let shown = match (twenty_four, hour % 12) {
        (true, _) => hour,
        (false, 0) => 12,
        (false, hour) => hour,
    };

    let time = format!("{shown:02}:{minute:02}");

    let mut long = time.clone();

    if seconds {
        long.push_str(&format!(":{second:02}"));
    }

    if !twenty_four {
        long.push_str(if hour < 12 { " AM" } else { " PM" });
    }

    (time, long)
}

// minutos desde a meia-noite, no horário local, de agora
pub fn minutes_now() -> Option<u32> {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    let now = local(seconds)?;

    Some(now.hour * 60 + now.minute)
}

// "2026-12-22 09:47:12" no horário local, para o registro
pub fn stamp(epoch: i64) -> String {
    match local(epoch) {
        Some(at) => format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", at.date.0, at.date.1, at.date.2, at.hour, at.minute, at.second),
        None => epoch.to_string(),
    }
}

fn now() -> (String, String, String, Date) {
    let (twenty_four, seconds) = {
        let settings = Settings::read();

        (settings.flag("clock_24_hour"), settings.flag("clock_seconds"))
    };

    let epoch = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0));

    let Some(local) = local(epoch) else {
        return (String::from("--:--"), String::from("--:--"), dates::pill_date(1970, 1, 1), (1970, 1, 1));
    };

    let (time, long) = format(local.hour, local.minute, local.second, twenty_four, seconds);
    let date = dates::pill_date(local.date.0, local.date.1, local.date.2);

    (time, long, date, local.date)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_four_hour_and_seconds() {
        assert_eq!(format(0, 5, 9, true, false), ("00:05".to_string(), "00:05".to_string()));
        assert_eq!(format(23, 59, 7, true, true), ("23:59".to_string(), "23:59:07".to_string()));
    }

    #[test]
    fn twelve_hour_wraps_midnight_and_noon() {
        assert_eq!(format(0, 0, 0, false, false), ("12:00".to_string(), "12:00 AM".to_string()));
        assert_eq!(format(9, 3, 0, false, false), ("09:03".to_string(), "09:03 AM".to_string()));
        assert_eq!(format(12, 30, 0, false, false), ("12:30".to_string(), "12:30 PM".to_string()));
        assert_eq!(format(15, 45, 30, false, true), ("03:45".to_string(), "03:45:30 PM".to_string()));
    }

    #[test]
    fn stamp_has_the_log_format() {
        let text = stamp(1_800_000_000);

        assert_eq!(text.len(), 19, "{text}");
        assert_eq!(&text[4..5], "-");
        assert_eq!(&text[10..11], " ");
        assert_eq!(&text[13..14], ":");
    }

    #[test]
    fn local_time_agrees_with_the_system_date_command() {
        let epoch = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
        let ours = local(epoch).expect("a hora local");

        let output = std::process::Command::new("date").arg("+%Y-%m-%d %H:%M").output().expect("date");
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();

        // um minuto pode virar entre as duas leituras: só o dia e a hora precisam bater
        let expected = format!("{:04}-{:02}-{:02} {:02}", ours.date.0, ours.date.1, ours.date.2, ours.hour);

        assert!(text.starts_with(&expected), "{text} não começa com {expected}");
    }
}
