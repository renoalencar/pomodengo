//! Ajustes. Tudo é gravado e aplicado na hora; não há botão de salvar.

use super::field::{Field, FieldEvent};
use super::picker::Picker;
use super::theme::Theme;
use super::widgets::{button, choice, press, slider, switch};
use crate::app::{Closing, Msg, change, pomo, send};
use crate::core::settings::{OnClose, PHRASES, Settings};
use crate::paths;
use crate::system::audio::Sound;
use crate::system::shortcuts::{ACTIONS, Backend};
use gpui::{prelude::*, *};
use std::rc::Rc;
use std::time::Duration;

const MAX_PHRASES: usize = 100;

type Get<T> = fn(&Settings) -> T;
type Set<T> = fn(&mut Settings, T);

/// Campos de número: nome, faixa, unidade e onde fica o valor.
struct Number {
    label: &'static str,
    range: (u32, u32),
    unit: &'static str,
    get: Get<u32>,
    set: Set<u32>,
}
macro_rules! numbers {
    ($($field:ident: $label:literal, $min:literal..$max:literal, $unit:literal;)*) => {
        [$((stringify!($field), Number { label: $label, range: ($min, $max), unit: $unit, get: |s| s.$field, set: |s, v| s.$field = v })),*]
    };
}
const NUMBERS: [(&str, Number); 11] = numbers! {
    focus_min: "Foco", 1..240, "min";
    short_min: "Pausa curta", 1..60, "min";
    long_min: "Pausa longa", 1..120, "min";
    rounds: "Rodadas até a pausa longa", 1..12, "";
    eye_every: "A cada", 1..240, "min";
    eye_secs: "Duração", 5..300, "s";
    stretch_every: "A cada", 1..240, "min";
    stretch_min: "Duração", 1..30, "min";
    phrase_secs: "Trocar de frase a cada", 5..300, "s";
    idle_secs: "Considerar ausente depois de", 15..3600, "s";
    veil: "Opacidade", 20..100, "%";
};
const KEYS: [(&str, Get<String>, Set<String>); 4] = [
    ("toggle", |s| s.key_toggle.clone(), |s, v| s.key_toggle = v),
    ("skip", |s| s.key_skip.clone(), |s, v| s.key_skip = v),
    ("window", |s| s.key_window.clone(), |s, v| s.key_window = v),
    ("suspend", |s| s.key_suspend.clone(), |s, v| s.key_suspend = v),
];

