//! Superfícies lisas e neutras. A cor fica para o estado do cronômetro e para os pets.
use crate::app::{Snapshot, pomo};
use crate::core::timer::Phase;
use gpui::{App, Hsla, Window, WindowAppearance, rgb};

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Hsla,
    pub panel: Hsla,
    pub panel_2: Hsla,
    pub line: Hsla,
    pub track: Hsla,
    pub grass: Hsla,
    pub grass_2: Hsla,
    pub ink: Hsla,
    pub ink_2: Hsla,
    pub focus: Hsla,
    pub focus_soft: Hsla,
    pub short: Hsla,
    pub long: Hsla,
    pub ok: Hsla,
    pub button: Hsla,
    pub button_ink: Hsla,
    pub taken: Hsla,
    pub skipped: Hsla,
    pub heat: [Hsla; 5],
}

impl Theme {
    pub fn new(dark: bool) -> Self {
        let c = |light: u32, night: u32| -> Hsla { rgb(if dark { night } else { light }).into() };
        Theme {
            bg: c(0xf1f2ee, 0x222428),
            panel: c(0xffffff, 0x2c2f34),
            panel_2: c(0xe9ebe5, 0x383c42),
            line: c(0xd3d7cd, 0x4b5058),
            track: c(0xd9ddd3, 0x3b3f46),
            grass: c(0xa9c7b2, 0x41665a),
            grass_2: c(0x94b59f, 0x37584d),
            ink: c(0x29262b, 0xf3f0ea),
            ink_2: c(0x5f5c62, 0xb9b6b0),
            focus: c(0xb83a48, 0xff8a90),
            focus_soft: c(0xd2525f, 0xee6b74),
            short: c(0xa8690a, 0xf0b653),
            long: c(0x2f6b9a, 0x83bde8),
            ok: c(0x2f7a5c, 0x45a37d),
            button: c(0x29262b, 0xf3f0ea),
            button_ink: c(0xffffff, 0x222428),
            taken: c(0x1f8a5f, 0x2fae7c),
            skipped: c(0xcf8a2e, 0xcf8a2e),
            heat: [c(0xdfe2da, 0x353940), c(0xefc0b6, 0x5f3b42), c(0xe08e8a, 0x8d484c), c(0xc55a60, 0xc86066), c(0x8d2c37, 0xf5a3a2)],
        }
    }
    pub fn of(window: &Window, cx: &App) -> Self {
        Theme::new(is_dark(&pomo(cx).read(cx).snap, window))
    }
    pub fn phase(&self, p: Phase) -> Hsla {
        match p {
            Phase::Focus => self.focus,
            Phase::Short => self.short,
            Phase::Long => self.long,
        }
    }
}
fn is_dark(s: &Snapshot, w: &Window) -> bool {
    s.dark.unwrap_or(matches!(w.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark))
}
