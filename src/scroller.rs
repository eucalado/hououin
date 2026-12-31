// o modo "rolagem" da pílula: em vez de estender ao passar o mouse, ela mostra um módulo por vez.
// Segurar e puxar para os lados desliza uma faixa com todos os módulos; a pílula acompanha o tamanho
// do módulo que aparece. Aqui ficam só as contas (posições na faixa e para onde assentar) e o estado
// do gesto; quem desenha é views/scroller.rs e quem reage ao mouse é state/scroll.rs.
use std::time::{Duration, Instant};

use amane::Service;

use crate::motion::Glide;
use crate::settings::Settings;

// a folga de cada lado do módulo dentro da pílula
pub const PAD: f32 = 24.0;

// a largura da data na pílula (o módulo da data é pequeno)
pub const DATE_CELL: f32 = 108.0;

// o intervalo mínimo entre dois passos da roda (uma roda livre manda muitos eventos por giro)
pub const WHEEL: Duration = Duration::from_millis(220);

// de onde o mouse tem de andar para contar como puxão e não como clique
pub const MOVED: f32 = 4.0;

// sem eventos por tanto tempo, o puxão é dado como solto (o amane não avisa quando o botão sobe fora de um clique)
pub const IDLE: Duration = Duration::from_millis(200);

// depois de um puxão, os botões dentro dos módulos ficam sem responder por este tempo
pub const GUARD: Duration = Duration::from_millis(900);

// a fração do caminho até o vizinho que já basta para ir para ele
const COMMIT: f32 = 0.3;

// a ordem na faixa, da esquerda para a direita
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module {
    Music,
    Date,
    Clock,
    Workspaces,
    // notificações, bandeja e sessão
    Group,
}

pub fn enabled() -> bool {
    Settings::read().text("pill_behavior") == "scroll"
}

// os segundos até voltar ao relógio
pub fn return_time() -> Duration {
    Duration::from_secs_f32(Settings::read().number("pill_scroll_return").clamp(1.0, 60.0))
}

pub struct Scroll {
    // a posição da faixa que está no centro da pílula
    pub x: Glide,
    pub started: bool,
    // o módulo em que ela assentou
    pub module: Module,
    // o gesto: onde o mouse e a faixa estavam no começo, e de que módulo saiu
    pub armed: bool,
    pub press: (f32, f32),
    pub origin: Module,
    // puxando agora (o mouse andou); `live` é a posição que o dedo dita
    pub dragging: bool,
    pub live: f32,
    pub last: Instant,
    pub guard_until: Instant,
    pub watching: bool,
    // o mouse está em cima da pílula: a contagem de volta espera
    pub over: bool,
    pub back_ticket: u64,
    // a roda do mouse anda um módulo por vez, com um respiro entre um passo e outro
    pub wheel: Instant,
}

impl Scroll {
    pub fn new() -> Self {
        let now = Instant::now();

        Self {
            x: Glide::new(0.0),
            started: false,
            module: Module::Clock,
            armed: false,
            press: (0.0, 0.0),
            origin: Module::Clock,
            dragging: false,
            live: 0.0,
            last: now,
            guard_until: now,
            watching: false,
            over: false,
            back_ticket: 0,
            wheel: now,
        }
    }

    // logo depois de um puxão: um botão que estava sob o mouse não deve disparar
    pub fn guarded(&self) -> bool {
        Instant::now() < self.guard_until
    }
}

// o centro de cada módulo na faixa, com os módulos colados um no outro
pub fn centers(widths: &[f32]) -> Vec<f32> {
    let mut edge = 0.0;

    widths
        .iter()
        .map(|width| {
            let center = edge + width / 2.0;
            edge += width;
            center
        })
        .collect()
}

// a largura da pílula com o centro dela em `x`: vai de um módulo ao outro em linha reta
pub fn width_at(widths: &[f32], x: f32) -> f32 {
    let centers = centers(widths);

    let (Some(first), Some(last)) = (centers.first(), centers.last()) else {
        return 0.0;
    };

    if x <= *first {
        return widths[0];
    }

    if x >= *last {
        return widths[widths.len() - 1];
    }

    let after = centers.iter().position(|center| *center >= x).unwrap_or(centers.len() - 1);
    let before = after.saturating_sub(1);

    let span = centers[after] - centers[before];

    if span <= 0.0 {
        return widths[after];
    }

    let t = (x - centers[before]) / span;

    widths[before] + (widths[after] - widths[before]) * t
}

// para onde assentar: o módulo mais perto de `x`; e o vizinho de onde saiu já basta com 30% do caminho
pub fn settle_at(widths: &[f32], origin: usize, x: f32) -> usize {
    let centers = centers(widths);

    let nearest = centers
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (*a - x).abs().total_cmp(&(*b - x).abs()))
        .map_or(0, |(index, _)| index);

    // puxou além do vizinho: vale onde parou
    if nearest != origin {
        return nearest;
    }

    let Some(&from) = centers.get(origin) else {
        return nearest;
    };

    let neighbor = if x > from { origin + 1 } else { origin.wrapping_sub(1) };

    let Some(&to) = centers.get(neighbor) else {
        return origin;
    };

    if (x - from).abs() >= (to - from).abs() * COMMIT { neighbor } else { origin }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTHS: [f32; 3] = [100.0, 200.0, 100.0];

    #[test]
    fn centers_follow_the_widths() {
        assert_eq!(centers(&WIDTHS), vec![50.0, 200.0, 350.0]);
    }

    #[test]
    fn the_pill_goes_straight_from_one_width_to_the_next() {
        assert_eq!(width_at(&WIDTHS, 50.0), 100.0);
        assert_eq!(width_at(&WIDTHS, 200.0), 200.0);
        assert_eq!(width_at(&WIDTHS, 125.0), 150.0);
        // além das pontas fica no tamanho da ponta
        assert_eq!(width_at(&WIDTHS, -40.0), 100.0);
        assert_eq!(width_at(&WIDTHS, 900.0), 100.0);
        assert_eq!(width_at(&[], 10.0), 0.0);
    }

    #[test]
    fn a_short_pull_comes_back_and_a_long_one_moves_on() {
        // do módulo do meio (centro 200) para o da direita (centro 350): 30% de 150 são 45
        assert_eq!(settle_at(&WIDTHS, 1, 230.0), 1);
        assert_eq!(settle_at(&WIDTHS, 1, 250.0), 2);
        assert_eq!(settle_at(&WIDTHS, 1, 150.0), 0);
        assert_eq!(settle_at(&WIDTHS, 1, 190.0), 1);
        // nas pontas não há vizinho
        assert_eq!(settle_at(&WIDTHS, 0, 0.0), 0);
        assert_eq!(settle_at(&WIDTHS, 2, 400.0), 2);
        // um puxão longo passa por vários módulos
        assert_eq!(settle_at(&[100.0, 100.0, 100.0, 100.0], 3, 60.0), 0);
    }
}
