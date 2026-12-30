//! O chão da tela de pausa: quem está onde, para onde vai o ponteiro e o que cada pet faz.
//!
//! Cada pet executa um roteiro por vez (ver `scripts`): uma `async fn` que avança um passo por quadro.
//! `Sim` retoma os roteiros e decide quando trocá-los; `World` guarda o que eles veem e mudam.

use super::scripts;
use super::{Move, meta};
use std::cell::RefCell;
use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Waker};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub l: f32,
    pub r: f32,
    pub t: f32,
    pub b: f32,
}
/// O que a tela informa: o tamanho dela, a área de texto e os botões.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sizes {
    pub w: f32,
    pub h: f32,
    pub text: Rect,
    pub buttons: Vec<Rect>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hug {
    Calm,
    Party,
    Shy,
    Mood,
    No,
    Love,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Solo {
    Sit,
    Rest,
    Groom,
    Play,
    Belly,
    Stretch,
    Wander,
    Zoom,
    Song,
    Guard,
    Beg,
    Startle,
    Ball,
}
/// Temperamento.
pub struct Nature {
    /// Vontade de ir atrás do ponteiro, de 0 a 1.
    pub follow: f32,
    /// Por quantos segundos aguenta persegui-lo.
    pub keen: f32,
    /// Prefere correr a andar.
    pub hurry: f32,
    pub hug: Hug,
    /// O que faz sozinho, repetido conforme o gosto.
    pub solo: &'static [Solo],
}
pub fn nature(who: &str) -> Nature {
    use Solo::*;
    let n = |follow, keen, hurry, hug, solo| Nature { follow, keen, hurry, hug, solo };
    match who {
        "tina" => n(0.4, 7., 0.15, Hug::Calm, &[Sit, Rest, Sit, Groom, Stretch, Beg, Wander, Play]),
        "kim" => n(0.95, 16., 0.9, Hug::Party, &[Play, Zoom, Ball, Beg, Play, Sit, Wander, Ball]),
        "duque" => n(0.6, 10., 0.8, Hug::Shy, &[Zoom, Zoom, Startle, Sit, Beg, Wander, Zoom, Rest]),
        "pretinho" => n(0.9, 15., 0.75, Hug::Party, &[Wander, Ball, Zoom, Beg, Sit, Play, Guard]),
        "belinha" => n(0.45, 6., 0.3, Hug::Mood, &[Groom, Sit, Rest, Wander, Stretch, Groom, Beg]),
        "bob" => n(0.18, 4., 0.2, Hug::No, &[Song, Wander, Groom, Rest, Song, Stretch, Ball]),
        _ => n(0.95, 18., 0.6, Hug::Love, &[Beg, Groom, Beg, Ball, Wander, Belly, Stretch]),
    }
}
pub fn is_cat(who: &str) -> bool {
    matches!(who, "belinha" | "bob" | "juju")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Doing {
    Enter,
    Solo,
    Scene,
    Follow,
    Hug,
    Retreat,
    Moth,
    Coach,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// Pausa comum: brincam entre si e com o ponteiro.
    Free,
    /// Descanso dos olhos: só a mariposa interessa, para o olhar ir para longe.
    Eye,
    /// Alongamento: um demonstra, os outros ficam soltos.
    Guided,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum SceneKind {
    Tag,
    Face,
    Pass,
    Nap,
    Train,
    Hide,
    Fight,
}
pub struct Scene {
    pub kind: SceneKind,
    pub cast: Vec<usize>,
    pub ready: usize,
    pub over: bool,
    pub caught: bool,
    pub until: f32,
    pub at: Option<(f32, f32)>,
    pub side: Option<f32>,
}
pub type SceneRef = Rc<RefCell<Scene>>;

pub struct Pet {
    pub who: String,
    pub nature: Nature,
    pub x: f32,
    pub y: f32,
    pub dir: f32,
    pub mv: Move,
    /// Instante em que a pose começou.
    pub since: f32,
    pub hidden: bool,
    pub doing: Doing,
    pub scene: Option<SceneRef>,
    pub mood: f32,
    pub trust: u32,
    pub tired: f32,
    pub brave: bool,
    think: f32,
    stroke: f32,
    stroke_at: f32,
}
impl Pet {
    pub fn set(&mut self, mv: Move, t: f32, dir: f32) {
        if dir != 0. {
            self.dir = dir;
        }
        if mv != self.mv {
            self.mv = mv;
            self.since = t;
        }
    }
    pub fn size(&self) -> f32 {
        meta().size(&self.who)
    }
    pub fn tall(&self) -> f32 {
        meta().tall(&self.who)
    }
}

/// Símbolo que sobe da cabeça: coração, "z", susto, nota musical.
pub struct Puff {
    pub name: &'static str,
    pub x: f32,
    pub y: f32,
    pub born: f32,
}
pub const PUFF_SECS: f32 = 2.4;

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub vx: f32,
    pub vh: f32,
}
#[derive(Default)]
pub struct Mouse {
    pub x: f32,
    pub y: f32,
    pub seen: bool,
    pub moved: f32,
    pub speed: f32,
    /// Perto dos botões.
    pub danger: bool,
}
pub struct Speech {
    pub pet: usize,
    pub text: String,
    until: f32,
}

pub struct World {
    /// Tamanho, na tela, de um pixel de arte.
    pub z: f32,
    pub t: f32,
    pub dt: f32,
    pub w: f32,
    pub h: f32,
    pub floor_top: f32,
    pub floor_end: f32,
    keep: Rect,
    buttons: Vec<Rect>,
    pub mode: Mode,
    pub pets: Vec<Pet>,
    pub mouse: Mouse,
    pub ball: Option<Ball>,
    pub cloud: Option<(f32, f32)>,
    pub moth: Option<(f32, f32)>,
    pub puffs: Vec<Puff>,
    pub said: Option<Speech>,
    pub scene: Option<SceneRef>,
    pub rng: fastrand::Rng,
    /// Movimento que o instrutor deve mostrar agora.
    pub pose: Move,
}
pub type Shared = Rc<RefCell<World>>;
type Script = Pin<Box<dyn Future<Output = ()>>>;

pub struct Sim {
    pub world: Shared,
    tasks: Vec<Option<Script>>,
    next_scene: f32,
    pub played: HashSet<SceneKind>,
}

fn gap(x: f32, y: f32, b: &Rect) -> f32 {
    (b.l - x).max(0.).max(x - b.r).hypot((b.t - y).max(0.).max(y - b.b))
}

impl World {
    pub fn rnd(&mut self, a: f32, b: f32) -> f32 {
        a + self.rng.f32() * (b - a)
    }
    pub fn any<T: Copy>(&mut self, l: &[T]) -> T {
        l[self.rng.usize(..l.len())]
    }
    pub fn measure(&mut self, s: &Sizes) {
        let z = self.z;
        (self.w, self.h) = (s.w, s.h);
        self.buttons = s.buttons.clone();
        self.floor_end = s.h - 7. * z;
        let tall = self.pets.iter().map(Pet::tall).fold(0., f32::max) * z;
        // proibido para as patas: a área de texto, com folga para o corpo não cobrir nada
        self.keep = Rect { l: s.text.l - 34. * z, r: s.text.r + 34. * z, t: 0., b: (s.text.b + tall + 4. * z).min(self.floor_end - 6. * z) };
        self.floor_top = self.keep.b.max(s.h * 0.8).min(self.floor_end - 4. * z);
    }
    pub fn to_buttons(&self, x: f32, y: f32) -> f32 {
        self.buttons.iter().map(|b| gap(x, y, b)).fold(f32::MAX, f32::min)
    }
    pub fn blocked(&self, x: f32, y: f32) -> bool {
        let k = &self.keep;
        x > k.l && x < k.r && y < k.b
    }
    pub fn safe(&self, x: f32, y: f32) -> (f32, f32) {
        let (z, k) = (self.z, &self.keep);
        let mut x = x.max(32. * z).min(self.w - 32. * z);
        let mut y = y.max(66. * z).min(self.floor_end);
        if self.blocked(x, y) {
            let side = if x - k.l < k.r - x { k.l } else { k.r };
            if k.b - y <= (side - x).abs() || side < 32. * z || side > self.w - 32. * z { y = k.b } else { x = side }
        }
        (x, y)
    }
    /// Um passo na direção de (x, y), contornando a área de texto. Devolve `true` ao chegar.
    pub fn go(&mut self, i: usize, x: f32, y: f32, run: bool, rush: f32) -> bool {
        let (z, k) = (self.z, self.keep);
        let (x, y) = self.safe(x, y);
        let (px, py) = (self.pets[i].x, self.pets[i].y);
        let (mut tx, mut ty, mut last) = (x, y, true);
        if self.blocked(px, py) {
            (tx, ty, last) = (px, k.b + 1., false);
        } else if (1..8).any(|n| self.blocked(px + (x - px) * n as f32 / 8., py + (y - py) * n as f32 / 8.)) {
            last = false;
            (tx, ty) = if py < k.b - 1. { (px, k.b + 1.) } else { (if x < (k.l + k.r) / 2. { k.l } else { k.r }, py.max(k.b + 1.)) };
        }
        let (dx, dy) = (tx - px, ty - py);
        let d = dx.hypot(dy);
        if d < 2.2 * z && last {
            return true;
        }
        let s = d.min(meta().speed(&self.pets[i].who, run) * z * rush * self.dt);
        let (t, turn) = (self.t, if dx.abs() > 2. * z { dx.signum() } else { 0. });
        let p = &mut self.pets[i];
        p.set(if run { Move::Run } else { Move::Walk }, t, turn);
        if d > 0. {
            p.x += dx / d * s;
            p.y += dy / d * s;
        }
        false
    }
    /// Lugar livre no chão, longe dos outros e, se for o caso, dos botões.
    pub fn spot(&mut self, i: usize, wide: bool) -> (f32, f32) {
        let (z, w) = (self.z, self.w);
        let mut best = ((w / 2., self.floor_end), f32::MIN);
        for _ in 0..10 {
            let x = if wide { self.rnd(28. * z, w - 28. * z) } else { (self.pets[i].x + self.rnd(-90., 90.) * z).max(28. * z).min(w - 28. * z) };
            let y = self.rnd(self.floor_top, self.floor_end);
            let near = self.pets.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, q)| (q.x - x).hypot((q.y - y) * 2.)).fold(60. * z, f32::min);
            let score = near + if self.mouse.danger { self.to_buttons(x, y).min(400.) / 4. } else { 0. };
            if score > best.1 {
                best = ((x, y), score);
            }
        }
        best.0
    }
    pub fn emit(&mut self, i: usize, name: &'static str) {
        let (p, z) = (&self.pets[i], self.z);
        let low = p.mv == Move::Sleep;
        let x = p.x + p.dir * if low { 16. } else { 13. } * p.size() * z;
        let y = p.y - if low { 27. * p.size() + 6. } else { p.tall() + 6. } * z;
        self.puffs.push(Puff { name, x, y, born: self.t });
    }
    pub fn kick(&mut self, vx: f32, vh: f32, at: (f32, f32)) {
        let b = self.ball.get_or_insert(Ball { x: at.0, y: at.1, h: 0., vx, vh });
        (b.vx, b.vh) = (vx, vh);
    }
    fn roll(&mut self) {
        let (z, dt, w) = (self.z, self.dt, self.w);
        let Some(b) = &mut self.ball else { return };
        b.vh -= 260. * z * dt;
        b.h += b.vh * dt;
        if b.h < 0. {
            b.h = 0.;
            b.vh = if b.vh < -30. * z { -b.vh * 0.5 } else { 0. };
        }
        b.x += b.vx * dt;
        b.vx *= 1. - if b.h > 0. { 0.2 } else { 1.1 } * dt;
        if b.x < 12. * z || b.x > w - 12. * z {
            b.x = b.x.max(12. * z).min(w - 12. * z);
            b.vx *= -0.7;
        }
    }
    /// Balão de fala que acompanha o pet.
    pub fn say(&mut self, pet: usize, text: String, secs: f32) {
        self.said = Some(Speech { pet, text, until: self.t + secs });
    }
    /// Vale a pena ir atrás do ponteiro agora?
    fn wants(&self, i: usize) -> bool {
        let (m, p) = (&self.mouse, &self.pets[i]);
        m.seen
            && !m.danger
            && self.mode != Mode::Eye
            && self.t - m.moved < 5.
            && self.t > p.tired
            && (m.x - p.x).hypot(m.y - (p.y - 25. * self.z)) < 150. * self.z
    }
}

