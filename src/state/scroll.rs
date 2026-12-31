// a pílula no modo de rolagem: o gesto de puxar e a volta ao relógio
use std::time::Instant;

use super::*;
use crate::scroller::{self, Module};

impl Shell {
    // os módulos à vista e a largura da pílula em cada um, da esquerda para a direita (o relógio sempre está)
    pub fn scroll_cells(&self) -> Vec<(Module, f32)> {
        let settings = Settings::read();

        let mut cells = Vec::new();

        if settings.flag("pill_music") {
            cells.push((Module::Music, crate::layout::MUSIC + scroller::PAD));
        }

        if settings.flag("pill_date") {
            cells.push((Module::Date, scroller::DATE_CELL));
        }

        cells.push((Module::Clock, if self.unread > 0 { metrics::REST_UNREAD_WIDTH } else { metrics::REST_WIDTH }));

        // o volume anda junto com os workspaces
        let workspaces = settings.flag("pill_workspaces");
        let volume = settings.flag("pill_volume");

        if workspaces || volume {
            let inner = if workspaces { self.workspaces_width } else { 0.0 }
                + if workspaces && volume { crate::layout::SPREAD } else { 0.0 }
                + if volume { crate::layout::VOLUME } else { 0.0 };

            cells.push((Module::Workspaces, inner + scroller::PAD));
        }

        let toggle = self.tray_width > 0.0 && settings.flag("pill_tray");
        let group = crate::layout::BUTTON * 2.0 + crate::layout::gap() + if toggle { crate::layout::gap() + crate::layout::BUTTON } else { 0.0 };

        cells.push((Module::Group, group + scroller::PAD));

        cells
    }

    fn scroll_widths(&self) -> Vec<f32> {
        self.scroll_cells().into_iter().map(|(_, width)| width).collect()
    }

    fn scroll_index(&self, module: Module) -> usize {
        self.scroll_cells().iter().position(|(m, _)| *m == module).unwrap_or_else(|| self.scroll_cells().iter().position(|(m, _)| *m == Module::Clock).unwrap_or(0))
    }

    // onde a faixa fica em repouso: o centro do módulo em que assentou
    fn scroll_rest_x(&self) -> f32 {
        let centers = scroller::centers(&self.scroll_widths());

        centers.get(self.scroll_index(self.scroll.module)).copied().unwrap_or(0.0)
    }

    // a posição que a faixa quer: a do dedo enquanto puxa, senão a de repouso
    fn scroll_x_target(&self) -> f32 {
        if self.scroll.dragging { self.scroll.live } else { self.scroll_rest_x() }
    }

    // a largura que a pílula quer no modo de rolagem
    pub(super) fn scroll_width(&self) -> f32 {
        scroller::width_at(&self.scroll_widths(), self.scroll_x_target())
    }

    // chamado pelo `sync`: a faixa vai ao destino
    pub(super) fn sync_scroll(&mut self) {
        if !scroller::enabled() {
            return;
        }

        let target = self.scroll_x_target();

        if !self.scroll.started {
            self.scroll.started = true;
            self.scroll.x = Glide::new(target).duration(motion(RESIZE));
            return;
        }

        self.scroll.x.to(target);
    }
}

// põe tudo já no ponto, sem animar: o puxão manda
fn jump(shell: &mut Shell, x: f32) {
    let width = scroller::width_at(&shell.scroll_widths(), x);

    shell.scroll.x = Glide::new(x).duration(motion(RESIZE));
    shell.width = Glide::new(width).duration(motion(RESIZE));
    shell.lead.0 = lead(width);
    shell.trail.0 = trail(width);
}

// o mouse segurado andou: `px` é onde ele está na faixa de gesto (que não muda de tamanho)
pub fn scroll_drag(px: f32) {
    let mut shell = Shell::write();

    if !scroller::enabled() || shell.mode != Mode::Rest {
        return;
    }

    let now = Instant::now();
    let widths = shell.scroll_widths();
    let centers = scroller::centers(&widths);

    let (Some(&first), Some(&last)) = (centers.first(), centers.last()) else {
        return;
    };

    // um gesto novo: começa de onde a faixa está agora (um gesto parado há muito tempo recomeça daí, sem pulo)
    if !shell.scroll.armed || now.duration_since(shell.scroll.last) > scroller::IDLE {
        let from = if shell.scroll.dragging { shell.scroll.live } else { shell.scroll.x.value() };

        shell.scroll.armed = true;
        shell.scroll.press = (from, px);
        shell.scroll.origin = shell.scroll.module;
    }

    shell.scroll.last = now;

    let (from, start) = shell.scroll.press;
    let x = (from - (px - start)).clamp(first, last);

    if !shell.scroll.dragging && (px - start).abs() < scroller::MOVED {
        return;
    }

    shell.scroll.dragging = true;
    shell.scroll.live = x;
    shell.scroll.guard_until = now + scroller::GUARD;
    // puxando, a contagem de volta recomeça só depois de soltar
    shell.scroll.back_ticket += 1;

    jump(&mut shell, x);
    shell.sync();

    if !shell.scroll.watching {
        shell.scroll.watching = true;
        watch();
    }
}

