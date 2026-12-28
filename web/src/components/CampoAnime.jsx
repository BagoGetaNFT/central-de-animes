import { useEffect, useMemo, useRef, useState } from 'react';
import { apiGet } from '../api.js';
import { nomesDeBusca } from '../lib/animeNomes.js';
import { useNsfw } from '../lib/nsfw.js';
import { sugerir } from '../lib/sugestoes.js';

const buscados = new Map(); // o que a AniList já respondeu nesta sessão

// Campo do nome do anime, com sugestões enquanto digita. Setas + Enter ou clique escolhem.
export default function CampoAnime({ valor, onMudar, onEscolher, ...resto }) {
  const [lista, setLista] = useState([]);
  const [daAniList, setDaAniList] = useState([]);
  const [aberto, setAberto] = useState(false);
  const [marcado, setMarcado] = useState(-1);
  const borrar = useNsfw();
  const caixa = useRef(null);
  const q = valor.trim();

  useEffect(() => { apiGet('/anime/nomes').then((l) => Array.isArray(l) && setLista(l)).catch(() => {}); }, []);

  const locais = useMemo(() => sugerir(lista, q), [lista, q]);
  // Poucos na lista guardada: pergunta pra AniList, quando a pessoa para de digitar.
  useEffect(() => {
    setDaAniList([]);
    if (!aberto || q.length < 3 || locais.length >= 3) return undefined;
    let vale = true;
    const t = setTimeout(async () => {
      try {
        if (!buscados.has(q)) {
          const { animes } = await apiGet('/anime/buscar?q=' + encodeURIComponent(q));
          buscados.set(q, animes.slice(0, 8).map((a) => ({ ...a, nomes: nomesDeBusca(a).map((n) => n.valor) })));
        }
        if (vale) setDaAniList(buscados.get(q));
      } catch { /* sem sugestão: a pesquisa normal continua valendo */ }
    }, 600);
    return () => { vale = false; clearTimeout(t); };
  }, [q, aberto, locais]);

  const itens = [...locais, ...daAniList.filter((a) => !locais.some((l) => l.id === a.id))].slice(0, 8);
  const mostra = aberto && q.length >= 2 && itens.length > 0;
  const escolher = (a) => { setAberto(false); setMarcado(-1); onEscolher(a); };

  function tecla(e) {
    if (e.key === 'Escape') { if (mostra) e.preventDefault(); setAberto(false); setMarcado(-1); return; }
    if (e.key === 'Enter') {
      if (mostra && itens[marcado]) { e.preventDefault(); escolher(itens[marcado]); } else setAberto(false);
      return;
    }
    if (!mostra || (e.key !== 'ArrowDown' && e.key !== 'ArrowUp')) return;
    e.preventDefault();
    const n = itens.length + 1; // a posição a mais é o próprio campo
    setMarcado((m) => ((m + 1 + (e.key === 'ArrowDown' ? 1 : n - 1)) % n) - 1);
  }

  return (
    <div ref={caixa} className="relative flex-1 min-w-0" onBlur={(e) => { if (!caixa.current.contains(e.relatedTarget)) setAberto(false); }}>
      <input type="search" value={valor} autoComplete="off" role="combobox" aria-expanded={mostra} aria-controls="sugestoes-anime" aria-autocomplete="list"
        aria-activedescendant={mostra && marcado >= 0 ? 'sugestao-' + marcado : undefined}
        onChange={(e) => { onMudar(e.target.value); setAberto(true); setMarcado(-1); }} onKeyDown={tecla} {...resto} />
      {mostra && (
        <ul id="sugestoes-anime" role="listbox" aria-label="Sugestões"
          className="absolute z-30 left-0 right-0 mt-1 max-h-[60vh] overflow-y-auto rounded-lg bg-painel border border-borda shadow-2xl py-1">
          {itens.map((a, i) => {
            const alvo = sugerir([{ nomes: [a.titulo] }], q).length ? null : a.nomes.find((n) => sugerir([{ nomes: [n] }], q).length);
            return (
              <li key={a.id} id={'sugestao-' + i} role="option" aria-selected={i === marcado}
                onMouseDown={(e) => e.preventDefault()} onMouseEnter={() => setMarcado(i)} onClick={() => escolher(a)}
                className={'flex items-center gap-3 px-3 py-1.5 cursor-pointer ' + (i === marcado ? 'bg-azul/20' : '')}>
                <span className="w-9 h-12 flex-shrink-0 rounded overflow-hidden bg-painel2">
                  {a.capa_url && <img src={a.capa_url} alt="" loading="lazy" className="w-full h-full object-cover" style={a.adulto && borrar ? { filter: 'blur(6px)' } : undefined} />}
                </span>
                <span className="min-w-0">
                  <span className="block text-sm text-white truncate">{a.titulo}</span>
                  <span className="block text-[11px] text-gray-400 truncate">
                    {[a.formato_pt, a.seasonYear, a.adulto && '+18', alvo].filter(Boolean).join(' · ')}
                  </span>
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
