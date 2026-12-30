//! Folhas de sprites prontas para a tela.
//!
//! O GPUI amplia imagens com filtro linear, que borraria a pixel art. Por isso cada quadro é
//! ampliado aqui, repetindo pixels, exatamente no tamanho em que será desenhado. Os quadros são
//! criados quando aparecem pela primeira vez, sem as margens vazias, e os menos usados são descartados.

use crate::pets::{Move, meta};
use crate::settings::PETS;
use gpui::{App, Global, RenderImage, Window};
use image::{AnimationDecoder, Frame, RgbaImage, codecs::gif::GifDecoder, imageops::FilterType};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

const KEEP: usize = 260; // quadros prontos guardados na memória
const FX: [(&str, &[u8]); 7] = [
    ("ball", include_bytes!("../../assets/sprites/ball.png")),
    ("bang", include_bytes!("../../assets/sprites/bang.png")),
    ("cloud", include_bytes!("../../assets/sprites/cloud.png")),
    ("heart", include_bytes!("../../assets/sprites/heart.png")),
    ("moth", include_bytes!("../../assets/sprites/moth.png")),
    ("note", include_bytes!("../../assets/sprites/note.png")),
    ("z", include_bytes!("../../assets/sprites/z.png")),
];
const SHEETS: [(&str, &[u8]); 7] = [
    ("tina", include_bytes!("../../assets/sprites/tina.png")),
    ("kim", include_bytes!("../../assets/sprites/kim.png")),
    ("duque", include_bytes!("../../assets/sprites/duque.png")),
    ("pretinho", include_bytes!("../../assets/sprites/pretinho.png")),
    ("belinha", include_bytes!("../../assets/sprites/belinha.png")),
    ("bob", include_bytes!("../../assets/sprites/bob.png")),
    ("juju", include_bytes!("../../assets/sprites/juju.png")),
];