// vigia o puxão: sem movimento por um instante, ele é dado como solto
fn watch() {
    thread::spawn(|| {
        loop {
            thread::sleep(Duration::from_millis(30));

            let mut shell = Shell::write();

            if !shell.scroll.dragging {
                shell.scroll.watching = false;
                return;
            }

            if shell.scroll.last.elapsed() >= scroller::IDLE {
                shell.scroll.watching = false;
                settle(&mut shell);
                return;
            }
        }
    });
}

// o puxão acabou: vai para o módulo mais perto (ou o vizinho, se já foi longe o bastante)
fn settle(shell: &mut Shell) {
    shell.scroll.armed = false;

    if !shell.scroll.dragging {
        return;
    }

    let widths = shell.scroll_widths();
    let cells = shell.scroll_cells();

    let origin = shell.scroll_index(shell.scroll.origin);
    let target = scroller::settle_at(&widths, origin, shell.scroll.live);

    if let Some((module, _)) = cells.get(target) {
        shell.scroll.module = *module;
    }

    shell.scroll.dragging = false;

    // a bandeja só fica com os botões à vista
    if shell.scroll.module != Module::Group {
        shell.tray_open = false;
    }

    shell.sync();

    return_later(shell);
}

// soltar o botão sobre a faixa de gesto: um puxão termina; sem puxão, é um clique no módulo
pub fn scroll_click() {
    let module = {
        let mut shell = Shell::write();

        if !scroller::enabled() || shell.mode != Mode::Rest {
            return;
        }

        if shell.scroll.dragging {
            settle(&mut shell);
            return;
        }

        shell.scroll.armed = false;

        // um puxão que já foi dado como solto pelo vigia: o clique que sobra não conta
        if shell.scroll.guarded() {
            return;
        }

        shell.scroll.module
    };

    match module {
        Module::Clock => open(Tab::Overview),
        Module::Date => open(Tab::Calendar),
        _ => {}
    }
}

// a roda do mouse: para frente (para baixo) vai ao módulo da direita, para trás ao da esquerda
pub fn scroll_wheel(forward: bool) {
    let mut shell = Shell::write();

    if !scroller::enabled() || shell.mode != Mode::Rest || shell.scroll.dragging {
        return;
    }

    if shell.scroll.wheel.elapsed() < scroller::WHEEL {
        return;
    }

    let cells = shell.scroll_cells();
    let index = shell.scroll_index(shell.scroll.module);

    let next = if forward { (index + 1).min(cells.len() - 1) } else { index.saturating_sub(1) };

    if next == index {
        return;
    }

    shell.scroll.wheel = Instant::now();
    shell.scroll.module = cells[next].0;

    if shell.scroll.module != Module::Group {
        shell.tray_open = false;
    }

    shell.sync();

    return_later(&mut shell);
}

// os botões dentro dos módulos perguntam: acabou de haver um puxão? Então o clique não é deles
pub fn still() -> bool {
    if !scroller::enabled() {
        return true;
    }

    let mut shell = Shell::write();

    // soltar sobre o botão em que o puxão começou: é o fim do puxão, assenta na hora (sem esperar o vigia)
    if shell.scroll.dragging {
        settle(&mut shell);
        return false;
    }

    !shell.scroll.guarded()
}

// o mouse entra ou sai da pílula: em cima dela, a contagem de volta espera
pub fn scroll_hover(inside: bool) {
    let mut shell = Shell::write();

    shell.scroll.over = inside;
    shell.scroll.back_ticket += 1;

    if !inside {
        return_later(&mut shell);
    }
}

// depois da contagem, volta ao relógio
fn return_later(shell: &mut Shell) {
    if shell.scroll.module == Module::Clock {
        return;
    }

    shell.scroll.back_ticket += 1;

    let ticket = shell.scroll.back_ticket;
    let time = scroller::return_time();

    thread::spawn(move || {
        thread::sleep(time);

        let mut shell = Shell::write();

        if shell.scroll.back_ticket != ticket || shell.scroll.over || shell.scroll.dragging {
            return;
        }

        shell.scroll.module = Module::Clock;
        shell.tray_open = false;
        shell.sync();
    });
}
