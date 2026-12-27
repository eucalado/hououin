// ---------- visual completo: botões no alto, miniplayer e a área que desliza ----------

const CC_BUTTON_H: f32 = 44.0;
const CC_MINI_H: f32 = 40.0;
const CC_GAP: f32 = 8.0;
const CC_AREA_H: f32 = super::panel::COMPLETE_BODY_HEIGHT - CC_BUTTON_H - CC_MINI_H - 2.0 * CC_GAP;
const CC_MARK: u64 = 0xCC_5EC7;

use state::Section;

fn cc_icon(section: Section, color: Color) -> Rectangle {
    let icon = match section {
        Section::Notifications => crate::fa::BELL,
        Section::Clipboard => crate::fa::CLIPBOARD,
        Section::Wallpaper => crate::fa::IMAGE,
        Section::Mixer => crate::fa::SLIDERS,
        Section::Network => crate::fa::WIFI,
        Section::Session => crate::fa::POWER_OFF,
    };

    crate::glyph::fa(icon, 19.0, 19.0, color)
}

fn cc_buttons(shell: &Shell) -> Rectangle {
    let cell = (WIDTH - 5.0 * CC_GAP) / 6.0;
    let step = cell + CC_GAP;

    let x = crate::motion::follow(CC_MARK, shell.section.index() as f32 * step, 260);

    let marker = Rectangle::new()
        .width(cell)
        .height(CC_BUTTON_H)
        .radius(theme::round_menus(16.0))
        .fill(theme::accent())
        .translate(x, 0.0);

    let buttons: Vec<Box<dyn Widget>> = Section::ALL
        .iter()
        .map(|&section| {
            let selected = section == shell.section;

            Box::new(
                Rectangle::new()
                    .width(cell)
                    .height(CC_BUTTON_H)
                    .radius(theme::round_menus(16.0))
                    .fill(if selected { Color::TRANSPARENT } else { theme::chip_shell(theme::surface()) })
                    .border(if selected { 0.0 } else { theme::outline_width() }, theme::outline())
                    .cursor(Pointer)
                    .press_over(if selected { Color::TRANSPARENT } else { theme::chip_shell(theme::surface()) }, move |_| state::pick_section(section))
                    .align_child(Center, Center)
                    .child(cc_icon(section, if selected { theme::on_accent() } else { theme::accent() })),
            ) as Box<dyn Widget>
        })
        .collect();

    Rectangle::new()
        .width(WIDTH)
        .height(CC_BUTTON_H)
        .child(amane::Stack::new(vec![Box::new(marker), Box::new(Row::new(buttons).gap(CC_GAP))]))
}

// botões menores que os do menu de mídia: o miniplayer é só um lembrete
fn cc_tool(main: bool, kind: super::music::Button) -> Rectangle {
    let (size, fill, color) = if main {
        (28.0, theme::accent(), theme::surface())
    } else {
        (22.0, theme::hover(), theme::text())
    };

    Rectangle::new()
        .width(size)
        .height(size)
        .radius(size / 2.0)
        .fill(fill)
        .cursor(Pointer)
        .align_child(Center, Center)
        .child(super::music::icon_sized(kind, color, 10.0 * size / if main { 36.0 } else { 28.0 }))
}

