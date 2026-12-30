//! Janela de histórico e ajustes.

use super::history::History;
use super::settings_view::SettingsView;
use super::theme::Theme;
use super::{NextField, PrevField};
use crate::app::{Tab, pomo};
use gpui::{prelude::*, *};

pub struct Panel {
    tab: Tab,
    focus: FocusHandle,
    history: Entity<History>,
    settings: Entity<SettingsView>,
    scroll: [ScrollHandle; 2],
    _subs: Vec<Subscription>,
}

impl Panel {
    pub fn new(tab: Tab, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let p = pomo(cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut me = Panel {
            tab,
            focus,
            history: cx.new(History::new),
            settings: cx.new(|cx| SettingsView::new(window, cx)),
            scroll: Default::default(),
            _subs: vec![cx.observe(&p, |_, _, cx| cx.notify()), cx.observe_window_appearance(window, |_, _, cx| cx.notify())],
        };
        me.open(tab, window, cx);
        me
    }
    pub fn open(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        window.set_window_title(if tab == Tab::History { "Pomodengo: histórico" } else { "Pomodengo: ajustes" });
        if tab == Tab::History {
            self.history.update(cx, |h, cx| h.refresh(cx));
        }
        cx.notify();
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::of(window, cx);
        let tabs = [(Tab::History, "historico", "Histórico"), (Tab::Settings, "ajustes", "Ajustes")].map(|(tab, id, label)| {
            let on = tab == self.tab;
            let ring = t.ink;
            div()
                .id(id)
                .role(Role::Tab)
                .aria_label(label)
                .aria_selected(on)
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .px(px(2.))
                .pt(px(8.))
                .pb(px(9.))
                .text_size(px(17.))
                .font_weight(FontWeight::BOLD)
                .text_color(if on { t.ink } else { t.ink_2 })
                .border_b_3()
                .border_color(if on { t.focus_soft } else { transparent_black() })
                .hover(move |s| s.text_color(ring))
                .focus_visible(move |s| s.border_color(ring))
                .child(label)
                .on_click(cx.listener(move |p, _, w, cx| p.open(tab, w, cx)))
        });
        div()
            .id("painel")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(t.bg)
            .text_color(t.ink)
            .font_family("Zen Maru Gothic")
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(15.))
            .line_height(px(21.5))
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PrevField, window, cx| window.focus_prev(cx))
            .on_key_down(cx.listener(|p, e: &KeyDownEvent, _, cx| {
                let h = &p.scroll[(p.tab == Tab::Settings) as usize];
                let (page, end) = (h.bounds().size.height * 0.9, h.max_offset().y);
                let y = -h.offset().y;
                let to = match e.keystroke.key.as_str() {
                    "pagedown" => y + page,
                    "pageup" => y - page,
                    "home" => px(0.),
                    "end" => end,
                    "down" => y + px(60.),
                    "up" => y - px(60.),
                    _ => return,
                };
                h.set_offset(point(px(0.), -to.clamp(px(0.), end)));
                cx.notify();
            }))
            .child(
                div()
                    .flex_none()
                    .px(px(24.))
                    .pt(px(12.))
                    .border_b(px(1.5))
                    .border_color(t.line)
                    .child(div().id("abas").role(Role::TabList).flex().gap(px(22.)).max_w(px(820.)).mx_auto().children(tabs)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        div()
                            .id(if self.tab == Tab::History { "corpo-historico" } else { "corpo-ajustes" })
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll[(self.tab == Tab::Settings) as usize])
                            .px(px(24.))
                            .pt(px(20.))
                            .pb(px(48.))
                            .child(
                                div()
                                    .max_w(px(820.))
                                    .mx_auto()
                                    .map(|d| if self.tab == Tab::History { d.child(self.history.clone()) } else { d.child(self.settings.clone()) }),
                            ),
                    )
                    .child(super::widgets::scrollbar(&self.scroll[(self.tab == Tab::Settings) as usize], &t)),
            )
            .children(self.settings.read(cx).message().map(|m| super::widgets::toast(m, &t)))
    }
}
