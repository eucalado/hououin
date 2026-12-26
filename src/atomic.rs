// gravar um arquivo sem nunca deixá-lo pela metade: o texto vai para um arquivo ao lado,
// é forçado ao disco e só então renomeado por cima do original. Uma queda de energia ou um
// disco cheio no meio deixa o arquivo de antes intacto (o rename é atômico na mesma pasta).
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub fn write(path: &Path, text: &str) -> io::Result<()> {
    commit(path, &path.with_extension("parcial"), text.as_bytes())
}

// o mesmo para bytes de um cache que várias threads podem gravar ao mesmo tempo: cada gravação usa o seu
// próprio arquivo parcial, para uma não pisar na outra antes do rename
pub fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let tag = format!("{}-{}.parcial", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed));

    commit(path, &path.with_extension(tag), bytes)
}

fn commit(path: &Path, partial: &Path, bytes: &[u8]) -> io::Result<()> {
    let written = File::create(partial).and_then(|mut file| {
        file.write_all(bytes)?;
        // sem isto o rename pode chegar ao disco antes dos dados
        file.sync_all()
    });

    // se algo falhou o arquivo de antes continua valendo; o resto some
    let done = written.and_then(|()| fs::rename(partial, path));

    if done.is_err() {
        let _ = fs::remove_file(partial);
    }

    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_the_file_and_leaves_nothing_behind() {
        let folder = std::env::temp_dir().join(format!("hououin-atomic-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();

        let path = folder.join("settings");

        write(&path, "a=1\n").unwrap();
        write(&path, "a=2\n").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "a=2\n");
        assert!(!folder.join("settings.parcial").exists());

        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn binary_writes_replace_the_file_and_leave_no_partial_behind() {
        let folder = std::env::temp_dir().join(format!("hououin-atomic-bytes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();

        let path = folder.join("icone.png");

        write_bytes(&path, &[0x89, b'P', 0, 255]).unwrap();
        write_bytes(&path, &[1, 2, 3]).unwrap();

        assert_eq!(fs::read(&path).unwrap(), [1, 2, 3]);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);

        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let folder = std::env::temp_dir().join(format!("hououin-atomic-fail-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();

        let path = folder.join("settings");

        write(&path, "a=1\n").unwrap();

        // uma pasta no lugar do arquivo parcial faz a gravação falhar
        fs::create_dir(folder.join("settings.parcial")).unwrap();

        assert!(write(&path, "a=2\n").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "a=1\n");

        let _ = fs::remove_dir_all(&folder);
    }
}
