//! Janelas: a principal, o painel (histórico e ajustes) e a tela de pausa.
//!
//! Esconder é fechar de verdade: na bandeja o app não tem janela nem textura na memória de vídeo.
//! O estado vive em `app::Pomo`, então reabrir é só desenhar de novo.

use crate::app::{self, Closing, Effect, Msg, Tab, pomo};
use crate::ui::{main_window::Main, overlay::Overlay, panel::Panel};
use gpui::*;
use std::rc::Rc;

const FULL: Size<Pixels> = Size { width: px(380.), height: px(724.) };
const COMPACT: Size<Pixels> = Size { width: px(236.), height: px(172.) };
pub const APP_ID: &str = "pomodengo";

#[derive(Default)]
struct Windows {
    main: Option<WindowHandle<Main>>,
    panel: Option<WindowHandle<Panel>>,
    overlay: Vec<AnyWindowHandle>,
    /// O GPUI abre janelas de forma assíncrona. Enquanto a principal nasce, outro pedido não abre uma segunda.
    opening: bool,
    /// Muda a cada pausa aberta ou fechada: uma tela que chega atrasada é descartada.
    turn: u64,
    /// Posição e tamanho da principal ao ser escondida, para voltar igual.
    place: Option<Bounds<Pixels>>,
}
impl Global for Windows {}

/// Títulos das janelas. O script do KWin (`system/monitor.rs`) as reconhece por eles.
const MAIN: &str = "Pomodengo";
const PANEL: &str = "Pomodengo: ajustes";

pub fn init(cx: &mut App) {
    cx.set_global(Windows::default());
}

pub fn run(effects: Vec<Effect>, cx: &mut App) {
    for e in effects {
        match e {
            Effect::OpenOverlay => open_overlay(cx),
            Effect::CloseOverlay => close_overlay(cx),
            Effect::ShowMain => show_main(cx),
            Effect::ToggleMain => toggle_main(cx),
            Effect::HideMain => hide_main(cx),
            Effect::Panel(t) => show_panel(t, cx),
            Effect::Compact(on) => {
                if let Some(w) = main(cx) {
                    let _ = w.update(cx, |_, w, _| w.resize(if on { COMPACT } else { FULL }));
                }
            }
            Effect::OnTop(on) => {
                if let Some(w) = main(cx) {
                    let _ = w.update(cx, |_, w, _| native::on_top(w, on));
                }
                if let Some(p) = cx.global::<Windows>().panel {
                    let _ = p.update(cx, |_, w, _| native::on_top(w, on));
                }
            }
            Effect::Notify(title, body) => notify(title, body, cx),
            Effect::Quit => cx.quit(),
        }
    }
}

#[cfg(target_os = "linux")]
fn notify(title: String, body: String, _: &App) {
    crate::system::monitor::notify(&title, &body);
}
#[cfg(not(target_os = "linux"))]
fn notify(title: String, body: String, cx: &App) {
    cx.show_system_notification(SystemNotification { tag: "pausa".into(), title: title.into(), body: body.into(), actions: vec![] });
}

// ---------- principal ----------

fn main(cx: &mut App) -> Option<WindowHandle<Main>> {
    let w = cx.global::<Windows>().main?;
    w.update(cx, |_, _, _| ()).is_ok().then_some(w)
}

