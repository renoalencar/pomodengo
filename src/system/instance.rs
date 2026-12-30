//! Uma cópia do app por vez. A segunda execução repassa o comando à primeira e sai.
//!
//! O canal é um soquete local (Linux) ou *named pipe* (Windows): nada passa pela rede.

use crate::app::Sender;
use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream, ToNsName, prelude::*};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

/// Cada pasta de dados tem a sua instância; usuários diferentes têm pastas diferentes.
fn name(dir: &Path) -> String {
    let mut h = DefaultHasher::new();
    dir.hash(&mut h);
    format!("pomodengo-{:016x}", h.finish())
}

/// Devolve `true` se já havia uma cópia aberta e ela recebeu o comando.
pub fn hand_over(dir: &Path, command: &str) -> bool {
    let n = name(dir);
    let Ok(n) = n.to_ns_name::<GenericNamespaced>() else { return false };
    Stream::connect(n).is_ok_and(|mut s| writeln!(s, "{command}").is_ok())
}

pub fn listen(dir: &Path, tx: Sender) {
    let n = name(dir);
    let Ok(l) = n.to_ns_name::<GenericNamespaced>().and_then(|n| ListenerOptions::new().name(n).create_sync()) else { return };
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(s).read_line(&mut line).is_ok() {
                let _ = tx.unbounded_send(crate::command(line.trim()).unwrap_or(crate::app::Msg::Show));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::app::Msg;

    #[test]
    fn second_copy_hands_the_command_over() {
        let t = tempfile::tempdir().unwrap();
        assert!(!super::hand_over(t.path(), "--olhos"), "ninguém ouvindo ainda");
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        super::listen(t.path(), tx);
        assert!(super::hand_over(t.path(), "--alternar") && super::hand_over(t.path(), ""));
        let got: Vec<Msg> =
            futures::executor::block_on(async { vec![futures::StreamExt::next(&mut rx).await.unwrap(), futures::StreamExt::next(&mut rx).await.unwrap()] });
        assert!(matches!(got[..], [Msg::Toggle, Msg::Show]));
    }
}
