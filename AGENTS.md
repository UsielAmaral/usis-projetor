# USIS Projetor: guia para agentes de IA

Leia este arquivo antes de mexer no projeto. Vale para qualquer agente (Claude, Codex, Gemini, Cursor…).
Caminhos relativos à raiz do repositório git (pasta `libre-mp`).
Estado do momento e próximos passos: `../HANDOFF.md`.

## O que é

App Linux que faz um projetor Epson em rede virar **segundo monitor**, como por cabo HDMI. Não é gerenciador de apresentações. Alvo: GNOME em Wayland, no Zorin OS 18 e no Ubuntu.

## Regras

- Converse em português do Brasil, com respostas curtas. Código e comentários seguem o estilo existente (inglês).
- Mudança mínima: só o pedido.
- **Pergunte antes de commit, push, PR ou publicação.** O `origin` é o repositório público do usuário (`UsielAmaral/usis-projetor`). **Todo push na `main` que mexa em algo além de `.md` e `docs/` publica uma versão nova para todos.**
- **Nunca caia para espelhamento** se o segundo monitor falhar: isso exporia a tela particular no telão. Mostre erro.
- Não use as marcas Epson ou iProjection no nome do app. Mantenha o aviso de não afiliação e o crédito ao LibreMP (MIT).
- Avise o usuário antes de testar: o teste cria um monitor na tela dele.
- Não clique na janela de permissão do GNOME pelo usuário.

## Tecnologias

| Parte | Recurso |
|---|---|
| Motor | Rust (testado com 1.93) |
| Janela | Tauri 2.10 + React 19 + TypeScript 5.8 + Vite 7 |
| Segundo monitor | xdg-desktop-portal ScreenCast, fonte VIRTUAL (`types = 4`), via zbus |
| Captura | PipeWire; `vendor/libspa` é cópia corrigida para versões antigas |
| Vídeo | JPEG em blocos, libjpeg-turbo (exige NASM e CMake) |
| Rede | TCP 3620 (controle), TCP 3621 (vídeo), UDP 3629 e 3620 (descoberta) |

Foi desenvolvido com o Claude Code sobre o LibreMP (commit base `1a50965`), no ramo `segundo-monitor`.

## Mapa do código

| Para mexer em | Arquivo |
|---|---|
| Tela, textos e fluxo de conexão | `frontend/src/App.tsx` |
| Janelas de IP, código, Sobre e atualização | `frontend/src/components/` |
| Comparação de versão e download da nova | `frontend/src/update.ts` |
| Aparência | `frontend/src/index.css` |
| Ponte tela-motor e descoberta na rede (`discover_projectors`) | `frontend/src-tauri/src/lib.rs` |
| Nome, tamanho da janela, pacote | `frontend/src-tauri/tauri.conf.json` e `tauri.linux.conf.json` |
| Monitor virtual e seu tamanho (`VIRTUAL_SIZE`) | `core/src/screencast.rs` |
| Margens e proporção (`VISIBLE`, `PIXEL_ASPECT`, `fit_rect`) | `core/src/capture.rs` |
| Ciclo de transmissão e reconexão | `core/src/session.rs` |
| Protocolo Epson | `core/src/protocol.rs` |
| Projetor em uso, ficar conectado sem projetar e lista de computadores | `core/src/users.rs` |
| Projetores salvos | `core/src/config.rs` |
| Linha de comando | `cli/src/main.rs` |

Os dois `tauri*.json` repetem a definição da janela: altere ambos. No Linux vale o segundo.

Protocolo em detalhe: `docs/NOTES.md`, seções "EasyMP protocol" e "Video frames". `docs/` veio do LibreMP; o que fala da tela antiga (QR, Wi-Fi, `ui-audit.md`) não vale mais.

## Como funciona

1. A tela chama `discover_projectors` a cada 12 s: broadcast UDP, mais pergunta direta a cada endereço da /24 local e aos IPs salvos (para redes que bloqueiam broadcast), 2 s de espera.
   Quem não responde por UDP (caso do X39) é achado pela porta TCP 3620: o app tenta abri-la em cada um desses endereços e pede o nome por registro, sem login (`users::name_at`).
   Depois pergunta a cada projetor achado ou salvo se está em uso (`projector_in_use`: só registro, sem login).
2. Conectar chama `probe_projector` (a porta 3620 responde?) e `join_projector` (`users::stay`): entra **sem projetar**, mantém a sessão com `0x000A` a cada 5 s e manda a lista de computadores (`joined`).
   Projetar e Parar chamam `set_showing`; `session::run_joined` alterna entre só conectado e transmitindo, sem desconectar na tela.
