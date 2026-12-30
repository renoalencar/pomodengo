//! Sentidos do app: ociosidade, tela bloqueada, Não Perturbe, tela cheia,
//! apresentação, tema e preferência por menos animação — por sistema operacional.
//!
//! Tudo é leitura local (D-Bus de sessão, Wayland, X11 ou Win32). Quando um recurso
//! não existe no ambiente, ele simplesmente fica "desligado" em vez de quebrar o app.

use crate::core::timer::Env;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Sense {
    pub env: Env,
    /// A janela principal foi minimizada (Wayland: só o KWin sabe dizer).
    pub minimized: bool,
    pub dark: bool,
    pub reduced_motion: bool,
}

#[derive(Clone, Default)]
pub struct Monitor {
    sense: Arc<Mutex<Sense>>,
    idle_secs: Arc<AtomicU64>,
}

impl Monitor {
    pub fn start(idle_secs: u32) -> Self {
        let m = Monitor::default();
        m.idle_secs.store(idle_secs as u64, Ordering::Relaxed);
        os::start(m.clone());
        m
    }
    pub fn read(&self) -> Sense {
        *self.sense.lock().unwrap()
    }
    pub fn set_idle_secs(&self, s: u32) {
        if self.idle_secs.swap(s as u64, Ordering::Relaxed) != s as u64 {
            os::idle_limit_changed(self.clone());
        }
    }
    fn update(&self, f: impl FnOnce(&mut Sense)) {
        f(&mut self.sense.lock().unwrap())
    }
    fn limit(&self) -> u64 {
        self.idle_secs.load(Ordering::Relaxed)
    }
}

const POLL: Duration = Duration::from_secs(2);

pub use os::shutdown;
#[cfg(target_os = "linux")]
pub use os::{bus, clean_command, kwin, kwin_ready, notify, on_wayland};

// ============================================================ Linux
#[cfg(target_os = "linux")]
mod os {
    use super::*;
    use std::collections::HashMap;
    use std::process::Command;
    use wayland_client::{
        Connection as Wl, Dispatch, QueueHandle,
        globals::{GlobalListContents, registry_queue_init},
        protocol::{wl_registry, wl_seat::WlSeat},
    };
    use wayland_protocols::ext::idle_notify::v1::client::{
        ext_idle_notification_v1::{self as notification, ExtIdleNotificationV1},
        ext_idle_notifier_v1::ExtIdleNotifierV1,
    };
    use zbus::{blocking::Connection, zvariant::OwnedValue};

    const SCRIPT: &str = "pomodengo-tela-cheia";
    const OUR_PATH: &str = "/io/github/pomodengo/Monitor";

