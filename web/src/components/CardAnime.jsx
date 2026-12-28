import { CapaAnime } from './ui.jsx';

export default function CardAnime({ a, onAbrir, onToggleFav, ficha = false }) {
  return (
    <div className="relative group">
      <button onClick={onAbrir}
        className="w-full text-left bg-painel border border-borda rounded-xl overflow-hidden hover:border-azul/60 transition">
        <div className="relative aspect-[2/3] bg-painel2">
          <CapaAnime a={a} imgClassName="w-full h-full object-cover group-hover:scale-[1.03] transition-transform" />
          {a.tem_novo && !ficha && (
            <span className="absolute top-1.5 left-1.5 text-[10px] font-bold px-1.5 py-0.5 rounded-md bg-green-500 text-white shadow">
              🟢 EP {a.eps_no_ar}
            </span>
          )}
          {a.ep_visto > 0 && !a.tem_novo && !ficha && (
            <span className="absolute top-1.5 left-1.5 text-[10px] font-semibold px-1.5 py-0.5 rounded-md bg-black/70 text-blue-200">em dia</span>
          )}
        </div>
        <div className="p-2">
          <div className="text-[13px] font-semibold text-white leading-tight line-clamp-2">{a.titulo}</div>
          <div className="text-[11px] text-gray-500 mt-1">
            {ficha
              ? [a.formato_pt, a.seasonYear || a.data_iso?.slice(0, 4), a.episodios ? a.episodios + ' ep' : a.eps_no_ar ? a.eps_no_ar + ' ep no ar' : null].filter(Boolean).join(' · ')
              : <>{a.eps_no_ar || 0}{a.episodios ? `/${a.episodios}` : ''} ep · você viu {a.ep_visto || 0}</>}
          </div>
        </div>
      </button>
      <button onClick={(e) => { e.stopPropagation(); onToggleFav && onToggleFav(); }}
        title={a.favorito ? 'Remover dos favoritos' : 'Favoritar'}
        className={'absolute top-1.5 right-1.5 w-7 h-7 rounded-full flex items-center justify-center text-sm shadow transition '
          + (a.favorito ? 'bg-amber-400 text-black' : 'bg-black/60 text-white hover:bg-black/80')}>
        {a.favorito ? '★' : '☆'}
      </button>
    </div>
  );
}
