# Especificação de Projeto: Parlo Player — Cliente Desktop Subsonic / OpenSubsonic

> **Objetivo deste Documento (Contexto para IA e Desenvolvimento):**
>
> Este arquivo é a **Fonte Única da Verdade (Single Source of Truth)** para o desenvolvimento do **Parlo Player**, um aplicativo desktop (Windows e Linux) de streaming de música compatível com a API Subsonic / OpenSubsonic. O servidor alvo é o **Navidrome** (e, no futuro, um servidor próprio do autor compatível com a mesma API).
>
> Sempre que este documento for fornecido como contexto, todas as decisões de interface (UI), experiência do usuário (UX), fluxos de navegação, regras de reprodução, integrações de API e tecnologias abaixo devem ser estritamente respeitadas.

**Última atualização:** 04/11/2026

---

## 0. Como usar este documento

* Cada seção é **decidida**, salvo quando marcada como `[Proposta]` ou listada em **Itens em aberto** (Seção 15).
* Decisões não devem ser reabertas sem motivo novo. O histórico está no **Registro de decisões** (Seção 16).
* O que não está neste documento **não deve ser inventado**. Funções fora do escopo da versão atual estão na Seção 14.

---

## 1. Visão Geral e Filosofia de Design (Benchmarking)

O projeto nasce da análise prática de vários players, extraindo os pontos fortes de cada um:

1. **Swing Music (Referência Principal de Estética):**
   * **O que herdamos:** fundo preto puro, interface em preto e branco, cantos arredondados em capas, cards, botões e linhas selecionadas, tipografia limpa com títulos de página grandes em negrito, cor de destaque usada só em detalhes pequenos (ex.: rótulo do tipo do item acima do título). Também herdamos a estrutura da página **Favoritos**, da página de **resultados de busca**, da tela de **Contas** e o encaixe da **capa expandida** na base da barra lateral.
   * **Alcance:** o Swing Music define o visual. A estrutura descrita neste documento (sidebar, Player Bar, Tocando Agora) prevalece.

2. **YouTube Music Desktop App (Referência de Estrutura):**
   * **O que herdamos:** estrutura da barra lateral fixa (navegação no topo + playlists roláveis embaixo), tela expansível "Tocando Agora" (capa grande à esquerda + abas à direita), página de artista com banner largo, lógica de "melhor resultado" na busca, salvar a fila/mix como playlist, botões de controle na miniatura da barra de tarefas do Windows.
   * **O que descartamos:** a barra de reprodução inferior original (capa flutuando de forma desconexa e informações soltas no meio da barra).

3. **Sonixd (Referência de Estrutura Espacial):**
   * **O que herdamos:** cabeçalho das páginas de Álbum/Playlist (capa à esquerda sobre fundo com *blur*, metadados e barra de ações), anatomia da barra de reprodução inferior (capa ancorada à esquerda, transporte e progresso centralizados) e a capa que alterna entre a Player Bar e a barra lateral.
   * **O que descartamos:** avaliação de 5 estrelas, itens de menu desnecessários (Pastas, Gêneros, Rádios) e o estilo datado dos ícones secundários.

4. **Symfonium (Referência de Usabilidade):** app Android favorito do autor. Referência de interface amigável e de **personalização profunda da aparência**.

5. **Feishin e Supersonic (Referências Secundárias):** densidade de tabelas, filtros e recursos de API. Do Feishin herdamos o **indicador da faixa atual** na tracklist (cor de destaque + ícone de play/pause no lugar do número).

---

## 1.1. Identidade Visual

* **Logo:** uma clave estilizada em branco, com a haste subindo em índigo e terminando num círculo, como uma nota musical.
* **Versões:** símbolo sozinho (ícone do app, barra lateral) e símbolo + nome "PARLO PLAYER" em serifa (tela de login, Sobre, instalador).
* **Arquivos:** `assets/logo/` com as versões com fundo preto e sem fundo (`-SF`), de símbolo e de símbolo + nome. Os ícones do app (desktop em `src-tauri/icons/`, Android em `mipmap-*`) usam o símbolo sobre fundo preto.
* **Paleta base:**

| Uso | Cor | Contraste |
| --- | --- | --- |
| Fundo do app | `#000000` (preto puro) | — |
| Texto principal | `#FFFFFF` | 21:1 sobre o preto |
| **Destaque (fundos):** pílulas, rótulos, botões ativos | `#3E4095` (índigo do logo) | texto branco sobre ele: 8,9:1 |
| **Destaque (texto e ícones)** sobre o preto: faixa atual, rótulos de tipo | `#8183CB` (mesmo matiz, mais claro) | 6,0:1 sobre o preto |

  * O índigo do logo **nunca** é usado como cor de texto sobre o preto (contraste de só 2,4:1).
* **Ícone na bandeja:** versão simplificada, só as claves em branco sobre fundo transparente, para ficar legível em 16 px.
* **Tipografia:** a serifa fica só no logotipo; a interface continua em sans-serif limpa, no estilo Swing Music.
* **Barra lateral:** o símbolo aparece no topo, junto ao nome do app, como no Swing Music.

---

## 2. Princípios do Produto

* **O servidor é a fonte da verdade.** Tudo o que o usuário cria ou marca é salvo no servidor e fica sincronizado com qualquer app Subsonic (Symfonium, Feishin etc.):
  * Favoritos: `star` / `unstar`.
  * Playlists manuais, mixes salvos, recaps e playlists vivas: playlists no servidor (`createPlaylist` / `updatePlaylist`).
  * Fila e posição atual: `savePlayQueue` / `getPlayQueue`.
  * Reproduções: `scrobble` com `submission=true`.
* **Fica só no computador:** downloads, cache de metadados e capas, histórico detalhado de reproduções por data e preferências visuais.
* **Leve e integrado ao sistema:** baixo consumo de memória, controles de mídia do sistema, bandeja, atalhos.

---

## 3. Stack e Arquitetura

| Camada | Tecnologia |
| --- | --- |
| Framework desktop | **Tauri 2** |
| Interface | **Svelte** + TypeScript, HTML/CSS |
| Backend | **Rust** |
| Motor de áudio | **libmpv** (no backend Rust) |
| Controles de mídia do sistema | crate **`souvlaki`** (MPRIS no Linux, SMTC no Windows) |
| Banco local | **SQLite** |
| Senha | Cofre do sistema (Gerenciador de Credenciais no Windows, Secret Service no Linux) |
| Áudio no Android | **Media3 / ExoPlayer** (Kotlin, num plugin Tauri), com `MediaSessionService` |
| Senha no Android | **Android Keystore** (a senha fica cifrada com uma chave que nunca sai do Keystore) |

* O áudio é tocado **pelo backend Rust**, nunca pela tag `<audio>` do webview (evita limitações do WebKitGTK no Linux).
* Botões na miniatura da barra de tarefas do Windows (Thumbnail Toolbar) são implementados no backend Rust via API do Windows.

---

## 4. Arquitetura Global da Janela (App Shell)

A Barra Lateral Esquerda e a Barra de Reprodução Inferior estão **sempre visíveis** em qualquer tela (no celular, o layout muda: Seção 4.5):

```
+-----------------------------------------------------------------------------------+
| [ < ] [ > ]   [ 🔍 Pesquise músicas, álbuns, artistas... ]          [ Perfil/Srv ] | <- Topbar
+------------------+----------------------------------------------------------------+
| [🏠 Início]       |                                                                |
| [❤️ Favoritos]    |                                                                |
| [🎵 Músicas]      |                       VIEWPORT PRINCIPAL                       |
| [💿 Álbuns]       |                                                                |
| [🎤 Artistas]     |                                                                |
| [⬇️ Baixados]     |                                                                |
| [⚙️ Configurações]|                                                                |
| ---------------- |                                                                |
| [ + Nova Playlist]|                                                                |
| ⚡ Recap Out 2026 |                                                                |
| ⚡ Mais escutadas |                                                                |
| 🎵 Playlist User 1|                                                                |
|    (Scroll)      |                                                                |
| [ Capa expandida ]| <- só no modo expandido (Seção 4.3)                            |
+------------------+----------------------------------------------------------------+
| [Capa] Título   [+≡][🔁][🔀]  [ |<  ( PLAY )  >| ]  [❤️][🔊][...]     Título [Capa] | <- Player Bar
|        Álbum             0:25 [======o-----------] 4:00                           |
+-----------------------------------------------------------------------------------+
```

### 4.1. Topbar

* Setas de navegação (voltar/avançar), campo de busca global sempre visível (Seção 6.9) e botão de perfil.
* Atalho **Ctrl+K** foca a busca de qualquer tela.

### 4.2. Barra Lateral Esquerda (Sidebar Persistente)

Dividida em **duas zonas verticais** separadas por uma linha sutil.

#### Zona Superior: Menu de Navegação Principal (Fixo)

Exatamente **7 itens**, nesta ordem:

1. **`Início`** *(Casa)* — Dashboard (Seção 6.1).
2. **`Favoritos`** *(Coração)* — Seção 6.2.
3. **`Músicas`** *(Nota musical)* — Seção 6.3.
4. **`Álbuns`** *(Disco)* — Seção 6.4.
5. **`Artistas`** *(Microfone)* — Seção 6.6.
6. **`Baixados`** *(Seta para baixo)* — Seção 6.8, a biblioteca offline. Sempre disponível, com ou sem conexão. **Oculto na v0.1**; aparece a partir da v0.2, junto com os downloads.
7. **`Configurações`** *(Engrenagem)* — Seção 6.10.

Sem itens de Pastas, Gêneros ou Rádios.

*Comportamento visual:* o item ativo recebe fundo em pílula arredondada em cinza escuro e ícone/texto em branco brilhante.

#### Zona Inferior: Playlists (Automáticas + Manuais)

* **Cabeçalho:** botão em pílula **`+ Nova playlist`**.
* **Lista rolável** (`overflow-y: auto`) com todas as playlists do usuário: manuais, mixes salvos e playlists automáticas (Seção 11).
* Cada item mostra o título e um subtítulo discreto: `⚡ Playlist automática` para as automáticas; autor/nº de faixas para as demais.
* No modo de capa expandida (Seção 4.3), a lista encolhe para dar espaço à capa.

### 4.3. Barra de Reprodução Inferior (Player Bar Híbrida)

Fixa na base da janela (`height` ~80–90px), no visual do Swing Music. Layout **simétrico**, desenhado pelo autor (referência: `docs/referencias/player-bar-desenho.png`, com duas mudanças: textos da próxima faixa alinhados à direita e Volume trocado de lugar com Adicionar à playlist).

```
[capa] Título            [+≡] [⟳] [⤮]   |◁   (▶)   ▷|   [♥] [🔊] [...]                     Título [capa]
       Artista                         0:38 ━━━━━━━━━━ 2:49                          Artista
       Álbum                                                                          Álbum
```

Da esquerda para a direita, cinco zonas:

#### Zona 1: Esquerda — Faixa atual

* **Capa do Álbum** com dois modos, alternados pelo usuário:
  * **Modo compacto (padrão):** miniatura quadrada (~56–64px), cantos arredondados, ancorada na extremidade esquerda. Ao passar o mouse, aparece uma seta **˄**; clicar nela leva ao modo expandido.
  * **Modo expandido:** a capa aparece grande na base da barra lateral, abaixo da lista de playlists, ocupando a largura da sidebar, com cantos arredondados e alinhada às margens (como no Swing Music). Ao passar o mouse, aparece uma seta **˅**; clicar nela devolve a capa à Player Bar.
  * O modo escolhido fica salvo entre sessões.
