//! Roteiros dos pets. Cada `await` devolve o controle até o próximo quadro.
//!
//! O runtime é o próprio `Sim`: não há tarefas concorrentes nem threads, só funções que param e continuam.

use super::world::{Hug, SceneKind, SceneRef, Shared, Solo, World, is_cat};
use super::{Move, meta};
use std::cell::RefMut;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

struct NextFrame(bool);
impl Future for NextFrame {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if std::mem::replace(&mut self.0, true) { Poll::Ready(()) } else { Poll::Pending }
    }
}
fn frame() -> NextFrame {
    NextFrame(false)
}
/// Executa algo quando o roteiro termina ou é interrompido.
struct Tidy<F: FnMut()>(F);
impl<F: FnMut()> Drop for Tidy<F> {
    fn drop(&mut self) {
        (self.0)()
    }
}

/// Um pet visto pelo próprio roteiro.
#[derive(Clone)]
pub struct P {
    pub w: Shared,
    pub i: usize,
}
impl P {
    fn w(&self) -> RefMut<'_, World> {
        self.w.borrow_mut()
    }
    fn t(&self) -> f32 {
        self.w().t
    }
    fn z(&self) -> f32 {
        self.w().z
    }
    fn at(&self) -> (f32, f32) {
        self.other(self.i)
    }
    fn other(&self, i: usize) -> (f32, f32) {
        let w = self.w();
        (w.pets[i].x, w.pets[i].y)
    }
    fn who(&self) -> String {
        self.w().pets[self.i].who.clone()
    }
    fn size(&self) -> f32 {
        self.w().pets[self.i].size()
    }
    fn hurry(&self) -> f32 {
        self.w().pets[self.i].nature.hurry
    }
    fn chance(&self, p: f32) -> bool {
        self.w().rng.f32() < p
    }
    fn rnd(&self, a: f32, b: f32) -> f32 {
        self.w().rnd(a, b)
    }
    fn spot(&self, wide: bool) -> (f32, f32) {
        self.w().spot(self.i, wide)
    }
    fn set(&self, m: Move, dir: f32) {
        let mut w = self.w();
        let t = w.t;
        w.pets[self.i].set(m, t, dir);
    }
    fn emit(&self, name: &'static str) {
        self.w().emit(self.i, name)
    }
    /// Lado em que `x` está: -1 ou 1.
    fn toward(&self, x: f32) -> f32 {
        if x < self.at().0 { -1. } else { 1. }
    }
    fn go(&self, x: f32, y: f32, run: bool, rush: f32) -> bool {
        self.w().go(self.i, x, y, run, rush)
    }
    /// Corre ou anda, conforme o temperamento.
    fn gait(&self) -> bool {
        self.chance(self.hurry())
    }
    async fn walk(&self, to: (f32, f32), run: bool, rush: f32) {
        let end = self.t() + 14.;
        while !self.go(to.0, to.1, run, rush) && self.t() < end {
            frame().await;
        }
    }
    async fn hold(&self, m: Move, secs: f32, dir: f32) {
        self.set(m, dir);
        let end = self.t() + secs;
        while self.t() < end {
            frame().await;
        }
    }
    async fn love(&self, m: Move, n: usize) {
        for _ in 0..n {
            self.emit("heart");
            self.hold(m, 1.1, 0.).await;
        }
    }
    fn floor(&self) -> (f32, f32, f32) {
        let w = self.w();
        (w.floor_top, w.floor_end, w.w)
    }
    /// Canto oposto ao que o pet está.
    fn far_corner(&self) -> (f32, f32) {
        let (_, end, w) = self.floor();
        let z = self.z();
        (if self.at().0 > w / 2. { 30. * z } else { w - 30. * z }, end)
    }
}

pub async fn enter(p: P) {
    let to = p.spot(true);
    p.hold(Move::Stand, p.i as f32 * 0.25, 0.).await;
    p.walk(to, true, 1.).await;
}