impl Sim {
    pub fn new(pets: &[String], z: f32, mode: Mode, sizes: &Sizes, seed: u64) -> Self {
        let mut w = World {
            z,
            t: 0.,
            dt: 0.,
            w: 0.,
            h: 0.,
            floor_top: 0.,
            floor_end: 0.,
            keep: Rect::default(),
            buttons: vec![],
            mode,
            pets: vec![],
            mouse: Mouse { moved: -99., ..Default::default() },
            ball: None,
            cloud: None,
            moth: None,
            puffs: vec![],
            said: None,
            scene: None,
            rng: fastrand::Rng::with_seed(seed),
            pose: Move::Stand,
        };
        for who in pets {
            let mood = w.rng.f32();
            w.pets.push(Pet {
                who: who.clone(),
                nature: nature(who),
                x: 0.,
                y: 0.,
                dir: 1.,
                mv: Move::Stand,
                since: 0.,
                hidden: false,
                doing: Doing::Enter,
                scene: None,
                mood,
                trust: 0,
                tired: 0.,
                brave: false,
                think: 0.,
                stroke: 0.,
                stroke_at: 0.,
            });
        }
        w.measure(sizes);
        for i in 0..pets.len() {
            let y = w.rnd(w.floor_top, w.floor_end);
            let x = if i % 2 == 0 { -40. * z } else { w.w + 40. * z };
            (w.pets[i].x, w.pets[i].y) = (x, y);
        }
        let mut s =
            Sim { world: Rc::new(RefCell::new(w)), tasks: vec![], next_scene: if mode == Mode::Guided { f32::MAX } else { 5. }, played: HashSet::new() };
        for i in 0..pets.len() {
            s.tasks.push(Some(Box::pin(scripts::enter(s.pet(i)))));
        }
        s
    }
    fn pet(&self, i: usize) -> scripts::P {
        scripts::P { w: self.world.clone(), i }
    }
    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    /// Troca o roteiro. Descartar o anterior o faz arrumar o que espalhou (bolinha, nuvem).
    fn give(&mut self, i: usize, doing: Doing, script: Script) {
        if let Some(sc) = self.world.borrow_mut().pets[i].scene.take() {
            sc.borrow_mut().over = true;
        }
        drop(self.tasks[i].take());
        self.world.borrow_mut().pets[i].doing = doing;
        self.tasks[i] = Some(script);
    }