* **Metadados empilhados**, alinhados à esquerda:
  1. Título (negrito, cor primária, *text-ellipsis*).
  2. Artista (cinza claro, clicável → página do artista).
  3. Álbum (cinza escuro, clicável → página do álbum).

#### Zona 2: Centro-esquerda — Fila

* **Adicionar à playlist** (popover rápido, o mesmo submenu da Seção 8.2).
* **Repetir:** Desativado → Repetir fila/álbum → Repetir uma (ícones distintos; ativo na cor de destaque, com ponto embaixo).
* **Aleatório:** liga/desliga o embaralhamento da fila (Seção 5.4).

#### Zona 3: Centro — Transporte e Progresso

* **Linha superior:** Anterior, **Play/Pause** circular em destaque, Próxima.
* **Linha inferior:** tempo decorrido (`tabular-nums`), barra de progresso interativa (clicar e arrastar), tempo total.

#### Zona 4: Centro-direita — Ações

* **Favoritar** (coração, `star` / `unstar`). Sem 5 estrelas.
* **Volume:** só o ícone na barra (muda conforme o nível: mudo, baixo, alto). Clique = mudo. Passar o mouse sobre o ícone abre um **slider vertical** num popover acima dele, com o valor em %.
* **Menu `...`** (Seção 8).

#### Zona 5: Direita — Próxima faixa

* Espelho da Zona 1: **metadados alinhados à direita** (Título, Artista, Álbum) e a **capa** na extremidade direita, do mesmo tamanho da capa da Zona 1.
* **Sem rótulo.** A direção da barra (da esquerda para a direita, como o progresso) já indica que é a próxima.
* Mostra sempre a **próxima faixa imediata**, a mesma que o botão **Próxima** tocaria (respeitando shuffle e repeat). No fim da fila sem repeat, a zona fica vazia.
* Atualiza junto com a fila (reordenar, remover, tocar a seguir).
* **Clicar na zona toca a próxima faixa** (o mesmo que o botão Próxima). Ao passar o mouse, aparece um ícone de play sobre a capa para indicar isso. Artista e álbum não são clicáveis aqui, para a zona inteira ser um alvo só.

#### Abrir a tela Tocando Agora

* Não há mais seta ▲/▼ na barra. A tela abre e fecha pelo clique numa **área vazia** da barra ou pelo atalho **Ctrl+B** (acesso pelo teclado); fecha também por **Esc** ou ao navegar pela barra lateral (Seção 4.4).

#### Volume pela roda do mouse

* Com o mouse **em qualquer ponto da Player Bar**, a roda do mouse sobe e desce o volume de 5 em 5%. Ao girar, o popover do volume aparece por um instante mostrando o novo valor.

#### Janela estreita

* Largura mínima da janela: **1000px**.
* Conforme a janela estreita, nesta ordem: a Zona 5 esconde os textos e fica só a capa; depois a Zona 5 some; por fim, Adicionar à playlist passa para o menu `...`.

### 4.4. Tela "Tocando Agora" (Gaveta Expansível)

Sobe cobrindo a Viewport Principal, mantendo a Player Bar visível.

```
+-----------------------------------------------------------------------------------+
|                                         [ A SEGUIR ]   [ LETRA ]   [ RELACIONADOS ]|
|     +-----------------------------+     ----------------------------------------- |
|     |                             |     Tocando de: Nome do Álbum/Mix   [+ Salvar]|
|     |        CAPA DO ÁLBUM        |     [🔊] 1. Música Atual Tocando        2:45  |
|     |       EM ALTA RESOLUÇÃO     |     [  ] 2. Próxima Música da Fila      2:55  |
|     |         (Quadrada)          |     [  ] 3. Terceira Música             3:36  |
|     +-----------------------------+                                               |
+-----------------------------------------------------------------------------------+
```

* **Coluna esquerda (50–55%):** capa grande, quadrada, centralizada.
* **Coluna direita (45–50%):** 3 abas fixas.
  1. **`A SEGUIR`:**
     * Topo: "Tocando de: [contexto]" (ex.: nome do álbum, "Favoritos", "Busca") e botão **Salvar** (salva a fila como playlist no servidor).
     * Lista rolável da fila. A faixa atual tem ícone indicador. Clicar numa faixa **apenas pula para ela**, sem recriar a fila. Permite reordenar (drag-and-drop) e remover faixas.
  2. **`LETRA`:** letra sincronizada via OpenSubsonic (`getLyricsBySongId`, com destaque do verso atual) e, sem sincronia, letra estática (`getLyrics`).
  3. **`RELACIONADOS`:**
     * **Nível 1 (servidor):** `getSimilarSongs2` e `getTopSongs` (no Navidrome, exigem integração com Last.fm).
     * **Nível 2 (fallback local):** "Mais de [Artista]" (`getArtist` / faixas do mesmo artista) e "Mesmo Gênero ([Gênero])" (`getSongsByGenre` ou `getAlbumList2?type=byGenre`).

#### Detalhes da tela Tocando Agora

Referência visual: tela "Tocando agora" do YouTube Music.

* **Abrir e fechar:** clique numa área vazia da Player Bar (Seção 4.3) ou **Ctrl+B**, ou **Esc** para fechar. Navegar pela barra lateral também fecha. A barra lateral e a Player Bar continuam visíveis. A aba escolhida é lembrada.
* **Capa:** acompanha a faixa atual, em alta resolução, com cantos arredondados e sombra suave.
* **Fundo da capa:** brilho ambiente só na coluna esquerda: a capa atual ampliada, com desfoque forte e opacidade ~60%, esmaecendo para o preto nas bordas antes da coluna das abas, sem borda visível. Uma sombra escura suave fica só atrás do título e do artista, para manter a leitura.
  * Na troca de faixa, o fundo novo aparece sobre o antigo num esmaecimento de ~600 ms; com "Reduzir animações", troca direto.
  * Sem capa: fundo preto.
  * Desempenho: o desfoque nunca é animado nem recalculado a cada quadro (só a opacidade muda na troca).
  * Contraste: título e artista continuam legíveis sobre capas bem claras (brancas ou amarelas), com pelo menos 4,5:1.
  * Pode ser desligado em Configurações → Aparência (Seção 6.10).
* **A SEGUIR:**
  * A lista mostra a fila inteira (inclusive as faixas já tocadas, acima da atual) e rola automaticamente até a faixa atual ao abrir. Lista virtualizada, porque a fila pode ter milhares de faixas.
  * Cada linha: capa pequena, título, artista e duração. A faixa atual fica destacada, com ícone de play/pause sobre a capa.
  * Reordenar arrastando; remover pela linha (botão no hover).
  * **Salvar:** abre uma janela com o nome sugerido "[contexto], [data]" (ex.: "Álbuns, 18/10/2026"), editável. Cria a playlist no servidor com todas as faixas da fila (`createPlaylist`, por POST), atualiza a barra lateral e mostra uma confirmação discreta.
* **LETRA:**
  * Letra sincronizada: o verso atual fica em destaque, a letra rola sozinha acompanhando a música e **clicar num verso pula para aquele trecho**. Respeita o ajuste de tempo (`offset`) que vier com a letra.
  * Se o usuário rolar a letra manualmente, a rolagem automática pausa por alguns segundos.
  * Sem letra disponível: mensagem curta.
* **RELACIONADOS**, nesta ordem (seções vazias não aparecem):
  1. **Talvez você também goste** (`getSimilarSongs2`, nível 1): lista de faixas em 4 linhas, rolando para o lado.
  2. **Mais de [Artista]:** faixas do artista ordenadas pelo nº de reproduções, sem a faixa atual, no mesmo formato de lista.
  3. **Álbuns de [Artista]:** carrossel de cards de álbum.
  4. **Mesmo gênero ([Gênero]):** carrossel de cards de álbum do gênero.
  * Clicar numa faixa toca a lista daquela seção a partir dela (Seção 5.1); clicar num álbum abre a página dele.

### 4.5. Layout de Celular (Android)

O app Android tem as mesmas funções do desktop (escopo da Seção 14) e o mesmo visual (Seção 1.1). Muda só a forma de navegar e de tocar na tela. Referências: **YouTube Music** (estrutura) e **Symfonium** (usabilidade).

```
+-------------------------------+
| (status do Android)           |
| [<]  Título da página   [👤]  | <- Topbar
|                               |
|                               |
|        CONTEÚDO DA PÁGINA     |
|                               |
|                               |
+-------------------------------+
| [Capa] Título        (▶)  ▷| | <- Mini Player
|        Artista                |
| ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ |
+-------------------------------+
| [🏠]    [🔍]    [📚]    [❤️]  | <- Abas
| Início  Busca  Biblioteca Fav.|
+-------------------------------+
| (barra de gestos do Android)  |
+-------------------------------+
```

#### Quando usar

* O layout de celular entra quando a tela tem **menos de ~700px de largura**. A partir disso, vale o layout de desktop (Seções 4.1 a 4.4), que serve para tablet deitado. A largura mínima de 1000px (Seção 4.3) vale só para a janela do desktop.
* **Área segura:** nada fica embaixo da barra de status nem da barra de gestos do Android. A Topbar começa abaixo da barra de status, e as abas ficam acima da barra de gestos.

#### Abas (no lugar da barra lateral)

Exatamente **4 abas**, nesta ordem:

1. **`Início`** — Seção 6.1.
2. **`Busca`** — Seção 6.9, com o campo de busca no topo da página. No celular não existe Ctrl+K, então a busca ganha uma aba fixa.
3. **`Biblioteca`** — abas no topo da página: **Músicas** (6.3), **Álbuns** (6.4), **Artistas** (6.6) e **Playlists**. Playlists é a lista da zona inferior da barra lateral (Seção 4.2), com o botão **`+ Nova playlist`** no topo. A aba escolhida é lembrada.
4. **`Favoritos`** — Seção 6.2.

* A aba ativa usa o mesmo estilo do item ativo da barra lateral (pílula cinza escura, ícone e texto em branco).
* **Biblioteca offline** `[v0.2]` (estilo YouTube Music): a aba Biblioteca tem dois modos, a biblioteca normal e a **offline**, que é a página **Baixados** (Seção 6.8). **Segurar** a aba Biblioteca troca de um modo para o outro; no topo da Biblioteca, uma pílula **Baixados** faz a mesma troca para quem não conhece o gesto. O modo escolhido é lembrado. No modo offline, o rótulo da aba continua "Biblioteca" e o ícone ganha uma seta de download.
* Tocar na aba já ativa volta ao topo da página dela.

#### Topbar

* Título da página e, nas páginas internas (álbum, artista, playlist), uma seta de voltar à esquerda.
* **Perfil** à direita: abre **Configurações** (Seção 6.10), o servidor e a conta, e **Sair**.
* O **gesto de voltar** do Android volta para a página anterior. Na primeira página, leva o app para o fundo e a música continua (Seção 12.2).

#### Mini Player (no lugar da Player Bar)

* Fica acima das abas, em todas as telas, e só aparece quando há uma fila.
* Mostra a capa, o título e o artista da faixa atual, **Play/Pause** e **Próxima**, com uma linha fina de progresso na base.
* Tocar em qualquer outro ponto abre o **Tocando Agora**.
* Volume pelos botões físicos do celular (não há controle de volume na tela).