/// Sai da frente e fica olhando de longe até o ponteiro se afastar.
pub async fn retreat(p: P) {
    p.walk(p.spot(true), true, 1.15).await;
    p.set(if p.who() == "duque" { Move::Scared } else { Move::Sit }, 0.);
    loop {
        let (danger, mx) = {
            let w = p.w();
            (w.mouse.danger, w.mouse.x)
        };
        if !danger {
            break;
        }
        let d = p.toward(mx);
        p.w().pets[p.i].dir = d;
        frame().await;
    }
    let t = p.t();
    p.w().pets[p.i].tired = t + 1.5;
}

pub async fn solo(p: P) {
    let what = {
        let mut w = p.w();
        let m = w.rnd(-0.35, 0.35);
        w.pets[p.i].mood = (w.pets[p.i].mood + m).clamp(0., 1.);
        let list = w.pets[p.i].nature.solo;
        w.any(list)
    };
    if !matches!(what, Solo::Beg | Solo::Zoom | Solo::Startle | Solo::Wander | Solo::Ball) && p.chance(0.55) {
        p.walk(p.spot(false), p.gait(), 1.).await;
    }
    match what {
        Solo::Sit => p.hold(Move::Sit, p.rnd(3., 6.), 0.).await,
        Solo::Rest => p.hold(Move::Rest, p.rnd(5., 9.), 0.).await,
        Solo::Groom => p.hold(Move::Groom, p.rnd(3., 5.), 0.).await,
        Solo::Play => p.hold(Move::Play, p.rnd(2.5, 5.), 0.).await,
        Solo::Belly => p.hold(Move::Belly, p.rnd(3., 5.), 0.).await,
        Solo::Stretch => {
            p.hold(Move::Bow, 2.2, 0.).await;
            p.hold(Move::Back, 1.8, 0.).await;
            p.hold(Move::Arch, 1.8, 0.).await;
        }
        Solo::Wander => wander(&p).await,
        Solo::Zoom => {
            let (top, end, w) = p.floor();
            let z = p.z();
            let mut left = p.at().0 > w / 2.;
            for _ in 0..p.rnd(2., 5.) as usize {
                p.walk((if left { 30. * z } else { w - 30. * z }, p.rnd(top, end)), true, 1.35).await;
                left = !left;
            }
            p.hold(Move::Sit, 2.5, 0.).await;
        }
        Solo::Song => {
            p.walk(p.spot(true), false, 1.).await;
            for _ in 0..3 {
                p.emit("note");
                p.hold(Move::Sit, 1.6, 0.).await;
            }
        }
        Solo::Guard => {
            let (x, _) = p.spot(true);
            p.walk((x, p.floor().1), false, 1.).await;
            for d in [1., -1., 1.] {
                p.hold(Move::Stand, 1.3, d).await;
            }
        }
        Solo::Beg => {
            // vem para a frente e pede carinho
            let to = {
                let mut w = p.w();
                let (z, half, end) = (w.z, w.w / 2., w.floor_end);
                let x = if w.mouse.seen && !w.mouse.danger { w.mouse.x + w.rnd(-40., 40.) * z } else { half + w.rnd(-80., 80.) * z };
                (x, end)
            };
            p.walk(to, p.gait(), 1.).await;
            p.emit("heart");
            p.hold(Move::Beg, p.rnd(3.5, 6.), 0.).await;
            if p.chance(0.4) {
                p.emit("heart");
                p.hold(Move::Sit, 1.5, 0.).await;
            }
        }
        Solo::Startle => {
            // coragem, Duque
            p.emit("bang");
            p.hold(Move::Scared, 1.5, 0.).await;
            let friend = {
                let w = p.w();
                let others = || (0..w.pets.len()).filter(|j| *j != p.i);
                others().find(|j| w.pets[*j].who == "pretinho").or_else(|| others().next()).map(|j| {
                    let q = &w.pets[j];
                    ((q.x - q.dir * 26. * w.z, (q.y - 3. * w.z).max(w.floor_top)), q.dir)
                })
            };
            match friend {
                Some((to, dir)) => {
                    p.walk(to, true, 1.2).await;
                    p.hold(Move::Scared, 1.8, dir).await;
                }
                None => p.walk(p.far_corner(), true, 1.3).await,
            }
            p.hold(Move::Sit, 2., 0.).await;
        }
        Solo::Ball => {
            let busy = {
                let w = p.w();
                w.ball.is_some() || w.scene.is_some()
            };
            if busy { wander(&p).await } else { ball(&p).await }
        }
    }
}
async fn wander(p: &P) {
    p.walk(p.spot(true), false, 1.).await;
    p.hold(Move::Stand, p.rnd(1., 3.), 0.).await;
}
async fn ball(p: &P) {
    let world = p.w.clone();
    let _tidy = Tidy(move || world.borrow_mut().ball = None);
    let (z, width) = (p.z(), p.floor().2);
    {
        let mut w = p.w();
        let v = w.rnd(60., 110.) * z * if w.rng.bool() { 1. } else { -1. };
        let me = &w.pets[p.i];
        let at = (me.x + me.dir * 12. * z, me.y);
        w.kick(v, 70. * z, at);
    }
    let end = p.t() + p.rnd(8., 13.);
    while p.t() < end {
        let Some(b) = p.w().ball else { break };
        let side = p.toward(b.x);
        if (b.x - p.at().0).abs() < 20. * z {
            p.hold(Move::Pounce, 0.5, side).await;
            let out = if b.x < 60. * z {
                1.
            } else if b.x > width - 60. * z {
                -1.
            } else {
                side
            };
            let v = (out * p.rnd(70., 120.) * z, p.rnd(50., 90.) * z);
            p.w().kick(v.0, v.1, (b.x, b.y));
            p.hold(Move::Hunt, 0.35, side).await;
        } else {
            p.go(b.x - side * 16. * z, b.y, true, 1.);
        }
        frame().await;
    }
    p.hold(Move::Sit, 1.5, 0.).await;
}

