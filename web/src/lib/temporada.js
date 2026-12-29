// De qual temporada é cada título e cada link. Sem isso o app recomendaria, na ficha da
// 1ª temporada, uma página que só tem a 2ª.
import { soNome } from './animeNomes.js';

const ROMANOS = { II: 2, III: 3, IV: 4, V: 5, VI: 6 };
const EXTENSO = ['first', 'second', 'third', 'fourth', 'fifth', 'sixth'];
const NUMERO = [
  /\bseason\s*(\d{1,2})\b/i,
  /\b(\d{1,2})\s*(?:st|nd|rd|th)\s+season\b/i,
  /\b(\d{1,2})\s*[ªºa]?\s*temporada\b/i,
  /\btemporada\s*(\d{1,2})\b/i,
  /第\s*(\d{1,2})\s*期/,
  /(\d{1,2})\s*期/,
];

export function numeroDoTitulo(texto) {
  const t = (texto || '').trim();
  for (const re of NUMERO) {
    const m = t.match(re);
    if (m) return Number(m[1]) || null;
  }
  const extenso = EXTENSO.indexOf(t.match(/\b(\w+)\s+season\b/i)?.[1].toLowerCase());
  if (extenso >= 0) return extenso + 1;
  return ROMANOS[t.match(/\s(II|III|IV|V|VI)$/)?.[1]] || null;
}

// extra = o que o servidor sabe das temporadas vizinhas (null sem internet).
export function infoTemporada(anime, extra) {
  const doTitulo = [anime.titulo, anime.ingles, anime.romaji, anime.nativo].map(numeroDoTitulo).find(Boolean);
  const numero = doTitulo || (extra?.prequela === false ? 1 : null);
  return { numero, continuacao: numero > 1 || !!extra?.prequela };
}

// Títulos inteiros deste anime que nenhuma temporada vizinha também usa.
export function titulosProprios(anime, extra) {
  const deles = new Set((extra?.vizinhas || []).map((v) => limpo(v.titulo)));
  return extra?.vizinhas ? [anime.titulo, anime.ingles, anime.romaji].filter((t) => t && !deles.has(limpo(t))) : [];
}

const IDIOMA = /^\/[a-z]{2}(-[a-z]{2,3})?(?=\/)/i;
function pagina(url) {
  try {
    const u = new URL(url);
    return (u.hostname.replace(/^www\./, '') + u.pathname.replace(/\/ref=.*$/, '').replace(IDIOMA, '').replace(/\/+$/, '')).toLowerCase();
  } catch { return ''; }
}

// 'certa' = só esta temporada usa a página; 'serie' = a página é da série inteira, então não dá
// pra saber daqui quais temporadas ela tem; 'nao' = o próprio link diz que é de outra.
export function temporadaDoLink(url, vizinhas, numero) {
  const dito = Number(String(url).match(/(?:\/season-|season_select_s)(\d{1,2})\b/i)?.[1]);
  if (dito && numero) return dito === numero ? 'certa' : 'nao';
  if (!vizinhas) return 'serie';
  const esta = pagina(url);
  return vizinhas.some((v) => (v.streaming || []).some((s) => pagina(s.url) === esta)) ? 'serie' : 'certa';
}

// ---- Resultado da busca nos sites do usuário ----

const ENFEITE = /\b(dublad[oa]|legendad[oa]|classico|hd|full|remastered|remasterizado|(19|20)\d\d)\b/g;
const limpo = (s) => (s || '').normalize('NFKD').replace(/[\u0300-\u036f]/g, '').toLowerCase()
  .replace(/[^\p{L}\p{N}]+/gu, ' ').replace(ENFEITE, ' ').replace(/\s+/g, ' ').trim();

// "Nome 2ª Temporada Dublado HD - Todos os Episódios" -> "Nome 2ª Temporada"
const SOBRA = /[\s([\-–—|:]*\b(dublad[oa]|legendad[oa]|full\s*hd|hd|(19|20)\d\d|todos os epis[oó]dios|online|completo)\b[\s)\]]*$/i;
function semSobra(titulo) {
  let t = titulo.trim(), antes;
  do { antes = t; t = t.replace(SOBRA, '').trim(); } while (t && t !== antes);
  return t || titulo.trim();
}

// A temporada de um resultado que é este anime; null se for outra obra. 0 = o título não diz.
function temporadaDoItem(item, nomes) {
  if (item.exato || nomes.includes(limpo(item.titulo))) return numeroDoTitulo(item.titulo) || 0;
  const titulo = semSobra(item.titulo);
  const numero = numeroDoTitulo(titulo);
  if (numero) return nomes.includes(limpo(soNome(titulo))) ? numero : null;
  const m = limpo(titulo).match(/^(.+) (\d{1,2})$/); // "Nome 2"
  return m && nomes.includes(m[1]) ? Number(m[2]) : null;
}

// completos = títulos inteiros que só este anime tem ("Naruto Shippuden", "… Final Season").
export function itemDaTemporada(itens, nomes, info, completos = []) {
  const inteiros = completos.map(limpo).filter(Boolean);
  const igual = (itens || []).find((i) => inteiros.includes(limpo(semSobra(i.titulo))));
  if (igual && info.continuacao) return { item: igual, confirmada: true };
  const meus = (nomes || []).map(limpo).filter(Boolean);
  const lista = (itens || []).map((item) => ({ item, n: temporadaDoItem(item, meus) })).filter((x) => x.n !== null);
  const semNumero = lista.find((x) => x.n === 0);
  if (!info.continuacao) {
    const certo = semNumero || lista.find((x) => x.n === 1);
    return certo ? { item: certo.item, confirmada: true } : null;
  }
  const certo = info.numero && lista.find((x) => x.n === info.numero);
  if (certo) return { item: certo.item, confirmada: true };
  return semNumero ? { item: semNumero.item, confirmada: false } : null;
}