#### Topo e Mini Player

* **Topo:** nas páginas das abas (Início, Biblioteca, Favoritos), a **marca do Parlo** (símbolo e "Parlo Player", na mesma moldura arredondada da marca do desktop, com o texto centralizado no símbolo) fica à esquerda no lugar do título, como no YouTube Music, e o Perfil à direita. Na Busca, o campo de busca. Nas páginas internas, a seta de voltar.
* **Mini Player:** tocar ou arrastar a linha de progresso muda a posição da música (a área de toque é mais alta que a linha; enquanto arrasta, a linha engrossa e mostra a bolinha). O resto da barra abre o Tocando Agora. O fundo do Mini Player tem a mesma cor da capa e o mesmo degradê do Tocando Agora (segue a mesma opção de Aparência).

#### Puxar para atualizar

No **Início**, no topo da página, puxar para baixo recarrega as seções e checa o servidor. No lugar do spinner, a **logo do Parlo** desce e cresce com o dedo e **pulsa** enquanto carrega. Só conta um gesto claramente vertical.

Sem conexão com o servidor, o aviso do Início some sozinho quando o servidor volta: o app tenta de novo depois de 5 s, 10 s, 30 s e a cada 60 s, e na hora em que a rede ou o app voltam.

#### Tocando Agora (tela cheia)

Sobe cobrindo a tela inteira, inclusive as abas.

* **Topo:** só a marca do Parlo (símbolo e "Parlo Player" na moldura da marca do desktop), no mesmo lugar que no topo do Início. Sem seta de fechar: a tela fecha arrastando para baixo ou com o voltar do Android (para leitores de tela há um botão de fechar invisível). O contexto "Tocando de: [contexto]" fica só em A Seguir.
* **Arrastar:** para baixo, a tela acompanha o dedo e fecha a tela se passar de um limite ou se o gesto for rápido; se não, volta ao lugar. Para cima, abre a gaveta. Não vale na barra de progresso nem com a gaveta aberta (ela fecha arrastando os nomes das abas para baixo).
* **Gaveta:** arrastar para os lados troca de aba (da direita para a esquerda: A Seguir → Letra → Relacionados; ao contrário, o caminho inverso). O conteúdo acompanha o dedo; nas pontas, um efeito elástico. A alça de reordenar tem prioridade, e as fileiras de Relacionados rolam de lado (no início da fileira, arrastar para a direita volta uma aba).
* **Capa** grande, quadrada. **Fundo:** a cor predominante da capa (escurecida e menos saturada, para o texto branco ficar legível), forte no topo e fundindo-se no fundo escuro do tema embaixo, sem desfoque nem imagem; troca suave entre faixas (~600 ms). Segue a opção de fundo de Aparência; no desktop continua o brilho ambiente da Seção 4.4.
* **Título** e **artista** (clicável → página do artista, fechando a tela), com **Favoritar** ao lado.
* **Progresso:** tempo decorrido, barra arrastável e tempo total. A parte tocada é branca; o resto é um cinza discreto (branco translúcido), visível sobre qualquer cor de fundo.
* **Transporte:** Aleatório, Anterior, **Play/Pause** em destaque, Próxima, Repetir.
* **Ações:** Adicionar à playlist e menu `...` da faixa atual.
* **A Seguir, Letra e Relacionados:** as mesmas 3 abas da Seção 4.4, numa **gaveta que sobe por baixo** ao tocar no nome da aba ou arrastá-la para cima. Na A Seguir, reordenar pela alça à direita da linha; remover pelo `...` da linha.

#### Toque no lugar do mouse

* **Toque** faz o que o clique faz (Seção 5.1: tocar uma faixa toca o contexto inteiro).
* **Menu `...`:** cada linha e card mostra o botão `...` sempre visível, porque não existe hover. O conteúdo é o da Seção 8.
* **Seleção múltipla:** **segurar** uma faixa entra no modo de seleção (como no Symfonium); depois, cada toque marca ou desmarca. Uma barra no topo mostra "N faixas selecionadas", com as ações da Seção 8.1 e um **X** para sair. O gesto de voltar também sai.
* O que no desktop aparece só ao passar o mouse (ícone de play sobre a capa, botões da linha) fica sempre visível ou passa para o menu `...`.
* Atalhos de teclado e a roda do mouse não se aplicam.

---

## 5. Regras de Reprodução e Fila

### 5.1. Clique em uma faixa

* **Clique simples** (não duplo) em qualquer faixa, em qualquer lugar do app (álbum, playlist, Favoritos, Músicas, Baixados, busca, Relacionados), **substitui a fila atual pelo contexto inteiro** onde a faixa está, na ordem exibida (já filtrada e ordenada), e começa a tocar a partir dela.
* Exemplo: ao clicar na 5ª faixa de um álbum, a fila recebe o álbum completo, a reprodução começa na 5ª e o botão **Anterior** volta para a 4ª.
* Não existe opção de tocar uma faixa isolada fora do seu contexto. Para adicionar sem trocar o contexto, usar *Tocar a seguir* / *Adicionar ao fim da fila* (Seção 8).
* **Exceção:** clicar numa faixa dentro da aba `A SEGUIR` apenas pula para ela.

### 5.1.1. Anterior, próxima e fim da fila

* **Anterior:** se a faixa atual já tocou mais de 3 segundos, volta ao início dela; senão, vai para a faixa anterior da fila.
* **Próxima** na última faixa: com repeat desligado, a reprodução para no fim da fila; com "repetir fila", volta à primeira.

### 5.2. Álbuns, artistas e cards

* **Clique no card** de um álbum (Home, grade de Álbuns, página do artista): abre a página do álbum.
* **Botão Play sobre a capa** (aparece no hover): toca o álbum direto.
* Na página do álbum, a reprodução começa ao clicar numa faixa ou no botão Play do cabeçalho.

### 5.3. Seleção múltipla

* Como o clique simples toca, a seleção usa **Ctrl+clique** (faixas avulsas) e **Shift+clique** (intervalo), sem iniciar reprodução. Ações sobre a seleção: clique direito (Seção 8.1). Esc limpa a seleção.

### 5.4. Shuffle

* Embaralha a fila a partir da faixa atual e guarda a ordem original, restaurada quando o shuffle é desligado.

### 5.5. Indicador da faixa atual

* Em qualquer tracklist aberta, a faixa tocando aparece na cor de destaque, com ícone de play/pause no lugar do número.

### 5.6. Persistência ao fechar o app

* O app salva: fila completa, contexto de origem, faixa atual, posição exata, shuffle, repeat e volume.
* Ao abrir, restaura tudo exatamente como estava, com a música **pausada**.
* Implementação: `savePlayQueue` / `getPlayQueue` (fila, faixa atual e posição no servidor) + registro local para o que a API não guarda (nome do contexto, shuffle, repeat, volume).
* **Quando salvar:** ao mudar a fila ou a faixa, ao pausar, a cada 30 s tocando e ao fechar o app.
* **Continuar de outro dispositivo:** ao abrir, se a fila do servidor foi alterada **depois** da última gravação local por outro app (campos `changed` / `changedBy` de `getPlayQueue`), o Parlo usa a fila do servidor, com o contexto "Continuando de [app]". Senão, usa o estado local completo.
* **Filas grandes:** a fila pode ter milhares de faixas (ex.: tocar a partir da página Músicas). Como não cabem numa URL, `savePlayQueue` é enviado por **POST** (extensão OpenSubsonic `formPost`).
* Faixas da fila salva que não existem mais no servidor são ignoradas na restauração.

### 5.7. Scrobble

* Ao começar uma faixa, envia `scrobble` com `submission=false` ("tocando agora", visível no Navidrome).
* Envia `scrobble` com `submission=true` quando o **tempo realmente ouvido** passa de **50% da faixa ou 4 minutos** (pular com a barra de progresso não conta), e grava a reprodução no histórico local (Seção 12.4) com data e hora.
* Se o envio ao servidor falhar, a reprodução fica pendente e é reenviada depois. O histórico local é gravado de qualquer forma.
* O Navidrome **não** marca reproduções por chamadas a `stream`, só por `scrobble`. Sem isso, "mais escutados", "favoritos esquecidos" e recaps não funcionam.

---

## 6. Especificação de Telas

### 6.1. Início (Dashboard)

* **Filosofia:** para quem não gosta de microgerenciar playlists e prefere ouvir com base no histórico, nos favoritos e na redescoberta da própria biblioteca.
* **6 seções**, nesta ordem (referência visual: YouTube Music):

| Ordem | Seção | Formato | Fonte de Dados |
| ----- | ----- | ----- | ----- |
| **1** | **Ouvir de novo** | **Cards grandes de faixas** (capa, título, artista), Play no hover. **Só faixas.** | Faixas tocadas nos **últimos 30 dias** (campo `played`, que inclui outros apps), ordenadas pelo **total de reproduções** (`playCount`). Se houver menos de 20, completa com as mais tocadas de todos os tempos. |
| **2** | **Músicas favoritas** | Lista de faixas 3 × 4. | `getStarred2` → `song[]`, das favoritadas mais recentemente. |
| **3** | **Álbuns mais escutados** | Carrossel de cards de álbum. | `getAlbumList2?type=frequent`. |
| **4** | **Álbuns favoritos** | Carrossel de cards de álbum. | `getStarred2` → `album[]`. |
| **5** | **Favoritos esquecidos** | Lista de faixas 3 × 4. | Faixas favoritas ordenadas por menor `playCount` e, no desempate, `played` mais antigo (ou ausente). |
| **6** | **Artistas favoritos** | Carrossel de cards de artista (quadrados). | `getStarred2` → `artist[]`. |

* **Lista de faixas 3 × 4** (referência: "Escolha a dedo" do YouTube Music): 12 faixas por página, cada linha com capa pequena, título e "artista • álbum". As setas < > passam para as próximas 12, até 4 páginas.
* **Carrosséis de cards:** até 20 itens, com setas < >.
* **Botão no canto superior direito de cada seção, ao lado das setas:**
  * Seções de faixas (Ouvir de novo, Músicas favoritas, Favoritos esquecidos): **Tocar tudo**, que toca a lista completa da seção na ordem.
  * Seções de álbuns e artistas: **Ver mais**, que abre uma página com o título da seção e **todos os itens em grade**, com rolagem contínua.
* Seções vazias mostram uma mensagem curta explicando como preenchê-las.
* **Clique em faixa:** toca a lista completa da seção, na mesma ordem, a partir dela ("Tocando de: [nome da seção]").
* **Dados:** "Álbuns mais escutados" é pedido ao servidor ao abrir a página, com o banco local como reserva sem conexão; o resto vem do banco local.
* A página se atualiza ao voltar para ela e ao fim de cada sincronização.

### 6.2. Favoritos

Referência: página Favorites do Swing Music.

* **Cabeçalho:** título "Favoritos" grande e contador (ex.: "3 álbuns • 30 faixas • 1 artista").
* **Seções, nesta ordem:**
  1. **Recentes:** carrossel com os últimos itens favoritados (álbuns, faixas e artistas misturados). Cada card tem um rótulo pequeno colorido acima do título com o tipo (ÁLBUM, FAIXA, ARTISTA).
  2. **Álbuns:** carrossel.
  3. **Músicas:** tabela (coração, capa, título, artista, álbum, duração, `...`) com as mais recentes e link **Ver tudo** para a lista completa com as Ferramentas de lista (Seção 7).
  4. **Artistas:** carrossel.