/// Persegue o ponteiro; ao alcançar, brinca com ele.
pub async fn follow(p: P) {
    let (z, hurry, will, end_t, slot) = {
        let mut w = p.w();
        let k = w.rnd(0.7, 1.2);
        let n = &w.pets[p.i].nature;
        (w.z, n.hurry, n.follow, w.t + n.keen * k, (p.i as f32 - (w.pets.len() as f32 - 1.) / 2.) * 30. * w.z)
    };
    let shy = p.who() == "duque";
    p.emit(if shy { "bang" } else { "heart" });
    let mut bored = 0;
    while p.t() < end_t {
        let (m, still, safe) = {
            let w = p.w();
            let m = &w.mouse;
            if !m.seen || m.danger {
                break;
            }
            ((m.x, m.speed), w.t - m.moved, w.safe(m.x + slot, m.y + 20. * z))
        };
        let (x, y) = p.at();
        let d = (safe.0 - x).hypot(safe.1 - y);
        let jumpy = shy && m.1 > 2200. && still < 0.2 && d < 60. * z && p.w().pets[p.i].trust < 2;
        if jumpy {
            // movimento brusco assusta
            p.w().pets[p.i].trust += 1;
            p.emit("bang");
            p.hold(Move::Scared, 1.1, 0.).await;
        } else if d > 14. * z {
            bored = 0;
            let far = d > 45. * z;
            p.go(safe.0, safe.1, far, if far { 1.15 } else { 1.4 });
            frame().await;
        } else if still < 0.7 {
            p.hold(Move::Hunt, p.rnd(0.3, 0.7), p.toward(m.0)).await;
            let again = {
                let w = p.w();
                (w.mouse.seen && !w.mouse.danger).then_some(w.mouse.x)
            };
            if let Some(mx) = again {
                p.hold(Move::Pounce, 0.52, p.toward(mx)).await;
            }
        } else {
            let mv = p.w().any(&[Move::Beg, Move::Sit, if hurry > 0.5 { Move::Play } else { Move::Rest }]);
            p.hold(mv, 1.6, p.toward(m.0)).await;
            bored += 1;
            if bored > 2 {
                break;
            }
        }
    }
    let rest = p.t() + p.rnd(3., 7.) * (1.6 - will);
    p.w().pets[p.i].tired = rest;
}
pub async fn hug(p: P) {
    let kind = {
        let mut w = p.w();
        let me = &mut w.pets[p.i];
        match me.nature.hug {
            Hug::Mood if me.mood > 0.45 => Hug::Calm,
            Hug::Mood => Hug::No,
            Hug::Shy => {
                me.trust += 1;
                if me.trust > 1 { Hug::Love } else { Hug::Shy }
            }
            k => k,
        }
    };
    match kind {
        Hug::Love => p.love(Move::Belly, 4).await,
        Hug::Party => {
            p.love(Move::Play, 2).await;
            p.love(Move::Belly, 2).await;
        }
        Hug::Calm | Hug::Mood => p.love(Move::Rest, 3).await,
        Hug::Shy => {
            // assusta, percebe que é carinho e se entrega
            p.emit("bang");
            p.hold(Move::Scared, 1., 0.).await;
            p.love(Move::Sit, 2).await;
            p.love(Move::Belly, 2).await;
        }
        Hug::No => {
            p.emit("bang");
            p.hold(Move::Scared, 0.9, 0.).await;
            p.walk(p.far_corner(), true, 1.).await;
            p.hold(Move::Groom, 2.5, 0.).await;
        }
    }
    let mut w = p.w();
    let t = w.t;
    let me = &mut w.pets[p.i];
    me.tired = t + 3.;
    me.mood = (me.mood + if kind == Hug::No { 0.3 } else { 0.1 }).clamp(0., 1.);
}

