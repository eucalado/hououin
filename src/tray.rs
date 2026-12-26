// bandeja do sistema (StatusNotifierItem): os ícones dos programas em segundo plano.
// Se ninguém ocupa o nome do watcher, a pill vira o watcher; se já existe um (o do
// Noctalia, por exemplo), ela entra nele como mais um host.
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use std::{env, fs, thread};

use amane::{Argument, Bus, Method, Service, Value};

use crate::layout;
use crate::state::{self, Shell};
use crate::theme;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

// espaço de cada ícone na pílula
pub const SLOT: f32 = 22.0;
const PADDING: f32 = 5.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub service: String,
    pub path: String,
    pub title: String,
    pub icon: Option<PathBuf>,
    pub menu_only: bool,
}

#[derive(Default)]
pub struct Tray {
    pub items: Vec<Item>,
}

// o que os programas registraram: "nome" ou "nome/caminho"
static REGISTERED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static REFRESH: Mutex<()> = Mutex::new(());

// os que a pílula achou varrendo o barramento: programas que abriram antes dela, ou que só
// registram o caminho do objeto, e o watcher do outro shell não soube a quem pertence
static DISCOVERED: Mutex<Vec<String>> = Mutex::new(Vec::new());

impl Service for Tray {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {
        let bus = Bus::session();
        let host = format!("org.kde.StatusNotifierHost-{}", std::process::id());

        // as chamadas precisam ser escutadas antes de tomar o nome
        let calls = bus.methods(WATCHER_PATH, WATCHER);
        let properties = bus.methods(WATCHER_PATH, PROPERTIES);

        let serving = bus.own(WATCHER);

        bus.own(&host);

        if serving {
            thread::spawn(move || serve(calls, &Bus::session()));
            thread::spawn(move || serve_properties(properties));

            bus.emit(WATCHER_PATH, WATCHER, "StatusNotifierHostRegistered", &[]);
        } else {
            drop((calls, properties));

            bus.call(
                WATCHER,
                WATCHER_PATH,
                WATCHER,
                "RegisterStatusNotifierHost",
                &[Argument::from(host.as_str())],
            );

            reload();

            for name in ["StatusNotifierItemRegistered", "StatusNotifierItemUnregistered"] {
                thread::spawn(move || {
                    // se a conexão cai o fluxo acaba: abre outra, em vez de ficar surdo para sempre
                    crate::resilient::forever(Duration::from_secs(1), Duration::from_secs(30), || {
                        for _ in Bus::session().signals(WATCHER, name) {
                            reload();
                        }
                    })
                });
            }
        }

        // varre o barramento de tempos em tempos: acha quem abriu antes da pílula
        thread::spawn(|| {
            loop {
                discover();
                thread::sleep(Duration::from_secs(8));
            }
        });

        // o ícone, o título ou o estado de um item mudou
        for name in ["NewIcon", "NewStatus", "NewTitle", "NewAttentionIcon"] {
            thread::spawn(move || {
                crate::resilient::forever(Duration::from_secs(1), Duration::from_secs(30), || {
                    for _ in Bus::session().signals(ITEM, name) {
                        refresh();
                    }
                })
            });
        }

        // o programa fechou: o item some; se a conexão cai, abre outra
        crate::resilient::forever(Duration::from_secs(1), Duration::from_secs(30), || {
            for signal in Bus::session().signals("org.freedesktop.DBus", "NameOwnerChanged") {
                let arguments = signal.arguments();

                let (Some(name), Some(new)) = (arguments.first(), arguments.get(2)) else {
                    continue;
                };

                if !new.text().is_empty() {
                    continue;
                }

                let name = name.text().to_string();

                let removed = {
                    let mut registered = crate::resilient::lock(&REGISTERED);
                    let before = registered.len();

                    registered.retain(|entry| split(entry).0 != name);

                    let mut discovered = crate::resilient::lock(&DISCOVERED);
                    let after = discovered.len();

                    discovered.retain(|entry| split(entry).0 != name);

                    before != registered.len() || after != discovered.len()
                };

                if removed {
                    refresh();
                }

            }
        })
    }
}

mod watcher;
mod discovery;
mod bar;
mod menu;
mod icons;
pub use icons::cache_folder;

use watcher::*;
pub use discovery::*;
pub use bar::*;
pub use menu::*;
pub use icons::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums() {
        assert_eq!(crc32(b"123456789"), 0xcbf43926);
        assert_eq!(adler32(b"Wikipedia"), 0x11e60398);
    }

    #[test]
    fn splits_entries() {
        assert_eq!(split(":1.5"), (":1.5".into(), "/StatusNotifierItem".into()));
        assert_eq!(split(":1.5/org/x/Item"), (":1.5".into(), "/org/x/Item".into()));
    }

    #[test]
    fn png_has_a_header() {
        let file = png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]);

        assert_eq!(&file[1..4], b"PNG");
        assert_eq!(&file[12..16], b"IHDR");
    }

    #[test]
    fn prefers_vectors_and_avoids_symbolic() {
        let svg = score(Path::new("/i/hicolor/scalable/apps/a.svg"));
        let png = score(Path::new("/i/hicolor/48x48/apps/a.png"));
        let symbolic = score(Path::new("/i/x/scalable/status/a-symbolic.svg"));

        assert!(svg < png && png < symbolic);
    }

    #[test]
    fn cleans_mnemonics() {
        assert_eq!(clean("_Abrir"), "Abrir");
        assert_eq!(clean("Ver__tudo"), "Ver_tudo");
    }

    #[test]
    fn width_grows_with_items() {
        assert_eq!(width_of(0), 0.0);
        assert!(width_of(3) > width_of(2));
    }
}
