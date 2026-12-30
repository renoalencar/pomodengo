<p align="center"><img src="assets/icons/pomodengo.png" width="160" alt="Ícone do Pomodengo: Tina e Kim em pixel art"></p>
<h1 align="center">Pomodengo</h1>
<p align="center">Um Pomodoro com pausas para os olhos e para o corpo, na companhia de sete mascostes.</p>

![Janela principal nos temas claro e escuro e modo compacto](docs/img/principal.png)

**Pomodengo** é *pomodoro* + *dengo*, o jeito nordestino de dizer carinho. O app marca o tempo de foco enquanto os pets, em pixel art, cochilam ali embaixo. Na hora da pausa, eles entram em cena, brincam e mostram o que fazer.

Tudo funciona **sem internet**. Não há conta, telemetria nem busca por atualizações: o que você faz fica em um arquivo no seu computador.

## O que ele faz

O **ciclo de foco** segue a técnica Pomodoro: 25 minutos de concentração, 5 de pausa e, a cada quatro rodadas, uma pausa longa de 15. O anel se preenche conforme o tempo passa, e as patinhas abaixo dele contam as rodadas.

O **descanso dos olhos** vem a cada 20 minutos e dura 20 segundos. É a regra 20-20-20: olhar para algo a uns 6 metros (20 pés) relaxa o músculo que mantém o foco de perto.

O **alongamento** vem a cada 50 minutos e dura 5.

![Tela de pausa com o fundo desfocado](docs/img/pausa.png)

**Nenhuma pausa é forçada.** Dá para adiar 5 minutos até três vezes, pular, ou sair com `Esc`.

O app também percebe quando não deve interromper. Com tela cheia, apresentação ou Não Perturbe, a pausa espera. Se você sai do computador ou bloqueia a tela, a contagem para.

O **histórico** mostra o dia, a semana, o período todo e um mapa de calor de 52 semanas.

![Histórico com dados de exemplo](docs/img/historico.png)

## Os Mascotes

São sete, e você escolhe **de um a três por vez**, na janela principal ou em **Ajustes**. Os mascotes são baseados em pets reais: a Tina, chihuahua anã, é a menor; depois vêm a Kim, os gatos e, bem maiores, o Duque e o Pretinho.

| Pet                                   | Jeito de ser                                                                                                       |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| **Tina**, chihuahua anã de pelo longo | Tranquila; senta, observa e pede carinho com calma.                                                                |
| **Kim**, chihuahua de pelo curto      | Energia pura: corre, brinca e não larga o ponteiro.                                                                |
| **Duque**, cocker spaniel de 10 anos  | Tímido e alegre. Dispara de um lado para o outro, assusta-se com o que não conhece e corre para perto de um amigo. |
| **Pretinho**, preto e branco          | Dócil e valente. Faz a ronda e protege o Duque.                                                                    |
| **Belinha**, gata                     | Vaidosa; aceita carinho conforme o humor.                                                                          |
| **Bob**, gato                         | Independente; canta sozinho e dispensa colo.                                                                       |
| **Juju**, gata preta                  | Carente; segue você e pede atenção.                                                                                |

Durante as pausas, eles brincam entre si e reagem ao **ponteiro do mouse**. Passe perto, e eles vêm atrás; passe o ponteiro de um lado para o outro sobre um deles para fazer **carinho**. Quando o ponteiro se aproxima de **Adiar**, **Pular** ou **Sair da pausa**, todos se afastam para não atrapalhar.

![Os sete pets](docs/img/poses.png)

## Fechar: bandeja ou encerrar

Em **Ajustes > Janela e bandeja > Ao fechar a janela** você decide o que o botão de fechar faz:

- **Ir para a bandeja** (padrão): a janela some e a contagem continua. O ícone na bandeja traz o app de volta, e **Sair**, no menu dele, encerra.
- **Encerrar o app**: fechar é sair. O tempo de foco feito até ali fica gravado.

