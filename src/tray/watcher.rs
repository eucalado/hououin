// o StatusNotifierWatcher: atender registros e manter a lista de itens
use super::*;

// "nome", ou "nome/caminho" como alguns programas registram
pub(super) fn split(entry: &str) -> (String, String) {
    match entry.find('/') {
        Some(0) => (String::new(), entry.to_string()),
        Some(at) => (entry[..at].to_string(), entry[at..].to_string()),
        None => (entry.to_string(), String::from("/StatusNotifierItem")),
    }
}

pub(super) fn serve(calls: impl Iterator<Item = Method>, bus: &Bus) {
    for call in calls {
        match call.name() {
            "RegisterStatusNotifierItem" => {
                let entry = call.arguments().first().map(|v| v.text().to_string());

                call.reply(&[]);

                let Some(entry) = entry.filter(|entry| !entry.is_empty()) else {
                    continue;
                };

                // só o caminho do objeto: quem registrou não foi dito, então se procura o dono
                if entry.starts_with('/') {
                    thread::spawn(move || {
                        if let Some(found) = owner_of_path(&Bus::session(), &entry) {
                            add_registered(found);
                        }
                    });

                    continue;
                }

                {
                    let mut registered = crate::resilient::lock(&REGISTERED);

                    if registered.contains(&entry) {
                        continue;
                    }

                    registered.push(entry.clone());
                }

                bus.emit(
                    WATCHER_PATH,
                    WATCHER,
                    "StatusNotifierItemRegistered",
                    &[Argument::from(entry)],
                );

                refresh();
            }
            _ => call.reply(&[]),
        }
    }
}

pub(super) fn serve_properties(calls: impl Iterator<Item = Method>) {
    let all = || {
        let registered = crate::resilient::lock(&REGISTERED).clone();

        BTreeMap::from([
            (
                String::from("RegisteredStatusNotifierItems"),
                Argument::TextList(registered),
            ),
            (
                String::from("IsStatusNotifierHostRegistered"),
                Argument::Bool(true),
            ),
            (String::from("ProtocolVersion"), Argument::Int(0)),
        ])
    };

    for call in calls {
        match call.name() {
            "Get" => {
                let name = call.arguments().get(1).map(|v| v.text().to_string());
                let value = name.and_then(|name| all().remove(&name));

                match value {
                    Some(value) => call.reply(&[Argument::Variant(Box::new(value))]),
                    None => call.reply(&[Argument::Variant(Box::new(Argument::Int(0)))]),
                }
            }
            "GetAll" => call.reply(&[Argument::Map(all())]),
            _ => call.reply(&[]),
        }
    }
}

// lê a lista de um watcher que já existia
pub(super) fn reload() {
    let value = Bus::session().property(WATCHER, WATCHER_PATH, WATCHER, "RegisteredStatusNotifierItems");

    *crate::resilient::lock(&REGISTERED) = value
        .list()
        .iter()
        .map(|entry| entry.text().to_string())
        .collect();

    refresh();
}

pub(super) fn refresh() {
    let _guard = crate::resilient::lock(&REFRESH);

    let mut entries = crate::resilient::lock(&REGISTERED).clone();
    entries.extend(crate::resilient::lock(&DISCOVERED).iter().cloned());

    let bus = Bus::session();

    // o mesmo programa pode aparecer registrado e descoberto: vale um item por dono e caminho
    let mut seen = HashSet::new();

    let items: Vec<Item> = entries
        .iter()
        .filter_map(|entry| {
            let (service, path) = split(entry);

            if !seen.insert((unique_owner(&bus, &service), path)) {
                return None;
            }

            read_item(&bus, entry)
        })
        .collect();

    // sem mudança, sem redesenho
    if Tray::read().items == items {
        return;
    }

    let width = width_of(items.len());

    Tray::write().items = items;

    // o write acima já foi solto
    state::set_tray_width(width);
}

pub(super) fn add_registered(entry: String) {
    {
        let mut registered = crate::resilient::lock(&REGISTERED);

        if registered.contains(&entry) {
            return;
        }

        registered.push(entry.clone());
    }

    Bus::session().emit(WATCHER_PATH, WATCHER, "StatusNotifierItemRegistered", &[Argument::from(entry)]);

    refresh();
}
