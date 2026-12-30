//! Ícone da bandeja: um arco de progresso desenhado em tempo real, com cor e símbolo por estado.
//!
//! No Linux usamos StatusNotifierItem direto (ksni), que aceita dica de tela e clique
//! esquerdo no Plasma; no Windows, `tray-icon`.

use crate::app::{Msg, Sender, Tab};
use tiny_skia::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Focus,
    Short,
    Long,
    Eye,
    Stretch,
    Paused,
    Suspended,
}

/// Tudo o que a bandeja mostra. Só redesenhamos quando algo aqui muda.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub look: Look,
    pub step: u32, // progresso de 0 a STEPS
    pub title: String,
    pub detail: String,
    pub toggle_label: &'static str,
    pub suspended: bool,
    pub in_break: bool,
}
pub const STEPS: u32 = 60;

pub enum Entry {
    Item { id: &'static str, label: String, enabled: bool },
    Line,
}

pub fn message(id: &str) -> Option<Msg> {
    use crate::core::timer::Kind;
    Some(match id {
        "toggle" => Msg::Toggle,
        "skip" => Msg::SkipRound,
        "eye" => Msg::TakeNow(Kind::Eye),
        "stretch" => Msg::TakeNow(Kind::Stretch),
        "hour" => Msg::SuspendHour,
        "tomorrow" => Msg::SuspendTomorrow,
        "resume" => Msg::Resume,
        "open" => Msg::Show,
        "history" => Msg::Panel(Tab::History),
        "settings" => Msg::Panel(Tab::Settings),
        "quit" => Msg::Quit,
        _ => return None,
    })
}

pub fn entries(v: &View) -> Vec<Entry> {
    let i = |id, label: &str, enabled| Entry::Item { id, label: label.into(), enabled };
    let mut m = vec![
        i("title", &v.title, false),
        i("detail", &v.detail, false),
        Entry::Line,
        i("toggle", v.toggle_label, !v.in_break),
        i("skip", "Pular a rodada", true),
        Entry::Line,
        i("eye", "Descansar os olhos agora", !v.in_break),
        i("stretch", "Alongar agora", !v.in_break),
        Entry::Line,
    ];
    if v.suspended {
        m.push(i("resume", "Retomar agora", true));
    } else {
        m.push(i("hour", "Pausar por 1 hora", true));
        m.push(i("tomorrow", "Pausar até amanhã", true));
    }
    m.extend([
        Entry::Line,
        i("open", "Abrir o Pomodengo", true),
        i("history", "Histórico", true),
        i("settings", "Ajustes", true),
        Entry::Line,
        i("quit", "Sair", true),
    ]);
    m
}

pub fn color(look: Look) -> [u8; 3] {
    match look {
        Look::Focus => [226, 92, 98],
        Look::Short => [214, 158, 62],
        Look::Long => [86, 140, 186],
        Look::Eye => [92, 160, 128],
        Look::Stretch => [168, 122, 176],
        Look::Paused | Look::Suspended => [150, 146, 142],
    }
}

pub fn render(look: Look, step: u32, size: u32) -> Pixmap {
    let mut px = Pixmap::new(size, size).expect("tamanho válido");
    let s = size as f32 / 48.0;
    let t = Transform::from_scale(s, s);
    let [r, g, b] = color(look);
    let paint = |r, g, b, a| {
        let mut p = Paint { anti_alias: true, ..Default::default() };
        p.set_color_rgba8(r, g, b, a);
        p
    };
    // disco creme: o símbolo precisa aparecer em painel claro e escuro
    if let Some(c) = PathBuilder::from_circle(24.0, 24.0, 23.0) {
        px.fill_path(&c, &paint(52, 38, 34, 235), FillRule::Winding, t, None);
    }
    let stroke = Stroke { width: 6.0, line_cap: LineCap::Round, ..Default::default() };
    if let Some(p) = arc(24.0, 24.0, 18.5, 1.0) {
        px.stroke_path(&p, &paint(255, 246, 234, 46), &stroke, t, None);
    }
    if step > 0
        && let Some(p) = arc(24.0, 24.0, 18.5, step.min(STEPS) as f32 / STEPS as f32)
    {
        px.stroke_path(&p, &paint(r, g, b, 255), &stroke, t, None);
    }
    let ink = paint(255, 246, 234, 255);
    let mut dots = |list: &[(f32, f32, f32)]| {
        for (x, y, r) in list {
            if let Some(c) = PathBuilder::from_circle(*x, *y, *r) {
                px.fill_path(&c, &ink, FillRule::Winding, t, None);
            }
        }
    };
    match look {
        Look::Focus => dots(&[(24.0, 27.6, 5.2), (17.2, 23.4, 2.6), (21.6, 18.6, 2.7), (26.8, 18.6, 2.7), (31.0, 23.4, 2.6)]), // patinha
        Look::Eye => {
            dots(&[(24.0, 24.0, 3.8)]);
            let mut p = PathBuilder::new();
            p.move_to(14.0, 24.0);
            p.quad_to(24.0, 14.0, 34.0, 24.0);
            p.quad_to(24.0, 34.0, 14.0, 24.0);
            p.close();
            line(&mut px, p, &ink, 2.6, t);
        }
        Look::Short => {
            // xícara
            let mut p = PathBuilder::new();
            p.move_to(16.0, 20.0);
            p.line_to(29.0, 20.0);
            p.line_to(28.0, 30.0);
            p.quad_to(22.5, 33.5, 17.0, 30.0);
            p.close();
            if let Some(p) = p.finish() {
                px.fill_path(&p, &ink, FillRule::Winding, t, None);
            }
            let mut h = PathBuilder::new();
            h.move_to(29.0, 22.5);
            h.quad_to(35.0, 23.0, 28.6, 28.4);
            line(&mut px, h, &ink, 2.4, t);
        }
        Look::Long => {
            // lua
            let mut p = PathBuilder::new();
            p.move_to(27.0, 14.6);
            p.cubic_to(17.0, 13.5, 13.0, 24.0, 18.0, 30.0);
            p.cubic_to(22.5, 35.5, 31.5, 34.0, 33.6, 28.0);
            p.cubic_to(25.5, 29.5, 21.5, 21.0, 27.0, 14.6);
            p.close();
            if let Some(p) = p.finish() {
                px.fill_path(&p, &ink, FillRule::Winding, t, None);
            }
        }
        Look::Stretch => {
            // costas arqueadas
            dots(&[(15.8, 27.0, 3.0)]);
            let mut p = PathBuilder::new();
            p.move_to(18.0, 33.0);
            p.quad_to(18.6, 16.0, 25.5, 16.0);
            p.quad_to(32.0, 16.0, 32.0, 33.0);
            line(&mut px, p, &ink, 3.4, t);
        }
        Look::Paused => {
            for x in [18.0, 26.0] {
                if let Some(r) = Rect::from_xywh(x, 16.5, 4.4, 15.0) {
                    px.fill_rect(r, &ink, t, None);
                }
            }
        }
        Look::Suspended => {
            // "Z" de soneca
            let mut p = PathBuilder::new();
            p.move_to(18.0, 17.5);
            p.line_to(30.0, 17.5);
            p.line_to(18.0, 30.5);
            p.line_to(30.0, 30.5);
            line(&mut px, p, &ink, 3.4, t);
        }
    }
    px
}

fn line(px: &mut Pixmap, p: PathBuilder, ink: &Paint, width: f32, t: Transform) {
    if let Some(p) = p.finish() {
        px.stroke_path(&p, ink, &Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }, t, None);
    }
}

