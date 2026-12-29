import { useDeferredValue, useEffect, useMemo, useState } from 'react';
import { apiGet, apiPost } from '../api.js';
import { navegar } from '../lib/router.js';
import { CardAnime, Carregando, Vazio, ToggleNsfw } from '../components/ui.jsx';
import AnimeModal from '../components/AnimeModal.jsx';
import { ORDENS, juntarAdaptacoes, vaiGanhar } from '../lib/adaptacoes.js';

const TIPOS = ['todos', 'Mangá', 'Manhwa', 'Manhua'];
const FASES = [
  ['todas', 'Todas', () => true],
  ['lancado', '✅ Já lançou', (a) => !vaiGanhar(a)],
  ['futuro', '🔜 Vai ganhar', vaiGanhar],
];

// Mangás, manhwas e manhuas que já viraram ou vão virar anime.
export default function AnimeAdaptacoes() {
  const [dados, setDados] = useState(null);
  const [tipo, setTipo] = useState('todos');
  const [genero, setGenero] = useState('');
  const [busca, setBusca] = useState('');
  const [fase, setFase] = useState('todas');
  const [ordemEscolhida, setOrdem] = useState('');
  const ordem = ordemEscolhida || (fase === 'futuro' ? 'estreia' : 'popular');
  const [atualizando, setAtualizando] = useState(false);
  const [erro, setErro] = useState('');
  const [faltaLista, setFaltaLista] = useState(true); // uma das duas ainda não chegou
  const [sel, setSel] = useState(null);

  // São duas listas: cada uma aparece quando chega, e se uma falhar a outra fica.
  async function carregar() {
    const pegar = (rota, qual) => apiGet(rota)
      .then((r) => { setDados((d) => ({ ja: [], vai: [], ...d, [qual]: r.animes || [] })); return true; })
      .catch(() => false);
    const [ja, vai] = await Promise.all([pegar('/anime/adaptacoes', 'ja'), pegar('/anime/lancamentos', 'vai')]);
    setDados((d) => d || { ja: [], vai: [] });
    setFaltaLista(false);
    const faltou = [!ja && 'os que já lançaram', !vai && 'os que vão ganhar'].filter(Boolean).join(' nem ');
    setErro(faltou ? `Não consegui carregar ${faltou} agora. Tente “Atualizar”.` : '');
  }
  useEffect(() => { carregar(); }, []);

  async function atualizar() {
    let falhou = false;
    setAtualizando(true);
    // Uma de cada vez, pra não estourar o limite da AniList.
    for (const qual of ['adaptacoes', 'calendario']) {
      try { await apiPost(`/anime/${qual}/atualizar`); } catch { falhou = true; }
    }
    await carregar();
    if (falhou) setErro((e) => e || 'A AniList não respondeu agora. Mostrando a última lista guardada.');
    setAtualizando(false);
  }

  const todos = useMemo(() => (dados ? juntarAdaptacoes(dados.ja, dados.vai) : []), [dados]);
  const generos = useMemo(() => [...new Set(todos.flatMap((a) => a.generos_pt || []))].sort((a, b) => a.localeCompare(b, 'pt')), [dados]);
  const q = useDeferredValue(busca.trim().toLowerCase()); // digitar não espera a lista de cartões
  // Cada grupo de botões conta o que sobra com os outros filtros ligados.
  const base = useMemo(() => todos.filter((a) => (!genero || a.generos_pt?.includes(genero))
    && (!q || [a.titulo, a.romaji, a.nativo, ...(a.sinonimos || [])].join(' ').toLowerCase().includes(q))), [todos, genero, q]);
  const doTipo = (a, t = tipo) => t === 'todos' || a.tipo_obra === t;
  const daFase = base.filter(FASES.find(([k]) => k === fase)[2]);
  const grade = useMemo(() => {
    const l = daFase.filter((a) => doTipo(a)).sort(ORDENS[ordem][1]);
    return l.length > 0 && (
      <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3">
        {l.map((a) => <CardAnime key={a.id} a={a} prefixoData={vaiGanhar(a) ? '🔜 ' : ''} onAbrir={() => setSel(a)} />)}
      </div>
    );
    // eslint-disable-next-line
  }, [base, fase, tipo, ordem]);
  // Marcou episódio ou favorito na ficha: muda só aquele anime, sem baixar as listas de novo.
  const mudou = (p) => setDados((d) => {
    const troca = (l) => l.map((x) => (x.id === sel.id ? { ...x, ...p } : x));
    return { ja: troca(d.ja), vai: troca(d.vai) };
  });
  if (!dados) return <Carregando />;

  const campo = 'bg-painel border border-borda rounded-lg px-2 py-1.5 text-sm outline-none focus:border-azul';

  return (
    <div>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-white">🎬 Adaptações para anime</h1>
          <p className="text-sm text-gray-400">Mangás, manhwas e manhuas que <b>já</b> viraram anime ou <b>vão</b> ganhar um. Clique para ver os detalhes.</p>
        </div>
        <div className="flex items-center gap-3">
          <ToggleNsfw />
          <button onClick={atualizar} disabled={atualizando}
            className="px-3.5 py-2 rounded-lg bg-painel border border-borda text-sm text-gray-200 hover:bg-painel2 disabled:opacity-50">
            {atualizando ? 'Atualizando…' : '🔄 Atualizar'}
          </button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 mt-4">
        {FASES.map(([k, nome, serve]) => (
          <button key={k} onClick={() => setFase(k)} aria-pressed={fase === k}
            className={`px-3 py-1.5 rounded-lg text-sm border transition ${fase === k ? 'bg-azul text-white border-azul' : 'bg-painel text-gray-300 border-borda hover:bg-painel2'}`}>
            {nome} ({base.filter((a) => serve(a) && doTipo(a)).length})
          </button>
        ))}
      </div>
      <div className="flex flex-wrap items-center gap-2 mt-2 mb-4">
        {TIPOS.map((t) => (
          <button key={t} onClick={() => setTipo(t)} aria-pressed={tipo === t}
            className={`px-3 py-1.5 rounded-lg text-sm border transition ${tipo === t ? 'bg-azul text-white border-azul' : 'bg-painel text-gray-300 border-borda hover:bg-painel2'}`}>
            {t === 'todos' ? 'Todos' : t} ({daFase.filter((a) => doTipo(a, t)).length})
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

      {grade}
      {faltaLista ? <p className="mt-4 text-sm text-gray-500">Carregando o restante…</p>
        : !grade && (todos.length > 0 || !erro) && <Vazio icone="🎬">Nenhum anime nesse filtro.</Vazio>}
      {sel && <AnimeModal a={sel} onFechar={() => setSel(null)} onMudou={mudou} />}
    </div>
  );
}
