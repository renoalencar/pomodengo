//! Preferências do usuário. Campos ausentes ou fora da faixa voltam para valores válidos.

use super::timer::Config;
use serde::{Deserialize, Serialize};

pub const PETS: [&str; 7] = ["tina", "kim", "duque", "pretinho", "belinha", "bob", "juju"];
/// Mais que isso polui a janela e a pausa.
pub const MAX_PETS: usize = 3;
/// Frases que vêm com o app. O usuário pode editar e tirar qualquer uma.
pub const PHRASES: [&str; 14] = [
    "Levante-se.",
    "Alongue a lombar: em pé, mãos na cintura, incline o tronco para trás bem devagar.",
    "Alongue o ciático: sentado, apoie o tornozelo no joelho oposto e incline o tronco para a frente.",
    "Ande um pouco e aproveite para beber água.",
    "Solte os ombros e destrave a mandíbula.",
    "Vá até a janela e olhe para longe.",
    "Respire fundo: 4 segundos puxando o ar, 6 soltando.",
    "Abra e feche as mãos dez vezes e gire os punhos.",
    "Incline a cabeça para cada lado, sem forçar.",
    "Suba e desça na ponta dos pés dez vezes.",
    "Lave o rosto e volte com calma.",
    "Estique os braços para o alto e cresça o máximo que puder.",
    "Arrume a postura da cadeira antes de voltar.",
    "Faça um carinho em quem estiver por perto.",
];

/// O que acontece quando a janela principal é fechada.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OnClose {
    /// O app continua contando, só com o ícone na bandeja do sistema.
    #[default]
    Tray,
    /// O app é encerrado, depois de gravar o tempo pendente.
    Quit,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Quem faz companhia: de 1 a `MAX_PETS`, na ordem de `PETS`.
    pub pets: Vec<String>,
    /// Até a versão 1.1 só havia "kim", "tina" e "both"; lido para converter e nunca mais gravado.
    #[serde(skip_serializing)]
    pub company: String,
    pub focus_min: u32,
    pub short_min: u32,
    pub long_min: u32,
    pub rounds: u32,
    pub auto_breaks: bool,
    pub auto_focus: bool,

    pub eye_on: bool,
    pub eye_name: String,
    pub eye_every: u32,
    pub eye_secs: u32,
    pub stretch_on: bool,
    pub stretch_name: String,
    pub stretch_every: u32,
    pub stretch_min: u32,
    pub ergo_only_focus: bool,

    /// Todas as frases das pausas, as do app e as do usuário. Vazio = nenhuma frase.
    pub phrases: Vec<String>,
    /// Só existe em ajustes da 1.2, em que `phrases` guardava apenas as do usuário; lido para converter.
    #[serde(skip_serializing)]
    pub phrases_mix: Option<bool>,
    pub phrase_secs: u32,

    pub idle_secs: u32,
    pub notify_held: bool,
    pub all_monitors: bool,
    pub on_close: OnClose,
    /// Nome usado até a versão 1.3; lido para converter e nunca mais gravado.
    #[serde(skip_serializing)]
    pub close_to_tray: Option<bool>,
    pub minimize_to_tray: bool,
    pub always_on_top: bool,

    pub theme: String,  // system | light | dark
    pub motion: String, // system | full | reduced
    pub veil: u32,      // opacidade do véu da pausa, em %

    pub alert_on: bool,
    pub alert_volume: u32,
    pub sound_focus: String, // vazio = som embutido; senão, caminho do arquivo
    pub sound_break: String,
    pub sound_end: String,
    pub tick_focus: bool,
    pub tick_break: bool,
    pub tick_volume: u32,
    pub sound_tick: String,

    pub key_toggle: String,
    pub key_skip: String,
    pub key_window: String,
    pub key_suspend: String,
}

