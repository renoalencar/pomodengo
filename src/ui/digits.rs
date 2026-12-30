//! Dígitos próprios, em grade de 5×7: em fonte pixelada pronta, "2" e "5" se confundiam.
use gpui::*;

const GLYPHS: [[u8; 7]; 10] = [
    [0b01110, 0b11011, 0b11011, 0b11011, 0b11011, 0b11011, 0b01110],
    [0b00110, 0b01110, 0b00110, 0b00110, 0b00110, 0b00110, 0b01111],
    [0b11110, 0b00011, 0b00011, 0b01110, 0b11000, 0b11000, 0b11111],
    [0b11110, 0b00011, 0b00011, 0b01110, 0b00011, 0b00011, 0b11110],
    [0b11011, 0b11011, 0b11011, 0b11111, 0b00011, 0b00011, 0b00011],
    [0b11111, 0b11000, 0b11110, 0b00011, 0b00011, 0b11011, 0b01110],
    [0b01110, 0b11000, 0b11000, 0b11110, 0b11011, 0b11011, 0b01110],
    [0b11111, 0b00011, 0b00011, 0b00110, 0b00110, 0b01100, 0b01100],
    [0b01110, 0b11011, 0b11011, 0b01110, 0b11011, 0b11011, 0b01110],
    [0b01110, 0b11011, 0b11011, 0b01111, 0b00011, 0b00011, 0b01110],
];
const COLON: [u8; 7] = [0, 1, 1, 0, 1, 1, 0];
const PAW: [u16; 8] = [0b001101100, 0b001101100, 0b110000011, 0b110111011, 0b001111100, 0b011111110, 0b011111110, 0b001101100];

pub fn clock(ms: i64) -> String {
    let t = ((ms + 999) / 1000).max(0);
    match t / 3600 {
        0 => format!("{:02}:{:02}", t / 60, t % 60),
        h => format!("{h}:{:02}:{:02}", t / 60 % 60, t % 60),
    }
}
fn width(c: char) -> f32 {
    if c == ':' { 1. } else { 5. }
}

/// `unit` = tamanho, na tela, de um pixel do dígito.
pub fn digits(text: String, unit: f32, color: Hsla) -> impl IntoElement {
    let w = text.chars().map(|c| width(c) + 1.).sum::<f32>() - 1.;
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let mut x = 0.;
            for c in text.chars() {
                let rows = c.to_digit(10).map_or(&COLON, |d| &GLYPHS[d as usize]);
                bitmap(b.origin, x, unit, width(c) as u32, rows.iter().map(|r| *r as u32), color, window);
                x += width(c) + 1.;
            }
        },
    )
    .flex_none()
    .w(px(w * unit))
    .h(px(7. * unit))
}
pub fn paw(unit: f32, color: Hsla) -> impl IntoElement {
    canvas(|_, _, _| (), move |b, _, window, _| bitmap(b.origin, 0., unit, 9, PAW.iter().map(|r| *r as u32), color, window))
        .flex_none()
        .w(px(9. * unit))
        .h(px(8. * unit))
}
/// Pinta cada sequência de pixels acesos de uma linha como um retângulo só.
fn bitmap(o: Point<Pixels>, x0: f32, unit: f32, w: u32, rows: impl Iterator<Item = u32>, color: Hsla, window: &mut Window) {
    for (y, row) in rows.enumerate() {
        let on = |x: u32| x < w && row >> (w - 1 - x) & 1 == 1;
        let mut x = 0;
        while x < w {
            let from = x;
            while on(x) {
                x += 1;
            }
            if x > from {
                let at = o + point(px((x0 + from as f32) * unit), px(y as f32 * unit));
                window.paint_quad(fill(Bounds::new(at, size(px((x - from) as f32 * unit), px(unit))), color));
            }
            x += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn clock_rounds_up_and_shows_hours_when_needed() {
        assert_eq!([0, 1, 1000, 59_001, 1_500_000, 3_600_000].map(super::clock), ["00:00", "00:01", "00:01", "01:00", "25:00", "1:00:00"]);
    }
}
