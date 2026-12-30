//! Máquina de estados do Pomodengo: ciclo Pomodoro + pausas ergonômicas.
//!
//! Este módulo é puro: não conhece relógio, janela nem sistema operacional.
//! Quem chama informa quanto tempo passou (`delta_ms`) e como está o ambiente (`Env`),
//! e recebe de volta a lista de acontecimentos. Por isso tudo aqui é testável.

pub const SNOOZE_MS: i64 = 5 * 60_000;
pub const MAX_SNOOZES: u8 = 3;
/// Se uma pausa ergonômica vence a menos disto do fim do foco, ela se funde à pausa do Pomodoro.
const MERGE_MS: i64 = 2 * 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Eye,
    Stretch,
    Short,
    Long,
}
impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Eye => "eye",
            Kind::Stretch => "stretch",
            Kind::Short => "short",
            Kind::Long => "long",
        }
    }
    fn is_pomodoro(self) -> bool {
        matches!(self, Kind::Short | Kind::Long)
    }
    fn slot(self) -> usize {
        match self {
            Kind::Eye => 0,
            Kind::Stretch => 1,
            _ => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Focus,
    Short,
    Long,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Break {
    pub kind: Kind,
    pub total_ms: i64,
    pub left_ms: i64,
    /// A pausa do Pomodoro também cumpre o alongamento que estava para vencer.
    pub with_stretch: bool,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub focus_ms: i64,
    pub short_ms: i64,
    pub long_ms: i64,
    pub rounds: u32,
    pub auto_breaks: bool,
    pub auto_focus: bool,
    pub eye_on: bool,
    pub eye_every_ms: i64,
    pub eye_ms: i64,
    pub stretch_on: bool,
    pub stretch_every_ms: i64,
    pub stretch_ms: i64,
    pub ergo_only_focus: bool,
}

/// O que o monitor do sistema enxerga neste instante.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Env {
    pub idle: bool,
    pub locked: bool,
    pub dnd: bool,
    pub fullscreen: bool,
    pub presenting: bool,
}
impl Env {
    pub fn away(&self) -> bool {
        self.idle || self.locked
    }
    pub fn suppressed(&self) -> bool {
        self.dnd || self.fullscreen || self.presenting
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    FocusStarted,
    FocusDone {
        ms: i64,
    },
    BreakStarted(Break),
    BreakEnded {
        kind: Kind,
        done: bool,
        ms: i64,
    },
    /// Hora da pausa, mas o sistema pediu silêncio (Não Perturbe, tela cheia, apresentação).
    Held(Kind),
    Resumed,
}

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Finished,
    Left,
    Skipped,
}

pub struct Engine {
    pub cfg: Config,
    pub phase: Phase,
    pub running: bool,
    pub left_ms: i64,
    pub total_ms: i64,
    pub round: u32,
    pub current: Option<Break>,
    pub pending: Option<Kind>,
    held: bool,
    /// Prorrogação de 5 min pedida com "Adiar": não conta como uma rodada nova.
    extension: bool,
    pub eye_ms: i64,
    pub stretch_ms: i64,
    snoozes: [u8; 3], // olhos, alongamento, pomodoro
    pub suspended_until: Option<i64>,
    /// Tempo real ainda não gravado no banco.
    pub unsaved_focus_ms: i64,
    pub unsaved_active_ms: i64,
}

impl Engine {
    pub fn new(cfg: Config) -> Self {
        let f = cfg.focus_ms;
        Engine {
            cfg,
            phase: Phase::Focus,
            running: false,
            left_ms: f,
            total_ms: f,
            round: 1,
            current: None,
            pending: None,
            held: false,
            extension: false,
            eye_ms: 0,
            stretch_ms: 0,
            snoozes: [0; 3],
            suspended_until: None,
            unsaved_focus_ms: 0,
            unsaved_active_ms: 0,
        }
    }

    pub fn snoozes_left(&self) -> u8 {
        self.current.as_ref().map_or(0, |b| MAX_SNOOZES - self.snoozes[b.kind.slot()])
    }
    fn break_kind(&self) -> Kind {
        if self.round >= self.cfg.rounds { Kind::Long } else { Kind::Short }
    }
    fn duration(&self, k: Kind) -> i64 {
        match k {
            Kind::Eye => self.cfg.eye_ms,
            Kind::Stretch => self.cfg.stretch_ms,
            Kind::Short => self.cfg.short_ms,
            Kind::Long => self.cfg.long_ms,
        }
    }

    /// Avança `d` milissegundos. `now` é o relógio de parede, em segundos.
    pub fn tick(&mut self, d: i64, env: Env, now: i64) -> Vec<Event> {
        let mut ev = vec![];
        if let Some(t) = self.suspended_until {
            if now < t {
                return ev;
            }
            self.suspended_until = None;
            ev.push(Event::Resumed);
        }
        if let Some(b) = &mut self.current {
            b.left_ms -= d;
            if b.left_ms <= 0 {
                b.left_ms = 0;
                self.finish(Outcome::Finished, &mut ev);
            }
            return ev;
        }
        if env.away() {
            return ev; // ocioso ou bloqueado: nada avança
        }
        let focusing = self.running && self.phase == Phase::Focus;
        self.unsaved_active_ms += d;
        if focusing {
            self.unsaved_focus_ms += d;
            self.left_ms = (self.left_ms - d).max(0);
        }
        if focusing || !self.cfg.ergo_only_focus {
            if self.cfg.eye_on {
                self.eye_ms += d;
            }
            if self.cfg.stretch_on {
                self.stretch_ms += d;
            }
        }
        self.find_due(focusing, &mut ev);
        if let Some(k) = self.pending {
            if !env.suppressed() {
                self.start(k, &mut ev);
            } else if !self.held {
                self.held = true;
                ev.push(Event::Held(k));
            }
        }
        ev
    }

    fn find_due(&mut self, focusing: bool, ev: &mut Vec<Event>) {
        if focusing && self.left_ms == 0 {
            if self.pending.is_some_and(Kind::is_pomodoro) {
                return;
            }
            if !self.extension {
                ev.push(Event::FocusDone { ms: self.total_ms });
            }
            let k = self.break_kind();
            if self.cfg.auto_breaks {
                self.pending = Some(k);
            } else {
                self.pending = None;
                self.wait_for_break(k);
            }
            return;
        }
        if self.pending.is_some() || (focusing && self.left_ms <= MERGE_MS) {
            return; // a pausa do Pomodoro está chegando e absorve as outras
        }
        if self.cfg.stretch_on && self.stretch_ms >= self.cfg.stretch_every_ms {
            self.pending = Some(Kind::Stretch);
        } else if self.cfg.eye_on && self.eye_ms >= self.cfg.eye_every_ms {
            self.pending = Some(Kind::Eye);
        }
    }

    fn enter_break_phase(&mut self, k: Kind, run: bool) {
        self.phase = if k == Kind::Long { Phase::Long } else { Phase::Short };
        self.running = run;
        self.total_ms = self.duration(k);
        self.left_ms = self.total_ms;
    }
    fn wait_for_break(&mut self, k: Kind) {
        self.enter_break_phase(k, false);
    }

    fn start(&mut self, k: Kind, ev: &mut Vec<Event>) {
        let total = self.duration(k);
        let with_stretch = k.is_pomodoro() && self.cfg.stretch_on && self.stretch_ms + MERGE_MS >= self.cfg.stretch_every_ms;
        if k.is_pomodoro() {
            self.enter_break_phase(k, true);
        }
        self.pending = None;
        self.held = false;
        let b = Break { kind: k, total_ms: total, left_ms: total, with_stretch };
        self.current = Some(b.clone());
        ev.push(Event::BreakStarted(b));
    }

    fn finish(&mut self, how: Outcome, ev: &mut Vec<Event>) {
        let Some(b) = self.current.take() else { return };
        let ms = b.total_ms - b.left_ms;
        // Sair no meio vale como pausa feita se ao menos metade foi aproveitada.
        let done = match how {
            Outcome::Finished => true,
            Outcome::Skipped => false,
            Outcome::Left => ms * 2 >= b.total_ms,
        };
        self.snoozes[b.kind.slot()] = 0;
        ev.push(Event::BreakEnded { kind: b.kind, done, ms });
        match b.kind {
            Kind::Eye => self.eye_ms = 0,
            Kind::Stretch => {
                self.stretch_ms = 0;
                self.eye_ms = 0;
            }
            Kind::Short | Kind::Long => {
                if b.with_stretch {
                    self.stretch_ms = 0;
                    self.snoozes[Kind::Stretch.slot()] = 0;
                    ev.push(Event::BreakEnded { kind: Kind::Stretch, done, ms: 0 });
                }
                if done || self.eye_ms + MERGE_MS >= self.cfg.eye_every_ms {
                    self.eye_ms = 0;
                }
                self.round = if b.kind == Kind::Long { 1 } else { self.round + 1 };
                self.enter_focus(self.cfg.auto_focus);
                if self.running {
                    ev.push(Event::FocusStarted);
                }
            }
        }
    }

    fn enter_focus(&mut self, run: bool) {
        self.phase = Phase::Focus;
        self.extension = false;
        self.total_ms = self.cfg.focus_ms;
        self.left_ms = self.total_ms;
        self.running = run;
    }

    // ---- comandos do usuário ----

    pub fn toggle(&mut self) -> Vec<Event> {
        let mut ev = vec![];
        if self.suspended_until.take().is_some() {
            ev.push(Event::Resumed);
            if self.running {
                return ev; // voltar da suspensão retoma o que já estava rodando
            }
        }
        if self.current.is_some() {
            return ev;
        }
        if self.phase != Phase::Focus {
            let k = if self.phase == Phase::Long { Kind::Long } else { Kind::Short };
            self.start(k, &mut ev);
            return ev;
        }
        self.running = !self.running;
        if self.running && self.left_ms == self.total_ms {
            ev.push(Event::FocusStarted);
        }
        ev
    }

    /// Pula a rodada atual: do foco para a pausa, ou da pausa para o foco.
    pub fn skip_round(&mut self) -> Vec<Event> {
        let mut ev = vec![];
        self.suspended_until = None;
        if self.current.is_some() {
            self.finish(Outcome::Skipped, &mut ev);
        } else if self.phase == Phase::Focus {
            let k = self.break_kind();
            self.pending = None;
            self.held = false;
            if self.cfg.auto_breaks {
                self.start(k, &mut ev);
            } else {
                self.wait_for_break(k);
            }
        } else {
            self.round = if self.phase == Phase::Long { 1 } else { self.round + 1 };
            self.enter_focus(self.cfg.auto_focus);
        }
        ev
    }

    pub fn reset(&mut self) -> Vec<Event> {
        let mut ev = vec![];
        if self.current.is_some() {
            self.finish(Outcome::Left, &mut ev);
        }
        self.pending = None;
        self.held = false;
        self.snoozes[2] = 0;
        self.enter_focus(false);
        ev.retain(|e| *e != Event::FocusStarted);
        ev
    }

    /// Pausa ergonômica pedida pelo usuário: ignora o Não Perturbe, porque foi ele quem quis.
    pub fn take_now(&mut self, k: Kind) -> Vec<Event> {
        let mut ev = vec![];
        if self.current.is_none() && !k.is_pomodoro() {
            self.suspended_until = None;
            let keep = self.pending.filter(|p| p.is_pomodoro());
            self.start(k, &mut ev);
            self.pending = keep;
        }
        ev
    }

    /// Adia a pausa por 5 minutos. Devolve `false` quando as 3 chances acabaram.
    pub fn snooze(&mut self) -> bool {
        if self.snoozes_left() == 0 {
            return false;
        }
        let Some(b) = self.current.take() else { return false };
        self.snoozes[b.kind.slot()] += 1;
        match b.kind {
            Kind::Eye => self.eye_ms = self.cfg.eye_every_ms - SNOOZE_MS,
            Kind::Stretch => self.stretch_ms = self.cfg.stretch_every_ms - SNOOZE_MS,
            _ => {
                self.enter_focus(true);
                self.extension = true;
                self.total_ms = SNOOZE_MS;
                self.left_ms = SNOOZE_MS;
            }
        }
        true
    }

    pub fn skip_break(&mut self) -> Vec<Event> {
        let mut ev = vec![];
        self.finish(Outcome::Skipped, &mut ev);
        ev
    }

    pub fn leave_break(&mut self) -> Vec<Event> {
        let mut ev = vec![];
        self.finish(Outcome::Left, &mut ev);
        ev
    }

    pub fn suspend(&mut self, until: i64) -> Vec<Event> {
        let mut ev = if self.current.is_some() { self.skip_break() } else { vec![] };
        ev.retain(|e| *e != Event::FocusStarted);
        self.suspended_until = Some(until);
        ev
    }
    pub fn resume(&mut self) -> Vec<Event> {
        self.suspended_until.take().map(|_| Event::Resumed).into_iter().collect()
    }

    pub fn set_config(&mut self, cfg: Config) {
        let untouched = self.phase == Phase::Focus && self.left_ms == self.total_ms && !self.running;
        let old = std::mem::replace(&mut self.cfg, cfg);
        if untouched {
            self.enter_focus(false);
        } else if self.phase == Phase::Focus && !self.extension && old.focus_ms != self.cfg.focus_ms {
            // mantém o que já foi focado e ajusta só o que falta
            let spent = self.total_ms - self.left_ms;
            self.total_ms = self.cfg.focus_ms;
            self.left_ms = (self.total_ms - spent).max(1000);
        }
        self.round = self.round.min(self.cfg.rounds.max(1));
        if !self.cfg.eye_on {
            self.eye_ms = 0;
        }
        if !self.cfg.stretch_on {
            self.stretch_ms = 0;
        }
        let off = |k| (k == Kind::Eye && !self.cfg.eye_on) || (k == Kind::Stretch && !self.cfg.stretch_on);
        if self.pending.is_some_and(off) {
            self.pending = None;
            self.held = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::Settings;
    const M: i64 = 60_000;
    const ON: Env = Env { idle: false, locked: false, dnd: false, fullscreen: false, presenting: false };

    fn cfg() -> Config {
        Settings::default().timer()
    }
    fn run(e: &mut Engine, secs: i64, env: Env) -> Vec<Event> {
        (0..secs).flat_map(|_| e.tick(1000, env, 0)).collect()
    }
    fn only_pomodoro() -> Engine {
        Engine::new(Config { eye_on: false, stretch_on: false, ..cfg() })
    }
    fn only_eye() -> Engine {
        Engine::new(Config { stretch_on: false, ..cfg() })
    }
    fn breaks(ev: &[Event]) -> Vec<&Break> {
        ev.iter().filter_map(|e| if let Event::BreakStarted(b) = e { Some(b) } else { None }).collect()
    }
    fn started(ev: &[Event]) -> Vec<Kind> {
        breaks(ev).iter().map(|b| b.kind).collect()
    }

    #[test]
    fn full_cycle_has_three_short_and_one_long_break() {
        let mut e = only_pomodoro();
        e.toggle();
        let ev = run(&mut e, (4 * 25 + 3 * 5 + 15) * 60, ON);
        assert_eq!(started(&ev), [Kind::Short, Kind::Short, Kind::Short, Kind::Long]);
        assert_eq!((e.round, e.phase), (1, Phase::Focus));
        assert_eq!(e.unsaved_focus_ms, 100 * M);
    }

    #[test]
    fn eye_break_every_20_minutes_for_20_seconds() {
        let mut e = only_eye();
        assert_eq!(started(&run(&mut e, 20 * 60, ON)), [Kind::Eye]);
        assert_eq!(run(&mut e, 20, ON), [Event::BreakEnded { kind: Kind::Eye, done: true, ms: 20_000 }]);
        assert_eq!(e.eye_ms, 0);
    }

    #[test]
    fn stretch_break_every_50_minutes_for_5_minutes() {
        let mut e = Engine::new(Config { eye_on: false, ..cfg() });
        assert!(started(&run(&mut e, 50 * 60 - 1, ON)).is_empty());
        assert_eq!(started(&run(&mut e, 1, ON)), [Kind::Stretch]);
        assert_eq!(e.current.as_ref().unwrap().total_ms, 5 * M);
    }

    #[test]
    fn idle_and_locked_time_do_not_count() {
        let mut e = Engine::new(cfg());
        e.toggle();
        run(&mut e, 60, ON);
        let snap = (e.left_ms, e.eye_ms, e.stretch_ms, e.unsaved_focus_ms, e.unsaved_active_ms);
        run(&mut e, 3600, Env { idle: true, ..ON });
        run(&mut e, 3600, Env { locked: true, ..ON });
        assert_eq!(snap, (e.left_ms, e.eye_ms, e.stretch_ms, e.unsaved_focus_ms, e.unsaved_active_ms));
    }

    #[test]
    fn suppressed_break_waits_and_opens_later() {
        for env in [Env { dnd: true, ..ON }, Env { fullscreen: true, ..ON }, Env { presenting: true, ..ON }] {
            let mut e = only_eye();
            assert_eq!(run(&mut e, 40 * 60, env), [Event::Held(Kind::Eye)], "avisa uma vez e não abre");
            assert_eq!(started(&run(&mut e, 1, ON)), [Kind::Eye]);
        }
    }

    #[test]
    fn suppressed_pomodoro_break_waits_too() {
        let mut e = only_pomodoro();
        e.toggle();
        let ev = run(&mut e, 40 * 60, Env { fullscreen: true, ..ON });
        assert_eq!(ev, [Event::FocusDone { ms: 25 * M }, Event::Held(Kind::Short)]);
        assert_eq!(started(&run(&mut e, 1, ON)), [Kind::Short]);
    }

    #[test]
    fn snooze_works_three_times_then_stops() {
        let mut e = only_eye();
        run(&mut e, 20 * 60, ON);
        for left in [2, 1, 0] {
            assert!(e.snooze());
            assert!(e.current.is_none());
            assert!(started(&run(&mut e, 5 * 60 - 1, ON)).is_empty());
            assert_eq!(started(&run(&mut e, 1, ON)), [Kind::Eye]);
            assert_eq!(e.snoozes_left(), left);
        }
        assert!(!e.snooze());
        assert!(e.current.is_some());
        e.skip_break();
        run(&mut e, 20 * 60, ON);
        assert_eq!(e.snoozes_left(), 3, "novo ciclo, novas chances");
    }

    #[test]
    fn snoozing_a_pomodoro_break_extends_focus() {
        let mut e = only_pomodoro();
        e.toggle();
        run(&mut e, 25 * 60, ON);
        assert!(e.snooze());
        assert_eq!((e.phase, e.left_ms, e.round), (Phase::Focus, 5 * M, 1));
        let ev = run(&mut e, 5 * 60, ON);
        assert_eq!(started(&ev), [Kind::Short]);
        assert!(!ev.iter().any(|x| matches!(x, Event::FocusDone { .. })), "prorrogação não conta outra rodada");
    }

    #[test]
    fn skip_and_leave_are_immediate() {
        let mut e = Engine::new(cfg());
        e.take_now(Kind::Stretch);
        assert!(matches!(e.skip_break()[0], Event::BreakEnded { done: false, .. }));
        e.take_now(Kind::Stretch);
        run(&mut e, 10, ON);
        assert!(matches!(e.leave_break()[0], Event::BreakEnded { done: false, .. }));
        e.take_now(Kind::Stretch);
        run(&mut e, 200, ON);
        assert!(matches!(e.leave_break()[0], Event::BreakEnded { done: true, .. }));
        assert!(e.current.is_none());
    }

    #[test]
    fn default_schedule_never_stacks_two_overlays() {
        let mut e = Engine::new(cfg());
        e.toggle();
        let ev = run(&mut e, 90 * 60, ON);
        assert_eq!(started(&ev)[..4], [Kind::Eye, Kind::Short, Kind::Eye, Kind::Short]);
        assert!(!breaks(&ev)[1].with_stretch);
        assert!(breaks(&ev)[3].with_stretch, "aos 50 min de tela o alongamento entra na pausa do Pomodoro");
    }

    #[test]
    fn suspend_freezes_everything_until_the_deadline() {
        let mut e = Engine::new(cfg());
        e.toggle();
        e.suspend(3600);
        for now in 0..3600 {
            assert!(e.tick(1000, ON, now).is_empty());
        }
        assert_eq!((e.left_ms, e.eye_ms), (25 * M, 0));
        assert_eq!(e.tick(1000, ON, 3600)[0], Event::Resumed);
        assert!(e.running);
    }

    #[test]
    fn manual_breaks_wait_for_play() {
        let mut e = Engine::new(Config { auto_breaks: false, eye_on: false, stretch_on: false, ..cfg() });
        e.toggle();
        assert!(started(&run(&mut e, 26 * 60, ON)).is_empty());
        assert_eq!((e.phase, e.running), (Phase::Short, false));
        assert_eq!(started(&e.toggle()), [Kind::Short]);
    }

    #[test]
    fn disabled_breaks_never_come_due() {
        let mut e = only_pomodoro();
        assert!(run(&mut e, 5 * 3600, ON).is_empty());
    }
}
