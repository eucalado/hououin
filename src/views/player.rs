// aba de música: capa grande à esquerda; faixa, progresso, controles e cava à direita
use crate::hover::Press;
use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use amane::{Center, Column, End, Image, Media, Point, Pointer, Rectangle, Row, Service, Size, Start, Widget, children};

use super::label;
use super::music::{Button, icon};
use crate::art;
use crate::lyrics::Found;
use crate::cava::{BARS, Spectrum};
use crate::seek;
use crate::motion::Glide;
use crate::settings::Settings;
use crate::theme;

// a capa tem a altura da coluna da direita, para terminar junto com o cava
const COVER: f32 = 180.0;
const HEIGHT: f32 = 224.0;
const CAVA: f32 = 38.0;
// largura da coluna da direita: o que sobra dos 424, menos o vão
const INFO: f32 = 232.0;

pub fn view() -> Rectangle {
    let body = Rectangle::new().width(424.0).height(HEIGHT);
    let media = Media::read();

    let Some(player) = media.active() else {
        return body
            .radius(theme::card_radius())
            .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
            .align_child(Center, Center)
            .child(label("Nada tocando", 13.0).color(theme::muted()));
    };

    let cover = Rectangle::new().width(COVER).height(COVER).radius(theme::card_radius());

    let cover = match art::find(player.art_url()) {
        Some(path) => cover.fill(Image::cover(path).thumbnail(376, 376)).clip(),
        None => cover
            .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
            .align_child(Center, Center)
            .child(label("♪", 48.0).color(theme::accent())),
    };

    let title = if player.title().is_empty() {
        player.identity()
    } else {
        player.title()
    };

    let artist = if player.artist().is_empty() {
        player.identity()
    } else {
        player.artist()
    };

    let controls = Row::new(children![
        control(Button::Previous, false).press_over(theme::hover(), |_| Media::previous()),
        control(
            if player.playing() {
                Button::Pause
            } else {
                Button::Play
            },
            true
        )
        .press_over(theme::accent(), |_| Media::play_pause()),
        control(Button::Next, false).press_over(theme::hover(), |_| Media::next()),
    ])
    .gap(10.0)
    .align(Center);

    let controls = Rectangle::new().width(INFO).height(36.0).child(amane::Stack::new(vec![
        Box::new(Rectangle::new().width(INFO).height(36.0).align_child(Center, Center).child(controls)),
        Box::new(lyric_toggle(26.0).translate(INFO - 26.0, 5.0)),
    ]));

    // centralizada na altura da capa
    let info = Column::new(children![
        line(title, 14.0, theme::text()),
        space(2.0),
        line(artist, 11.0, theme::muted()),
        space(8.0),
        progress(player.name(), player.position(), player.length()),
        space(8.0),
        controls,
    ]);

    let info = Rectangle::new()
        .width(INFO)
        .height(COVER)
        .align_child(Center, Center)
        .child(info);

    // o cava ocupa a largura toda, embaixo da capa e das informações
    body.align_child(Center, Start).child(
        Column::new(children![
            Row::new(children![cover, info]).gap(12.0).align(Start),
            space_wide(HEIGHT - COVER - CAVA),
            lyric_strip(player).unwrap_or_else(spectrum),
        ]),
    )
}

fn space_wide(height: f32) -> Rectangle {
    Rectangle::new().width(424.0).height(height)
}

fn space(height: f32) -> Rectangle {
    Rectangle::new().width(INFO).height(height)
}

// centralizado quando cabe; com reticências quando não cabe
fn line(text: &str, size: f32, color: amane::Color) -> Rectangle {
    let content = label(text, size).color(color);
    let fits = matches!(content.width(), Size::Fixed(width) if width <= INFO);

    let content = if fits { content } else { content.elide() };

    Rectangle::new()
        .width(INFO)
        .height(size + 6.0)
        .align_child(Center, Center)
        .child(content)
}

// clicar ou arrastar na barra pula para aquele ponto
fn progress(player: &str, position: Duration, length: Duration) -> Rectangle {
    seek_bar(player, position, length, INFO)
}