Se o ambiente gráfico não tiver bandeja, a primeira opção apenas minimiza a janela, para o app não ficar inalcançável; o ajuste avisa quando é o caso.

![Aba de ajustes](docs/img/ajustes.png)

## Frases e lembretes

As pausas curtas, longas e de alongamento mostram frases como "Levante-se." e "Ande um pouco e aproveite para beber água.". A ordem é aleatória, e nenhuma se repete antes de todas passarem.

Em **Ajustes > Frases e lembretes das pausas** fica a lista completa. Clique em qualquer frase para **editar**, use **Tirar** para excluir e o campo do alto para acrescentar as suas; cabem até 100. **Tirar todas as do app** deixa só as suas, e **Repor** traz de volta as originais que faltam, sem mexer no que você escreveu. O intervalo entre uma frase e outra também é ajustável.

## Instalação

| Sistema         | Situação                                                     |
| --------------- | ------------------------------------------------------------ |
| Linux           | Funciona                                                     |
| Windows 10 e 11 | O código é compatível, mas ainda não foi testado em uso real |

### Compilar

Você precisa do [Rust](https://rustup.rs) estável, versão 1.95 ou mais nova. O projeto é um pacote Cargo só, sem Node nem outra ferramenta de build.
### Linux e AppImage

No Ubuntu ou Debian:

```bash
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev libfontconfig-dev squashfs-tools
```

No Fedora:

```bash
sudo dnf install gcc gcc-c++ pkgconf alsa-lib-devel libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel wayland-devel fontconfig-devel squashfs-tools
```

Depois:

```bash
cargo test                                 # testes
cargo run                                  # roda em modo de desenvolvimento
cargo build --release
python3 scripts/empacotar_appimage.py      # gera dist/Pomodengo-<versão>-<arquitetura>.AppImage
```

O executável em `target/release/pomodengo` já é completo: sprites, sons e fontes vão dentro dele. Para **distribuir**, gere o AppImage no Ubuntu 24.04; montado em uma distribuição mais nova, ele só abre em outras igualmente novas.

Para experimentar sem mexer nos seus dados, aponte `POMODENGO_DADOS` para uma pasta vazia.

### Windows

No próprio Windows, com o Rust (MSVC) e o Windows SDK, que vem com as *Build Tools* do Visual Studio:

```powershell
cargo build --release
makensis -DVERSION=2.0.0 -DEXE=..\..\target\release\pomodengo.exe -DOUT=..\..\dist\Pomodengo-instalador.exe packaging\windows\pomodengo.nsi
```

O segundo comando é opcional e pede o [NSIS](https://nsis.sourceforge.io). A partir do Linux dá para conferir o código (`cargo check --target x86_64-pc-windows-gnu`), mas não gerar o executável final: o GPUI compila seus shaders com o `fxc.exe`, que só roda no Windows.

## Onde ficam os dados

| Sistema | Pasta |
| --- | --- |
| Linux | `~/.local/share/pomodengo` |
| Windows | `%APPDATA%\pomodengo` |

`pomodengo.db` é um banco SQLite comum, com ajustes e histórico. Copiar a pasta é fazer backup; apagá-la é recomeçar. O tempo é gravado a cada 30 segundos, então uma queda de energia custa no máximo isso.

## Atalhos

| Ação                                    | Atalho       | Linha de comando |
| --------------------------------------- | ------------ | ---------------- |
| Iniciar ou pausar                       | `Ctrl+Alt+P` | `--alternar`     |
| Pular a rodada                          | `Ctrl+Alt+N` | `--pular`        |
| Mostrar ou esconder a janela            | `Ctrl+Alt+K` | `--janela`       |
| Pausar o app por 1 hora                 | `Ctrl+Alt+H` | `--pausar-1h`    |
| Sair da pausa                           | `Esc`        |                  |
| Iniciar ou pausar, com a janela em foco | `Espaço`     |                  |
| Descansar os olhos agora                |              | `--olhos`        |
| Alongar agora                           |              | `--alongar`      |
| Abrir direto na bandeja                 |              | `--bandeja`      |
| Fechar o app                            |              | `--sair`         |

A **linha de comando** controla o app que já está aberto. É a saída para ambientes Wayland fora do KDE (GNOME, Sway, Hyprland), que não deixam um app registrar atalhos sozinho: crie o atalho nas configurações do sistema e aponte para o arquivo, por exemplo `~/Apps/Pomodengo.AppImage --alternar`.

Na bandeja, o clique esquerdo mostra ou esconde a janela. No KDE, o clique do meio inicia ou pausa.

## Trocar os sons e as mascotes

Os **sons** são trocados em **Ajustes > Sons**. São aceitos `.wav`, `.mp3` e `.ogg`; o arquivo é copiado para a pasta do app e tocado por até 10 segundos.

Para as **mascotes**, clique em **Ajustes > Suas próprias imagens > Abrir a pasta** e coloque imagens com o nome da pose:

```text
mascotes/
├── kim/
│   ├── sleep.png
│   └── run.gif
└── duque/
    └── todas.webp      ← usada em qualquer pose sem imagem própria
```

As pastas são `tina`, `kim`, `duque`, `pretinho`, `belinha`, `bob` e `juju`. As poses são `sleep`, `rest`, `sit`, `stand`, `walk`, `run`, `play`, `hunt`, `pounce`, `bow`, `back`, `arch`, `beg` (pedindo), `belly` (barriga para cima), `scared` (com medo) e `groom` (se lambendo). Use PNG, WebP, GIF ou SVG com fundo transparente, o pet **olhando para a direita** e os pés na borda de baixo. Pose sem arquivo continua com o desenho original. Clique em **Reler imagens** para ver a mudança.

Para mudar a arte original, há dois caminhos. Dá para editar as folhas em `assets/sprites/` no Aseprite, LibreSprite ou Krita: cada linha é uma animação, em quadros de 124 × 102 px, e as durações ficam em `sprites.json`. Ou alterar cores, rostos e poses em `scripts/gerar_sprites.py` e rodar o script, que refaz as folhas e o ícone por cima do que estiver lá. Nos dois casos, compile de novo.

## Limites conhecidos

- **Fundo desfocado:** depende do compositor. Funciona no KWin (KDE Plasma), com o efeito *Desfoque* ligado, e no Windows. No GNOME não há desfoque, e o app deixa o véu quase opaco para o texto continuar legível; no Windows, se atrapalhar a leitura, aumente a opacidade em **Ajustes > Tela de pausa**.
- **Tela cheia no Wayland:** o app pergunta ao KWin. Em outros compositores Wayland, ele só enxerga janelas X11 em tela cheia; vídeos e chamadas que seguram a tela acesa só são percebidos no KDE.
- **Não Perturbe no Windows:** o sistema só expõe parte dos estados. Tela cheia e modo de apresentação são detectados; o "Não incomodar" ligado à mão no Windows 11 pode não ser.
- **Bandeja no GNOME:** exige a extensão *AppIndicator*. Sem ela, fechar minimiza a janela.
- **"Sempre no topo" no Wayland:** o protocolo não oferece isso a aplicativos. No KDE, o app pede ao KWin; em outros compositores, use o menu da janela.

## Projeto

- [`docs/SPECIFICATION.md`](docs/SPECIFICATION.md): especificação e decisões de arquitetura.
- [`THIRD_PARTY.md`](THIRD_PARTY.md): componentes de terceiros.
- Feito com [GPUI](https://gpui.rs), a biblioteca de interface do editor Zed.
- Inspirações: a simplicidade do [Pomotroid](https://github.com/Splode/pomotroid) e as pausas do Lap Time, um widget para o KDE Plasma. Nenhum código, imagem ou som deles foi usado.

As dicas de pausa são gerais e não substituem orientação médica. Se um movimento doer, pare.

Licença [MIT](LICENSE).