    pub fn point(&mut self, x: f32, y: f32) {
        let mut petted = vec![];
        let started = {
            let w = &mut *self.world.borrow_mut();
            let d = if w.mouse.seen { (x - w.mouse.x).hypot(y - w.mouse.y) } else { 0. };
            w.mouse.speed = d / (w.t - w.mouse.moved).max(0.016);
            w.mouse.moved = w.t;
            if w.mouse.seen && w.mode != Mode::Eye {
                for (i, p) in w.pets.iter_mut().enumerate() {
                    // carinho: passar o ponteiro para lá e para cá sobre o pet
                    if (x - p.x).abs() < 21. * w.z * p.size() && y < p.y + 2. * w.z && y > p.y - p.tall() * w.z {
                        if w.t - p.stroke_at > 0.9 {
                            p.stroke = 0.;
                        }
                        p.stroke_at = w.t;
                        p.stroke += d.min(60.);
                        if p.stroke > 150. && !p.hidden && !matches!(p.doing, Doing::Hug | Doing::Coach | Doing::Retreat | Doing::Enter) {
                            p.stroke = 0.;
                            petted.push(i);
                        }
                    }
                }
            }
            (w.mouse.x, w.mouse.y, w.mouse.seen) = (x, y, true);
            let was = w.mouse.danger;
            w.mouse.danger = w.to_buttons(x, y) < if was { 150. } else { 95. }; // folga para não ficar indo e voltando
            w.mouse.danger && !was
        };
        for i in petted {
            let p = self.pet(i);
            self.give(i, Doing::Hug, Box::pin(scripts::hug(p)));
        }
        if started {
            self.retreat();
        }
    }
    pub fn leave(&mut self) {
        let m = &mut self.world.borrow_mut().mouse;
        (m.seen, m.danger) = (false, false);
    }
    /// O ponteiro chegou perto dos botões: todo mundo abre caminho.
    fn retreat(&mut self) {
        let far = {
            let w = self.world.borrow();
            if let Some(s) = &w.scene {
                s.borrow_mut().over = true;
            }
            let go = |p: &Pet| p.doing != Doing::Coach && (matches!(p.doing, Doing::Follow | Doing::Scene) || w.to_buttons(p.x, p.y - 25. * w.z) < 300.);
            w.pets.iter().map(go).collect::<Vec<_>>()
        };
        for (i, _) in far.iter().enumerate().filter(|(_, go)| **go) {
            let p = self.pet(i);
            self.give(i, Doing::Retreat, Box::pin(scripts::retreat(p)));
        }
    }
    /// Escolhe quem demonstra o alongamento; o anterior volta a brincar.
    pub fn coach(&mut self, i: usize) {
        for j in 0..self.len() {
            if self.world.borrow().pets[j].doing == Doing::Coach {
                self.tasks[j] = None;
            }
        }
        let p = self.pet(i);
        self.give(i, Doing::Coach, Box::pin(scripts::coach(p)));
    }

