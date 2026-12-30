#!/usr/bin/env python3
"""Monta o AppImage do Pomodengo.

    cargo build --release
    python3 scripts/empacotar_appimage.py

Compilação cruzada: --bin, --arch e --sysroot apontam para o alvo.
Precisa de squashfs-tools, readelf (binutils) e curl (só para baixar o executável inicial do AppImage).

O app é um binário só, com sprites, sons e fontes dentro. Aqui entram no pacote apenas as bibliotecas de
teclado, que nem toda distribuição instala. Vídeo, som e a libc são sempre os do sistema: embutir
libwayland, Vulkan ou Mesa de outra máquina quebra o app no Fedora e no Arch.
"""
import argparse, os, pathlib, platform, re, shutil, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RUNTIME = "https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-{}"
HOST = re.compile(r"^(ld-linux.*|lib(c|m|dl|rt|pthread|gcc_s|stdc\+\+|xcb|X11|Xau|Xdmcp|asound|wayland-.*|vulkan|EGL|GL|gbm|drm))\.so")
APPRUN = """#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="$HERE/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$HERE/usr/bin/pomodengo" "$@"
"""


def needed(f):
    out = subprocess.run(["readelf", "-d", f], capture_output=True, text=True, check=True).stdout
    return re.findall(r"\(NEEDED\).*\[(.+?)\]", out)


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--arch", default=platform.machine())
    a.add_argument("--sysroot", default="/")
    a.add_argument("--bin", default=str(ROOT / "target/release/pomodengo"))
    a.add_argument("--runtime")
    a.add_argument("--out", default=str(ROOT / "dist"))
    o = a.parse_args()
    out = pathlib.Path(o.out)
    out.mkdir(parents=True, exist_ok=True)
    version = re.search(r'^version = "(.+?)"', (ROOT / "Cargo.toml").read_text(), re.M)[1]
    dirs = [pathlib.Path(o.sysroot) / p for p in (f"usr/lib/{o.arch}-linux-gnu", "usr/lib64", "usr/lib")]

    app = ROOT / "target" / f"AppDir-{o.arch}"
    shutil.rmtree(app, ignore_errors=True)
    lib, share = app / "usr/lib", app / "usr/share"
    icons = share / "icons/hicolor"
    for d in (app / "usr/bin", lib, share / "applications", share / "metainfo", share / "licenses", icons / "512x512/apps", icons / "128x128/apps"):
        d.mkdir(parents=True)

    exe = app / "usr/bin/pomodengo"
    shutil.copy2(o.bin, exe)
    exe.chmod(0o755)
    todo, seen, host = [exe], set(), set()
    while todo:
        for so in needed(todo.pop()):
            if so in seen:
                continue
            seen.add(so)
            if HOST.match(so):
                host.add(so)
                continue
            src = next((d / so for d in dirs if (d / so).exists()), None)
            if not src:
                sys.exit(f"biblioteca não encontrada: {so}")
            shutil.copy(src.resolve(), lib / so)
            todo.append(lib / so)

    pk, art = ROOT / "packaging/linux", ROOT / "assets/icons"
    for to in (app, share / "applications"):
        shutil.copy(pk / "pomodengo.desktop", to)
    shutil.copy(pk / "io.github.pomodengo.metainfo.xml", share / "metainfo")
    for f in ("LICENSE", "THIRD_PARTY.md"):
        shutil.copy(ROOT / f, share / "licenses")
    shutil.copy(art / "pomodengo.png", app)
    shutil.copy(art / "pomodengo.png", icons / "512x512/apps")
    shutil.copy(art / "128x128.png", icons / "128x128/apps/pomodengo.png")
    os.symlink("pomodengo.png", app / ".DirIcon")
    (app / "AppRun").write_text(APPRUN)
    (app / "AppRun").chmod(0o755)

    runtime = pathlib.Path(o.runtime) if o.runtime else ROOT / "target" / f"runtime-{o.arch}"
    if not runtime.exists():
        subprocess.run(["curl", "-fsSL", "-o", str(runtime), RUNTIME.format(o.arch)], check=True)
    sq = ROOT / "target/pomodengo.squashfs"
    sq.unlink(missing_ok=True)
    subprocess.run(["mksquashfs", str(app), str(sq), "-root-owned", "-noappend", "-comp", "zstd", "-Xcompression-level", "19", "-quiet", "-no-progress"], check=True)
    img = out / f"Pomodengo-{version}-{o.arch}.AppImage"
    img.write_bytes(runtime.read_bytes() + sq.read_bytes())
    img.chmod(0o755)
    print(f"{img}  ({img.stat().st_size / 1e6:.0f} MB)\nembutidas: {' '.join(sorted(seen - host))}\ndo sistema: {' '.join(sorted(host))}")


main()
