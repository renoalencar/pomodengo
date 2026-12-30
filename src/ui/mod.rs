//! Interface em GPUI. Cada janela é uma view que observa `app::Pomo`; aqui ficam as peças comuns.

pub mod assets;
mod digits;
mod field;
mod history;
pub mod main_window;
pub mod overlay;
pub mod panel;
mod picker;
mod settings_view;
mod sprites;
mod stage;
mod theme;
mod widgets;

use gpui::{App, KeyBinding, actions};

actions!(pomodengo, [NextField, PrevField]);

pub fn init(cx: &mut App) {
    let fonts = [&include_bytes!("../../assets/fonts/ZenMaruGothic-500.ttf")[..], &include_bytes!("../../assets/fonts/ZenMaruGothic-700.ttf")[..]];
    if let Err(e) = cx.text_system().add_fonts(fonts.map(Into::into).to_vec()) {
        eprintln!("fontes: {e}");
    }
    cx.bind_keys([KeyBinding::new("tab", NextField, None), KeyBinding::new("shift-tab", PrevField, None)]);
    field::init(cx);
    sprites::init(cx);
}

/// "1 h 05", "25 min".
pub fn human(sec: i64) -> String {
    match (sec + 30) / 60 {
        0 if sec > 0 => "1 min".into(),
        m if m < 60 => format!("{m} min"),
        m if m % 60 == 0 => format!("{} h", m / 60),
        m => format!("{} h {:02}", m / 60, m % 60),
    }
}
pub fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    #[test]
    fn durations_read_naturally() {
        let h = super::human;
        assert_eq!([h(0), h(20), h(1500), h(3600), h(3900)], ["0 min", "1 min", "25 min", "1 h", "1 h 05"]);
    }
}