impl Default for Settings {
    fn default() -> Self {
        let s = String::from;
        Settings {
            pets: vec![],
            company: s(""),
            focus_min: 25,
            short_min: 5,
            long_min: 15,
            rounds: 4,
            auto_breaks: true,
            auto_focus: true,
            eye_on: true,
            eye_name: s("Descanso dos olhos"),
            eye_every: 20,
            eye_secs: 20,
            stretch_on: true,
            stretch_name: s("Alongamento"),
            stretch_every: 50,
            stretch_min: 5,
            ergo_only_focus: false,
            phrases: PHRASES.map(s).to_vec(),
            phrases_mix: None,
            phrase_secs: 20,
            idle_secs: 120,
            notify_held: false,
            all_monitors: true,
            on_close: OnClose::Tray,
            close_to_tray: None,
            minimize_to_tray: true,
            always_on_top: false,
            theme: s("system"),
            motion: s("system"),
            veil: 62,
            alert_on: true,
            alert_volume: 70,
            sound_focus: s(""),
            sound_break: s(""),
            sound_end: s(""),
            tick_focus: false,
            tick_break: false,
            tick_volume: 30,
            sound_tick: s(""),
            key_toggle: s("Ctrl+Alt+P"),
            key_skip: s("Ctrl+Alt+N"),
            key_window: s("Ctrl+Alt+K"),
            key_suspend: s("Ctrl+Alt+H"),
        }
    }
}

