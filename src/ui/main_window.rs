//! Janela principal: o cronômetro, os pets descansando e os atalhos do dia. Encolhida, vira só o relógio.

use super::digits::{clock, digits, paw};
use super::picker::Picker;
use super::stage::{self, Item, Placed};
use super::theme::Theme;
use super::widgets::{icon, press, tip};
use super::{NextField, PrevField, human};
use crate::app::{Msg, Snapshot, Tab, Waiting, change, pomo, send};
use crate::core::timer::{Kind, Phase};
use crate::pets::{Move, meta};
use chrono::{Local, TimeZone};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(100);

struct Napper {
    who: String,
    mv: Move,
    since: f32,
    until: f32,
}

pub struct Main {
    focus: FocusHandle,
    picker: Entity<Picker>,
    menu: bool,
    nappers: Vec<Napper>,
    puffs: Vec<(usize, f32)>,
    next_z: f32,
    born: Instant,
    running: bool,
    /// O que estava desenhado no último quadro: sem mudança, a janela não é redesenhada.
    shown: Vec<(Move, usize, usize)>,
    _subs: Vec<Subscription>,
}

impl Main {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let p = pomo(cx);
        let subs = vec![
            cx.observe(&p, |_, _, cx| cx.notify()),
            cx.observe_window_appearance(window, |_, _, cx| cx.notify()),
            cx.observe_window_visibility(window, |_, v, window, cx| {
                if !v.is_visible() {
                    crate::windows::main_hidden(window, cx);
                }
            }),
        ];
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this
                    .update_in(cx, |m, window, cx| {
                        if window.is_visible() {
                            m.tick(cx)
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Main {
            focus,
            picker: cx.new(|_| Picker::default()),
            menu: false,
            nappers: vec![],
            puffs: vec![],
            next_z: 6.,
            born: Instant::now(),
            running: false,
            shown: vec![],
            _subs: subs,
        }
    }

    fn time(&self) -> f32 {
        self.born.elapsed().as_secs_f32()
    }

    /// Durante o foco os pets ficam sempre em repouso, para não distrair.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let (snap, pets) = {
            let p = pomo(cx).read(cx);
            (p.snap.clone(), p.settings.pets.clone())
        };
        let t = self.time();
        let deep = snap.running && snap.suspended_until.is_none();
        if self.nappers.iter().map(|n| &n.who).ne(pets.iter()) || deep != self.running {
            self.running = deep;
            self.puffs.clear();
            self.nappers = pets.into_iter().map(|who| Napper { who, mv: Move::Rest, since: t, until: t }).collect();
        }
        for n in &mut self.nappers {
            if t >= n.until {
                let sleepy = match n.who.as_str() {
                    "kim" | "pretinho" => 0.6,
                    "duque" => 0.7,
                    "bob" => 0.85,
                    _ => 0.8,
                };
                let mv = match (deep, snap.reduced) {
                    (true, true) => Move::Sleep,
                    (false, true) => Move::Rest,
                    (true, _) if fastrand::f32() < sleepy => Move::Sleep,
                    (true, _) => Move::Rest,
                    _ if fastrand::f32() < 0.6 => Move::Rest,
                    _ => Move::Sit,
                };
                n.until = t + 25. + fastrand::f32() * 45.;
                if mv != n.mv {
                    (n.mv, n.since) = (mv, t);
                }
            }
        }
        self.puffs.retain(|p| t - p.1 < crate::pets::world::PUFF_SECS);
        if !snap.reduced && t > self.next_z && !self.nappers.is_empty() {
            self.next_z = t + 9.;
            let i = fastrand::usize(..self.nappers.len());
            if self.nappers[i].mv == Move::Sleep {
                self.puffs.push((i, t));
            }
        }
        let steps = self.puffs.iter().map(|p| ((t - p.1) * 5.) as usize + 1).sum::<usize>();
        let sprites = cx.global::<super::sprites::Shared>().0.clone();
        let now: Vec<_> =
            self.nappers.iter().map(|n| (n.mv, if snap.reduced { 0 } else { sprites.borrow().frame_at(&n.who, n.mv, t - n.since) }, steps)).collect();
        if now != self.shown {
            self.shown = now;
            cx.notify();
        }
    }