* Clicar numa faixa toca o contexto "Favoritos" a partir dela.
* Dados: `getStarred2`, ordenados pela data em que foram favoritados.
* **Detalhes:**
  * **Cabeçalho:** além do contador, botões **Tocar tudo** (todas as músicas favoritas, das mais recentes para as mais antigas) e **Mix Incrível** (até 100 favoritas, Seção 9).
  * **Recentes:** os 20 últimos itens favoritados. Clicar num álbum ou artista abre a página dele; numa faixa, toca o contexto "Favoritos" a partir dela.
  * **Álbuns** e **Artistas:** carrosséis com todos os favoritos, do mais recente para o mais antigo, e botão **Ver mais** que abre a grade completa (mesmo padrão da Home).
  * **Músicas:** a tabela mostra as **10** mais recentes; **Ver tudo** abre a lista completa com a tracklist virtualizada e as Ferramentas de lista.
  * **Contexto da fila:** sempre a lista **completa** de músicas favoritas, não só as visíveis ("Tocando de: Favoritos").
  * **Desfavoritar nesta página:** o item continua visível, com o coração vazio, até o usuário sair da página. Isso evita que a lista "pule" e permite desfazer com um clique.
  * **Atualização:** ao abrir a página, o app roda a sincronização leve de favoritos (`getStarred2`), para mostrar o que foi favoritado em outros apps.
  * **Vazio:** sem favoritos, uma mensagem curta explicando como favoritar (coração na Player Bar, nas listas e nas páginas).

### 6.3. Músicas

* **Cabeçalho:** título, contador de faixas, botões **Tocar tudo** e **Mix Incrível** (Seção 9).
* **Barra de ferramentas:** Ferramentas de lista (Seção 7) + seletor de colunas opcionais.
* **Tabela:**
  * Colunas padrão: `#`, capa pequena + título, artista, álbum, duração, coração de favorito.
  * Colunas opcionais: ano, gênero, bitrate, nº de reproduções.
  * Rolagem contínua, sem paginação (lista virtualizada).
  * Ordem padrão: **adicionadas recentemente**.
* Clicar numa faixa toca a lista como está na tela ("Tocando de: Músicas").
* Ordenação, filtros e colunas ficam salvos entre sessões.

### 6.4. Álbuns

* **Cabeçalho:** título, contador e três botões aplicados aos álbuns visíveis (já filtrados e ordenados):
  * **Tocar tudo:** álbuns na ordem da tela, um após o outro.
  * **Em ordem aleatória:** sorteia a ordem dos álbuns, mantendo a ordem das faixas dentro de cada um.
  * **Mix Incrível:** mistura as faixas dos álbuns visíveis, com no máximo 100 faixas (Seção 9).
* **Barra de ferramentas:** busca rápida, filtros por metadado do álbum (artista, ano, gênero, formato, data de adição, nº de reproduções, favorito, baixado) e seletor "Ordenar por" (nome A–Z, artista, ano, adicionados recentemente, mais tocados, tocados recentemente, aleatório). Padrão: **adicionados recentemente**.
* **Grade:** cards quadrados (capa, título, artista em tom secundário), selos discretos de favorito e baixado, rolagem contínua, colunas ajustadas à largura da janela.
* Clique no card abre o álbum; Play no hover toca; clique direito ou `...` abre o menu de álbum.
* Ordenação e filtros ficam salvos entre sessões.
* **Escopo:** na v0.1, busca rápida, "Ordenar por" e selo de favorito. Os filtros por metadado e o selo de baixado entram na v0.2.
* **Ordenação "Aleatório":** a ordem é sorteada ao escolher a opção e se mantém até o usuário escolher de novo ou fechar o app.
* **Contexto na fila:** "Tocando de: Álbuns". Os três botões do cabeçalho geram filas que podem ser salvas como playlist (Seção 9).

### 6.5. Página de Álbum e Playlist

* **Cabeçalho (Header com Blur):**
  * **Fundo:** capa ampliada com desfoque pesado (`backdrop-filter: blur`) e gradiente escuro.
  * **Esquerda:** capa nítida (~180–220px), cantos arredondados, sombra leve.
  * **Metadados:** título grande em negrito; linha `ALBUM by [Artista] • [Nº de músicas], [Duração] • [Ano]`; linha secundária com `Added [Data]` e pílulas clicáveis de Artista e Gênero.
* **Barra de ações:** Play (círculo maior), **Mix Incrível** (todas as faixas misturadas), Favoritar, Opções (`...`).
* **Tracklist:** tabela com as Ferramentas de lista (Seção 7) e indicador da faixa atual.
  * Ordem padrão: **álbum** = nº da faixa; **playlist** = ordem salva.
  * Nº da faixa só existe como critério em álbuns.
* **Detalhes:**
  * **Álbuns com vários discos:** na ordem padrão, as faixas são agrupadas com um separador "Disco 1", "Disco 2" etc. O separador some quando o usuário ordena por outra coluna.
  * **Coletâneas:** quando o artista da faixa é diferente do artista do álbum (ex.: "Various Artists"), a linha mostra o artista da faixa abaixo do título.
  * **Colunas:** no álbum, `#`, título, duração e coração; na playlist, também capa pequena e álbum.
  * **Pílula de gênero:** sem ação na v0.1 (não há página de gênero); a pílula de artista abre a página do artista.
  * **Favoritar** na barra de ações favorita o álbum (`star` com `albumId`); o coração de cada linha favorita a faixa.
  * **Dados:** o álbum vem do banco local; a playlist é pedida ao servidor ao abrir (`getPlaylist`), com o banco local como reserva.
  * A tracklist é um componente único, virtualizado (desenha só as linhas visíveis), reaproveitado na página Músicas e nos "Ver tudo".

### 6.6. Artistas

* **Grade de cards quadrados** (foto e nome). Sem foto no servidor, o card usa a capa do álbum mais recente do artista, nunca um ícone genérico.
* **Cabeçalho:** título, contador e três botões aplicados aos artistas visíveis (Seção 9):
  * **Tocar tudo:** artistas na ordem da tela; de cada um, os álbuns do mais antigo ao mais recente, com as faixas na ordem.
  * **Em ordem aleatória:** sorteia a ordem dos artistas, mantendo a ordem das faixas de cada um.
  * **Mix Incrível:** mistura as faixas dos artistas visíveis, até 100.
* **Barra de ferramentas:** busca rápida, filtros (gênero, favorito, baixado), "Ordenar por" (nome A–Z padrão, mais tocados, adicionados recentemente, nº de álbuns) e filtro de tipo: **artistas de álbum** (padrão) ou **todos os artistas**.
* **Detalhes:**
  * **Escopo:** na v0.1, busca rápida, "Ordenar por", filtro de tipo e selo de favorito. Os filtros por gênero, favorito e baixado entram na v0.2 (mesmo padrão de Álbuns).
  * **Todos os artistas** inclui quem só aparece em faixas (participações, "feat."), usando a lista de artistas de cada faixa (campo `artists` do OpenSubsonic) guardada no banco local.
  * **Foto do artista:** a do servidor quando existir (`coverArt` do artista); senão, a capa do álbum mais recente.
  * Grade virtualizada; volta da página do artista na mesma posição; busca, ordenação e tipo salvos entre sessões.
  * Contexto na fila: "Artistas" (ou "Mix Incrível: Artistas").

### 6.7. Página do Artista

Referência: página de artista do YouTube Music.

* **Banner largo** com a foto do artista no topo, escurecida embaixo.
* Sobre o banner: nome grande e biografia curta (`getArtistInfo2`) com botão **Mais**.
* **Botões:** Tocar, **Em ordem aleatória** (álbuns do artista sorteados, faixas na ordem), **Mix Incrível** (até 100 faixas), Favoritar, `...`.
* **Seções:**
  1. **Top músicas:** faixas mais tocadas neste servidor (`playCount`); sem reproduções, usa `getTopSongs`.
  2. **Álbuns:** grade, do mais novo para o mais antigo.
  3. **Aparece em:** álbuns de outros artistas em que ele participa.
  4. **Artistas parecidos:** carrossel, quando o servidor fornecer.
* **Tocar** começa pelas Top músicas e segue com o restante das faixas.
* **Detalhes:**
  * **Lista de músicas do artista:** todas as faixas em que ele aparece, ordenadas por nº de reproduções (maior primeiro) e, no desempate, por álbum e nº da faixa. **Tocar** toca essa lista desde o início; Top músicas mostra as **5 primeiras**, com **Ver todas** abrindo a lista completa (tracklist com Ferramentas de lista). Clicar numa faixa toca essa lista a partir dela ("Tocando de: [Artista]"). Sem nenhuma reprodução, a ordem segue `getTopSongs` quando o servidor fornecer.
  * **Banner sem foto:** capa do álbum mais recente, ampliada e desfocada (mesmo estilo do cabeçalho de álbum).
  * **Biografia:** vem com HTML e links (ex.: Last.fm); é exibida como **texto limpo**, sem executar nem renderizar HTML, cortada em 3 linhas com **Mais** para expandir. Sem biografia, a linha não aparece.
  * **Álbuns:** se o servidor informar o tipo de lançamento (`releaseTypes` do OpenSubsonic), divide em **Álbuns** e **Singles e EPs**; senão, uma seção só.
  * **Aparece em:** álbuns de outros artistas que têm faixas dele (a partir do banco local).
  * **Artistas parecidos:** só os que existem na biblioteca; clicar abre a página deles.
  * **Dados:** faixas e álbuns vêm do banco local; `getArtistInfo2` é pedido ao abrir e guardado no banco por 7 dias. Seções sem conteúdo não aparecem.

### 6.8. Baixados `[v0.2]`

Referência: a área de downloads do YouTube Music. É a biblioteca offline: tudo o que está guardado no dispositivo (Seção 10). Funciona igual com ou sem conexão.

* **Espaço:** no topo, o contador ("148 faixas • 2,3 GB") e uma barra fina com o espaço usado pelo Parlo e o livre no disco. Com downloads em andamento, o progresso ao lado ("Baixando 3 de 40") com **Pausar** / **Continuar**.
* **Tocar tudo** e **Mix Incrível** sobre todo o conteúdo baixado (Seção 9).
* **Filtros em pílula:** Tudo • Playlists • Álbuns • Músicas.
* **Lista de itens baixados:** cada playlist, álbum e Favoritos baixado, com capa, nome, nº de faixas, tamanho e estado (baixado ou baixando, com progresso). Favoritos fica primeiro quando estiver baixado. As músicas baixadas avulsas ficam num item **Músicas baixadas**, que abre a lista delas. Clicar num item abre a página dele (playlist, álbum, Favoritos) normalmente.
* **Ordem:** baixados recentemente primeiro.
* Menu `...` de cada item: os itens normais do tipo (Seção 8) mais **Remover download**.

### 6.9. Busca (Topbar)

Referência visual: página de busca do Swing Music, com a ordem de Álbuns e Artistas invertida.