fn show_main(cx: &mut App) {
    if let Some(w) = main(cx) {
        let _ = w.update(cx, |_, w, _| {
            w.activate_window();
            native::raise(w, MAIN);
        });
        return;
    }
    if std::mem::replace(&mut cx.global_mut::<Windows>().opening, true) {
        return;
    }
    let bounds = cx.global::<Windows>().place.unwrap_or_else(|| Bounds::centered(None, FULL, cx));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some(MAIN.into()), ..Default::default() }),
        window_min_size: Some(size(px(170.), px(130.))),
        app_id: Some(APP_ID.into()),
        window_decorations: Some(WindowDecorations::Server),
        ..Default::default()
    };
    let task = cx.open_window(options, |window, cx| {
        window.on_window_should_close(cx, closing);
        cx.new(|cx| Main::new(window, cx))
    });
    cx.spawn(async move |cx| {
        let w = task.await;
        cx.update(|cx| {
            cx.global_mut::<Windows>().opening = false;
            match w {
                Ok(w) => {
                    cx.global_mut::<Windows>().main = Some(w);
                    let on_top = pomo(cx).read(cx).settings.always_on_top;
                    let _ = w.update(cx, |_, w, _| {
                        w.activate_window();
                        if on_top {
                            native::on_top(w, true);
                        }
                    });
                }
                Err(e) => {
                    eprintln!("não foi possível abrir a janela: {e:#}");
                    // só com o ícone na bandeja, a pessoa não teria como saber o motivo
                    notify(
                        "O Pomodengo não conseguiu abrir a janela".into(),
                        "Ele precisa de um driver de vídeo com Vulkan ou OpenGL (no Windows, Direct3D 11).".into(),
                        cx,
                    );
                }
            }
        })
    })
    .detach();
}

/// Clique no X, Alt+F4 ou "Fechar" na barra de tarefas. Devolve se a janela pode ir embora.
fn closing(window: &mut Window, cx: &mut App) -> bool {
    match pomo(cx).read(cx).closing() {
        Closing::Hide => {
            cx.global_mut::<Windows>().place = Some(window.bounds());
            true
        }
        Closing::Minimize => {
            window.minimize_window();
            false
        }
        Closing::Quit => {
            cx.defer(|cx| app::send(Msg::Quit, cx));
            true
        }
    }
}

fn hide_main(cx: &mut App) {
    if let Some(w) = main(cx) {
        let _ = w.update(cx, |_, window, cx| {
            cx.global_mut::<Windows>().place = Some(window.bounds());
            window.remove_window();
        });
    }
}

fn toggle_main(cx: &mut App) {
    let hidden = main(cx).is_none_or(|w| w.update(cx, |_, w, _| native::minimized(w)).unwrap_or(true));
    if hidden { show_main(cx) } else { hide_main(cx) }
}

/// A janela sumiu da tela. Se foi por ter sido minimizada e o usuário quer assim, vai para a bandeja.
pub fn main_hidden(window: &Window, cx: &mut App) {
    if native::minimized(window) && pomo(cx).read(cx).settings.minimize_to_tray && pomo(cx).read(cx).closing_would_hide() {
        cx.defer(hide_main);
    }
}

// ---------- painel ----------

fn show_panel(tab: Tab, cx: &mut App) {
    if let Some(w) = cx.global::<Windows>().panel
        && w.update(cx, |p, w, cx| {
            p.open(tab, w, cx);
            w.activate_window();
            native::raise(w, PANEL);
        })
        .is_ok()
    {
        return;
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(900.), px(720.)), cx)),
        titlebar: Some(TitlebarOptions { title: Some(PANEL.into()), ..Default::default() }),
        window_min_size: Some(size(px(560.), px(420.))),
        app_id: Some(APP_ID.into()),
        window_decorations: Some(WindowDecorations::Server),
        ..Default::default()
    };
    let task = cx.open_window(options, move |window, cx| cx.new(|cx| Panel::new(tab, window, cx)));
    cx.spawn(async move |cx| match task.await {
        Ok(w) => cx.update(|cx| {
            cx.global_mut::<Windows>().panel = Some(w);
            let on_top = pomo(cx).read(cx).settings.always_on_top;
            let _ = w.update(cx, |_, w, _| {
                w.activate_window();
                // senão ele abriria atrás da janela principal
                if on_top {
                    native::on_top(w, true);
                }
            });
        }),
        Err(e) => eprintln!("não foi possível abrir o painel: {e:#}"),
    })
    .detach();
}

// ---------- pausa ----------

