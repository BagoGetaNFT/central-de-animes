const base = '/api';

export async function apiGet(p) {
  // no-store: é uma API local dinâmica; o navegador não deve servir resposta velha.
  const r = await fetch(base + p, { cache: 'no-store' });
  if (!r.ok) throw new Error('Erro ' + r.status);
  return r.json();
}
export async function apiPost(p, body) {
  const r = await fetch(base + p, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body || {}),
  });
  if (!r.ok) throw new Error('Erro ' + r.status);
  return r.json();
}

export async function apiDelete(p) {
  const r = await fetch(base + p, { method: 'DELETE' });
  if (!r.ok) throw new Error('Erro ' + r.status);
  return r.json();
}

// --- Atualização ao vivo ---
// As telas abertas se recarregam quando alguém avisa que os dados mudaram.
const EVT = 'central-dados';
export function aoAtualizar(cb) {
  window.addEventListener(EVT, cb);
  return () => window.removeEventListener(EVT, cb);
}
export function dispararAtualizacao() { window.dispatchEvent(new CustomEvent(EVT)); }

// Monta querystring a partir de um objeto, ignorando vazios.
export function qs(obj) {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(obj || {})) {
    if (v === undefined || v === null || v === '' || v === false) continue;
    p.set(k, v === true ? '1' : v);
  }
  const s = p.toString();
  return s ? '?' + s : '';
}
