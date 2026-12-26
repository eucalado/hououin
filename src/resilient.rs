// peças para os serviços não travarem nem insistirem à toa: comandos com prazo e tentativa com espera crescente
use std::io::{Read, Write};
use std::process::{Command, Output, Stdio};
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

// roda o comando e espera até `timeout`; passado o prazo mata o processo e devolve `None`.
// A saída é lida numa thread à parte, senão um comando que escreve muito travaria no pipe cheio.
pub fn output(command: &mut Command, timeout: Duration) -> Option<Output> {
    run(command, None, timeout)
}

// o mesmo, mandando `input` na entrada do comando (uma senha, por exemplo, que assim não
// aparece na lista de processos) e devolvendo também o que ele escreveu no stderr
pub fn run(command: &mut Command, input: Option<&[u8]>, timeout: Duration) -> Option<Output> {
    let mut child = command
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;

    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        // um comando que não lê a entrada não pode travar quem escreve
        let _ = stdin.write_all(input);
    }

    let mut stdout = child.stdout.take()?;
    let mut stderr = child.stderr.take()?;

    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });

    let errors = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        bytes
    });

    let started = Instant::now();

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();

                break None;
            }
        }
    };

    let stdout = reader.join().unwrap_or_default();
    let stderr = errors.join().unwrap_or_default();

    Some(Output { status: status?, stdout, stderr })
}

// a espera entre tentativas: começa curta, dobra a cada falha até o teto e volta ao começo
// quando a conexão durou o bastante para se considerar saudável
pub struct Backoff {
    first: Duration,
    ceiling: Duration,
    healthy: Duration,
    next: Duration,
}

impl Backoff {
    pub fn new(first: Duration, ceiling: Duration) -> Self {
        Self { first, ceiling, healthy: Duration::from_secs(10), next: first }
    }

    // quanto esperar agora, dado quanto tempo a última tentativa durou
    pub fn delay(&mut self, lasted: Duration) -> Duration {
        if lasted >= self.healthy {
            self.next = self.first;
        }

        let wait = self.next;

        self.next = (self.next * 2).min(self.ceiling);

        wait
    }

    // dorme a espera calculada
    pub fn pause(&mut self, lasted: Duration) {
        thread::sleep(self.delay(lasted));
    }
}

// trava o Mutex mesmo que outra thread tenha entrado em pânico segurando-o: os dados são
// só listas e textos, e um `unwrap` aqui derrubaria também todas as threads que vêm depois
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// roda `work` sem deixar um pânico matar a thread; `None` quando houve pânico (o gancho de
// src/panics.rs já o registrou)
pub fn guarded<T>(work: impl FnOnce() -> T) -> Option<T> {
    panic::catch_unwind(AssertUnwindSafe(work)).ok()
}

// repete `attempt` para sempre, com espera crescente entre uma e outra; um pânico dentro dela
// conta como uma tentativa que falhou, e a próxima vem depois da espera
pub fn forever(first: Duration, ceiling: Duration, mut attempt: impl FnMut()) -> ! {
    let mut backoff = Backoff::new(first, ceiling);

    loop {
        let started = Instant::now();

        let _ = guarded(&mut attempt);

        backoff.pause(started.elapsed());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_survives_a_poisoned_mutex() {
        let mutex = std::sync::Arc::new(Mutex::new(5));
        let other = mutex.clone();

        let _ = thread::spawn(move || {
            let _guard = other.lock().unwrap();
            panic!("de propósito");
        })
        .join();

        assert_eq!(*lock(&mutex), 5);
    }

    #[test]
    fn guarded_catches_a_panic() {
        assert_eq!(guarded(|| 7), Some(7));
        assert_eq!(guarded(|| -> u8 { panic!("de propósito") }), None);
    }

    #[test]
    fn output_returns_what_the_command_printed() {
        let result = output(Command::new("echo").arg("oi"), Duration::from_secs(5)).unwrap();

        assert_eq!(String::from_utf8_lossy(&result.stdout).trim(), "oi");
        assert!(result.status.success());
    }

    #[test]
    fn output_gives_up_on_a_stuck_command() {
        let started = Instant::now();
        let result = output(Command::new("sleep").arg("5"), Duration::from_millis(200));

        assert!(result.is_none());
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn output_handles_a_missing_program() {
        assert!(output(&mut Command::new("hououin-no-such-program"), Duration::from_secs(1)).is_none());
    }

    #[test]
    fn output_handles_large_output() {
        let result = output(Command::new("head").args(["-c", "500000", "/dev/zero"]), Duration::from_secs(5)).unwrap();

        assert_eq!(result.stdout.len(), 500_000);
    }

    #[test]
    fn backoff_doubles_caps_and_recovers() {
        let mut backoff = Backoff::new(Duration::from_secs(1), Duration::from_secs(8));
        let quick = Duration::from_millis(50);

        let waits: Vec<u64> = (0..5).map(|_| backoff.delay(quick).as_secs()).collect();

        assert_eq!(waits, [1, 2, 4, 8, 8]);

        // uma conexão que durou volta a espera ao começo
        assert_eq!(backoff.delay(Duration::from_secs(60)).as_secs(), 1);
        assert_eq!(backoff.delay(quick).as_secs(), 2);
    }
}
