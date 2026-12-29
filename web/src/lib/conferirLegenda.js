import { useEffect, useRef, useState } from 'react';
import { podeVerLegenda, verLegenda } from './leitor.js';

// Nos sites que não são em português, o app abre o anime escondido e olha no player se tem a legenda.
// Um site por vez, e para quando a ficha fecha. `faltam` = opções da recomendação ainda sem resposta.
export function useConferirLegendas(faltam, animeId, aoSaber) {
  const tentou = useRef(new Set());
  const [olhando, setOlhando] = useState(null);
  const vivo = useRef(true);
  useEffect(() => { vivo.current = true; return () => { vivo.current = false; }; }, []);
  const vez = podeVerLegenda() && !olhando ? faltam.find((o) => !tentou.current.has(o.url)) : null;
  const url = vez?.url;
  useEffect(() => {
    if (!url) return;
    tentou.current.add(url);
    setOlhando(url);
    verLegenda(url, animeId).then(() => vivo.current && aoSaber()).catch(() => {}).finally(() => vivo.current && setOlhando(null));
    // eslint-disable-next-line
  }, [url]);
  return olhando;
}
