import { useEffect, useMemo, useState } from 'react';
import { apiGet, apiPost } from '../api.js';
import { navegar } from '../lib/router.js';
import { CardAnime, Carregando, Vazio, ToggleNsfw } from '../components/ui.jsx';
import AnimeModal from '../components/AnimeModal.jsx';

const TIPOS = ['todos', 'Mangá', 'Manhwa', 'Manhua'];
const ORDENS = {
  popular: ['Mais populares', (a, b) => (b.popularidade || 0) - (a.popularidade || 0)],
  nota: ['Melhor nota', (a, b) => (b.score || 0) - (a.score || 0)],
  data: ['Data: recente → distante', (a, b) => (b.data_iso || '').localeCompare(a.data_iso || '')],
  az: ['A → Z', (a, b) => a.titulo.localeCompare(b.titulo, 'pt')],
};

// Mangás/manhwas/manhuas que JÁ viraram anime.
export default function AnimeAdaptacoes() {
  const [dados, setDados] = useState(null);
  const [tipo, setTipo] = useState('todos');
  const [genero, setGenero] = useState('');
  const [busca, setBusca] = useState('');
  const [ordem, setOrdem] = useState('popular');
  const [atualizando, setAtualizando] = useState(false);
  const [erro, setErro] = useState('');
  const [sel, setSel] = useState(null);

  const carregar = () => apiGet('/anime/adaptacoes')
    .then((d) => { setDados(d); setErro(''); })
    .catch(() => { setErro('Não consegui carregar o catálogo agora. Tente “Atualizar”.'); setDados((d) => d || { animes: [] }); });
  useEffect(() => { carregar(); }, []);

  async function atualizar() {
    setAtualizando(true);
    try { await apiPost('/anime/adaptacoes/atualizar'); } catch { /* carregar mostra o erro */ }
    await carregar();
    setAtualizando(false);
  }

  const todos = dados?.animes || [];
  const generos = useMemo(() => [...new Set(todos.flatMap((a) => a.generos_pt || []))].sort((a, b) => a.localeCompare(b, 'pt')), [dados]);
  if (!dados) return <Carregando />;

  const q = busca.trim().toLowerCase();
  const animes = todos
    .filter((a) => (tipo === 'todos' || a.tipo_obra === tipo) && (!genero || a.generos_pt?.includes(genero)))
    .filter((a) => !q || [a.titulo, a.romaji, a.nativo, ...(a.sinonimos || [])].join(' ').toLowerCase().includes(q))
    .sort(ORDENS[ordem][1]);
  const campo = 'bg-painel border border-borda rounded-lg px-2 py-1.5 text-sm outline-none focus:border-azul';

  return (
    <div>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-white">🎬 Adaptações para anime</h1>
          <p className="text-sm text-gray-400">Os mangás, manhwas e manhuas mais populares que <b>já</b> viraram anime. Clique para ver os detalhes.</p>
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
        {TIPOS.map((t) => (
          <button key={t} onClick={() => setTipo(t)}
            className={`px-3 py-1.5 rounded-lg text-sm border transition ${tipo === t ? 'bg-azul text-white border-azul' : 'bg-painel text-gray-300 border-borda hover:bg-painel2'}`}>
            {t === 'todos' ? 'Todos' : t} ({t === 'todos' ? todos.length : todos.filter((a) => a.tipo_obra === t).length})
          </button>
        ))}
        <input value={busca} onChange={(e) => setBusca(e.target.value)} placeholder="Buscar…" aria-label="Buscar no catálogo" className={campo + ' sm:ml-auto w-40'} />
        <select value={genero} onChange={(e) => setGenero(e.target.value)} aria-label="Gênero" className={campo}>
          <option value="">Todos os gêneros</option>
          {generos.map((g) => <option key={g}>{g}</option>)}
        </select>
        <select value={ordem} onChange={(e) => setOrdem(e.target.value)} aria-label="Ordenar" className={campo}>
          {Object.entries(ORDENS).map(([k, [nome]]) => <option key={k} value={k}>{nome}</option>)}
        </select>
      </div>

      {erro && <p className="mb-3 text-sm text-red-300">{erro}</p>}
      {q.length >= 2 && (
        <button onClick={() => navegar('/pesquisa-anime/' + encodeURIComponent(busca.trim()))} className="mb-4 text-sm text-azul hover:underline">
          🔎 Procurar “{busca.trim()}” em todos os animes →
        </button>
      )}

      {animes.length === 0 ? (!erro && <Vazio icone="🎬">Nenhum anime nesse filtro.</Vazio>) : (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3">
          {animes.map((a) => <CardAnime key={a.id} a={a} onAbrir={() => setSel(a)} />)}
        </div>
      )}
      {sel && <AnimeModal a={sel} onFechar={() => setSel(null)} onMudou={carregar} />}
    </div>
  );
}
