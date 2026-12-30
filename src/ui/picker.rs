//! Botões com o rosto de cada pet, para escolher de 1 a 3.

use super::{stage, theme::Theme, widgets::press};
use crate::app::{change, pomo};
use crate::core::settings::{MAX_PETS, PETS};
use crate::pets::name;
use gpui::{prelude::*, *};
use std::time::Duration;

/// Guarda o aviso de "até 3 por vez". Os pets escolhidos ficam nos ajustes.
#[derive(Default)]
pub struct Picker {
    hint: Option<SharedString>,
    fade: Option<Task<()>>,
}

/// A escolha depois de clicar em `who`, ou o motivo de não poder.
fn toggle(now: &[String], who: &str) -> Result<Vec<String>, String> {
    let on = now.iter().any(|p| p == who);
    match () {
        _ if on && now.len() == 1 => Err("Fique com pelo menos um.".into()),
        _ if !on && now.len() >= MAX_PETS => Err(format!("Até {MAX_PETS} por vez. Tire um para chamar {}.", name(who))),
        _ => Ok(PETS.iter().filter(|p| if **p == who { !on } else { now.iter().any(|x| x == *p) }).map(|p| p.to_string()).collect()),
    }
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::of(window, cx);
        let now = pomo(cx).read(cx).settings.pets.clone();
        let full = now.len() >= MAX_PETS;
        let names = window.viewport_size().width > px(340.);
        let chips = PETS.map(|who| {
            let on = now.iter().any(|p| p == who);
            let blocked = full && !on;
            let tip = if on { (now.len() > 1).then(|| format!("Tirar {}", name(who))) } else { (!full).then(|| format!("Chamar {}", name(who))) };
            let hover = t.panel_2;
            press(who, name(who), &t)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .min_w_0()
                .overflow_hidden()
                .pt(px(4.))
                .pb(px(3.))
                .rounded(px(11.))
                .border_color(if on { t.grass_2 } else { transparent_black() })
                .when(on, |d| d.bg(t.grass).font_weight(FontWeight::BOLD))
                .when(!on && !blocked, |d| d.hover(move |s| s.bg(hover)))
                .when(blocked, |d| d.cursor_not_allowed())
                .text_size(px(10.5))
                .line_height(px(14.))
                .text_color(if on { t.ink } else { t.ink_2 })
                .child(
                    div()
                        .opacity(if on {
                            1.
                        } else if blocked {
                            0.28
                        } else {
                            0.5
                        })
                        .child(stage::face(who, !on)),
                )
                .when(names, |d| d.child(name(who)))
                .when_some(tip, |d, text| d.tooltip(super::widgets::tip(text)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let now = pomo(cx).read(cx).settings.pets.clone();
                    match toggle(&now, who) {
                        Ok(pets) => {
                            this.hint = None;
                            change(cx, |s| s.pets = pets);
                        }
                        Err(why) => {
                            this.hint = Some(why.into());
                            this.fade = Some(cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(Duration::from_millis(3500)).await;
                                let _ = this.update(cx, |p: &mut Picker, cx| {
                                    p.hint = None;
                                    cx.notify();
                                });
                            }));
                        }
                    }
                    cx.notify();
                }))
        });
        div().id("pets").role(Role::Group).aria_label("Quem faz companhia").relative().flex().gap(px(4.)).children(chips).when_some(
            self.hint.clone(),
            |d, h| {
                d.child(deferred(
                    div().absolute().left_0().right_0().bottom(px(68.)).flex().justify_center().child(
                        div()
                            .id("limite")
                            .role(Role::Alert)
                            .aria_label(h.clone())
                            .bg(t.button)
                            .text_color(t.button_ink)
                            .rounded(px(10.))
                            .px(px(12.))
                            .py(px(6.))
                            .text_size(px(13.))
                            .child(h),
                    ),
                ))
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::toggle;

    #[test]
    fn keeps_between_one_and_three_in_the_usual_order() {
        let l = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(toggle(&l("juju"), "tina"), Ok(l("tina juju")));
        assert_eq!(toggle(&l("tina juju"), "tina"), Ok(l("juju")));
        assert!(toggle(&l("juju"), "juju").is_err());
        assert!(toggle(&l("tina kim duque"), "bob").unwrap_err().contains("chamar Bob"));
    }
}
