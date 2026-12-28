import { useEffect, useState } from 'react';
import { apiGet, apiPost } from '../api.js';
import { CardAnime, Carregando, Vazio, ToggleNsfw } from '../components/ui.jsx';
import AnimeModal from '../components/AnimeModal.jsx';

// Calendário de animes da temporada (AniList). Abas: temporada atual x próxima.
// Atualiza sozinho a cada 1h no servidor — aqui só mostra o cache.
export default function AnimeCalendario() {
  const [dados, setDados] = useState(null);
  const [sel, setSel] = useState(null); // anime aberto nos detalhes
  const [aba, setAba] = useState('atual'); // atual | proxima
  const [busca, setBusca] = useState('');
  const [ordenar, setOrdenar] = useState('data'); // data (recente→distante) | popular
  const [atualizando, setAtualizando] = useState(false);

  const carregar = () => apiGet('/anime/calendario').then(setDados).catch(() => setDados({ atual: null, proxima: null }));
  useEffect(() => { carregar(); }, []);

  async function atualizar() {
    setAtualizando(true);
    try { await apiPost('/anime/calendario/atualizar'); await carregar(); } catch { /* ignora */ }
    setAtualizando(false);
  }

  if (dados == null) return <Carregando />;

  const t = aba === 'atual' ? dados.atual : dados.proxima;
  let animes = t?.animes || [];
  if (busca) {
    const q = busca.toLowerCase();
    animes = animes.filter((a) => (a.titulo + ' ' + (a.romaji || '') + ' ' + (a.nativo || '')).toLowerCase().includes(q));
  }
  animes = [...animes].sort((a, b) => {
    if (ordenar === 'popular') return (b.popularidade || 0) - (a.popularidade || 0);
    // data: do mais recente (data maior) para o mais distante; sem data vai pro fim
    const da = a.data_iso || '0000', db = b.data_iso || '0000';
    return da < db ? 1 : da > db ? -1 : 0;
  });

  const Aba = ({ v, children }) => (
    <button onClick={() => setAba(v)}
      className={`px-3 py-1.5 rounded-lg text-sm border transition ${aba === v ? 'bg-azul text-white border-azul' : 'bg-painel text-gray-300 border-borda hover:bg-painel2'}`}>
      {children}
    </button>
  );

  return (
    <div>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-white">📅 Calendário de animes</h1>
          <p className="text-sm text-gray-400">Os destaques da temporada, direto da AniList. Atualiza sozinho a cada 1 hora.</p>
        </div>
        <div className="flex items-center gap-3">
          <ToggleNsfw />
          <button onClick={atualizar} disabled={atualizando}
            className="px-3.5 py-2 rounded-lg bg-painel border border-borda text-sm text-gray-200 hover:bg-painel2 disabled:opacity-50">
            {atualizando ? 'Atualizando…' : '🔄 Atualizar'}
          </button>
        </div>
      </div>

      {/* Faixa da temporada */}
      {t && (
        <div className="mt-4 rounded-2xl border border-borda bg-gradient-to-r from-painel to-painel2 px-5 py-4">
          <div className="flex flex-wrap items-baseline gap-x-4 gap-y-1">
            <span className="text-xl font-bold text-white">{t.rotulo}</span>
            <span className="text-sm text-gray-300">{t.periodo}</span>
          </div>
          <div className="text-[12px] text-gray-400 mt-1">
            {aba === 'atual'
              ? <>Próxima: <b className="text-sky-300">{dados.proxima?.rotulo}</b> começa em <b className="text-white">{dados.proxima?.inicio_texto}</b> — quando chegar, a lista troca sozinha.</>
              : <>Começa em <b className="text-white">{t.inicio_texto}</b>.</>}
          </div>
        </div>
      )}

      {/* Abas + busca */}
      <div className="flex flex-wrap items-center gap-2 my-4">
        <Aba v="atual">{dados.atual?.emoji} Temporada atual {dados.atual?.animes?.length ? `(${dados.atual.animes.length})` : ''}</Aba>
        <Aba v="proxima">{dados.proxima?.emoji} Próxima temporada {dados.proxima?.animes?.length ? `(${dados.proxima.animes.length})` : ''}</Aba>
        <input value={busca} onChange={(e) => setBusca(e.target.value)} placeholder="Buscar anime…"
          className="ml-auto w-48 bg-painel border border-borda rounded-lg px-3 py-1.5 text-sm outline-none focus:border-azul" />
        <select value={ordenar} onChange={(e) => setOrdenar(e.target.value)}
          className="bg-painel border border-borda rounded-lg px-2 py-1.5 text-sm outline-none focus:border-azul">
          <option value="data">Data: recente → distante</option>
          <option value="popular">Mais populares</option>
        </select>
      </div>

      {animes.length === 0 ? (
        <Vazio icone="📺">
          {t ? 'Nenhum anime nessa busca.' : 'Não consegui carregar o calendário agora. Tente “Atualizar”.'}
        </Vazio>
      ) : (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3">
          {animes.map((a) => <CardAnime key={a.id} a={a} onAbrir={() => setSel(a)} />)}
        </div>
      )}

      <Rodape em={dados.atualizado_em} />
      {sel && <AnimeModal a={sel} onFechar={() => setSel(null)} onMudou={carregar} />}
    </div>
  );
}

function Rodape({ em }) {
  if (!em) return null;
  return <div className="text-[11px] text-gray-600 mt-5 text-center">Atualizado em {new Date(em).toLocaleString('pt-BR')} · atualiza sozinho a cada 1h</div>;
}
