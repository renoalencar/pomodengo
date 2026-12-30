//! Controles: botões, chaves, escolhas e volume. Todos funcionam por teclado e têm papel e nome
//! para leitores de tela.

use super::theme::Theme;
use gpui::{prelude::*, *};
use std::rc::Rc;

pub type Act<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// Base de tudo o que se clica. O anel de foco só aparece para quem navega pelo teclado.
pub fn press(id: impl Into<ElementId>, label: impl Into<SharedString>, t: &Theme) -> Stateful<Div> {
    let ring = t.focus_soft;
    div().id(id).role(Role::Button).aria_label(label).focusable().tab_stop(true).cursor_pointer().border(px(1.5)).border_color(t.line).focus_visible(move |s| {
        s.border_color(ring).shadow(vec![BoxShadow { color: ring, offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(1.5), inset: false }])
    })
}
pub fn button(id: impl Into<ElementId>, label: &str, t: &Theme) -> Stateful<Div> {
    let ink = t.ink_2;
    press(id, label.to_string(), t).rounded(px(11.)).px(px(11.)).py(px(6.)).hover(move |s| s.border_color(ink)).child(label.to_string())
}
pub fn icon(name: &'static str, side: f32, color: Hsla) -> Svg {
    svg().path(name).size(px(side)).flex_none().text_color(color)
}

/// Dica que aparece ao parar o ponteiro.
struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::of(window, cx);
        div()
            .font_family("Zen Maru Gothic")
            .text_size(px(13.))
            .bg(t.button)
            .text_color(t.button_ink)
            .rounded(px(9.))
            .px(px(11.))
            .py(px(6.))
            .children(self.0.split('\n').map(|l| div().child(l.to_string())).collect::<Vec<_>>())
    }
}
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

pub fn switch(id: &'static str, label: &str, on: bool, t: &Theme, act: Act<bool>) -> impl IntoElement {
    press(id, label.to_string(), t)
        .role(Role::Switch)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .flex_none()
        .w(px(46.))
        .h(px(27.))
        .rounded_full()
        .border_color(transparent_black())
        .bg(if on { t.ok } else { t.line })
        .child(div().size(px(20.)).mt(px(2.)).ml(px(if on { 21. } else { 2. })).rounded_full().bg(white()))
        .on_click(move |_, w, cx| act(!on, w, cx))
}

/// Duas ou três opções lado a lado, uma escolhida.
pub fn choice(id: &'static str, label: &str, now: &str, options: &[(&'static str, &'static str)], t: &Theme, act: Act<&'static str>) -> impl IntoElement {
    let mut row = div().id(id).role(Role::RadioGroup).aria_label(label.to_string()).flex().flex_none().p(px(3.)).gap(px(2.)).bg(t.panel_2).rounded(px(13.));
    for (i, (value, text)) in options.iter().enumerate() {
        let (on, act, value) = (*value == now, act.clone(), *value);
        let hover = t.line;
        row = row.child(
            press((id, i), *text, t)
                .role(Role::RadioButton)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .border_color(transparent_black())
                .rounded(px(10.))
                .px(px(13.))
                .py(px(3.5))
                .text_color(t.ink_2)
                .when(on, |d| d.bg(t.button).text_color(t.button_ink).font_weight(FontWeight::BOLD))
                .when(!on, |d| d.hover(move |s| s.bg(hover)))
                .child(*text)
                .on_click(move |_, w, cx| act(value, w, cx)),
        );
    }
    row
}

