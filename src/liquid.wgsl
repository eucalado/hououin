// líquido: até 8 retângulos arredondados que se fundem uns nos outros, com sombra e um fio de borda
// (adaptado do shader "liquid" do suzuha; aqui a borda da tela não entra na fusão)

// quanto o ponto está fora do retângulo arredondado, negativo dentro
fn rounded_rectangle(point: vec2<f32>, rect: vec4<f32>, radius: f32) -> f32 {
    let half = rect.zw * 0.5;
    let center = rect.xy + half;

    let safe_radius = min(radius, min(half.x, half.y));

    let offset = abs(point - center) - half + safe_radius;

    let inside = min(max(offset.x, offset.y), 0.0);
    let outside = length(max(offset, vec2<f32>(0.0)));

    return inside + outside - safe_radius;
}

// como min(), mas as duas formas escorrem uma para dentro da outra perto de onde se encontram;
// onde as bordas são paralelas (coincidem) não há o que emendar, e a fusão incharia a forma:
// só nos cantos, onde as bordas se cruzam, o raio vale por inteiro
fn smooth_union(first: f32, second: f32, radius: f32, parallel: f32) -> f32 {
    let safe_radius = max(radius * (1.0 - parallel), 0.001);

    let blend = clamp(0.5 + 0.5 * (second - first) / safe_radius, 0.0, 1.0);

    return mix(second, first, blend) - safe_radius * blend * (1.0 - blend);
}

// 1 quando as bordas de duas formas correm na mesma direção, 0 quando se cruzam
fn parallel(first: f32, second: f32, first_gradient: vec2<f32>, second_gradient: vec2<f32>) -> f32 {
    let along = dot(first_gradient, second_gradient)
        / max(length(first_gradient) * length(second_gradient), 0.000001);

    return smoothstep(0.9, 0.995, along);
}

/*
 * os valores, uma linha de quatro cada, como o liquid.rs escreve:
 * 0 a cor, 1 distância de fusão e quantidade de blobs,
 * 2 a 9 os blobs (x, y, largura, altura), 10 e 11 os raios,
 * 12 sombra (opacidade, desfoque, deslocamento), 13 a cor da borda,
 * 14 relevo (degradê, brilho do contorno)
 */
@fragment
fn main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let color = values[0];

    let connection = values[1].x;
    let count = u32(values[1].y);

    let point = uv * size;

    let shadow_opacity = values[12].x;
    let shadow_blur = values[12].y;
    let shadow_point = point - vec2<f32>(0.0, values[12].z);

    var distance = 1e6;
    var shadow_distance = 1e6;

    for (var index = 0u; index < count; index++) {
        let radius = values[10u + index / 4u][index % 4u];

        let blob = rounded_rectangle(point, values[2u + index], radius);

        distance = smooth_union(distance, blob, connection, parallel(distance, blob, vec2<f32>(dpdx(distance), dpdy(distance)), vec2<f32>(dpdx(blob), dpdy(blob))));

        let shadow_blob = rounded_rectangle(shadow_point, values[2u + index], radius);

        shadow_distance = smooth_union(shadow_distance, shadow_blob, connection, parallel(shadow_distance, shadow_blob, vec2<f32>(dpdx(shadow_distance), dpdy(shadow_distance)), vec2<f32>(dpdx(shadow_blob), dpdy(shadow_blob))));
    }

    // cerca de um pixel de borda suave, em qualquer escala
    let softness = max(fwidth(distance), 0.001);

    let coverage = 1.0 - smoothstep(-softness, softness, distance);

    let shade = 1.0 - smoothstep(-shadow_blur, shadow_blur, shadow_distance);

    // o fio de borda: o último pixel de dentro da forma
    let border = values[13];
    let ring = clamp(1.0 + distance, 0.0, 1.0) * border.a;

    let fill_color = mix(color.rgb, border.rgb, ring);
    let fill_alpha = mix(color.a, max(color.a, border.a), ring);

    // o líquido por cima da sombra preta
    let liquid_alpha = fill_alpha * coverage;
    let shadow_alpha = shadow_opacity * shade * (1.0 - liquid_alpha);

    let alpha = liquid_alpha + shadow_alpha;

    if alpha <= 0.0 {
        return vec4<f32>(0.0);
    }

    return vec4<f32>(fill_color * liquid_alpha / alpha, alpha);
}