* **Enquanto digita:** a área principal vira a **página de resultados**, atualizada a cada tecla (com uma pausa curta de ~150 ms), como no Swing Music. Não há painel suspenso. Os resultados vêm do cache local, então são instantâneos.
* **Pílulas no topo:** **Top** (padrão), **Músicas**, **Álbuns**, **Artistas**. Trocar de pílula mantém o termo buscado.
* **Aba Top**, nesta ordem:
  1. **Melhor resultado** à esquerda: card grande com imagem, rótulo do tipo (FAIXA, ÁLBUM, ARTISTA) na cor de destaque, nome e linha de detalhes (artista e duração para faixa; artista e ano para álbum; nº de álbuns para artista). Play no hover e menu `...`. Clicar abre a página do álbum ou artista; numa faixa, toca.
  2. **Músicas** à direita: as **4 primeiras faixas**, com capa pequena, título e artista.
  3. **Álbuns**: carrossel com até 20 cards, rolagem lateral igual à da Home.
  4. **Artistas**: carrossel com até 20 cards redondos.
  * Cada seção tem **"Ver todos"** no canto direito, que troca para a pílula correspondente. Seções sem resultado não aparecem.
* **Abas Músicas, Álbuns e Artistas:** todos os resultados daquele tipo. Músicas usa a tracklist virtualizada com as Ferramentas de lista (Seção 7); Álbuns e Artistas usam as grades virtualizadas das páginas Álbuns e Artistas.
* **Clicar numa faixa** (no Top ou na aba Músicas) toca **todas as faixas encontradas**, a partir dela, com "Tocando de: Busca".
* **Como a busca encontra:**
  * Sem diferenciar maiúsculas nem acentos ("goncalves" encontra "Gonçalves").
  * Cada palavra precisa aparecer em algum campo, em qualquer ordem ("love foster" encontra "Love", de Foster the People). A última palavra vale como início de palavra, para funcionar enquanto se digita.
  * Campos: título, artista, artistas participantes, artista do álbum, álbum, gênero, ano e compositor.
  * Artistas vêm da lista de artistas do OpenSubsonic: participações aparecem como artistas separados, nunca como um artista combinado ("X feat. Y").
* **Melhor resultado:** correspondência exata do nome vence; depois, nome que começa com o termo; depois, termo em qualquer parte. Em empate, vence o item mais tocado e, depois, o favorito. Vale para os três tipos, e a mesma regra ordena as listas.
* **Campo vazio e selecionado:** mostra as **buscas recentes** (até 10), removíveis uma a uma ou todas. Uma busca entra nas recentes quando o usuário abre ou toca um resultado.
* **Teclado:** Ctrl+K foca o campo e seleciona o texto; Esc limpa o campo e volta à página anterior; Voltar do navegador do app volta à busca com o mesmo termo, aba e posição.
* **Sem resultados:** mensagem curta com o termo buscado.
* `[v0.2]` Em modo offline, busca só no conteúdo baixado.

### 6.10. Configurações

Página dividida **por setores**, nunca com opções misturadas. Referência de personalização: Symfonium.

**Estrutura da página**

* Menu de setores à esquerda; o conteúdo do setor escolhido à direita, com as opções agrupadas sob subtítulos.
* **Busca nas configurações** no topo: filtra as opções de todos os setores pelo nome e pela descrição, no idioma atual, mostrando o setor de cada resultado.
* Cada opção tem nome e, quando não for óbvia, uma descrição curta em tom secundário.
* As mudanças **valem na hora**, sem botão Salvar.
* **"Restaurar padrões"** no fim de cada setor, com confirmação.
* Setores e opções de versões futuras ficam **ocultos** até existirem (mesma regra do Baixados): nada de "Em breve".
* O último setor aberto é lembrado.
* **Onde fica cada preferência:** as do app (idioma, aparência, sistema, áudio) num arquivo de configuração global; as ligadas à biblioteca (pastas visíveis, sincronização) no banco do servidor + usuário (Seção 12.4).

**1. Geral**

* **Idioma:** seguir o sistema (padrão), português ou inglês. Números e datas seguem o idioma escolhido.
* **Iniciar com o sistema** (padrão: desligado), com a opção **iniciar minimizado na bandeja**.
* **Ao fechar a janela:** continuar na bandeja (padrão, Seção 12.2) ou encerrar o app.
* **Notificação ao trocar de faixa** (padrão: desligado). Só aparece quando a janela não está em foco.
* **Atalhos de teclado:** lista dos atalhos da Seção 12.2, só leitura. `[Depois]` personalizar.

**2. Aparência**

* **Organizar a Home:** lista das seções da Início (Seção 6.1) com alça para arrastar e chave para ocultar. A ordem padrão é a da Seção 6.1. Pelo menos uma seção precisa ficar visível.
* **Organizar a barra lateral:** mesma lógica para os itens de navegação (Seção 4.2). **Configurações** fica sempre por último e não pode ser oculta, para o usuário nunca perder o acesso.
* **Densidade das listas:** confortável (padrão) ou compacta. Vale para a tracklist e as listas de faixas.
* **Escala da interface:** 90%, 100% (padrão), 110%, 125%. Útil em monitores de alta resolução. A largura mínima da janela é recalculada com a escala.
* **Reduzir animações** (padrão: seguir o sistema).
* **Fundo com as cores da capa em Tocando Agora** (padrão: ligado). Ver "Fundo da capa" na Seção 4.4.
* `[Depois]` **Temas:** temas prontos, **cor de destaque** escolhida pelo usuário e **cor tirada da capa** da música tocando, como no Symfonium. Toda cor da interface já deve vir de variáveis de tema, para essa etapa não exigir reescrever telas.

**3. Reprodução e áudio**

* **ReplayGain:** desligado, por faixa, por álbum ou **automático** (padrão: álbum quando a fila é um álbum tocado em ordem; faixa nos demais casos). Com **pré-amplificação** (−15 a +15 dB, padrão 0) e **evitar distorção** (padrão: ligado).
* **Dispositivo de saída:** padrão do sistema ou um dispositivo específico. A troca vale na hora, sem parar a música. Se o dispositivo escolhido sumir, volta ao padrão do sistema.
* **Modo exclusivo** (só Windows, padrão: desligado): o app usa a saída de áudio sozinho, sem mixagem do Windows. Para quem usa DAC.
* **Tamanho do Mix Incrível:** 50, 100 (padrão), 200, 500 (Seção 9).
* **Enviar reproduções ao servidor (scrobble)** (padrão: ligado). Desligado, o histórico local continua sendo gravado (Seção 5.7).
* `[Depois]` crossfade e equalizador.

**4. Streaming**

* **Qualidade do streaming:** original (padrão) ou convertida pelo servidor, com **formato** (Opus ou MP3) e **bitrate máximo** (320, 256, 192, 128 kbps). Usa `format` e `maxBitRate` do endpoint `stream`.
* A mudança vale a partir da próxima faixa.
* `[v0.2]` Qualidade dos downloads, separada da do streaming (fica no setor Downloads).

**5. Servidor e conta**

* **Servidor:** endereço, status (conectado/offline), versão do servidor e **recursos OpenSubsonic** disponíveis (`getOpenSubsonicExtensions`), com o aviso de HTTP da Seção 12.5. Botão **Testar conexão** (`ping`).
* **Perfil:** usuário conectado e **Sair** (Seção 12.4: apaga as credenciais, mantém o banco).
* `[Depois]` **Contas** no estilo Swing Music (Seção 13) e vários servidores.

**6. Sincronização**

* **Sincronizar automaticamente:** ao abrir o app (sempre) e a cada 15 min, 30 min (padrão), 1 h ou só manual. A verificação periódica roda a sincronização leve e confere a data do último scan (`getScanStatus`) para decidir se precisa da completa (Seção 12.4).
* **Sincronizar agora**, com a data e hora da última sincronização e o resultado.
* **Sincronização completa:** reconstrói o banco local da biblioteca do zero, **preservando o histórico de reproduções**. Com confirmação.
* **Continuar a fila de outro dispositivo** (padrão: ligado): a regra "a mais recente vence" da Seção 5.6. Desligado, o Parlo sempre restaura a própria fila.
* **Reproduções pendentes:** quantas aguardam envio ao servidor, com botão para reenviar. Só aparece quando houver alguma.

**7. Biblioteca**

* **Resumo:** nº de faixas, álbuns e artistas, e espaço ocupado pelo banco local.
* **Pastas de música:** lista das pastas do servidor (`getMusicFolders`), com chave para escolher quais aparecem no app. Só aparece quando o servidor tem mais de uma pasta.
* **Cache de capas:** espaço ocupado, limite (250 MB, 500 MB padrão, 1 GB, 2 GB) e **Limpar cache**.
* `[v0.2]` **Rescan** do servidor (`startScan`, com opção `fullScan`) e status (`getScanStatus`). Exige permissão de administrador; sem ela, a opção não aparece.
* `[v0.2]` **Metadados:** origem dos metadados, no limite do que a API informa.

**8. Playlists automáticas** `[v0.2]`: recaps e playlists vivas (Seção 11).

**9. Downloads** `[v0.2]`

* **Qualidade dos downloads:** original (padrão, endpoint `download`) ou convertida pelo servidor, com formato (Opus ou MP3) e bitrate máximo (320, 256, 192, 128 kbps), pelo endpoint `stream`. Vale para os próximos downloads; o que já está baixado não é baixado de novo.
* **Baixar só no Wi-Fi** (só Android, padrão: ligado). Nos dados móveis, os downloads esperam o Wi-Fi.
* **Pasta dos downloads** (só desktop): padrão na pasta de dados do app (Seção 10). Trocar move os arquivos que já existem.
* **Espaço ocupado** ("148 faixas • 2,3 GB") e **Remover todos os downloads** (com confirmação).

**10. Sobre**

* Logo com o nome, versão, descrição do projeto, link do GitHub e e-mail de contato (opcional).
* **Abrir pasta de logs**, para relatar problemas. Os logs nunca contêm senhas, tokens ou URLs com credenciais (Seção 12.5).
* **Licenças de terceiros:** lista das bibliotecas usadas e suas licenças, incluindo a da libmpv distribuída com o app.

### 6.11. Primeiro Uso (Login)

* Tela de conexão: URL do servidor, usuário, senha e botão **Testar conexão** (`ping`).
* Um servidor por vez.
* Após o login, tela de progresso da primeira sincronização da biblioteca.

---

## 7. Ferramentas de Lista (Busca, Filtros e Ordenação)

Toda lista de faixas (Músicas, página de Álbum, página de Playlist, "Ver tudo" de Favoritos/Baixados) tem a mesma barra de ferramentas, além da busca global.

* **Busca rápida:** filtra a lista aberta enquanto digita, em **todos os metadados** da faixa.
* **Filtros por metadados** `[avançados na v0.2]`:
  * Montados manualmente: campo + condição + valor (ex.: *Gênero é Rock*, *Ano entre 2000 e 2010*, *Formato é FLAC*, *Bitrate ≥ 320 kbps*, *Favorita*, *Baixada*).
  * Filtros ativos aparecem como pílulas acima da tabela, removíveis com um clique.
  * Campos: título, artista, artista do álbum, álbum, ano, gênero, nº da faixa, nº do disco, duração, formato, bitrate, taxa de amostragem, tamanho, data de adição, nº de reproduções, última reprodução, favorita, baixada, caminho no servidor.
