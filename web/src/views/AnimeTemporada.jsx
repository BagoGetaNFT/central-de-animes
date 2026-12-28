import { useEffect, useMemo, useState } from 'react';
import { apiGet, apiPost } from '../api.js';
import { Carregando, Vazio, ToggleNsfw } from '../components/ui.jsx';
import AnimeModal from '../components/AnimeModal.jsx';
import CardAnime from '../components/CardAnime.jsx';

// Animes da temporada organizados por DIA DA SEMANA (grade "o que passa hoje").
// A grade vem da AniList (cache do servidor, atualiza sozinho de 1h em 1h).
// O progresso de episódios é seu e fica salvo no banco.
const DIAS = [
  { idx: 1, nome: 'Segunda', curto: 'Seg' },
  { idx: 2, nome: 'Terça', curto: 'Ter' },
  { idx: 3, nome: 'Quarta', curto: 'Qua' },
  { idx: 4, nome: 'Quinta', curto: 'Qui' },
  { idx: 5, nome: 'Sexta', curto: 'Sex' },
  { idx: 6, nome: 'Sábado', curto: 'Sáb' },
  { idx: 0, nome: 'Domingo', curto: 'Dom' },
  { idx: -1, nome: 'Sem data', curto: 'Sem data' },
];

export default function AnimeTemporada() {
  const [dados, setDados] = useState(null);
  const [qual, setQual] = useState('atual');        // atual | proxima
  const [dia, setDia] = useState(new Date().getDay());
  const [sel, setSel] = useState(null);             // anime aberto no modal
  const [atualizando, setAtualizando] = useState(false);
  const [soFav, setSoFav] = useState(false);        // mostrar só os favoritos

  const carregar = (q = qual) => apiGet('/anime/temporada?qual=' + q).then(setDados).catch(() => setDados({ animes: [] }));
  useEffect(() => { carregar(); /* eslint-disable-next-line */ }, [qual]);

  // Favoritar/desfavoritar um anime (recarrega pra refletir no filtro).
  async function favoritar(a) {
    try { await apiPost('/anime/tracking/' + a.id, { favorito: !a.favorito, titulo: a.titulo }); await carregar(); } catch { /* ignora */ }
  }

  async function atualizar() {
    setAtualizando(true);
    try { await apiPost('/anime/calendario/atualizar'); await carregar(); } catch { /* ignora */ }
    setAtualizando(false);
  }

  // Agrupa por dia da semana
  const porDia = useMemo(() => {
    const m = {};
    for (const d of DIAS) m[d.idx] = [];
    const base = (dados?.animes || []).filter((a) => !soFav || a.favorito);
    for (const a of base) {
      const k = a.dia_semana == null ? -1 : a.dia_semana;
      (m[k] || m[-1]).push(a);
    }
    // ordena cada dia: novos episódios primeiro, depois por popularidade
    for (const k of Object.keys(m)) {
      m[k].sort((a, b) => (b.tem_novo - a.tem_novo) || ((b.popularidade || 0) - (a.popularidade || 0)));
    }
    return m;
  }, [dados, soFav]);

  if (dados == null) return <Carregando />;

  const hoje = new Date().getDay();
  const novosNoDia = (idx) => porDia[idx].filter((a) => a.tem_novo).length;
  const totalNovos = (dados.animes || []).filter((a) => a.tem_novo).length;
  const listaDia = porDia[dia] || [];

  const Aba = ({ v, children }) => (
    <button onClick={() => { setQual(v); setDados(null); }}
      className={`px-3 py-1.5 rounded-lg text-sm border transition ${qual === v ? 'bg-azul text-white border-azul' : 'bg-painel text-gray-300 border-borda hover:bg-painel2'}`}>
      {children}
    </button>
  );

  return (
    <div>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-white">📺 Animes da semana</h1>
          <p className="text-sm text-gray-400">
            A grade da temporada por dia, direto da AniList. {totalNovos > 0 && <span className="text-green-400 font-medium">{totalNovos} com episódio novo pra você.</span>}
          </p>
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
        <Aba v="atual">{dados.meta?.emoji} Em exibição{dados.meta?.nome ? ` · ${dados.meta.nome}` : ''}</Aba>
        <Aba v="proxima">🔜 Próxima temporada</Aba>
        <button onClick={() => setSoFav((v) => !v)}
          className={`px-3 py-1.5 rounded-lg text-sm border transition ${soFav ? 'bg-amber-400 text-black border-amber-400' : 'bg-painel text-gray-300 border-borda hover:bg-painel2'}`}>
          ⭐ Favoritos
        </button>
      </div>

      {/* Abas por dia da semana */}
      <div className="flex flex-wrap gap-1.5 mt-4 border-b border-borda pb-3">
        {DIAS.filter((d) => d.idx !== -1 || porDia[-1].length > 0).map((d) => {
          const n = novosNoDia(d.idx);
          const ativo = dia === d.idx;
          return (
            <button key={d.idx} onClick={() => setDia(d.idx)}
              className={`relative px-3 py-1.5 rounded-lg text-sm border transition
                ${ativo ? 'bg-azul text-white border-azul' : 'bg-painel text-gray-300 border-borda hover:bg-painel2'}`}>
              {d.curto}
              {d.idx === hoje && d.idx !== -1 && <span className={`ml-1 text-[10px] ${ativo ? 'text-blue-100' : 'text-azul'}`}>hoje</span>}
              <span className={`ml-1.5 text-[11px] ${ativo ? 'text-blue-100' : 'text-gray-500'}`}>{porDia[d.idx].length}</span>
              {n > 0 && <span className="absolute -top-1 -right-1 w-2.5 h-2.5 rounded-full bg-green-500 border border-fundo" title={`${n} com episódio novo`} />}
            </button>
          );
        })}
      </div>

      {listaDia.length === 0 ? (
        <Vazio icone={soFav ? '⭐' : '📺'}>
          {soFav
            ? 'Nenhum anime favorito nesse dia. Toque na ☆ de um anime pra favoritar.'
            : `Nenhum anime nesse dia${qual === 'proxima' ? ' (a próxima temporada ainda não tem grade definida).' : '.'}`}
        </Vazio>
      ) : (
        <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-4 mt-4">
          {listaDia.map((a) => <CardAnime key={a.id} a={a} onAbrir={() => setSel(a)} onToggleFav={() => favoritar(a)} />)}
        </div>
      )}

      {sel && <AnimeModal a={sel} onFechar={() => setSel(null)} onMudou={() => carregar()} />}
    </div>
  );
}
