//! Desenho dos pets e dos efeitos, na grade dos próprios pixels, como em um jogo antigo.

use super::sprites::{Shared, Tile};
use crate::pets::Move;
use crate::pets::world::{PUFF_SECS, World};
use gpui::*;

/// Pixels do monitor por pixel de arte: sempre um número inteiro, para nada borrar.
pub fn dots(zoom: f32, window: &Window) -> u32 {
    (zoom * window.scale_factor()).round().max(1.) as u32
}

/// O que aparece em cena, em coordenadas da área de desenho.
pub enum Item {
    Pet { who: String, mv: Move, secs: f32, flip: bool, still: bool },
    Fx { name: &'static str, frame: u32, fade: u8 },
}
pub struct Placed {
    pub item: Item,
    pub x: f32,
    pub y: f32,
    /// Quem está mais à frente é desenhado por último.
    pub depth: f32,
}

pub fn paint(mut items: Vec<Placed>, n: u32, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    items.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    let shared = cx.global::<Shared>().0.clone();
    let mut sprites = shared.borrow_mut();
    let sf = window.scale_factor();
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for p in items {
            let tile = match &p.item {
                Item::Pet { who, mv, secs, flip, still } => {
                    let f = if *still { 0 } else { sprites.frame_at(who, *mv, *secs) };
                    sprites.pet(who, *mv, f, *flip, n)
                }
                Item::Fx { name, frame, fade } => sprites.fx(name, *frame, *fade, n),
            };
            let Some(t) = tile else { continue };
            let snap = |v: f32| (v * sf / n as f32).round() * n as f32;
            tile_at(&t, bounds.origin, snap(p.x), snap(p.y), window);
        }
    });
    sprites.sweep(window, cx);
}
/// `(x, y)` = ponto de apoio, em pixels do monitor a partir de `origin`.
fn tile_at(t: &Tile, origin: Point<Pixels>, x: f32, y: f32, window: &mut Window) {
    let sf = window.scale_factor();
    let base = |v: Pixels| (f32::from(v) * sf).round();
    let at = point(px((base(origin.x) + x + t.x as f32) / sf), px((base(origin.y) + y + t.y as f32) / sf));
    let b = Bounds::new(at, size(px(t.w as f32 / sf), px(t.h as f32 / sf)));
    let _ = window.paint_image(b, b, Corners::default(), t.img.clone(), 0, false);
}

/// Rosto do pet, para o botão de escolha.
pub fn face(who: &'static str, gray: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, cx| {
            let n = dots(1., window);
            let sf = window.scale_factor();
            let t = cx.global::<Shared>().0.borrow_mut().face(who, n);
            if let Some(t) = t {
                let at = b.origin + point(px(t.x as f32 / sf), px(t.y as f32 / sf));
                let r = Bounds::new(at, size(px(t.w as f32 / sf), px(t.h as f32 / sf)));
                let _ = window.paint_image(r, r, Corners::default(), t.img.clone(), 0, gray);
            }
        },
    )
    .w(px(44.))
    .h(px(38.))
}

/// Tudo o que o mundo da pausa mostra neste instante.
pub fn scene(w: &World) -> Vec<Placed> {
    let mut out = vec![];
    for p in w.pets.iter().filter(|p| !p.hidden) {
        out.push(Placed { item: Item::Pet { who: p.who.clone(), mv: p.mv, secs: w.t - p.since, flip: p.dir < 0., still: false }, x: p.x, y: p.y, depth: p.y });
    }
    let fx = |name, fps: f32| Item::Fx { name, frame: (w.t * fps) as u32, fade: 0 };
    if let Some(b) = w.ball {
        out.push(Placed { item: if b.vx.abs() > 5. * w.z { fx("ball", 8.) } else { fx("ball", 0.) }, x: b.x, y: b.y - b.h, depth: b.y });
    }
    if let Some((x, y)) = w.cloud {
        out.push(Placed { item: fx("cloud", 7.), x, y, depth: y });
    }
    if let Some((x, y)) = w.moth {
        out.push(Placed { item: fx("moth", 9.), x, y, depth: 9000. });
    }
    out.extend(w.puffs.iter().map(|p| puff(p.name, p.x, p.y, w.t - p.born)));
    out
}
/// Símbolo subindo da cabeça, em passos, como nos jogos de época.
pub fn puff(name: &'static str, x: f32, y: f32, age: f32) -> Placed {
    let k = ((age / PUFF_SECS) * 12.).floor() / 12.;
    let alpha = if k < 0.15 {
        k / 0.15
    } else if k > 0.65 {
        (1. - k) / 0.35
    } else {
        1.
    };
    Placed { item: Item::Fx { name, frame: 0, fade: 4 - (alpha.clamp(0., 1.) * 4.).round() as u8 }, x, y: y - 34. * k, depth: 9500. }
}
