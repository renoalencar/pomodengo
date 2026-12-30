//! Atalhos globais: funcionam com a janela escondida e com outro app em foco.
//!
//! * KDE Plasma (X11 ou Wayland): KGlobalAccel, o serviço de atalhos do próprio KDE.
//! * Windows e outras sessões X11: `global-hotkey`.
//! * Outros ambientes Wayland: não há API comum. O usuário cria o atalho nas
//!   configurações do sistema apontando para `pomodengo --alternar` etc. (ver README).

use crate::app::{Msg, Sender};
use crate::core::settings::Settings;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use std::sync::{Arc, Mutex};

pub const ACTIONS: [(&str, &str); 4] =
    [("toggle", "Iniciar ou pausar"), ("skip", "Pular a rodada"), ("window", "Mostrar ou esconder a janela"), ("suspend", "Pausar o app por 1 hora")];

pub fn message(action: &str) -> Option<Msg> {
    Some(match action {
        "toggle" => Msg::Toggle,
        "skip" => Msg::SkipRound,
        "window" => Msg::ShowHide,
        "suspend" => Msg::SuspendHour,
        _ => return None,
    })
}

fn keys(s: &Settings) -> [&str; 4] {
    [&s.key_toggle, &s.key_skip, &s.key_window, &s.key_suspend]
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Backend {
    #[default]
    None,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Kde,
    Native,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub backend: Backend,
    pub failed: Vec<&'static str>,
}

pub struct Shortcuts {
    native: Option<GlobalHotKeyManager>,
    mine: Vec<HotKey>,
    ids: Arc<Mutex<Vec<(u32, &'static str)>>>,
    #[cfg(target_os = "linux")]
    kde: Option<kde::Kde>,
    pub report: Report,
}

impl Shortcuts {
    pub fn new(tx: Sender) -> Self {
        #[cfg(target_os = "linux")]
        let kde = kde::Kde::connect(tx.clone());
        #[cfg(target_os = "linux")]
        let want = kde.is_none() && !super::monitor::on_wayland() && std::env::var_os("DISPLAY").is_some();
        #[cfg(not(target_os = "linux"))]
        let want = true;
        let native = want.then(GlobalHotKeyManager::new).and_then(Result::ok);
        let ids: Arc<Mutex<Vec<(u32, &'static str)>>> = Default::default();
        if native.is_some() {
            let ids = ids.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state == HotKeyState::Pressed
                    && let Some((_, a)) = ids.lock().unwrap().iter().find(|(id, _)| *id == e.id)
                    && let Some(m) = message(a)
                {
                    let _ = tx.unbounded_send(m);
                }
            }));
        }
        Shortcuts {
            native,
            mine: vec![],
            ids,
            #[cfg(target_os = "linux")]
            kde,
            report: Report::default(),
        }
    }

    pub fn apply(&mut self, s: &Settings) {
        let mut r = Report::default();
        #[cfg(target_os = "linux")]
        if let Some(k) = &self.kde {
            r.backend = Backend::Kde;
            for ((id, label), key) in ACTIONS.iter().zip(keys(s)) {
                if !k.set(id, label, key) {
                    r.failed.push(id);
                }
            }
        }
        if let Some(g) = &self.native {
            r.backend = Backend::Native;
            for k in self.mine.drain(..) {
                let _ = g.unregister(k);
            }
            let mut ids = self.ids.lock().unwrap();
            ids.clear();
            for ((id, _), key) in ACTIONS.iter().zip(keys(s)) {
                if key.is_empty() {
                    continue;
                }
                match key.parse::<HotKey>().ok().filter(|k| g.register(*k).is_ok()) {
                    Some(k) => {
                        ids.push((k.id(), id));
                        self.mine.push(k);
                    }
                    None => r.failed.push(id),
                }
            }
        }
        self.report = r;
    }

    pub fn release(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(k) = &self.kde {
            k.release();
        }
        if let Some(g) = &self.native {
            for k in self.mine.drain(..) {
                let _ = g.unregister(k);
            }
        }
    }
}

/// O KDE guarda os atalhos por nome de app. Sem isto, os do Focinhora continuariam ocupando as teclas.
#[cfg(target_os = "linux")]
pub fn forget_old_name() {
    if let Ok(c) = crate::system::monitor::bus() {
        for (id, _) in ACTIONS {
            let _ = c.call_method(Some("org.kde.kglobalaccel"), "/kglobalaccel", Some("org.kde.KGlobalAccel"), "unregister", &("focinhora", id));
        }
    }
}

#[cfg(target_os = "linux")]
mod kde {
    use super::*;
    use zbus::blocking::{Connection, MessageIterator};