* **Ordenação:** clicar no cabeçalho da coluna ordena; segundo clique inverte.
* **Busca global:** a Topbar também encontra faixas por metadados (compositor, formato etc.).
* **Implementação:** `search3` do Navidrome só faz autocompletar simples em título, artista e álbum. O app mantém os metadados num **cache local SQLite** e faz busca, filtro e ordenação ali.
* O construtor de filtros servirá de base para regras de playlists automáticas criadas pelo usuário (Seção 11.3).

---

## 8. Menus de Opções (`...`)

Cada menu abre pelo botão `...` e pelo **clique direito** no item, com o mesmo conteúdo. A Player Bar usa o menu da faixa atual.

* **Agrupamento:** os itens ficam em grupos separados por uma linha fina, sempre nesta ordem: **tocar**, **fila**, **biblioteca** (favoritar, playlist), **navegar** (ir para), **arquivo** (salvar, baixar, informações, abrir no Navidrome). Itens que não se aplicam não aparecem (nada de itens desabilitados).
* Itens de versões futuras (ex.: **Baixar** `[v0.2]`) ficam ocultos até existirem.
* **Baixar / Remover download** `[v0.2]`: o item vira **Remover download** quando o item (faixa, álbum, playlist) já está baixado. Uma faixa que só está baixada por fazer parte de uma playlist, álbum ou Favoritos baixados não mostra **Remover download** (ela sai quando sai daquele item).
* Ao lado de cada item com atalho de teclado, o atalho aparece em tom secundário.

### 8.1. Itens por tipo

* **Faixa:** Tocar a seguir • Adicionar ao fim da fila • Tocar músicas parecidas (`getSimilarSongs2`) | Favoritar / Remover dos favoritos • Adicionar à playlist › | Ir para o álbum • Ir para o artista (vira submenu **›** quando a faixa tem mais de um artista, Seção 6.6) | **Salvar no computador...** • Baixar `[v0.2]` • Copiar "Título – Artista" • Informações do arquivo (formato, bitrate, taxa de amostragem, tamanho, caminho) • **Abrir no Navidrome** | *Só em playlist manual:* Remover desta playlist • *Só em A Seguir:* Remover da fila.
* **Álbum:** Tocar • Mix Incrível • Tocar a seguir • Adicionar ao fim da fila | Favoritar / Remover • Adicionar à playlist › | Ir para o artista | **Salvar no computador...** • Baixar álbum `[v0.2]` • Informações (ano, gravadora, gênero, formato, nº de faixas, duração) • **Abrir no Navidrome**.
* **Artista:** Tocar • Em ordem aleatória • Mix Incrível • **Rádio do artista** • Tocar a seguir • Adicionar ao fim da fila | Favoritar / Remover | Ir para artistas parecidos | Baixar todas as faixas `[Depois]` • Informações (biografia, nº de álbuns e faixas) • **Abrir no Navidrome**.
* **Playlist manual:** Tocar • Mix Incrível • Tocar a seguir • Adicionar ao fim da fila | Renomear / editar descrição • Tornar pública ou privada | **Salvar no computador...** • Baixar playlist `[v0.2]` | Excluir playlist (com confirmação).
* **Playlist automática** `[v0.2]`: Tocar a seguir • Adicionar ao fim da fila • Salvar como playlist normal (cópia fixa) • **Salvar no computador...** • Configurar regras (→ Configurações). Não pode ser renomeada nem excluída.
* **Seleção múltipla** (Ctrl/Shift + clique, Seção 5.3): o clique direito sobre a seleção abre um menu que vale para **todas as faixas selecionadas**: Tocar a seguir • Adicionar ao fim da fila | Favoritar todas • Adicionar à playlist › | **Salvar no computador...** • Baixar `[v0.2]` | *Em playlist manual:* Remover desta playlist • *Em A Seguir:* Remover da fila. O topo do menu mostra "N faixas selecionadas".

### 8.2. Detalhes

* **Rádio do artista:** fila com músicas parecidas com o artista (`getSimilarSongs2` com o ID do artista). Sem Last.fm no servidor, mistura as faixas mais tocadas do artista com faixas do mesmo gênero. Até 100 faixas, contexto "Rádio: [Artista]".
* **Ir para artistas parecidos:** abre a página do artista rolada até a seção Artistas parecidos.
* **Adicionar à playlist ›:**
  * "+ Nova playlist" no topo (cria e já adiciona).
  * Playlists usadas por último primeiro; campo de busca no submenu quando houver mais de 10.
  * Se a faixa já estiver na playlist: aviso com **Adicionar mesmo assim** ou **Pular** (com várias faixas: **Adicionar só as novas** ou **Adicionar todas**).
  * Confirmação discreta ao final ("Adicionada a [Playlist]").
* **Salvar no computador...** (v0.1): grava o **arquivo original** (endpoint `download` do Subsonic, sem conversão) numa pasta escolhida pelo usuário. Diferente de **Baixar** (Seção 10), que guarda a cópia dentro do app para ouvir offline.
  * **Faixa:** janela "Salvar como" com o nome `Artista - Título.ext`.
  * **Álbum:** escolhe a pasta e cria `Artista do álbum - Álbum (Ano)/` com `NN - Título.ext` (com mais de um disco: `D-NN - Título.ext`) e a capa como `cover.jpg`.
  * **Playlist:** cria `Nome da playlist/` com `NNN - Artista - Título.ext` na ordem da playlist e um arquivo `Nome da playlist.m3u8`, que outros players abrem.
  * **Seleção:** escolhe a pasta e grava `Artista - Título.ext`.
  * A janela abre na última pasta usada (padrão: pasta Música do sistema).
  * Caracteres inválidos em nomes de arquivo são trocados. Arquivo já existente com o mesmo tamanho é pulado; com tamanho diferente, ganha sufixo " (1)".
  * **Progresso** num indicador discreto (ex.: "Salvando 3 de 12"), com **Cancelar**. A reprodução não é afetada. No máximo 2 arquivos ao mesmo tempo. Ao final, confirmação com **Abrir pasta**; se algum arquivo falhar, a lista dos que falharam.
  * Se o servidor recusar o download (usuário sem permissão de download no Navidrome), mensagem clara explicando isso.
* **Abrir no Navidrome:** abre a página do item na interface web do servidor, no navegador padrão (ex.: `<servidor>/app/#/album/<id>/show`, `<servidor>/app/#/artist/<id>/show`). A faixa abre a página do álbum dela, se o Navidrome não tiver página própria para faixas. Só aparece quando o servidor é um Navidrome (campo `type` do `ping` OpenSubsonic). As credenciais nunca vão na URL.

---

## 9. Regra Global: Os Três Jeitos de Tocar e o Mix Incrível

O app tem **três jeitos de tocar** um conjunto de músicas, sempre com os mesmos nomes, na mesma ordem e com os mesmos ícones em todo lugar:

| Botão | O que faz | Ícone |
| --- | --- | --- |
| **Tocar tudo** (ou **Tocar**) | Na ordem da tela. | Play |
| **Em ordem aleatória** | Sorteia a ordem dos **grupos** (álbuns ou artistas), mantendo a ordem das faixas dentro de cada um. | Embaralhar |
| **Mix Incrível** (inglês: **Awesome Mix**) | Mistura **todas as faixas**. É o nome do aleatório do Parlo. | Embaralhar com brilho |

* **Onde aparece cada um:**
  * Com grupos (os três): página **Álbuns**, página **Artistas** e **página do artista** (os grupos são os álbuns dele); menu `...` de artista.
  * Só faixas (Tocar tudo + Mix Incrível, porque "em ordem aleatória" seria igual ao mix): **Músicas**, **Favoritos**, **Baixados**, página de **álbum** e de **playlist**; menus `...` de álbum e de playlist.
* **Tamanho:** o Mix Incrível tem **no máximo 100 faixas** quando o conjunto é maior (ajustável em Configurações → Reprodução e áudio). Álbuns e playlists menores entram inteiros.
* **Contexto na fila:** "Mix Incrível: [origem]" (ex.: "Mix Incrível: Álbuns").
* Qualquer fila gerada pode ser salva como **playlist manual** no servidor pelo botão **Salvar** da aba `A SEGUIR` (`createPlaylist`), com nome sugerido (ex.: "Mix Incrível: Álbuns, 22/10/2026") editável. A playlist aparece na barra lateral.
* **Não confundir** com o botão **Aleatório** da Player Bar (Seção 4.3), que é um modo liga/desliga que embaralha a fila atual (Seção 5.4). Ele continua com esse nome.

---

## 10. Downloads e Modo Offline `[v0.2]`

* **"Baixar"** (não confundir com **"Salvar no computador..."**, Seção 8.2, que já existe na v0.1) guarda uma cópia do arquivo **dentro do app**. O usuário pode encontrar os arquivos, mas não escolhe o destino a cada download.
* **Nada é baixado sem o usuário pedir.** Instalar o app ou entrar na conta não baixa nada.

### 10.1. O que se baixa

| Item | Onde baixar |
| --- | --- |
| Faixa | Menu `...` → Baixar, ou seleção múltipla → Baixar |
| Álbum | Botão de baixar na página do álbum, ou menu `...` → Baixar álbum |
| Playlist | Botão de baixar na página da playlist, ou menu `...` → Baixar playlist |
| Favoritos | Botão de baixar no topo de Favoritos (só as **faixas** favoritas, `getStarred2`; álbuns e artistas favoritados não entram) |

* **Botão de baixar:** no topo das páginas de álbum, playlist e Favoritos, ao lado dos botões de tocar. Seta para baixo → círculo de progresso → seta preenchida quando pronto. Clicar no botão preenchido oferece **Remover download**.
* **Selo de baixado:** seta pequena nas linhas de faixa e nos cards de álbum (Seção 6.4).

### 10.2. Playlist baixada é playlist sincronizada

* Uma playlist ou Favoritos marcados como baixados ficam **sempre em dia**, sem pergunta extra: toda faixa que entra é baixada, e a faixa que sai tem a cópia apagada.
* **Exceção:** a cópia não é apagada se a faixa ainda fizer parte de outro item baixado (outra playlist, Favoritos, um álbum) ou tiver sido baixada avulsa. Cada arquivo só é apagado quando nenhum item baixado precisa mais dele.
* Para parar, o usuário remove o download do item.
* **Quando sincroniza:** a cada sincronização leve (Seção 12.4). O app relê com `getPlaylist` só as playlists baixadas cuja data `changed` mudou. Mudanças feitas no próprio app (adicionar a uma playlist baixada, favoritar com Favoritos baixado) baixam na hora.
* Álbuns baixados seguem a mesma regra, a cada sincronização completa.

### 10.3. Arquivos e fila de download

* **Pasta:** dentro da pasta de dados do app, uma subpasta por servidor + usuário (como o banco, Seção 12.4): `%APPDATA%` no Windows, `~/.local/share` no Linux, armazenamento privado do app no Android (sem pedir permissão; apagado ao desinstalar). No desktop, a pasta pode ser trocada em Configurações → Downloads.
* **Nomes pelo ID da faixa**, nunca pelo título: renomear algo no servidor não quebra nada. Arquivos com nomes legíveis são função do "Salvar no computador...".
* As capas dos itens baixados ficam na mesma pasta, fora do limite do cache de capas, para funcionarem offline.
* **Fila:** no máximo 2 arquivos ao mesmo tempo; cada um é gravado em `.part` e renomeado no fim. A fila continua de onde parou ao reabrir o app. Uma faixa que falha tenta de novo na próxima sincronização.
* **Espaço:** sem limite fixo. Com menos de **1 GB** livre no disco, os downloads pausam e aparece um aviso com **Gerenciar downloads** (abre Baixados).