pub struct SettingsView {
    picker: Entity<Picker>,
    numbers: Vec<(&'static str, Entity<Field>)>,
    eye_name: Entity<Field>,
    stretch_name: Entity<Field>,
    new_phrase: Entity<Field>,
    phrases: Vec<Entity<Field>>,
    phrase_subs: Vec<Subscription>,
    /// Atalho que está esperando a combinação de teclas.
    capturing: Option<&'static str>,
    capture_focus: FocusHandle,
    no_tray: bool,
    message: Option<String>,
    fade: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

/// "ctrl-alt-p" do GPUI → "Ctrl+Alt+P". `None` = falta um modificador ou a tecla não serve.
fn combo(k: &Keystroke) -> Option<String> {
    let m = &k.modifiers;
    let key = match k.key.as_str() {
        "space" => "Space".to_string(),
        "enter" => "Enter".into(),
        "tab" => "Tab".into(),
        "insert" => "Insert".into(),
        "delete" => "Delete".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "PageUp".into(),
        "pagedown" => "PageDown".into(),
        "left" => "Left".into(),
        "right" => "Right".into(),
        "up" => "Up".into(),
        "down" => "Down".into(),
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => s.to_uppercase(),
        s if s.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n)) => s.to_uppercase(),
        _ => return None,
    };
    let strong = m.control || m.alt || m.platform;
    if !strong && !(key.starts_with('F') && key.len() > 1) {
        return None;
    }
    let mods = [(m.control, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift"), (m.platform, "Super")];
    Some(mods.iter().filter(|m| m.0).map(|m| m.1.to_string()).chain([key]).collect::<Vec<_>>().join("+"))
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}
fn missing(now: &[String]) -> Vec<String> {
    PHRASES.iter().filter(|d| !now.iter().any(|p| same(p, d))).map(|d| d.to_string()).collect()
}
fn tidy(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl SettingsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let s = pomo(cx).read(cx).settings.clone();
        let mut subs = vec![cx.observe_in(&pomo(cx), window, |v, _, window, cx| v.sync(window, cx))];
        let mut numbers = vec![];
        for (id, n) in NUMBERS {
            let f = cx.new(|cx| Field::new(n.label, (n.get)(&s).to_string(), 4, window, cx).numeric());
            subs.push(cx.subscribe(&f, move |_, f, e: &FieldEvent, cx| {
                let old = (n.get)(&pomo(cx).read(cx).settings);
                let typed = f.read(cx).text().parse::<u32>().unwrap_or(old);
                let v = match e {
                    FieldEvent::Commit(_) => typed,
                    FieldEvent::Step(d) => typed.saturating_add_signed(*d),
                }
                .clamp(n.range.0, n.range.1);
                f.update(cx, |f, cx| f.set(v.to_string(), cx));
                change(cx, |s| (n.set)(s, v));
            }));
            numbers.push((id, f));
        }
        let mut name = |label, text: &str, set: Set<String>| {
            let f = cx.new(|cx| Field::new(label, text, 40, window, cx));
            subs.push(cx.subscribe(&f, move |_, f, e, cx| {
                if let FieldEvent::Commit(t) = e {
                    let t = t.clone();
                    change(cx, |s| set(s, t));
                    let s = pomo(cx).read(cx).settings.clone();
                    let mut probe = Settings { eye_name: String::new(), stretch_name: String::new(), ..s.clone() };
                    set(&mut probe, "x".into());
                    let now = if probe.eye_name == "x" { s.eye_name } else { s.stretch_name }; // vazio volta ao nome original
                    f.update(cx, |f, cx| f.set(now, cx));
                }
            }));
            f
        };
        let eye_name = name("Nome do descanso dos olhos", &s.eye_name, |s, v| s.eye_name = v);
        let stretch_name = name("Nome do alongamento", &s.stretch_name, |s, v| s.stretch_name = v);
        let new_phrase = cx.new(|cx| Field::new("Nova frase", "", 140, window, cx).placeholder("Ex.: Tome o remédio das 15h"));
        let picker = cx.new(|_| Picker::default());
        let mut me = SettingsView {
            picker,
            numbers,
            eye_name,
            stretch_name,
            new_phrase,
            phrases: vec![],
            phrase_subs: vec![],
            capturing: None,
            capture_focus: cx.focus_handle(),
            no_tray: false,
            message: None,
            fade: None,
            _subs: subs,
        };
        me.look_for_tray(cx);
        me.sync(window, cx);
        me
    }
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }
    fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.message = Some(text.into());
        self.fade = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |v: &mut SettingsView, cx| {
                v.message = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
    fn look_for_tray(&mut self, cx: &mut Context<Self>) {
        self.no_tray = pomo(cx).read(cx).closing() == Closing::Minimize;
    }

    /// Traz para os campos o que mudou em outro lugar, sem atropelar quem está digitando.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let s = pomo(cx).read(cx).settings.clone();
        for ((_, f), (_, n)) in self.numbers.iter().zip(NUMBERS) {
            let v = (n.get)(&s).to_string();
            if !f.focus_handle(cx).is_focused(window) && f.read(cx).text() != v {
                f.update(cx, |f, cx| f.set(v, cx));
            }
        }
        if self.phrases.len() != s.phrases.len() {
            self.phrases.clear();
            self.phrase_subs.clear();
            for (i, p) in s.phrases.iter().enumerate() {
                let f = cx.new(|cx| Field::new(format!("Frase {}", i + 1), p.clone(), 140, window, cx));
                self.phrase_subs.push(cx.subscribe(&f, move |v, f, e, cx| {
                    if let FieldEvent::Commit(t) = e {
                        v.edit_phrase(i, &tidy(t), f, cx);
                    }
                }));
                self.phrases.push(f);
            }
        } else {
            for (f, p) in self.phrases.iter().zip(&s.phrases) {
                if !f.focus_handle(cx).is_focused(window) && f.read(cx).text() != p {
                    let p = p.clone();
                    f.update(cx, |f, cx| f.set(p, cx));
                }
            }
        }
        cx.notify();
    }

