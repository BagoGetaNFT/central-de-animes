// Junta os animes que já saíram com os que ainda vão estrear (duas listas da AniList).
export const vaiGanhar = (a) => a.status_raw === 'NOT_YET_RELEASED';

export function juntarAdaptacoes(...listas) {
  const porId = new Map();
  // Na virada da estreia o mesmo anime pode estar nas duas listas: fica a versão que já saiu.
  for (const a of listas.flat()) if (!porId.has(a.id) || !vaiGanhar(a)) porId.set(a.id, a);
  return [...porId.values()];
}

// "2027" ou "2027-04" sem o dia vai pro fim daquele ano ou mês: data marcada vem antes de previsão.
const estreia = (a) => (a.data_iso ? a.data_iso.padEnd(10, '-99') : '9999');
const texto = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
export const ORDENS = {
  popular: ['Mais populares', (a, b) => (b.popularidade || 0) - (a.popularidade || 0)],
  // Quem ainda vai estrear vem antes de quem já saiu.
  estreia: ['Estreia mais próxima', (a, b) => (vaiGanhar(b) - vaiGanhar(a)) || texto(estreia(a), estreia(b))],
  nota: ['Melhor nota', (a, b) => (b.score || 0) - (a.score || 0)],
  data: ['Data: recente → distante', (a, b) => texto(b.data_iso || '', a.data_iso || '')],
  az: ['A → Z', (a, b) => a.titulo.localeCompare(b.titulo, 'pt')],
};