/// Arco a partir do meio-dia, no sentido horário. `k` vai de 0 a 1.
fn arc(cx: f32, cy: f32, r: f32, k: f32) -> Option<Path> {
    let n = (72.0 * k).ceil().max(2.0) as u32;
    let mut p = PathBuilder::new();
    for i in 0..=n {
        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k * i as f32 / n as f32;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            p.move_to(x, y);
        } else {
            p.line_to(x, y);
        }
    }
    p.finish()
}

fn rgba(p: &Pixmap) -> Vec<u8> {
    p.pixels()
        .iter()
        .flat_map(|c| {
            let c = c.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

// ============================================================ Linux
#[cfg(target_os = "linux")]
mod os {
    use super::*;
    use ksni::blocking::{Handle, TrayMethods};
    use ksni::menu::{MenuItem, StandardItem};

    struct Sni {
        v: View,
        tx: Sender,
        icons: Vec<ksni::Icon>,
    }
    fn icons(v: &View) -> Vec<ksni::Icon> {
        [22u32, 44, 64]
            .iter()
            .map(|&n| {
                let mut data = rgba(&render(v.look, v.step, n));
                data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.rotate_right(1)); // RGBA → ARGB
                ksni::Icon { width: n as i32, height: n as i32, data }
            })
            .collect()
    }
    impl ksni::Tray for Sni {
        fn id(&self) -> String {
            "pomodengo".into()
        }
        fn title(&self) -> String {
            "Pomodengo".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            self.icons.clone()
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip { title: self.v.title.clone(), description: self.v.detail.clone(), ..Default::default() }
        }
        fn activate(&mut self, _: i32, _: i32) {
            let _ = self.tx.unbounded_send(Msg::ShowHide);
        }
        fn secondary_activate(&mut self, _: i32, _: i32) {
            let _ = self.tx.unbounded_send(Msg::Toggle);
        }
        fn menu(&self) -> Vec<MenuItem<Self>> {
            entries(&self.v)
                .into_iter()
                .map(|e| match e {
                    Entry::Line => MenuItem::Separator,
                    Entry::Item { id, label, enabled } => StandardItem {
                        label,
                        enabled,
                        activate: Box::new(move |t: &mut Self| {
                            if let Some(m) = message(id) {
                                let _ = t.tx.unbounded_send(m);
                            }
                        }),
                        ..Default::default()
                    }
                    .into(),
                })
                .collect()
        }
    }

    pub struct Tray(Option<Handle<Sni>>);
    impl Tray {
        pub fn new(tx: Sender, v: &View) -> Self {
            let t = Sni { icons: icons(v), v: v.clone(), tx };
            Tray(t.assume_sni_available(true).spawn().map_err(|e| eprintln!("bandeja indisponível: {e}")).ok())
        }
        /// Sem ninguém para mostrar o ícone (GNOME puro, por exemplo), esconder a janela deixaria
        /// o app inalcançável. Perguntamos na hora, porque o painel pode aparecer ou sumir depois.
        pub fn visible(&self) -> bool {
            let watcher = || {
                let c = crate::system::monitor::bus().ok()?;
                let args = ("org.kde.StatusNotifierWatcher", "IsStatusNotifierHostRegistered");
                let m = c.call_method(Some(args.0), "/StatusNotifierWatcher", Some("org.freedesktop.DBus.Properties"), "Get", &args).ok()?;
                bool::try_from(m.body().deserialize::<zbus::zvariant::OwnedValue>().ok()?).ok()
            };
            self.0.is_some() && watcher().unwrap_or(false)
        }
        pub fn update(&self, v: &View) {
            if let Some(h) = &self.0 {
                h.update(|t| {
                    if (t.v.look, t.v.step) != (v.look, v.step) {
                        t.icons = icons(v);
                    }
                    t.v = v.clone();
                });
            }
        }
    }
}

// ============================================================ Windows
#[cfg(target_os = "windows")]
mod os {
    use super::*;
    use std::cell::RefCell;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
        icon: Option<TrayIcon>,
        last: RefCell<View>,
    }

    fn menu(v: &View) -> Menu {
        let m = Menu::new();
        for e in entries(v) {
            let _ = match e {
                Entry::Line => m.append(&PredefinedMenuItem::separator()),
                Entry::Item { id, label, enabled } => m.append(&MenuItem::with_id(id, label, enabled, None)),
            };
        }
        m
    }
    fn image(v: &View) -> Option<Icon> {
        Icon::from_rgba(rgba(&render(v.look, v.step, 32)), 32, 32).ok()
    }
    fn tip(v: &View) -> String {
        format!("{}\n{}", v.title, v.detail).chars().take(120).collect() // o Windows corta em 127
    }

    impl Tray {
        /// Precisa nascer na thread da interface, que é a que recebe as mensagens do Windows.
        pub fn new(tx: Sender, v: &View) -> Self {
            let tx2 = tx.clone();
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                if let Some(m) = message(e.id().as_ref()) {
                    let _ = tx.unbounded_send(m);
                }
            }));
            TrayIconEvent::set_event_handler(Some(move |e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                    let _ = tx2.unbounded_send(Msg::ShowHide);
                }
            }));
            let mut b = TrayIconBuilder::new().with_tooltip(tip(v)).with_menu(Box::new(menu(v))).with_menu_on_left_click(false);
            if let Some(i) = image(v) {
                b = b.with_icon(i);
            }
            Tray { icon: b.build().map_err(|e| eprintln!("bandeja indisponível: {e}")).ok(), last: RefCell::new(v.clone()) }
        }
        pub fn visible(&self) -> bool {
            self.icon.is_some()
        }
        pub fn update(&self, v: &View) {
            let Some(t) = &self.icon else { return };
            let last = self.last.replace(v.clone());
            if (last.look, last.step) != (v.look, v.step) {
                let _ = t.set_icon(image(v));
            }
            let _ = t.set_tooltip(Some(tip(v)));
            // trocar o menu enquanto ele está aberto o fecharia; só troca se algum item mudou
            if (&last.title, &last.detail, last.toggle_label, last.suspended, last.in_break) != (&v.title, &v.detail, v.toggle_label, v.suspended, v.in_break) {
                t.set_menu(Some(Box::new(menu(v))));
            }
        }
    }
}
pub use os::Tray;