### 10.4. Tocar e modo offline

* Ao tocar uma faixa baixada, o app usa a cópia local, **com ou sem conexão** (economiza dados e troca de faixa na hora).
* **Modo offline automático:** sem conexão com o servidor, o app entra em modo offline, mostra um aviso discreto no topo e exibe **apenas o conteúdo baixado** em todas as listas e na busca (nada de itens acinzentados). Ao reconectar, sai do modo offline sozinho.
* O **Início**, que depende do servidor, mostra no modo offline um cartão "Você está offline" com o botão **Ir para Baixados**.
* Ao restaurar uma fila no modo offline, as faixas não baixadas são puladas.
* Reproduções no modo offline ficam no histórico local e aguardam o `scrobble` (Seção 5.7). Favoritar e editar playlists ficam ocultos no modo offline.
* A página **Baixados** (Seção 6.8) fica sempre disponível.

---

## 11. Playlists Automáticas `[v0.2]`

Criadas e configuradas em **Configurações → Playlists automáticas**. Aparecem na barra lateral com o subtítulo `⚡ Playlist automática` e são salvas **no servidor** como playlists normais (em outros apps aparecem como playlists comuns).

### 11.1. Recaps (retrospectivas periódicas)

* Uma playlist nova a cada período com as faixas **mais ouvidas** naquele intervalo.
* Períodos: **mensal**, **semestral**, **anual** (o usuário liga os que quiser). Tamanho configurável (20, 50, 100).
* Depois de criado, o recap **não muda** (ex.: "Recap Outubro 2026", "Recap 2026").

### 11.2. Playlists vivas

* Recalculam-se **uma vez por dia** (e ao abrir o app, se a última atualização tiver mais de 24h). Primeiro tipo: **"Mais escutadas"**, com as N faixas mais ouvidas (N configurável).
* **Download:** como qualquer playlist (Seção 10.2), uma playlist viva baixada fica sincronizada: faixas que entram são baixadas; quando uma faixa sai, o download é apagado, **exceto** se ela fizer parte de outro item baixado ou tiver sido baixada avulsa.

### 11.3. Motor extensível

* Novos tipos devem poder ser adicionados sem reescrever o motor. Cada tipo é uma regra: fonte de dados (histórico, favoritos, metadados), período, ordenação e tamanho.
* Regras criadas pelo usuário reaproveitarão o construtor de filtros (Seção 7).

### 11.4. Implementação e limitação

* A API Subsonic só guarda `playCount` e `played` por faixa, sem histórico por data. O app grava **cada reprodução com data e hora no SQLite local**, desde a v0.1.
* Os recaps só contam reproduções feitas pelo Parlo Player, a partir da instalação, e cada computador calcula com o seu histórico. Solução futura: endpoint de histórico no servidor próprio ou integração com ListenBrainz.

---

## 12. Requisitos Técnicos

### 12.1. Áudio

* **Gapless** e **pré-carregamento** da próxima faixa.
* **ReplayGain** (desligado, faixa, álbum ou automático, com pré-amplificação), com dados das extensões OpenSubsonic.
* Dispositivo de saída selecionável e modo exclusivo no Windows (Seção 6.10).
* Formatos: FLAC, ALAC, MP3, AAC, Opus, OGG, WAV.
* Qualidade configurável, separada para streaming e download `[v0.2]`: original ou convertida pelo servidor (`format`, `maxBitRate`).
* `[Depois]` crossfade e equalizador.

### 12.2. Integração com o sistema

* **Linux:** MPRIS (teclas de mídia, widget do desktop, KDE Connect).
* **Windows:** SMTC (painel de mídia, teclas de mídia, tela de bloqueio) e **botões na miniatura da barra de tarefas** (Anterior, Play/Pause, Próxima) `[v0.2]`.
* **Segundo plano:** fechar a janela **não encerra** o app; ele continua tocando, com ícone e controles na bandeja. Na primeira vez, uma notificação avisa o usuário. Para encerrar: "Sair" no menu da bandeja.
* **Atalhos:** Espaço (play/pause), Ctrl+K (busca), Ctrl+B (abrir/fechar Tocando Agora), Ctrl+→ / Ctrl+← (próxima/anterior), ← / → (±5 s).
* **Android:** controles na notificação, na tela de bloqueio e nos botões do fone (Anterior e Próxima passam pela fila do app). Pausa ao desconectar o fone e durante ligações, voltando sozinho no fim da ligação. Continua tocando com a tela apagada e ao sair do app pelo gesto de voltar ou pelo botão Home. Fechar o app pela lista de recentes **para a música** (limitação do Tauri, que não recria a tela no mesmo processo).
* `[Depois]` Discord Rich Presence.

### 12.3. Desempenho (metas)

* Abrir em menos de 2 s com o cache pronto.
* Rolagem fluida com 50 mil faixas (listas virtualizadas).
* Memória bem abaixo de apps Electron como o Feishin.

### 12.4. Cache e dados locais (SQLite)

* Metadados da biblioteca, histórico de reproduções (com data e hora), preferências e estado das playlists automáticas.
* **Um banco por servidor + usuário**, na pasta de dados do app. "Sair" apaga as credenciais, mas **não** o banco, para o histórico de reproduções não se perder.
* **Sincronização em dois níveis:**
  * **Completa:** artistas, álbuns e faixas. Roda no primeiro login, quando a data do último scan do servidor (`getScanStatus`) muda, e no máximo uma vez por dia (para pegar `playCount` alterado por outros apps).
  * **Leve:** favoritos (`getStarred2`) e playlists (`getPlaylists`). Roda a cada abertura do app, porque mudam sem novo scan do servidor (ex.: favoritar no Symfonium).
* Itens removidos do servidor são apagados do cache ao final de uma sincronização completa bem-sucedida.
* Cada registro guarda as colunas usadas pelo app e o **JSON original** da API, para aproveitar campos novos sem ressincronizar.
* Na primeira sincronização, a interface mostra o progresso (Seção 6.11); as seguintes rodam em segundo plano.
* Capas em cache no disco, limite configurável (padrão: 500 MB). A interface pede as capas ao backend por um **protocolo próprio do app** (ex.: `cover://<id>?size=300`); o backend busca no servidor com `getCoverArt`, guarda no cache e devolve a imagem. Assim, as credenciais nunca aparecem em URLs da interface e as capas funcionam offline depois de carregadas.
* **Fonte da interface** empacotada junto com o app (sem depender de serviços externos de fontes).

### 12.5. Segurança

* Senha no cofre do sistema, nunca em texto.
* Autenticação Subsonic por token + salt.
* Aceita HTTP na rede local, com aviso discreto quando não for HTTPS.

### 12.6. Erros e estados vazios

* Servidor fora do ar: modo offline.
* Capa que não carrega: placeholder neutro no estilo do app.
* Seções vazias: mensagem curta explicando como preencher.

### 12.7. Idioma e distribuição

* Interface em **português e inglês** desde o início.
* Windows: instalador e versão portátil. Linux: AppImage e Flatpak.
* `[Depois]` atualização automática.

### 12.8. Controle remoto pela rede `[Depois do v0.1]`

O celular mostra e controla o que o computador está tocando, quando os dois estão na **mesma rede**.

**Botão no Tocando Agora (celular):** sem conexão, o ícone do controle remoto fica numa moldura arredondada de borda fina, como a da marca do Parlo. Conectado, o botão vira uma pílula mais larga (cerca de 2/3 da linha) com a capa da música do computador, "Tocando em [computador]:" em letra pequena e o nome da música embaixo. Tocar nele abre o controle remoto.

* **No computador:** o app abre um servidor local (WebSocket, porta 47410, ou outra se estiver ocupada) e se anuncia por **mDNS** (`_parlo-remote._tcp`) enquanto há alguém conectado ao servidor de música. O anúncio leva o nome do computador e um código da conta (hash do usuário), nunca o usuário ou a senha. Ao fechar o app, o anúncio sai na hora. Na primeira vez, o Windows pede para liberar o Parlo no firewall (redes privadas).
* **No celular:** enquanto o Tocando Agora está aberto, o app procura computadores e lista só os **da mesma conta**. Aparece então um botão de computador entre "Adicionar à playlist" e "Mais opções". Com um computador, o toque conecta direto; com vários, abre a lista para escolher.
* **Tela de controle** (sobre o Tocando Agora; Voltar ou ˅ fecham): "Tocando em [computador]", capa, música e artista, progresso (só mostra), Anterior, Play/Pause, Próxima, **volume do computador** e A seguir (a música atual e as próximas 100; tocar numa delas pula para ela no computador). Tudo atualiza ao vivo.
* **Segurança:** o computador manda um número aleatório e o celular responde com um hash dele com a senha da conta (`md5("parlo-remote:" + número do PC + ":" + número do celular + ":" + senha)`). A senha não trafega, e o prefixo fixo impede que a resposta sirva como token Subsonic. Uma resposta errada espera 1 s. No máximo 8 celulares ao mesmo tempo.
* **Erros na tela:** computador inalcançável (rede ou firewall), outra conta, ninguém conectado no computador, versões diferentes do app, conexão perdida; com "Tentar de novo".
* `[Depois]` **Por usuário, fora da rede:** a API Subsonic não tem canal de controle ao vivo (`savePlayQueue` só guarda fila e posição; `jukeboxControl` toca no próprio servidor). O caminho previsto é digitar o endereço do computador, que funciona por VPN (ex.: Tailscale) com o mesmo protocolo; um servidor intermediário (relay) só se isso não bastar.

---

## 13. Limitações Conhecidas do Navidrome (API Subsonic)

Verificado na documentação oficial (navidrome.org/docs/developers/subsonic-api):

* **Usuários:** `getUser` / `getUsers` retornam só o usuário autenticado; não há criar/editar/remover usuários. A tela de Contas exige a **API nativa do Navidrome** ou o servidor próprio futuro.
* **Acesso de convidado** e **lista de usuários no login** são recursos de servidor, não de cliente.
* **Busca:** `search2` / `search3` só fazem autocompletar simples (motivo do cache local).
* **Top músicas e similares:** `getTopSongs`, `getSimilarSongs`, `getSimilarSongs2` exigem integração com Last.fm no servidor (motivo do fallback local).
* **`getArtistInfo2`:** exige integrações externas (fotos e biografias podem faltar).
* **Reproduções:** só contam via `scrobble` com `submission=true`.
* **IDs:** sempre strings (nunca converter para inteiro).

---

## 14. Escopo por Versão

### v0.1 (MVP)

* Login, sincronização da biblioteca e cache local.
* App shell completo (sidebar, Topbar com busca, Player Bar com capa compacta e expandida).
* Reprodução com as regras da Seção 5, shuffle, repeat, gapless, retomada e scrobble.
* Histórico local gravado desde o primeiro dia.
* Tocando Agora (A Seguir, Letra, Relacionados).
* Telas: Início, Músicas, Álbuns, Artistas, página do artista, página de álbum/playlist, Favoritos.
* Busca (página de resultados enquanto digita), busca rápida e ordenação nas listas.
* Menus `...`, favoritar, criar/editar playlists, salvar mix.
* MPRIS/SMTC, bandeja/segundo plano, atalhos.
* Configurações (Seção 6.10): Geral, Aparência (organizar Home e barra lateral, densidade, escala), Reprodução e áudio, Streaming, Servidor e conta, Sincronização, Biblioteca (resumo, pastas, cache) e Sobre.
* Visual Swing Music com um tema escuro fixo; português e inglês.