    // ---------- frases ----------

    fn edit_phrase(&mut self, i: usize, text: &str, f: Entity<Field>, cx: &mut Context<Self>) {
        let now = pomo(cx).read(cx).settings.phrases.clone();
        let Some(old) = now.get(i).cloned() else { return };
        if text.is_empty() {
            return self.drop_phrase(i, cx);
        }
        if now.iter().enumerate().any(|(k, p)| k != i && same(p, text)) {
            self.say("Essa frase já está na lista.", cx);
            return f.update(cx, |f, cx| f.set(old, cx));
        }
        let text = text.to_string();
        f.update(cx, |f, cx| f.set(text.clone(), cx));
        change(cx, |s| s.phrases[i] = text);
    }
    fn drop_phrase(&mut self, i: usize, cx: &mut Context<Self>) {
        change(cx, |s| {
            if i < s.phrases.len() {
                s.phrases.remove(i);
            }
        });
    }
    fn add_phrase(&mut self, cx: &mut Context<Self>) {
        let text = tidy(self.new_phrase.read(cx).text());
        let now = &pomo(cx).read(cx).settings.phrases;
        if text.is_empty() {
            return;
        }
        if now.iter().any(|p| same(p, &text)) {
            return self.say("Essa frase já está na lista.", cx);
        }
        if now.len() >= MAX_PHRASES {
            return self.say(format!("Cabem até {MAX_PHRASES} frases."), cx);
        }
        self.new_phrase.update(cx, |f, cx| f.set("", cx));
        change(cx, |s| s.phrases.insert(0, text));
    }

    fn phrases_box(&self, s: &Settings, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let gone = missing(&s.phrases).len();
        let ours = gone < PHRASES.len();
        let back = match gone {
            n if n == PHRASES.len() => "Repor as frases do app".to_string(),
            1 => "Repor 1 frase do app".into(),
            n => format!("Repor {n} frases do app"),
        };
        let empty = s.phrases.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .my(px(6.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .on_action(cx.listener(|v, _: &super::field::Enter, _, cx| v.add_phrase(cx)))
                    .capture_action(cx.listener(|v, _: &super::field::Enter, _, cx| v.add_phrase(cx)))
                    .child(div().flex_1().child(self.new_phrase.clone()))
                    .child(button("adicionar", "Adicionar", t).on_click(cx.listener(|v, _, _, cx| v.add_phrase(cx)))),
            )
            .children(self.phrases.iter().enumerate().map(|(i, f)| {
                let label = s.phrases.get(i).cloned().unwrap_or_default();
                div().flex().gap(px(8.)).child(div().flex_1().min_w_0().child(f.clone())).child(
                    button(("tirar", i), "Tirar", t)
                        .aria_label(format!("Tirar a frase: {label}"))
                        .on_click(cx.listener(move |v, _, _, cx| v.drop_phrase(i, cx))),
                )
            }))
            .when(empty, |d| {
                d.child(div().text_size(px(14.)).text_color(t.ink_2).my(px(2.)).child("Sem frases na lista, as pausas mostram só o tempo e os pets."))
            })
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .when(gone > 0, |d| {
                        d.child(button("repor", &back, t).on_click(cx.listener(|_, _, _, cx| {
                            change(cx, |s| {
                                let add = missing(&s.phrases);
                                s.phrases.extend(add);
                                s.phrases.truncate(MAX_PHRASES);
                            })
                        })))
                    })
                    .when(ours, |d| {
                        d.child(
                            button("tirar-app", "Tirar todas as do app", t)
                                .on_click(cx.listener(|_, _, _, cx| change(cx, |s| s.phrases.retain(|p| !PHRASES.iter().any(|d| same(p, d)))))),
                        )
                    }),
            )
    }

    // ---------- linhas ----------

