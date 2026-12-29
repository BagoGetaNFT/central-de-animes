// Escolhe onde assistir um anime, só com o que se sabe de verdade:
//  - serviços oficiais que a AniList lista, e se o link é da temporada pedida;
//  - sites do usuário que têm o anime, com a qualidade medida no player do app;
//  - o que o usuário marcou ("dá" ou "não dá pra assistir aqui").
import { linkCerto, ehOficial } from './leitor.js';
import { soNome } from './animeNomes.js';
import { itemDaTemporada, temporadaDoLink } from './temporada.js';

// "qualidade" só onde o próprio serviço informa. A Prime cobra muitos animes à parte, até de
// quem assina, e a AniList não diz quais: ela só é recomendada depois que o usuário confirma.
const PRINCIPAIS = [
  { chave: 'crunchyroll', nome: 'Crunchyroll', host: 'crunchyroll.com', qualidade: 'até Full HD', busca: 'https://www.crunchyroll.com/pt-br/search?q=' },
  { chave: 'netflix', nome: 'Netflix', host: 'netflix.com', qualidade: 'Full HD', busca: 'https://www.netflix.com/search?q=' },
  { chave: 'prime', nome: 'Prime Video', host: 'primevideo.com', tambem: /^amazon\.(com|com\.br|co\.jp|co\.uk|de)$/, aluguel: true, busca: 'https://www.primevideo.com/search?phrase=' },
  { chave: 'disney', nome: 'Disney+', host: 'disneyplus.com' },
  { chave: 'hbo', nome: 'HBO Max', host: 'hbomax.com', tambem: /(^|\.)max\.com$/ },
];
const FORA_DO_BRASIL = /hulu|hidive|bilibili/i;

const hostDe = (url) => { try { const u = new URL(url); return /^https?:$/.test(u.protocol) ? u.hostname.replace(/^www\./, '') : ''; } catch { return ''; } };
// O endereço manda, não o nome que veio junto: "Netflix" com link de outro site não é Netflix.
const ehDo = (o, url) => { const h = hostDe(url); return h === o.host || h.endsWith('.' + o.host) || !!o.tambem?.test(h); };

export const linkRecusado = (url, marcas) => PRINCIPAIS.some((o) => marcas?.[o.host] === false && ehDo(o, url));

// Um cartão por serviço. Os três primeiros aparecem sempre, mesmo sem a AniList listar.
export function servicosDe({ streaming, titulo, info, extra }) {
  const links = (streaming || []).filter((s) => hostDe(s.url));
  const cartao = (base, url) => {
    const marca = extra?.marcas?.[base.host];
    const temporada = marca === false ? 'nao' : marca === true ? 'certa'
      : url ? temporadaDoLink(url, extra?.vizinhas, info?.numero) : 'nao_sei';
    return {
      chave: base.chave, nome: base.nome, host: base.host, temporada, oficial: true, brasil: base.brasil !== false, conhecido: PRINCIPAIS.includes(base),
      ...(base.qualidade && { qualidade: base.qualidade }),
      ...(base.aluguel && marca == null && { aluguel: true }),
      url: url ? linkCerto(url, titulo) : base.busca + encodeURIComponent(soNome(titulo)),
    };
  };
  const usados = new Set();
  const lista = PRINCIPAIS.flatMap((o) => {
    const meus = links.filter((x) => ehDo(o, x.url)), s = meus[0];
    meus.forEach((x) => usados.add(x));
    return s || o.busca ? [cartao(o, s?.url)] : [];
  });
  // Nome de serviço conhecido com endereço de outro site: descarta.
  const outros = links.filter((s) => !usados.has(s) && !/netflix|crunchyroll|prime video|amazon|disney|hbo/i.test(s.site || '')).map((s) => cartao(
    { chave: hostDe(s.url) || s.site, nome: s.site, host: hostDe(s.url), brasil: !FORA_DO_BRASIL.test(s.site || '') }, s.url));
  return [...lista, ...outros].sort((x, y) => y.brasil - x.brasil);
}

// Os sites do usuário mais os três serviços principais que ele não cadastrou.
export function comPrincipais(sites) {
  const faltam = PRINCIPAIS.filter((o) => o.busca && !sites.some((s) => ehDo(o, s.home)));
  return [...faltam.map((o) => ({ id: o.chave, nome: o.nome, home: 'https://www.' + o.host, busca: o.busca + '{q}' })), ...sites];
}

export const nomeQualidade = (h) => (!h ? null : h >= 2160 ? '4K' : h >= 1080 ? `Full HD (${h}p)` : h >= 720 ? `HD (${h}p)` : `${h}p`);

// O site pode ter mudado de endereço: vale a medida do link achado e a do cadastro.
export function alturaMedida(qualidade, site, animeId, link) {
  const qs = [link, site.home].map((u) => qualidade?.[hostDe(u)]).filter(Boolean);
  return Math.max(0, ...qs.map((q) => q.animes?.[animeId] || 0)) || Math.max(0, ...qs.map((q) => q.max || 0));
}

