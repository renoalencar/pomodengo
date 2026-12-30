//! Histórico: hoje, semana, meses e as últimas 52 semanas.

use super::theme::Theme;
use super::widgets::{choice, press, tip};
use super::{human, plural};
use crate::app::pomo;
use crate::core::storage::{Bucket, Stats};
use chrono::{Datelike, NaiveDate};
use gpui::{prelude::*, *};
use std::rc::Rc;
use std::time::Duration;

const DAYS: [&str; 7] = ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"];
const MONTHS: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Range {
    Hours,
    Week,
    Months,
}
impl Range {
    fn title(self) -> &'static str {
        match self {
            Range::Hours => "Foco por hora, hoje",
            Range::Week => "Foco por dia, últimos 7 dias",
            Range::Months => "Foco por mês",
        }
    }
    fn label(self, key: &str) -> String {
        let cut = |s: &str| s.chars().take(3).collect::<String>();
        match self {
            Range::Hours => format!("{key}h"),
            Range::Week => day(key).map_or_else(String::new, |d| cut(DAYS[d.weekday().num_days_from_monday() as usize])),
            Range::Months => day(&format!("{key}-01")).map_or_else(String::new, |d| cut(MONTHS[d.month0() as usize])),
        }
    }
    fn long(self, key: &str) -> String {
        match self {
            Range::Hours => {
                let h: u32 = key.parse().unwrap_or(0);
                format!("{h}h às {}h", h + 1)
            }
            Range::Week => day(key)
                .map_or_else(String::new, |d| format!("{}, {} de {}", DAYS[d.weekday().num_days_from_monday() as usize], d.day(), MONTHS[d.month0() as usize])),
            Range::Months => day(&format!("{key}-01")).map_or_else(String::new, |d| format!("{} de {}", MONTHS[d.month0() as usize], d.year())),
        }
    }
}
fn day(key: &str) -> Option<NaiveDate> {
    key.parse().ok()
}
fn mins(m: i64) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}
/// Distância entre as linhas de grade: um número redondo que dê no máximo quatro delas.
fn nice(max: i64, minutes: bool) -> i64 {
    let steps: &[i64] =
        if minutes { &[5, 10, 15, 30, 60, 120, 180, 240, 300, 600, 1200, 2400, 6000, 12000] } else { &[1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 5000] };
    steps.iter().copied().find(|s| max <= s * 4).unwrap_or((max + 3) / 4)
}

pub struct History {
    data: Result<Stats, String>,
    range: Range,
    table: bool,
}