// a barra de progresso de uma largura qualquer
pub(super) fn seek_bar(player: &str, position: Duration, length: Duration, width: f32) -> Rectangle {
    seek_bar_colored(player, position, length, width, theme::hover(), theme::accent())
}

// a mesma barra, com as cores do trilho e do preenchimento à escolha
pub(super) fn seek_bar_colored(player: &str, position: Duration, length: Duration, width: f32, track: amane::Color, fill: amane::Color) -> Rectangle {
    let area = Rectangle::new()
        .width(width)
        .height(14.0)
        .align_child(Start, Center);

    // transmissões ao vivo não têm duração
    if length.is_zero() {
        return area;
    }

    let level = (position.as_secs_f32() / length.as_secs_f32()).clamp(0.0, 1.0);
    let player = player.to_string();

    area.cursor(Pointer)
        .on_drag(move |point: Point| {
            let target = length.mul_f32((point.x / width).clamp(0.0, 1.0));

            seek::to(&player, position, target);
        })
        .child(
            Rectangle::new()
                .width(width)
                .height(5.0)
                .radius(2.5)
                .fill(track)
                .child(
                    Rectangle::new()
                        .width((width * level).max(5.0))
                        .height(5.0)
                        .radius(2.5)
                        .fill(fill),
                ),
        )
}

pub(super) fn control(kind: Button, main: bool) -> Rectangle {
    let (size, fill, color) = if main {
        (36.0, theme::accent(), theme::surface())
    } else {
        (30.0, theme::hover(), theme::text())
    };

    Rectangle::new()
        .width(size)
        .height(size)
        .radius(size / 2.0)
        .fill(fill)
        .cursor(Pointer)
        .align_child(Center, Center)
        .child(icon(kind, color))
}

// uma fileira de pontos que sobem com o som
fn spectrum() -> Rectangle {
    let spectrum = Spectrum::read();

    let card = Rectangle::new()
        .width(424.0)
        .height(CAVA)
        .radius(CAVA / 2.0)
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .align_child(Center, Center);

    if spectrum.missing {
        return card.child(label("Instale o cava", 11.0).color(theme::muted()));
    }

    match spectrum_bars() {
        Some(bars) => card.child(bars),
        None => card.child(label("Instale o cava", 11.0).color(theme::muted())),
    }
}

// só as barras pequenas do menu compacto; `None` sem o cava
fn spectrum_bars() -> Option<Rectangle> {
    let spectrum = Spectrum::read();

    if spectrum.missing {
        return None;
    }

    let bars = (0..BARS)
        .map(|index| {
            let level = f32::from(spectrum.bars.get(index).copied().unwrap_or(0).min(100));

            let bar = Rectangle::new()
                .width(7.0)
                .height((level / 100.0 * 26.0).max(7.0))
                .radius(3.5)
                .fill(theme::accent());

            Box::new(bar) as Box<dyn Widget>
        })
        .collect();

    Some(Rectangle::new().width(396.0).height(28.0).align_child(Center, End).child(Row::new(bars).gap(4.0).align(End)))
}

// ---------- aparência completa ----------

const C_WIDTH: f32 = 424.0;
const C_HEIGHT: f32 = super::panel::COMPLETE_BODY_HEIGHT;
const C_COVER: f32 = 137.0;
const C_MARGIN: f32 = 19.0;
// a coluna da direita: começa depois da capa e vai até a margem de lá
const C_LEFT: f32 = 176.0;
const C_INFO: f32 = 227.0;
// o espectro: da margem da capa ao fim da barra, apoiado perto do pé do cartão
const C_SPECTRUM: f32 = 383.0;
const C_BAR: f32 = 6.0;
const C_BARS_HEIGHT: f32 = 77.0;
const C_FLOOR: f32 = 267.0;