#[cfg(test)]
mod tests {
    use super::*;

    fn colored(look: Look, step: u32) -> usize {
        let [r, g, b] = color(look);
        rgba(&render(look, step, 64)).chunks(4).filter(|p| p[0].abs_diff(r) < 4 && p[1].abs_diff(g) < 4 && p[2].abs_diff(b) < 4).count()
    }

    #[test]
    fn arc_grows_with_progress() {
        for l in [Look::Focus, Look::Short, Look::Long, Look::Eye, Look::Stretch] {
            let n: Vec<usize> = [0, 15, 30, 45, 60].iter().map(|s| colored(l, *s)).collect();
            assert!(n[0] == 0 && n.windows(2).all(|w| w[0] < w[1]), "{l:?} {n:?}");
        }
    }

    #[test]
    fn menu_ids_all_have_actions() {
        let v = View { look: Look::Focus, step: 1, title: "t".into(), detail: "d".into(), toggle_label: "x", suspended: false, in_break: false };
        for v in [v.clone(), View { suspended: true, ..v }] {
            for e in entries(&v) {
                if let Entry::Item { id, enabled: true, .. } = e {
                    assert!(message(id).is_some(), "{id}");
                }
            }
        }
    }

    /// `POMODENGO_ICONES=pasta cargo test` grava os ícones para conferência visual.
    #[test]
    fn dump_icons() {
        let Ok(dir) = std::env::var("POMODENGO_ICONES") else { return };
        for (i, l) in [Look::Focus, Look::Short, Look::Long, Look::Eye, Look::Stretch, Look::Paused, Look::Suspended].iter().enumerate() {
            for n in [22, 96] {
                render(*l, 12 + 7 * i as u32, n).save_png(format!("{dir}/{i}-{n}.png")).unwrap();
            }
        }
    }
}