fn cc_mini() -> Rectangle {
    let media = amane::Media::read();

    let (title, artist, playing) = match media.active() {
        Some(player) => {
            let title = if player.title().is_empty() { player.identity().to_string() } else { player.title().to_string() };
            let artist = if player.artist().is_empty() { player.identity().to_string() } else { player.artist().to_string() };

            (title, artist, player.playing())
        }
        None => (String::from("Nada tocando"), String::new(), false),
    };

    use super::music::Button;

    // o botão de ajustes fica solto no canto; o player, menor, ganha uma moldura
    const GEAR: f32 = 34.0;
    const FRAME: f32 = WIDTH - GEAR - 10.0;
    const INFO: f32 = FRAME - 16.0 - 86.0 - 10.0;

    let info = Column::new(children![
        text(INFO, 11.0, theme::text(), &title),
        text(INFO, 9.0, theme::muted(), &artist),
    ]);

    let controls = Row::new(children![
        cc_tool(false, Button::Previous).press_over(theme::hover(), |_| amane::Media::previous()),
        cc_tool(true, if playing { Button::Pause } else { Button::Play }).press_over(theme::accent(), |_| amane::Media::play_pause()),
        cc_tool(false, Button::Next).press_over(theme::hover(), |_| amane::Media::next()),
    ])
    .gap(6.0)
    .align(Center);

    let frame = Rectangle::new()
        .width(FRAME)
        .height(CC_MINI_H)
        .radius(theme::round_menus(14.0))
        .fill(theme::chip_shell(theme::card())).border(theme::outline_width(), theme::outline())
        .border(1.5, theme::with_opacity(theme::accent(), 0.5))
        .align_child(Center, Center)
        .child(Row::new(children![info, controls]).gap(10.0).align(Center));

    let gear = Rectangle::new()
        .width(GEAR)
        .height(GEAR)
        .radius(theme::round_menus(12.0))
        .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
        .cursor(Pointer)
        .press_over(theme::chip_shell(theme::surface()), |_| state::toggle_settings())
        .align_child(Center, Center)
        .child(super::panel::gear(false));

    Rectangle::new()
        .width(WIDTH)
        .height(CC_MINI_H)
        .align_child(Start, Center)
        .child(Row::new(children![frame, gear]).gap(10.0).align(Center))
}

// uma linha com a marca do teclado (o contorno só aparece depois de uma tecla de navegação)
fn marked(inner: impl Widget + 'static, width: f32, height: f32, radius: f32, on: bool) -> Rectangle {
    let frame = Rectangle::new().width(width).height(height).radius(radius);

    if !on {
        return frame.child(inner);
    }

    // o contorno vai por cima, senão o fundo da linha o cobre
    let outline = Rectangle::new().width(width).height(height).radius(radius).border(2.0, theme::accent());

    frame.child(amane::Stack::new(vec![Box::new(inner), Box::new(outline)]))
}

// a lista: com o mouse rola; com o teclado mostra a janela em volta da linha marcada
fn cc_list(id: &'static str, rows: Vec<Box<dyn Widget>>, row: f32, gap: f32, width: f32, height: f32, shell: &Shell) -> Rectangle {
    let total = rows.len();
    let step = row + gap;

    if shell.cc_keys {
        let per = (((height + gap) / step).floor() as usize).max(1);
        let cursor = shell.cc_cursor.min(total.saturating_sub(1));
        let first = cursor.saturating_sub(per - 1);
        let shown: Vec<Box<dyn Widget>> = rows.into_iter().skip(first).take(per).collect();

        return Rectangle::new().width(width).height(height).clip().child(Column::new(shown).gap(gap));
    }

    Rectangle::new()
        .width(width)
        .height(height)
        .clip()
        .child(ScrollArea::new(id, Column::new(rows).gap(gap).height(total as f32 * step)).width(width).height(height))
}