// ---------- cenas em grupo ----------

/// Vai ao ponto de encontro e espera os outros. `false` se a cena foi desfeita.
async fn meet(p: &P, sc: &SceneRef, to: (f32, f32), run: bool) -> bool {
    p.walk(to, run, 1.).await;
    let center = sc.borrow().at.map_or_else(|| p.floor().2 / 2., |a| a.0);
    p.set(Move::Stand, p.toward(center));
    sc.borrow_mut().ready += 1;
    loop {
        {
            let s = sc.borrow();
            if s.over {
                return false;
            }
            if s.ready >= s.cast.len() || p.t() > s.until {
                return true;
            }
        }
        frame().await;
    }
}
/// Centro da cena: o meio entre os participantes, escolhido por quem perguntar primeiro.
fn middle(p: &P, sc: &SceneRef) -> (f32, f32) {
    let mut s = sc.borrow_mut();
    if let Some(a) = s.at {
        return a;
    }
    let mut w = p.w();
    let x = s.cast.iter().map(|i| w.pets[*i].x).sum::<f32>() / s.cast.len() as f32;
    let (z, wide, top, end) = (w.z, w.w, w.floor_top, w.floor_end);
    let a = (x.max(90. * z).min(wide - 90. * z), w.rnd(top, end));
    s.at = Some(a);
    a
}
fn side(p: &P, sc: &SceneRef) -> f32 {
    let coin = if p.chance(0.5) { 1. } else { -1. };
    *sc.borrow_mut().side.get_or_insert(coin)
}