impl Settings {
    pub fn clean(mut self) -> Self {
        let d = Settings::default();
        let pick = |v: &mut String, ok: &[&str], def: &str| {
            if !ok.contains(&v.as_str()) {
                *v = def.into()
            }
        };
        let mut pets: Vec<String> = PETS.iter().filter(|p| self.pets.iter().any(|x| x == *p)).take(MAX_PETS).map(|p| p.to_string()).collect();
        if pets.is_empty() {
            pets = match self.company.as_str() {
                one @ ("kim" | "tina") => vec![one.into()],
                _ => vec!["tina".into(), "kim".into()],
            };
        }
        self.pets = pets;
        self.company.clear();
        if let Some(mix) = self.phrases_mix.take()
            && (mix || self.phrases.is_empty())
        {
            self.phrases.extend(d.phrases.iter().cloned());
        }
        if let Some(tray) = self.close_to_tray.take() {
            self.on_close = if tray { OnClose::Tray } else { OnClose::Quit };
        }
        let mut seen = std::collections::HashSet::new();
        self.phrases = std::mem::take(&mut self.phrases)
            .into_iter()
            .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(140).collect::<String>())
            .filter(|p| !p.is_empty() && seen.insert(p.to_lowercase()))
            .take(100)
            .collect();
        self.phrase_secs = self.phrase_secs.clamp(5, 300);
        pick(&mut self.theme, &["system", "light", "dark"], "system");
        pick(&mut self.motion, &["system", "full", "reduced"], "system");
        self.focus_min = self.focus_min.clamp(1, 240);
        self.short_min = self.short_min.clamp(1, 60);
        self.long_min = self.long_min.clamp(1, 120);
        self.rounds = self.rounds.clamp(1, 12);
        self.eye_every = self.eye_every.clamp(1, 240);
        self.eye_secs = self.eye_secs.clamp(5, 300);
        self.stretch_every = self.stretch_every.clamp(1, 240);
        self.stretch_min = self.stretch_min.clamp(1, 30);
        self.idle_secs = self.idle_secs.clamp(15, 3600);
        self.veil = self.veil.clamp(20, 100);
        self.alert_volume = self.alert_volume.min(100);
        self.tick_volume = self.tick_volume.min(100);
        for (n, def) in [(&mut self.eye_name, d.eye_name), (&mut self.stretch_name, d.stretch_name)] {
            let t: String = n.trim().chars().take(40).collect();
            *n = if t.is_empty() { def } else { t };
        }
        self
    }

    pub fn timer(&self) -> Config {
        let m = |v: u32| v as i64 * 60_000;
        Config {
            focus_ms: m(self.focus_min),
            short_ms: m(self.short_min),
            long_ms: m(self.long_min),
            rounds: self.rounds,
            auto_breaks: self.auto_breaks,
            auto_focus: self.auto_focus,
            eye_on: self.eye_on,
            eye_every_ms: m(self.eye_every),
            eye_ms: self.eye_secs as i64 * 1000,
            stretch_on: self.stretch_on,
            stretch_every_ms: m(self.stretch_every),
            stretch_ms: m(self.stretch_min),
            ergo_only_focus: self.ergo_only_focus,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_and_fills_missing_fields() {
        let s: Settings = serde_json::from_str(r#"{"eye_every":0,"stretch_every":999,"eye_name":"  ","company":"gato"}"#).unwrap();
        let s = s.clean();
        assert_eq!((s.eye_every, s.stretch_every, s.focus_min), (1, 240, 25));
        assert_eq!(s.eye_name, "Descanso dos olhos");
        assert_eq!(s.pets, ["tina", "kim"]);
    }

    #[test]
    fn converts_the_old_company_and_keeps_only_known_pets() {
        let pets = |j: &str| serde_json::from_str::<Settings>(j).unwrap().clean().pets;
        assert_eq!(pets(r#"{"company":"kim"}"#), ["kim"]);
        assert_eq!(pets(r#"{"company":"both"}"#), ["tina", "kim"]);
        assert_eq!(pets(r#"{"company":"kim","pets":["juju","rex","duque","juju"]}"#), ["duque", "juju"]);
        let again = serde_json::to_string(&Settings { pets: vec!["bob".into()], ..Default::default() }.clean()).unwrap();
        assert_eq!(pets(r#"{"pets":["juju","bob","tina","kim","duque"]}"#), ["tina", "kim", "duque"]);
        assert!(!again.contains("company"));
        assert_eq!(pets(&again), ["bob"]);
    }

    #[test]
    fn the_old_close_switch_becomes_a_choice() {
        let read = |j: &str| serde_json::from_str::<Settings>(j).unwrap().clean();
        assert_eq!(read("{}").on_close, OnClose::Tray);
        assert_eq!(read(r#"{"close_to_tray":false}"#).on_close, OnClose::Quit);
        let s = serde_json::to_string(&read(r#"{"close_to_tray":false}"#)).unwrap();
        assert!(!s.contains("close_to_tray") && read(&s).on_close == OnClose::Quit);
        assert_eq!(read(r#"{"on_close":"tray"}"#).on_close, OnClose::Tray);
    }

    #[test]
    fn phrases_from_older_versions_are_converted_once() {
        let read = |j: &str| serde_json::from_str::<Settings>(j).unwrap().clean();
        assert_eq!(read("{}").phrases, PHRASES);
        assert_eq!(read(r#"{"phrases":[],"phrases_mix":false}"#).phrases, PHRASES);
        assert_eq!(read(r#"{"phrases":["Oi"],"phrases_mix":false}"#).phrases, ["Oi"]);
        assert_eq!(read(r#"{"phrases":["Oi"],"phrases_mix":true}"#).phrases.len(), 15);
        // na versão atual, esvaziar a lista vale: nada volta sozinho
        let none = serde_json::to_string(&read(r#"{"phrases":[]}"#)).unwrap();
        assert!(!none.contains("phrases_mix") && read(&none).phrases.is_empty());
    }

    #[test]
    fn phrases_are_trimmed_unique_and_limited() {
        let long = "a".repeat(500);
        let s = Settings { phrases: vec!["  Beba   água ".into(), "beba água".into(), " ".into(), long], ..Default::default() }.clean();
        assert_eq!(s.phrases[0], "Beba água");
        assert_eq!((s.phrases.len(), s.phrases[1].len()), (2, 140));
    }
}