    fn row(&self, title: &str, hint: &str, on: bool, t: &Theme, control: impl IntoElement) -> Div {
        div()
            .flex()
            .justify_between()
            .items_center()
            .gap(px(18.))
            .min_h(px(54.))
            .py(px(9.))
            .border_b_1()
            .border_color(t.line)
            .when(!on, |d| d.opacity(0.5))
            .child(
                div().flex_1().min_w_0().child(title.to_string()).when(!hint.is_empty(), |d| {
                    d.child(div().max_w(px(470.)).text_size(px(13.)).line_height(px(18.)).text_color(t.ink_2).child(hint.to_string()))
                }),
            )
            .child(div().flex().flex_none().items_center().gap(px(8.)).child(control))
    }
    fn number(&self, id: &'static str, hint: &str, on: bool, t: &Theme) -> Div {
        let (i, n) = NUMBERS.iter().enumerate().find(|(_, n)| n.0 == id).map(|(i, n)| (i, &n.1)).expect("campo de número conhecido");
        let f = self.numbers[i].1.clone();
        let step = |label: &'static str, d: i32, key: &'static str| {
            let f = f.clone();
            let hover = t.panel_2;
            press((key, i), format!("{label}: {}", n.label), t)
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .hover(move |s| s.bg(hover))
                .child(if d < 0 { "−" } else { "+" })
                .when(on, |b| b.on_click(move |_, _, cx| f.update(cx, |_, cx| cx.emit(FieldEvent::Step(d)))))
        };
        let control = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(step("Diminuir", -1, "menos"))
            .child(div().w(px(66.)).child(f.clone()))
            .child(step("Aumentar", 1, "mais"))
            .child(div().w(px(30.)).text_size(px(14.)).text_color(t.ink_2).child(n.unit));
        self.row(n.label, hint, on, t, control)
    }
    fn toggle(&self, id: &'static str, title: &str, hint: &str, s: &Settings, t: &Theme, get: Get<bool>, set: Set<bool>) -> Div {
        self.row(title, hint, true, t, switch(id, title, get(s), t, Rc::new(move |v, _, cx| change(cx, |s| set(s, v)))))
    }
    fn name(&self, f: &Entity<Field>, on: bool, t: &Theme) -> Div {
        self.row("Nome", "", on, t, div().w(px(220.)).child(f.clone()))
    }