// um cartão só: capa, título, barra com os tempos, três botões e o espectro embaixo
pub fn complete() -> Rectangle {
    let card = Rectangle::new()
        .width(C_WIDTH)
        .height(C_HEIGHT)
        .radius(theme::card_radius())
        .fill(theme::chip_shell(theme::surface()))
        .border(theme::outline_width(), theme::outline());

    let media = Media::read();

    let Some(player) = media.active() else {
        return card.align_child(Center, Center).child(label("Nada tocando", 13.0).color(theme::muted()));
    };

    let cover = Rectangle::new().width(C_COVER).height(C_COVER).radius(theme::card_radius());

    let cover = match art::find(player.art_url()) {
        Some(path) => cover.fill(Image::cover(path).thumbnail(274, 274)).clip(),
        None => cover
            .fill(theme::hover())
            .align_child(Center, Center)
            .child(crate::glyph::fa(crate::fa::MUSIC, 44.0, 44.0, theme::surface())),
    };

    let title = if player.title().is_empty() { player.identity() } else { player.title() };
    let artist = if player.artist().is_empty() { player.identity() } else { player.artist() };

    let (position, length) = (player.position(), player.length());

    // transmissões ao vivo não têm duração: ficam sem os tempos
    let (elapsed, total) = if length.is_zero() { (String::new(), String::new()) } else { (time(position), time(length)) };

    let times = Row::new(children![
        Rectangle::new().width(C_INFO / 2.0).height(13.0).align_child(Start, Center).child(label(&elapsed, 10.0).color(theme::muted())),
        Rectangle::new().width(C_INFO / 2.0).height(13.0).align_child(amane::End, Center).child(label(&total, 10.0).color(theme::muted())),
    ]);

    let buttons = Row::new(children![
        round_button(Button::Previous, 31.0, false).press_over(theme::hover(), |_| Media::previous()),
        round_button(if player.playing() { Button::Pause } else { Button::Play }, 40.0, true)
            .press_over(theme::accent(), |_| Media::play_pause()),
        round_button(Button::Next, 31.0, false).press_over(theme::hover(), |_| Media::next()),
    ])
    .gap(11.0)
    .align(Center);

    let layers: Vec<Box<dyn Widget>> = vec![
        Box::new(cover.translate(C_MARGIN, C_MARGIN)),
        Box::new(track_line(title, 13.0, theme::text()).translate(C_LEFT, 40.0)),
        Box::new(track_line(artist, 11.0, theme::muted()).translate(C_LEFT, 62.0)),
        Box::new(seek_bar(player.name(), position, length, C_INFO).translate(C_LEFT, 90.0)),
        Box::new(Rectangle::new().width(C_INFO).height(12.0).child(times).translate(C_LEFT, 105.0)),
        Box::new(Rectangle::new().width(C_INFO).height(40.0).align_child(Center, Center).child(buttons).translate(C_LEFT, 124.0)),
        Box::new(lyric_toggle(26.0).translate(C_LEFT + C_INFO - 26.0, 131.0)),
        Box::new(lyric_area(player).unwrap_or_else(bars).translate(C_MARGIN, C_FLOOR - C_BARS_HEIGHT)),
    ];

    card.child(amane::Stack::new(layers))
}

fn time(duration: Duration) -> String {
    let seconds = duration.as_secs();

    if seconds < 3600 {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    } else {
        format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
    }
}

// título e artista vêm do player: não passam pela tradução
fn track_line(content: &str, size: f32, color: amane::Color) -> Rectangle {
    let text = crate::typography::styled(content, size).color(color);
    let fits = matches!(text.width(), Size::Fixed(width) if width <= C_INFO);

    Rectangle::new()
        .width(C_INFO)
        .height(size + 6.0)
        .align_child(Start, Center)
        .child(if fits { text } else { text.elide() })
}

fn round_button(kind: Button, size: f32, main: bool) -> Rectangle {
    let (fill, color) = if main { (theme::accent(), theme::surface()) } else { (theme::hover(), theme::text()) };

    Rectangle::new()
        .width(size)
        .height(size)
        .radius(size / 2.0)
        .fill(fill)
        .cursor(Pointer)
        .align_child(Center, Center)
        .child(icon(kind, color))
}

// ---------- a letra ----------

