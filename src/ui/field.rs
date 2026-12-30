//! Campo de texto de uma linha. O GPUI entrega teclado, seleção e métodos de entrada (IME) em
//! peças separadas; este arquivo as reúne. Baseado no exemplo `input.rs` do GPUI (Apache-2.0).

use super::theme::Theme;
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

actions!(
    field,
    [
        Backspace,
        Delete,
        Left,
        Right,
        WordLeft,
        WordRight,
        SelectLeft,
        SelectRight,
        SelectHome,
        SelectEnd,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
        Enter,
        Cancel,
        Up,
        Down
    ]
);

pub fn init(cx: &mut App) {
    let c = Some("Field");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, c),
        KeyBinding::new("delete", Delete, c),
        KeyBinding::new("left", Left, c),
        KeyBinding::new("right", Right, c),
        KeyBinding::new("ctrl-left", WordLeft, c),
        KeyBinding::new("ctrl-right", WordRight, c),
        KeyBinding::new("shift-left", SelectLeft, c),
        KeyBinding::new("shift-right", SelectRight, c),
        KeyBinding::new("shift-home", SelectHome, c),
        KeyBinding::new("shift-end", SelectEnd, c),
        KeyBinding::new("ctrl-a", SelectAll, c),
        KeyBinding::new("home", Home, c),
        KeyBinding::new("end", End, c),
        KeyBinding::new("ctrl-v", Paste, c),
        KeyBinding::new("ctrl-x", Cut, c),
        KeyBinding::new("ctrl-c", Copy, c),
        KeyBinding::new("enter", Enter, c),
        KeyBinding::new("escape", Cancel, c),
        KeyBinding::new("up", Up, c),
        KeyBinding::new("down", Down, c),
    ]);
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldEvent {
    /// O texto mudou e o campo perdeu o foco, ou a pessoa apertou Enter.
    Commit(String),
    Step(i32),
}

