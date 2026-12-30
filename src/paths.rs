//! Onde ficam os dados do usuário.

use crate::core::storage::Store;
use crate::settings::PETS;
use std::path::{Path, PathBuf};

/// `~/.local/share/pomodengo` no Linux, `%APPDATA%\pomodengo` no Windows.
pub fn data_dir() -> PathBuf {
    std::env::var_os("POMODENGO_DADOS").map(PathBuf::from).unwrap_or_else(|| dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("pomodengo"))
}

/// Até a versão 1.0 o app se chamava Focinhora. Na primeira execução com o nome novo, copia
/// ajustes, histórico, sons e mascotes. A pasta antiga fica intacta.
pub fn bring_old_data(new: &Path) -> bool {
    let old = new.with_file_name("focinhora");
    if new.join("pomodengo.db").exists() || !old.join("focinhora.db").exists() {
        return false;
    }
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().replace("focinhora.db", "pomodengo.db");
            if e.file_type()?.is_dir() {
                copy(&e.path(), &to.join(name))?;
            } else {
                std::fs::copy(e.path(), to.join(name))?;
            }
        }
        Ok(())
    }
    copy(&old, new).map_err(|e| eprintln!("não consegui trazer os dados do Focinhora: {e}")).is_ok()
}

pub fn fix_sound_paths(store: &Store, dir: &Path) {
    let mut s = store.settings();
    let (old, new) = (dir.with_file_name("focinhora"), dir.to_string_lossy());
    for p in [&mut s.sound_focus, &mut s.sound_break, &mut s.sound_end, &mut s.sound_tick] {
        *p = p.replace(&*old.to_string_lossy(), &new);
    }
    let _ = store.save_settings(&s);
}

/// Abre a pasta de dados no gerenciador de arquivos, já com uma pasta para cada pet.
pub fn open_data_dir() {
    let d = data_dir();
    for w in PETS {
        let _ = std::fs::create_dir_all(d.join("mascotes").join(w));
    }
    #[cfg(target_os = "linux")]
    let _ = crate::system::monitor::clean_command("xdg-open").arg(&d).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(&d).spawn();
}

/// Copia o som escolhido para a pasta do app, para não depender do arquivo original.
pub fn adopt_sound(from: &Path, slot: &str) -> Result<String, String> {
    if !crate::system::audio::is_playable(from) {
        return Err("Não consegui tocar esse arquivo. Tente um .wav, .mp3 ou .ogg.".into());
    }
    let ext = from.extension().and_then(|e| e.to_str()).unwrap_or("wav").to_lowercase();
    let dir = data_dir().join("sons");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let to = dir.join(format!("{slot}.{ext}"));
    if to != from {
        std::fs::copy(from, &to).map_err(|e| e.to_string())?;
    }
    Ok(to.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_from_the_old_name_is_copied_once() {
        let t = tempfile::tempdir().unwrap();
        let (old, new) = (t.path().join("focinhora"), t.path().join("pomodengo"));
        assert!(!bring_old_data(&new), "nada para trazer");
        std::fs::create_dir_all(old.join("mascotes/kim")).unwrap();
        std::fs::write(old.join("mascotes/kim/sit.png"), "x").unwrap();
        let a = Store::open(&old.join("focinhora.db")).unwrap();
        a.add_time(9000, 9000).unwrap();
        std::mem::forget(a); // o WAL ainda não foi incorporado ao arquivo principal
        assert!(bring_old_data(&new));
        let b = Store::open(&new.join("pomodengo.db")).unwrap();
        assert_eq!(b.today().focus_s, 9);
        assert!(new.join("mascotes/kim/sit.png").exists() && old.join("focinhora.db").exists());
        assert!(!bring_old_data(&new), "só uma vez");
    }
}