// liga e desliga a letra direto no player (é a mesma chave da tela de ajustes)
fn lyric_toggle(size: f32) -> Rectangle {
    let on = Settings::read().flag("lyrics");
    let (fill, color) = if on { (theme::accent(), theme::surface()) } else { (theme::hover(), theme::muted()) };

    Rectangle::new()
        .width(size)
        .height(size)
        .radius(size / 2.0)
        .fill(fill)
        .cursor(Pointer)
        .align_child(Center, Center)
        .child(crate::glyph::fa(crate::fa::CLOSED_CAPTIONING, size * 0.5, size * 0.5, color))
        .on_click(move |_| crate::settings::set("lyrics", !on))
}

// a rolagem: quando a linha atual muda, as linhas sobem um passo em vez de trocar de repente.
// A view só lê; o estado fica aqui (a view não pode escrever em um Service)
struct Scroll {
    key: u64,
    index: i64,
    glide: Glide,
}

thread_local! {
    static SCROLL: RefCell<Option<Scroll>> = const { RefCell::new(None) };
}

const SCROLL_TIME: Duration = Duration::from_millis(300);

// o player só informa a posição uma vez por segundo; entre uma leitura e outra, o relógio daqui
// continua contando, senão a linha trocaria até um segundo atrasada
struct Anchor {
    key: u64,
    position: Duration,
    seen: Instant,
}

thread_local! {
    static ANCHOR: RefCell<Option<Anchor>> = const { RefCell::new(None) };
}

fn estimated(key: u64, player: &amane::MediaPlayer) -> Duration {
    let position = player.position();

    ANCHOR.with(|cell| {
        let mut cell = cell.borrow_mut();

        let fresh = match cell.as_ref() {
            Some(anchor) => anchor.key != key || anchor.position != position,
            None => true,
        };

        if fresh {
            *cell = Some(Anchor { key, position, seen: Instant::now() });
        }

        match cell.as_ref() {
            Some(anchor) if player.playing() => position + anchor.seen.elapsed().min(Duration::from_millis(1100)),
            _ => position,
        }
    })
}

// quanto falta rolar: 1 logo após a troca de linha, 0 quando assentou
fn scrolled(key: u64, index: i64) -> f32 {
    let time = SCROLL_TIME.mul_f32(Settings::read().motion());

    SCROLL.with(|cell| {
        let mut cell = cell.borrow_mut();

        match cell.as_mut() {
            Some(scroll) if scroll.key == key => {
                if scroll.index != index {
                    // só um passo para a frente rola; um pulo (o usuário mudou o tempo) assenta direto
                    scroll.glide = Glide::new(if index == scroll.index + 1 { 1.0 } else { 0.0 }).duration(time);
                    scroll.glide.to(0.0);
                    scroll.index = index;
                }

                scroll.glide.value()
            }

            _ => {
                *cell = Some(Scroll { key, index, glide: Glide::new(0.0).duration(time) });

                0.0
            }
        }
    })
}

// uma linha da letra, centrada e cortada com reticências quando não cabe
fn sung(text: &str, size: f32, width: f32, height: f32) -> Rectangle {
    let row = Rectangle::new().width(width).height(height).align_child(Center, Center);

    if text.is_empty() {
        return row;
    }

    // a letra vem da internet: sem tradução
    let content = crate::typography::styled(text, size).color(theme::text());
    let fits = matches!(content.width(), Size::Fixed(shown) if shown <= width);

    row.child(if fits { content } else { content.elide() })
}

fn measured(text: &str, size: f32) -> f32 {
    match crate::typography::styled(text, size).width() {
        Size::Fixed(shown) => shown,
        _ => f32::MAX,
    }
}

thread_local! {
    static WRAPPED: RefCell<std::collections::HashMap<(String, u32, u32), Vec<String>>> = RefCell::new(std::collections::HashMap::new());
}

