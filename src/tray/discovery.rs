// achar itens varrendo o barramento e ler as propriedades de cada um
use super::*;

pub(super) const DBUS: &str = "org.freedesktop.DBus";
pub(super) const DBUS_PATH: &str = "/org/freedesktop/DBus";

// o nome único de quem tem um nome do barramento (o próprio nome, se já é único)
pub(super) fn unique_owner(bus: &Bus, name: &str) -> String {
    if name.starts_with(':') {
        return name.to_string();
    }

    let owner = bus.call(DBUS, DBUS_PATH, DBUS, "GetNameOwner", &[Argument::from(name)]);

    match owner.text() {
        "" => name.to_string(),
        owner => owner.to_string(),
    }
}

// os nomes únicos de quem está no barramento agora
pub(super) fn bus_names(bus: &Bus) -> Vec<String> {
    let names = bus.call(DBUS, DBUS_PATH, DBUS, "ListNames", &[]);

    // perguntar à própria conexão trava: ela nunca responde a si mesma
    let own = unique_owner(bus, &format!("org.kde.StatusNotifierHost-{}", std::process::id()));

    names
        .list()
        .iter()
        .map(|name| name.text().to_string())
        .filter(|name| name.starts_with(':') && *name != own)
        .collect()
}

// quem responde como item neste caminho
pub(super) fn owner_of_path(bus: &Bus, path: &str) -> Option<String> {
    bus_names(bus).into_iter().find_map(|name| {
        let id = bus.property(&name, path, ITEM, "Id");

        (id != Value::Nothing).then(|| format!("{name}{path}"))
    })
}

// os nomes sendo sondados neste momento
static PROBING: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Probing(String);

impl Probing {
    fn take(name: &str) -> Option<Self> {
        let mut active = PROBING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        if active.iter().any(|active| active == name) {
            return None;
        }

        active.push(name.to_string());

        Some(Self(name.to_string()))
    }
}

impl Drop for Probing {
    fn drop(&mut self) {
        PROBING.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).retain(|name| *name != self.0);
    }
}

// o que a última varredura viu, para o ipc
pub(super) static SCAN: Mutex<String> = Mutex::new(String::new());

// o que um nome do barramento oferece como item
pub(super) fn probe(name: &str) -> Vec<String> {
    let bus = Bus::session();

    let answers = |path: &str| bus.property(name, path, ITEM, "Id") != Value::Nothing;

    if answers("/StatusNotifierItem") {
        return vec![format!("{name}/StatusNotifierItem")];
    }

    let listing = bus.call(
        name,
        "/org/ayatana/NotificationItem",
        "org.freedesktop.DBus.Introspectable",
        "Introspect",
        &[],
    );

    node_names(listing.text())
        .into_iter()
        .map(|child| format!("/org/ayatana/NotificationItem/{child}"))
        .filter(|path| answers(path))
        .map(|path| format!("{name}{path}"))
        .collect()
}

// procura itens no barramento: cada programa que responde como item, no caminho padrão ou
// nos do libappindicator (/org/ayatana/NotificationItem/…). Cada nome é sondado numa thread
// própria e a varredura espera só alguns segundos: um cliente travado não segura os outros.
pub(super) fn discover() {
    let names = bus_names(&Bus::session());
    let (sender, receiver) = std::sync::mpsc::channel::<(String, Vec<String>)>();

    let mut spawned = 0;

    for name in names.iter().cloned() {
        // um nome que ainda não respondeu à varredura anterior não ganha outra thread: um cliente que
        // nunca responde (o D-Bus não é obrigado a dar timeout) acumularia uma thread por varredura, para sempre
        let Some(guard) = Probing::take(&name) else {
            continue;
        };

        spawned += 1;

        let sender = sender.clone();

        thread::spawn(move || {
            let _guard = guard;
            let items = probe(&name);

            let _ = sender.send((name, items));
        });
    }

    drop(sender);

    let deadline = std::time::Instant::now() + Duration::from_secs(4);

    let mut answered = HashSet::new();
    let mut found: Vec<String> = Vec::new();

    let total = names.len();

    // só espera quem ganhou thread agora
    while answered.len() < spawned {
        let left = deadline.saturating_duration_since(std::time::Instant::now());

        let Ok((name, items)) = receiver.recv_timeout(left) else {
            break;
        };

        answered.insert(name);
        found.extend(items);
    }

    found.sort();

    let slow: Vec<&String> = names.iter().filter(|name| !answered.contains(*name)).collect();

    *crate::resilient::lock(&SCAN) = format!("{total} nomes sondados, {} responderam, lentos: {slow:?}", answered.len());

    {
        let mut discovered = crate::resilient::lock(&DISCOVERED);

        // quem não respondeu a tempo continua valendo se já era conhecido
        for entry in discovered.iter() {
            let owner = split(entry).0;

            if names.contains(&owner) && !answered.contains(&owner) && !found.contains(entry) {
                found.push(entry.clone());
            }
        }

        if *discovered == found {
            return;
        }

        *discovered = found;
    }

    refresh();
}

// os filhos que um Introspect lista: <node name="…"/>
pub(super) fn node_names(xml: &str) -> Vec<String> {
    xml.split("<node name=\"")
        .skip(1)
        .filter_map(|part| part.split('"').next())
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

// amane ipc call tray: o que a pílula está vendo, para descobrir por que um programa não aparece
pub fn ipc(_: &[String]) -> String {
    let registered = crate::resilient::lock(&REGISTERED).clone();
    let discovered = crate::resilient::lock(&DISCOVERED).clone();
    let items = Tray::read().items.clone();

    let mut report = format!(
        "registrados: {registered:?}\nencontrados: {discovered:?}\nvarredura: {}\nitens ({}):\n",
        crate::resilient::lock(&SCAN),
        items.len()
    );

    for item in items {
        report.push_str(&format!("  {}{} — {}\n", item.service, item.path, item.title));
    }

    report
}

pub(super) fn read_item(bus: &Bus, entry: &str) -> Option<Item> {
    let (service, path) = split(entry);

    if service.is_empty() {
        return None;
    }

    let get = |name: &str| bus.property(&service, &path, ITEM, name);

    let id = get("Id");
    let title = get("Title");

    // quem não responde já saiu
    if id == Value::Nothing && title == Value::Nothing {
        return None;
    }

    // o item pede para ficar escondido
    if get("Status").text() == "Passive" {
        return None;
    }

    let name = get("IconName");
    let theme = get("IconThemePath");

    let icon = find_icon(name.text(), theme.text()).or_else(|| pixmap(&get("IconPixmap")));

    let title = match title.text() {
        "" => id.text().to_string(),
        text => text.to_string(),
    };

    Some(Item {
        menu_only: get("ItemIsMenu").bool(),
        service,
        path,
        title,
        icon,
    })
}
