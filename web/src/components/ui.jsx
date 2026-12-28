import { useState } from 'react';
import { useNsfw, setNsfw } from '../lib/nsfw.js';

// Botão/marcador pra desfocar capas +18 (vale pra todas as telas de anime).
export function ToggleNsfw() {
  const on = useNsfw();
  return (
    <label className="inline-flex items-center gap-1.5 text-xs text-gray-400 cursor-pointer select-none whitespace-nowrap">
      <input type="checkbox" checked={on} onChange={(e) => setNsfw(e.target.checked)} className="accent-azul cursor-pointer" />
      🔞 Desfocar +18
    </label>
  );
}

// Capa de anime com desfoque opcional p/ conteúdo +18 e botão de revelar individual.
// Vai dentro de um container relativo (o próprio card/pôster).
export function CapaAnime({ a, imgClassName = 'w-full h-full object-cover', phClassName = 'w-full h-full' }) {
  const on = useNsfw();
  const [ver, setVer] = useState(false);
  const borrado = a.adulto && on && !ver;
  const estilo = borrado ? { filter: 'blur(18px) brightness(0.6)' } : undefined;
  return (
    <>
      {a.capa_url
        ? <img src={a.capa_url} alt="" loading="lazy" className={imgClassName} style={estilo} />
        : <div className={phClassName} style={estilo}><CapaPlaceholder titulo={a.titulo} className="w-full h-full" /></div>}
      {a.adulto && <div className="absolute bottom-2 left-2 z-10"><Badge cor="bg-red-500/90 text-white border-none">🔞 +18</Badge></div>}
      {borrado && (
        <button
          onClick={(e) => { e.preventDefault(); e.stopPropagation(); setVer(true); }}
          className="absolute inset-0 z-20 flex items-center justify-center"
        >
          <span className="text-[11px] px-3 py-1.5 rounded-md bg-black/70 text-white border border-white/30 backdrop-blur-sm">👁 Mostrar capa</span>
        </button>
      )}
    </>
  );
}

export function Badge({ children, cor = 'bg-painel2 text-gray-300 border-borda' }) {
  return <span className={`inline-flex items-center text-[11px] leading-none px-2 py-1 rounded-md border font-semibold whitespace-nowrap shadow-sm ${cor}`}>{children}</span>;
}

// Gradiente estável a partir do título (cada anime tem sempre a mesma cor).
const GRADS = [
  'from-indigo-600 to-violet-800', 'from-emerald-600 to-teal-800', 'from-rose-600 to-pink-800',
  'from-sky-600 to-blue-800', 'from-amber-600 to-orange-800', 'from-fuchsia-600 to-purple-800',
  'from-cyan-600 to-sky-800', 'from-lime-600 to-green-800',
];
function gradDe(txt = '') {
  let h = 0; for (let i = 0; i < txt.length; i++) h = (h * 31 + txt.charCodeAt(i)) >>> 0;
  return GRADS[h % GRADS.length];
}

// Capa-título gerada localmente quando não há capa real (não é uma capa falsa: é um cartão com o nome).
export function CapaPlaceholder({ titulo = '', className = '' }) {
  return (
    <div className={`w-full h-full flex items-center justify-center p-2 text-center bg-gradient-to-br ${gradDe(titulo)} ${className}`}>
      <span className="text-white text-sm font-semibold leading-snug line-clamp-5 drop-shadow-[0_1px_2px_rgba(0,0,0,0.6)]">
        {titulo || 'Sem título'}
      </span>
    </div>
  );
}

export function Vazio({ children, icone = '📭' }) {
  return (
    <div className="flex flex-col items-center justify-center text-center text-gray-500 py-16">
      <div className="text-4xl mb-2 opacity-50">{icone}</div>
      <div className="max-w-md text-sm">{children}</div>
    </div>
  );
}

export function Carregando() {
  return <div className="text-gray-500 text-sm py-10 text-center">Carregando…</div>;
}

// Cartão de anime (calendário/lançamentos/adaptações). Clicar abre os detalhes no app.
const TIPO_OBRA_COR = {
  'Mangá': 'bg-rose-700/90 text-white border-rose-300/40',
  'Manhwa': 'bg-sky-700/90 text-white border-sky-300/40',
  'Manhua': 'bg-amber-700/90 text-white border-amber-300/40',
};
export function CardAnime({ a, prefixoData = '', onAbrir }) {
  return (
    <div className="group relative flex flex-col bg-painel border border-borda rounded-xl overflow-hidden hover:border-azul/60 transition">
      <div onClick={onAbrir} className="relative aspect-[2/3] bg-painel2 cursor-pointer">
        <CapaAnime a={a} />
        <div className="absolute top-2 left-2 flex flex-col items-start gap-1">
          {a.tipo_obra && <Badge cor={TIPO_OBRA_COR[a.tipo_obra] || 'bg-black/75 text-gray-100 border-white/20'}>{a.tipo_obra}</Badge>}
          {a.formato_pt && a.formato_pt !== 'TV' && <Badge cor="bg-black/75 text-gray-100 border-white/20">{a.formato_pt}</Badge>}
        </div>
        {a.score ? <div className="absolute top-2 right-2"><Badge cor="bg-black/80 text-yellow-300 border-yellow-400/30">★ {(a.score / 10).toFixed(1)}</Badge></div> : null}
        {a.episodios ? <div className="absolute bottom-2 right-2"><Badge cor="bg-black/80 text-white border-white/20">{a.episodios} ep.</Badge></div> : null}
      </div>
      <div className="p-2.5 flex-1 flex flex-col">
        <button onClick={onAbrir} className="text-left text-sm font-semibold text-white leading-tight line-clamp-2 hover:text-azul">{a.titulo}</button>
        <div className="text-[11px] text-sky-300 mt-1 font-medium">{prefixoData}{a.data_texto}</div>
        {a.estudio && <div className="text-[11px] text-gray-500 mt-0.5 truncate">🎞 {a.estudio}</div>}
        {a.generos_pt?.length > 0 && (
          <div className="flex flex-wrap gap-1 mt-1.5">
            {a.generos_pt.slice(0, 4).map((g) => (
              <span key={g} className="text-[10px] leading-none px-1.5 py-0.5 rounded bg-painel2 border border-borda/70 text-gray-400">{g}</span>
            ))}
          </div>
        )}
        {(a.trailer_url || a.anilist_url) && (
          <div className="flex gap-1.5 mt-2 pt-2 border-t border-borda/60">
            {a.trailer_url && <a href={a.trailer_url} target="_blank" rel="noreferrer" className="text-[11px] px-2 py-1 rounded-md bg-red-500/15 text-red-300 border border-red-500/30 hover:bg-red-500/25">▶ Trailer</a>}
            {a.anilist_url && <a href={a.anilist_url} target="_blank" rel="noreferrer" className="text-[11px] px-2 py-1 rounded-md bg-painel2 text-gray-300 border border-borda hover:text-white">AniList ↗</a>}
          </div>
        )}
      </div>
    </div>
  );
}
