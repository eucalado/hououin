// varredura do hover: a cor de destaque entra da esquerda e a borda da frente é suave
// (no lugar do degradê do vello, que reserva buffers grandes na placa de vídeo)

/*
 * os valores, uma linha de quatro cada, como o hover.rs escreve:
 * 0 a cor do destaque, 1 a cor de fora (a do botão), 2 onde está a frente e o quanto é suave
 */
@fragment
fn main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let color = values[0];
    let outside = values[1];

    let front = values[2].x;
    let soft = max(values[2].y, 0.001);

    let amount = clamp((uv.x - (front - soft)) / soft, 0.0, 1.0);

    return mix(color, outside, amount);
}
