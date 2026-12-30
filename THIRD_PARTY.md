# Componentes de terceiros

O código, as ilustrações dos pets e os sons deste repositório são originais e seguem a licença MIT (`LICENSE`).

| Componente | Uso | Licença |
| --- | --- | --- |
| GPUI (`gpui`, `gpui_platform`) | janelas, desenho por GPU e eventos | Apache-2.0 |
| rusqlite / SQLite | banco local | MIT / domínio público |
| rodio, cpal, symphonia, lewton, hound | áudio | MIT, Apache-2.0 e MPL-2.0 |
| tiny-skia | ícone da bandeja | BSD-3-Clause |
| resvg / usvg | imagens SVG do usuário | Apache-2.0 ou MIT |
| image | imagens PNG, WebP e GIF | MIT ou Apache-2.0 |
| ksni | bandeja no Linux | Unlicense |
| tray-icon, global-hotkey | bandeja no Windows e atalhos | MIT ou Apache-2.0 |
| zbus, wayland-client, x11rb | integração com o Linux | MIT ou Apache-2.0 |
| Zen Maru Gothic | fonte (`assets/fonts`, com a licença ao lado) | SIL OFL 1.1 |

`src/ui/field.rs`, o campo de texto, parte do exemplo `input.rs` do GPUI (Apache-2.0), adaptado. O texto da licença está em <https://www.apache.org/licenses/LICENSE-2.0>.

A fonte foi convertida de WOFF2 para TTF, sem mudar os desenhos.

O AppImage embute, sem modificar, a libxkbcommon e a libxcb-xkb do Ubuntu 24.04 (MIT) e o runtime do AppImage (MIT).

A lista completa das dependências em Rust, com versões exatas, está em `Cargo.lock`.
