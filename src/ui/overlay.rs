//! Tela de pausa. O monitor principal leva o cronômetro, as frases e os pets; os outros, só o véu.

use super::digits::{clock, digits};
use super::stage::{self, Item, Placed};
use super::theme::Theme;
use super::widgets::press;
use super::{NextField, PrevField};
use crate::app::{BreakView, Msg, pomo, send};
use crate::core::timer::Kind;
use crate::pets::deck::Deck;
use crate::pets::stretch::{self, POSES};
use crate::pets::world::{Doing, Mode, Rect, Sim, Sizes};
use crate::pets::{Move, meta};
use gpui::{prelude::*, *};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Poucos quadros por segundo: é o ritmo da pixel art, e poupa o computador.
const FRAME: Duration = Duration::from_micros(66_667);
const EYE: &str = "Olhe para algo a uns 6 metros de distância e pisque devagar até o tempo acabar.";

/// O baralho de frases continua de uma pausa para a outra.
#[derive(Default)]
struct Phrases(Deck);
impl Global for Phrases {}

/// Onde ficaram o texto e os botões no último desenho.
#[derive(Default)]
struct Probe {
    text: Vec<Rect>,
    buttons: Vec<Rect>,
}
type Probes = Rc<RefCell<Probe>>;

pub struct Overlay {
    lead: bool,
    focus: FocusHandle,
    sim: Option<Sim>,
    dots: u32,
    sizes: Sizes,
    probe: Probes,
    phrase: String,
    turn: i64,
    step: Option<usize>,
    coach: usize,
    last: Instant,
    seen: Option<BreakView>,
    _subs: Vec<Subscription>,
}

fn guided(b: &BreakView) -> bool {
    b.kind == Kind::Stretch || b.with_stretch
}

