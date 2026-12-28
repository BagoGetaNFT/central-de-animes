import { useEffect, useState } from 'react';
import { apiGet, apiPost } from '../api.js';
import { CardAnime, Carregando, Vazio, ToggleNsfw } from '../components/ui.jsx';
import AnimeModal from '../components/AnimeModal.jsx';

// Mangás/manhwas/manhuas que VÃO ganhar anime (ainda não estrearam). Fonte: AniList.
export default function AnimeLancamentos() {
  const [dados, setDados] = useState(null);
  const [sel, setSel] = useState(null); // anime aberto nos detalhes
  const [busca, setBusca] = useState('');
  const [tipo, setTipo] = useState('todos'); // todos | Mangá | Manhwa | Manhua
  const [ordenar, setOrdenar] = useState('data');
  const [atualizando, setAtualizando] = useState(false);

  const carregar = () => apiGet('/anime/lancamentos').then(setDados).catch(() => setDados({ animes: [] }));
  useEffect(() => { carregar(); }, []);

  async function atualizar() {
    setAtualizando(true);
    try { await apiPost('/anime/calendario/atualizar'); await carregar(); } catch { /* ignora */ }
    setAtualizando(false);
  }

  if (dados == null) return <Carregando />;
  const todos = dados.animes || [];

  let animes = tipo === 'todos' ? todos : todos.filter((a) => a.tipo_obra === tipo);
  if (busca) {
    const q = busca.toLowerCase();
    animes = animes.filter((a) => (a.titulo + ' ' + (a.romaji || '') + ' ' + (a.nativo || '')).toLowerCase().includes(q));
  }
  animes = [...animes].sort((a, b) => {
    if (ordenar === 'az') return a.titulo.localeCompare(b.titulo, 'pt');
    if (ordenar === 'popular') return (b.popularidade || 0) - (a.popularidade || 0);
    if (ordenar === 'data_desc') { // mais recente → mais distante (sem data no fim)
      const da = a.data_iso || '0000', db = b.data_iso || '0000';
      return da < db ? 1 : da > db ? -1 : 0;
    }
    const da = a.data_iso || '9999-99', db = b.data_iso || '9999-99'; // estreia mais próxima primeiro
    return da < db ? -1 : da > db ? 1 : 0;
  });

  const cont = (t) => todos.filter((a) => a.tipo_obra === t).length;
  const Chip = ({ v, children }) => (
    <button onClick={() => setTipo(v)}
      className={`px-3 py-1.5 rounded-lg text-sm border transition ${tipo === v ? 'bg-azul text-white border-azul' : 'bg-painel text-gray-300 border-borda hover:bg-painel2'}`}>
      {children}
    </button>
  );

  return (
    <div>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-white">🆕 Lançamentos de anime</h1>
          <p className="text-sm text-gray-400">Mangás, manhwas e manhuas que <b>vão</b> ganhar adaptação (ainda não estrearam). Fonte: AniList · atualiza a cada 1h.</p>
        </div>
        <div className="flex items-center gap-3">
          <ToggleNsfw />
          <button onClick={atualizar} disabled={atualizando}
            className="px-3.5 py-2 rounded-lg bg-painel border border-borda text-sm text-gray-200 hover:bg-painel2 disabled:opacity-50">
            {atualizando ? 'Atualizando…' : '🔄 Atualizar'}
          </button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 my-4">
        <Chip v="todos">Todos ({todos.length})</Chip>
        <Chip v="Mangá">Mangá ({cont('Mangá')})</Chip>
        <Chip v="Manhwa">Manhwa ({cont('Manhwa')})</Chip>
        <Chip v="Manhua">Manhua ({cont('Manhua')})</Chip>
        <input value={busca} onChange={(e) => setBusca(e.target.value)} placeholder="Buscar…"
          className="ml-auto w-44 bg-painel border border-borda rounded-lg px-3 py-1.5 text-sm outline-none focus:border-azul" />
        <select value={ordenar} onChange={(e) => setOrdenar(e.target.value)}
          className="bg-painel border border-borda rounded-lg px-2 py-1.5 text-sm outline-none focus:border-azul">
          <option value="data">Estreia mais próxima</option>
          <option value="data_desc">Data: recente → distante</option>
          <option value="popular">Mais populares</option>
          <option value="az">A → Z</option>
        </select>
      </div>

      {animes.length === 0 ? (
        <Vazio icone="🆕">
          {todos.length === 0
            ? 'Não consegui carregar os lançamentos agora. Tente “Atualizar”.'
            : 'Nenhum nesse filtro.'}
        </Vazio>
      ) : (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3">
          {animes.map((a) => <CardAnime key={a.id} a={a} prefixoData="Estreia: " onAbrir={() => setSel(a)} />)}
        </div>
      )}

      {sel && <AnimeModal a={sel} onFechar={() => setSel(null)} onMudou={carregar} />}
      {dados.atualizado_em && (
        <div className="text-[11px] text-gray-600 mt-5 text-center">
          Atualizado em {new Date(dados.atualizado_em).toLocaleString('pt-BR')} · atualiza sozinho a cada 1h
        </div>
      )}
    </div>
  );
}
