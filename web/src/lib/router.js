import { useState, useEffect } from 'react';

export function useRota() {
  const [rota, setRota] = useState(() => lerRota());
  useEffect(() => {
    const on = () => setRota(lerRota());
    window.addEventListener('hashchange', on);
    return () => window.removeEventListener('hashchange', on);
  }, []);
  return rota;
}

function lerRota() {
  const h = (window.location.hash || '#/').replace(/^#/, '');
  const partes = h.split('/').filter(Boolean);
  return { base: partes[0] || '', param: partes[1] || null, caminho: h };
}

export function navegar(rota) {
  window.location.hash = rota.startsWith('#') ? rota : '#' + rota;
}
