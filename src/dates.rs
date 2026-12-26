// contas de calendário feitas à mão (o amane não aceita outras bibliotecas)

pub const MONTHS: [&str; 12] = [
    "Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro",
    "Outubro", "Novembro", "Dezembro",
];

pub const WEEKDAYS: [&str; 7] = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];

const MONTHS_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

const WEEKDAYS_EN: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

// o nome do mês (1 a 12) no idioma de agora
pub fn month_name(month: u32) -> &'static str {
    let index = month as usize - 1;

    if crate::lang::english() { MONTHS_EN[index] } else { MONTHS[index] }
}

// o dia da semana (0 é domingo) no idioma de agora
pub fn weekday_name(weekday: usize) -> &'static str {
    if crate::lang::english() { WEEKDAYS_EN[weekday] } else { WEEKDAYS[weekday] }
}

// "Seg 21 dez 2026" ou "Mon Dec 21 2026"; as três primeiras letras dos nomes
pub fn short_date(year: i32, month: u32, day: u32, weekday: usize) -> String {
    let short = |name: &str| name.chars().take(3).collect::<String>();

    if crate::lang::english() {
        format!("{} {} {day} {year}", short(weekday_name(weekday)), short(month_name(month)))
    } else {
        format!("{} {day} {} {year}", short(weekday_name(weekday)), short(month_name(month)).to_lowercase())
    }
}

// "seg, 21 dez" ou "Mon, Dec 21": a data curta da pílula estendida
pub fn pill_date(year: i32, month: u32, day: u32) -> String {
    let weekday = weekday(year, month, day) as usize;
    let short = |name: &str| name.chars().take(3).collect::<String>();

    if crate::lang::english() {
        format!("{}, {} {day}", short(weekday_name(weekday)), short(month_name(month)))
    } else {
        format!("{}, {day:02} {}", short(weekday_name(weekday)).to_lowercase(), short(month_name(month)).to_lowercase())
    }
}

pub type Date = (i32, u32, u32);

pub fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

// 0 é domingo
pub fn weekday(year: i32, month: u32, day: u32) -> u32 {
    const OFFSET: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];

    let year = if month < 3 { year - 1 } else { year };
    let sum = year + year / 4 - year / 100 + year / 400 + OFFSET[month as usize - 1] + day as i32;

    sum.rem_euclid(7) as u32
}

// meses antes ou depois, virando o ano quando precisa
pub fn shift(year: i32, month: u32, step: i32) -> (i32, u32) {
    let index = year * 12 + month as i32 - 1 + step;

    (index.div_euclid(12), index.rem_euclid(12) as u32 + 1)
}

// "2026-12-11"
pub fn parse(text: &str) -> Option<Date> {
    let mut parts = text.trim().split('-');

    let year = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;

    ((1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month))
        .then_some((year, month, day))
}

// sempre 6 semanas de 7 dias, para a altura da grade não mudar de mês para mês
pub fn grid(year: i32, month: u32) -> [[Option<u32>; 7]; 6] {
    let mut grid = [[None; 7]; 6];
    let first = weekday(year, month, 1) as usize;

    for day in 1..=days_in_month(year, month) {
        let slot = first + day as usize - 1;

        grid[slot / 7][slot % 7] = Some(day);
    }

    grid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays_are_right() {
        assert_eq!(weekday(2026, 12, 11), 5); // sexta
        assert_eq!(weekday(2000, 1, 1), 6); // sábado
        assert_eq!(weekday(2024, 2, 29), 4); // quinta
    }

    #[test]
    fn leap_years() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
    }

    #[test]
    fn months_wrap_the_year() {
        assert_eq!(shift(2026, 12, 1), (2027, 1));
        assert_eq!(shift(2026, 1, -1), (2025, 12));
        assert_eq!(shift(2026, 6, -18), (2024, 12));
    }

    #[test]
    fn reads_dates() {
        assert_eq!(parse("2026-12-11\n"), Some((2026, 12, 11)));
        assert_eq!(parse("2026-02-30"), None);
        assert_eq!(parse("hoje"), None);
    }

    #[test]
    fn grid_places_days() {
        let grid = grid(2026, 12);

        assert_eq!(grid[0][2], Some(1)); // 1º de dezembro de 2026 é terça
        assert_eq!(grid[4][4], Some(31));
        assert_eq!(grid.iter().flatten().flatten().count(), 31);
    }
}
