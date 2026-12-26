// achar o arquivo do ícone: tema, pixmaps e PNG
use super::*;

pub fn find_icon(name: &str, theme_path: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }

    if name.starts_with('/') {
        return Path::new(name).is_file().then(|| PathBuf::from(name));
    }

    let home = env::var("HOME").unwrap_or_default();

    let mut roots: Vec<PathBuf> = Vec::new();

    if !theme_path.is_empty() {
        roots.push(PathBuf::from(theme_path));
    }

    roots.extend([
        PathBuf::from(format!("{home}/.local/share/icons")),
        PathBuf::from(format!("{home}/.icons")),
        PathBuf::from("/usr/share/icons"),
        PathBuf::from("/var/lib/flatpak/exports/share/icons"),
        PathBuf::from("/usr/share/pixmaps"),
    ]);

    let mut best: Option<(i32, PathBuf)> = None;

    // o item pediu uma pasta própria: ela vale primeiro
    if !theme_path.is_empty() {
        search(&PathBuf::from(theme_path), name, 0, &mut best);
    }

    // depois o tema de ícones do usuário e os que ele herda, na ordem: o primeiro que tem o ícone vence
    if best.is_none() {
        'themes: for theme in crate::icons::theme_chain() {
            for root in &roots {
                search(&root.join(&theme), name, 0, &mut best);

                if best.is_some() {
                    break 'themes;
                }
            }
        }
    }

    // sem tema que o tenha: o melhor de qualquer lugar, como antes
    if best.is_none() {
        for root in roots {
            search(&root, name, 0, &mut best);
        }
    }

    best.map(|(_, path)| path)
}

pub(super) fn search(folder: &Path, name: &str, depth: u32, best: &mut Option<(i32, PathBuf)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            if depth < 5 {
                search(&path, name, depth + 1, best);
            }

            continue;
        }

        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("");

        if stem != name || !matches!(extension, "png" | "svg") {
            continue;
        }

        let score = score(&path);

        if best.as_ref().is_none_or(|(current, _)| score < *current) {
            *best = Some((score, path));
        }
    }
}

// menor é melhor: vetor, ou o tamanho mais perto de 32
pub(super) fn score(path: &Path) -> i32 {
    let text = path.to_string_lossy();

    let size = if text.contains("scalable") || text.ends_with(".svg") {
        0
    } else {
        text.split('/')
            .find_map(|part| part.split('x').next()?.parse::<i32>().ok().filter(|_| part.contains('x')))
            .map_or(50, |size| (size - 32).abs() + 1)
    };

    let symbolic = if text.contains("symbolic") { 1000 } else { 0 };

    size + symbolic
}

// onde ficam os PNGs feitos dos pixmaps; a poda de `cache::sweep` também olha aqui
pub fn cache_folder() -> Option<PathBuf> {
    Some(crate::paths::cache()?.join("tray"))
}

// IconPixmap é uma lista de (largura, altura, bytes ARGB); vira um PNG no cache
pub(super) fn pixmap(value: &Value) -> Option<PathBuf> {
    let (width, height, data) = value
        .list()
        .iter()
        .filter_map(|entry| {
            let fields = entry.list();

            let width = fields.first()?.number() as u32;
            let height = fields.get(1)?.number() as u32;
            let bytes: Vec<u8> = fields.get(2)?.list().iter().map(|b| b.number() as u8).collect();

            (width > 0 && height > 0 && bytes.len() == (width * height * 4) as usize)
                .then_some((width, height, bytes))
        })
        .max_by_key(|(width, _, _)| *width)?;

    // de ARGB para RGBA
    let rgba: Vec<u8> = data
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[1], pixel[2], pixel[3], pixel[0]])
        .collect();

    let mut hash: u64 = 0xcbf29ce484222325;

    for byte in &rgba {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }

    let folder = cache_folder()?;
    let path = folder.join(format!("{hash:016x}-{width}x{height}.png"));

    if path.is_file() {
        // o que está em uso não envelhece para a poda
        crate::cache::used(&path);
    } else {
        fs::create_dir_all(&folder).ok()?;
        // gravado de uma vez: uma queda no meio não deixa um PNG pela metade que a próxima execução aceitaria
        crate::atomic::write_bytes(&path, &png(width, height, &rgba)).ok()?;
    }

    Some(path)
}

// PNG sem compressão (blocos "stored"): simples e sem depender de outra biblioteca
pub(super) fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(rgba.len() + height as usize);

    for row in rgba.chunks_exact(width as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }

    let mut zlib = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65535).peekable();

    while let Some(block) = blocks.next() {
        zlib.push(u8::from(blocks.peek().is_none()));
        zlib.extend_from_slice(&(block.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(block);
    }

    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut header = Vec::new();

    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);

    let mut file = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

    for (kind, data) in [(b"IHDR", header.as_slice()), (b"IDAT", &zlib), (b"IEND", &[])] {
        file.extend_from_slice(&(data.len() as u32).to_be_bytes());

        let mut body = kind.to_vec();

        body.extend_from_slice(data);
        file.extend_from_slice(&body);
        file.extend_from_slice(&crc32(&body).to_be_bytes());
    }

    file
}

pub(super) fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);

    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }

    (b << 16) | a
}

pub(super) fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;

    for byte in data {
        crc ^= u32::from(*byte);

        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb88320 } else { crc >> 1 };
        }
    }

    !crc
}
