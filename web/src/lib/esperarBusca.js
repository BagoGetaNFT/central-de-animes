import { useEffect } from 'react';

// Enquanto o app descobre como um site novo pesquisa, recarrega a lista de sites sozinho.
// Para em 3 minutos (site fora do ar). Fora do app ninguém descobre nada, então nem começa.
export function useEsperarBusca(sites, carregar) {
  const falta = sites.filter((s) => s.descobrindo || s.conferir).length;
  useEffect(() => {
    if (!falta) return undefined;
    let n = 0;
    const t = setInterval(() => { if (++n > 60) clearInterval(t); else carregar(); }, 3000);
    return () => clearInterval(t);
    // eslint-disable-next-line
  }, [falta]);
}
