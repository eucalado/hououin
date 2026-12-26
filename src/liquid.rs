// o shader "liquid" (adaptado do suzuha): a pílula e o painel são desenhados como gotas que
// escorrem uma para dentro da outra, com sombra suave e um fio de borda
use std::fs;
use std::path::PathBuf;

use amane::{Color, Parent, Rectangle};

const SOURCE: &str = include_str!("liquid.wgsl");

// o shader tem lugar para estas gotas
const MAX_BLOBS: usize = 8;

const SHADOW_OPACITY: f32 = 0.28;
const SHADOW_BLUR: f32 = 10.0;
const SHADOW_OFFSET: f32 = 4.0;

#[derive(Debug, Clone, Copy)]
pub struct Blob {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

fn path() -> PathBuf {
    crate::paths::cache().unwrap_or_else(|| PathBuf::from("/tmp/hououin")).join("liquid.wgsl")
}

// o amane lê o shader de um arquivo: ele é gravado antes da primeira tela
pub fn install() {
    let path = path();

    if fs::read_to_string(&path).is_ok_and(|current| current == SOURCE) {
        return;
    }

    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    if let Err(error) = fs::write(&path, SOURCE) {
        crate::log::error("liquid", format!("não consegui gravar o shader em {}: {error}", path.display()));
    }
}

fn channels(color: Color) -> [f32; 4] {
    [
        f32::from(color.red()) / 255.0,
        f32::from(color.green()) / 255.0,
        f32::from(color.blue()) / 255.0,
        f32::from(color.alpha()) / 255.0,
    ]
}

// uma superfície que ocupa o pai e desenha as gotas fundidas; `connection` é a distância de fusão
pub fn surface(color: Color, border: Color, blobs: &[Blob], connection: f32) -> Rectangle {
    let blobs = &blobs[..blobs.len().min(MAX_BLOBS)];

    let mut values = vec![channels(color), [connection, blobs.len() as f32, 0.0, 0.0]];
    let mut radii = [[0.0; 4]; 2];

    for index in 0..MAX_BLOBS {
        match blobs.get(index) {
            Some(blob) => {
                values.push([blob.x, blob.y, blob.width, blob.height]);
                radii[index / 4][index % 4] = blob.radius;
            }
            None => values.push([0.0; 4]),
        }
    }

    values.extend(radii);
    values.push([SHADOW_OPACITY, SHADOW_BLUR, SHADOW_OFFSET, 0.0]);
    values.push(channels(border));

    Rectangle::new()
        .width(Parent)
        .height(Parent)
        .shader(path())
        .shader_values(values)
}
