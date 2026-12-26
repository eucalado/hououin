// volumes pelo `pactl` (PipeWire ou PulseAudio): geral e por aplicativo
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use amane::Service;

use crate::json::Json;
use crate::state;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    // alto-falante e o que toca nele
    Sink,
    SinkInput,
    // microfone e quem está gravando
    Source,
    SourceOutput,
}

impl Kind {
    fn command(self) -> &'static str {
        match self {
            Kind::Sink => "sink",
            Kind::SinkInput => "sink-input",
            Kind::Source => "source",
            Kind::SourceOutput => "source-output",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub kind: Kind,
    pub index: u32,
    pub name: String,
    pub volume: u8,
    pub muted: bool,
}

// um microfone ou outra entrada de áudio da máquina
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub name: String,
    pub description: String,
    pub default: bool,
}

#[derive(Default)]
pub struct Mixer {
    // todas as entradas (os "monitores" das saídas ficam de fora)
    pub sources: Vec<Source>,
    // o primeiro item de cada lista é o geral, quando existe
    pub output: Vec<Channel>,
    pub input: Vec<Channel>,
    // o nome do dispositivo da saída padrão ("Fones", "HDMI"), para o aviso de volume
    pub device: String,
}

impl Mixer {
    pub fn master(&self) -> Option<&Channel> {
        self.output.first().filter(|c| c.kind == Kind::Sink)
    }
}

impl Service for Mixer {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {
        // o pactl saiu (servidor reiniciando?): tenta de novo, esperando mais a cada falha seguida
        crate::resilient::forever(Duration::from_secs(1), Duration::from_secs(30), || {
            refresh();
            follow();
        })
    }
}

// relê tudo sempre que o servidor de áudio avisa uma mudança
fn follow() {
    let child = Command::new("pactl")
        .arg("subscribe")
        .env("LC_ALL", "C")
        .stdout(Stdio::piped())
        .spawn();

    let Ok(mut child) = child else {
        crate::log::warn("mixer", "não encontrei o pactl");
        return;
    };

    let Some(stdout) = child.stdout.take() else {
        return;
    };

    let (changed, changes) = mpsc::channel();

    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if matters(&line) && changed.send(()).is_err() {
                break;
            }
        }
    });

    while changes.recv().is_ok() {
        // junta uma rajada de eventos numa leitura só
        thread::sleep(Duration::from_millis(60));
        while changes.try_recv().is_ok() {}

        refresh();
    }

    let _ = child.wait();
}

// eventos de "client" ficam de fora: as nossas próprias consultas geram esses
fn matters(line: &str) -> bool {
    [" on sink ", " on sink-input ", " on source ", " on source-output ", " on server "]
        .iter()
        .any(|facility| line.contains(facility))
}

fn pactl(arguments: &[&str]) -> String {
    // um pactl que não responde não pode prender o serviço
    crate::resilient::output(
        Command::new("pactl")
            .args(arguments)
            // com vírgula decimal o JSON sai inválido
            .env_remove("LC_ALL")
            .env("LC_NUMERIC", "C"),
        Duration::from_secs(5),
    )
    .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
    .unwrap_or_default()
}

fn list(kind: Kind) -> Vec<Json> {
    let plural = format!("{}s", kind.command());

    match Json::parse(&pactl(&["-f", "json", "list", &plural])) {
        Some(Json::List(entries)) => entries,
        _ => Vec::new(),
    }
}

fn side(device: Kind, streams: Kind, default: &str) -> Vec<Channel> {
    let master = list(device)
        .iter()
        .find(|entry| entry.get("name").and_then(Json::text) == Some(default))
        .and_then(|entry| channel(entry, device, String::from("Geral")));

    let apps = list(streams).iter().filter_map(|entry| stream(entry, streams)).collect::<Vec<_>>();

    master.into_iter().chain(apps).collect()
}

fn stream(entry: &Json, kind: Kind) -> Option<Channel> {
    let property = |key| entry.get("properties")?.get(key)?.text();

    // medidores de nível de outros mixers não são "aplicativos gravando"
    if property("media.name") == Some("Peak detect") {
        return None;
    }

    let name = property("application.name")
        .or_else(|| property("application.process.binary"))
        .or_else(|| property("media.name"))
        .unwrap_or("Aplicativo");

    channel(entry, kind, name.to_string())
}

fn channel(entry: &Json, kind: Kind, name: String) -> Option<Channel> {
    // a média dos canais (esquerdo, direito...)
    let Json::Object(channels) = entry.get("volume")? else {
        return None;
    };

    let percents: Vec<u32> = channels
        .iter()
        .filter_map(|(_, c)| c.get("value_percent")?.text()?.trim_end_matches('%').trim().parse().ok())
        .collect();

    let volume = percents.iter().sum::<u32>() / percents.len().max(1) as u32;

    Some(Channel {
        kind,
        index: entry.get("index")?.number()? as u32,
        name,
        volume: volume.min(255) as u8,
        muted: entry.get("mute").is_some_and(Json::is_true),
    })
}