    fn sound(
        &self,
        title: &str,
        slot: &'static str,
        sound: Sound,
        s: &Settings,
        on: bool,
        t: &Theme,
        get: Get<String>,
        set: Set<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let own = !get(s).is_empty();
        let pick = cx.listener(move |_, _, _, cx| {
            let ask = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Escolher um som".into()) });
            cx.spawn(async move |this, cx| {
                let chosen = ask.await;
                let _ = this.update(cx, |v, cx| match chosen {
                    Ok(Ok(Some(p))) => match p.first().map(|p| paths::adopt_sound(p, slot)) {
                        Some(Ok(path)) => change(cx, |s| set(s, path)),
                        Some(Err(e)) => v.say(e, cx),
                        None => {}
                    },
                    Ok(Err(e)) => v.say(format!("Não consegui abrir o seletor de arquivos: {e}"), cx),
                    _ => {}
                });
            })
            .detach();
        });
        let control = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().text_size(px(13.)).text_color(t.ink_2).child(if own { "arquivo seu" } else { "som original" }))
            .child(button(("trocar", slot_id(slot)), "Trocar…", t).when(on, |b| b.on_click(pick)))
            .when(own, |d| d.child(button(("original", slot_id(slot)), "Usar o original", t).on_click(move |_, _, cx| change(cx, |s| set(s, String::new())))))
            .child(button(("ouvir", slot_id(slot)), "Ouvir", t).on_click(move |_, _, cx| send(Msg::Preview(sound), cx)));
        self.row(title, "", on, t, control)
    }

    fn key(&self, i: usize, s: &Settings, t: &Theme, cx: &mut Context<Self>) -> Div {
        let (id, get, set) = KEYS[i];
        let title = ACTIONS[i].1;
        let now = get(s);
        let waiting = self.capturing == Some(id);
        let text = if waiting {
            "Tecle a combinação…".to_string()
        } else if now.is_empty() {
            "sem atalho".into()
        } else {
            now.clone()
        };
        let ink = t.ink_2;
        let control = div()
            .flex()
            .gap(px(8.))
            .child(
                press(("tecla", i), format!("{title}: {text}"), t)
                    .min_w(px(160.))
                    .rounded(px(11.))
                    .px(px(11.))
                    .py(px(6.))
                    .bg(t.panel_2)
                    .text_center()
                    .when(waiting, |d| d.border_color(t.focus_soft))
                    .when(!waiting, |d| d.font_weight(FontWeight::BOLD).hover(move |s| s.border_color(ink)))
                    .child(text)
                    .when(waiting, |d| d.track_focus(&self.capture_focus))
                    .on_click(cx.listener(move |v, _, window, cx| {
                        v.capturing = Some(id);
                        // sem isto o foco fica no painel e a combinação nunca chega aqui
                        window.focus(&v.capture_focus, cx);
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(move |v, e: &KeyDownEvent, _, cx| {
                        if v.capturing != Some(id) || matches!(e.keystroke.key.as_str(), "control" | "alt" | "shift" | "platform" | "") {
                            return;
                        }
                        cx.stop_propagation();
                        if e.keystroke.key == "escape" {
                            v.capturing = None;
                        } else if let Some(k) = combo(&e.keystroke) {
                            v.capturing = None;
                            change(cx, |s| set(s, k));
                        } else {
                            v.say("Use Ctrl, Alt ou Super junto com outra tecla.", cx);
                        }
                        cx.notify();
                    }))
                    .on_mouse_down_out(cx.listener(move |v, _, _, cx| {
                        if v.capturing == Some(id) {
                            v.capturing = None;
                            cx.notify();
                        }
                    })),
            )
            .child(button(("limpar", i), "Limpar", t).on_click(cx.listener(move |v, _, _, cx| {
                v.capturing = None;
                change(cx, |s| set(s, String::new()));
                cx.notify();
            })));
        self.row(title, "", true, t, control)
    }
}

fn slot_id(slot: &str) -> usize {
    ["focus", "break", "end", "tick"].iter().position(|s| *s == slot).unwrap_or(9)
}
fn section(title: &str, intro: &str, t: &Theme) -> Div {
    div()
        .mb(px(30.))
        .child(div().text_size(px(18.)).line_height(px(27.)).font_weight(FontWeight::BOLD).mb(px(4.)).child(title.to_string()))
        .when(!intro.is_empty(), |d| {
            d.child(div().max_w(px(560.)).mb(px(6.)).text_size(px(14.)).line_height(px(20.)).text_color(t.ink_2).child(intro.to_string()))
        })
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &Theme::of(window, cx);
        let (s, report) = {
            let p = pomo(cx).read(cx);
            (p.settings.clone(), p.keys().clone())
        };
        let s = &s;
        let me = cx.entity();
        let close = Rc::new(move |v: &'static str, _: &mut Window, cx: &mut App| {
            change(cx, |s| s.on_close = if v == "sair" { OnClose::Quit } else { OnClose::Tray });
            me.update(cx, |v, cx| v.look_for_tray(cx));
        });
        let close_hint = match s.on_close {
            OnClose::Quit => "O app é encerrado e a contagem para. O foco feito até ali fica gravado.",
            OnClose::Tray if self.no_tray => "Não encontrei uma bandeja aqui, então fechar só minimiza a janela.",
            OnClose::Tray => "O app segue contando na bandeja. Para encerrar: menu do ícone, Sair.",
        };
        let keynote = match report.backend {
            Backend::None => {
                "Neste ambiente gráfico o app não pode registrar atalhos sozinho. Crie-os nas configurações do sistema apontando para “pomodengo --alternar”, “--pular”, “--janela” ou “--pausar-1h”."
            }
            _ if !report.failed.is_empty() => "Alguma combinação já é usada por outro programa e não foi registrada. Tente outra.",
            _ => "Funcionam com a janela escondida e com qualquer programa em foco. Clique em um atalho para trocar.",
        };
        let volume =
            |id: &'static str, title: &'static str, v: u32, set: Set<u32>| slider(id, title, v, 0, t, Rc::new(move |v, _, cx| change(cx, |s| set(s, v))));
        let theme = choice(
            "tema",
            "Tema",
            &s.theme,
            &[("system", "Do sistema"), ("light", "Claro"), ("dark", "Escuro")],
            t,
            Rc::new(|v, _, cx| change(cx, |s| s.theme = v.into())),
        );
        let motion = choice(
            "animacoes",
            "Animações",
            &s.motion,
            &[("system", "Do sistema"), ("full", "Sempre"), ("reduced", "Paradas")],
            t,
            Rc::new(|v, _, cx| change(cx, |s| s.motion = v.into())),
        );
        let on_close = choice(
            "ao-fechar",
            "Ao fechar a janela",
            if s.on_close == OnClose::Quit { "sair" } else { "bandeja" },
            &[("bandeja", "Ir para a bandeja"), ("sair", "Encerrar o app")],
            t,
            close,
        );

        div()
            .child(
                section("Companhia", "Escolha de 1 a 3 pets.", t)
                    .child(div().max_w(px(460.)).mt(px(8.)).mb(px(10.)).child(self.picker.clone()))
                    .child(self.row("Animações", "“Do sistema” respeita a opção de animações reduzidas do KDE Plasma e do Windows.", true, t, motion))
                    .child(self.row(
                        "Suas próprias imagens",
                        "Coloque PNG, WebP, GIF ou SVG na pasta “mascotes” para trocar o desenho de cada pose.",
                        true,
                        t,
                        div().flex().gap(px(8.)).child(button("abrir-pasta", "Abrir a pasta", t).on_click(|_, _, _| paths::open_data_dir())).child(
                            button("reler", "Reler imagens", t).on_click(cx.listener(|v, _, _, cx| {
                                super::sprites::reload(cx);
                                v.say("Imagens relidas.", cx);
                                cx.refresh_windows();
                            })),
                        ),
                    )),
            )
            .child(
                section("Janela e bandeja", "", t)
                    .child(self.row("Ao fechar a janela", close_hint, true, t, on_close))
                    .child(self.toggle("minimize_to_tray", "Minimizar manda para a bandeja", "", s, t, |s| s.minimize_to_tray, |s, v| s.minimize_to_tray = v))
                    .child(self.toggle("always_on_top", "Manter sempre no topo", top_hint(), s, t, |s| s.always_on_top, |s, v| s.always_on_top = v))
                    .child(self.row("Tema", "", true, t, theme)),
            )
            .child(
                section("Ciclo de foco", "", t)
                    .child(self.number("focus_min", "", true, t))
                    .child(self.number("short_min", "", true, t))
                    .child(self.number("long_min", "", true, t))
                    .child(self.number("rounds", "", true, t))
                    .child(self.toggle("auto_breaks", "Começar as pausas sozinho", "", s, t, |s| s.auto_breaks, |s, v| s.auto_breaks = v))
                    .child(self.toggle(
                        "auto_focus",
                        "Voltar ao foco sozinho",
                        "Se desligar, o app espera você apertar iniciar depois de cada pausa.",
                        s,
                        t,
                        |s| s.auto_focus,
                        |s, v| s.auto_focus = v,
                    )),
            )
            .child(
                section("Pausas para o corpo", "Nenhuma pausa é obrigatória: dá para adiar 5 minutos até três vezes, pular ou sair com Esc.", t)
                    .child(self.toggle(
                        "eye_on",
                        "Descanso dos olhos",
                        "A cada 20 minutos, 20 segundos olhando a uns 6 metros.",
                        s,
                        t,
                        |s| s.eye_on,
                        |s, v| s.eye_on = v,
                    ))
                    .child(self.name(&self.eye_name, s.eye_on, t))
                    .child(self.number("eye_every", "", s.eye_on, t))
                    .child(self.number("eye_secs", "", s.eye_on, t))
                    .child(self.toggle(
                        "stretch_on",
                        "Alongamento",
                        "Três movimentos para copiar junto com os pets.",
                        s,
                        t,
                        |s| s.stretch_on,
                        |s, v| s.stretch_on = v,
                    ))
                    .child(self.name(&self.stretch_name, s.stretch_on, t))
                    .child(self.number("stretch_every", "", s.stretch_on, t))
                    .child(self.number("stretch_min", "", s.stretch_on, t))
                    .child(self.toggle(
                        "ergo_only_focus",
                        "Contar só durante o foco",
                        "Desligado, conta todo o tempo de uso do computador.",
                        s,
                        t,
                        |s| s.ergo_only_focus,
                        |s, v| s.ergo_only_focus = v,
                    )),
            )
            .child(
                section(
                    "Frases e lembretes das pausas",
                    "Clique em uma frase para editar. Elas aparecem em ordem aleatória, e nenhuma se repete antes de todas passarem.",
                    t,
                )
                .child(self.phrases_box(s, t, cx))
                .child(self.number("phrase_secs", "", true, t)),
            )
            .child(
                section("Tela de pausa", "", t)
                    .child(self.number("veil", "Mais baixa deixa ver melhor o desfoque; mais alta dá mais leitura.", true, t))
                    .child(self.toggle("all_monitors", "Cobrir todos os monitores", "", s, t, |s| s.all_monitors, |s, v| s.all_monitors = v)),
            )
            .child(
                section("Quando não interromper", "A pausa espera quando há tela cheia, apresentação ou Não Perturbe.", t)
                    .child(self.number("idle_secs", "Sem teclado nem mouse por esse tempo, ou com a tela bloqueada, a contagem para.", true, t))
                    .child(self.toggle(
                        "notify_held",
                        "Avisar que a pausa está esperando",
                        "Mostra uma notificação discreta do sistema.",
                        s,
                        t,
                        |s| s.notify_held,
                        |s, v| s.notify_held = v,
                    )),
            )
            .child(
                section("Sons", "", t)
                    .child(self.toggle("alert_on", "Avisos", "", s, t, |s| s.alert_on, |s, v| s.alert_on = v))
                    .child(self.row(
                        "Volume dos avisos",
                        "",
                        s.alert_on,
                        t,
                        volume("alert_volume", "Volume dos avisos", s.alert_volume, |s, v| s.alert_volume = v),
                    ))
                    .child(self.sound("Começo do foco", "focus", Sound::Focus, s, s.alert_on, t, |s| s.sound_focus.clone(), |s, v| s.sound_focus = v, cx))
                    .child(self.sound("Começo da pausa", "break", Sound::Break, s, s.alert_on, t, |s| s.sound_break.clone(), |s, v| s.sound_break = v, cx))
                    .child(self.sound("Fim da pausa", "end", Sound::End, s, s.alert_on, t, |s| s.sound_end.clone(), |s, v| s.sound_end = v, cx))
                    .child(self.toggle("tick_focus", "Tique-taque durante o foco", "", s, t, |s| s.tick_focus, |s, v| s.tick_focus = v))
                    .child(self.toggle("tick_break", "Tique-taque durante as pausas", "", s, t, |s| s.tick_break, |s, v| s.tick_break = v))
                    .child(self.row(
                        "Volume do tique-taque",
                        "",
                        true,
                        t,
                        volume("tick_volume", "Volume do tique-taque", s.tick_volume, |s, v| s.tick_volume = v),
                    ))
                    .child(self.sound("Som do tique-taque", "tick", Sound::Tick, s, true, t, |s| s.sound_tick.clone(), |s, v| s.sound_tick = v, cx)),
            )
            .child((0..KEYS.len()).fold(section("Atalhos globais", keynote, t), |d, i| d.child(self.key(i, s, t, cx))))
    }
}

