import { useEffect, useState } from 'react';
import { apiGet, apiPost, aoAtualizar } from '../api.js';
import { navegar } from '../lib/router.js';
import { Carregando, ToggleNsfw } from '../components/ui.jsx';
import AnimeModal from '../components/AnimeModal.jsx';
import CardAnime from '../components/CardAnime.jsx';

export default function AnimeInicio() {
  const [d, setD] = useState(null);
  const [sel, setSel] = useState(null);

  // Cada bloco carrega por conta própria: se a AniList falhar em um, o resto aparece.
  async function carregar() {
    const pegar = (p) => apiGet(p).catch(() => null);
    const [fav, cal, lanc, sites] = await Promise.all(
      ['/anime/favoritos', '/anime/calendario', '/anime/lancamentos', '/anime/sites'].map(pegar));
    setD({ fav: fav?.animes, atual: cal?.atual, proxima: cal?.proxima, lanc: lanc?.animes, sites: sites?.sites });
  }
  useEffect(() => { carregar(); return aoAtualizar(carregar); }, []);

  if (!d) return <Carregando />;

  async function favoritar(a) {
    try { await apiPost('/anime/tracking/' + a.id, { favorito: !a.favorito, titulo: a.titulo }); } catch { /* recarrega abaixo */ }
    carregar();
  }

  const novos = d.fav?.filter((a) => a.tem_novo);
  const hoje = d.atual?.animes.filter((a) => a.status_raw === 'RELEASING' && a.dia_semana === new Date().getDay())
    .sort((a, b) => (b.favorito - a.favorito) || (b.popularidade - a.popularidade));
  const cards = [
    { n: d.fav?.length, label: 'Favoritos', icone: '⭐', rota: '/favoritos-anime', cor: 'text-yellow-400' },
    { n: novos?.length, label: 'Favoritos com ep. novo', icone: '🟢', rota: '/favoritos-anime', cor: 'text-green-400' },
    { n: hoje?.length, label: 'Passam hoje', icone: '📺', rota: '/temporada', cor: 'text-sky-400' },
    { n: d.atual?.animes.length, label: 'Nesta temporada', icone: '📅', rota: '/calendario', cor: 'text-white' },
    { n: d.lanc?.length, label: 'Vão ganhar anime', icone: '🆕', rota: '/lancamentos', cor: 'text-purple-400' },
    { n: d.sites?.length, label: 'Seus sites', icone: '🔗', rota: '/config', cor: 'text-orange-400' },
  ];

  const Bloco = ({ titulo, rota, verMais, lista, vazio }) => (
    <section className="mb-8">
      <div className="flex items-center justify-between mb-3">
        <h2 className="text-lg font-semibold text-white">{titulo}</h2>
        <button onClick={() => navegar(rota)} className="text-sm text-azul hover:underline">{verMais} →</button>
      </div>
      {lista?.length ? (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
          {lista.slice(0, 12).map((a) => <CardAnime key={a.id} a={a} onAbrir={() => setSel(a)} onToggleFav={() => favoritar(a)} />)}
        </div>
      ) : <p className="text-sm text-gray-500">{lista ? vazio : 'Não consegui carregar agora.'}</p>}
    </section>
  );

  return (
    <div>
      <div className="flex flex-wrap items-start justify-between gap-3 mb-5">
        <div>
          <h1 className="text-2xl font-bold text-white mb-1">Dashboard</h1>
          <p className="text-sm text-gray-400">
            Visão geral dos seus animes.{d.proxima && <> Próxima temporada: <b className="text-gray-300">{d.proxima.rotulo}</b>, começa em {d.proxima.inicio_texto}.</>}
          </p>
        </div>
        <ToggleNsfw />
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-3 xl:grid-cols-6 gap-3 mb-8">
        {cards.map((c) => (
          <button key={c.label} onClick={() => navegar(c.rota)}
            className="text-left rounded-xl border border-borda bg-painel hover:bg-painel2 hover:border-azul/50 px-4 py-3 transition">
            <div className="flex items-center justify-between">
              <span className={`text-2xl font-bold ${c.cor}`}>{c.n ?? '—'}</span>
              <span className="opacity-60">{c.icone}</span>
            </div>
            <div className="text-xs text-gray-400 mt-1">{c.label}</div>
          </button>
        ))}
      </div>

      {Bloco({ titulo: 'Episódio novo nos seus favoritos', rota: '/favoritos-anime', verMais: 'ver favoritos', lista: novos,
        vazio: d.fav?.length ? 'Você está em dia com os seus favoritos.' : 'Toque na ☆ de um anime pra ele aparecer aqui quando sair episódio.' })}
      {Bloco({ titulo: 'Passam hoje', rota: '/temporada', verMais: 'ver a semana', lista: hoje, vazio: 'Nenhum anime da temporada passa hoje.' })}

      {sel && <AnimeModal a={sel} onFechar={() => setSel(null)} onMudou={carregar} />}
    </div>
  );
}