    pub fn on_wayland() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
    }
    fn desktop_is(name: &str) -> bool {
        std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_uppercase().contains(name)
    }

    /// Processos externos não devem herdar as bibliotecas embutidas no AppImage.
    pub fn clean_command(program: &str) -> Command {
        let mut c = Command::new(program);
        c.env_remove("LD_LIBRARY_PATH");
        c
    }

    /// Barramento de sessão com limite de espera: serviço travado não trava o app.
    pub fn bus() -> zbus::Result<Connection> {
        zbus::blocking::connection::Builder::session()?.method_timeout(Duration::from_secs(2)).build()
    }

    fn call<T: for<'a> zbus::zvariant::DynamicDeserialize<'a>>(
        c: &Connection,
        dest: &str,
        path: &str,
        iface: &str,
        method: &str,
        body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
    ) -> Option<T> {
        let m = c.call_method(Some(dest), path, Some(iface), method, body).ok()?;
        let b = m.body();
        let v = b.deserialize::<T>().ok();
        drop(b);
        v
    }

    pub fn start(m: Monitor) {
        idle_limit_changed(m.clone());
        std::thread::spawn(move || poll(m));
    }

    // ---------- ociosidade ----------

    /// Wayland: o compositor avisa quando o usuário para e quando volta (ext-idle-notify-v1).
    pub fn idle_limit_changed(m: Monitor) {
        if on_wayland() {
            std::thread::spawn(move || {
                let _ = wayland_idle(m);
            });
        }
    }

    struct IdleApp {
        m: Monitor,
        limit: u64,
        stop: bool,
    }
    impl Dispatch<ExtIdleNotificationV1, ()> for IdleApp {
        fn event(s: &mut Self, _: &ExtIdleNotificationV1, ev: notification::Event, _: &(), _: &Wl, _: &QueueHandle<Self>) {
            if s.m.limit() != s.limit {
                s.stop = true; // o limiar mudou: outra thread já assumiu
                return;
            }
            match ev {
                notification::Event::Idled => s.m.update(|x| x.env.idle = true),
                notification::Event::Resumed => s.m.update(|x| x.env.idle = false),
                _ => {}
            }
        }
    }
    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for IdleApp {
        fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Wl, _: &QueueHandle<Self>) {}
    }
    wayland_client::delegate_noop!(IdleApp: ignore WlSeat);
    wayland_client::delegate_noop!(IdleApp: ignore ExtIdleNotifierV1);

    fn wayland_idle(m: Monitor) -> Result<(), Box<dyn std::error::Error>> {
        let conn = Wl::connect_to_env()?;
        let (globals, mut queue) = registry_queue_init::<IdleApp>(&conn)?;
        let qh = queue.handle();
        let seat: WlSeat = globals.bind(&qh, 1..=1, ())?;
        let notifier: ExtIdleNotifierV1 = globals.bind(&qh, 1..=2, ())?;
        let limit = m.limit();
        let ms = (limit * 1000) as u32;
        // A versão 2 mede só teclado e mouse, mesmo com um vídeo segurando a tela acesa.
        use wayland_client::Proxy;
        let _n =
            if notifier.version() >= 2 { notifier.get_input_idle_notification(ms, &seat, &qh, ()) } else { notifier.get_idle_notification(ms, &seat, &qh, ()) };
        m.update(|x| x.env.idle = false);
        let mut app = IdleApp { m, limit, stop: false };
        while !app.stop {
            queue.blocking_dispatch(&mut app)?;
        }
        Ok(())
    }

    // ---------- laço de consulta ----------

    struct Receiver(Monitor);
    #[zbus::interface(name = "io.github.pomodengo.Monitor")]
    impl Receiver {
        /// Chamado pelo script do KWin quando a janela ativa entra ou sai de tela cheia.
        fn fullscreen(&self, on: bool) {
            self.0.update(|x| x.env.fullscreen = on);
        }
        fn minimized(&self, on: bool) {
            self.0.update(|x| x.minimized = on);
        }
    }

    static LINK: std::sync::Mutex<Option<Connection>> = std::sync::Mutex::new(None);
    /// Situação desejada para a janela principal: `None` = não mexer.
    static ABOVE: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

    /// No Wayland, só o próprio KWin sabe qual janela está em tela cheia ou minimizada, e só ele pode
    /// manter outra no topo. Pedimos por um script, recarregado quando o pedido muda e retirado ao sair.
    /// `raise` é o título da janela nossa que deve vir para a frente (vazio = nenhuma).
    pub fn kwin(above: Option<bool>, raise: &str) -> bool {
        if above.is_some() {
            *ABOVE.lock().unwrap() = above;
        }
        let link = LINK.lock().unwrap().clone();
        link.is_some_and(|c| load(&c, *ABOVE.lock().unwrap(), raise).is_some())
    }

    pub fn kwin_ready() -> bool {
        LINK.lock().unwrap().is_some()
    }

    fn kwin_watch(c: &Connection, m: &Monitor) -> Option<()> {
        c.object_server().at(OUR_PATH, Receiver(m.clone())).ok()?;
        load(c, *ABOVE.lock().unwrap(), "")?;
        *LINK.lock().unwrap() = Some(c.clone());
        Some(())
    }

    fn load(c: &Connection, above: Option<bool>, raise: &str) -> Option<()> {
        let me = c.unique_name()?.to_string();
        let above = above.map_or("null".into(), |a| a.to_string());
        let js = format!(
            r#"// Pomodengo: avisa ao app sobre tela cheia e minimização, e cuida da janela principal dele.
var last = null, watched = [], ABOVE = {above}, RAISE = "{raise}";
function list() {{ return workspace.windowList ? workspace.windowList() : workspace.clientList(); }}
function active() {{ return workspace.activeWindow !== undefined ? workspace.activeWindow : workspace.activeClient; }}
function ours(w) {{ return !!w && String(w.resourceClass).toLowerCase().indexOf("pomodengo") >= 0; }}
function main(w) {{ return ours(w) && w.normalWindow && String(w.caption) === "Pomodengo"; }}
function call(what, on) {{ callDBus("{me}", "{OUR_PATH}", "io.github.pomodengo.Monitor", what, on); }}
function front(w) {{ if (workspace.activeWindow !== undefined) workspace.activeWindow = w; else workspace.activeClient = w; }}
function tell() {{ var w = active(), on = !!w && w.fullScreen === true && !ours(w); if (on !== last) {{ last = on; call("Fullscreen", on); }} }}
function panel(w) {{ return ours(w) && String(w.caption) === "Pomodengo: ajustes"; }}
function adopt(w) {{
    if (ABOVE !== null && (main(w) || panel(w))) w.keepAbove = ABOVE; // o painel acompanha, para não ficar atrás da principal
    if (!main(w)) return;
    if (w.minimizedChanged) w.minimizedChanged.connect(function () {{ call("Minimized", w.minimized === true); }});
    else if (w.clientMinimized) {{ w.clientMinimized.connect(function () {{ call("Minimized", true); }}); w.clientUnminimized.connect(function () {{ call("Minimized", false); }}); }}
}}
function watch(w) {{ if (w && w.fullScreenChanged && watched.indexOf(w) < 0) {{ watched.push(w); w.fullScreenChanged.connect(tell); }} tell(); }}
(workspace.windowActivated || workspace.clientActivated).connect(watch);
(workspace.windowRemoved || workspace.clientRemoved).connect(function (w) {{ var i = watched.indexOf(w); if (i >= 0) watched.splice(i, 1); tell(); }});
(workspace.windowAdded || workspace.clientAdded).connect(function (w) {{ adopt(w); if (main(w) || panel(w)) front(w); }});
list().forEach(function (w) {{ adopt(w); if (RAISE && ours(w) && String(w.caption) === RAISE) front(w); }});
watch(active());
"#
        );
        let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let file = dir.join("pomodengo-kwin.js");
        std::fs::write(&file, js).ok()?;
        let path = file.to_str()?;
        let k = Some("org.kde.kwin.Scripting");
        let _ = c.call_method(Some("org.kde.KWin"), "/Scripting", k, "unloadScript", &(SCRIPT,));
        c.call_method(Some("org.kde.KWin"), "/Scripting", k, "loadScript", &(path, SCRIPT)).ok()?;
        c.call_method(Some("org.kde.KWin"), "/Scripting", k, "start", &()).ok()?;
        Some(())
    }

    pub fn shutdown() {
        if let Ok(c) = bus() {
            let _ = c.call_method(Some("org.kde.KWin"), "/Scripting", Some("org.kde.kwin.Scripting"), "unloadScript", &(SCRIPT,));
        }
    }

    fn poll(m: Monitor) {
        let mut session = bus().ok();
        let x = X11::open();
        let kwin = session.as_ref().and_then(|c| kwin_watch(c, &m)).is_some();
        let mut n = 0u32;
        loop {
            if session.is_none() && n % 15 == 14 {
                session = bus().ok();
            }
            if let Some(c) = &session {
                let locked = ["/org/freedesktop/ScreenSaver", "/ScreenSaver"]
                    .iter()
                    .find_map(|p| call::<bool>(c, "org.freedesktop.ScreenSaver", p, "org.freedesktop.ScreenSaver", "GetActive", &()))
                    .or_else(|| call(c, "org.gnome.ScreenSaver", "/org/gnome/ScreenSaver", "org.gnome.ScreenSaver", "GetActive", &()))
                    .unwrap_or(false);
                let dnd = property(c, "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Inhibited")
                    .and_then(|v| bool::try_from(v).ok())
                    .unwrap_or_else(|| desktop_is("GNOME") && gnome_dnd());
                // Política 4 = "não mude a tela": vídeo, chamada ou apresentação em andamento.
                let path = "/org/kde/Solid/PowerManagement/PolicyAgent";
                let agent = "org.kde.Solid.PowerManagement.PolicyAgent";
                let presenting = call(c, agent, path, agent, "HasInhibition", &(4u32,)).unwrap_or(false);
                m.update(|x| {
                    x.env.locked = locked;
                    x.env.dnd = dnd;
                    x.env.presenting = presenting;
                });
                if n.is_multiple_of(3) {
                    let dark = color_scheme(c);
                    let calm = reduced_motion(c);
                    m.update(|x| {
                        x.dark = dark;
                        x.reduced_motion = calm;
                    });
                }
            }
            if !on_wayland() {
                if let Some(ms) = x.as_ref().and_then(X11::idle_ms) {
                    let idle = ms >= m.limit() * 1000;
                    m.update(|x| x.env.idle = idle);
                }
            } else if desktop_is("GNOME") {
                // Reserva para o Mutter sem ext-idle-notify.
                let p = "/org/gnome/Mutter/IdleMonitor/Core";
                if let Some(ms) = call::<u64>(
                    &session.clone().unwrap_or_else(|| bus().expect("sessão")),
                    "org.gnome.Mutter.IdleMonitor",
                    p,
                    "org.gnome.Mutter.IdleMonitor",
                    "GetIdletime",
                    &(),
                ) {
                    let idle = ms >= m.limit() * 1000;
                    m.update(|x| x.env.idle = idle);
                }
            }
            if !kwin {
                let on = x.as_ref().and_then(X11::fullscreen).unwrap_or(false);
                m.update(|x| x.env.fullscreen = on);
            }
            n = n.wrapping_add(1);
            std::thread::sleep(POLL);
        }
    }

    fn property(c: &Connection, dest: &str, path: &str, iface: &str, name: &str) -> Option<OwnedValue> {
        call(c, dest, path, "org.freedesktop.DBus.Properties", "Get", &(iface, name))
    }

    fn gnome_dnd() -> bool {
        clean_command("gsettings")
            .args(["get", "org.gnome.desktop.notifications", "show-banners"])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "false")
    }

    // ---------- aparência ----------

    fn portal(c: &Connection, group: &str, key: &str) -> Option<u32> {
        let v: OwnedValue =
            call(c, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings", "Read", &(group, key))?;
        // O portal devolve um valor dentro de outro valor.
        let inner = v.downcast_ref::<zbus::zvariant::Value>().ok().and_then(|v| v.downcast_ref::<u32>().ok());
        inner.or_else(|| v.downcast_ref::<u32>().ok())
    }

    fn color_scheme(c: &Connection) -> bool {
        match portal(c, "org.freedesktop.appearance", "color-scheme") {
            Some(1) => true,
            Some(2) => false,
            _ => kde_window_is_dark().unwrap_or(false),
        }
    }

    fn kdeglobals() -> Option<String> {
        std::fs::read_to_string(dirs::config_dir()?.join("kdeglobals")).ok()
    }
    /// Lê `chave` dentro de `[grupo]` de um arquivo no formato do KConfig.
    pub(super) fn ini(text: &str, group: &str, key: &str) -> Option<String> {
        let head = format!("[{group}]");
        text.lines()
            .skip_while(|l| l.trim() != head)
            .skip(1)
            .take_while(|l| !l.starts_with('['))
            .find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string()))
    }
    fn kde_window_is_dark() -> Option<bool> {
        let rgb = ini(&kdeglobals()?, "Colors:Window", "BackgroundNormal")?;
        let v: Vec<u32> = rgb.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        (v.len() == 3).then(|| v[0] * 299 + v[1] * 587 + v[2] * 114 < 128_000)
    }
    fn reduced_motion(c: &Connection) -> bool {
        // Plasma: Configurações > Velocidade da animação = "Instantânea" grava fator 0.
        let kde = kdeglobals().and_then(|t| ini(&t, "KDE", "AnimationDurationFactor")).and_then(|v| v.parse::<f64>().ok());
        kde == Some(0.0) || portal(c, "org.freedesktop.appearance", "reduced-motion") == Some(1)
    }

    pub fn notify(title: &str, body: &str) {
        let (title, body) = (title.to_string(), body.to_string());
        std::thread::spawn(move || {
            let Ok(c) = bus() else { return };
            let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::from([("desktop-entry", "pomodengo".into()), ("urgency", 0u8.into())]);
            let args = ("Pomodengo", 0u32, "pomodengo", title.as_str(), body.as_str(), Vec::<&str>::new(), hints, 8000i32);
            let _ =
                c.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "Notify", &args);
        });
    }

    // ---------- X11 ----------

    struct X11 {
        c: x11rb::rust_connection::RustConnection,
        root: u32,
        active: u32,
        state: u32,
        full: u32,
        class: u32,
    }
    impl X11 {
        fn open() -> Option<Self> {
            use x11rb::connection::Connection;
            use x11rb::protocol::xproto::ConnectionExt;
            let (c, n) = x11rb::connect(None).ok()?;
            let root = c.setup().roots[n].root;
            let atom = |s: &str| Some(c.intern_atom(false, s.as_bytes()).ok()?.reply().ok()?.atom);
            let (active, state, full) = (atom("_NET_ACTIVE_WINDOW")?, atom("_NET_WM_STATE")?, atom("_NET_WM_STATE_FULLSCREEN")?);
            Some(X11 { root, active, state, full, class: 67, c })
        }
        fn idle_ms(&self) -> Option<u64> {
            use x11rb::protocol::screensaver::ConnectionExt;
            Some(self.c.screensaver_query_info(self.root).ok()?.reply().ok()?.ms_since_user_input as u64)
        }
        fn fullscreen(&self) -> Option<bool> {
            use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
            let w = self.c.get_property(false, self.root, self.active, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?.value32()?.next()?;
            if w == 0 {
                return Some(false);
            }
            let class = self.c.get_property(false, w, self.class, AtomEnum::STRING, 0, 64).ok()?.reply().ok()?.value;
            if String::from_utf8_lossy(&class).to_lowercase().contains("pomodengo") {
                return Some(false); // a nossa própria tela de pausa não conta
            }
            let st = self.c.get_property(false, w, self.state, AtomEnum::ATOM, 0, 32).ok()?.reply().ok()?;
            let on = st.value32()?.any(|a| a == self.full);
            Some(on)
        }
    }
}