    /// Avança `dt` segundos.
    pub fn step(&mut self, dt: f32) {
        let (t, mode) = {
            let w = &mut *self.world.borrow_mut();
            w.t += dt;
            w.dt = dt;
            w.roll();
            let t = w.t;
            w.puffs.retain(|p| t - p.born < PUFF_SECS);
            if w.said.as_ref().is_some_and(|s| t > s.until) {
                w.said = None;
            }
            if w.scene.as_ref().is_some_and(|s| s.borrow().over || !w.pets.iter().any(|p| p.scene.is_some())) {
                w.scene = None;
            }
            (t, w.mode)
        };
        if mode == Mode::Free && t > self.next_scene && self.world.borrow().scene.is_none() {
            self.start_scene();
        }
        for i in 0..self.len() {
            let chase = {
                let w = &mut *self.world.borrow_mut();
                let due = matches!(w.pets[i].doing, Doing::Solo | Doing::Scene) && t > w.pets[i].think && !w.pets[i].hidden;
                if due {
                    w.pets[i].think = t + 0.6;
                }
                let p = &w.pets[i];
                let will = p.nature.follow * if p.nature.hug == Hug::Mood { p.mood * 1.6 } else { 1. };
                due && w.wants(i) && w.rng.f32() < will
            };
            if chase {
                let p = self.pet(i);
                self.give(i, Doing::Follow, Box::pin(scripts::follow(p)));
            }
            if !self.resume(i) {
                self.world.borrow_mut().pets[i].scene = None;
                let p = self.pet(i);
                if mode == Mode::Eye {
                    self.give(i, Doing::Moth, Box::pin(scripts::moth(p)))
                } else {
                    self.give(i, Doing::Solo, Box::pin(scripts::solo(p)))
                }
                self.resume(i);
            }
        }
    }
    /// Um passo do roteiro. `false` quando ele terminou.
    fn resume(&mut self, i: usize) -> bool {
        let Some(s) = &mut self.tasks[i] else { return false };
        let live = s.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending();
        if !live {
            self.tasks[i] = None;
        }
        live
    }

