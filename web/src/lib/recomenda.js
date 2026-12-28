// Escolhe o melhor lugar pra assistir um anime, com o que se sabe de verdade:
//  - serviço oficial que a AniList lista pro anime;
//  - sites do usuário que têm o anime, com a qualidade medida no player do app.

import { ehOficial } from './leitor.js';

// Só serviços que funcionam no Brasil. "qualidade" só onde o próprio serviço informa.
const OFICIAIS = [
  { re: /crunchyroll/i, nome: 'Crunchyroll', qualidade: 'até Full HD' },
  { re: /netflix/i, nome: 'Netflix', qualidade: 'Full HD' },
  { re: /prime video|primevideo|amazon/i, nome: 'Prime Video' },
  { re: /disney/i, nome: 'Disney+' },
  { re: /hbo|\bmax\b/i, nome: 'HBO Max' },
];

export function oficiaisDe(streaming) {
  return OFICIAIS.flatMap((o) => {
    const s = (streaming || []).find((x) => o.re.test(x.site || ''));
    return s ? [{ ...o, url: s.url, oficial: true }] : [];
  });
}

export const nomeQualidade = (h) => (!h ? null : h >= 2160 ? '4K' : h >= 1080 ? `Full HD (${h}p)` : h >= 720 ? `HD (${h}p)` : `${h}p`);

const hostDe = (home) => { try { return new URL(home).hostname.replace(/^www\./, ''); } catch { return ''; } };
// O site pode ter mudado de endereço: vale a medida do link achado e a do cadastro.
export function alturaMedida(qualidade, site, animeId, link) {
  const qs = [link, site.home].map((u) => qualidade?.[hostDe(u)]).filter(Boolean);
  return Math.max(0, ...qs.map((q) => q.animes?.[animeId] || 0)) || Math.max(0, ...qs.map((q) => q.max || 0));
}

// Lista em ordem: oficial primeiro, depois quem tem a melhor imagem. Site nunca
// medido fica acima de site medido abaixo de HD. Só entra site onde o anime foi achado.
export function recomendar({ streaming, sites, res, qualidade, animeId, preferido }) {
  // Serviço oficial cadastrado como site já vem pela AniList.
  const meus = (sites || []).filter((s) => !ehOficial(s.home)).flatMap((s) => {
    const item = res?.[s.id]?.itens?.find((i) => i.exato);
    return item ? [{ id: s.id, nome: s.nome, url: item.url, titulo: item.titulo, audio: item.audio, altura: alturaMedida(qualidade, s, animeId, item.url), preferido: s.id === preferido }] : [];
  });
  const peso = (o) => o.altura || 700;
  meus.sort((x, y) => peso(y) - peso(x) || y.preferido - x.preferido);
  return [...oficiaisDe(streaming), ...meus];
}