/// Barra de 0 a 100. Clique, arraste ou setas do teclado.
pub fn slider(id: &'static str, label: &str, value: u32, min: u32, t: &Theme, act: Act<u32>) -> impl IntoElement {
    const W: f32 = 170.;
    #[derive(Clone)]
    struct Grab(&'static str);
    impl Render for Grab {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    let k = (value.saturating_sub(min)) as f32 / (100 - min) as f32;
    let left = Rc::new(std::cell::Cell::new(px(0.)));
    let at = {
        let left = left.clone();
        move |x: Pixels| min + (f32::from(x - left.get()) / W * (100 - min) as f32).round().clamp(0., (100 - min) as f32) as u32
    };
    let (a1, a2, a3, at2) = (act.clone(), act.clone(), act, at.clone());
    press(id, label.to_string(), t)
        .role(Role::Slider)
        .aria_numeric_value(value as f64)
        .aria_min_numeric_value(min as f64)
        .aria_max_numeric_value(100.)
        .border_color(transparent_black())
        .rounded(px(8.))
        .relative()
        .w(px(W))
        .h(px(26.))
        .child(canvas(move |b, _, _| left.set(b.left()), |_, _, _, _| ()).absolute().size_full())
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(8.))
                .h(px(6.))
                .rounded_full()
                .bg(t.line)
                .child(div().h_full().rounded_full().w(relative(k)).bg(t.focus_soft)),
        )
        .child(div().absolute().top(px(2.5)).left(px(k * (W - 20.))).size(px(17.)).rounded_full().bg(t.focus_soft).border_2().border_color(t.bg))
        .on_mouse_down(MouseButton::Left, move |e, w, cx| a1(at(e.position.x), w, cx))
        .on_drag(Grab(id), |g, _, _, cx| cx.new(|_| g.clone()))
        .on_drag_move::<Grab>(move |e, w, cx| {
            if e.drag(cx).0 == id {
                a2(at2(e.event.position.x), w, cx)
            }
        })
        .on_key_down(move |e, w, cx| {
            let v = match e.keystroke.key.as_str() {
                "left" | "down" => value.saturating_sub(5).max(min),
                "right" | "up" => (value + 5).min(100),
                "home" => min,
                "end" => 100,
                _ => return,
            };
            cx.stop_propagation();
            a3(v, w, cx)
        })
}

/// Aviso passageiro no rodapé da janela.
pub fn toast(text: &str, t: &Theme) -> impl IntoElement {
    div().absolute().bottom(px(22.)).left_0().right_0().flex().justify_center().child(
        div()
            .id("aviso")
            .role(Role::Alert)
            .aria_label(text.to_string())
            .max_w(relative(0.9))
            .bg(t.button)
            .text_color(t.button_ink)
            .rounded(px(13.))
            .px(px(18.))
            .py(px(11.))
            .child(text.to_string()),
    )
}

/// Barra de rolagem fina, que também se arrasta. O GPUI rola o conteúdo, mas não desenha a barra.
pub fn scrollbar(h: &ScrollHandle, t: &Theme) -> impl IntoElement {
    struct Hold;
    impl Render for Hold {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    let (view, more) = (h.bounds().size.height, h.max_offset().y);
    let shown = more > px(1.);
    let room = view - px(8.);
    let size = (room * (view / (view + more).max(px(1.)))).max(px(36.));
    let y = (room - size) * (-h.offset().y / more.max(px(1.))).clamp(0., 1.);
    let per = more / (room - size).max(px(1.));
    let (h, hover) = (h.clone(), t.ink_2);
    div().absolute().right(px(3.)).top(px(4.)).bottom(px(4.)).w(px(9.)).when(shown, |d| {
        d.child(
            div()
                .id("rolagem")
                .absolute()
                .top(y)
                .h(size)
                .w_full()
                .rounded_full()
                .bg(t.line)
                .hover(move |s| s.bg(hover))
                .on_drag(Hold, |_, _, _, cx| cx.new(|_| Hold))
                .on_drag_move::<Hold>(move |e, window, _| {
                    let at = (e.event.position.y - h.bounds().top() - size / 2.) * per;
                    h.set_offset(point(px(0.), -at.clamp(px(0.), h.max_offset().y)));
                    window.refresh();
                }),
        )
    })
}