/// Abre a tela de pausa em todos os monitores (ou só no principal). O primeiro leva
/// o cronômetro e os pets; os outros recebem apenas o véu.
fn open_overlay(cx: &mut App) {
    close_overlay(cx);
    let here = main(cx).and_then(|w| w.update(cx, |_, w, cx| w.display(cx)).ok().flatten());
    let mut list: Vec<Rc<dyn PlatformDisplay>> = cx.displays();
    if let Some(first) = here.or_else(|| cx.primary_display()) {
        list.sort_by_key(|d| d.id() != first.id());
    }
    if !pomo(cx).read(cx).settings.all_monitors {
        list.truncate(1);
    }
    let turn = cx.global::<Windows>().turn;
    let screens: Vec<_> = list.iter().map(|d| (d.id(), d.bounds())).collect();
    cx.spawn(async move |cx| {
        for (i, (id, area)) in screens.into_iter().enumerate() {
            for kind in overlay_kinds(i == 0) {
                match cx.update(|cx| overlay_window(i == 0, id, area, kind, cx)).await {
                    Ok(w) => {
                        cx.update(|cx| adopt_overlay(w, i == 0, turn, cx));
                        break;
                    }
                    Err(e) => eprintln!("tela de pausa: {e:#}"),
                }
            }
        }
    })
    .detach();
}

fn overlay_window(lead: bool, id: DisplayId, area: Bounds<Pixels>, kind: WindowKind, cx: &mut App) -> Task<Result<WindowHandle<Overlay>>> {
    let bounds = if matches!(kind, WindowKind::Normal) { WindowBounds::Fullscreen(area) } else { WindowBounds::Windowed(area) };
    let options = WindowOptions {
        window_bounds: Some(bounds),
        titlebar: None,
        focus: lead,
        kind,
        display_id: Some(id),
        window_background: WindowBackgroundAppearance::Blurred,
        app_id: Some(APP_ID.into()),
        window_decorations: Some(WindowDecorations::Client),
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        window.set_window_title("Pomodengo: pausa");
        window.on_window_should_close(cx, |_, cx| {
            cx.defer(|cx| app::send(Msg::LeaveBreak, cx));
            false
        });
        cx.new(|cx| Overlay::new(lead, window, cx))
    })
}
fn adopt_overlay(w: WindowHandle<Overlay>, lead: bool, turn: u64, cx: &mut App) {
    let late = cx.global::<Windows>().turn != turn;
    let _ = w.update(cx, |_, w, _| {
        if late {
            return w.remove_window();
        }
        native::cover(w);
        if lead {
            w.activate_window();
        }
    });
    if !late {
        cx.global_mut::<Windows>().overlay.push(w.into());
    }
}

/// Do melhor para o mais simples. No Wayland, a camada `Overlay` fica acima de tudo e recebe o teclado
/// sem disputar foco; compositores sem esse protocolo (GNOME) ficam com uma janela em tela cheia.
fn overlay_kinds(lead: bool) -> Vec<WindowKind> {
    #[cfg(target_os = "linux")]
    if crate::system::monitor::on_wayland() {
        use gpui::layer_shell::*;
        let layer = LayerShellOptions {
            namespace: "pomodengo-pausa".into(),
            layer: Layer::Overlay,
            anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
            exclusive_zone: Some(px(-1.)), // cobre também os painéis
            keyboard_interactivity: if lead { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None },
            ..Default::default()
        };
        return vec![WindowKind::LayerShell(layer), WindowKind::Normal];
    }
    let _ = lead;
    if cfg!(target_os = "windows") { vec![WindowKind::PopUp] } else { vec![WindowKind::Normal] }
}

fn close_overlay(cx: &mut App) {
    cx.global_mut::<Windows>().turn += 1;
    for w in std::mem::take(&mut cx.global_mut::<Windows>().overlay) {
        let _ = w.update(cx, |_, w, _| w.remove_window());
    }
}

// ---------- o que o GPUI não oferece ----------