fn cc_notifications(shell: &Shell) -> Rectangle {
    let history = History::read();

    let on = |index: usize| shell.cc_keys && shell.cc_cursor.min(history.items.len().saturating_sub(1)) == index;

    let mut rows: Vec<Box<dyn Widget>> = history
        .items
        .iter()
        .enumerate()
        .map(|(index, entry)| Box::new(marked(super::notifications::row(entry), WIDTH, super::notifications::ROW, theme::round_menus(14.0), on(index))) as Box<dyn Widget>)
        .collect();

    if rows.is_empty() {
        rows.push(message(if history.server { "Nenhuma notificação" } else { "Outro programa está com as notificações" }));
    }

    let list = cc_list("cc-notes", rows, super::notifications::ROW, 3.0, WIDTH, CC_AREA_H - 24.0, shell);

    let clear = Rectangle::new()
        .width(64.0)
        .height(20.0)
        .radius(theme::round_menus(10.0))
        .fill(theme::hover())
        .cursor(Pointer)
        .press_over(theme::hover(), |_| notify::clear())
        .align_child(Center, Center)
        .child(label("Limpar", 10.0).color(theme::muted()));

    let count = if history.items.is_empty() { String::from("Notificações") } else { format!("{} ({})", crate::lang::tr("Notificações"), history.items.len()) };

    let head = Row::new(vec![
        Box::new(text(WIDTH - 70.0, 12.0, theme::text(), &count)) as Box<dyn Widget>,
        Box::new(clear),
    ])
    .align(Center);

    Rectangle::new().width(WIDTH).height(CC_AREA_H).child(Column::new(vec![Box::new(head) as Box<dyn Widget>, Box::new(list)]).gap(4.0))
}

fn cc_clipboard(shell: &Shell) -> Rectangle {
    let (items, available) = crate::clipboard::history();

    if items.is_empty() {
        let note = if available { "Nada copiado ainda" } else { "Instale o wl-clipboard para ver o histórico" };

        return Rectangle::new().width(WIDTH).height(CC_AREA_H).align_child(Center, Center).child(label(note, 11.0).color(theme::muted()));
    }

    const LINE: f32 = 30.0;
    const TRASH: f32 = 30.0;
    const HEAD: f32 = 22.0;

    let on = |index: usize| shell.cc_keys && shell.cc_cursor.min(items.len().saturating_sub(1)) == index;

    let rows: Vec<Box<dyn Widget>> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let (copy, remove) = (item.clone(), item.clone());

            // só o começo vai para a tela: o `elide` do amane mede a linha inteira a cada letra que tira,
            // então um texto enorme travava o desenho. Mais de 200 letras nunca cabem na largura mesmo
            let head: String = item.chars().take(400).collect();
            let shown: String = head.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();

            // clicar no texto copia; o x apaga só esta entrada
            let text = Rectangle::new()
                .width(WIDTH - 16.0 - TRASH - 4.0)
                .height(LINE)
                .radius(theme::round_menus(12.0))
                .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
                .cursor(Pointer)
                .press_over(theme::chip_shell(theme::surface()), move |_| crate::clipboard::copy(&copy))
                .padding(amane::Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 })
                .align_child(Start, Center)
                .child(label(&shown, 11.0).elide());

            let trash = Rectangle::new()
                .width(TRASH)
                .height(LINE)
                .radius(theme::round_menus(12.0))
                .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
                .cursor(Pointer)
                .press_over(theme::chip_shell(theme::surface()), move |_| crate::clipboard::remove(&remove))
                .align_child(Center, Center)
                .child(crate::glyph::fa(crate::fa::XMARK, 10.0, 10.0, theme::muted()));

            Box::new(marked(Row::new(children![text, trash]).gap(4.0), WIDTH - 16.0, LINE, theme::round_menus(12.0), on(index))) as Box<dyn Widget>
        })
        .collect();

    let list_height = CC_AREA_H - HEAD - 4.0;

    let clear = Rectangle::new()
        .width(80.0)
        .height(HEAD)
        .radius(theme::round_menus(10.0))
        .fill(theme::hover())
        .cursor(Pointer)
        .press_over(theme::hover(), |_| crate::clipboard::clear())
        .align_child(Center, Center)
        .child(label("Limpar tudo", 10.0).color(theme::muted()));

    let head = Row::new(vec![
        Box::new(text(WIDTH - 88.0, 12.0, theme::text(), &format!("{} ({})", crate::lang::tr("Área de transferência"), items.len()))) as Box<dyn Widget>,
        Box::new(clear),
    ])
    .align(Center);

    let list = cc_list("cc-clip", rows, LINE, 4.0, WIDTH - 16.0, list_height, shell);

    Rectangle::new().width(WIDTH).height(CC_AREA_H).child(Column::new(vec![Box::new(head) as Box<dyn Widget>, Box::new(list)]).gap(4.0))
}

