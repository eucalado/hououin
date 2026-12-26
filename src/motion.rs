// movimento: uma curva de Bézier como a do CSS (cubic-bezier), no lugar do "Out" do amane.
// Sai rápido e pousa bem devagar, que é o que faz um menu parecer líquido e não mecânico.
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

// para tudo que anda pela tela
const SPATIAL: [f32; 4] = [0.2, 0.0, 0.0, 1.0];

// para cor e opacidade: começa já respondendo, para o hover não parecer atrasado
const EFFECTS: [f32; 4] = [0.34, 0.8, 0.34, 1.0];

/*
 * vai ao alvo num tempo fixo; um alvo novo parte de onde ele está agora, então trocar de ideia
 * no meio do caminho não dá solavanco
 */
#[derive(Debug, Clone)]
pub struct Glide {
    from: f32,
    target: f32,

    started: Instant,
    duration: Duration,

    handles: [f32; 4],
}

impl Glide {
    pub fn new(value: f32) -> Self {
        Self { from: value, target: value, started: Instant::now(), duration: Duration::from_millis(300), handles: SPATIAL }
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;

        self
    }

    // a curva das cores e da opacidade
    pub fn effects(mut self) -> Self {
        self.handles = EFFECTS;

        self
    }

    pub fn to(&mut self, target: f32) {
        if target == self.target {
            return;
        }

        self.from = self.current();
        self.target = target;
        self.started = Instant::now();
    }

    // lido na view: enquanto ainda anda, a janela continua pedindo quadros
    pub fn value(&self) -> f32 {
        if self.progress() < 1.0 {
            amane::request_frame();
        }

        self.current()
    }

    fn current(&self) -> f32 {
        self.from + (self.target - self.from) * ease(self.progress(), self.handles)
    }

    // 0 quando acabou de começar, 1 quando chegou
    fn progress(&self) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }

        (self.started.elapsed().as_secs_f32() / self.duration.as_secs_f32()).min(1.0)
    }
}

/*
 * a curva é desenhada por um parâmetro t, não pelo tempo: acha o t cujo x é o tempo passado
 * (x só cresce, então dividir o intervalo ao meio sempre chega lá) e o y desse t é o quanto já andou
 */
fn ease(progress: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if progress <= 0.0 || progress >= 1.0 {
        return progress.clamp(0.0, 1.0);
    }

    let (mut low, mut high) = (0.0, 1.0);

    for _ in 0..24 {
        let middle = (low + high) / 2.0;

        if bezier(middle, x1, x2) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }

    bezier((low + high) / 2.0, y1, y2)
}

// uma coordenada de uma Bézier cúbica de 0 a 1, com as duas alças em `first` e `second`
fn bezier(t: f32, first: f32, second: f32) -> f32 {
    let rest = 1.0 - t;

    3.0 * rest * rest * t * first + 3.0 * rest * t * t * second + t * t * t
}

thread_local! {
    // deslizes que a view lê por nome; fora dos serviços porque é a view que muda o alvo, e
    // escrever num serviço de dentro da view desenharia quadros para sempre
    static GLIDES: RefCell<HashMap<u64, Glide>> = RefCell::new(HashMap::new());
}

// 0 ou 1 conforme `on`, deslizando; começa onde estiver pedido da primeira vez, sem entrada
pub fn fade(key: u64, on: bool, milliseconds: u64, curve: Curve) -> f32 {
    GLIDES.with_borrow_mut(|glides| {
        let target = if on { 1.0 } else { 0.0 };

        let glide = glides.entry(key).or_insert_with(|| {
            let glide = Glide::new(target).duration(Duration::from_millis(milliseconds));

            if curve == Curve::Effects { glide.effects() } else { glide }
        });

        glide.to(target);

        glide.value()
    })
}

// anda até um valor qualquer (a posição de um destaque, por exemplo); a primeira leitura já nasce lá
pub fn follow(key: u64, target: f32, milliseconds: u64) -> f32 {
    GLIDES.with_borrow_mut(|glides| {
        let glide = glides.entry(key).or_insert_with(|| Glide::new(target).duration(Duration::from_millis(milliseconds)));

        glide.to(target);

        glide.value()
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    Spatial,
    Effects,
}

// esquece tudo (ao fechar um menu): o que reabrir não começa no meio de um destaque antigo
pub fn forget() {
    GLIDES.with_borrow_mut(HashMap::clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_starts_at_zero_ends_at_one_and_only_climbs() {
        let mut last = 0.0;

        for step in 0..=100 {
            let value = ease(step as f32 / 100.0, SPATIAL);

            assert!(value >= last - 1e-4);

            last = value;
        }

        assert!((ease(0.0, SPATIAL)).abs() < 1e-6 && (ease(1.0, SPATIAL) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_new_target_starts_from_where_it_is() {
        let mut glide = Glide::new(0.0).duration(Duration::from_secs(100));

        glide.to(1.0);

        // acabou de começar: ainda perto de 0, e mudar de alvo não pula
        let before = glide.current();

        glide.to(0.0);

        assert!((glide.current() - before).abs() < 0.01);
    }
}
