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

| Seu sistema | Baixe |
|---|---|
| Ubuntu 24.04 e Zorin OS 18, ou mais novos | **[Instalador .deb](https://github.com/UsielAmaral/usis-projetor/releases/latest/download/usis-projetor_amd64.deb)** |
| Outras distribuições (Fedora, Debian 13, Arch, openSUSE…) | **[AppImage](https://github.com/UsielAmaral/usis-projetor/releases/latest/download/usis-projetor_x86_64.AppImage)** |

Os links baixam sempre a versão mais recente, para computadores de 64 bits (Intel ou AMD).

### Ubuntu e Zorin OS (.deb)

1. Baixe o **Instalador .deb**.
2. Abra a pasta **Downloads** e dê dois cliques no arquivo.
3. Clique em **Instalar** e digite sua senha.
4. Abra **USIS Projetor** no menu de aplicativos.

Se o arquivo abrir em outro programa, clique nele com o botão direito, escolha **Abrir com** e selecione a loja de programas.

### Outras distribuições (AppImage)

Sugerimos o **Gear Lever**, um programa gratuito que instala AppImages e os coloca no menu.

1. Abra a loja de programas do seu sistema, procure por **Gear Lever** e instale. Se não encontrar, use a [página dele no Flathub](https://flathub.org/apps/it.mijorus.gearlever).
2. Baixe o **AppImage** do USIS Projetor.
3. Na pasta **Downloads**, clique no arquivo com o botão direito, escolha **Abrir com** e depois **Gear Lever**.
4. Clique em **Desbloquear** e depois em **Mover para o menu das aplicações**.
5. Abra **USIS Projetor** no menu de aplicativos.

### Desinstalar

- **.deb:** abra a loja de programas, procure **USIS Projetor** entre os instalados e clique em remover.
- **AppImage:** abra o Gear Lever, escolha **USIS Projetor** e clique em remover.

## Como usar

1. Ligue o projetor e deixe-o na mesma rede do computador.
2. Abra o USIS Projetor e clique em **Conectar**.
3. Se o sistema perguntar, clique em **Compartilhar**.
4. Arraste para o novo monitor o que quiser projetar.
5. Para terminar, clique em **Desconectar**.

## Requisitos

- Linux com GNOME em Wayland (testado no Ubuntu e no Zorin OS 18).
- PipeWire e xdg-desktop-portal, que já vêm nesses sistemas.
- Projetor Epson com projeção pela rede (EasyMP/iProjection).

## Situação atual

Testado em um **projetor Epson X39 real** com o Zorin OS 18.1, e no Ubuntu 26.04 (GNOME 50) com um projetor simulado.

Limitações conhecidas:

- O segundo monitor tem 1920x1080, mas a imagem chega ao projetor em 1024x768.
- Não transmite som.
- As margens e a proporção da imagem podem precisar de ajuste conforme o modelo.
- Ao conectar, o GNOME pode trocar a ordem dos monitores físicos. Volta ao normal ao desconectar.

Para compilar o programa, veja [docs/COMPILAR.md](docs/COMPILAR.md).

## Créditos e licença

Baseado no [LibreMP](https://github.com/MuazTPM-YT/libre-mp), de Muaz Ismail Mohammed, que decifrou o protocolo e criou o motor de transmissão. A USIS acrescentou o segundo monitor e a interface em português.

Licença MIT. Veja [LICENSE](LICENSE).