    fn note(s: &Snapshot) -> String {
        if let Some(t) = s.suspended_until {
            return format!("Volta às {}", Local.timestamp_opt(t, 0).earliest().map(|t| t.format("%H:%M").to_string()).unwrap_or_default());
        }
        match s.waiting {
            Some(Waiting::Fullscreen) => "Pausa esperando você sair da tela cheia",
            Some(Waiting::Presenting) => "Pausa esperando a apresentação acabar",
            Some(Waiting::Dnd) => "Pausa esperando o Não Perturbe",
            None if s.away && s.running => "Contagem parada até você voltar",
            None if s.phase != Phase::Focus && !s.running => "Quando quiser, é só começar",
            None => "",
        }
        .into()
    }

    /// Botão de iniciar ou pausar, igual nas duas versões da janela.
    fn play(s: &Snapshot, t: &Theme, id: &'static str, side: f32) -> Stateful<Div> {
        let going = s.running && s.suspended_until.is_none();
        let label = if s.suspended_until.is_some() {
            "Retomar"
        } else if going {
            "Pausar"
        } else {
            "Iniciar"
        };
        let hover = t.button.blend(t.focus_soft.opacity(0.18));
        press(id, label, t)
            .flex()
            .items_center()
            .justify_center()
            .bg(t.button)
            .border_color(t.button)
            .hover(move |s| s.bg(hover))
            .tooltip(tip(label))
            .child(icon(if going { "pause" } else { "play" }, side, t.button_ink))
            .on_click(|_, _, cx| send(Msg::Toggle, cx))
    }
    fn square(id: &'static str, label: &'static str, glyph: &'static str, m: Msg, t: &Theme) -> Stateful<Div> {
        let (a, b) = (t.panel_2, t.ink_2);
        press(id, label, t)
            .flex()
            .items_center()
            .justify_center()
            .size(px(42.))
            .rounded(px(13.))
            .bg(t.panel)
            .hover(move |s| s.bg(a).border_color(b))
            .tooltip(tip(label))
            .child(icon(glyph, 22., t.ink))
            .on_click(move |_, _, cx| send(m.clone(), cx))
    }