// ============================================================ Windows
#[cfg(target_os = "windows")]
mod os {
    use super::*;
    use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, DESKTOP_READOBJECTS, OpenInputDesktop};
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};

    pub fn start(m: Monitor) {
        std::thread::spawn(move || {
            loop {
                let limit = m.limit() * 1000;
                let s = unsafe { sense(limit) };
                m.update(|x| {
                    x.env = s.0;
                    x.reduced_motion = s.1;
                });
                std::thread::sleep(POLL);
            }
        });
    }
    pub fn idle_limit_changed(_: Monitor) {}
    pub fn shutdown() {}

    unsafe fn sense(limit: u64) -> (Env, bool) {
        unsafe {
            let mut last = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            let idle = GetLastInputInfo(&mut last) != 0 && GetTickCount().wrapping_sub(last.dwTime) as u64 >= limit;
            // Com a tela bloqueada, a área de trabalho que recebe entrada é a do Winlogon e não pode ser aberta.
            let desk = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
            let locked = desk.is_null();
            if !locked {
                CloseDesktop(desk);
            }
            let mut q: QUERY_USER_NOTIFICATION_STATE = 0;
            let ok = SHQueryUserNotificationState(&mut q) == 0;
            let is = |v| ok && q == v;
            let mut anim: i32 = 1;
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut anim as *mut _ as *mut _, 0);
            let env = Env {
                idle,
                locked: locked || is(QUNS_NOT_PRESENT),
                dnd: is(QUNS_QUIET_TIME),
                fullscreen: is(QUNS_BUSY) || is(QUNS_RUNNING_D3D_FULL_SCREEN) || is(QUNS_APP),
                presenting: is(QUNS_PRESENTATION_MODE),
            };
            (env, anim == 0)
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn reads_kde_config_groups() {
        let t = "[General]\nAnimationDurationFactor=9\n[KDE]\nSingleClick=false\nAnimationDurationFactor=0\n[Z]\nk=1";
        assert_eq!(super::os::ini(t, "KDE", "AnimationDurationFactor").as_deref(), Some("0"));
        assert_eq!(super::os::ini(t, "KDE", "k"), None);
    }
}
