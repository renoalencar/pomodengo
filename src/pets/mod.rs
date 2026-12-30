//! Os pets: folhas de sprites, temperamento e comportamento. Nada aqui conhece janelas;
//! quem desenha é `ui::stage`.

pub mod deck;
mod scripts;
pub mod stretch;
pub mod world;

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const NAMES: [(&str, &str); 7] =
    [("tina", "Tina"), ("kim", "Kim"), ("duque", "Duque"), ("pretinho", "Pretinho"), ("belinha", "Belinha"), ("bob", "Bob"), ("juju", "Juju")];
pub fn name(who: &str) -> &'static str {
    NAMES.iter().find(|(id, _)| *id == who).map_or("", |(_, n)| n)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Move {
    Sleep,
    Rest,
    Sit,
    Stand,
    Walk,
    Run,
    Play,
    Hunt,
    Pounce,
    Bow,
    Back,
    Arch,
    Beg,
    Belly,
    Scared,
    Groom,
}
impl Move {
    #[cfg(test)]
    pub const ALL: [Move; 16] = {
        use Move::*;
        [Sleep, Rest, Sit, Stand, Walk, Run, Play, Hunt, Pounce, Bow, Back, Arch, Beg, Belly, Scared, Groom]
    };
    pub fn key(self) -> &'static str {
        match self {
            Move::Sleep => "sleep",
            Move::Rest => "rest",
            Move::Sit => "sit",
            Move::Stand => "stand",
            Move::Walk => "walk",
            Move::Run => "run",
            Move::Play => "play",
            Move::Hunt => "hunt",
            Move::Pounce => "pounce",
            Move::Bow => "bow",
            Move::Back => "back",
            Move::Arch => "arch",
            Move::Beg => "beg",
            Move::Belly => "belly",
            Move::Scared => "scared",
            Move::Groom => "groom",
        }
    }
}

#[derive(Deserialize)]
pub struct Anim {
    pub row: u32,
    pub ms: Vec<u32>,
}
impl Anim {
    /// Quadro em exibição depois de `secs` segundos na pose.
    pub fn frame(&self, secs: f32) -> usize {
        let total: u32 = self.ms.iter().sum();
        let mut ms = (secs.max(0.) * 1000.) as u32 % total.max(1);
        self.ms
            .iter()
            .position(|d| {
                if ms < *d {
                    true
                } else {
                    ms -= d;
                    false
                }
            })
            .unwrap_or(0)
    }
}
#[derive(Deserialize)]
pub struct Fx {
    pub w: u32,
    pub h: u32,
    pub n: u32,
}
/// Medidas gravadas por `scripts/gerar_sprites.py`, em pixels de arte.
#[derive(Deserialize)]
pub struct Meta {
    pub w: u32,
    pub h: u32,
    /// Ponto do quadro que fica no chão, sob o meio do corpo.
    pub gx: u32,
    pub gy: u32,
    dogs: HashMap<String, HashMap<String, Anim>>,
    tall: HashMap<String, f32>,
    size: HashMap<String, (f32, u8)>,
    span: HashMap<String, (f32, f32)>,
    fx: HashMap<String, Fx>,
}
pub fn meta() -> &'static Meta {
    static M: OnceLock<Meta> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(include_str!("../../assets/sprites/sprites.json")).expect("sprites.json é gerado junto com as folhas"))
}
impl Meta {
    pub fn anim(&self, who: &str, m: Move) -> &Anim {
        &self.dogs[who][m.key()]
    }
    pub fn tall(&self, who: &str) -> f32 {
        self.tall[who]
    }
    pub fn tallest(&self) -> f32 {
        self.tall.values().copied().fold(0., f32::max)
    }
    /// Porte: 1 é o tamanho em que as cenas foram ensaiadas.
    pub fn size(&self, who: &str) -> f32 {
        self.size[who].0
    }
    /// Quanto o pet ocupa à esquerda e à direita do centro.
    pub fn span(&self, who: &str, dir: f32) -> (f32, f32) {
        let (back, front) = self.span[who];
        if dir < 0. { (front, back) } else { (back, front) }
    }
    pub fn fx(&self, name: &str) -> &Fx {
        &self.fx[name]
    }
    /// Pixels de arte por segundo. Porte e ritmo vêm do gerador, para as patas não patinarem.
    pub fn speed(&self, who: &str, run: bool) -> f32 {
        let (k, quick) = self.size[who];
        match (run, quick > 0) {
            (true, true) => k * 96.,
            (true, false) => k * 84.,
            (false, true) => k * 14. / 0.408,
            (false, false) => k * 14. / 0.528,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::PETS;

    #[test]
    fn every_pet_has_every_pose_and_the_sheet_covers_it() {
        let m = meta();
        assert_eq!(PETS.to_vec(), NAMES.map(|n| n.0).to_vec());
        for who in PETS {
            let png = image::open(format!("assets/sprites/{who}.png")).unwrap();
            for mv in Move::ALL {
                let a = m.anim(who, mv);
                assert!(!a.ms.is_empty() && a.ms.len() as u32 * m.w <= png.width() && (a.row + 1) * m.h <= png.height(), "{who}/{mv:?}");
            }
        }
    }
    #[test]
    fn sizes_follow_real_life() {
        let s = |w| meta().size(w);
        assert!(s("tina") < s("kim") && s("kim") < s("bob") && s("bob") < s("duque") && s("duque") < s("pretinho"));
    }
    #[test]
    fn frames_loop() {
        let a = Anim { row: 0, ms: vec![100, 300] };
        assert_eq!([0., 0.09, 0.1, 0.39, 0.4, 0.5].map(|t| a.frame(t)), [0, 0, 1, 1, 0, 1]);
    }
}