fn cc_wallpaper(shell: &Shell) -> Rectangle {
    use crate::wallpaper::{self, Wallpaper};

    let wall = Wallpaper::read();

    if wall.files.is_empty() {
        return Rectangle::new()
            .width(WIDTH)
            .height(CC_AREA_H)
            .align_child(Center, Center)
            .child(label("Nenhuma imagem na pasta de papéis de parede", 11.0).color(theme::muted()));
    }

    // 4 por fileira, 2 fileiras: a página da imagem atual
    const PER: usize = 8;
    let cursor = shell.cc_cursor.min(wall.files.len() - 1);
    let page = if shell.cc_keys { cursor / PER } else { wall.position() / PER };
    let cell_w = (WIDTH - 3.0 * 6.0) / 4.0;
    let cell_h = (CC_AREA_H - 6.0) / 2.0;

    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    for (row, chunk) in wall.files.iter().skip(page * PER).take(PER).collect::<Vec<_>>().chunks(4).enumerate() {
        let cells: Vec<Box<dyn Widget>> = chunk
            .iter()
            .enumerate()
            .map(|(column, path)| {
                let under_cursor = shell.cc_keys && page * PER + row * 4 + column == cursor;
                let selected = wall.current.as_ref() == Some(*path);
                let target = (*path).clone();

                let cell = Rectangle::new()
                    .width(cell_w)
                    .height(cell_h)
                    .radius(theme::round_menus(12.0))
                    .fill(Image::cover(wallpaper::shown(path)).thumbnail(200, 120))
                    .clip()
                    .cursor(Pointer)
                    .press(move |_| wallpaper::apply(target.clone()));

                let _ = selected;

                Box::new(marked(cell, cell_w, cell_h, theme::round_menus(12.0), under_cursor || selected)) as Box<dyn Widget>
            })
            .collect();

        rows.push(Box::new(Row::new(cells).gap(6.0)));
    }

    Rectangle::new().width(WIDTH).height(CC_AREA_H).child(Column::new(rows).gap(6.0))
}

fn cc_mixer(shell: &Shell) -> Rectangle {
    let audio = Audio::read();
    let rest = CC_AREA_H - 2.0 * 38.0 - 2.0 * 4.0;

    let output = slider_row(
        speaker(audio.muted()),
        audio.volume(),
        audio.muted(),
        Audio::set_volume,
        Audio::toggle_mute,
        Drawer::Output,
        shell.drawer == Drawer::Output,
        38.0,
    );

    let input = slider_row(
        mic(if audio.microphone_muted() { theme::muted() } else { theme::text() }),
        audio.microphone_volume(),
        audio.microphone_muted(),
        Audio::set_microphone_volume,
        Audio::toggle_microphone_mute,
        Drawer::Input,
        shell.drawer == Drawer::Input,
        38.0,
    );

    // setas: a de cima mostra os aplicativos que tocam, a de baixo os dispositivos de entrada
    let lower = if shell.drawer == Drawer::Input { drawer_inputs_in(rest) } else { drawer_apps_in(false, rest) };

    let on_input = shell.mixer_input;

    let output = marked(output, WIDTH, 38.0, theme::round_menus(14.0), shell.cc_keys && !on_input);
    let input = marked(input, WIDTH, 38.0, theme::round_menus(14.0), shell.cc_keys && on_input);

    Rectangle::new().width(WIDTH).height(CC_AREA_H).child(Column::new(vec![Box::new(output) as Box<dyn Widget>, Box::new(input), Box::new(lower)]).gap(4.0))
}