#[cfg(target_os = "linux")]
fn top_hint() -> &'static str {
    use crate::system::monitor::{kwin_ready, on_wayland};
    if on_wayland() && !kwin_ready() { "Neste ambiente Wayland só o sistema pode fazer isso: use o menu da barra de título." } else { "" }
}
#[cfg(not(target_os = "linux"))]
fn top_hint() -> &'static str {
    ""
}

#[cfg(test)]
mod tests {
    use super::{Keystroke, PHRASES, combo, missing};

    #[test]
    fn combinations_need_a_modifier() {
        let k = |s: &'static str| combo(&Keystroke::parse(s).unwrap());
        assert_eq!(k("ctrl-alt-p").as_deref(), Some("Ctrl+Alt+P"));
        assert_eq!(k("ctrl-shift-pagedown").as_deref(), Some("Ctrl+Shift+PageDown"));
        assert_eq!(k("f9").as_deref(), Some("F9"));
        assert_eq!((k("p"), k("shift-a"), k("f")), (None, None, None));
    }
    #[test]
    fn restoring_brings_back_only_what_is_missing() {
        let now = vec!["Minha frase".to_string(), PHRASES[0].to_uppercase()];
        let m = missing(&now);
        assert_eq!(m.len(), PHRASES.len() - 1);
        assert!(!m.contains(&PHRASES[0].to_string()));
    }
}
