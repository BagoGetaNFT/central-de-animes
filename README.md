# 📺 Central de Animes

App de Windows, em português, pra acompanhar animes: o que passa na semana, o que vem na próxima
temporada, quais mangás vão virar anime e onde assistir. Um arquivo só, sem instalar.

**[⬇️ Baixar o app](https://github.com/BagoGetaNFT/central-de-animes/releases/latest)**

![Tela inicial, com os favoritos que têm episódio novo](imagens/inicio.jpg)

## O que tem

- **Pesquisa** com sugestões enquanto você digita, por nome em inglês, japonês ou português
- **Favoritos** com aviso de episódio novo e controle do que você já viu
- **Animes da semana**, **calendário** da temporada atual e da próxima
- **Lançamentos** e **adaptações** de mangá, manhwa e manhua: o que já virou anime e o que ainda vai virar
- **Onde assistir**: mostra os serviços oficiais de cada anime, procura nos sites que você cadastrar e
  recomenda o melhor, com prioridade pra temporada certa, legenda em português e qualidade
- **Site novo sem configurar**: cole o link e o app descobre sozinho como aquele site pesquisa
- **Legenda em português** ligada sozinha quando o player tem
- **Login** uma vez só na Netflix, Prime Video, Crunchyroll, Disney+ e HBO Max. A senha vai direto pro
  serviço: o app não vê nem guarda
- **Janela de assistir** com bloqueio de anúncio, de aba nova e de download
- Sinopse traduzida pra português (tradução automática), capas +18 desfocadas e backup automático

## Como é por dentro

| Animes da semana | Calendário da temporada |
|:---:|:---:|
| ![Animes da semana, separados por dia](imagens/semana.jpg) | ![Calendário da próxima temporada](imagens/calendario.jpg) |
| **Pesquisa com sugestões** | **Página do anime** |
| ![Sugestões aparecendo enquanto digita](imagens/pesquisa.jpg) | ![Site recomendado e a lista de onde assistir](imagens/anime.jpg) |
| **Adaptações: já lançou e vai ganhar** | **Login dos serviços** |
| ![Mangás que já viraram ou vão virar anime](imagens/adaptacoes.jpg) | ![Aba pra entrar na Netflix, Prime Video, Crunchyroll e outros](imagens/login.jpg) |

## Como usar

1. Baixe o `Central de Animes.exe` em [**Releases**](https://github.com/BagoGetaNFT/central-de-animes/releases/latest) e dê dois cliques.
2. O Windows pode mostrar um aviso azul, porque o app não tem assinatura paga. Clique em
   **Mais informações** e em **Executar assim mesmo**.

Precisa do Windows 10 ou 11 com o WebView2, que já vem no Windows 11. Se faltar, o app avisa e abre a
página da Microsoft.

O app não hospeda nem fornece vídeo. Ele vem com Crunchyroll e Netflix, que pedem a sua própria conta,
e você pode cadastrar outros sites em **Configurações**. Use só sites que você tem direito de acessar.

## Seus dados

Favoritos, sites e episódios vistos ficam só no seu PC, em `%LOCALAPPDATA%\com.centraldeanimes.rust`.
Pra funcionar, o app consulta a AniList (dados dos animes), o MyMemory (traduz a sinopse), as listas
públicas de bloqueio de anúncio e os sites que você abrir.

## Gerar o app

Precisa do [Rust](https://rustup.rs) (com as Build Tools da Microsoft) e do [Node.js](https://nodejs.org) 22 ou mais novo.

```
node gerar.mjs     # gera "pronto/Central de Animes.exe"
cargo test         # testes (rode o gerar uma vez antes, pra criar a pasta telas)
```

- `src/` é o app em Rust com [Tauri](https://tauri.app): janelas, bloqueio de anúncio, banco e API local
- `web/` são as telas, em React com Tailwind

As capas nas fotos são dos seus respectivos donos. Dados dos animes: [AniList](https://anilist.co). Este projeto não tem ligação com a AniList, a
Crunchyroll ou a Netflix.