// um verso que não cabe numa linha vira duas, cortado onde as duas metades ficam mais parecidas
// (o que ainda passar da largura é cortado com reticências). Medir o texto custa, então o resultado fica guardado
fn wrapped(text: &str, size: f32, width: f32) -> Vec<String> {
    let key = (text.to_string(), size.to_bits(), width.to_bits());

    if let Some(found) = WRAPPED.with(|cache| cache.borrow().get(&key).cloned()) {
        return found;
    }

    let lines = if text.is_empty() || measured(text, size) <= width {
        vec![text.to_string()]
    } else {
        // onde cortar: depois de um espaço; sem espaços (japonês, por exemplo), entre quaisquer letras
        let spaces: Vec<usize> = text.char_indices().filter(|(_, c)| c.is_whitespace()).map(|(at, c)| at + c.len_utf8()).filter(|at| *at < text.len()).collect();
        let cuts: Vec<usize> = if spaces.is_empty() { text.char_indices().map(|(at, _)| at).filter(|at| *at > 0).collect() } else { spaces };

        cuts.into_iter()
            .map(|at| (text[..at].trim_end().to_string(), text[at..].trim_start().to_string()))
            .filter(|(first, second)| !first.is_empty() && !second.is_empty())
            .min_by(|a, b| {
                let worst = |pair: &(String, String)| measured(&pair.0, size).max(measured(&pair.1, size));

                worst(a).total_cmp(&worst(b))
            })
            .map_or_else(|| vec![text.to_string()], |(first, second)| vec![first, second])
    };

    WRAPPED.with(|cache| {
        let mut cache = cache.borrow_mut();

        if cache.len() > 96 {
            cache.clear();
        }

        cache.insert(key, lines.clone());
    });

    lines
}

// a letra numa janela de `slots` linhas (`before` delas acima da atual), com a rolagem entre as trocas.
// Cada linha tem a mesma fonte; a atual se destaca pela opacidade. Um verso comprido ocupa duas linhas
// (`line` é a altura de cada uma), e as de cima e de baixo se afastam para dar lugar. `None` quando não
// há letra para mostrar (a tela volta ao espectro)
#[allow(clippy::too_many_arguments)]
fn lyric_scroll(player: &amane::MediaPlayer, before: i64, slots: i64, size: f32, row: f32, line: f32, width: f32, height: f32) -> Option<Rectangle> {
    let title = player.title();
    let artist = player.artist();

    let found = crate::lyrics::find(title, artist, player.length());

    let window = Rectangle::new().width(width).height(height).clip();

    let lines = match found {
        Found::Nothing => return None,

        Found::Instrumental => {
            let text = crate::lang::tr("♪ Instrumental");

            return Some(window.align_child(Center, Center).child(sung(&text, size, width, row)));
        }

        Found::Lines(lines) => lines,
    };

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (title, artist, player.length()).hash(&mut hasher);
    let key = hasher.finish();

    // a rolagem começa antes do tempo anotado, para a linha estar chegando ao lugar quando ela é cantada
    // (sem movimento, não há antecipação: troca exatamente no tempo)
    let now = estimated(key, player) + SCROLL_TIME.mul_f32(Settings::read().motion()) / 2;
    let current = crate::lyrics::current(&lines, now).map_or(-1, |index| index as i64);

    // perto da próxima troca, a janela passa a pedir quadros para ela não esperar a próxima leitura
    if player.playing() && usize::try_from(current + 1).ok().and_then(|index| lines.get(index)).is_some_and(|next| next.at.saturating_sub(now) < Duration::from_millis(1300)) {
        amane::request_frame();
    }

    let left = scrolled(key, current);

    // uma linha escondida acima (a que acabou de sair) e uma abaixo (a que vai entrar)
    let first = -before - 1;
    let last = slots - before;

    let verses: Vec<Vec<String>> = (first..=last)
        .map(|offset| {
            let text = usize::try_from(current + offset).ok().and_then(|index| lines.get(index)).map_or("", |line| line.text.as_str());

            wrapped(text, size, width)
        })
        .collect();

    let heights: Vec<f32> = verses.iter().map(|verse| if verse.len() > 1 { line * 2.0 } else { row }).collect();

    // a linha atual fica sempre no mesmo lugar; as outras se empilham a partir dela
    let anchor = (-first) as usize;
    let mut tops = vec![0.0_f32; verses.len()];

    tops[anchor] = (height - slots as f32 * row) / 2.0 + before as f32 * row;

    for index in anchor + 1..verses.len() {
        tops[index] = tops[index - 1] + heights[index - 1];
    }

    for index in (0..anchor).rev() {
        tops[index] = tops[index + 1] - heights[index];
    }

    // recém-trocada, tudo está abaixo do repouso pela altura da linha que acabou de sair
    let shift = left * heights[anchor - 1];

    let layers: Vec<Box<dyn Widget>> = verses
        .iter()
        .enumerate()
        .map(|(index, verse)| {
            let offset = first + index as i64;
            let top = tops[index] + shift;

            let base = match offset {
                0 => 1.0 - 0.55 * left,
                -1 => 0.45 + 0.55 * left,
                _ if offset < -1 => 0.45 * left,
                _ => 0.45,
            };

            // quem está saindo ou entrando pela borda da janela some aos poucos, em vez de aparecer cortado ao meio
            let visible = ((height - top) / heights[index]).clamp(0.0, 1.0).min(((top + heights[index]) / heights[index]).clamp(0.0, 1.0));

            let each = if verse.len() > 1 { line } else { row };
            let rows = verse.iter().map(|text| Box::new(sung(text, size, width, each)) as Box<dyn Widget>).collect();

            Box::new(Rectangle::new().width(width).height(heights[index]).opacity(base * visible).translate(0.0, top).child(Column::new(rows))) as Box<dyn Widget>
        })
        .collect();

    Some(window.child(Rectangle::new().width(width).height(height).child(amane::Stack::new(layers))))
}