    fn start_scene(&mut self) {
        use SceneKind::*;
        let pick = {
            let w = &mut *self.world.borrow_mut();
            self.next_scene = w.t + w.rnd(7., 13.);
            let mut free: Vec<usize> = (0..w.pets.len()).filter(|i| w.pets[*i].doing == Doing::Solo).collect();
            if free.len() < 2 || w.mouse.danger {
                return;
            }
            w.rng.shuffle(&mut free);
            let get = |n: &str| free.iter().copied().find(|i| w.pets[*i].who == n);
            let two = free[..2].to_vec();
            let mut list = vec![(Tag, two.clone()), (Tag, two.clone()), (Face, two.clone()), (Pass, two), (Nap, free.clone())];
            if free.len() > 2 {
                list.extend([(Train, free.clone()), (Tag, free.clone())]);
            }
            for (a, b) in [("belinha", "bob"), ("kim", "pretinho")] {
                if let (Some(a), Some(b)) = (get(a), get(b)) {
                    list.push((Fight, vec![a, b]));
                }
            }
            if let Some(d) = get("duque")
                && let Some(brave) = get("pretinho").or_else(|| free.iter().copied().find(|i| *i != d))
            {
                list.extend([(Hide, vec![d, brave]), (Hide, vec![d, brave])]);
            }
            list.swap_remove(w.rng.usize(..list.len()))
        };
        self.play(pick.0, pick.1);
    }
    pub fn play(&mut self, kind: SceneKind, cast: Vec<usize>) {
        self.played.insert(kind);
        let until = self.world.borrow().t + 25.;
        let sc = Rc::new(RefCell::new(Scene { kind, cast: cast.clone(), ready: 0, over: false, caught: false, until, at: None, side: None }));
        self.world.borrow_mut().scene = Some(sc.clone());
        for (n, i) in cast.into_iter().enumerate() {
            let p = self.pet(i);
            self.give(i, Doing::Scene, Box::pin(scripts::scene(p, n, sc.clone())));
            self.world.borrow_mut().pets[i].scene = Some(sc.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::PETS;

    fn screen(w: f32, h: f32) -> Sizes {
        let b = h * 0.52;
        let buttons = (0..3).map(|i| w / 2. - 230. + i as f32 * 150.).map(|l| Rect { l, r: l + 140., t: b - 46., b }).collect();
        Sizes { w, h, text: Rect { l: w / 2. - 240., r: w / 2. + 240., t: 0., b }, buttons }
    }

    /// Horas de pausa com o ponteiro passeando, parando nos botões e fazendo carinho. Os pets nunca
    /// pisam no texto, nunca saem da tela e nunca seguem o ponteiro quando ele está perto dos botões.
    #[test]
    fn pets_never_cover_the_buttons() {
        let (mut did, mut scenes, mut poses) = (HashSet::new(), HashSet::new(), HashSet::new());
        let casts: [&[&str]; 6] = [
            &["tina", "duque", "pretinho"],
            &["kim", "pretinho", "juju"],
            &["belinha", "bob", "duque"],
            &["bob"],
            &["duque", "kim"],
            &["juju", "belinha", "tina"],
        ];
        for (n, cast) in casts.iter().enumerate() {
            let (w, h) = [(1366., 768.), (1920., 1080.), (1024., 600.), (3440., 1440.)][n % 4];
            let z = (h * 0.3 / 76_f32).floor().max(2.);
            let s = screen(w, h);
            let mut sim = Sim::new(&cast.iter().map(|c| c.to_string()).collect::<Vec<_>>(), z, Mode::Free, &s, n as u64);
            let dt = 1. / 15.;
            let mut last = vec![];
            for k in 0..15 * 1200 {
                let t = k as f32 * dt;
                match t % 60. {
                    p if p < 20. => sim.point(w * (0.5 + 0.4 * (t * 0.9).sin()), h * 0.86 + 30. * (t * 2.).sin()),
                    p if (24. ..34.).contains(&p) => sim.point(s.buttons[1].l + 30. + 20. * (t * 5.).sin(), s.buttons[1].t + 20.),
                    p if (40. ..50.).contains(&p) => {
                        let (x, y) = {
                            let w = sim.world.borrow();
                            let p = &w.pets[(t / 60.) as usize % w.pets.len()];
                            (p.x, p.y)
                        };
                        sim.point(x + (t * 25.).sin() * 14. * z, y - 15. * z);
                    }
                    _ => {}
                }
                sim.step(dt);
                let w0 = sim.world.borrow();
                for (i, p) in w0.pets.iter().enumerate() {
                    let at = format!("{} {:?} {:?} em {t:.1}s ({:.0}, {:.0})", p.who, p.doing, p.mv, p.x, p.y);
                    assert!(p.x.is_finite() && p.y.is_finite(), "{at}");
                    if p.doing != Doing::Enter {
                        assert!(!w0.blocked(p.x, p.y), "sobre o texto: {at}");
                        assert!(p.x >= 0. && p.x <= w && p.y <= h, "fora da tela: {at}");
                    }
                    assert!(!(p.doing == Doing::Follow && w0.mouse.danger && t % 60. > 27. && t % 60. < 34.), "seguindo até os botões: {at}");
                    assert!(!p.hidden || w0.cloud.is_some(), "sumiu: {at}");
                    if let Some((x, y)) = last.get(i) {
                        let (x, y): (f32, f32) = (*x, *y);
                        assert!((x - p.x).hypot(y - p.y) < 220. * z * dt, "salto: {at}");
                    }
                    did.insert(p.doing);
                    poses.insert(p.mv);
                }
                last = w0.pets.iter().map(|p| (p.x, p.y)).collect();
            }
            scenes.extend(sim.played);
        }
        for d in [Doing::Solo, Doing::Scene, Doing::Follow, Doing::Hug, Doing::Retreat] {
            assert!(did.contains(&d), "{d:?} nunca aconteceu");
        }
        assert_eq!(scenes.len(), 7, "{scenes:?}");
        assert_eq!(poses.len(), 16, "{poses:?}");
    }

    #[test]
    fn eye_break_ignores_the_pointer() {
        let s = screen(1366., 768.);
        let mut sim = Sim::new(&PETS[..3].iter().map(|p| p.to_string()).collect::<Vec<_>>(), 3., Mode::Eye, &s, 1);
        for k in 0..600 {
            sim.world.borrow_mut().moth = Some((1366. * (1. - k as f32 / 600.), 480.));
            sim.point(200. + (k % 9) as f32 * 30., 700.);
            sim.step(1. / 15.);
            assert!(sim.world.borrow().pets.iter().all(|p| matches!(p.doing, Doing::Enter | Doing::Moth | Doing::Retreat)));
        }
    }

    #[test]
    fn coach_reaches_the_middle_and_demonstrates() {
        let s = screen(1366., 768.);
        let mut sim = Sim::new(&["tina".into(), "duque".into()], 3., Mode::Guided, &s, 3);
        sim.coach(0);
        sim.world.borrow_mut().pose = Move::Arch;
        (0..15 * 15).for_each(|_| sim.step(1. / 15.));
        let (x, mv) = {
            let w = sim.world.borrow();
            (w.pets[0].x, w.pets[0].mv)
        };
        assert!((x - 683.).abs() < 10. && mv == Move::Arch, "{x} {mv:?}");
        sim.coach(1);
        sim.step(1. / 15.);
        assert_eq!(sim.world.borrow().pets[0].doing, Doing::Solo);
    }
}
