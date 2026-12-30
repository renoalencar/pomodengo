# Especificação do Pomodengo

Este documento tem duas partes. A primeira registra as decisões tomadas na construção: o que foi escolhido, por quê, e onde a implementação se afasta do pedido. A segunda reproduz o pedido original na íntegra; os pedidos seguintes estão resumidos em "Pedidos posteriores". Juntas, bastam para que outra pessoa, ou outro modelo de linguagem, refaça ou evolua o projeto.

# Parte 1: decisões

## Nome

**Pomodengo** = pomodoro + dengo. Em 29/12/2026 não havia resultado para o termo em busca na web, e o nome estava livre no crates.io, no npm e no PyPI. Não foi feita busca de marca no INPI.

A versão 1.0 se chamava Focinhora. O autor do pedido achou o nome pouco fofo e desconfortável de pronunciar. `paths.rs` copia os dados do nome antigo na primeira execução.

## Visão geral

A versão 2.0 é uma reescrita. As anteriores usavam Tauri, com a interface em HTML dentro do WebKitGTK ou do WebView2. Agora tudo é Rust, e a interface é desenhada na placa de vídeo pelo [GPUI](https://gpui.rs), a biblioteca do editor Zed. Os sprites, os sons, o formato dos dados e as regras do cronômetro são os mesmos.

```text
   linha de comando    bandeja    atalhos    cliques e teclas
          └───────────────┴────┬─────┴──────────────┘
                               ▼  Msg
   monitor ──Env──▶  Pomo (app.rs, entidade do GPUI)  ──▶ timer.rs (estado) ──▶ eventos
   (o que o                    │
    sistema vê)                ├──▶ storage.rs (SQLite)
                               ├──▶ audio.rs   (thread própria)
                               ├──▶ tray.rs    (só quando algo muda)
                               ├──▶ Snapshot   ──▶ janelas se redesenham (cx.notify)
                               └──▶ Effect     ──▶ windows.rs abre, fecha e esconde janelas
```

Uma entidade, `Pomo`, é dona do cronômetro, dos ajustes e do banco, sempre na thread principal. O que vem de outras threads chega como `Msg` por um canal. Uma mensagem devolve efeitos (`Effect`), que são executados **depois** do evento em curso: o GPUI recusa mexer em uma janela de dentro de um evento dela mesma, e a primeira versão deste código deixava a tela de pausa aberta por causa disso.

| Arquivo                                              | Papel                                                                                                                                                                                             |
| ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/main.rs`                                        | Linha de comando, instância única e partida.                                                                                                                                                      |
| `src/app.rs`                                         | Entidade `Pomo`: laço de 1 segundo, mensagens, efeitos e a decisão de fechar (`closing`).                                                                                                         |
| `src/windows.rs`                                     | Janela principal, painel e tela de pausa em cada monitor; no módulo `native`, o que o GPUI não faz em cada sistema.                                                                               |
| `src/core/timer.rs`                                  | Máquina de estados pura: recebe tempo decorrido e ambiente, devolve eventos. Sem relógio, janela ou sistema.                                                                                      |
| `src/core/storage.rs`, `settings.rs`                 | SQLite, agregações, preferências, seus limites e a conversão das antigas.                                                                                                                         |
| `src/system/monitor.rs`                              | Ociosidade, bloqueio, Não Perturbe, tela cheia, apresentação e o script do KWin.                                                                                                                  |
| `src/system/tray.rs`                                 | Ícone (tiny-skia), menu e dica de tela; sabe dizer se existe bandeja.                                                                                                                             |
| `src/system/shortcuts.rs`, `audio.rs`, `instance.rs` | Atalhos globais, sons, e o canal entre o app aberto e a linha de comando.                                                                                                                         |
| `src/pets/`                                          | Atores, roteiros e sorteio das frases. Não depende do GPUI, por isso os testes simulam horas de pausa em menos de um segundo.                                                                     |
| `src/ui/`                                            | As telas. `sprites.rs` recorta e amplia as folhas; `stage.rs` é a cena da janela principal; `field.rs`, o campo de texto; `widgets.rs`, botões, chaves, controles deslizantes e barra de rolagem. |
| `scripts/gerar_sprites.py`                           | Origem da pixel art: cores, rostos, poses e ícone.                                                                                                                                                |
| `assets/sprites/`                                    | Folhas geradas (PNG) e a tabela de quadros (`sprites.json`).                                                                                                                                      |

## Regras do cronômetro que o pedido deixava em aberto

- **O que conta.** Pausas ergonômicas contam todo o tempo de uso do computador, não só o de foco, porque o cansaço visual não depende do Pomodoro. Há uma opção para contar só durante o foco.
- **Ausência.** Com o usuário ocioso ou a tela bloqueada, nada avança: nem foco, nem tempo de tela, nem contadores. O tempo anterior ao limiar (120 s por padrão) continua contado, para não punir quem está lendo. Um salto maior que 15 s entre dois ciclos significa que o computador dormiu, e é descartado.
- **Fusão.** Com os valores padrão, o alongamento (50 min) vence junto com a segunda pausa do Pomodoro (2 × 25 min). Em vez de duas telas seguidas, uma pausa ergonômica que vence a até 2 minutos do fim do foco entra na pausa do Pomodoro, que passa a guiar o alongamento.
- **Adiar.** Até 3 vezes por pausa, 5 minutos cada. Numa pausa do Pomodoro, adiar prorroga o foco sem contar outra rodada.
- **Pular e sair.** *Pular* sempre registra uma pausa pulada. *Sair* (ou `Esc`) fecha na hora e registra a pausa como feita se ao menos metade dela passou.
- **Supressão.** Com Não Perturbe, tela cheia ou apresentação, a pausa fica pendente e abre assim que o motivo acaba. O aviso discreto é opcional e vem desligado. Uma pausa pedida pelo usuário ignora a supressão.
- **"Até amanhã"** quer dizer 6h da manhã seguinte, e sobrevive a fechar o app.

## Fechar a janela

`on_close` guarda a escolha feita em **Ajustes > Janela e bandeja**: `tray` (padrão) ou `quit`. `Pomo::closing` decide na hora do clique:

| Ajuste | Há bandeja? | O que acontece |
| --- | --- | --- |
| Ir para a bandeja | sim | A janela é destruída e o app continua. Posição e tamanho são guardados onde o sistema permite. |
| Ir para a bandeja | não | A janela é minimizada, para o app não ficar inalcançável. O ajuste explica isso. |
| Encerrar o app | tanto faz | Grava o tempo pendente e encerra, mesmo com o painel aberto. |

Fechar o painel de histórico e ajustes nunca encerra o app. **Sair**, na bandeja, e `--sair` encerram em qualquer caso. A existência da bandeja é conferida em `org.kde.StatusNotifierWatcher`, na propriedade `IsStatusNotifierHostRegistered`. A chave `close_to_tray`, da série 1.x, é convertida uma vez: ligada vira `tray`, desligada vira `quit`.

## Onde a implementação difere do pedido

**GPUI no lugar do Tauri.** Pedido na versão 2.0. O pedido original recomendava Rust com Tauri ou Iced.

**Versão do GPUI.** O projeto usa a 0.3, publicada no crates.io, e não o repositório do Zed, cuja API muda sem aviso. O `Cargo.lock` fixa a versão exata.

**Wayland nativo.** As versões 1.x rodavam por XWayland. No Wayland, a tela de pausa é uma superfície *layer-shell*, que cobre painéis e aceita desfoque. Onde o protocolo não existe, como no GNOME, ela é uma janela em tela cheia. "Sempre no topo" não existe para aplicativos no Wayland; no KDE, um pequeno script no KWin cuida disso, e o painel de ajustes acompanha a janela principal para não ficar atrás dela. Em X11 o app usa as propriedades EWMH.

**Desfoque.** Quem desfoca outras janelas é o compositor: o KWin, pelo protocolo de desfoque no Wayland e por `_KDE_NET_WM_BLUR_BEHIND_REGION` no X11, e o Windows, pelo efeito acrílico. Em Linux sem o KWin, o véu fica com ao menos 92% de opacidade, porque texto nítido atrás do cronômetro atrapalha a leitura.

**Tela cheia no Wayland.** Não existe API comum. O mesmo script do KWin avisa quando a janela ativa muda de estado, e é descarregado ao sair.

**Bandeja no Linux.** O `ksni` implementa o StatusNotifierItem direto, sem a libappindicator. Com ele a bandeja tem dica de tela e clique esquerdo no Plasma.

**Shaders no Windows.** O GPUI compila os shaders com o `fxc.exe`, que só roda no Windows. Por isso o executável do Windows sai do GitHub Actions, e não de compilação cruzada.

**Rolagem.** O GPUI rola o conteúdo, mas não desenha barra nem responde a `PageUp`, `PageDown`, `Home` e `End`. O painel acrescenta as duas coisas.

## Pedidos posteriores

- **1.1:** pixel art no lugar do desenho vetorial, fundo minimalista e nome novo.
- **1.2:** Duque e Pretinho (a partir de fotos), Belinha, Bob e Juju (vindos do projeto TrioMiau); pets que interagem entre si, seguem o ponteiro e se afastam dos botões; frases nas pausas, em ordem aleatória, que o usuário pode trocar pelas dele.
- **1.3:** frases do app editáveis e excluíveis, como as do usuário; de 1 a 3 pets por vez, porque sete poluíam a janela e a pausa; pets em proporção de porte.
- **2.0:** reescrita em Rust com GPUI, com o mesmo nome, requisitos e arte; escolha entre ir para a bandeja e encerrar ao fechar a janela.

## Comportamento dos pets

Cada pet tem um roteiro, que é uma `async fn`: ela avança um passo por quadro, quando `World` a consulta, e basta descartá-la para interromper em qualquer ponto. Não há executor assíncrono nem thread envolvida. `World`, em `world.rs`, escolhe o roteiro seguinte. A tabela de temperamentos guarda o temperamento: a chance de seguir o ponteiro, por quanto tempo, a pressa, a reação ao carinho e as atividades preferidas.

Em ordem de prioridade:

1. **Área proibida.** Nenhum pet pisa na região do texto e dos botões; o caminho contorna.
2. **Ponteiro a menos de 95 px de um botão.** Quem estiver seguindo, em cena ou por perto corre para longe e espera. Só volta quando o ponteiro passa de 150 px; a folga evita o vaivém.
3. **Carinho.** Movimentos de vaivém sobre o pet. Cada um reage a seu modo; o Bob vai embora.
4. **Seguir o ponteiro**, quando ele se move por perto. Depois o pet se cansa e faz outra coisa.
5. **Cenas em grupo:** pega-pega, passar a bola, cochilo, trenzinho, encontro de focinhos, briguinha de mentira e o Duque se escondendo atrás de um amigo.
6. **Atividades individuais.**

No descanso dos olhos os pets ignoram o ponteiro e só caçam a mariposa, para o olhar ir para longe. No alongamento, um deles demonstra o movimento e os outros ficam soltos. A janela principal continua calma: ali eles só descansam.

As **frases** saem de um baralho: embaralha-se a lista, entrega-se uma por vez, e só no fim ela é embaralhada de novo. O baralho continua de uma pausa para a outra. `phrases` guarda a lista inteira, do app e do usuário, e vazia significa pausa sem frases. Ajustes da 1.2, reconhecidos pela presença de `phrases_mix`, são convertidos uma vez. O ajuste antigo `company` (`both`, `tina`, `kim`) vira a lista `pets`, e listas com mais de `MAX_PETS` ficam com os três primeiros. O limite vale no núcleo e na interface.

## Direção de arte

A versão 1.0 seguiu a opção A do pedido (animação japonesa) com desenho vetorial. O resultado lembrava jogos em Flash, e a versão 1.1 adotou a **opção B, pixel art**.

**Sprites.** Quadros de 124 × 102 px, contorno escuro de 1 px, cabeça de frente sobre corpo de perfil, quatro tons por cor e luz vinda do alto. Nada é suavizado. São ampliados só por fatores em que cada pixel de arte ocupa pixels inteiros do monitor (`sprites.rs` amplia por repetição, sem suavizar), e os pets andam nessa mesma grade.

**Porte.** `SIZE`, em `gerar_sprites.py`, define o porte de cada pet. A altura do ombro fica nesta ordem: Tina, Kim, gatos, Duque, Pretinho. A diferença é mais suave que a real, porque em proporção exata o rosto da Tina teria poucos pixels. O porte muda a geometria do corpo antes de virar pixel; contorno, olhos e focinho são desenhados pixel a pixel em todos os tamanhos, e nada é reamostrado. A tela usa um só aumento para todos.

**As duas.** A Tina é menor no próprio desenho, não por redução, para que o pixel tenha o mesmo tamanho nas duas: pernas mais curtas, juba branca, cauda em pluma, orelhas franjadas. A Kim tem orelhas grandes, listra branca na testa, manchas no dorso, anel marrom na cauda e coleira azul. O temperamento está nas durações: a Kim corre, abana mais e muda de atividade logo; a Tina anda, pisca devagar e prefere sentar e observar.

**Os outros cinco.** O Duque tem orelhas longas e caídas, pelo comprido nas patas e branco no focinho. O Pretinho tem listra branca no focinho, patas pintadas e coleira preta. Os gatos têm corpo, cauda e rosto próprios. O Duque foi descrito como medroso à maneira de um cão de desenho animado; só o temperamento foi aproveitado, a aparência vem das fotos.

**Interface.** Superfícies lisas, sem textura nem cenário. Na 1.0, o papel de parede listrado escondia os botões. Agora os quatro da barra superior têm fundo, borda e rótulo. A cor fica para o estado do timer e para uma faixa verde lisa, onde as mascotes descansam e contrastam nos dois temas. O pixel aparece só nos sprites, nas patinhas e nos dígitos. Os dígitos são próprios (grade de 5 × 7), porque em fontes pixeladas prontas o "2" e o "5" se confundiam.

**Movimento.** Um quadro só é desenhado quando muda. Medido sem placa de vídeo, com tudo desenhado pelo processador: 3% a 5% de um núcleo com a janela aberta e 25% durante a pausa.

Com animações reduzidas (`AnimationDurationFactor=0` no Plasma, `SPI_GETCLIENTAREAANIMATION` no Windows), os pets ficam parados em poses nítidas.

## Privacidade

- O código não faz requisições de rede. O GPUI traz uma interface para cliente HTTP, mas nenhum é instalado.
- Rastreado com `strace` do início ao fim, o app só abre conexões locais (Wayland, D-Bus, som e a própria instância).
- Fontes, sons e ilustrações vão dentro do executável.

## Banco de dados

SQLite em modo WAL com `synchronous=FULL`. O tempo é somado por hora em uma transação a cada 30 segundos, e a cada evento.

```sql
kv(key, value)                                  -- ajustes (JSON) e suspensão
hour(day, hour, focus_ms, active_ms)            -- tempo de foco e de tela
event(id, day, hour, at, kind, done, ms)        -- focus | eye | stretch | short | long
```

O esquema tem versão em `PRAGMA user_version`. Mudanças futuras devem somar um passo em `Store::init`, sem alterar os anteriores.

## O que foi verificado

Em 30/12/2026, com 48 testes automatizados e o app rodando em um KWin 5.27 virtual, com vídeo por software:

| Critério | Resultado |
| --- | --- |
| Fechar: bandeja, encerrar, sem bandeja, com o painel aberto | conferido no KWin em Wayland; bandeja também em X11 |
| Minimizar para a bandeja, voltar pelo ícone, pelo lançador e por `--janela` | conferido no KWin |
| Dados da 1.3: pets, frases e a antiga chave de fechar | conferido com um banco da 1.3 |
| Ciclo, pausas, adiar, pular, `Esc`, ausência e supressão | teste automatizado; pausas e `Esc` no KWin |
| Pets seguem o ponteiro e nunca cobrem os botões | conferido no KWin; simulação de cerca de 2 horas de pausas |
| Mariposa, três alongamentos, desfoque, dois monitores | conferido no KWin |
| Acrescentar, editar e tirar frases; capturar atalho; temas; compacto; sempre no topo | conferido no KWin |
| Atalho global (KGlobalAccel) | registrado e disparado no KWin |
| Nenhum tráfego de rede | `strace`: só conexões locais |
| Windows | **o código passa em `cargo check`; nunca foi executado** |

Ainda por conferir em uso real: Plasma 6, placa de vídeo e som de verdade, seletor de arquivos, compositores que não o KWin e todo o Windows.

# Parte 2: pedido original

> O primeiro pedido está na íntegra a seguir. Depois da versão 1.0 vieram três mudanças, já refletidas na parte 1: pixel art no lugar do desenho "cartunesco", fundo minimalista com botões fáceis de identificar, e um nome novo.

> Texto integral, como foi recebido. Acompanhavam o pedido capturas do Lap Time e do Pomotroid e três fotos de cada cachorrinha.

# Especificação Técnica e Prompt Mestre — Aplicativo Pomodoro & Bem-Estar "Kim & Tina"

---

## 1. Visão Geral e Objetivo do Produto

Desenvolva um aplicativo desktop multiplataforma (Linux via **AppImage** e Windows via executável/instalador nativo) construído em **Rust**, focado em gestão de tempo de tela, produtividade (técnica Pomodoro) e bem-estar ergonômico. O aplicativo combina a simplicidade visual e o fluxo de foco do **Pomotroid** com os lembretes ergonômicos e comportamento de sistema do widget **Lap Time** (KDE Plasma), adicionando como elemento central duas mascotes interativas baseadas em imagens de referência fornecidas pelo usuário: **Tina** e **Kim**, duas cachorrinhas da raça Chihuahua.

O projeto deve operar **100% offline** (privacidade total, sem telemetria, sem requisições de rede) e ser entregue com uma estrutura de repositório pronta para publicação no **GitHub** (incluindo `README.md`, licença, scripts de build/empacotamento e documentação técnica completa para reprodutibilidade).

---

## 2. Arquitetura Tecnológica (Stack Recomendada)

A arquitetura deve priorizar baixo consumo de CPU/RAM, inicialização rápida e capacidade real de criar janelas transparentes/overlay com efeito de desfoque (*blur*) no Linux (KDE Plasma / X11 / Wayland) e Windows:

* **Backend / Core:** **Rust** (Edição 2021+).
* **Framework GUI:** **Tauri v2** (recomendado pela flexibilidade em renderizar animações fluidas de pets, gráficos complexos de heatmap em Canvas/SVG, overlay com `backdrop-filter: blur()` nativo no WebView e empacotamento integrado para AppImage e Windows/NSIS/MSI). *(Alternativa aceitável caso prefira Rust puro: `iced` ou `egui` + `eframe`, desde que todos os requisitos de overlay com desfoque, gráficos de 52 semanas e bandeja dinâmica sejam plenamente atendidos).*
* **Persistência Local:** **SQLite** (via `rusqlite`) ou JSON atômico versionado no diretório padrão do SO (`dirs` crate: `~/.local/share/` no Linux e `%APPDATA%` no Windows).
* **Áudio:** `rodio` (reprodução de arquivos `.wav`, `.mp3`, `.ogg` customizados e efeitos de *tick* com baixa latência).
* **Bandeja do Sistema (Tray):** `tray-icon` + renderização dinâmica de bitmap/ícone (`image` / `tiny-skia`) em tempo real para desenhar o arco de progresso diretamente no ícone da bandeja.
* **Atalhos Globais:** `tauri-plugin-global-shortcut` ou `global-hotkey`.
* **Monitoramento de Inatividade, Tela Cheia e DND:**
* **Linux:** D-Bus (`org.freedesktop.ScreenSaver`, `org.freedesktop.Notifications` para *Do Not Disturb*, KWin/Wayland/X11 para detecção de janela em tela cheia e preferência de animações reduzidas do KDE Plasma).
* **Windows:** Win32 API (`GetLastInputInfo` para idle, `SHQueryUserNotificationState` para tela cheia/apresentações/DND, `SystemParametersInfo` para preferência de animações do sistema).



---

## 3. Identidade Visual e Comportamento das Mascotes (Kim & Tina)

### 3.1. Direção de Arte

Utilize as imagens de referência anexadas pelo usuário para criar as sprites/ilustrações das duas cachorrinhas. Adote **um** dos estilos abaixo de forma consistente em toda a interface:

* **Opção A (Prioritária):** Estilo de animação tradicional de estúdio japonês clássico (traços orgânicos suaves, paleta aquarelada acolhedora, sombreamento delicado em cel-shading).
* **Opção B:** Pixel art de alta definição (32-bit, animações quadro a quadro bem definidas e expressivas).

### 3.2. Fichas de Personagem e Escala Relativa

O sistema deve respeitar a diferença física e de temperamento entre as duas:

| Atributo | **Tina** | **Kim** |
| --- | --- | --- |
| **Raça / Porte** | Chihuahua **anã** (menor na tela em comparação à Kim). | Chihuahua de **tamanho normal** (referência de escala maior). |
| **Pelagem e Marcas** | Pelo longo, manchas brancas e canela; focinho claro; pelo fofo no peito e na cauda; orelhas muito franjadas. | Pelo curto, branco e chocolate; manchas marrons na cabeça e no dorso; orelhas grandes e eretas; olhos bem expressivos. |
| **Personalidade** | Tranquila, calma, observadora. | Agitada, brincalhona, energética. |

### 3.3. Seletor de Companhia

O usuário deve poder alternar a qualquer momento entre:

1. **Apenas Tina**
2. **Apenas Kim**
3. **Ambas (Tina e Kim juntas)** — interagindo ocasionalmente entre si durante as pausas.

### 3.4. Estados de Animação

* **Modo Foco (Ativo):** As pets ficam em repouso na área designada da janela (deitadas, piscando devagar, olhando ao redor discretamente ou cochilando), transmitindo companhia sem gerar distração visual.
* **Modo Pausa (Curta ou Longa):** Ativa o overlay em tela cheia com leve desfoque do fundo (ver Seção 4.2). As pets aparecem animadas: brincando, se alongando, balançando a cauda e interagindo (se ambas estiverem ativas, podem brincar juntas ou correr uma atrás da outra).
* **Pausa Ocular (*Eye Break*):** A(s) pet(s) se agacham em posição de alerta e "caçam" uma pequena mariposa/borboleta que cruza a tela suavemente, acompanhando o olhar do usuário durante os 20 segundos recomendados.
* **Pausa de Alongamento (*Stretch Break*):** A(s) pet(s) caminham pela parte inferior da tela e param para executar uma sequência guiada de 3 movimentos para o usuário copiar, mantendo cada pose tempo suficiente para execução e leitura da dica:
1. Alongamento frontal (pés/patas à frente, tronco baixo).
2. Alongamento traseiro (perna/pata estendida para trás).
3. Arqueamento das costas para cima (gato/cachorro arredondando a coluna).


* **Acessibilidade / Animações Reduzidas:** Quando o sistema operacional (incluindo a configuração de animações do KDE Plasma) estiver com animações desativadas, as pets devem permanecer estáticas em poses ilustrativas claras, sem transições ou movimentos contínuos.

---

## 4. Requisitos Funcionais Detalhados

### 4.1. Temporizador Pomodoro e Pausas Ergonômicas

1. **Ciclo Pomodoro Configurável:**
* Duração configurável do período de foco (padrão: 25 min), pausa curta (padrão: 5 min), pausa longa (padrão: 15 min) e número de rodadas até a pausa longa (padrão: 4 rodadas).


2. **Pausa Ocular (*Eye Break*):**
* Padrão: **20 segundos a cada 20 minutos** (regra 20-20-20: olhar para um ponto a cerca de 6 metros / 20 pés de distância).
* Pode ser ativada/desativada, renomeada e ter intervalo configurado entre **1 e 240 minutos**.


3. **Pausa de Alongamento (*Stretch Break*):**
* Padrão: **5 minutos a cada 50 minutos**.
* Pode ser ativada/desativada, renomeada e ter intervalo configurado entre **1 e 240 minutos**.


4. **Controle Não Intrusivo (Pausas Nunca São Forçadas):**
* Durante qualquer pausa/overlay, o usuário sempre pode: **Adiar (Snooze)** por 5 minutos (máximo de **3 vezes** por ciclo de pausa), **Pular (Skip)** ou pressionar a tecla **`Esc`** para sair imediatamente.


5. **Contagem de Trabalho Real (Idle & Lock Detection):**
* Tempo com o usuário ocioso (sem mouse/teclado além de um limiar configurável) ou com a tela bloqueada **não é contabilizado** como tempo de trabalho nem avança os contadores de pausa ergonômica.


6. **Supressão Inteligente de Overlay:**
* **Nunca** exibir o overlay de tela cheia quando o sistema estiver em modo *Não Perturbe* (Do Not Disturb), em apresentações ou com aplicativos em tela cheia (jogos, vídeos, reuniões). Nesses casos, adiar silenciosamente ou usar apenas uma notificação discreta configurável.


7. **Pausa Rápida do Aplicativo:**
* Opções rápidas no menu/bandeja: **Pausar por 1 hora** ou **Pausar até amanhã**.
* Resumo rápido acessível na janela principal ou tooltip da bandeja exibindo: tempo de trabalho de hoje, pausas realizadas e pausas puladas.



### 4.2. Comportamento Visual e Efeito de Overlay

* **Overlay de Pausa (efeito de diálogo modal do KDE Plasma ao trocar de sessão/reiniciar):** Ao iniciar uma pausa, exibir uma camada translúcida em tela cheia com **desfoque suave do fundo** (*backdrop blur*, análogo à tela de troca de sessão/reinicialização do KDE Plasma). Sobre esse fundo desfocado, centralizar o cronômetro da pausa, a dica atual (ex.: "Beba um copo de água", "Olhe a 6 metros de distância", instrução de alongamento), as animações de Kim e/ou Tina e os botões claros de **Adiar (5 min)**, **Pular** e **Sair da Pausa**.
* **Temas:** Seguir automaticamente o tema **claro ou escuro** do sistema operacional, permitindo sobrescrita manual nas configurações.
* **Modo Compacto:** Ao redimensionar a janela abaixo de um limite mínimo (ex.: `< 260px` de largura/altura), alternar automaticamente para uma visualização minimalista exibindo apenas o tempo restante, barra/arco de progresso e botões essenciais (Play/Pause, Pular, Expandir).
* **Sempre no Topo (*Always on Top*):** Opção alternável para manter a janela do timer fixada sobre outras janelas.

### 4.3. Bandeja do Sistema (System Tray), Atalhos e Áudio

* **Ícone Dinâmico na Bandeja:** Gerado dinamicamente em tempo real com um arco circular de progresso. A cor e o símbolo interno devem refletir claramente o estado atual (ex.: Foco, Pausa Curta, Pausa Longa, Pausado/Suspenso).
* **Minimizar / Fechar para a Bandeja:** Fechar ou minimizar a janela principal mantém o aplicativo rodando em segundo plano na bandeja sem interromper o cronômetro.
* **Atalhos Globais:** Configuráveis pelo usuário para controlar o timer de qualquer lugar (mesmo com a janela oculta): Iniciar/Pausar, Pular rodada atual, Mostrar/Ocultar janela, Pausar por 1 hora.
* **Áudio Customizável:**
* Permitir substituir os sons embutidos de início/fim de ciclo e alertas de pausa por arquivos locais do usuário (`.wav`, `.mp3`, `.ogg`).
* Som de *tick* (relógio) opcional e **independentemente alternável** para períodos de foco e períodos de pausa, com controle de volume separado.



### 4.4. Estatísticas e Histórico Local

* Armazenamento 100% local (sem qualquer conexão de rede).
* Visualização de histórico **diário**, **semanal** e **geral (all-time)**.
* Gráficos claros de produtividade e adesão às pausas (pausas realizadas vs. puladas).
* **Mapa de calor (*heatmap*) de 52 semanas** (estilo gráfico de contribuições do GitHub) mostrando a consistência diária de tempo focado.

---

## 5. Requisitos Não Funcionais e Privacidade

* **Offline-First & Zero Telemetria:** O binário não deve fazer nenhuma requisição HTTP/HTTPS externa, não incluir analytics e não requerer conta/login.
* **Performance:** Uso mínimo de CPU quando em modo foco/minimizado (renderização otimizada para não drenar bateria em notebooks).
* **Resiliência de Estado:** Caso o aplicativo seja fechado inesperadamente ou o computador desligado, o histórico já consolidado deve permanecer íntegro (gravações atômicas / transações SQLite).

---

## 6. Estrutura do Repositório (Pronto para GitHub) e Empacotamento

Organize o projeto de forma limpa e padronizada para publicação imediata no GitHub:

```text
kim-tina-pomodoro/
├── .github/
│   └── workflows/
│       └── release.yml          # CI/CD para build Linux (AppImage) e Windows
├── assets/
│   ├── pets/                    # Sprites/animações de Tina e Kim (idle, stretch, hunt, play)
│   ├── sounds/                  # Sons padrão (alerta e tick)
│   └── icons/                   # Ícones base do aplicativo
├── docs/
│   └── SPECIFICATION.md         # Esta especificação técnica consolidada
├── src-tauri/ (ou src/)         # Código-fonte Rust (timer, tray, audio, idle, db, shortcuts)
│   ├── src/
│   │   ├── main.rs
│   │   ├── timer.rs             # Máquina de estados Pomodoro + Eye/Stretch breaks
│   │   ├── idle_monitor.rs      # Detecção de ociosidade, tela cheia e DND por SO
│   │   ├── tray.rs              # Renderização dinâmica do arco no ícone da bandeja
│   │   ├── audio.rs             # Reprodução de alertas customizados e ticks
│   │   ├── storage.rs           # Persistência local (SQLite) e estatísticas/heatmap
│   │   └── shortcuts.rs         # Gerenciamento de atalhos globais
│   └── tauri.conf.json
├── ui/                          # Interface (Timer, Modo Compacto, Overlay, Stats, Settings)
├── Cargo.toml
├── LICENSE                      # Ex.: MIT ou GPL-3.0
└── README.md                    # Descrição, prints, guia de instalação, atalhos e build

```

### Entregáveis Obrigatórios

1. **Código-fonte completo e compilável** seguindo a arquitetura acima.
2. **Configuração de build/empacotamento** gerando:
* **Linux:** pacote `.AppImage` funcional (com atenção especial a bibliotecas de sistema e compatibilidade com KDE Plasma).
* **Windows:** executável/instalador nativo (`.exe` / `.msi`).


3. **Documentação de Transparência e Reprodutibilidade:** Incluir `docs/SPECIFICATION.md` com o registro exato desta especificação e das decisões de arquitetura para que qualquer pessoa consiga reproduzir ou evoluir o projeto usando qualquer LLM.
4. **`README.md` em português brasileiro** explicando: propósito do app, pré-requisitos de compilação, como gerar o AppImage e a versão Windows, lista de atalhos e como substituir os sprites/sons.

---

## 7. Roteiro de Implementação Sugerido (Em Fases)

Para garantir uma entrega sólida e testável, execute o desenvolvimento nesta ordem:

1. **Fase 1 — Core e Persistência:** Máquina de estados do temporizador em Rust (Foco, Pausa Curta, Pausa Longa, Eye Break, Stretch Break), configurações editáveis e banco SQLite local.
2. **Fase 2 — Integração com o SO:** Ícone dinâmico na bandeja com arco de progresso, minimizar/fechar para bandeja, atalhos globais e motor de áudio (alertas customizados + ticks independentes).
3. **Fase 3 — Detecção Inteligente:** Monitoramento de inatividade/bloqueio de tela, detecção de tela cheia/apresentações/Do Not Disturb e respeito às preferências de tema e animações reduzidas do sistema.
4. **Fase 4 — Interface, Overlay e Pets:** Janela principal, modo compacto, overlay em tela cheia com *backdrop blur* (com Snooze/Skip/Esc) e integração das animações de **Tina** e **Kim** (repouso, brincando, caçando mariposa, 3 passos de alongamento).
5. **Fase 5 — Estatísticas e Empacotamento:** Tela de histórico (diário, semanal, all-time), gráficos, heatmap de 52 semanas, documentação (`README.md` + `docs/SPECIFICATION.md`) e configuração de build para **Linux AppImage** e **Windows**.

---

## 8. Critérios de Aceitação (Checklist de Validação)

* [ ] O usuário consegue escolher entre Tina, Kim ou ambas, mantendo a proporção física correta (Tina menor/anã, pelo longo; Kim tamanho normal, pelo curto).
* [ ] Durante o foco, as pets permanecem em repouso; durante a pausa, o fundo é levemente desfocado e as pets interagem/alongam.
* [ ] *Eye break* (20s / 20min) exibe a pet caçando uma mariposa; *Stretch break* (5min / 50min) executa os 3 alongamentos com tempo para leitura.
* [ ] Ambas as pausas ergonômicas podem ser desligadas, renomeadas e ajustadas de 1 a 240 minutos.
* [ ] Nenhuma pausa é forçada: Snooze (5 min, até 3x), Skip e `Esc` funcionam imediatamente.
* [ ] Tempo ocioso ou com tela bloqueada não avança o trabalho nem os timers de pausa.
* [ ] Overlay não aparece durante modo Não Perturbe, apresentações ou aplicativos em tela cheia.
* [ ] Ícone da bandeja atualiza o arco de progresso em tempo real conforme o estado do timer.
* [ ] O aplicativo não gera nenhum tráfego de rede e salva todas as estatísticas (incluindo heatmap de 52 semanas) localmente.
* [ ] Projeto pronto para publicação no GitHub, com builds configurados para Linux (AppImage) e Windows.