// Este anime tem legenda em português neste site? true, false ou null (não sei). O que a pessoa
// marcou vale mais que tudo; site brasileiro tem; nos outros, só o que o app viu no player.
export function legendaPt(site, legendas, animeId, link) {
  if (typeof site?.legenda_pt === 'boolean') return site.legenda_pt;
  if (site?.idioma === 'pt') return true;
  const vistas = [link, site?.home].map((u) => legendas?.[hostDe(u)]?.[animeId]?.pt).filter((x) => typeof x === 'boolean');
  return vistas.length ? vistas.includes(true) : null;
}
const DIA = 86400e3;
// Ainda não olhou no player, ou já faz tempo: a legenda pode ter chegado (uma semana) ou saído (um mês),
// e quem não mostrou legenda nenhuma ganha outra chance no dia seguinte.
export function faltaVerLegenda(site, legendas, animeId, link) {
  if (typeof site?.legenda_pt === 'boolean' || !site?.idioma || site.idioma === 'pt') return false;
  const v = [link, site.home].map((u) => legendas?.[hostDe(u)]?.[animeId]).filter(Boolean);
  return !v.some((x) => Date.now() - x.em < (x.pt ? 30 : x.pt === false ? 7 : 1) * DIA);
}

// Em quantos animes o app já viu legenda em português neste site: os que mais têm são olhados primeiro.
export const jaTevePt = (legendas, url) => Object.values(legendas?.[hostDe(url)] || {}).filter((x) => x.pt).length;

// O aviso de site sem português (sem saber, não afirma nada). temPt = resposta de legendaPt().
export function idiomaDeFora(site, temPt = legendaPt(site)) {
  if (temPt !== null) return temPt ? '' : 'sem legenda em português';
  const i = site?.idioma;
  return !i || i === 'pt' ? '' : i === 'en' ? 'site em inglês' : 'site em outro idioma';
}

// "Talvez" = tem o anime, mas não dá pra saber daqui se tem esta temporada. A página da Crunchyroll
// costuma juntar a série desde a 1ª; a Netflix às vezes só tem uma temporada no meio, então perde
// pra site do usuário que tem a certa.
const NIVEL = { oficial: 0, siteFullHd: 1, crunchyrollSerie: 2, site: 3, oficialTalvez: 4, siteTalvez: 5, siteDeFora: 6, siteSemLegenda: 7, semConta: 8, semContaTalvez: 9 };

// A temporada em que a pessoa clicou vem antes da qualidade. logins = em quais serviços ela já
// entrou (null quando não dá pra saber); sem conta, o serviço fica pro fim.
export function recomendar({ streaming, titulo, sites, res, qualidade, legendas, animeId, preferido, info, extra, nomes, completos, logins }) {
  // Quem tem legenda em português de certeza vem antes de quem o app ainda não sabe.
  const daVez = info || { numero: null, continuacao: false };
  const meus = (sites || []).filter((s) => !ehOficial(s.home)).flatMap((s) => {
    const achado = itemDaTemporada(res?.[s.id]?.itens, nomes, daVez, completos);
    if (!achado) return [];
    const { item, confirmada } = achado;
    const altura = alturaMedida(qualidade, s, animeId, item.url);
    const pt = legendaPt(s, legendas, animeId, item.url), fora = idiomaDeFora(s, pt);
    return [{ id: s.id, nome: s.nome, url: item.url, titulo: item.titulo, audio: item.audio, altura, preferido: s.id === preferido, pt: pt === true, estrangeiro: !!s.idioma && s.idioma !== 'pt', verLegenda: faltaVerLegenda(s, legendas, animeId, item.url),
      temporada: confirmada ? 'certa' : 'serie', idioma: fora, sem: pt === false, nivel: pt === false ? NIVEL.siteSemLegenda : fora ? NIVEL.siteDeFora : !confirmada ? NIVEL.siteTalvez : NIVEL.site }];
  });
  // O Full HD só passa na frente se tiver português, ou se ninguém que tem o anime tiver.
  const alguemPt = meus.some((o) => o.pt);
  for (const o of meus) if (o.nivel === NIVEL.site && o.altura >= 1080 && (o.pt || !alguemPt)) o.nivel = NIVEL.siteFullHd;
  // Quem já entrou em algum serviço pela aba Login: os outros contam como "sem conta".
  const usaLogins = Object.values(logins || {}).some(Boolean);
  const temConta = (chave) => (usaLogins ? logins[chave] === true : logins?.[chave] !== false);
  const oficiais = servicosDe({ streaming, titulo, info: daVez, extra })
    .filter((o) => o.brasil && !o.aluguel && (o.conhecido || extra?.marcas?.[o.host]) && (o.temporada === 'certa' || o.temporada === 'serie'))
    .map((o) => {
      const certa = o.temporada === 'certa';
      const nivel = !temConta(o.chave) ? (certa ? NIVEL.semConta : NIVEL.semContaTalvez)
        : certa ? NIVEL.oficial : o.chave === 'crunchyroll' ? NIVEL.crunchyrollSerie : NIVEL.oficialTalvez;
      return { ...o, nivel };
    });
  const peso = (o) => (o.oficial ? 0 : o.altura || 700);
  return [...oficiais, ...meus].sort((x, y) => x.nivel - y.nivel || (y.pt || 0) - (x.pt || 0) || peso(y) - peso(x) || (y.preferido || 0) - (x.preferido || 0));
}