    fn compact(&self, s: &Snapshot, t: &Theme, w: f32) -> Div {
        let k = progress(s);
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(9.))
            .px(px(14.))
            .py(px(8.))
            .child(digits(clock(s.left_ms), if w < 200. { 4. } else { 6. }, t.ink))
            .child(div().w_full().h(px(8.)).rounded(px(2.)).overflow_hidden().bg(t.track).child(div().h_full().w(relative(k)).bg(t.phase(s.phase))))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(Self::play(s, t, "mini-play", 22.).w(px(40.)).h(px(36.)).rounded(px(13.)))
                    .child(Self::square("mini-pular", "Pular a rodada", "skip", Msg::SkipRound, t).w(px(40.)).h(px(36.)))
                    .child(Self::square("mini-expandir", "Expandir", "big", Msg::Compact(false), t).w(px(40.)).h(px(36.))),
            )
    }

    fn nav(&self, on_top: bool, w: f32, t: &Theme) -> impl IntoElement {
        let item = |id: &'static str, label: &'static str, glyph, on: bool| {
            let (a, b) = (t.panel_2, t.ink_2);
            press(id, label, t)
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .pt(px(7.))
                .pb(px(5.))
                .rounded(px(12.))
                .bg(if on { t.button } else { t.panel })
                .when(on, |d| d.border_color(t.button).text_color(t.button_ink))
                .when(!on, |d| d.hover(move |s| s.bg(a).border_color(b)))
                .text_size(px(12.))
                .line_height(px(16.))
                .child(icon(glyph, 22., if on { t.button_ink } else { t.ink }))
                .when(w >= 300., |d| d.child(label))
        };
        div()
            .flex()
            .gap(px(6.))
            .w_full()
            .max_w(px(380.))
            .px(px(12.))
            .pt(px(10.))
            .child(item("historico", "Histórico", "chart", false).on_click(|_, _, cx| send(Msg::Panel(Tab::History), cx)))
            .child(item("ajustes", "Ajustes", "gear", false).on_click(|_, _, cx| send(Msg::Panel(Tab::Settings), cx)))
            .child(
                item("topo", "No topo", "pin", on_top)
                    .aria_toggled(if on_top { Toggled::True } else { Toggled::False })
                    .tooltip(tip("Manter sempre acima das outras janelas"))
                    .on_click(|_, _, cx| change(cx, |s| s.always_on_top = !s.always_on_top)),
            )
            .child(item("compacto", "Compacto", "small", false).tooltip(tip("Encolher a janela")).on_click(|_, _, cx| send(Msg::Compact(true), cx)))
    }

    fn dial(&self, s: &Snapshot, t: &Theme, k: f32) -> impl IntoElement {
        let (done, track, accent) = (progress(s), t.track, t.phase(s.phase));
        // um dente por vez
        let teeth = if done > 0. { ((done * 60.) as usize).max(1) } else { 0 };
        let long = s.left_ms > 3_599_000;
        let side = 220. * k;
        div()
            .relative()
            .flex_none()
            .size(px(side))
            .mt(px(14.))
            .child(canvas(|_, _, _| (), move |b, _, window, _| ring(b, teeth, accent, track, window)).absolute().size_full())
            .child(
                div()
                    .absolute()
                    .top(px(56. * k))
                    .left(px(20. * k))
                    .right(px(20. * k))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(div().font_weight(FontWeight::BOLD).text_size(px(17. * k)).line_height(px(20. * k)).text_color(accent).child(
                        match (s.suspended_until, s.phase) {
                            (Some(_), _) => "Suspenso",
                            (_, Phase::Focus) => "Foco",
                            (_, Phase::Short) => "Pausa curta",
                            (_, Phase::Long) => "Pausa longa",
                        },
                    ))
                    .child(div().my(px(if long { 16. } else { 9. } * k)).child(digits(clock(s.left_ms), if long { 4. } else { 6. } * k, t.ink)))
                    .child(div().text_size(px(12.5 * k)).line_height(px(16. * k)).text_center().text_color(t.ink_2).child(Self::note(s))),
            )
    }

    /// Lado a lado e no mesmo aumento, para a diferença de porte aparecer; se faltar largura, encostam um no outro.
    fn stage(&self, reduced: bool, t: &Theme) -> impl IntoElement {
        let now = self.time();
        let pets: Vec<_> = self.nappers.iter().map(|n| (n.who.clone(), n.mv, now - n.since)).collect();
        let puffs: Vec<_> = self.puffs.iter().map(|(i, at)| (*i, now - at)).collect();
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .mt(px(14.))
            .relative()
            .overflow_hidden()
            .bg(t.grass)
            .child(div().absolute().left_0().right_0().bottom_0().h(px(30.)).bg(t.grass_2))
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, window, cx| {
                        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                        let n = pets.len() as f32;
                        if pets.is_empty() || h < 60. {
                            return;
                        }
                        let dir = |i: usize| if n > 1. && i as f32 >= n / 2. { -1. } else { 1. };
                        let spans: Vec<_> = pets.iter().enumerate().map(|(i, p)| meta().span(&p.0, dir(i))).collect();
                        let sum: f32 = spans.iter().map(|s| s.0 + s.1).sum();
                        let zoom = ((h - 10.) / meta().tallest()).floor().min(((w - 8.) / (sum * 0.74)).floor()).clamp(1., 4.);
                        let dots = stage::dots(zoom, window);
                        let z = dots as f32 / window.scale_factor();
                        let gap = if n > 1. { (((w - 8.) / z - sum) / (n - 1.)).min(3.) } else { 0. };
                        let mut x = w / 2. - (sum + gap * (n - 1.)) * z / 2.;
                        let y = h - 9.;
                        let mut items = vec![];
                        for (i, (who, mv, secs)) in pets.into_iter().enumerate() {
                            let at = x + spans[i].0 * z;
                            x += (spans[i].0 + spans[i].1 + gap) * z;
                            for (_, age) in puffs.iter().filter(|p| p.0 == i) {
                                let size = meta().size(&who);
                                items.push(stage::puff("z", at + dir(i) * 16. * size * z, y - (27. * size + 6.) * z, *age));
                            }
                            items.push(Placed { item: Item::Pet { who, mv, secs, flip: dir(i) < 0., still: reduced }, x: at, y, depth: i as f32 });
                        }
                        stage::paint(items, dots, b, window, cx);
                    },
                )
                .absolute()
                .size_full(),
            )
    }

    fn footer(&mut self, s: &Snapshot, t: &Theme, h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let next = |id: &'static str, r: &crate::app::Reminder, k: Kind| {
            let (a, b) = (t.panel_2, t.ink_2);
            let when = if r.minutes <= 0 { "a qualquer momento".to_string() } else { format!("em {} min", r.minutes) };
            press(id, format!("{}, {when}. Fazer agora", r.name), t)
                .flex_1()
                .min_w_0()
                .rounded(px(12.))
                .px(px(10.))
                .py(px(6.))
                .line_height(px(17.))
                .hover(move |s| s.bg(a).border_color(b))
                .tooltip(tip("Fazer agora"))
                .child(div().text_size(px(13.)).font_weight(FontWeight::BOLD).truncate().child(r.name.clone()))
                .child(div().text_size(px(12.5)).text_color(t.ink_2).child(when))
                .on_click(move |_, _, cx| send(Msg::TakeNow(k), cx))
        };
        let count = |n: i64, one, many| super::plural(n, one, many);
        let today =
            format!("Hoje: {} de foco, {}, {}", human(s.today.focus_s), count(s.today.taken, "pausa", "pausas"), count(s.today.skipped, "pulada", "puladas"));
        let suspended = s.suspended_until.is_some();
        let hover = t.panel_2;
        let menu = self.menu.then(|| {
            let item = |id: &'static str, label: &'static str, m: Msg| {
                press(id, label, t)
                    .role(Role::MenuItem)
                    .border_color(transparent_black())
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(9.))
                    .hover(move |s| s.bg(hover))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = false;
                        send(m.clone(), cx);
                        cx.notify();
                    }))
            };
            deferred(
                div()
                    .id("menu")
                    .role(Role::Menu)
                    .occlude()
                    .absolute()
                    .right_0()
                    .bottom(px(38.))
                    .p(px(5.))
                    .rounded(px(13.))
                    .bg(t.panel)
                    .border(px(1.5))
                    .border_color(t.line)
                    .shadow_lg()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.menu = false;
                        cx.notify();
                    }))
                    .child(item("uma-hora", "Pausar por 1 hora", Msg::SuspendHour))
                    .child(item("ate-amanha", "Pausar até amanhã", Msg::SuspendTomorrow)),
            )
        });
        div().flex_none().w_full().flex().justify_center().bg(t.panel).child(
            div()
                .w_full()
                .max_w(px(380.))
                .px(px(12.))
                .pt(px(11.))
                .pb(px(12.))
                .flex()
                .flex_col()
                .gap(px(9.))
                .child(self.picker.clone())
                .when(h > 640. && (s.eye.on || s.stretch.on), |d| {
                    d.child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .when(s.eye.on, |d| d.child(next("olhos", &s.eye, Kind::Eye)))
                            .when(s.stretch.on, |d| d.child(next("alongar", &s.stretch, Kind::Stretch))),
                    )
                })
                .child(
                    div()
                        .relative()
                        .flex()
                        .justify_between()
                        .items_center()
                        .gap(px(8.))
                        .child(div().flex_1().min_w_0().text_size(px(12.5)).line_height(px(16.)).text_color(t.ink_2).child(today))
                        .child(
                            press("suspender", if suspended { "Retomar" } else { "Suspender" }, t)
                                .when(!suspended, |d| d.aria_expanded(self.menu))
                                .flex()
                                .flex_none()
                                .gap(px(5.))
                                .items_center()
                                .text_size(px(13.))
                                .px(px(10.))
                                .py(px(3.))
                                .rounded(px(10.))
                                .hover(move |s| s.bg(hover))
                                .child(icon("moon", 16., t.ink))
                                .child(if suspended { "Retomar" } else { "Suspender" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if suspended {
                                        send(Msg::Resume, cx)
                                    } else {
                                        this.menu = !this.menu
                                    }
                                    cx.notify();
                                })),
                        )
                        .children(menu),
                ),
        )
    }
}

