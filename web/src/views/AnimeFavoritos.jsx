import { useEffect, useState } from 'react';
import { apiGet, apiPost } from '../api.js';
import { Carregando, Vazio, ToggleNsfw } from '../components/ui.jsx';
import AnimeModal from '../components/AnimeModal.jsx';
import CardAnime from '../components/CardAnime.jsx';
import { navegar } from '../lib/router.js';

const ORDENS = {
  novos: ['Episódio novo primeiro', (a, b) => (b.tem_novo - a.tem_novo) || a.titulo.localeCompare(b.titulo)],
  az: ['A → Z', (a, b) => a.titulo.localeCompare(b.titulo)],
  recentes: ['Lançados mais recentes', (a, b) => (b.data_iso || '').localeCompare(a.data_iso || '')],
};

export default function AnimeFavoritos() {
  const [dados, setDados] = useState(null);
  const [erro, setErro] = useState(false);
  const [ordem, setOrdem] = useState('novos');
  const [sel, setSel] = useState(null);

  const carregar = () => apiGet('/anime/favoritos')
    .then((d) => { setDados(d); setErro(false); })
    .catch(() => { setErro(true); setDados((d) => d || { animes: [] }); });
  useEffect(() => { carregar(); }, []);
  async function tirar(a) {
    try { await apiPost('/anime/tracking/' + a.id, { favorito: false }); } catch { /* recarrega abaixo */ }
    carregar();
  }

  if (!dados) return <Carregando />;
  const lista = [...dados.animes].sort(ORDENS[ordem][1]);

  return (
    <div>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-white">⭐ Favoritos</h1>
          <p className="text-sm text-gray-400">{lista.length} anime{lista.length === 1 ? '' : 's'} que você salvou pra assistir.</p>
        </div>
        <div className="flex items-center gap-3">
          <ToggleNsfw />
          <select value={ordem} onChange={(e) => setOrdem(e.target.value)} aria-label="Ordenar"
            className="px-3 py-2 rounded-lg bg-painel border border-borda text-sm text-gray-200">
            {Object.entries(ORDENS).map(([k, [nome]]) => <option key={k} value={k}>{nome}</option>)}
          </select>
        </div>
      </div>
      {erro && <p className="mt-3 text-sm text-red-300">Não consegui carregar os favoritos.</p>}
      {dados.desatualizado && <p className="mt-3 text-sm text-amber-300">A AniList não respondeu; mostrando os últimos dados salvos.</p>}

      {lista.length === 0 && !erro ? (
        <div className="text-center">
          <Vazio icone="⭐">Nenhum anime salvo ainda.</Vazio>
          <button onClick={() => navegar('/pesquisa-anime')} className="px-4 py-2 rounded-lg bg-azul text-white text-sm font-semibold hover:bg-blue-600">🔎 Pesquisar um anime</button>
        </div>
      ) : (
        <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-6 gap-4 mt-5">
          {lista.map((a) => <CardAnime key={a.id} a={a} onAbrir={() => setSel(a)} onToggleFav={() => tirar(a)} />)}
        </div>
      )}
      {sel && <AnimeModal a={sel} verSites onFechar={() => setSel(null)} onMudou={carregar} />}
    </div>
  );
}
