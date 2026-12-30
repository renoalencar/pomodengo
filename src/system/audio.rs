//! Avisos sonoros e tique-taque. Roda em thread própria para nunca atrasar o cronômetro.
//! O dispositivo de áudio só fica aberto enquanto há som para tocar.

use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Focus,
    Break,
    End,
    Tick,
}
impl Sound {
    fn builtin(self) -> &'static [u8] {
        match self {
            Sound::Focus => include_bytes!("../../assets/sounds/foco.wav"),
            Sound::Break => include_bytes!("../../assets/sounds/pausa.wav"),
            Sound::End => include_bytes!("../../assets/sounds/fim.wav"),
            Sound::Tick => include_bytes!("../../assets/sounds/tique.wav"),
        }
    }
}

struct Play {
    sound: Sound,
    file: String,
    volume: f32,
}

#[derive(Clone)]
pub struct Audio(Sender<Play>);

impl Audio {
    pub fn start() -> Self {
        let (tx, rx) = channel::<Play>();
        std::thread::spawn(move || {
            let mut out: Option<(OutputStream, OutputStreamHandle)> = None;
            loop {
                match rx.recv_timeout(Duration::from_secs(12)) {
                    Ok(p) => {
                        if out.is_none() {
                            out = OutputStream::try_default().ok();
                        }
                        if let Some((_, h)) = &out
                            && play(h, &p).is_err()
                        {
                            out = None; // dispositivo sumiu (fone desligado): reabre no próximo som
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => out = None,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Audio(tx)
    }

    /// `file` vazio, ausente ou ilegível cai no som embutido.
    pub fn play(&self, sound: Sound, file: &str, volume: u32) {
        let _ = self.0.send(Play { sound, file: file.into(), volume: volume as f32 / 100.0 });
    }
}

fn play(h: &OutputStreamHandle, p: &Play) -> Result<(), rodio::PlayError> {
    let sink = Sink::try_new(h)?;
    sink.set_volume(p.volume * p.volume); // curva mais próxima do que o ouvido percebe
    // Um aviso não deve virar uma música inteira; um tique não deve encavalar no próximo.
    let limit = if p.sound == Sound::Tick { Duration::from_millis(900) } else { Duration::from_secs(10) };
    match decode(&p.file) {
        Some(s) => sink.append(s.take_duration(limit).convert_samples::<f32>()),
        None => {
            if let Ok(s) = Decoder::new(Cursor::new(p.sound.builtin())) {
                sink.append(s.convert_samples::<f32>());
            }
        }
    }
    sink.detach();
    Ok(())
}

fn decode(path: &str) -> Option<Decoder<BufReader<File>>> {
    if path.is_empty() {
        return None;
    }
    Decoder::new(BufReader::new(File::open(path).ok()?)).ok()
}

/// Usado ao escolher um arquivo: recusa o que não vai tocar.
pub fn is_playable(path: &std::path::Path) -> bool {
    decode(&path.to_string_lossy()).is_some_and(|mut d| d.next().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_sounds_decode() {
        for s in [Sound::Focus, Sound::Break, Sound::End, Sound::Tick] {
            assert!(Decoder::new(Cursor::new(s.builtin())).unwrap().count() > 1000);
        }
    }

    #[test]
    fn accepts_wav_mp3_ogg_and_refuses_the_rest() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/audio");
        for f in ["bipe.wav", "bipe.mp3", "bipe.ogg"] {
            assert!(is_playable(&dir.join(f)), "{f}");
        }
        assert!(!is_playable(&dir.join("texto.mp3")));
        assert!(!is_playable(&dir.join("nao-existe.wav")));
    }
}
