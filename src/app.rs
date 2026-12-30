//! O estado do app. Uma única entidade do GPUI é dona do cronômetro, dos ajustes e do banco;
//! janelas a observam, e bandeja, atalhos e linha de comando só lhe mandam mensagens.

use crate::core::settings::{OnClose, Settings};
use crate::core::storage::{Bucket, Stats, Store};
use crate::core::timer::{Engine, Event, Kind, Phase};
use crate::system::audio::{Audio, Sound};
use crate::system::monitor::{self, Monitor};
use crate::system::shortcuts::{Report, Shortcuts};
use crate::system::tray::{Look, STEPS, Tray, View};
use crate::windows;
use chrono::{Duration as Days, Local, TimeZone};
use futures::StreamExt;
use gpui::{App, AppContext, Context, Entity, Global};
use std::time::{Duration, Instant};

const FLUSH_EVERY: u32 = 30; // segundos entre gravações do tempo acumulado
const TOMORROW_HOUR: u32 = 6; // "até amanhã" = 6h da manhã seguinte

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    History,
    Settings,
}

#[derive(Clone, Debug)]
pub enum Msg {
    Toggle,
    SkipRound,
    Reset,
    TakeNow(Kind),
    Snooze,
    SkipBreak,
    LeaveBreak,
    SuspendHour,
    SuspendTomorrow,
    Resume,
    Show,
    ShowHide,
    Panel(Tab),
    Compact(bool),
    Preview(Sound),
    Quit,
}
pub type Sender = futures::channel::mpsc::UnboundedSender<Msg>;
pub type Receiver = futures::channel::mpsc::UnboundedReceiver<Msg>;