pub struct Field {
    focus: FocusHandle,
    label: SharedString,
    placeholder: SharedString,
    text: String,
    /// Valor em vigor: é para ele que o Esc volta.
    saved: String,
    digits: bool,
    max: usize,
    sel: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    scroll: Pixels,
    dragging: bool,
    _blur: Subscription,
}
impl EventEmitter<FieldEvent> for Field {}
impl Focusable for Field {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Field {
    pub fn new(label: impl Into<SharedString>, text: impl Into<String>, max: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        let _blur = cx.on_blur(&focus, window, |this, _, cx| this.commit(cx));
        let text = text.into();
        Field {
            label: label.into(),
            placeholder: "".into(),
            saved: text.clone(),
            digits: false,
            max,
            sel: text.len()..text.len(),
            text,
            reversed: false,
            marked: None,
            line: None,
            bounds: None,
            scroll: px(0.),
            dragging: false,
            focus,
            _blur,
        }
    }
    pub fn numeric(mut self) -> Self {
        self.digits = true;
        self
    }
    pub fn placeholder(mut self, p: impl Into<SharedString>) -> Self {
        self.placeholder = p.into();
        self
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn set(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.saved = self.text.clone();
        self.sel = self.text.len()..self.text.len();
        self.marked = None;
        cx.notify();
    }
    fn commit(&mut self, cx: &mut Context<Self>) {
        self.dragging = false;
        if self.text != self.saved {
            self.saved = self.text.clone();
            cx.emit(FieldEvent::Commit(self.text.clone()));
        }
        cx.notify();
    }

    fn cursor(&self) -> usize {
        if self.reversed { self.sel.start } else { self.sel.end }
    }
    fn move_to(&mut self, at: usize, cx: &mut Context<Self>) {
        self.sel = at..at;
        self.reversed = false;
        cx.notify();
    }
    fn select_to(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.reversed {
            self.sel.start = at
        } else {
            self.sel.end = at
        }
        if self.sel.end < self.sel.start {
            self.reversed = !self.reversed;
            self.sel = self.sel.end..self.sel.start;
        }
        cx.notify();
    }
    fn prev(&self, at: usize) -> usize {
        self.text.grapheme_indices(true).rev().find(|(i, _)| *i < at).map_or(0, |(i, _)| i)
    }
    fn next(&self, at: usize) -> usize {
        self.text.grapheme_indices(true).find(|(i, _)| *i > at).map_or(self.text.len(), |(i, _)| i)
    }
    fn word(&self, at: usize, ahead: bool) -> usize {
        let mut starts = self.text.unicode_word_indices().map(|(i, _)| i);
        if ahead { starts.find(|i| *i > at).unwrap_or(self.text.len()) } else { starts.take_while(|i| *i < at).last().unwrap_or(0) }
    }
    fn index_at(&self, p: Point<Pixels>) -> usize {
        match (&self.bounds, &self.line) {
            (Some(b), Some(l)) if !self.text.is_empty() => l.closest_index_for_x(p.x - b.left() + self.scroll),
            _ => 0,
        }
    }
    fn copy(&self, cx: &mut Context<Self>) {
        if !self.sel.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.text[self.sel.clone()].to_string()));
        }
    }
    fn replace(&mut self, range: Range<usize>, new: &str, cx: &mut Context<Self>) {
        let mut new: String = new.chars().filter(|c| !c.is_control() && (!self.digits || c.is_ascii_digit())).collect();
        let room = self.max.saturating_sub(self.text.chars().count() - self.text[range.clone()].chars().count());
        if new.chars().count() > room {
            new = new.chars().take(room).collect();
        }
        self.text.replace_range(range.clone(), &new);
        let at = range.start + new.len();
        self.sel = at..at;
        self.reversed = false;
        cx.notify();
    }
    fn erase(&mut self, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.sel.is_empty() {
            self.select_to(to, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }
    fn from16(&self, at: usize) -> usize {
        let mut n = 0;
        self.text
            .char_indices()
            .find(|(_, c)| {
                let here = n >= at;
                n += c.len_utf16();
                here
            })
            .map_or(self.text.len(), |(i, _)| i)
    }
    fn to16(&self, at: usize) -> usize {
        self.text[..at].encode_utf16().count()
    }
    fn range16(&self, r: &Range<usize>) -> Range<usize> {
        self.to16(r.start)..self.to16(r.end)
    }
}

impl EntityInputHandler for Field {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let r = self.from16(r.start)..self.from16(r.end);
        actual.replace(self.range16(&r));
        Some(self.text[r].to_string())
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.range16(&self.sel), reversed: self.reversed })
    }
    fn set_selected_text_range(&mut self, r: Range<usize>, _: &mut Window, cx: &mut Context<Self>) {
        self.sel = self.from16(r.start)..self.from16(r.end);
        self.reversed = false;
        cx.notify();
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.to16(self.text.len()))
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.range16(r))
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, window: &mut Window, cx: &mut Context<Self>) {
        let r = r.map(|r| self.from16(r.start)..self.from16(r.end)).or(self.marked.take()).unwrap_or(self.sel.clone());
        self.marked = None;
        self.replace(r, new, cx);
        window.notify_text_input_changed(&self.focus);
    }
    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, _: Option<Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        let r = r.map(|r| self.from16(r.start)..self.from16(r.end)).or(self.marked.take()).unwrap_or(self.sel.clone());
        let start = r.start;
        self.replace(r, new, cx);
        self.marked = (self.sel.end > start).then_some(start..self.sel.end);
        window.notify_text_input_changed(&self.focus);
    }
    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let x = |i: usize| self.line.as_ref().map_or(px(0.), |l| l.x_for_index(self.from16(i))) - self.scroll;
        Some(Bounds::from_corners(point(b.left() + x(r.start), b.top()), point(b.left() + x(r.end), b.bottom())))
    }
    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.to16(self.index_at(p)))
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::of(window, cx);
        let me = cx.entity();
        let (ring, hover) = (t.focus_soft, t.ink_2);
        let line = canvas(|_, _, _| (), {
            let me = me.clone();
            move |b, _, window, cx| paint(me, b, t, window, cx)
        })
        .w_full()
        .h(px(21.));
        div()
            .id("campo")
            .key_context("Field")
            .track_focus(&self.focus)
            .role(if self.digits { Role::SpinButton } else { Role::TextInput })
            .aria_label(self.label.clone())
            .aria_value(self.text.clone())
            .cursor(CursorStyle::IBeam)
            .overflow_hidden()
            .w_full()
            .px(px(11.))
            .py(px(6.))
            .rounded(px(11.))
            .border(px(1.5))
            .border_color(t.line)
            .bg(t.panel_2)
            .hover(move |s| s.border_color(hover))
            .focus(move |s| s.border_color(ring))
            .on_action(cx.listener(|s, _: &Left, _, cx| s.move_to(if s.sel.is_empty() { s.prev(s.cursor()) } else { s.sel.start }, cx)))
            .on_action(cx.listener(|s, _: &Right, _, cx| s.move_to(if s.sel.is_empty() { s.next(s.cursor()) } else { s.sel.end }, cx)))
            .on_action(cx.listener(|s, _: &WordLeft, _, cx| s.move_to(s.word(s.cursor(), false), cx)))
            .on_action(cx.listener(|s, _: &WordRight, _, cx| s.move_to(s.word(s.cursor(), true), cx)))
            .on_action(cx.listener(|s, _: &SelectLeft, _, cx| s.select_to(s.prev(s.cursor()), cx)))
            .on_action(cx.listener(|s, _: &SelectRight, _, cx| s.select_to(s.next(s.cursor()), cx)))
            .on_action(cx.listener(|s, _: &SelectHome, _, cx| s.select_to(0, cx)))
            .on_action(cx.listener(|s, _: &SelectEnd, _, cx| s.select_to(s.text.len(), cx)))
            .on_action(cx.listener(|s, _: &SelectAll, _, cx| {
                s.move_to(0, cx);
                s.select_to(s.text.len(), cx);
            }))
            .on_action(cx.listener(|s, _: &Home, _, cx| s.move_to(0, cx)))
            .on_action(cx.listener(|s, _: &End, _, cx| s.move_to(s.text.len(), cx)))
            .on_action(cx.listener(|s, _: &Backspace, w, cx| s.erase(s.prev(s.cursor()), w, cx)))
            .on_action(cx.listener(|s, _: &Delete, w, cx| s.erase(s.next(s.cursor()), w, cx)))
            .on_action(cx.listener(|s, _: &Paste, w, cx| {
                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    s.replace_text_in_range(None, &t.replace(['\n', '\r'], " "), w, cx);
                }
            }))
            .on_action(cx.listener(|s, _: &Copy, _, cx| s.copy(cx)))
            .on_action(cx.listener(|s, _: &Cut, w, cx| {
                s.copy(cx);
                s.replace_text_in_range(None, "", w, cx);
            }))
            .on_action(cx.listener(|s, _: &Enter, _, cx| s.commit(cx)))
            .on_action(cx.listener(|s, _: &Cancel, _, cx| {
                let old = s.saved.clone();
                s.set(old, cx);
            }))
            .on_action(cx.listener(|_, _: &Up, _, cx| cx.emit(FieldEvent::Step(1))))
            .on_action(cx.listener(|_, _: &Down, _, cx| cx.emit(FieldEvent::Step(-1))))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, window, cx| {
                    window.focus(&s.focus, cx);
                    s.dragging = true;
                    let at = s.index_at(e.position);
                    match e.click_count {
                        1 if e.modifiers.shift => s.select_to(at, cx),
                        1 => s.move_to(at, cx),
                        2 => {
                            s.move_to(s.word(s.next(at), false), cx);
                            s.select_to(s.text[at..].find(' ').map_or(s.text.len(), |n| at + n), cx);
                        }
                        _ => {
                            s.move_to(0, cx);
                            s.select_to(s.text.len(), cx);
                        }
                    }
                }),
            )
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if s.dragging && e.pressed_button == Some(MouseButton::Left) {
                    s.select_to(s.index_at(e.position), cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.dragging = false))
            .child(line)
    }
}

