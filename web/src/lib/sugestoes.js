// Sugestões da pesquisa: compara o que foi digitado com os nomes que o app já tem guardados.
const limpar = (t) => (t || '').normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();

// 3 = o nome, ou uma palavra dele, começa assim · 2 = tem todas as
// palavras, fora de ordem · 1 = igual sem contar os espaços ("dandadan") · 0 = não parece
function nota(nome, q) {
  if ((' ' + nome).includes(' ' + q)) return 3;
  const palavras = nome.split(' ');
  if (q.split(' ').every((p) => palavras.some((n) => n.startsWith(p)))) return 2;
  const junto = q.replaceAll(' ', '');
  return junto.length >= 4 && nome.replaceAll(' ', '').startsWith(junto) ? 1 : 0;
}

// "lista" vem do mais popular pro menos; o empate mantém essa ordem.
export function sugerir(lista, digitado, quantos = 8) {
  const q = limpar(digitado);
  if (q.length < 2) return [];
  return (lista || [])
    .map((a) => ({ a, n: Math.max(0, ...(a.nomes || []).map((n) => nota(limpar(n), q))) }))
    .filter((x) => x.n > 0)
    .sort((x, y) => y.n - x.n)
    .slice(0, quantos)
    .map((x) => x.a);
}