/// O que precisa acontecer fora da entidade depois de uma mudança: abrir e fechar janelas, avisar, sair.
#[derive(Debug, PartialEq)]
pub enum Effect {
    OpenOverlay,
    CloseOverlay,
    ShowMain,
    ToggleMain,
    HideMain,
    Panel(Tab),
    Compact(bool),
    OnTop(bool),
    Notify(String, String),
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BreakView {
    pub kind: Kind,
    pub name: String,
    pub total_ms: i64,
    pub left_ms: i64,
    pub with_stretch: bool,
    pub snoozes_left: u8,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Reminder {
    pub on: bool,
    pub name: String,
    pub minutes: i64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Waiting {
    Fullscreen,
    Presenting,
    Dnd,
}

/// Retrato do que as janelas mostram. Elas só são redesenhadas quando algo aqui muda.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub phase: Phase,
    pub running: bool,
    pub left_ms: i64,
    pub total_ms: i64,
    pub round: u32,
    pub rounds: u32,
    pub current: Option<BreakView>,
    pub waiting: Option<Waiting>,
    pub away: bool,
    pub eye: Reminder,
    pub stretch: Reminder,
    pub suspended_until: Option<i64>,
    pub today: Bucket,
    /// `None` = quem decide é a aparência da janela (Windows).
    pub dark: Option<bool>,
    pub reduced: bool,
}

pub struct Pomo {
    pub engine: Engine,
    store: Store,
    pub settings: Settings,
    monitor: Monitor,
    audio: Audio,
    tray: Tray,
    shortcuts: Shortcuts,
    today: Bucket,
    last_view: View,
    since_flush: u32,
    was_minimized: bool,
    pub snap: Snapshot,
    /// Quando o retrato foi tirado: a pausa anima entre um segundo e outro.
    pub at: Instant,
}

pub struct Shared(pub Entity<Pomo>);
impl Global for Shared {}

/// Atalho para a entidade do app.
pub fn pomo(cx: &App) -> Entity<Pomo> {
    cx.global::<Shared>().0.clone()
}

/// Porta de entrada de todos os comandos, venham de onde vierem.
pub fn send(m: Msg, cx: &mut App) {
    let fx = pomo(cx).update(cx, |p, cx| p.handle(m, cx));
    perform(fx, cx);
}

/// Altera os ajustes e aplica na hora.
pub fn change(cx: &mut App, f: impl FnOnce(&mut Settings)) {
    let fx = pomo(cx).update(cx, |p, cx| {
        let mut s = p.settings.clone();
        f(&mut s);
        p.apply(s, cx)
    });
    perform(fx, cx);
}

/// Mexe nas janelas só depois que o evento atual termina. O comando pode ter vindo de dentro de uma
/// delas (o Esc da pausa, por exemplo), e o GPUI não deixa alterar uma janela enquanto ela o processa.
fn perform(fx: Vec<Effect>, cx: &mut App) {
    if !fx.is_empty() {
        cx.defer(|cx| windows::run(fx, cx));
    }
}

pub fn start(store: Store, tx: Sender, mut rx: Receiver, cx: &mut App) {
    let p = cx.new(|_| Pomo::new(store, tx));
    cx.set_global(Shared(p));
    cx.spawn(async move |cx| {
        while let Some(m) = rx.next().await {
            cx.update(|cx| send(m, cx));
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let second = Duration::from_secs(1);
        let (mut last, mut next) = (Instant::now(), Instant::now() + second);
        loop {
            cx.background_executor().timer(next.saturating_duration_since(Instant::now())).await;
            let now = Instant::now();
            let gap = now - last;
            last = now;
            next += second;
            if next < now {
                next = now + second;
            }
            // Salto grande = o computador dormiu. Esse tempo não foi de trabalho.
            let d = if gap > Duration::from_secs(15) { 0 } else { gap.as_millis() as i64 };
            cx.update(|cx| {
                let fx = pomo(cx).update(cx, |p, cx| p.second(d, cx));
                perform(fx, cx);
            });
        }
    })
    .detach();
}

impl Pomo {
    pub fn new(store: Store, tx: Sender) -> Self {
        let settings = store.settings();
        let mut engine = Engine::new(settings.timer());
        let now = Local::now().timestamp();
        engine.suspended_until = store.get("suspended_until").and_then(|v| v.parse().ok()).filter(|t| *t > now);
        let today = store.today();
        let v = view(&engine, &today);
        let monitor = Monitor::start(settings.idle_secs);
        #[cfg(target_os = "linux")]
        if settings.always_on_top {
            monitor::kwin(Some(true), "");
        }
        let mut shortcuts = Shortcuts::new(tx.clone());
        shortcuts.apply(&settings);
        let snap = snapshot(&engine, &settings, &today, monitor.read());
        Pomo {
            tray: Tray::new(tx, &v),
            audio: Audio::start(),
            engine,
            store,
            settings,
            monitor,
            shortcuts,
            today,
            last_view: v,
            since_flush: 0,
            was_minimized: false,
            snap,
            at: Instant::now(),
        }
    }

    pub fn second(&mut self, d: i64, cx: &mut Context<Self>) -> Vec<Effect> {
        let sense = self.monitor.read();
        let ev = self.engine.tick(d, sense.env, Local::now().timestamp());
        let s = &self.settings;
        let in_break = self.engine.current.is_some();
        let focusing = self.engine.running && self.engine.phase == Phase::Focus && !in_break && !sense.env.away() && self.engine.suspended_until.is_none();
        if (in_break && s.tick_break) || (focusing && s.tick_focus) {
            self.audio.play(Sound::Tick, &s.sound_tick, s.tick_volume);
        }
        let mut fx = self.react(ev);
        if sense.minimized && !self.was_minimized && self.settings.minimize_to_tray && self.tray.visible() {
            fx.push(Effect::HideMain);
        }
        self.was_minimized = sense.minimized;
        self.since_flush += 1;
        if self.since_flush >= FLUSH_EVERY {
            self.flush();
        }
        self.publish(cx);
        fx
    }

    fn react(&mut self, events: Vec<Event>) -> Vec<Effect> {
        let mut fx = vec![];
        let was_open = events.iter().any(|e| matches!(e, Event::BreakEnded { .. }));
        for e in events {
            match e {
                Event::BreakStarted(_) => {
                    self.alert(Sound::Break);
                    fx.push(Effect::OpenOverlay);
                }
                Event::BreakEnded { kind, done, ms } => {
                    self.record(kind.key(), done, ms);
                    if done {
                        self.alert(Sound::End);
                    }
                }
                Event::FocusDone { ms } => self.record("focus", true, ms),
                Event::FocusStarted => self.alert(Sound::Focus),
                Event::Held(k) if self.settings.notify_held => {
                    let body = "Quando você sair da tela cheia ou do Não Perturbe, a pausa começa.";
                    fx.push(Effect::Notify(break_name(&self.settings, k), body.into()));
                }
                Event::Held(_) => {}
                Event::Resumed => self.save_suspension(),
            }
        }
        if was_open && self.engine.current.is_none() {
            fx.push(Effect::CloseOverlay);
        }
        fx
    }

    fn alert(&self, s: Sound) {
        let c = &self.settings;
        if c.alert_on {
            self.audio.play(s, self.sound_file(s), c.alert_volume);
        }
    }
    fn sound_file(&self, s: Sound) -> &str {
        let c = &self.settings;
        match s {
            Sound::Focus => &c.sound_focus,
            Sound::Break => &c.sound_break,
            Sound::End => &c.sound_end,
            Sound::Tick => &c.sound_tick,
        }
    }

    fn record(&mut self, kind: &str, done: bool, ms: i64) {
        self.flush();
        if let Err(e) = self.store.add_event(kind, done, ms) {
            eprintln!("falha ao gravar evento: {e}");
        }
        self.today = self.store.today();
    }

    /// Só zera o acumulado depois que o banco confirmou a gravação.
    pub fn flush(&mut self) {
        self.since_flush = 0;
        let (f, a) = (self.engine.unsaved_focus_ms, self.engine.unsaved_active_ms);
        if a > 0 {
            match self.store.add_time(f, a) {
                Ok(()) => {
                    self.engine.unsaved_focus_ms = 0;
                    self.engine.unsaved_active_ms = 0;
                }
                Err(e) => eprintln!("falha ao gravar tempo: {e}"),
            }
        }
        self.today = self.store.today();
    }

    pub fn stats(&mut self) -> Result<Stats, String> {
        self.flush();
        self.store.stats().map_err(|e| e.to_string())
    }
    pub fn keys(&self) -> &Report {
        &self.shortcuts.report
    }

    fn handle(&mut self, m: Msg, cx: &mut Context<Self>) -> Vec<Effect> {
        let snoozed = matches!(m, Msg::Snooze);
        let ev = match m {
            Msg::Toggle => self.engine.toggle(),
            Msg::SkipRound => self.engine.skip_round(),
            Msg::Reset => self.engine.reset(),
            Msg::TakeNow(k) => self.engine.take_now(k),
            Msg::Snooze => {
                self.engine.snooze();
                vec![]
            }
            Msg::SkipBreak => self.engine.skip_break(),
            Msg::LeaveBreak => self.engine.leave_break(),
            Msg::SuspendHour => self.suspend(Local::now() + Days::hours(1)),
            Msg::SuspendTomorrow => {
                let now = Local::now();
                let six = |d: chrono::NaiveDate| d.and_hms_opt(TOMORROW_HOUR, 0, 0).and_then(|t| Local.from_local_datetime(&t).earliest());
                self.suspend(six(now.date_naive() + Days::days(1)).unwrap_or(now + Days::hours(12)))
            }
            Msg::Resume => self.engine.resume(),
            Msg::Show => return vec![Effect::ShowMain],
            Msg::ShowHide => return vec![Effect::ToggleMain],
            Msg::Panel(t) => return vec![Effect::Panel(t)],
            Msg::Compact(on) => return vec![Effect::Compact(on)],
            Msg::Preview(s) => {
                let vol = if s == Sound::Tick { self.settings.tick_volume } else { self.settings.alert_volume };
                self.audio.play(s, self.sound_file(s), vol);
                return vec![];
            }
            Msg::Quit => {
                self.flush();
                self.shortcuts.release();
                monitor::shutdown();
                return vec![Effect::Quit];
            }
        };
        let mut fx = self.react(ev);
        if snoozed && self.engine.current.is_none() {
            fx.push(Effect::CloseOverlay);
        }
        self.publish(cx);
        fx
    }

    fn suspend(&mut self, until: chrono::DateTime<Local>) -> Vec<Event> {
        let ev = self.engine.suspend(until.timestamp());
        self.save_suspension();
        ev
    }
    fn save_suspension(&self) {
        let v = self.engine.suspended_until.map(|t| t.to_string()).unwrap_or_default();
        let _ = self.store.set("suspended_until", &v);
    }

    fn apply(&mut self, s: Settings, cx: &mut Context<Self>) -> Vec<Effect> {
        let s = s.clean();
        if s == self.settings {
            return vec![];
        }
        if let Err(e) = self.store.save_settings(&s) {
            eprintln!("falha ao gravar ajustes: {e}");
        }
        let keys = |s: &Settings| (s.key_toggle.clone(), s.key_skip.clone(), s.key_window.clone(), s.key_suspend.clone());
        let rekey = keys(&s) != keys(&self.settings);
        let mut fx = vec![];
        if s.always_on_top != self.settings.always_on_top {
            fx.push(Effect::OnTop(s.always_on_top));
        }
        self.monitor.set_idle_secs(s.idle_secs);
        self.engine.set_config(s.timer());
        self.settings = s;
        if rekey {
            self.shortcuts.apply(&self.settings);
        }
        self.publish(cx);
        cx.notify(); // há ajustes que não aparecem no retrato
        fx
    }

    /// O que fazer quando a pessoa fecha a janela principal.
    pub fn closing(&self) -> Closing {
        match self.settings.on_close {
            OnClose::Quit => Closing::Quit,
            OnClose::Tray if self.tray.visible() => Closing::Hide,
            OnClose::Tray => Closing::Minimize,
        }
    }

    pub fn closing_would_hide(&self) -> bool {
        self.tray.visible()
    }

    fn publish(&mut self, cx: &mut Context<Self>) {
        let mut today = self.today.clone();
        today.focus_s += self.engine.unsaved_focus_ms / 1000;
        today.active_s += self.engine.unsaved_active_ms / 1000;
        let snap = snapshot(&self.engine, &self.settings, &today, self.monitor.read());
        self.at = Instant::now();
        if snap != self.snap {
            self.snap = snap;
            cx.notify();
        }
        let v = view(&self.engine, &today);
        if v != self.last_view {
            self.tray.update(&v);
            self.last_view = v;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Closing {
    Hide,
    /// Não há bandeja neste ambiente: minimizar evita que o app fique inalcançável.
    Minimize,
    Quit,
}

fn break_name(s: &Settings, k: Kind) -> String {
    match k {
        Kind::Eye => s.eye_name.clone(),
        Kind::Stretch => s.stretch_name.clone(),
        Kind::Short => "Pausa curta".into(),
        Kind::Long => "Pausa longa".into(),
    }
}

fn snapshot(e: &Engine, s: &Settings, today: &Bucket, sense: monitor::Sense) -> Snapshot {
    let minutes = |every: i64, spent: i64| ((every - spent).max(0) + 59_999) / 60_000;
    Snapshot {
        phase: e.phase,
        running: e.running,
        left_ms: e.left_ms,
        total_ms: e.total_ms,
        round: e.round,
        rounds: e.cfg.rounds,
        current: e.current.as_ref().map(|b| BreakView {
            kind: b.kind,
            name: break_name(s, b.kind),
            total_ms: b.total_ms,
            left_ms: b.left_ms,
            with_stretch: b.with_stretch,
            snoozes_left: e.snoozes_left(),
        }),
        waiting: e.pending.map(|_| match sense.env {
            x if x.fullscreen => Waiting::Fullscreen,
            x if x.presenting => Waiting::Presenting,
            _ => Waiting::Dnd,
        }),
        away: sense.env.away(),
        eye: Reminder { on: s.eye_on, name: s.eye_name.clone(), minutes: minutes(e.cfg.eye_every_ms, e.eye_ms) },
        stretch: Reminder { on: s.stretch_on, name: s.stretch_name.clone(), minutes: minutes(e.cfg.stretch_every_ms, e.stretch_ms) },
        suspended_until: e.suspended_until,
        // segundos quebrados mudariam o retrato a cada tique sem mudar nada na tela
        today: Bucket { focus_s: today.focus_s / 60 * 60, active_s: today.active_s / 60 * 60, ..today.clone() },
        dark: match s.theme.as_str() {
            "light" => Some(false),
            "dark" => Some(true),
            _ if cfg!(target_os = "linux") => Some(sense.dark),
            _ => None,
        },
        reduced: s.motion == "reduced" || (s.motion == "system" && sense.reduced_motion),
    }
}

fn minutes(ms: i64) -> String {
    match (ms + 59_999) / 60_000 {
        n if n >= 60 => format!("{} h {:02} min", n / 60, n % 60),
        n => format!("{n} min"),
    }
}

fn view(e: &Engine, today: &Bucket) -> View {
    let (look, left, total) = match (&e.suspended_until, &e.current) {
        (Some(_), _) => (Look::Suspended, 0, 1),
        (_, Some(b)) => {
            let l = match b.kind {
                Kind::Eye => Look::Eye,
                Kind::Stretch => Look::Stretch,
                Kind::Short => Look::Short,
                Kind::Long => Look::Long,
            };
            (l, b.left_ms, b.total_ms)
        }
        _ if !e.running => (Look::Paused, e.left_ms, e.total_ms),
        _ => (Look::Focus, e.left_ms, e.total_ms),
    };
    let title = match look {
        Look::Focus => format!("Foco: faltam {}", minutes(left)),
        Look::Short | Look::Long | Look::Stretch => format!("Pausa: faltam {}", minutes(left)),
        Look::Eye => "Descansando os olhos".into(),
        Look::Paused => format!("Parado, com {} pela frente", minutes(left)),
        Look::Suspended => {
            let t = Local.timestamp_opt(e.suspended_until.unwrap_or(0), 0).earliest();
            format!("Suspenso até {}", t.map(|t| t.format("%H:%M").to_string()).unwrap_or_default())
        }
    };
    View {
        look,
        step: if look == Look::Suspended { 0 } else { ((total - left).max(0) * STEPS as i64 / total.max(1)) as u32 },
        title,
        detail: format!("Hoje: {} de foco, {} pausas feitas, {} puladas", minutes(today.focus_s * 1000 / 60_000 * 60_000), today.taken, today.skipped),
        toggle_label: match look {
            Look::Focus => "Pausar o foco",
            Look::Suspended => "Retomar agora",
            _ if e.left_ms < e.total_ms => "Continuar o foco",
            _ => "Iniciar o foco",
        },
        suspended: look == Look::Suspended,
        in_break: e.current.is_some(),
    }
}
