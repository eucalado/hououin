// um pânico numa thread de serviço só mata aquela thread: o resto do shell segue desenhando e
// ninguém fica sabendo. O gancho grava cada pânico (thread, lugar, mensagem) em
// no registro do hououin (log.rs), além de continuar escrevendo no terminal como antes.
use std::panic::{self, PanicHookInfo};

// a mensagem do pânico, que vem como texto fixo ou como String
fn message(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();

    payload
        .downcast_ref::<&str>()
        .map(|text| text.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| String::from("(sem mensagem)"))
}

fn entry(info: &PanicHookInfo<'_>) -> String {
    let thread = std::thread::current();
    let place = info.location().map_or_else(|| String::from("?"), |at| format!("{}:{}", at.file(), at.line()));

    format!("thread {:?} em {place}: {}", thread.name().unwrap_or("sem nome"), message(info))
}

// chamada uma vez, no começo do main
pub fn install() {
    let previous = panic::take_hook();

    panic::set_hook(Box::new(move |info| {
        crate::log::panic(&entry(info));

        previous(info);
    }));
}