impl Overlay {
    pub fn new(lead: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let p = pomo(cx);
        let subs = vec![cx.observe(&p, |_, _, cx| cx.notify())];
        if lead {
            cx.default_global::<Phrases>();
            window.focus(&focus, cx);
            cx.spawn_in(window, async move |this, cx| {
                loop {
                    cx.background_executor().timer(FRAME).await;
                    if this.update_in(cx, |o, window, cx| o.tick(window, cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        let seen = p.read(cx).snap.current.clone();
        Overlay {
            lead,
            focus,
            sim: None,
            dots: 1,
            sizes: Sizes::default(),
            probe: Probes::default(),
            phrase: String::new(),
            turn: -1,
            step: None,
            coach: 0,
            last: Instant::now(),
            seen,
            _subs: subs,
        }
    }

    /// Segundos de pausa já decorridos, com fração, para a animação não andar aos saltos.
    fn elapsed(b: &BreakView, at: Instant, still: bool) -> f32 {
        (b.total_ms - b.left_ms) as f32 / 1000. + if still { 0. } else { at.elapsed().as_secs_f32().min(1.2) }
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dt = self.last.elapsed().as_secs_f32().min(0.2);
        self.last = Instant::now();
        let (snap, at, pets, phrases, every) = {
            let p = pomo(cx).read(cx);
            (p.snap.clone(), p.at, p.settings.pets.clone(), p.settings.phrases.clone(), p.settings.phrase_secs)
        };
        let Some(b) = snap.current else { return };
        self.seen = Some(b.clone());
        let sec = Self::elapsed(&b, at, snap.reduced);
        if !self.measure(window) {
            return cx.notify(); // o primeiro desenho ainda não aconteceu
        }
        let turn = (sec / every as f32) as i64;
        let fresh = turn != self.turn;
        if fresh && b.kind != Kind::Eye {
            self.turn = turn;
            self.phrase = cx.global_mut::<Phrases>().0.next(&phrases);
        }
        if snap.reduced {
            // sem movimento: poses paradas, redesenhadas só quando o texto muda
            self.sim = None;
            if fresh {
                cx.notify();
            }
            return;
        }
        let mode = if b.kind == Kind::Eye {
            Mode::Eye
        } else if guided(&b) {
            Mode::Guided
        } else {
            Mode::Free
        };
        let z = self.dots as f32 / window.scale_factor();
        let sizes = &self.sizes;
        let sim = self.sim.get_or_insert_with(|| Sim::new(&pets, z, mode, sizes, fastrand::u64(..)));
        let total = b.total_ms as f32 / 1000.;
        match mode {
            Mode::Eye => {
                // a mariposa atravessa a tela em um vaivém largo, para os olhos terem o que seguir
                let k = (sec / total).min(1.);
                let y = 0.64 + 0.06 * (k * 11.).sin() + 0.02 * (k * 31. + 1.).sin();
                sim.world.borrow_mut().moth = Some((sizes.w * (1. - (k * 1.12 - 0.06)), sizes.h * y));
            }
            Mode::Guided => {
                let now = stretch::at(sec, total);
                if self.step != Some(now.step) {
                    // a cada movimento, outro pet vira instrutor
                    self.step = Some(now.step);
                    sim.coach(self.coach % sim.len());
                    self.coach += 1;
                }
                sim.world.borrow_mut().pose = if now.walking { Move::Stand } else { POSES[now.step].mv };
                if fresh && turn > 0 && !self.phrase.is_empty() {
                    // a linha principal é a instrução; a frase sai da boca de um dos pets
                    let mut w = sim.world.borrow_mut();
                    let free: Vec<usize> = (0..w.pets.len()).filter(|i| w.pets[*i].doing != Doing::Coach || w.pets.len() == 1).collect();
                    let who = w.any(&free);
                    w.say(who, self.phrase.clone(), (every as f32 - 1.).min(8.));
                }
            }
            Mode::Free => {}
        }
        sim.step(dt);
        cx.notify();
    }

    /// Atualiza as medidas se a janela ou o texto mudaram. `false` enquanto não há o que medir.
    fn measure(&mut self, window: &Window) -> bool {
        let v = window.viewport_size();
        let (w, h) = (f32::from(v.width), f32::from(v.height));
        let new = {
            let p = self.probe.borrow();
            if p.buttons.is_empty() || h < 100. {
                return false;
            }
            let half = p.text.iter().chain(&p.buttons).map(|r| (r.r - w / 2.).min(w * 0.3)).fold(200., f32::max);
            let bottom = p.text.iter().chain(&p.buttons).map(|r| r.b).fold(0., f32::max);
            Sizes { w, h, text: Rect { l: w / 2. - half, r: w / 2. + half, t: 0., b: bottom }, buttons: p.buttons.clone() }
        };
        if new != self.sizes {
            // igual para todos os pets: o porte está no desenho
            self.dots = stage::dots((h * 0.3 / 76.).floor().clamp(2., 9.), window);
            if let Some(s) = &self.sim {
                s.world.borrow_mut().measure(&new);
            }
            self.sizes = new;
        }
        true
    }

    /// Poses paradas e nítidas, para quem prefere menos animação.
    fn still(&self, b: &BreakView, pets: &[String], z: f32) -> Vec<Placed> {
        let (w, h, n) = (self.sizes.w, self.sizes.h, pets.len());
        let sec = (b.total_ms - b.left_ms) as f32 / 1000.;
        let pose = guided(b).then(|| stretch::at(sec, b.total_ms as f32 / 1000.));
        let gap = (76. * z).min((w - 60. * z) / n as f32);
        let mut out: Vec<Placed> = pets
            .iter()
            .enumerate()
            .map(|(i, who)| {
                let mv = match pose {
                    _ if b.kind == Kind::Eye => Move::Hunt,
                    Some(p) if i == p.step % n => POSES[p.step].mv,
                    _ => Move::Sit,
                };
                let x = w / 2. + (i as f32 - (n as f32 - 1.) / 2.) * gap;
                Placed { item: Item::Pet { who: who.clone(), mv, secs: 0., flip: i as f32 >= n as f32 / 2., still: true }, x, y: h - 7. * z, depth: i as f32 }
            })
            .collect();
        if b.kind == Kind::Eye {
            out.push(Placed { item: Item::Fx { name: "moth", frame: 0, fade: 0 }, x: w * 0.72, y: h * 0.64, depth: 9000. });
        }
        out
    }

    fn content(&self, b: &BreakView, t: &Theme, h: f32) -> impl IntoElement {
        let sec = (b.total_ms - b.left_ms) as f32 / 1000.;
        let pose = guided(b).then(|| stretch::at(sec, b.total_ms as f32 / 1000.));
        let tip: String = match pose {
            _ if b.kind == Kind::Eye => EYE.into(),
            Some(p) => POSES[p.step].text.into(),
            None => self.phrase.clone(),
        };
        let unit = [(620., 6.), (820., 9.), (1000., 11.), (1300., 13.)].iter().find(|(max, _)| h <= *max).map_or(18., |u| u.1);
        let big = (h * 0.027).clamp(18., 30.);
        let small = h <= 620.;
        let action = |id: &'static str, label: String, m: Msg, main: bool, off: bool| {
            let (a, ring) = (t.ink, self.probe.clone());
            press(id, label.clone(), t)
                .relative()
                .flex()
                .items_center()
                .gap(px(8.))
                .bg(if main { t.button } else { t.panel })
                .when(main, |d| d.border_color(t.button).text_color(t.button_ink))
                .rounded(px(15.))
                .px(px(if small { 14. } else { 20. }))
                .py(px(if small { 7. } else { 11. }))
                .text_size(px(16.))
                .font_weight(FontWeight::BOLD)
                .when(off, |d| d.opacity(0.55).cursor_not_allowed().tab_stop(false))
                .when(!off, |d| d.hover(move |s| s.border_color(a)).on_click(move |_, _, cx| send(m.clone(), cx)))
                .child(label)
                .when(main, |d| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .opacity(0.8)
                            .border_1()
                            .border_color(t.button_ink)
                            .rounded(px(6.))
                            .px(px(6.))
                            .child("Esc"),
                    )
                })
                .child(note_place(ring, true))
        };
        let snooze = match b.snoozes_left {
            0 => "Sem adiamentos".to_string(),
            1 => "Adiar 5 min (resta 1)".to_string(),
            n => format!("Adiar 5 min (restam {n})"),
        };
        div()
            .relative()
            .h(relative(0.62))
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .pt(px(h * 0.03))
            .px(relative(0.06))
            .child(
                div()
                    .id("nome")
                    .role(Role::Heading)
                    .aria_label(b.name.clone())
                    .text_size(px((h * 0.03).clamp(20., 36.)))
                    .line_height(relative(1.45))
                    .font_weight(FontWeight::BOLD)
                    .child(b.name.clone()),
            )
            .child(div().mt(px(h * 0.022)).mb(px(h * 0.026)).child(digits(clock(b.left_ms), unit, t.ink)))
            .when_some(pose, |d, p| {
                d.child(div().flex().gap(px(10.)).mb(px(h * 0.016)).children(POSES.iter().enumerate().map(|(i, x)| {
                    let on = i == p.step;
                    div()
                        .relative()
                        .overflow_hidden()
                        .px(px(16.))
                        .py(px(6.))
                        .rounded(px(12.))
                        .bg(if on { t.panel } else { t.panel.opacity(0.62) })
                        .text_color(if on { t.ink } else { t.ink_2 })
                        .when(on, |d| d.font_weight(FontWeight::BOLD))
                        .child(x.title)
                        .when(on && !p.walking, |d| d.child(div().absolute().left_0().bottom_0().h(px(4.)).w(relative(p.into.clamp(0., 1.))).bg(t.focus_soft)))
                })))
            })
            .child(
                div()
                    .id("frase")
                    .role(Role::Status)
                    .aria_label(tip.clone())
                    .relative()
                    .max_w(px(big * 30.))
                    .min_h(px(big * if small { 1.4 } else { 2.8 }))
                    .text_size(px(big))
                    .line_height(relative(1.4))
                    .text_center()
                    .child(tip)
                    .child(note_place(self.probe.clone(), false)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(12.))
                    .mt(px(h * 0.026))
                    .child(action("adiar", snooze, Msg::Snooze, false, b.snoozes_left == 0))
                    .child(action("pular", "Pular".into(), Msg::SkipBreak, false, false))
                    .child(action("sair", "Sair da pausa".into(), Msg::LeaveBreak, true, false)),
            )
    }
}

/// Anota onde o elemento foi desenhado: é o que os pets precisam evitar.
fn note_place(p: Probes, button: bool) -> impl IntoElement {
    canvas(
        move |b, _, _| {
            let r = Rect { l: b.left().into(), r: b.right().into(), t: b.top().into(), b: b.bottom().into() };
            let mut p = p.borrow_mut();
            if button { p.buttons.push(r) } else { p.text.push(r) }
        },
        |_, _, _, _| (),
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::of(window, cx);
        let (snap, veil, pets) = {
            let p = pomo(cx).read(cx);
            (p.snap.clone(), p.settings.veil as f32 / 100., p.settings.pets.clone())
        };
        let h = f32::from(window.viewport_size().height);
        // sem o KWin não há desfoque, e texto nítido atrás do cronômetro atrapalha a leitura
        #[cfg(target_os = "linux")]
        let veil = if crate::system::monitor::kwin_ready() { veil } else { veil.max(0.92) };
        let cover = div().absolute().size_full().bg(t.bg.opacity(veil));
        let root = div()
            .id("pausa")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .text_color(t.ink)
            .font_family("Zen Maru Gothic")
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(15.))
            .line_height(px(21.5))
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PrevField, window, cx| window.focus_prev(cx))
            .on_key_down(|e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    send(Msg::LeaveBreak, cx);
                }
            })
            .map(|d| {
                if snap.reduced {
                    d.child(cover)
                } else {
                    d.child(cover.with_animation("chegada", Animation::new(Duration::from_millis(500)), |d, k| d.opacity(k)))
                }
            });
        // no instante em que a pausa acaba o retrato já não a tem, mas a janela ainda existe
        let Some(b) = snap.current.or(self.seen.clone()).filter(|_| self.lead) else { return root };

