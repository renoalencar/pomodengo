//! No Windows, põe o ícone e os dados de versão no executável. O manifesto (DPI, temas) quem inclui é o GPUI.
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=packaging/windows/pomodengo.rc");
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let (root, out, v) = (env::var("CARGO_MANIFEST_DIR").unwrap(), env::var("OUT_DIR").unwrap(), env::var("CARGO_PKG_VERSION").unwrap());
    let rc = fs::read_to_string("packaging/windows/pomodengo.rc")
        .unwrap()
        .replace("@VERSAO@", &v)
        .replace("@VERSAO_N@", &format!("{},0", v.replace('.', ",")))
        .replace("@RAIZ@", &root.replace('\\', "/"));
    let file = Path::new(&out).join("pomodengo.rc");
    fs::write(&file, rc).unwrap();
    embed_resource::compile(&file, embed_resource::NONE).manifest_optional().unwrap();
}