/// `n` é a posição do pet no elenco.
pub async fn scene(p: P, n: usize, sc: SceneRef) {
    let (kind, cast) = {
        let s = sc.borrow();
        (s.kind, s.cast.clone())
    };
    let (z, wide) = (p.z(), p.floor().2);
    let over = || sc.borrow().over;
    let late = || p.t() > sc.borrow().until;
    let s = if n == 0 { -1. } else { 1. };
    match kind {
        SceneKind::Tag if n == 0 => {
            // pega-pega: o primeiro foge, os outros vão atrás
            let (top, end, _) = p.floor();
            let mut left = p.at().0 > wide / 2.;
            for _ in 0..3 {
                if !over() {
                    p.walk((if left { 32. * z } else { wide - 32. * z }, p.rnd(top, end)), true, 1.12).await;
                }
                left = !left;
            }
            sc.borrow_mut().caught = true;
            p.hold(if is_cat(&p.who()) { Move::Belly } else { Move::Play }, 2.5, 0.).await;
            p.emit("heart");
            p.hold(Move::Sit, 1., 0.).await;
        }
        SceneKind::Tag => {
            let k = n as f32;
            p.hold(Move::Bow, 0.4 * k, 0.).await;
            while !sc.borrow().caught && !over() && !late() {
                let f = p.other(cast[0]);
                let d = p.toward(f.0);
                if (f.0 - p.at().0).abs() > 44. * k * z {
                    p.go(f.0 - d * 40. * k * z, f.1, true, 1.15);
                } else {
                    p.set(Move::Stand, d);
                }
                frame().await;
            }
            let f = p.other(cast[0]);
            p.walk((f.0 + if n % 2 == 1 { 40. } else { -40. } * z, f.1), true, 1.).await;
            p.hold(Move::Play, 2.2, p.toward(f.0)).await;
        }
        SceneKind::Face => {
            // cumprimento e convite para brincar
            let c = middle(&p, &sc);
            if !meet(&p, &sc, (c.0 + s * 25. * z * p.size(), c.1), p.gait()).await {
                return;
            }
            p.hold(Move::Stand, 0.8, -s).await;
            if n == 0 {
                p.emit("heart");
            }
            p.hold(Move::Play, 4., -s).await;
            p.hold(Move::Sit, 1.5, -s).await;
        }
        SceneKind::Pass => {
            // troca de passes com a bolinha
            let c = middle(&p, &sc);
            let world = p.w.clone();
            let _tidy = Tidy(move || {
                if n == 0 {
                    world.borrow_mut().ball = None
                }
            });
            if !meet(&p, &sc, (c.0 + s * 62. * z, c.1), true).await {
                return;
            }
            p.set(Move::Hunt, -s);
            if n == 0 {
                let at = p.at();
                p.w().kick(74. * z, 80. * z, (at.0 + 14. * z, at.1));
            }
            let stop = sc.borrow().until - 11.;
            while !over() && p.t() < stop {
                let Some(b) = p.w().ball else { break };
                if b.vx.signum() == s && (b.x - p.at().0) * s > -20. * z {
                    p.hold(Move::Pounce, 0.4, -s).await;
                    let v = (-s * p.rnd(66., 80.) * z, p.rnd(66., 92.) * z);
                    let x = p.at().0 - s * 16. * z;
                    let mut w = p.w();
                    if let Some(b) = &mut w.ball {
                        b.x = x;
                        (b.vx, b.vh) = v;
                    }
                    drop(w);
                    p.set(Move::Hunt, -s);
                }
                frame().await;
            }
            p.hold(Move::Sit, 1.6, -s).await;
        }
        SceneKind::Nap => {
            // cochilo amontoado
            let c = middle(&p, &sc);
            let k = n as f32 - (cast.len() as f32 - 1.) / 2.;
            if !meet(&p, &sc, (c.0 + k * 34. * z, c.1 + (n % 2) as f32 * 3. * z), false).await {
                return;
            }
            for _ in 0..3 {
                if !over() {
                    p.hold(Move::Sleep, 1.6 + n as f32 * 0.3, if n % 2 == 1 { -1. } else { 1. }).await;
                    p.emit("z");
                }
            }
            p.hold(Move::Bow, 1.2, 0.).await;
        }
        SceneKind::Train => {
            // trenzinho
            let first = p.other(cast[0]).0;
            let d = *sc.borrow_mut().side.get_or_insert(if first > wide / 2. { -1. } else { 1. });
            let y = middle(&p, &sc).1;
            let (from, to) = if d < 0. { (wide - 40. * z, 40. * z) } else { (40. * z, wide - 40. * z) };
            let x = from + d * (cast.len() - 1 - n) as f32 * 42. * z;
            if !meet(&p, &sc, (x.max(26. * z).min(wide - 26. * z), y), true).await {
                return;
            }
            let slow = cast.iter().map(|i| meta().speed(&p.w().pets[*i].who, false)).fold(f32::MAX, f32::min);
            let rush = slow * 1.25 / meta().speed(&p.who(), false);
            p.walk((to - d * n as f32 * 42. * z, y), false, rush).await;
            p.hold(Move::Sit, 1.5, d).await;
        }
        SceneKind::Hide if n == 0 => {
            // algo assusta o Duque; o amigo corajoso toma a frente
            let d = side(&p, &sc);
            p.emit("bang");
            p.hold(Move::Scared, 1.1, d).await;
            let f = p.other(cast[1]);
            p.walk(((f.0 - d * 34. * z).max(26. * z).min(wide - 26. * z), f.1 - z), true, 1.2).await;
            p.hold(Move::Scared, 2.6, d).await;
            p.emit("heart");
            p.hold(Move::Sit, 1.8, d).await;
        }
        SceneKind::Hide => {
            let d = side(&p, &sc);
            p.hold(Move::Stand, 2.4, p.toward(p.other(cast[0]).0)).await;
            p.hold(Move::Hunt, 1.4, d).await;
            p.emit("bang");
            p.hold(if is_cat(&p.who()) { Move::Scared } else { Move::Play }, 1.6, d).await;
            p.hold(Move::Sit, 1.6, -d).await;
        }
        SceneKind::Fight => {
            // briga de mentira, com nuvem e tudo
            let c = middle(&p, &sc);
            if !meet(&p, &sc, (c.0 + s * 22. * z * p.size(), c.1), true).await {
                return;
            }
            p.emit("bang");
            p.hold(if is_cat(&p.who()) { Move::Scared } else { Move::Bow }, 1., -s).await;
            {
                let q = p.clone();
                let _tidy = Tidy(move || {
                    let mut w = q.w();
                    w.pets[q.i].hidden = false;
                    if w.pets.iter().all(|p| !p.hidden) {
                        w.cloud = None;
                    }
                });
                {
                    let mut w = p.w();
                    w.pets[p.i].hidden = true;
                    w.cloud = Some((c.0, c.1 + 2. * z));
                }
                p.set(Move::Play, -s);
                let end = p.t() + 2.2;
                while p.t() < end && !over() {
                    frame().await;
                }
            }
            if over() {
                return;
            }
            p.walk((c.0 + s * 70. * z, c.1), true, 1.).await;
            p.hold(if n == 0 { Move::Sit } else { Move::Groom }, 2.4, -s).await;
            if n == 0 {
                p.emit("heart");
            }
        }
    }
}

