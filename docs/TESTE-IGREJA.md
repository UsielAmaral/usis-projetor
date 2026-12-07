# Teste no projetor da igreja

Preencha e entregue este arquivo, com o log e as fotos, ao agente de IA que for fazer os ajustes.

## Antes de ir

- [ ] O programa **abre no notebook que vai à igreja**. Se for o Zorin, compile nele antes: precisa de internet e demora.
- [ ] A sessão é Wayland: o comando abaixo deve responder `wayland`.

```bash
echo $XDG_SESSION_TYPE
```

- [ ] Teste fora do horário de culto, com o iProjection do Windows de reserva.

## Na igreja

1. Ligue o notebook na mesma rede do projetor, de preferência por cabo.
2. Abra o programa pelo terminal, na pasta do projeto (`libre-mp`), para gravar o log:

```bash
./frontend/src-tauri/target/release/libremp-app 2>&1 | tee ~/usis-projetor.log
```

3. Se o projetor aparecer, clique em **Conectar**. Se não, use **Digitar IP** (está no menu de rede do projetor).
4. Se o sistema perguntar, clique em **Compartilhar**.
5. Arraste uma janela para o segundo monitor.
6. Teste nesta ordem: texto, foto, vídeo e 10 minutos parado.
7. Clique em **Desconectar**, espere e conecte de novo.
8. Só depois, teste o Full HD: desconecte, ligue **Full HD (experimental)**, conecte e repita texto, foto e vídeo. Se o telão ficar vazio ou a conexão cair, desconecte, desligue a opção e siga no modo normal.

## Resultados

- Data:
- Notebook e sistema:
- Modelo do projetor:
- IP do projetor:
- Cabo ou Wi-Fi:
- Linha `Capabilities: frame` do log (diz a resolução que o projetor aceita):

| Teste | Sim/Não | Observação |
|---|---|---|
| Apareceu na lista? | | |
| Conectou? | | |
| Pediu código de 4 números? | | |
| O segundo monitor surgiu? | | |
| A imagem apareceu no telão? | | |
| As bordas aparecem inteiras? | | |
| A proporção está certa (círculo redondo)? | | |
| O texto está legível? | | |
| O vídeo ficou fluido? | | |
| Aguentou 10 minutos? | | |
| Desconectou sem congelar a imagem? | | |
| Conectou pela segunda vez? | | |
| Full HD: a imagem apareceu? | | |
| Full HD: ficou mais nítida? | | |
| Full HD: o vídeo ficou fluido? | | |

Mensagem de erro, se houve:

## Se algo falhar

| Problema | Faça na hora | Onde o agente deve olhar |
|---|---|---|
| Não aparece na lista | Use Digitar IP e anote se conectou | `discover_projectors` em `frontend/src-tauri/src/lib.rs` |
| "Não respondeu" | Rode `ping` no IP e veja se o iProjection conecta | rede, ou `core/src/protocol.rs` |
| "Recusou a conexão" | Feche o iProjection em outros aparelhos | login em `core/src/protocol.rs` |
| "O segundo monitor não foi criado" | Guarde o log | `core/src/screencast.rs` |
| Conecta e cai, ou telão vazio | Guarde o log | `core/src/protocol.rs`, `docs/NOTES.md` |
| Cortada, com borda ou esticada | Fotografe o telão | `VISIBLE` e `PIXEL_ASPECT` em `core/src/capture.rs` |
| Partes velhas ou quebradas | Feche e abra com `LIBREMP_FULL_FRAMES=1` antes do comando | `core/src/session.rs` |

O que mais ajuda: o arquivo `~/usis-projetor.log`, uma foto do telão e o modelo do projetor.