#[cfg(target_os = "linux")]
mod native {
    use crate::system::monitor::{kwin, on_wayland};
    use gpui::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::{connection::Connection, protocol::xproto::*, rust_connection::RustConnection};

    fn xid(w: &Window) -> Option<u32> {
        match HasWindowHandle::window_handle(w).ok()?.as_raw() {
            RawWindowHandle::Xlib(h) => Some(h.window as u32),
            RawWindowHandle::Xcb(h) => Some(h.window.get()),
            _ => None,
        }
    }
    fn atom(c: &RustConnection, n: &str) -> Option<u32> {
        Some(c.intern_atom(false, n.as_bytes()).ok()?.reply().ok()?.atom)
    }
    /// Pede ao gerenciador de janelas do X11 para ligar ou desligar um estado (EWMH).
    fn state(w: &Window, name: &str, on: bool) -> Option<()> {
        let id = xid(w)?;
        let (c, n) = x11rb::connect(None).ok()?;
        let root = c.setup().roots[n].root;
        let ev = ClientMessageEvent::new(32, id, atom(&c, "_NET_WM_STATE")?, [on as u32, atom(&c, name)?, 0, 1, 0]);
        c.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, ev).ok()?.check().ok()
    }

    /// No Wayland um app não pode pedir isso; no Plasma, o KWin faz por nós.
    pub fn on_top(w: &Window, on: bool) {
        if on_wayland() {
            std::thread::spawn(move || kwin(Some(on), ""));
        } else {
            state(w, "_NET_WM_STATE_ABOVE", on);
        }
    }
    pub fn raise(_: &Window, title: &'static str) {
        if on_wayland() {
            std::thread::spawn(move || kwin(None, title));
        }
    }
    /// No X11 o GPUI não pede desfoque. Para o KWin, região vazia = desfocar a janela inteira.
    fn blur_behind(w: &Window) -> Option<()> {
        use x11rb::wrapper::ConnectionExt;
        let id = xid(w)?;
        let (c, _) = x11rb::connect(None).ok()?;
        c.change_property32(PropMode::REPLACE, id, atom(&c, "_KDE_NET_WM_BLUR_BEHIND_REGION")?, AtomEnum::CARDINAL, &[]).ok()?.check().ok()
    }
    pub fn cover(w: &Window) {
        if !on_wayland() {
            state(w, "_NET_WM_STATE_ABOVE", true);
            state(w, "_NET_WM_STATE_SKIP_TASKBAR", true);
            blur_behind(w);
        }
    }
    /// Só o X11 responde. No Wayland o aviso vem do KWin, por `Sense::minimized`.
    pub fn minimized(w: &Window) -> bool {
        let read = || {
            let id = xid(w)?;
            let (c, _) = x11rb::connect(None).ok()?;
            let hidden = atom(&c, "_NET_WM_STATE_HIDDEN")?;
            let p = c.get_property(false, id, atom(&c, "_NET_WM_STATE")?, AtomEnum::ATOM, 0, 32).ok()?.reply().ok()?;
            Some(p.value32()?.any(|a| a == hidden))
        };
        !on_wayland() && read().unwrap_or(false)
    }
}

#[cfg(target_os = "windows")]
mod native {
    use gpui::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    fn hwnd(w: &Window) -> Option<HWND> {
        match HasWindowHandle::window_handle(w).ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
            _ => None,
        }
    }
    pub fn on_top(w: &Window, on: bool) {
        if let Some(h) = hwnd(w) {
            unsafe { SetWindowPos(h, if on { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }
    pub fn raise(w: &Window, _: &str) {
        if let Some(h) = hwnd(w) {
            unsafe {
                if IsIconic(h) != 0 {
                    ShowWindow(h, SW_RESTORE);
                }
                SetForegroundWindow(h);
            }
        }
    }
    pub fn cover(w: &Window) {
        on_top(w, true);
    }
    pub fn minimized(w: &Window) -> bool {
        hwnd(w).is_some_and(|h| unsafe { IsIconic(h) != 0 })
    }
}