3. Ao clicar em Projetar, `session::open_grabber` chama `capture::extend_grabber`, que pede o monitor virtual ao portal. Na 1ª vez o GNOME pergunta; o token fica em `~/.config/libremp/screencast_token_extend`.
4. `protocol.rs` registra, faz login e abre os canais; `session.rs` envia só o que mudou, e o quadro inteiro a cada 1 s.
5. O motor avisa a tela por `cast-event` (joined, show_failed, sharing, connecting, casting, reconnecting) e `cast-end`.
6. Desconectar envia a despedida (`0x0104`), para o projetor não congelar no último quadro.

Os erros do motor têm 4 tipos (`capture`, `not_wayland`, `rejected`, `unreachable`); a tela traduz cada um em `FAIL_TEXT`, no `App.tsx`. O texto original só aparece no console.

## Compilar e testar

Dependências de sistema: ver `README.md`. Compilar a janela leva 21 min do zero e 2 min depois (PC com i3): rode em segundo plano.

```bash
cd frontend && npm ci && npm run tauri build -- --no-bundle
```

Verificação rápida da tela, em segundos:

```bash
cd frontend && npx tsc --noEmit
```

Testes do motor (usam as portas 3620/3621, então feche o projetor simulado antes):

```bash
cargo test --workspace
```

### Projetor simulado

`../ferramentas/fake.py` (fora do git) finge um projetor em 127.0.0.1 chamado `MOCKPROJ` e responde à descoberta. Passe onde gravar o vídeo recebido:

```bash
python3 -I ../ferramentas/fake.py /tmp/video.bin
```

Com `ocupado` no fim do comando, ele finge que outro computador (`SALA1`) já está transmitindo; com `movimento`, a lista muda sozinha a cada 8 s; com `toma`, `SALA1` toma a tela 10 s depois de você projetar. `LIBREMP_DUMP_LIST=1` faz o app gravar no log a lista crua do projetor.

Em outro terminal, abra `frontend/src-tauri/target/release/libremp-app` e conecte e clique em Projetar. Certo quando:
- o simulador imprime `streaming` e, ao parar, `goodbye True`;
- o monitor `Meta-0` surge e some (Configurações > Telas);
- ao terminar, o `MOCKPROJ` foi esquecido na lista.

Pela linha de comando: `../ferramentas/teste.sh` (exige `cargo build --release` antes; ainda não rodou nesse lugar).

Não há `gnome-screenshot` nem WebDriver no PC. A tela foi testada por acessibilidade: `gi.repository.Atspi` lista e aciona os botões. Os avisos `impl_GetText` que surgem no log vêm desse teste e podem ser ignorados.

## Publicar versões

`.github/workflows/release.yml`: push na `main` testa, gera `.deb` e AppImage e publica a versão mais recente. O número é o `major.minor` de `tauri.conf.json` mais o número da execução. Não mude os nomes dos arquivos publicados nem o formato da tag (`v0.3.12`): o README e `frontend/src/update.ts` dependem deles.

Ao abrir, o app compara a versão instalada com a última do GitHub e, se houver mais nova, mostra **Atualizar** no rodapé; o botão baixa o `.deb` ou o AppImage pelo navegador. Sem internet, não mostra nada. A versão exibida vem de `tauri.conf.json`: não gere pacote local com número menor que o publicado, ou o app oferecerá uma versão mais antiga como nova.

`scripts/finish-appimage.sh` tira do AppImage a libpipewire e a libwayland, que precisam vir do sistema; sem isso, não transmite fora do Debian/Ubuntu. O README só traz instalação por interface gráfica, sem terminal (exigência do usuário).

`ci.yml` (testes em várias distros, Windows e Mac, herdado do LibreMP) só roda à mão.

## Decisões já tomadas

- Base LibreMP, em vez de começar do zero: o protocolo já estava decifrado.
- Miracast/GNOME Network Displays e emulador Android: descartados pelo usuário.
- Tela mínima, sempre em segundo monitor. Wi-Fi direto, QR e ajustes saíram da tela, mas os comandos seguem em `lib.rs`.
- Nome **USIS Projetor**, identificador `br.ia.usis.projetor`. Binário (`libremp-app`), pasta `~/.config/libremp` e as mensagens de `scripts/install-linux.sh` ainda têm o nome antigo. O ícone é próprio: edite `icons/icon.svg` e gere o resto com `npx tauri icon`.

## Armadilhas