        let (items, speech) = match &self.sim {
            Some(s) => {
                let w = s.world.borrow();
                let speech = w.said.as_ref().map(|s| {
                    let p = &w.pets[s.pet];
                    let x = p.x.clamp(180., (w.w - 180.).max(180.));
                    // perto do texto, o balão desce: ele nunca pode cobrir os botões
                    let under = &self.sizes.text;
                    let top = if x + 170. > under.l && x - 170. < under.r { under.b + 72. } else { 72. };
                    (s.text.clone(), x, (p.y - meta().tall(&p.who) * w.z - 6. * w.z).max(top))
                });
                (stage::scene(&w), speech)
            }
            None if snap.reduced && self.sizes.h > 0. => (self.still(&b, &pets, self.dots as f32 / window.scale_factor()), None),
            None => (vec![], None),
        };
        let dots = self.dots;
        *self.probe.borrow_mut() = Probe::default();
        root.on_mouse_move(cx.listener(|o, e: &MouseMoveEvent, _, _| {
            if let Some(s) = &mut o.sim {
                s.point(e.position.x.into(), e.position.y.into());
            }
        }))
        .on_hover(cx.listener(|o, inside: &bool, _, _| {
            if let (false, Some(s)) = (*inside, &mut o.sim) {
                s.leave();
            }
        }))
        .child(canvas(|_, _, _| (), move |bounds, _, window, cx| stage::paint(items, dots, bounds, window, cx)).absolute().size_full())
        .child(self.content(&b, &t, h))
        .when_some(speech, |d, (text, x, y)| {
            d.child(
                div().absolute().left(px(x - 170.)).w(px(340.)).bottom(px(h - y)).flex().justify_center().child(
                    div()
                        .max_w(px(320.))
                        .px(px(14.))
                        .py(px(8.))
                        .rounded(px(12.))
                        .bg(t.panel)
                        .border_2()
                        .border_color(t.ink)
                        .font_weight(FontWeight::BOLD)
                        .line_height(px(20.))
                        .text_center()
                        .child(text),
                ),
            )
        })
    }
}
