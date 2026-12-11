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
| Janelas de IP e de código | `frontend/src/components/` |
| Aparência | `frontend/src/index.css` |
| Ponte tela-motor e descoberta na rede (`discover_projectors`) | `frontend/src-tauri/src/lib.rs` |
| Nome, tamanho da janela, pacote | `frontend/src-tauri/tauri.conf.json` e `tauri.linux.conf.json` |
| Monitor virtual e seu tamanho (`VIRTUAL_SIZE`) | `core/src/screencast.rs` |
| Margens e proporção (`VISIBLE`, `PIXEL_ASPECT`, `fit_rect`) | `core/src/capture.rs` |
| Ciclo de transmissão e reconexão | `core/src/session.rs` |
| Protocolo Epson | `core/src/protocol.rs` |
| Projetores salvos | `core/src/config.rs` |
| Linha de comando | `cli/src/main.rs` |

Os dois `tauri*.json` repetem a definição da janela: altere ambos. No Linux vale o segundo.

Protocolo em detalhe: `docs/NOTES.md`, seções "EasyMP protocol" e "Video frames". `docs/` veio do LibreMP; o que fala da tela antiga (QR, Wi-Fi, `ui-audit.md`) não vale mais.

## Como funciona

1. A tela chama `discover_projectors` a cada 12 s: broadcast UDP, 2 s de espera.
2. Conectar chama `probe_projector` (a porta 3620 responde?) e depois `start_cast` com `extend: true`.
3. `session::run` chama `capture::extend_grabber`, que pede o monitor virtual ao portal. Na 1ª vez o GNOME pergunta; o token fica em `~/.config/libremp/screencast_token_extend`.
4. `protocol.rs` registra, faz login e abre os canais; `session.rs` envia só o que mudou, e o quadro inteiro a cada 1 s.
5. O motor avisa a tela por `cast-event` (sharing, connecting, casting, reconnecting) e `cast-end`.
6. Desconectar envia a despedida (`0x0104`), para o projetor não congelar no último quadro.

Os erros do motor têm 3 tipos (`capture`, `rejected`, `unreachable`); a tela traduz cada um em `FAIL_TEXT`, no `App.tsx`. O texto original só aparece no console.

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

Em outro terminal, abra `frontend/src-tauri/target/release/libremp-app` e conecte. Certo quando:
- o simulador imprime `streaming` e, ao desconectar, `goodbye True`;
- o monitor `Meta-0` surge e some (Configurações > Telas);
- ao terminar, o `MOCKPROJ` foi esquecido na lista.

Pela linha de comando: `../ferramentas/teste.sh` (exige `cargo build --release` antes; ainda não rodou nesse lugar).

Não há `gnome-screenshot` nem WebDriver no PC. A tela foi testada por acessibilidade: `gi.repository.Atspi` lista e aciona os botões. Os avisos `impl_GetText` que surgem no log vêm desse teste e podem ser ignorados.

## Publicar versões

`.github/workflows/release.yml`: push na `main` testa, gera `.deb` e AppImage e publica a versão mais recente. O número é o `major.minor` de `tauri.conf.json` mais o número da execução. Não mude os nomes dos arquivos publicados: o README aponta para eles.

`scripts/finish-appimage.sh` tira do AppImage a libpipewire e a libwayland, que precisam vir do sistema; sem isso, não transmite fora do Debian/Ubuntu. O README só traz instalação por interface gráfica, sem terminal (exigência do usuário).

`ci.yml` (testes em várias distros, Windows e Mac, herdado do LibreMP) só roda à mão.

## Decisões já tomadas

- Base LibreMP, em vez de começar do zero: o protocolo já estava decifrado.
- Miracast/GNOME Network Displays e emulador Android: descartados pelo usuário.
- Tela mínima, sempre em segundo monitor. Wi-Fi direto, QR e ajustes saíram da tela, mas os comandos seguem em `lib.rs`.
- Nome **USIS Projetor**, identificador `br.ia.usis.projetor`. Binário (`libremp-app`), pasta `~/.config/libremp` e as mensagens de `scripts/install-linux.sh` ainda têm o nome antigo. O ícone é próprio: edite `icons/icon.svg` e gere o resto com `npx tauri icon`.

## Armadilhas

- **Quadros pretos piscando:** o GNOME manda buffers sem imagem. Já são ignorados em `screencast.rs`; não remova.
- **Sessão Wayland "ok" sem imagem:** use o fd de `OpenPipeWireRemote` e mantenha a conexão zbus viva.
- **Resolução de envio:** o monitor virtual é sempre 1920x1080 (exigência do usuário: nunca menos). O quadro enviado é sempre 1024x768, confirmado no Epson X39 da igreja (em outro modelo, 1280x800 deu tela vazia). A opção Full HD foi removida a pedido do usuário. O log mostra `Sending LxA` e o que o projetor diz aceitar: `Capabilities: frame`.
- **`VISIBLE` e `PIXEL_ASPECT`** foram medidos em outro projetor. Imagem cortada, com borda ou esticada: comece por eles. Há teste que confere `fit_rect`.
- **Pedido de permissão aberto:** o Ctrl+C da linha de comando não funciona, e cancelar na janela só termina depois da resposta.
- **Ordem dos monitores:** ao conectar, o GNOME pode inverter os monitores físicos. Sem solução.
- **Binário:** compilado no Ubuntu 26.04 pode não abrir no Zorin 18 (base 24.04). Compile lá.

## Situação dos testes

| Item | Situação |
|---|---|
| Projetor simulado, Ubuntu 26.04, GNOME 50 | Funciona |
| Projetor Epson X39 real, Zorin OS 18.1 (antes da remoção do Full HD) | Funciona |
| Após remover o Full HD, Zorin OS 18.1: `cargo test`, `.deb` gerado, app abre | Funciona |
| Versão sem Full HD transmitindo (simulado ou real) | **Não testado** |
| AppImage: abre no Zorin OS 18.1 | Funciona |
| AppImage transmitindo, e em outras distros | **Não testado** |
| Código de 4 números | **Não testado** |
| Instalação do pacote `.deb` e `scripts/install-linux.sh` após as mudanças | **Não testado** |

Teste em campo: `docs/TESTE-IGREJA.md`. Se houver resultados preenchidos lá, parta deles.

## Ao terminar

Atualize `../HANDOFF.md` (estado e próximos passos) e, se algo mudou, este arquivo.