    const DEST: &str = "org.kde.kglobalaccel";
    const COMPONENT: &str = "pomodengo";

    pub struct Kde(Connection);

    impl Kde {
        pub fn connect(tx: Sender) -> Option<Self> {
            let c = crate::system::monitor::bus().ok()?;
            c.call_method(Some(DEST), "/kglobalaccel", Some("org.freedesktop.DBus.Peer"), "Ping", &()).ok()?;
            let rule = zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .interface("org.kde.kglobalaccel.Component")
                .ok()?
                .member("globalShortcutPressed")
                .ok()?
                .build();
            let it = MessageIterator::for_match_rule(rule, &c, Some(16)).ok()?;
            std::thread::spawn(move || {
                for m in it.flatten() {
                    if let Ok((comp, action, _)) = m.body().deserialize::<(String, String, i64)>()
                        && comp == COMPONENT
                        && let Some(msg) = message(&action)
                    {
                        let _ = tx.unbounded_send(msg);
                    }
                }
            });
            Some(Kde(c))
        }

        fn id<'a>(action: &'a str, label: &'a str) -> [&'a str; 4] {
            [COMPONENT, action, "Pomodengo", label]
        }

        pub fn set(&self, action: &str, label: &str, key: &str) -> bool {
            let id = Self::id(action, label).to_vec();
            let call = |method: &str, keys: Vec<i32>, flags: u32| {
                self.0.call_method(Some(DEST), "/kglobalaccel", Some("org.kde.KGlobalAccel"), method, &(&id, keys, flags))
            };
            let _ = self.0.call_method(Some(DEST), "/kglobalaccel", Some("org.kde.KGlobalAccel"), "doRegister", &(&id,));
            let want: Vec<i32> = if key.is_empty() {
                vec![]
            } else {
                match qt_key(key) {
                    Some(k) => vec![k],
                    None => return false,
                }
            };
            // 2 = ação presente; 4 = usar esta tecla em vez da que o KDE tinha guardado.
            match call("setShortcut", want.clone(), 2 | 4) {
                Ok(m) => m.body().deserialize::<Vec<i32>>().is_ok_and(|got| got.iter().copied().filter(|k| *k != 0).eq(want)),
                Err(_) => false,
            }
        }

        pub fn release(&self) {
            for (id, label) in ACTIONS {
                let _ = self.0.call_method(Some(DEST), "/kglobalaccel", Some("org.kde.KGlobalAccel"), "setInactive", &(Self::id(id, label).to_vec(),));
            }
        }
    }

    /// "Ctrl+Alt+P" → código de tecla do Qt.
    pub fn qt_key(s: &str) -> Option<i32> {
        let mut code: u32 = 0;
        let mut key = None;
        for part in s.split('+') {
            match part {
                "Shift" => code |= 0x0200_0000,
                "Ctrl" => code |= 0x0400_0000,
                "Alt" => code |= 0x0800_0000,
                "Super" => code |= 0x1000_0000,
                k => key = Some(k),
            }
        }
        let k = key?;
        let named = |n: u32| 0x0100_0000 + n;
        code |= match k {
            "Space" => 0x20,
            "Tab" => named(0x01),
            "Enter" => named(0x04),
            "Insert" => named(0x06),
            "Delete" => named(0x07),
            "Home" => named(0x10),
            "End" => named(0x11),
            "Left" => named(0x12),
            "Up" => named(0x13),
            "Right" => named(0x14),
            "Down" => named(0x15),
            "PageUp" => named(0x16),
            "PageDown" => named(0x17),
            _ if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => k.as_bytes()[0].to_ascii_uppercase() as u32,
            _ => match k.strip_prefix('F')?.parse::<u32>().ok()? {
                n @ 1..=24 => named(0x30 + n - 1),
                _ => return None,
            },
        };
        Some(code as i32)
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn converts_to_qt_codes() {
            use super::qt_key;
            assert_eq!(qt_key("Ctrl+Alt+P"), Some(0x0C00_0050));
            assert_eq!(qt_key("Super+F5"), Some(0x1100_0034));
            assert_eq!(qt_key("Ctrl+Alt"), None);
            assert_eq!(qt_key("Ctrl+F99"), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_the_settings_accept_is_understood() {
        for k in ["Ctrl+Alt+P", "Super+F5", "Ctrl+Shift+PageDown", "Alt+Left", "Ctrl+Space", "Ctrl+Alt+7", "F12", "Ctrl+Home"] {
            assert!(k.parse::<HotKey>().is_ok(), "{k}");
            #[cfg(target_os = "linux")]
            assert!(kde::qt_key(k).is_some(), "{k}");
        }
    }
}