/// Um quadro pronto e onde ele fica em relação ao ponto de apoio, em pixels do monitor.
#[derive(Clone)]
pub struct Tile {
    pub img: Arc<RenderImage>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
/// Imagem do usuário para uma pose, já decodificada.
struct Custom {
    frames: Vec<(RgbaImage, u32)>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Pet { who: String, mv: Move, frame: usize, flip: bool, n: u32 },
    Face { who: String, n: u32 },
    Fx { name: &'static str, frame: u32, fade: u8, n: u32 },
}

pub struct Sprites {
    sheets: HashMap<String, RgbaImage>,
    custom: HashMap<(String, String), Custom>,
    tiles: HashMap<Key, (Tile, u64)>,
    clock: u64,
}
#[derive(Clone)]
pub struct Shared(pub Rc<RefCell<Sprites>>);
impl Global for Shared {}

pub fn init(cx: &mut App) {
    cx.set_global(Shared(Rc::new(RefCell::new(Sprites { sheets: HashMap::new(), custom: load_custom(), tiles: HashMap::new(), clock: 0 }))));
}
/// Relê a pasta `mascotes`, para as imagens novas aparecerem sem reabrir o app.
pub fn reload(cx: &App) {
    let s = cx.global::<Shared>().0.clone();
    let mut s = s.borrow_mut();
    s.custom = load_custom();
    s.tiles.retain(|k, _| !matches!(k, Key::Pet { .. }));
}

const POSES: [&str; 17] =
    ["sleep", "rest", "sit", "stand", "walk", "run", "play", "hunt", "pounce", "bow", "back", "arch", "beg", "belly", "scared", "groom", "todas"];

/// Imagens próprias em `mascotes/kim/sleep.png` etc. substituem o desenho embutido.
fn load_custom() -> HashMap<(String, String), Custom> {
    let mut out = HashMap::new();
    let dir = crate::paths::data_dir().join("mascotes");
    for who in PETS {
        for pose in POSES {
            for ext in ["webp", "gif", "png", "svg"] {
                let p = dir.join(who).join(format!("{pose}.{ext}"));
                if !std::fs::metadata(&p).is_ok_and(|m| m.len() < 8 << 20) {
                    continue;
                }
                match decode(&p, ext) {
                    Ok(frames) if !frames.is_empty() => {
                        out.insert((who.to_string(), pose.to_string()), Custom { frames });
                        break;
                    }
                    Ok(_) => {}
                    Err(e) => eprintln!("{}: {e}", p.display()),
                }
            }
        }
    }
    out
}
fn decode(p: &std::path::Path, ext: &str) -> image::ImageResult<Vec<(RgbaImage, u32)>> {
    let bytes = std::fs::read(p)?;
    if ext == "gif" {
        let list = GifDecoder::new(std::io::Cursor::new(&bytes))?.into_frames().take(120).collect::<Result<Vec<_>, _>>()?;
        return Ok(list
            .into_iter()
            .map(|f| {
                let (a, b) = f.delay().numer_denom_ms();
                (f.into_buffer(), (a / b.max(1)).max(20))
            })
            .collect());
    }
    if ext == "svg" {
        return Ok(svg(&bytes).map(|i| (i, 1000)).into_iter().collect());
    }
    Ok(vec![(image::load_from_memory(&bytes)?.into_rgba8(), 1000)])
}

fn svg(bytes: &[u8]) -> Option<RgbaImage> {
    let tree = resvg::usvg::Tree::from_data(bytes, &Default::default()).ok()?;
    let k = 512. / tree.size().width().max(tree.size().height());
    let mut px = resvg::tiny_skia::Pixmap::new((tree.size().width() * k) as u32, (tree.size().height() * k) as u32)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut px.as_mut());
    let (w, h) = (px.width(), px.height());
    let raw = px.pixels().iter().map(|c| c.demultiply()).flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect();
    RgbaImage::from_raw(w, h, raw)
}

fn render(mut img: RgbaImage) -> Arc<RenderImage> {
    img.pixels_mut().for_each(|p| p.0.swap(0, 2)); // o GPUI espera BGRA
    Arc::new(RenderImage::new(vec![Frame::new(img)]))
}
/// Recorta o que não é vazio e amplia `n` vezes, repetindo pixels. `(ox, oy)` é o ponto de apoio.
fn enlarge(src: &RgbaImage, area: (u32, u32, u32, u32), n: u32, flip: bool, ox: i32, oy: i32) -> Option<Tile> {
    let (ax, ay, aw, ah) = area;
    let solid = |x: u32, y: u32| src.get_pixel(ax + x, ay + y).0[3] > 0;
    let (mut l, mut t, mut r, mut b) = (aw, ah, 0, 0);
    for y in 0..ah {
        for x in 0..aw {
            if solid(x, y) {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
            }
        }
    }
    if r <= l {
        return None;
    }
    let (w, h) = (r - l, b - t);
    let img = RgbaImage::from_fn(w * n, h * n, |x, y| {
        let sx = if flip { r - 1 - x / n } else { l + x / n };
        *src.get_pixel(ax + sx, ay + t + y / n)
    });
    let left = if flip { ox - r as i32 } else { l as i32 - ox };
    let k = n as i32;
    Some(Tile { img: render(img), x: left * k, y: (t as i32 - oy) * k, w: w as i32 * k, h: h as i32 * k })
}

impl Sprites {
    fn sheet(&mut self, who: &str) -> &RgbaImage {
        self.sheets.entry(who.to_string()).or_insert_with(|| {
            let png = SHEETS.iter().chain(&FX).find(|(n, _)| *n == who).map(|(_, b)| *b).unwrap_or_default();
            image::load_from_memory(png).expect("sprite embutido").into_rgba8()
        })
    }
    fn cached(&mut self, key: Key, make: impl FnOnce(&mut Self) -> Option<Tile>) -> Option<Tile> {
        self.clock += 1;
        let now = self.clock;
        if let Some((t, used)) = self.tiles.get_mut(&key) {
            *used = now;
            return Some(t.clone());
        }
        let t = make(self)?;
        self.tiles.insert(key, (t.clone(), now));
        Some(t)
    }
    fn custom_for(&self, who: &str, mv: Move) -> Option<&Custom> {
        self.custom.get(&(who.to_string(), mv.key().to_string())).or_else(|| self.custom.get(&(who.to_string(), "todas".to_string())))
    }
    /// Quadro da pose depois de `secs` segundos.
    pub fn frame_at(&self, who: &str, mv: Move, secs: f32) -> usize {
        match self.custom_for(who, mv) {
            None => meta().anim(who, mv).frame(secs),
            Some(c) => crate::pets::Anim { row: 0, ms: c.frames.iter().map(|f| f.1).collect() }.frame(secs),
        }
    }
    /// Pet na pose, com o apoio no chão, sob o meio do corpo. `n` = pixels do monitor por pixel de arte.
    pub fn pet(&mut self, who: &str, mv: Move, frame: usize, flip: bool, n: u32) -> Option<Tile> {
        self.cached(Key::Pet { who: who.into(), mv, frame, flip, n }, |s| {
            let m = meta();
            if let Some(c) = s.custom_for(who, mv) {
                let src = &c.frames.get(frame)?.0;
                let (bw, bh) = (m.tall(who) * n as f32 * 1.3, m.tall(who) * n as f32);
                let k = (bw / src.width() as f32).min(bh / src.height() as f32);
                let (w, h) = (((src.width() as f32 * k) as u32).max(1), ((src.height() as f32 * k) as u32).max(1));
                let mut img = image::imageops::resize(src, w, h, if k > 1. { FilterType::Nearest } else { FilterType::Triangle });
                if flip {
                    image::imageops::flip_horizontal_in_place(&mut img);
                }
                return Some(Tile { img: render(img), x: -(w as i32) / 2, y: -(h as i32), w: w as i32, h: h as i32 });
            }
            let area = (frame as u32 * m.w, m.anim(who, mv).row * m.h, m.w, m.h);
            enlarge(s.sheet(who), area, n, flip, m.gx as i32, m.gy as i32 + 1)
        })
    }
    /// Rosto para o botão de escolha: um recorte de 44×38 da pose sentada.
    pub fn face(&mut self, who: &str, n: u32) -> Option<Tile> {
        self.cached(Key::Face { who: who.into(), n }, |s| {
            let m = meta();
            let x = (m.gx as f32 + 9. * m.size(who) - 21.).round() as u32;
            let y = (m.gy as f32 - m.tall(who) - 2.).max(0.) as u32 + m.anim(who, Move::Sit).row * m.h;
            enlarge(s.sheet(who), (x, y, 44, 38), n, false, 0, 0)
        })
    }
    /// Efeito com o apoio no meio da borda de baixo. `fade`: 0 = opaco, 4 = invisível.
    pub fn fx(&mut self, name: &'static str, frame: u32, fade: u8, n: u32) -> Option<Tile> {
        let f = meta().fx(name);
        let frame = frame % f.n;
        self.cached(Key::Fx { name, frame, fade, n }, |s| {
            let mut sheet = s.sheet(name).clone();
            sheet.pixels_mut().for_each(|p| p.0[3] = (p.0[3] as u32 * (4 - fade.min(4)) as u32 / 4) as u8);
            enlarge(&sheet, (frame * f.w, 0, f.w, f.h), n, false, f.w as i32 / 2, f.h as i32)
        })
    }
    /// Devolve à placa de vídeo o espaço dos quadros que não aparecem há mais tempo.
    pub fn sweep(&mut self, window: &mut Window, cx: &mut App) {
        if self.tiles.len() <= KEEP {
            return;
        }
        let mut ages: Vec<u64> = self.tiles.values().map(|t| t.1).collect();
        ages.sort_unstable();
        let cut = ages[ages.len() - KEEP / 2];
        for (_, (t, _)) in self.tiles.extract_if(|_, t| t.1 < cut) {
            cx.drop_image(t.img, Some(window));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> Sprites {
        Sprites { sheets: HashMap::new(), custom: HashMap::new(), tiles: HashMap::new(), clock: 0 }
    }

    #[test]
    fn tiles_are_cropped_scaled_and_mirrored_around_the_feet() {
        let mut s = empty();
        for who in PETS {
            let (a, b) = (s.pet(who, Move::Stand, 0, false, 3).unwrap(), s.pet(who, Move::Stand, 0, true, 3).unwrap());
            assert_eq!((a.w, a.h, a.y), (b.w, b.h, b.y));
            assert_eq!(a.x + a.w, -b.x, "{who}: espelhado em torno do apoio");
            assert!(a.y + a.h <= 3 && a.y + a.h > -6 && a.h < 71 * 3, "{who}: pés no chão {} {}", a.y, a.h);
            assert!(s.face(who, 1).unwrap().w > 20);
        }
        assert!(s.fx("heart", 0, 1, 2).is_some() && s.fx("moth", 5, 0, 2).is_some() && s.fx("z", 0, 4, 2).is_none());
    }

    #[test]
    fn enlarging_repeats_pixels_without_blending() {
        let mut s = empty();
        let (one, four) = (s.pet("kim", Move::Sit, 0, false, 1).unwrap(), s.pet("kim", Move::Sit, 0, false, 4).unwrap());
        let (p, q) = (one.img.as_bytes(0).unwrap(), four.img.as_bytes(0).unwrap());
        for y in 0..four.h as usize {
            for x in 0..four.w as usize {
                let (i, j) = ((y * four.w as usize + x) * 4, (y / 4 * one.w as usize + x / 4) * 4);
                assert_eq!(q[i..i + 4], p[j..j + 4]);
            }
        }
    }
}
