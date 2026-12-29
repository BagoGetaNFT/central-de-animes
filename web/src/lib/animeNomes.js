// Classifica um título pelo script (pra rotular os nomes de busca).
function rotuloNome(s) {
  if (/[가-힣]/.test(s)) return '🇰🇷 Coreano';
  if (/[\u3040-\u30ff\u4e00-\u9faf]/.test(s)) return '🇯🇵 Japonês';
  if (/[\u0400-\u04ff]/.test(s)) return 'Russo';
  if (/[áàâãéêíóôõúüç]/i.test(s)) return '🇧🇷 PT-BR';
  return 'Alt';
}
// Tira de um título o "Season 2 / 2nd Season / 第2期 / Part 2 / II" etc.,
// deixando só o NOME do anime (que é como os sites de leitura o indexam).
export function soNome(s) {
  let t = (s || '').trim(), antes;
  do { antes = t; t = tirarTemporada(t); } while (t && t !== antes); // "Season 2 Part 2"
  return t || (s || '').trim();
}
function tirarTemporada(t) {
  t = t.replace(/\s*[:\-–—]?\s*(first|second|third|fourth|fifth|sixth)\s+season\s*$/i, '');
  t = t.replace(/\s*[:\-–—]?\s*(\d+\s*[ªºa]?\s*temporada|temporada\s*\d+)\s*$/i, '');
  t = t.replace(/\s*\d+\s*(st|nd|rd|th)\s+season\s*$/i, '');
  t = t.replace(/\s*[:\-–—]?\s*(the\s+)?(final\s+)?season\s*\d*\s*$/i, '');
  t = t.replace(/\s*(part|cour|chapter)\s*\d+\s*$/i, '');
  t = t.replace(/\s+\d+(st|nd|rd|th)\s*$/i, '');
  t = t.replace(/\s*シーズン\s*\d+\s*$/u, '');
  t = t.replace(/\s*第\s*\d+\s*期\s*$/u, '');
  t = t.replace(/\s*\d+\s*期\s*$/u, '');
  t = t.replace(/\s+(II|III|IV|V|VI)\s*$/, '');
  t = t.replace(/\s*[:\-–—]\s*$/, '').replace(/\s{2,}/g, ' ').trim();
  return t;
}
// Monta a lista de nomes pra tentar na busca (sem repetir).
export function nomesDeBusca(a) {
  const out = [];
  const add = (valor, rotulo) => {
    const v = soNome(valor);
    if (!v) return;
    const chave = v.toLowerCase();
    if (out.some((o) => o.valor.toLowerCase() === chave)) return;
    out.push({ valor: v, rotulo });
  };
  add(a.ingles, '🇺🇸 Inglês');
  add(a.romaji, 'Romaji');
  add(a.nativo, rotuloNome(a.nativo || ''));
  for (const syn of (a.sinonimos || [])) add(syn, rotuloNome(syn));
  if (out.length === 0) add(a.titulo, 'Título');
  return out.slice(0, 7);
}

// URLs de busca de um site, uma por nome (sem repetir), na ordem recebida.
export function urlsDeBusca(site, nomes) {
  const modelo = site.busca || (site.home + '/?s={q}');
  return [...new Set(nomes.filter(Boolean).map((n) => modelo.replace('{q}', encodeURIComponent(n))))];
}
