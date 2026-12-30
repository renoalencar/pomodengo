//! Alongamento guiado: três movimentos, com um tempo de troca entre eles.

use super::Move;

pub struct Pose {
    pub mv: Move,
    pub title: &'static str,
    pub text: &'static str,
}
pub const POSES: [Pose; 3] = [
    Pose { mv: Move::Bow, title: "Alongue a frente", text: "Mãos na mesa, dê um passo para trás e deixe o peito descer entre os braços." },
    Pose {
        mv: Move::Back,
        title: "Estique uma perna para trás",
        text: "Segure na mesa, leve um pé para trás e pressione o calcanhar no chão. Troque de perna na metade.",
    },
    Pose { mv: Move::Arch, title: "Arredonde as costas", text: "Mãos nos joelhos, queixo no peito e coluna para cima, bem devagar. Solte o ar." },
];
const HOLD: f32 = 26.; // segundos em cada pose
const STEP: f32 = 5.; // e de troca entre elas

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub step: usize,
    pub walking: bool,
    /// Quanto da pose atual já passou, de 0 a 1.
    pub into: f32,
}
/// Em que ponto do alongamento estamos, dados os segundos decorridos e o total da pausa.
pub fn at(sec: f32, total: f32) -> At {
    let cycle = 3. * (HOLD + STEP);
    let fit = (total / cycle).clamp(0.01, 1.);
    let s = (sec.max(0.) / fit) % cycle;
    let step = ((s / (HOLD + STEP)) as usize).min(2);
    let k = s - step as f32 * (HOLD + STEP);
    At { step, walking: k < STEP, into: if k < STEP { k / STEP } else { (k - STEP) / HOLD } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_break_still_shows_the_three_moves() {
        for total in [30., 93., 300.] {
            let mut seen = [false; 3];
            (0..total as i32).for_each(|s| seen[at(s as f32, total).step] = true);
            assert_eq!(seen, [true; 3], "{total}");
        }
        assert_eq!(at(0., 300.), At { step: 0, walking: true, into: 0. });
        assert!(!at(6., 300.).walking);
    }
}