// ---------- descanso dos olhos ----------
pub async fn moth(p: P) {
    let (z, wide) = (p.z(), p.floor().2);
    let first = !std::mem::replace(&mut p.w().pets[p.i].brave, true);
    if p.who() == "duque" && first {
        p.emit("bang");
        p.hold(Move::Scared, 2.2, 0.).await;
    }
    let n = p.w().pets.len() as f32;
    let slot = (p.i as f32 - (n - 1.) / 2.) * 34. * z;
    let home = p.rnd(p.floor().0, p.floor().1);
    let mut next = p.t() + p.rnd(1., 3.);
    loop {
        let Some((mx, _)) = p.w().moth else {
            p.hold(Move::Sit, 1., 0.).await;
            return;
        };
        let x = (mx + slot).max(26. * z).min(wide - 26. * z);
        let dx = mx - p.at().0;
        if (x - p.at().0).abs() > 26. * z {
            p.go(x, home, true, 1.);
        } else {
            p.set(Move::Hunt, p.toward(mx));
            if p.t() > next && dx.abs() < 70. * z {
                p.hold(Move::Pounce, 0.52, 0.).await;
                next = p.t() + p.rnd(2., 5.) * (1.5 - p.hurry());
            }
        }
        frame().await;
    }
}

// ---------- alongamento guiado ----------
/// Vai ao centro da tela e mostra o movimento do momento.
pub async fn coach(p: P) {
    loop {
        let (x, y, z) = {
            let w = p.w();
            (w.w / 2., w.floor_end, w.z)
        };
        let far = (p.at().0 - x).abs() > 40. * z;
        if p.go(x, y, far, if far { 1. } else { 1.6 }) {
            let m = p.w().pose;
            p.set(m, 1.);
        }
        frame().await;
    }
}