fn refresh() {
    let default_sink = pactl(&["get-default-sink"]);
    let output = side(Kind::Sink, Kind::SinkInput, &default_sink);

    let device = list(Kind::Sink)
        .iter()
        .find(|entry| entry.get("name").and_then(Json::text) == Some(default_sink.as_str()))
        .and_then(|entry| entry.get("description").and_then(Json::text))
        .unwrap_or_default()
        .to_string();
    let default_source = pactl(&["get-default-source"]);
    let input = side(Kind::Source, Kind::SourceOutput, &default_source);

    let sources: Vec<Source> = list(Kind::Source)
        .iter()
        .filter_map(|entry| {
            let name = entry.get("name")?.text()?;

            if name.ends_with(".monitor") {
                return None;
            }

            let description = entry.get("description").and_then(Json::text).unwrap_or(name);

            Some(Source {
                name: name.to_string(),
                description: description.to_string(),
                default: name == default_source,
            })
        })
        .collect();

    {
        let mixer = Mixer::read();

        if mixer.output == output && mixer.input == input && mixer.sources == sources && mixer.device == device {
            return;
        }
    }

    // só avisa se o mesmo dispositivo mudou; trocar de saída não conta
    let before = Mixer::read().master().map(|c| (c.index, c.volume, c.muted));
    let mic = |mixer: &Mixer| mixer.input.first().filter(|c| c.kind == Kind::Source).map(|c| (c.index, c.muted));
    let mic_before = mic(&Mixer::read());

    let after = {
        let mut mixer = Mixer::write();

        mixer.output = output;
        mixer.input = input;
        mixer.sources = sources;
        mixer.device = device;
        mixer.master().map(|c| (c.index, c.volume, c.muted))
    };

    let mic_after = mic(&Mixer::read());

    // o microfone padrão mudou de estado (por qualquer programa ou tecla)
    if let (Some(before), Some(after)) = (mic_before, mic_after)
        && before.0 == after.0
        && before.1 != after.1
    {
        state::mic_changed(after.1);
    }

    // trocar a saída padrão também avisa, com o nome do dispositivo novo
    if let (Some(before), Some(after)) = (before, after)
        && before.0 != after.0
    {
        let name = Mixer::read().device.clone();

        state::osd(state::Osd::Output(name));
    }

    // o write já foi solto antes de mexer no estado da pill
    if let (Some(before), Some(after)) = (before, after)
        && before.0 == after.0
        && before != after
    {
        state::volume_changed(after.1, after.2);
    }
}

// escolhe a entrada padrão (o servidor avisa a mudança e a lista se atualiza)
pub fn set_default_source(name: String) {
    thread::spawn(move || {
        pactl(&["set-default-source", &name]);
    });
}

enum Change {
    Volume(u8),
    ToggleMute,
}

type Request = (Kind, u32, Change);

// uma fila só: ao arrastar, só o valor mais novo de cada canal é enviado
fn queue() -> &'static Sender<Request> {
    static QUEUE: OnceLock<Sender<Request>> = OnceLock::new();

    QUEUE.get_or_init(|| {
        let (sender, requests) = mpsc::channel::<Request>();

        thread::spawn(move || {
            while let Ok(first) = requests.recv() {
                let mut pending = vec![first];

                for next in requests.try_iter() {
                    pending.retain(|(kind, index, change)| {
                        !(matches!((change, &next.2), (Change::Volume(_), Change::Volume(_)))
                            && (*kind, *index) == (next.0, next.1))
                    });
                    pending.push(next);
                }

                for (kind, index, change) in pending {
                    apply(kind, index, change);
                }
            }
        });

        sender
    })
}

fn apply(kind: Kind, index: u32, change: Change) {
    let index = index.to_string();

    match change {
        Change::Volume(volume) => pactl(&[
            &format!("set-{}-volume", kind.command()),
            &index,
            &format!("{volume}%"),
        ]),
        Change::ToggleMute => pactl(&[&format!("set-{}-mute", kind.command()), &index, "toggle"]),
    };
}

// muda na tela na hora; o servidor confirma logo depois
fn change_local(kind: Kind, index: u32, edit: impl Fn(&mut Channel)) {
    let mut mixer = Mixer::write();
    let mixer = &mut *mixer;

    mixer
        .output
        .iter_mut()
        .chain(mixer.input.iter_mut())
        .filter(|c| c.kind == kind && c.index == index)
        .for_each(edit);
}

pub fn set_volume(kind: Kind, index: u32, volume: u8) {
    let volume = volume.min(100);

    change_local(kind, index, |c| c.volume = volume);

    let _ = queue().send((kind, index, Change::Volume(volume)));
}

pub fn toggle_mute(kind: Kind, index: u32) {
    change_local(kind, index, |c| c.muted = !c.muted);

    let _ = queue().send((kind, index, Change::ToggleMute));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_stream() {
        let entry = Json::parse(
            r#"{"index":7,"mute":false,"volume":{"front-left":{"value_percent":"40%"},
            "front-right":{"value_percent":" 60%"}},"properties":{"application.name":"Brave"}}"#,
        )
        .unwrap();

        let channel = stream(&entry, Kind::SinkInput).unwrap();

        assert_eq!((channel.name.as_str(), channel.volume, channel.index), ("Brave", 50, 7));
    }

    #[test]
    fn ignores_client_events() {
        assert!(matters("Event 'change' on sink-input #4"));
        assert!(!matters("Event 'new' on client #9"));
    }
}