fn cc_network(shell: &Shell) -> Rectangle {
    let network = Network::read();

    if !network.available {
        return Rectangle::new().width(WIDTH).height(CC_AREA_H).align_child(Center, Center).child(label("NetworkManager não encontrado", 11.0).color(theme::muted()));
    }

    const HEAD: f32 = 24.0;

    let status = match (&network.joining, network.link) {
        (Some(ssid), _) => format!("{} {ssid}…", crate::lang::tr("Conectando a")),
        (None, _) if network.has_wifi && !network.wifi_enabled => crate::lang::tr("Wi-Fi desligado").into_owned(),
        (None, Link::Wifi) => network.name.clone(),
        (None, Link::Wired) => crate::lang::tr("Cabo de rede").into_owned(),
        (None, Link::None) => crate::lang::tr("Desconectado").into_owned(),
    };

    // com Wi-Fi: Buscar; sem adaptador: o botão do cabo (desconectar ou reconectar)
    let (button_label, button_width, button_action): (&str, f32, fn()) = match (&network.wired, network.has_wifi) {
        (_, true) => ("Buscar", 58.0, crate::network::scan),
        (Some((_, true)), false) => ("Desconectar", 84.0, crate::network::toggle_wired),
        (Some((_, false)), false) => ("Conectar", 84.0, crate::network::toggle_wired),
        (None, false) => ("", 0.0, crate::network::scan),
    };

    let mut head_items: Vec<Box<dyn Widget>> = vec![Box::new(text(WIDTH - button_width - 42.0 - 24.0, 12.0, theme::text(), &status))];

    if button_width > 0.0 {
        head_items.push(Box::new(
            Rectangle::new()
                .width(button_width)
                .height(HEAD)
                .radius(theme::round_menus(10.0))
                .fill(theme::hover())
                .cursor(Pointer)
                .press_over(theme::hover(), move |_| button_action())
                .align_child(Center, Center)
                .child(label(button_label, 10.0).color(theme::muted())),
        ));
    }

    head_items.push(Box::new(switch(network.wifi_enabled, network.has_wifi)));

    let head = Row::new(head_items).gap(8.0).align(Center);

    let height = CC_AREA_H - HEAD - 4.0;

    let body = if !network.has_wifi {
        wired_info(&network, height)
    } else if let Some((ssid, typed)) = &network.asking {
        wifi_password(ssid, *typed, network.failure.as_ref().map(|failure| failure.1.as_str()), height)
    } else if !network.wifi_enabled {
        Rectangle::new().width(WIDTH).height(height).align_child(Center, Center).child(label("Ligue o Wi-Fi para ver as redes", 11.0).color(theme::muted()))
    } else if network.access_points.is_empty() {
        Rectangle::new().width(WIDTH).height(height).align_child(Center, Center).child(label("Nenhuma rede encontrada", 11.0).color(theme::muted()))
    } else {
        wifi_list(&network, shell, height)
    };

    Rectangle::new().width(WIDTH).height(CC_AREA_H).child(Column::new(vec![Box::new(head) as Box<dyn Widget>, Box::new(body)]).gap(4.0))
}

// sem adaptador Wi-Fi: os dados da conexão do cabo
fn wired_info(network: &Network, height: f32) -> Rectangle {
    let Some((_, connected)) = &network.wired else {
        return Rectangle::new().width(WIDTH).height(height).align_child(Center, Center).child(label("Nenhuma conexão de rede", 11.0).color(theme::muted()));
    };

    let (title, detail) = if *connected {
        let detail = if network.address.is_empty() {
            crate::lang::tr("Conectado").into_owned()
        } else {
            format!("{} · {}", crate::lang::tr("Conectado"), network.address)
        };

        (network.name.clone(), detail)
    } else {
        (crate::lang::tr("Cabo de rede").into_owned(), crate::lang::tr("Desconectado").into_owned())
    };

    let icon = cable_icon(if *connected { theme::accent() } else { theme::muted() });

    let info = Row::new(vec![
        Box::new(icon) as Box<dyn Widget>,
        Box::new(Column::new(vec![
            Box::new(text(WIDTH - 120.0, 13.0, theme::text(), &title)) as Box<dyn Widget>,
            Box::new(text(WIDTH - 120.0, 10.0, theme::muted(), &detail)),
        ])),
    ])
    .gap(10.0)
    .align(Center);

    Rectangle::new()
        .width(WIDTH)
        .height(height)
        .align_child(Center, Center)
        .child(card(WIDTH - 16.0, 64.0).padding(amane::Padding { top: 0.0, right: 16.0, bottom: 0.0, left: 16.0 }).align_child(Start, Center).child(info))
}