// as barras do cava como camada de fundo: baixas, para a letra continuar legível por cima
const BACKDROP: f32 = 0.3;

// no menu compacto, no lugar do espectro: a linha atual e a próxima
fn lyric_strip(player: &amane::MediaPlayer) -> Option<Rectangle> {
    let text = lyric_scroll(player, 0, 2, LYRIC_COMPACT, 18.0, 18.0, 424.0 - 32.0, 36.0)?;

    let card = Rectangle::new()
        .width(424.0)
        .height(CAVA)
        .radius(CAVA / 2.0)
        .fill(theme::chip_shell(theme::surface()))
        .border(theme::outline_width(), theme::outline())
        .align_child(Center, Center);

    let mut layers: Vec<Box<dyn Widget>> = Vec::new();

    if let Some(backdrop) = spectrum_bars() {
        layers.push(Box::new(backdrop.opacity(BACKDROP)));
    }

    layers.push(Box::new(text));

    Some(card.child(amane::Stack::new(layers)))
}

// no menu completo, no lugar das barras: a anterior, a atual e a próxima
fn lyric_area(player: &amane::MediaPlayer) -> Option<Rectangle> {
    let text = lyric_scroll(player, 1, 3, LYRIC_COMPLETE, 25.0, 20.0, C_SPECTRUM, C_BARS_HEIGHT)?;

    let area = Rectangle::new().width(C_SPECTRUM).height(C_BARS_HEIGHT);

    let mut layers: Vec<Box<dyn Widget>> = Vec::new();

    if !Spectrum::read().missing {
        layers.push(Box::new(bars().opacity(BACKDROP)));
    }

    layers.push(Box::new(text));

    Some(area.child(amane::Stack::new(layers)))
}

const LYRIC_COMPACT: f32 = 13.0;
const LYRIC_COMPLETE: f32 = 16.0;

fn bars() -> Rectangle {
    let spectrum = Spectrum::read();
    let area = Rectangle::new().width(C_SPECTRUM).height(C_BARS_HEIGHT);

    if spectrum.missing {
        return area.align_child(Center, Center).child(label("Instale o cava", 11.0).color(theme::muted()));
    }

    let bars = (0..BARS)
        .map(|index| {
            let level = f32::from(spectrum.bars.get(index).copied().unwrap_or(0).min(100));

            let bar = Rectangle::new()
                .width(C_BAR)
                .height((level / 100.0 * C_BARS_HEIGHT).max(C_BAR * 2.0))
                .radius(C_BAR / 2.0)
                .fill(if index % 2 == 0 { theme::hover() } else { theme::accent() });

            Box::new(bar) as Box<dyn Widget>
        })
        .collect();

    let gap = (C_SPECTRUM - BARS as f32 * C_BAR) / (BARS as f32 - 1.0);

    area.align_child(Start, End).child(Row::new(bars).gap(gap).align(End))
}
