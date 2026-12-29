import { soNome } from './animeNomes.js';

// Abre um episódio pra assistir: no app, numa janela com bloqueio de anúncio; num navegador
// comum (modo de desenvolvimento), numa aba nova.
export function ehDesktop() {
  return !!(typeof window !== 'undefined' && window.centralDesktop?.ehDesktop);
}

// Serviços pagos: abrem na janela do app, que toca vídeo protegido e guarda o login.
const OFICIAIS = ['crunchyroll.com', 'netflix.com', 'primevideo.com', 'amazon.com', 'amazon.co.jp', 'disneyplus.com', 'hbomax.com', 'max.com'];
export function ehOficial(url) {
  try {
    const host = new URL(url).hostname;
    return OFICIAIS.some((s) => host === s || host.endsWith('.' + s));
  } catch { return false; }
}

// A AniList costuma mandar a Prime Video pra loja da Amazon de outro país, onde a conta do Brasil
// não entra e a página não existe aqui. Nesses casos procura o anime pelo nome na Prime Video.
// Link regional (/region/fe, /-/es) vira o normal.
export function linkCerto(url, titulo) {
  try {
    const u = new URL(url), host = u.hostname.replace(/^www\./, '');
    if (/^amazon\.[a-z.]+$/.test(host) && titulo) return 'https://www.primevideo.com/search?phrase=' + encodeURIComponent(soNome(titulo));
    if (host === 'primevideo.com') { u.pathname = u.pathname.replace(/^\/(region|-)\/[a-z]{2}(?=\/)/, ''); return u.href; }
  } catch { /* link estranho: abre como está */ }
  return url;
}

// Aba Login: só no app que guarda o login dos serviços.
export function temLogins() { return !!(ehDesktop() && window.centralDesktop.entrar); }
export function entrarNaConta(servico) { return window.centralDesktop.entrar(servico); }

const tocaOficial = () => !!(ehDesktop() && window.centralDesktop.tocaOficial);

// A página de cada anime num serviço oficial, como a AniList informa. (Esses sites barram
// leitura automática, então a busca do app não entra neles.)
export function paginasOficiais(site, animes) {
  const dominio = (u) => { try { return new URL(u).hostname.split('.').slice(-2).join('.').replace(/^amazon\.com$/, 'primevideo.com'); } catch { return ''; } };
  const itens = (animes || []).flatMap((a) => (a.streaming || [])
    .filter((x) => dominio(x.url) === dominio(site.home))
    .map((x) => ({ url: x.url, titulo: a.titulo, exato: true, audio: null, anime: a })));
  return itens.filter((i, n) => itens.findIndex((o) => o.url === i.url) === n);
}

// animeId (opcional): mede a qualidade do vídeo enquanto toca, pra recomendação.
export function abrirLeitura(url, titulo = '', animeId) {
  if (!url) return false;
  url = linkCerto(url, titulo);
  if (ehOficial(url) && !tocaOficial()) return abrirExterno(url);
  if (ehDesktop() && window.centralDesktop?.abrirLeitor) {
    window.centralDesktop.abrirLeitor(url, titulo, animeId);
    return true;
  }
  window.open(url, '_blank', 'noopener');
  return false;
}

// Assistir tentando VÁRIOS nomes: no app de desktop, tenta buscar o anime por
// cada nome (inglês, romaji, japonês, PT…) e para no primeiro que achar. No
// navegador comum não dá pra detectar resultado de outro site, então abre o 1º.
export function abrirLeituraBusca(urls, titulo = '', animeId) {
  const lista = (urls || []).filter(Boolean);
  if (lista.length === 0) return false;
  if (ehOficial(lista[0]) && !tocaOficial()) return abrirExterno(lista[0]);
  if (ehDesktop() && window.centralDesktop?.abrirLeitorBusca) {
    window.centralDesktop.abrirLeitorBusca(lista, titulo, animeId);
    return true;
  }
  window.open(lista[0], '_blank', 'noopener');
  return false;
}

// Crunchyroll, Netflix, JustWatch e afins: dentro do app quando ele toca vídeo protegido.
export function abrirServico(url, titulo = '', animeId) {
  return tocaOficial() ? abrirLeitura(url, titulo, animeId) : abrirExterno(linkCerto(url, titulo));
}

// Abre no navegador padrão do sistema.
export function abrirExterno(url) {
  if (!url) return false;
  if (ehDesktop() && window.centralDesktop?.abrirExterno) {
    window.centralDesktop.abrirExterno(url);
    return true;
  }
  window.open(url, '_blank', 'noopener');
  return false;
}

// Ler os resultados de outro site só é possível no app de desktop.
export function podeLerSites() { return ehDesktop() && !!window.centralDesktop?.buscarNoSite; }
export function buscarNoSite(pedido) { return window.centralDesktop.buscarNoSite(pedido); }

// Abre o anime escondido e vê no player se tem legenda em português.
export function podeVerLegenda() { return ehDesktop() && !!window.centralDesktop?.verLegenda; }
export function verLegenda(url, animeId) { return window.centralDesktop.verLegenda(url, animeId); }

// Texto do aviso embaixo dos botões, conforme o modo.
export function avisoLeitura(url) {
  if (ehOficial(url)) return tocaOficial() ? 'Abre numa janela do app. Entre na sua conta uma vez, e o login fica salvo.' : 'Abre no seu navegador, onde sua conta fica logada.';
  return ehDesktop()
    ? 'Abre numa janela do app: sem anúncio, sem abas e sem downloads.'
    : 'Abre o site em uma nova aba do navegador.';
}