// as redes à vista: clicar entra (ou desconecta, se for a ativa); o x esquece uma rede salva
fn wifi_list(network: &Network, shell: &Shell, height: f32) -> Rectangle {
    const LINE: f32 = 30.0;
    const FORGET: f32 = 30.0;

    let total = network.access_points.len();
    let on = |index: usize| shell.cc_keys && shell.cc_cursor.min(total.saturating_sub(1)) == index;

    let rows: Vec<Box<dyn Widget>> = network
        .access_points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let lit = match point.signal {
                0..=24 => 1,
                25..=59 => 2,
                _ => 3,
            };

            let joining = network.joining.as_deref() == Some(point.ssid.as_str());
            let failed = network.failure.as_ref().filter(|failure| failure.0 == point.ssid).map(|failure| failure.1.clone());

            // o que aparece à direita do nome
            let (tag, tag_color) = if joining {
                (crate::lang::tr("conectando…").into_owned(), theme::muted())
            } else if let Some(reason) = failed {
                (crate::lang::tr(&reason).into_owned(), theme::urgent())
            } else if point.active {
                (crate::lang::tr("conectada").into_owned(), theme::accent())
            } else if point.saved {
                (crate::lang::tr("salva").into_owned(), theme::muted())
            } else if point.secured {
                (crate::lang::tr("senha").into_owned(), theme::muted())
            } else {
                (String::new(), theme::muted())
            };

            let ssid = point.ssid.clone();
            let name_width = WIDTH - 16.0 - 26.0 - 96.0 - if point.saved { FORGET + 4.0 } else { 0.0 } - 28.0;

            let icon = wifi_icon(lit, if point.active { theme::accent() } else { theme::text() }, theme::hover());

            let main = Rectangle::new()
                .width(WIDTH - 16.0 - if point.saved { FORGET + 4.0 } else { 0.0 })
                .height(LINE)
                .radius(theme::round_menus(12.0))
                .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
                .cursor(Pointer)
                .press_over(theme::chip_shell(theme::surface()), move |_| crate::network::choose(&ssid))
                .padding(amane::Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 8.0 })
                .align_child(Start, Center)
                .child(
                    Row::new(vec![
                        Box::new(icon) as Box<dyn Widget>,
                        Box::new(text(name_width, 11.0, theme::text(), &point.ssid)),
                        Box::new(
                            Rectangle::new()
                                .width(96.0)
                                .height(LINE)
                                .align_child(amane::End, Center)
                                .child(label(&tag, 10.0).color(tag_color)),
                        ),
                    ])
                    .gap(8.0)
                    .align(Center),
                );

            let row: Rectangle = if point.saved {
                let forget = point.ssid.clone();

                let trash = Rectangle::new()
                    .width(FORGET)
                    .height(LINE)
                    .radius(theme::round_menus(12.0))
                    .fill(theme::chip_shell(theme::surface())).border(theme::outline_width(), theme::outline())
                    .cursor(Pointer)
                    .press_over(theme::chip_shell(theme::surface()), move |_| crate::network::forget(&forget))
                    .align_child(Center, Center)
                    .child(crate::glyph::fa(crate::fa::XMARK, 10.0, 10.0, theme::muted()));

                Rectangle::new().width(WIDTH - 16.0).height(LINE).child(Row::new(children![main, trash]).gap(4.0))
            } else {
                main
            };

            Box::new(marked(row, WIDTH - 16.0, LINE, theme::round_menus(12.0), on(index))) as Box<dyn Widget>
        })
        .collect();

    cc_list("cc-wifi", rows, LINE, 4.0, WIDTH - 16.0, height, shell)
}

