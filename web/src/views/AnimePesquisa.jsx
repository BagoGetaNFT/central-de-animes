import { useEffect, useRef, useState } from 'react';
import { apiGet, apiPost } from '../api.js';
import { Carregando, Vazio, ToggleNsfw } from '../components/ui.jsx';
import AnimeModal from '../components/AnimeModal.jsx';
import CampoAnime from '../components/CampoAnime.jsx';
import CardAnime from '../components/CardAnime.jsx';
import NosSites from '../components/NosSites.jsx';
import { comPrincipais } from '../lib/recomenda.js';
import { nomesDeBusca, soNome } from '../lib/animeNomes.js';
import { useRota } from '../lib/router.js';

// Guarda a última pesquisa pra não perder ao trocar de aba.
let ultima = { q: '', animes: null };

const semAudio = (t) => soNome((t || '').replace(/\b(dublad[oa]|legendad[oa]|cl[aá]ssico)\b/gi, ' ').replace(/\s+/g, ' '));
const chaveNome = (t) => semAudio(t).toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '');

export default function AnimePesquisa() {
  const [texto, setTexto] = useState(ultima.q);
  const [q, setQ] = useState(ultima.q);
  const [animes, setAnimes] = useState(ultima.animes);
  const [buscando, setBuscando] = useState(false);
  const [erro, setErro] = useState('');
  const [aviso, setAviso] = useState('');
  const [sites, setSites] = useState([]);
  const [sel, setSel] = useState(null);
  const pedido = useRef(0);

  const carregarSites = () => apiGet('/anime/sites').then((r) => setSites(r.sites || [])).catch(() => {});
  useEffect(() => { carregarSites(); }, []);

  // Veio de outra aba já com o nome (#/pesquisa-anime/naruto): pesquisa direto.
  const { param } = useRota();
  useEffect(() => {
    if (!param) return;
    const nome = decodeURIComponent(param);
    setTexto(nome);
    if (nome !== ultima.q) pesquisar(nome);
    /* eslint-disable-next-line */
  }, [param]);

  // idFicha: veio de uma sugestão, então já abre a ficha dela.
  async function pesquisar(digitado, idFicha) {
    const nome = digitado.trim();
    if (nome.length < 2) { setErro('Digite pelo menos 2 letras do nome.'); return; }
    const n = ++pedido.current;
    setErro(''); setAviso(''); setBuscando(true); setAnimes(null); setQ(nome);
    try {
      const r = await apiGet('/anime/buscar?q=' + encodeURIComponent(nome));
      if (n !== pedido.current) return;
      ultima = { q: nome, animes: r.animes };
      setAnimes(r.animes);
      const ficha = idFicha && r.animes.find((a) => a.id === idFicha);
      if (ficha) setSel(ficha);
    } catch {
      if (n !== pedido.current) return;
      setErro('Não consegui falar com a AniList agora. Tente de novo em instantes.');
      setAnimes([]);
    }
    setBuscando(false);
  }

  const escolher = (s) => { const nome = soNome(s.titulo) || s.titulo; setTexto(nome); pesquisar(nome, s.id); };

  const trocar = (id, mudanca) => setAnimes((l) => {
    const nova = (l || []).map((a) => (a.id === id ? { ...a, ...mudanca } : a));
    ultima = { ...ultima, animes: nova };
    return nova;
  });
  async function favoritar(a) {
    try {
      const r = await apiPost('/anime/tracking/' + a.id, { favorito: !a.favorito, titulo: a.titulo });
      trocar(a.id, { favorito: r.favorito });
    } catch { setErro('Não consegui salvar o favorito.'); }
  }

  // Clicou num título de um site: acha a ficha dele (sinopse, episódios).
  async function detalhesDoSite(item) {
    if (item.anime) { setSel(item.anime); return; }
    const alvo = chaveNome(item.titulo);
    const igual = (l) => l.find((a) => nomesDeBusca(a).some((n) => chaveNome(n.valor) === alvo));
    setAviso('');
    let a = igual(animes || []);
    if (!a) {
      try { a = igual((await apiGet('/anime/buscar?q=' + encodeURIComponent(semAudio(item.titulo)))).animes); } catch { /* avisa abaixo */ }
    }
    if (a) setSel(a);
    else setAviso(`Não achei a ficha de “${item.titulo}”. Use ▶ Abrir pra ver direto no site.`);
  }

  // Nomes que o site pode usar pro mesmo anime (o que você digitou + os da AniList).
  const primeiros = (animes || []).slice(0, 3).flatMap((a) => nomesDeBusca(a).map((n) => n.valor));

  return (
    <div>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-white">🔎 Pesquisa anime</h1>
          <p className="text-sm text-gray-400">Procure pelo nome, veja a sinopse e os episódios, e descubra onde assistir.</p>
        </div>
        <ToggleNsfw />
      </div>

      <form onSubmit={(e) => { e.preventDefault(); pesquisar(texto); }} className="flex gap-2 mt-4 max-w-2xl">
        <CampoAnime autoFocus valor={texto} onMudar={setTexto} onEscolher={escolher} placeholder="Nome do anime (ex.: Naruto)" aria-label="Nome do anime"
          className="w-full px-4 py-2.5 rounded-lg bg-painel border border-borda text-base text-white placeholder-gray-500 outline-none focus:border-azul" />
        <button disabled={buscando} className="px-5 py-2.5 rounded-lg bg-azul text-white font-semibold hover:bg-blue-600 disabled:opacity-50">
          {buscando ? 'Buscando…' : 'Pesquisar'}
        </button>
      </form>
      {erro && <p className="mt-3 text-sm text-red-300">{erro}</p>}

      {buscando && <Carregando />}
      {!q && !buscando && <Vazio icone="🔎">Digite o nome de um anime pra começar.</Vazio>}

      {animes && q && (
        <>
          {animes.length > 0 && (
            <section className="mt-6">
              <h2 className="text-lg font-semibold text-white">Animes encontrados <span className="text-sm font-normal text-gray-500">{animes.length}</span></h2>
              <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-6 gap-4 mt-3">
                {animes.map((a) => <CardAnime key={a.id} a={a} ficha onAbrir={() => setSel(a)} onToggleFav={() => favoritar(a)} />)}
              </div>
            </section>
          )}
          {animes.length === 0 && !erro && <Vazio icone="🤷">Nenhum anime com esse nome na AniList. Tente em inglês ou japonês, ou veja abaixo se algum site seu tem.</Vazio>}

          <section className="mt-8 max-w-3xl">
            <h2 className="text-lg font-semibold text-white mb-2">Onde assistir</h2>
            {aviso && <p className="mb-2 text-sm text-amber-300">{aviso}</p>}
            <NosSites animes={animes} sites={comPrincipais(sites)} nomes={[...new Set([q, ...primeiros.slice(0, 2)])]} aceitar={[q, ...primeiros]} titulo={q} onDetalhes={detalhesDoSite} />
          </section>
        </>
      )}

      {sel && <AnimeModal a={sel} verSites onFechar={() => { setSel(null); carregarSites(); }} onMudou={(m) => m && trocar(sel.id, m)} />}
    </div>
  );
}