### v0.2

* Downloads, modo offline e página Baixados.
* Playlists automáticas (recaps e playlists vivas).
* Filtros avançados por metadado.
* Botões na miniatura da barra de tarefas do Windows.
* Configurações: Biblioteca (rescan e metadados), Playlists automáticas e Downloads.

### Depois

* Temas, cor de destaque e cor tirada da capa.
* Personalizar atalhos de teclado.
* Vários servidores.
* Contas (gestão de usuários).
* Alternar grade/lista em Álbuns, crossfade, equalizador, Discord Rich Presence, atualização automática.

---

## 15. Itens em Aberto

* [ ] **Temas:** quais temas prontos e o que mais da aparência o usuário pode mudar (logo etc.), além do que está na Seção 6.10.
* [ ] **Playlists manuais:** reordenar faixas por drag-and-drop dentro da página da playlist?
* [ ] **Novos tipos de playlist automática** além de recaps e "Mais escutadas".

---

## 16. Registro de Decisões

| Data | Decisão |
| --- | --- |
| 17/10/2026 | Clique simples em faixa substitui a fila pelo contexto inteiro; Anterior volta às faixas anteriores; clicar em A Seguir só pula. |
| 17/10/2026 | Fila restaurada ao reabrir, com música pausada (`savePlayQueue`). |
| 17/10/2026 | Servidor alvo: Navidrome (e servidor próprio futuro). |
| 17/10/2026 | Seleção múltipla com Ctrl/Shift + clique. |
| 17/10/2026 | Colunas da tabela de Músicas e comportamento do shuffle. |
| 17/10/2026 | Menus `...` de faixa, álbum, artista e playlists; abrem também pelo clique direito. |
| 17/10/2026 | "Baixar" = cópia offline dentro do app; modo offline automático mostra só o baixado. |
| 17/10/2026 | Sidebar com 7 itens: Baixados entre Artistas e Configurações. |
| 17/10/2026 | Ferramentas de lista (busca em todos os metadados, filtros manuais, ordenação por colunas) em Músicas, Álbum e Playlist. |
| 18/10/2026 | Toda tela permite aleatorizar; mix salvável como playlist; máximo de 100 faixas. |
| 18/10/2026 | Páginas Álbuns, Artistas (cards quadrados), página do artista (estilo YouTube Music). |
| 18/10/2026 | Swing Music como referência principal de estética; YouTube Music fica como referência de estrutura. |
| 18/10/2026 | Capa da faixa atual com modo compacto (Player Bar) e expandido (base da sidebar). |
| 18/10/2026 | Favoritos e Baixados no estilo Swing Music (Recentes, Álbuns, Músicas, Artistas). |
| 18/10/2026 | Busca no estilo Swing Music com melhor resultado. |
| 18/10/2026 | Playlists automáticas: recaps periódicos e playlists vivas diárias, salvas no servidor. |
| 18/10/2026 | O servidor é a fonte da verdade para tudo o que o usuário cria. |
| 18/10/2026 | Estrutura das Configurações (Geral, Reprodução, Downloads, Biblioteca, Sobre). |
| 18/10/2026 | Stack: Tauri 2 + Svelte + Rust + libmpv + souvlaki + SQLite. |
| 18/10/2026 | App roda em segundo plano ao fechar a janela, com aviso ao usuário. |
| 18/10/2026 | Escopo v0.1 / v0.2 / depois. |
| 18/10/2026 | Logo definido (duas claves formando "PP"); índigo do logo vira a cor de destaque. |
| 18/10/2026 | Paleta base: fundo `#000000`, destaque `#3E4095` (fundos) e `#8183CB` (texto/ícones). |
| 18/10/2026 | Sincronização em dois níveis (completa e leve); um banco por servidor + usuário, preservado ao sair. |
| 18/10/2026 | Anterior volta ao início da faixa após 3 s; fim da fila para sem repeat; scrobble conta tempo realmente ouvido e reenvia se falhar. |
| 18/10/2026 | Restauração da fila: a mais recente vence (local ou servidor), permitindo continuar de outro dispositivo; filas grandes salvas por POST. |
| 18/10/2026 | Baixados oculto na sidebar até a v0.2; capas servidas pelo backend via protocolo próprio com cache; fonte empacotada. |
| 18/10/2026 | Regras detalhadas da Home: 20 itens por carrossel, mistura de Ouvir de novo, contexto ao clicar em faixa, origem dos dados. Home construída antes das demais telas. |
| 18/10/2026 | Home: seções de faixas em lista 3×4 com "Tocar tudo"; seções de álbuns/artistas com "Ver mais" abrindo grade completa (referência YouTube Music). |
| 18/10/2026 | Home revisada: Ouvir de novo só com faixas (mais tocadas nos últimos 30 dias), com Tocar tudo; Músicas favoritas em 2º. Visual atual dos carrosséis mantido. |
| 18/10/2026 | Página de álbum/playlist: separador de discos, artista da faixa em coletâneas, colunas por tipo, pílula de gênero sem ação na v0.1, tracklist virtualizada reutilizável. |
| 18/10/2026 | Página Álbuns: v0.1 com busca, ordenação e selo de favorito; filtros na v0.2; ordem aleatória estável até nova escolha. |
| 18/10/2026 | Tocando Agora detalhado (referência YouTube Music): fila completa virtualizada, salvar fila com nome sugerido, letra clicável para pular, Relacionados em 4 seções. |
| 19/10/2026 | Favoritos: Tocar tudo e Aleatório no cabeçalho, 10 músicas na tabela com Ver tudo, Ver mais em álbuns/artistas, item desfavoritado permanece até sair da página, sincronização leve ao abrir. |
| 19/10/2026 | Artistas e página do artista: filtros avançados na v0.2; lista única do artista ordenada por reproduções (Tocar, Top 5 e Ver todas); biografia como texto limpo; Álbuns × Singles e EPs; info do artista em cache por 7 dias. |
| 20/10/2026 | Configurações por setores (Geral, Aparência, Reprodução e áudio, Streaming, Servidor e conta, Sincronização, Biblioteca, Playlists automáticas, Downloads, Sobre), com busca e "Restaurar padrões". Ordem da Home e da barra lateral configurável já na v0.1. Setores futuros ocultos até existirem. Temas e cor tirada da capa ficam para depois. |
| 20/10/2026 | Busca: página de resultados atualizada enquanto digita (sem painel suspenso), Álbuns antes de Artistas na aba Top, busca sem acentos e por palavras em qualquer ordem, regra do melhor resultado, "Ver todos" por seção. |
| 20/10/2026 | Tocando Agora: brilho ambiente com as cores da capa atrás dela (só na coluna esquerda, esmaecido nas bordas, troca em ~600 ms), desligável em Aparência. |
| 21/10/2026 | Menus `...` revisados: itens agrupados; "Salvar no computador..." (arquivo original, v0.1) em faixa, álbum, playlist e seleção; "Abrir no Navidrome" em faixa, álbum e artista; Rádio do artista; menu para seleção múltipla; submenu Adicionar à playlist com aviso de duplicadas. |
| 22/10/2026 | Player Bar redesenhada pelo autor, simétrica em 5 zonas: faixa atual; Adicionar à playlist, Repetir e Aleatório; transporte; Favoritar, Volume (slider em popover) e `...`; próxima faixa espelhada à direita. Seta ▲/▼ removida. Sem rótulo na próxima faixa; clicar nela toca a próxima; área vazia abre/fecha o Tocando Agora; roda do mouse sobre a barra ajusta o volume. |
| 22/10/2026 | Atalho Ctrl+B abre e fecha o Tocando Agora, para o acesso pelo teclado sem a seta ▲/▼. |
| 22/10/2026 | Três jeitos de tocar com nomes fixos em todo o app: Tocar tudo, Em ordem aleatória (ordem dos grupos) e **Mix Incrível / Awesome Mix** (todas as faixas misturadas, até 100), que substitui "Mix aleatório" e "Aleatório". O botão Aleatório da Player Bar continua sendo o modo de embaralhar a fila. |
| 04/11/2026 | Layout de celular (Android) abaixo de ~700px: 4 abas embaixo (Início, Busca, Biblioteca, Favoritos), Configurações no Perfil, Mini Player acima das abas, Tocando Agora em tela cheia com A Seguir/Letra/Relacionados numa gaveta, `...` sempre visível e seleção múltipla segurando uma faixa. Referências: YouTube Music e Symfonium. |
| 04/11/2026 | Tocando Agora no celular: o brilho com a capa desfocada vira uma cor única, a predominante da capa, em degradê suave sobre o fundo (padrão do YouTube Music). O desktop mantém o brilho ambiente. |
| 04/11/2026 | Tocando Agora no celular: o degradê cobre a tela inteira; o topo fica só com a **˅** ("Tocando de" só em A Seguir); arrastar para baixo fecha a tela e para cima abre a gaveta; a trilha da barra de progresso em cinza translúcido, como no YouTube Music. |
| 06/11/2026 | Gaveta do Tocando Agora no celular: arrastar para os lados troca entre A Seguir, Letra e Relacionados. |
| 07/11/2026 | Sem conexão com o servidor: o app tenta de novo sozinho (5 s, 10 s, 30 s e depois a cada 60 s, e ao voltar a rede ou o app) e o aviso some quando o servidor responde. No celular, puxar o Início para baixo recarrega a tela, com a logo do Parlo pulsando no lugar do spinner. |
| 09/11/2026 | Celular: no topo das páginas das abas, a logo do Parlo (símbolo e nome) substitui o título, como no YouTube Music (a Busca mantém o campo). A linha de progresso do Mini Player aceita toque e arrasto para mudar a posição da música. |
| 10/11/2026 | Celular: a marca do Parlo ganha a moldura da marca do desktop e aparece também no topo do Tocando Agora, ao lado da seta de fechar. |
| 11/11/2026 | Tocando Agora no celular: sem a seta de fechar; a marca do Parlo fica no mesmo lugar que no topo do Início. Fechar: arrastar para baixo ou voltar do Android. |
| 11/11/2026 | Mini Player no celular: fundo com a cor da capa e o mesmo degradê do Tocando Agora. |
| 21/11/2026 | Controle remoto pela rede (Seção 12.8): o celular encontra por mDNS o computador da mesma conta e controla play/pause, anterior/próxima, volume e A seguir. Por usuário fora da rede fica para depois (endereço manual via VPN). |
| 22/11/2026 | Botão do controle remoto no Tocando Agora do celular: sem conexão, o ícone numa moldura como a da marca do Parlo; conectado, vira uma pílula com a capa, "Tocando em [computador]:" e o nome da música. |
| 20/12/2026 | Baixados vira a biblioteca offline no estilo YouTube Music (espaço, pílulas, lista de itens baixados), no lugar do estilo Swing Music. No celular, segurar a aba Biblioteca alterna para ela; no desktop, item da barra lateral. |
| 20/12/2026 | Nada baixa sem o usuário pedir; playlist ou Favoritos baixados ficam sempre sincronizados, e uma cópia só é apagada quando nenhum item baixado precisa dela. |