impl History {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(20)).await;
                if this.update(cx, |h: &mut History, cx| h.refresh(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        History { data: Ok(Stats::default()), range: Range::Hours, table: false }
    }
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.data = pomo(cx).update(cx, |p, _| p.stats());
        cx.notify();
    }

    fn numbers(&self, s: &Stats, l: &[Bucket], t: &Theme) -> impl IntoElement {
        let sum = |f: fn(&Bucket) -> i64| l.iter().map(f).sum::<i64>();
        let (done, skipped) = (sum(|b| b.taken), sum(|b| b.skipped));
        let rate = if done + skipped > 0 { format!("{}%", (100 * done + (done + skipped) / 2) / (done + skipped)) } else { "–".into() };
        let mut list = vec![
            (human(sum(|b| b.focus_s)), "de foco".to_string()),
            (sum(|b| b.rounds).to_string(), "rodadas completas".into()),
            (rate, "das pausas feitas".into()),
            (human(sum(|b| b.active_s)), "de tela em uso".into()),
        ];
        if self.range != Range::Hours {
            list.push((plural(s.streak, "dia", "dias"), "seguidos com foco".into()));
        }
        if let (Range::Months, Some((key, secs))) = (self.range, &s.best_day) {
            let when = day(key).map_or_else(String::new, |d| format!("{} de {}", d.day(), MONTHS[d.month0() as usize].chars().take(3).collect::<String>()));
            list.push((human(*secs), format!("no melhor dia, {when}")));
        }
        div().flex().flex_wrap().gap_x(px(38.)).gap_y(px(10.)).mt(px(20.)).mb(px(6.)).children(list.into_iter().map(|(v, n)| {
            div()
                .child(div().text_size(px(27.)).line_height(px(33.)).font_weight(FontWeight::BOLD).child(v))
                .child(div().text_size(px(13.5)).text_color(t.ink_2).child(n))
        }))
    }

    /// Barras com grade. Cada série é empilhada sobre a anterior.
    fn bars(
        &self,
        id: &'static str,
        l: &[Bucket],
        series: &[(fn(&Bucket) -> i64, Hsla)],
        height: f32,
        minutes: bool,
        t: &Theme,
        tell: fn(&Bucket) -> String,
    ) -> impl IntoElement {
        let total = |b: &Bucket| series.iter().map(|s| s.0(b)).sum::<i64>();
        let max = l.iter().map(total).max().unwrap_or(0).max(1);
        let step = nice(max, minutes);
        let top = (max + step - 1) / step * step;
        let scale = (height - 38.) / top as f32;
        let text = |v: i64| if minutes { mins(v) } else { v.to_string() };
        let peak = l.iter().enumerate().rev().max_by_key(|(_, b)| total(b)).map(|p| p.0);
        let grid = (0..=top / step).map(|i| {
            let v = i * step;
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(22. + v as f32 * scale - 8.))
                .h(px(16.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().w(px(52.)).flex_none().text_right().text_size(px(12.)).line_height(px(16.)).text_color(t.ink_2).child(text(v)))
                .child(div().flex_1().h(px(1.)).bg(t.line))
        });
        let few = l.len() <= 12;
        let hover = t.ink.opacity(0.07);
        let columns = l.iter().enumerate().map(|(i, b)| {
            let sum = total(b);
            let mut stack = div().w(relative(0.62)).max_w(px(34.)).flex().flex_col_reverse().gap(px(2.)).mb(px(0.));
            let shown: Vec<_> = series.iter().filter(|s| s.0(b) > 0).collect();
            for (k, (of, color)) in shown.iter().enumerate() {
                stack = stack.child(
                    div()
                        .w_full()
                        .h(px((of(b) as f32 * scale - if k > 0 { 2. } else { 0. }).max(1.5)))
                        .bg(*color)
                        .when(k + 1 == shown.len(), |d| d.rounded_t(px(4.))),
                );
            }
            let name = self.range.long(&b.key);
            div()
                .id((id, i))
                .role(Role::ListItem)
                .aria_label(format!("{name}: {}", tell(b)))
                .flex_1()
                .min_w_0()
                .when(l.len() < 4, |d| d.max_w(relative(0.25)))
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .rounded(px(6.))
                .hover(move |s| s.bg(hover))
                .tooltip(tip(format!("{name}\n{}", tell(b))))
                .tooltip_show_delay(Duration::from_millis(80))
                .when(series.len() == 1 && Some(i) == peak && sum > 0, |d| {
                    d.child(div().text_size(px(12.)).line_height(px(16.)).font_weight(FontWeight::BOLD).whitespace_nowrap().child(text(sum)))
                })
                .child(stack)
                .child(
                    div()
                        .h(px(22.))
                        .flex_none()
                        .pt(px(4.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .whitespace_nowrap()
                        .text_color(t.ink_2)
                        .when(few || i % 3 == 0, |d| d.child(self.range.label(&b.key))),
                )
        });
        div()
            .id(id)
            .role(Role::List)
            .relative()
            .h(px(height))
            .children(grid.collect::<Vec<_>>())
            .child(div().absolute().top_0().bottom_0().right_0().left(px(60.)).flex().children(columns.collect::<Vec<_>>()))
    }

    fn heat(&self, year: &[Bucket], wide: f32, t: &Theme) -> impl IntoElement {
        // níveis relativos ao ritmo de cada pessoa: a referência é um dia forte dela, não o recorde
        let mut v: Vec<i64> = year.iter().map(|b| b.focus_s).filter(|x| *x >= 60).collect();
        v.sort_unstable();
        let strong = v.get(v.len() * 9 / 10).copied().unwrap_or(0).max(3600);
        let level = |x: i64| if x < 60 { 0 } else { (1 + (x as f32 / strong as f32 * 3.999) as usize).min(4) };
        let unit = ((wide - 32.) / 52.).max(6.);
        let cell = unit * 0.84;
        let ink = t.ink;
        let (mut month, mut last) = (0, -9);
        let weeks = year.chunks(7).enumerate().map(|(w, days)| {
            let mut head = String::new();
            if let Some(d) = day(&days[0].key)
                && d.month() != month
            {
                month = d.month();
                if w as i32 - last > 2 && w < 50 {
                    head = MONTHS[d.month0() as usize].chars().take(3).collect();
                    last = w as i32;
                }
            }
            div()
                .w(px(unit))
                .flex_none()
                .child(div().h(px(18.)).text_size(px(12.)).line_height(px(16.)).text_color(t.ink_2).whitespace_nowrap().child(head))
                .children(days.iter().enumerate().map(|(i, b)| {
                    let when = day(&b.key).map_or_else(String::new, |d| {
                        format!("{}, {} de {} de {}", DAYS[d.weekday().num_days_from_monday() as usize], d.day(), MONTHS[d.month0() as usize], d.year())
                    });
                    let what = if b.focus_s > 0 { format!("{} de foco", human(b.focus_s)) } else { "Sem foco".into() };
                    div()
                        .id(("dia", w * 7 + i))
                        .size(px(cell))
                        .mb(px(unit - cell))
                        .rounded(px(3.5))
                        .bg(t.heat[level(b.focus_s)])
                        .border(px(1.5))
                        .border_color(transparent_black())
                        .hover(move |s| s.border_color(ink))
                        .tooltip(tip(format!("{when}\n{what}")))
                        .tooltip_show_delay(Duration::from_millis(80))
                }))
        });
        let names = ["", "seg", "", "qua", "", "sex", ""].map(|d| div().h(px(unit)).text_size(px(10.)).line_height(px(cell)).child(d));
        div()
            .id("calor")
            .role(Role::Image)
            .aria_label("Mapa de calor de foco por dia")
            .flex()
            .child(div().w(px(30.)).flex_none().pt(px(18.)).text_color(t.ink_2).children(names))
            .children(weeks.collect::<Vec<_>>())
    }

    fn table(&self, l: &[Bucket], t: &Theme) -> impl IntoElement {
        let line = |cells: [String; 5], head: bool| {
            div().flex().border_b_1().border_color(t.line).py(px(4.)).text_size(px(13.5)).when(head, |d| d.font_weight(FontWeight::BOLD)).children(
                cells.into_iter().enumerate().map(|(i, c)| div().px(px(10.)).map(|d| if i == 0 { d.flex_1() } else { d.w(px(112.)).text_right() }).child(c)),
            )
        };
        div().mt(px(10.)).child(line(["Período", "Foco", "Rodadas", "Pausas feitas", "Puladas"].map(String::from), true)).children(
            l.iter()
                .filter(|b| b.focus_s > 0 || b.taken > 0 || b.skipped > 0)
                .map(|b| line([self.range.long(&b.key), human(b.focus_s), b.rounds.to_string(), b.taken.to_string(), b.skipped.to_string()], false)),
        )
    }
}

impl Render for History {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::of(window, cx);
        let wide = (f32::from(window.viewport_size().width) - 48.).min(820.);
        let s = match &self.data {
            Ok(s) => s,
            Err(e) => return div().child(format!("Não consegui ler o histórico: {e}")),
        };
        let l = match self.range {
            Range::Hours => &s.hours,
            Range::Week => &s.week,
            Range::Months => &s.months,
        };
        let now = match self.range {
            Range::Hours => "hoje",
            Range::Week => "semana",
            Range::Months => "tudo",
        };
        let me = cx.entity();
        let pick = Rc::new(move |v: &'static str, _: &mut Window, cx: &mut App| {
            me.update(cx, |h, cx| {
                h.range = match v {
                    "hoje" => Range::Hours,
                    "semana" => Range::Week,
                    _ => Range::Months,
                };
                cx.notify();
            })
        });
        let title = |a: &'static str| {
            div().mt(px(24.)).mb(px(8.)).flex().flex_wrap().justify_between().items_center().child(div().font_weight(FontWeight::BOLD).child(a))
        };
        let dot = |c: Hsla| div().size(px(12.)).flex_none().rounded(px(3.5)).bg(c);
        let legend = || div().flex().items_center().gap(px(5.)).text_size(px(13.)).text_color(t.ink_2);
        let empty = |m: &'static str| div().p(px(30.)).text_center().rounded(px(14.)).bg(t.panel_2).text_color(t.ink_2).child(m);
        let has_focus = l.iter().any(|b| b.focus_s > 0);
        let has_breaks = l.iter().any(|b| b.taken + b.skipped > 0);
        div()
            .child(div().flex().child(choice("periodo", "Período", now, &[("hoje", "Hoje"), ("semana", "Semana"), ("tudo", "Desde o começo")], &t, pick)))
            .child(self.numbers(s, l, &t))
            .child(title(self.range.title()))
            .child(if has_focus {
                self.bars("foco", l, &[(|b| (b.focus_s + 30) / 60, t.focus_soft)], 220., true, &t, |b| {
                    format!("{} de foco, {}", human(b.focus_s), plural(b.rounds, "rodada", "rodadas"))
                })
                .into_any_element()
            } else {
                empty("Ainda não há foco registrado aqui. Inicie uma rodada e ele aparece.").into_any_element()
            })
            .child(title("Pausas no período").child(legend().child(dot(t.taken)).child("feitas").child(div().w(px(4.))).child(dot(t.skipped)).child("puladas")))
            .child(if has_breaks {
                self.bars("pausas", l, &[(|b| b.taken, t.taken), (|b| b.skipped, t.skipped)], 150., false, &t, |b| {
                    format!("{}, {}", plural(b.taken, "pausa feita", "pausas feitas"), plural(b.skipped, "pulada", "puladas"))
                })
                .into_any_element()
            } else {
                empty("Nenhuma pausa registrada neste período.").into_any_element()
            })
            .child(title("Constância nas últimas 52 semanas").child(legend().child("menos").children(t.heat.map(dot)).child("mais")))
            .child(self.heat(&s.year, wide, &t))
            .child(
                div().flex().mt(px(24.)).child(
                    press("tabela", "Ver em tabela", &t)
                        .aria_expanded(self.table)
                        .rounded(px(10.))
                        .px(px(11.))
                        .py(px(5.))
                        .text_color(t.ink_2)
                        .child(if self.table { "Esconder a tabela" } else { "Ver em tabela" })
                        .on_click(cx.listener(|h, _, _, cx| {
                            h.table = !h.table;
                            cx.notify();
                        })),
                ),
            )
            .when(self.table, |d| d.child(self.table(l, &t)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Range, mins, nice};

    #[test]
    fn labels_are_in_portuguese() {
        assert_eq!(Range::Week.label("2026-12-29"), "ter");
        assert_eq!(Range::Week.long("2026-12-29"), "terça-feira, 29 de dezembro");
        assert_eq!(Range::Months.long("2026-03"), "março de 2026");
        assert_eq!(Range::Hours.long("09"), "9h às 10h");
        assert_eq!((mins(65), mins(120), mins(5)), ("1 h 05".into(), "2 h".into(), "5 min".into()));
    }
    #[test]
    fn grid_never_has_more_than_four_steps() {
        for m in [1, 7, 25, 61, 119, 500, 3000] {
            assert!((m + nice(m, true) - 1) / nice(m, true) <= 4 && (m + nice(m, false) - 1) / nice(m, false) <= 4, "{m}");
        }
    }
}
