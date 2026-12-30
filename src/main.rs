// Pomodengo — Pomodoro e pausas de bem-estar na companhia de sete pets.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod core;
mod paths;
mod pets;
mod system;
mod ui;
mod windows;

use app::Msg;
use core::{settings, storage::Store, timer::Kind};
use gpui::QuitMode;

const HELP: &str = "
Uso: pomodengo [opção]

  --alternar    inicia ou pausa o foco
  --pular       pula a rodada atual
  --janela      mostra ou esconde a janela
  --pausar-1h   suspende o app por 1 hora
  --olhos       descansa os olhos agora
  --alongar     alonga agora
  --bandeja     abre direto na bandeja
  --sair        fecha o app";

/// Linha de comando: serve para criar atalhos em qualquer ambiente gráfico.
pub fn command(arg: &str) -> Option<Msg> {
    Some(match arg {
        "--alternar" => Msg::Toggle,
        "--pular" => Msg::SkipRound,
        "--janela" => Msg::ShowHide,
        "--pausar-1h" => Msg::SuspendHour,
        "--olhos" => Msg::TakeNow(Kind::Eye),
        "--alongar" => Msg::TakeNow(Kind::Stretch),
        "--sair" => Msg::Quit,
        _ => return None,
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    if has("--ajuda") || has("--help") {
        println!("Pomodengo {}\n{HELP}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let dir = paths::data_dir();
    let migrated = paths::bring_old_data(&dir);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("não consegui criar {}: {e}", dir.display());
        std::process::exit(1);
    }
    let first = args.iter().find(|a| command(a).is_some()).cloned().unwrap_or_default();
    if system::instance::hand_over(&dir, &first) || has("--sair") {
        return;
    }
    let store = match Store::open(&dir.join("pomodengo.db")) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("não consegui abrir o banco de dados: {e}");
            std::process::exit(1);
        }
    };
    if migrated {
        paths::fix_sound_paths(&store, &dir);
        #[cfg(target_os = "linux")]
        system::shortcuts::forget_old_name();
    }
    let hidden = has("--bandeja");
    let (tx, rx) = futures::channel::mpsc::unbounded();
    system::instance::listen(&dir, tx.clone());

    // sem janelas abertas o app continua na bandeja; quem decide sair é o usuário
    gpui_platform::application().with_assets(ui::assets::Assets).with_quit_mode(QuitMode::Explicit).run(move |cx| {
        cx.set_app_identity("io.github.pomodengo", "Pomodengo");
        ui::init(cx);
        windows::init(cx);
        app::start(store, tx, rx, cx);
        if !hidden {
            app::send(Msg::Show, cx);
        }
        if let Some(m) = command(&first) {
            app::send(m, cx);
        }
    });
}