fn paint(me: Entity<Field>, b: Bounds<Pixels>, t: Theme, window: &mut Window, cx: &mut App) {
    let f = me.read(cx);
    let (focus, focused, sel, cursor, digits) = (f.focus.clone(), f.focus.is_focused(window), f.sel.clone(), f.cursor(), f.digits);
    let (text, color): (SharedString, Hsla) = if f.text.is_empty() { (f.placeholder.clone(), t.ink_2.opacity(0.75)) } else { (f.text.clone().into(), t.ink) };
    let (empty, marked, old) = (f.text.is_empty(), f.marked.clone(), f.scroll);
    let style = window.text_style();
    let run = |len, underline: bool| TextRun {
        len,
        font: style.font(),
        color,
        background_color: None,
        underline: underline.then_some(UnderlineStyle { color: Some(color), thickness: px(1.), wavy: false }),
        strikethrough: None,
    };
    let runs: Vec<TextRun> = match marked.filter(|_| !empty) {
        Some(m) => [run(m.start, false), run(m.end - m.start, true), run(text.len() - m.end, false)].into_iter().filter(|r| r.len > 0).collect(),
        None => vec![run(text.len(), false)],
    };
    let line = window.text_system().shape_line(text, style.font_size.to_pixels(window.rem_size()), &runs, None);
    // mantém o cursor à vista quando o texto é maior que o campo; números ficam à direita
    let (wide, x) = (line.width, if empty { px(0.) } else { line.x_for_index(cursor) });
    let room = b.size.width - px(2.);
    let scroll = match () {
        _ if digits && wide < room => wide - room,
        _ if wide < room => px(0.),
        _ if !focused => px(0.),
        _ => old.max(x - room).min(x).max(px(0.)),
    };
    let at = |i: usize| b.left() - scroll + if empty { px(0.) } else { line.x_for_index(i) };
    window.with_content_mask(Some(ContentMask { bounds: b }), |window| {
        if focused && !sel.is_empty() {
            window.paint_quad(fill(Bounds::from_corners(point(at(sel.start), b.top()), point(at(sel.end), b.bottom())), t.focus_soft.opacity(0.35)));
        }
        let _ = line.paint(point(b.left() - scroll, b.top()), b.size.height, TextAlign::Left, None, window, cx);
        if focused && sel.is_empty() {
            window.paint_quad(fill(Bounds::new(point(at(cursor), b.top() + px(2.)), size(px(1.5), b.size.height - px(4.))), t.ink));
        }
    });
    window.handle_input(&focus, ElementInputHandler::new(b, me.clone()), cx);
    me.update(cx, |f, _| {
        f.line = Some(line);
        f.bounds = Some(b);
        f.scroll = scroll;
    });
}