- **Sessão X11:** o GDM pode entrar em Xorg (visto no Dell com NVIDIA). O portal até anuncia o tipo VIRTUAL, mas o app recusa com `not_wayland` e orienta trocar a sessão no login.
- **Quadros pretos piscando:** o GNOME manda buffers sem imagem. Já são ignorados em `screencast.rs`; não remova.
- **Sessão Wayland "ok" sem imagem:** use o fd de `OpenPipeWireRemote` e mantenha a conexão zbus viva.
- **Resolução de envio:** o monitor virtual é sempre 1920x1080 (exigência do usuário: nunca menos). O quadro enviado é sempre 1024x768, confirmado no Epson X39 da igreja (em outro modelo, 1280x800 deu tela vazia). A opção Full HD foi removida a pedido do usuário. O log mostra `Sending LxA` e o que o projetor diz aceitar: `Capabilities: frame`.
- **`VISIBLE` e `PIXEL_ASPECT`:** `PIXEL_ASPECT` é `(1, 1)` desde 23/12/2026, porque o X39 (nativo 4:3) esticava a imagem na vertical com o `(4, 3)` herdado do LibreMP; agora a tela 16:9 sai com faixas pretas em cima e embaixo. `VISIBLE` (margem de 5,5%) ainda é a medida de outro projetor. Imagem cortada, com borda ou esticada: comece por eles. Há teste que confere `fit_rect`.
- **Pedido de permissão aberto:** o Ctrl+C da linha de comando não funciona, e cancelar na janela só termina depois da resposta.
- **Ordem dos monitores:** ao conectar, o GNOME pode inverter os monitores físicos. Sem solução.
- **Binário:** compilado no Ubuntu 26.04 pode não abrir no Zorin 18 (base 24.04). Compile lá.

## Situação dos testes

| Item | Situação |
|---|---|
| Projetor simulado, Ubuntu 26.04, GNOME 50 | Funciona |
| Projetor Epson X39 real, Zorin OS 18.1 (antes da remoção do Full HD) | Funciona |
| Após remover o Full HD, Zorin OS 18.1: `cargo test`, `.deb` gerado, app abre | Funciona |
| Versão sem Full HD (0.3.0) transmitindo ao X39 real, Zorin OS 18.1 em Wayland, 20 min de filme | Funciona |
| AppImage: abre no Zorin OS 18.1 | Funciona |
| AppImage transmitindo, e em outras distros | **Não testado** |
| Código de 4 números | **Não testado** |
| Proporção com `PIXEL_ASPECT (1, 1)`, no X39 | Funciona |
| Aviso "Em uso" e lista de conectados: simulador; selo também no X39 real ocupado | Funciona |
| "Conectar mesmo assim", no X39 | **Não testado** |
| Busca por /24, no X39 | **Não achou** o projetor em 27/12; ele só aparece por já estar salvo |
| Busca pela porta TCP 3620 (`name_at`): teste do motor | Funciona |
| Busca pela porta TCP 3620, app instalado (0.3.3) em dois notebooks (relato do usuário) | Funciona |
| `0x0108` só uma vez, mais o envio a cada 30 s: X39 real, 2 min 40 s | Funciona |
| `0x0108` sem o envio de 30 s, X39 real | **Falha**: o projetor fecha a sessão em cerca de 60 s |
| Conectado sem projetar, só com `0x000A` a cada 5 s: X39 real livre, 130 s (sem ele, cai em 61 s) | Funciona |
| Conectar sem projetar, com lista ao vivo: simulador | Funciona |
| Conectar sem projetar, no X39 livre: 2 min 17 s, saída normal; o telão troca o QR de espera por preto | Funciona |
| Projetar, parar e projetar de novo, sem desconectar: simulador | Funciona |
| Transmitir só com `0x000A` a cada 5 s e um único `0x0108`: X39 real, 1 min 40 s | Funciona |
| Projetar na mesma sessão em que se conectou, e parar: X39 real | Funciona |
| Dois PCs no X39: conectar sem afetar o outro, tomar a tela, perder a tela sem disputa, parar sem afetar o outro | Funciona |
| Parar sozinho quando outro PC toma a tela: simulador e X39 real | Funciona |
| Instalação do pacote `.deb` e `scripts/install-linux.sh` após as mudanças | **Não testado** |

Teste em campo: `docs/TESTE-IGREJA.md`. Se houver resultados preenchidos lá, parta deles.

## Ao terminar

Atualize `../HANDOFF.md` (estado e próximos passos) e, se algo mudou, este arquivo.
