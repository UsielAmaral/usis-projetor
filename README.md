# USIS Projetor

Use um projetor Epson em rede como **segundo monitor** no Linux, sem cabo HDMI.

O aplicativo encontra o projetor na rede, conecta e cria um monitor virtual. Você arrasta janelas para ele como faria com um monitor ligado por cabo. Ao desconectar, o monitor some.

## Semelhança com o Epson iProjection

O iProjection é o aplicativo oficial da Epson para projetar pela rede. O USIS Projetor foi criado para oferecer no Linux a função principal dele, que é enviar a imagem do computador ao projetor, e usa o mesmo protocolo de rede (EasyMP).

Ele não é uma cópia do iProjection nem usa código da Epson. Recursos como controle por moderador, vários computadores na mesma tela e anotações não existem aqui.

> **Aviso:** projeto independente, sem vínculo, patrocínio ou aprovação da Epson. "Epson", "iProjection" e "EasyMP" pertencem aos seus donos e são citados só para indicar compatibilidade.

## O que ele faz

- Lista os projetores encontrados na rede.
- Conecta e desconecta com um clique.
- Aceita o IP digitado, quando o projetor não aparece na lista.
- Aceita o código de 4 números que alguns projetores pedem.
- Lembra os projetores já usados.
- Se o segundo monitor não puder ser criado, mostra um erro. Nunca espelha sua tela principal no lugar dele.

## Instalar

**[Baixar o instalador (.deb)](https://github.com/UsielAmaral/usis-projetor/releases/latest/download/usis-projetor_amd64.deb)** para Ubuntu 24.04 ou Zorin OS 18, 64 bits. Há também as [outras versões](https://github.com/UsielAmaral/usis-projetor/releases).

Na pasta onde o arquivo foi salvo, rode:

```bash
sudo apt install ./usis-projetor_amd64.deb
```

Depois, abra **USIS Projetor** no menu de aplicativos.

## Como usar

1. Ligue o projetor e deixe-o na mesma rede do computador.
2. Abra o USIS Projetor e clique em **Conectar**.
3. Se o sistema perguntar, clique em **Compartilhar**.
4. Arraste para o novo monitor o que quiser projetar.
5. Para terminar, clique em **Desconectar**.

## Requisitos

- Linux com GNOME em Wayland (o alvo é Ubuntu e Zorin OS 18).
- PipeWire e xdg-desktop-portal, que já vêm nesses sistemas.
- Projetor Epson com projeção pela rede (EasyMP/iProjection).

## Situação atual

Testado em um **projetor Epson X39 real** com o Zorin OS 18.1, e no Ubuntu 26.04 (GNOME 50) com um projetor simulado.

Limitações conhecidas:

- O segundo monitor tem 1920x1080, mas a imagem chega ao projetor em 1024x768.
- Não transmite som.
- As margens e a proporção da imagem podem precisar de ajuste conforme o modelo.
- Ao conectar, o GNOME pode trocar a ordem dos monitores físicos. Volta ao normal ao desconectar.

## Compilar

No Ubuntu, instale as dependências:

```bash
sudo apt install build-essential cmake nasm pkg-config libclang-dev nodejs npm rustc cargo \
  libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libssl-dev libpipewire-0.3-dev \
  libxcb1-dev libxcb-shm0-dev libxcb-randr0-dev libxcb-xfixes0-dev libegl-dev libgbm-dev libwayland-dev
```

Em sistemas baseados no Ubuntu 24.04, como o Zorin OS 18, o Rust e o Node.js do apt são antigos: use o [rustup](https://rustup.rs) e o Node.js 22.

Na pasta `frontend`, instale os pacotes e compile:

```bash
npm ci
```

```bash
npm run tauri build -- --no-bundle
```

O programa fica em `frontend/src-tauri/target/release/libremp-app`.

## Créditos e licença

Baseado no [LibreMP](https://github.com/MuazTPM-YT/libre-mp), de Muaz Ismail Mohammed, que decifrou o protocolo e criou o motor de transmissão. A USIS acrescentou o segundo monitor e a interface em português.

Licença MIT. Veja [LICENSE](LICENSE).
