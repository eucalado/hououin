// a geometria da pílula estendida: o relógio fica sempre no centro.
// A esquerda (música e data) e a direita (workspaces, volume, bandeja e sessão) ganham
// a mesma largura, a maior das duas, e o que sobra vira espaço dentro de cada lado.

pub const PADDING: f32 = 8.0;
pub const MUSIC: f32 = 190.0;
pub const DATE: f32 = 84.0;
pub const CLOCK: f32 = 44.0;
pub const VOLUME: f32 = 64.0;
pub const BUTTON: f32 = 24.0;

// entre a data e o relógio
const DATE_GAP: f32 = 12.0;
// a distância igual entre relógio, workspaces e volume
pub const SPREAD: f32 = 16.0;
// entre os botões do fim e entre as partes
const GAP: f32 = 8.0;
const MIN_GAP: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peek {
    // largura de cada lado do relógio
    pub zone: f32,
    // espaço entre a música e a data
    pub left_space: f32,
    // espaço entre o volume e os botões do fim
    pub right_space: f32,
    pub width: f32,
}

// o que a espiada mostra, conforme os ajustes
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Show {
    pub music: bool,
    pub date: bool,
    pub workspaces: bool,
    pub volume: bool,
    // a largura do relógio: cresce com segundos e AM/PM
    pub clock: f32,
}

#[cfg(test)]
impl Show {
    pub const ALL: Self = Self {
        music: true,
        date: true,
        workspaces: true,
        volume: true,
        clock: CLOCK,
    };
}

// a largura do texto do relógio para o formato escolhido
pub fn clock_width(twenty_four: bool, seconds: bool) -> f32 {
    CLOCK + if seconds { 20.0 } else { 0.0 } + if twenty_four { 0.0 } else { 26.0 }
}

/*
 * `workspaces`: largura dos workspaces.
 * `toggle`: há ícones na bandeja, então o botão de abrir aparece (sempre no mesmo lugar;
 * os ícones ficam numa bandeja pequena abaixo da pílula).
 * `show`: o que os ajustes deixam aparecer.
 */
pub fn peek(workspaces: f32, toggle: bool, show: Show) -> Peek {
    let music = if show.music { MUSIC } else { 0.0 };
    let date = if show.date { DATE } else { 0.0 };
    let between = if show.music && show.date { MIN_GAP } else { 0.0 };

    let left = music + between + date + DATE_GAP;

    // o sino e o botão de sessão ficam sempre; o botão da bandeja vem entre os dois
    let group = BUTTON + GAP + BUTTON + if toggle { GAP + BUTTON } else { 0.0 };

    let spaces = if show.workspaces { SPREAD + workspaces + SPREAD } else { SPREAD };
    let volume = if show.volume { VOLUME } else { 0.0 };

    let right = spaces + volume + MIN_GAP + group;

    let zone = left.max(right);

    Peek {
        zone,
        left_space: zone - music - date - DATE_GAP,
        right_space: zone - spaces - volume - group,
        width: PADDING * 2.0 + zone * 2.0 + show.clock,
    }
}

// espaço entre os botões do fim
pub const fn gap() -> f32 {
    GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_are_equal() {
        for (workspaces, toggle) in [(40.0, false), (140.0, true), (140.0, false)] {
            let layout = peek(workspaces, toggle, Show::ALL);

            assert!(layout.left_space >= MIN_GAP - 0.01);
            assert!(layout.right_space >= MIN_GAP - 0.01);
            assert!((layout.width - (PADDING * 2.0 + layout.zone * 2.0 + Show::ALL.clock)).abs() < 0.01);
        }
    }
}

#[cfg(test)]
mod show_tests {
    use super::*;

    #[test]
    fn hiding_things_shrinks_the_pill() {
        let all = peek(80.0, false, Show::ALL);
        let bare = peek(80.0, false, Show { music: false, date: false, workspaces: false, volume: false, ..Show::ALL });

        assert!(bare.width < all.width);
        assert!(bare.left_space >= 0.0 && bare.right_space >= MIN_GAP - 0.01);
    }

    #[test]
    fn seconds_widen_the_clock() {
        assert!(clock_width(true, true) > clock_width(true, false));
        assert!(clock_width(false, false) > clock_width(true, false));
    }
}