fn progress(s: &Snapshot) -> f32 {
    (1. - s.left_ms as f32 / s.total_ms.max(1) as f32).clamp(0., 1.)
}

/// Anel de 60 dentes, começando ao meio-dia.
fn ring(b: Bounds<Pixels>, done: usize, on: Hsla, off: Hsla, window: &mut Window) {
    let k = f32::from(b.size.width) / 220.;
    let at = |deg: f32, r: f32| {
        let a = (deg - 90.).to_radians();
        b.center() + point(px(a.cos() * r * k), px(a.sin() * r * k))
    };
    for (range, color) in [(0..done, on), (done..60, off)] {
        let mut p = PathBuilder::fill();
        for i in range {
            let a = i as f32 * 6. + 0.9;
            p.add_polygon(&[at(a, 92.5), at(a, 105.5), at(a + 2.1, 105.6), at(a + 4.2, 105.5), at(a + 4.2, 92.5), at(a + 2.1, 92.4)], true);
        }
        if let Ok(p) = p.build() {
            window.paint_path(p, color);
        }
    }
}

impl Focusable for Main {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::of(window, cx);
        let (s, on_top) = {
            let p = pomo(cx).read(cx);
            (p.snap.clone(), p.settings.always_on_top)
        };
        let v = window.viewport_size();
        let (w, h) = (f32::from(v.width), f32::from(v.height));
        let root = div()
            .id("principal")
            .track_focus(&self.focus)
            .size_full()
            .bg(t.bg)
            .text_color(t.ink)
            .font_family("Zen Maru Gothic")
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(15.))
            .line_height(px(21.5))
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PrevField, window, cx| window.focus_prev(cx))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| match e.keystroke.key.as_str() {
                "space" if this.focus.is_focused(window) && !e.is_held => send(Msg::Toggle, cx),
                "escape" => {
                    this.menu = false;
                    cx.notify();
                }
                _ => {}
            }));
        if w < 260. || h < 260. {
            return root.child(self.compact(&s, &t, w));
        }
        let rounds = (1..=s.rounds).map(|i| {
            let past = i < s.round || (i == s.round && s.phase != Phase::Focus);
            paw(
                2.,
                if past {
                    t.focus_soft
                } else if i == s.round {
                    t.ink_2
                } else {
                    t.track
                },
            )
        });
        let k = if h <= 400. { 0.72 } else { 1. };
        root.child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .child(self.nav(on_top, w, &t))
                .child(self.dial(&s, &t, k))
                .when(h > 400., |d| {
                    let label = format!("Rodada {} de {}", s.round, s.rounds);
                    d.child(
                        div()
                            .id("rodadas")
                            .role(Role::Image)
                            .aria_label(label.clone())
                            .tooltip(tip(label))
                            .flex()
                            .gap(px(9.))
                            .h(px(16.))
                            .mt(px(8.))
                            .children(rounds),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(14.))
                        .mt(px(10.))
                        .child(Self::square("recomecar", "Recomeçar a rodada", "reset", Msg::Reset, &t))
                        .child(Self::play(&s, &t, "iniciar", 27.).w(px(60.)).h(px(52.)).rounded(px(16.)))
                        .child(Self::square("pular", "Pular a rodada", "skip", Msg::SkipRound, &t)),
                )
                .map(|d| if h > 560. { d.child(self.stage(s.reduced, &t)) } else { d.child(div().flex_1()) })
                .when(h > 480., |d| d.child(self.footer(&s, &t, h, cx))),
        )
    }
}