// pedido de senha de uma rede nova: título, a pílula com pontinhos e uma dica pequena
fn wifi_password(ssid: &str, typed: usize, error: Option<&str>, height: f32) -> Rectangle {
    const FIELD: f32 = 34.0;

    let inner = WIDTH - 48.0;

    let title = text(inner, 12.0, theme::text(), &format!("{} {ssid}", crate::lang::tr("Senha de")));

    let dots = if typed == 0 { String::new() } else { "•".repeat(typed) };

    let field = Rectangle::new()
        .width(inner)
        .height(FIELD)
        .radius(theme::round_pill(FIELD / 2.0))
        .fill(theme::hover())
        .border(2.0, if error.is_some() { theme::urgent() } else { theme::accent() })
        .align_child(Center, Center)
        .child(amane::Text::new(dots).size(16.0).weight(amane::Weight::Light).color(theme::text()));

    let (hint, color) = match error {
        Some(error) => (crate::lang::tr(error).into_owned(), theme::urgent()),
        None => (String::from("esc / enter"), theme::muted()),
    };

    let footer = Rectangle::new().width(inner).height(16.0).align_child(Center, Center).child(label(&hint, 10.0).color(color));

    Rectangle::new()
        .width(WIDTH)
        .height(height)
        .align_child(Center, Center)
        .child(Column::new(vec![Box::new(title) as Box<dyn Widget>, Box::new(field), Box::new(footer)]).gap(8.0))
}

fn cc_session(shell: &Shell) -> Rectangle {
    let buttons = crate::session::Session::ALL
        .iter()
        .enumerate()
        .map(|(index, &action)| {
            Box::new(super::session::button(action, shell.confirm == Some(action), shell.cc_keys && shell.cc_cursor.min(crate::session::Session::ALL.len() - 1) == index)) as Box<dyn Widget>
        })
        .collect();

    Rectangle::new().width(WIDTH).height(CC_AREA_H).align_child(Center, Center).child(Row::new(buttons).gap(10.0))
}

fn cc_section(section: Section, shell: &Shell) -> Rectangle {
    match section {
        Section::Notifications => cc_notifications(shell),
        Section::Clipboard => cc_clipboard(shell),
        Section::Wallpaper => cc_wallpaper(shell),
        Section::Mixer => cc_mixer(shell),
        Section::Network => cc_network(shell),
        Section::Session => cc_session(shell),
    }
}

// a área nova entra deslizando do lado para onde o botão está
fn cc_area(shell: &Shell) -> Rectangle {
    let progress = shell.section_slide.value();

    if progress >= 1.0 {
        return cc_section(shell.section, shell);
    }

    let direction = if shell.section.index() >= shell.section_previous.index() { 1.0 } else { -1.0 };

    let old = Rectangle::new()
        .width(WIDTH)
        .height(CC_AREA_H)
        .translate(-direction * progress * WIDTH, 0.0)
        .opacity(1.0 - progress)
        .child(cc_section(shell.section_previous, shell));

    let new = Rectangle::new()
        .width(WIDTH)
        .height(CC_AREA_H)
        .translate(direction * (1.0 - progress) * WIDTH, 0.0)
        .opacity(progress)
        .child(cc_section(shell.section, shell));

    Rectangle::new().width(WIDTH).height(CC_AREA_H).clip().child(amane::Stack::new(vec![Box::new(old), Box::new(new)]))
}

pub fn complete(shell: &Shell) -> Rectangle {
    Rectangle::new().width(WIDTH).height(super::panel::COMPLETE_BODY_HEIGHT).child(
        Column::new(vec![Box::new(cc_buttons(shell)) as Box<dyn Widget>, Box::new(cc_mini()), Box::new(cc_area(shell))]).gap(CC_GAP),
    )
}
