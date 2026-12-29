import { useEffect, useMemo, useState } from 'react';
import { apiGet, apiPost, apiDelete } from '../api.js';
import { CapaAnime } from './ui.jsx';
import { abrirLeitura, abrirServico, abrirLeituraBusca, avisoLeitura, ehOficial, podeLerSites, temLogins } from '../lib/leitor.js';
import { nomesDeBusca, soNome, urlsDeBusca } from '../lib/animeNomes.js';
import NosSites from './NosSites.jsx';
import Servicos from './Servicos.jsx';
import EstadoDaBusca from './EstadoDaBusca.jsx';
import { useEsperarBusca } from '../lib/esperarBusca.js';
import { useConferirLegendas } from '../lib/conferirLegenda.js';
import { jaTevePt, linkRecusado, recomendar, servicosDe, nomeQualidade } from '../lib/recomenda.js';
import { infoTemporada, titulosProprios } from '../lib/temporada.js';

const STATUS_PT = { FINISHED: 'Completo', RELEASING: 'Em exibição', NOT_YET_RELEASED: 'Ainda não lançou', CANCELLED: 'Cancelado', HIATUS: 'Em hiato' };

export default function AnimeModal({ a, onFechar, onMudou, verSites = false }) {
  const [ep, setEp] = useState(a.ep_visto || 0);
  const [fav, setFav] = useState(!!a.favorito);
  const [salvando, setSalvando] = useState(false);
  const maxEp = a.episodios || a.eps_no_ar || 9999;

  // Sinopse em PT-BR (traduz 1x no servidor e guarda)
  const [sinopsePt, setSinopsePt] = useState(null);
  const [traduzindo, setTraduzindo] = useState(!!a.sinopse);
  useEffect(() => {
    let vivo = true;
    if (!a.sinopse) { setTraduzindo(false); return; }
    apiPost('/anime/sinopse/' + a.id, { texto: a.sinopse })
      .then((r) => { if (vivo) { setSinopsePt(r.pt || null); setTraduzindo(false); } })
      .catch(() => { if (vivo) setTraduzindo(false); });
    return () => { vivo = false; };
  }, [a.id, a.sinopse]);

  // Sites pra assistir (lista global do usuário) + link salvo deste anime
  const [sites, setSites] = useState([]);
  const [carregou, setCarregou] = useState(false);
  const [preferido, setPreferido] = useState(null);
  const [qualidade, setQualidade] = useState({});   // medida no player, por site
  const [legendas, setLegendas] = useState({});     // vistas no player, por site e anime
  const [achados, setAchados] = useState({});       // o que cada site tem deste anime
  const [siteAnime, setSiteAnime] = useState(a.site_url || null);
  const [escolher, setEscolher] = useState(false);
  const [verOnde, setVerOnde] = useState(verSites);  // procurar nos sites (dublado/legendado)
  // O app pode ter descoberto agora como um site pesquisa: o botão Assistir usa o endereço certo.
  const aoAchar = (r) => {
    setAchados(r);
    if (sites.some((s) => r[s.id]?.site && (r[s.id].site.busca !== s.busca || r[s.id].site.busca_ok !== s.busca_ok))) carregarSites();
  };
  // Colou o link de uma busca num site que já tinha: procura de novo só nele.
  const [refazer, setRefazer] = useState({});
  const addSite = (url) => apiPost('/anime/sites', { url }).then((r) => {
    const trocou = (r.sites || []).find((s) => sites.some((v) => v.id === s.id && v.busca !== s.busca));
    if (trocou) setRefazer((m) => ({ ...m, [trocou.id]: (m[trocou.id] || 0) + 1 }));
    return carregarSites();
  });
  const carregarSites = () => apiGet('/anime/sites').then((r) => { setSites(r.sites || []); setPreferido(r.preferido || null); setQualidade(r.qualidade || {}); setLegendas(r.legendas || {}); }).catch(() => {}).finally(() => setCarregou(true));
  useEsperarBusca(sites, carregarSites);
  useEffect(() => { carregarSites(); /* eslint-disable-next-line */ }, []);
  // No app do PC já sai procurando, pra poder recomendar. Espera um pouco: quem só
  // passou pelo anime não dispara busca à toa.
  useEffect(() => {
    if (verOnde || !podeLerSites() || !(a.eps_no_ar > 0)) return;
    const t = setTimeout(() => setVerOnde(true), 1200);
    return () => clearTimeout(t);
    // eslint-disable-next-line
  }, []);

  // Temporadas vizinhas (pra saber se um link é só desta) e o que a pessoa marcou; e as contas abertas.
  const [extra, setExtra] = useState(null);
  const [logins, setLogins] = useState(null);
  const [erroMarca, setErroMarca] = useState('');
  useEffect(() => {
    let vivo = true;
    apiGet('/anime/temporadas/' + a.id).then((r) => { if (vivo) setExtra((x) => ({ ...r, marcas: x?.marcas || r.marcas })); }).catch(() => {});
    if (temLogins()) apiGet('/logins').then((l) => { if (vivo) setLogins(Object.fromEntries(l.map((s) => [s.id, s.entrou]))); }).catch(() => {});
    return () => { vivo = false; };
  }, [a.id]);
  const marcar = (host, tem) => apiPost('/anime/temporadas/' + a.id, { host, tem })
    .then((r) => { setErroMarca(''); setExtra((x) => ({ ...x, marcas: r.marcas })); })
    .catch(() => setErroMarca('Não consegui guardar a marca. Tente de novo.'));

  const meusSites = useMemo(() => sites.filter((s) => !ehOficial(s.home)), [sites]);

  async function salvar(novo, seguindo, siteUrl, favorito) {
    setSalvando(true);
    try {
      const body = { seguindo, titulo: a.titulo };
      if (novo != null) body.ep_visto = novo;
      if (siteUrl !== undefined) body.site_url = siteUrl;
      if (favorito !== undefined) body.favorito = favorito;
      const r = await apiPost('/anime/tracking/' + a.id, body);
      if (novo != null) setEp(r.ep_visto);
      if (siteUrl !== undefined) setSiteAnime(r.site_url || null);
      if (favorito !== undefined) setFav(!!r.favorito);
      onMudou && onMudou({ ep_visto: r.ep_visto, favorito: r.favorito, site_url: r.site_url, tem_novo: (a.eps_no_ar || 0) > r.ep_visto });
    } catch { /* ignora */ }
    setSalvando(false);
  }
  const toggleFav = () => { const nv = !fav; setFav(nv); salvar(null, undefined, undefined, nv); };
  const mudarEp = (d) => { const n = Math.max(0, Math.min(maxEp, ep + d)); setEp(n); salvar(n); };

  // Nomes do anime pra tentar na busca (inglês, romaji, japonês, sinônimos/PT…)
  const nomes = useMemo(() => nomesDeBusca(a), [a]);
  const [termoIdx, setTermoIdx] = useState(0);
  // Lista de URLs de busca pra um site: começa pelo nome escolhido e tenta os
  // outros em seguida (o app para no 1º que achar). Sem repetir URL.
  const urlsDoSite = (site) => {
    const ordem = [nomes[termoIdx], ...nomes.filter((_, i) => i !== termoIdx)].filter(Boolean);
    return urlsDeBusca(site, ordem.map((n) => n.valor));
  };

  const info = useMemo(() => infoTemporada(a, extra), [a, extra]);
  const servicos = servicosDe({ streaming: a.streaming, titulo: a.titulo, info, extra });
  const opcoes = recomendar({ streaming: a.streaming, titulo: a.titulo, sites: meusSites, res: achados, qualidade, legendas, animeId: a.id, preferido, info, extra, nomes: nomes.map((n) => n.valor), completos: titulosProprios(a, extra), logins });
  const melhor = opcoes[0];
  const olhando = useConferirLegendas(opcoes.filter((o) => o.verLegenda).sort((x, y) => jaTevePt(legendas, y.url) - jaTevePt(legendas, x.url)), a.id, () => carregarSites());
  // A recomendação pode trocar enquanto o app confere os sites: segura o botão um instante,
  // pra pessoa não abrir outro site sem querer.
  const [firme, setFirme] = useState(null);
  useEffect(() => { const t = setTimeout(() => setFirme(melhor?.url || null), 900); return () => clearTimeout(t); }, [melhor?.url]);
  const trocando = !!firme && firme !== (melhor?.url || null);
  const abrirOpcao = (o) => (o.oficial ? abrirServico(o.url, a.titulo, a.id) : abrirLeitura(o.url, a.titulo, a.id));
  // Ação principal do "Assistir": link salvo deste anime > o recomendado > busca no preferido > abrir seletor
  const prefSite = meusSites.find((s) => s.id === preferido) || meusSites[0];
  const linkSalvo = siteAnime && !linkRecusado(siteAnime, extra?.marcas) ? siteAnime : null; // salvo e depois marcado 👎: não abre
  function assistir() {
    if (linkSalvo) return abrirLeitura(linkSalvo, a.titulo, a.id);
    if (trocando) return;
    if (melhor) return abrirOpcao(melhor);
    if (prefSite) return abrirLeituraBusca(urlsDoSite(prefSite), a.titulo, a.id);
    setEscolher(true); // nenhum site ainda: abre o seletor pra cadastrar/colar
  }
  const destinoLabel = linkSalvo ? 'link salvo' : melhor?.nome || prefSite?.nome || null;

  const procurando = podeLerSites() && (!carregou || (verOnde ? meusSites.some((s) => !achados[s.id]) : a.eps_no_ar > 0));
  const procurou = podeLerSites() && verOnde && carregou;

  const outros = servicos.filter((o) => !o.conhecido);
  const cartoes = (lista) => (
    <Servicos servicos={lista} marcas={extra?.marcas} info={info} logins={logins} titulo={a.titulo} animeId={a.id}
      linkSalvo={siteAnime} onUsarLink={(url) => salvar(null, undefined, url)} onMarcar={extra && marcar} />
  );

  const sin = sinopsePt || a.sinopse;

  return (
    <div className="fixed inset-0 z-50 flex items-start sm:items-center justify-center p-0 sm:p-4" onClick={onFechar}>
      <div className="absolute inset-0 bg-black/70 backdrop-blur-sm" />
      <div onClick={(e) => e.stopPropagation()}
        className="relative bg-painel border border-borda sm:rounded-2xl w-full sm:max-w-2xl max-h-[100dvh] sm:max-h-[90vh] overflow-y-auto shadow-2xl">
        {/* Banner */}
        <div className="relative h-40 sm:h-48 bg-painel2 overflow-hidden">
          {a.banner
            ? <img src={a.banner} alt="" className="w-full h-full object-cover" />
            : <div className="w-full h-full bg-gradient-to-br from-azul/30 to-verde/20" />}
          <div className="absolute inset-0 bg-gradient-to-t from-painel via-painel/40 to-transparent" />
          <button onClick={toggleFav} title={fav ? 'Remover dos favoritos' : 'Favoritar'}
            className={'absolute top-3 right-14 w-9 h-9 rounded-full text-lg flex items-center justify-center shadow transition '
              + (fav ? 'bg-amber-400 text-black' : 'bg-black/60 text-white hover:bg-black/80')}>
            {fav ? '★' : '☆'}
          </button>
          <button onClick={onFechar} className="absolute top-3 right-3 w-9 h-9 rounded-full bg-black/60 text-white text-lg hover:bg-black/80">✕</button>
        </div>

        <div className="px-4 sm:px-6 pb-6 -mt-16 relative">
          <div className="flex gap-4">
            <div className="relative w-24 sm:w-28 aspect-[2/3] flex-shrink-0 rounded-lg overflow-hidden border border-borda bg-painel2 shadow-lg">
              <CapaAnime a={a} />
            </div>
            <div className="flex-1 min-w-0 pt-16">
              <h2 className="text-lg sm:text-xl font-bold text-white leading-tight">{a.titulo}</h2>
              {a.romaji && a.romaji !== a.titulo && <div className="text-xs text-gray-400 mt-0.5">{a.romaji}</div>}
              {a.nativo && <div className="text-xs text-gray-500 mt-0.5">🇯🇵 {a.nativo}</div>}
              <div className="flex flex-wrap gap-1.5 mt-2 text-[11px]">
                {a.dia_semana_pt && <span className="px-2 py-0.5 rounded-md bg-azul/15 text-azul border border-azul/30">{a.dia_semana_pt}</span>}
                {a.formato_pt && <span className="px-2 py-0.5 rounded-md bg-painel2 text-gray-300 border border-borda">{a.formato_pt}{a.seasonYear ? ` · ${a.seasonYear}` : ''}</span>}
                {STATUS_PT[a.status_raw] && <span className="px-2 py-0.5 rounded-md bg-painel2 text-gray-300 border border-borda">{STATUS_PT[a.status_raw]}</span>}
                {a.estudio && <span className="px-2 py-0.5 rounded-md bg-painel2 text-gray-300 border border-borda">🎞 {a.estudio}</span>}
                {a.duracao && <span className="px-2 py-0.5 rounded-md bg-painel2 text-gray-300 border border-borda">{a.duracao} min</span>}
                {a.score && <span className="px-2 py-0.5 rounded-md bg-painel2 text-amber-300 border border-borda">★ {a.score}</span>}
              </div>
            </div>
          </div>

          <button onClick={toggleFav} disabled={salvando}
            className={'mt-4 w-full py-2.5 rounded-lg font-semibold border transition disabled:opacity-60 ' + (fav
              ? 'bg-amber-400/15 border-amber-400/50 text-amber-300 hover:bg-amber-400/25'
              : 'bg-amber-400 border-amber-400 text-black hover:brightness-110')}>
            {fav ? '★ Salvo nos favoritos (clique pra tirar)' : '⭐ Salvar nos favoritos'}
          </button>

          {/* Sinopse (PT-BR automática) */}
          {sin && (
            <div className="mt-4">
              <p className="text-sm text-gray-300 leading-relaxed whitespace-pre-line">{sin}</p>
              <p className="text-[10px] text-gray-600 mt-1">
                {traduzindo ? 'Traduzindo pra PT-BR…' : sinopsePt ? 'Tradução automática (PT-BR)' : 'Sinopse no idioma original (sem tradução disponível)'}
              </p>
            </div>
          )}
          {!sin && <p className="mt-4 text-sm text-gray-500">A AniList ainda não tem sinopse deste anime.</p>}

          {/* Episódios */}
          <div className="mt-4 rounded-xl border border-borda bg-painel2/50 p-3">
            <div className="flex items-center justify-between gap-3 flex-wrap">
              <div className="text-sm text-gray-300">
                <span className="font-semibold text-white">{a.eps_no_ar || 0}{a.episodios ? ` / ${a.episodios}` : ''}</span> episódios {a.status_raw === 'FINISHED' ? '(completo)' : 'no ar'}
                {a.proximo_ep && <div className="text-[11px] text-sky-300 mt-0.5">Próx. ep {a.proximo_ep.num}: {a.proximo_ep.data_texto}</div>}
              </div>
              <div className="flex items-center gap-2">
                <span className="text-[11px] text-gray-400">Você viu</span>
                <div className="flex items-center gap-1 bg-painel border border-borda rounded-lg">
                  <button onClick={() => mudarEp(-1)} disabled={salvando || ep <= 0} className="w-8 h-8 text-lg text-gray-300 hover:text-white disabled:opacity-30">−</button>
                  <span className="w-10 text-center font-bold text-white">{ep}</span>
                  <button onClick={() => mudarEp(1)} disabled={salvando} className="w-8 h-8 text-lg text-gray-300 hover:text-white disabled:opacity-30">+</button>
                </div>
              </div>
            </div>
            {a.eps_no_ar > ep && (
              <button onClick={() => mudarEp(a.eps_no_ar - ep)} disabled={salvando}
                className="mt-2 text-[11px] text-green-400 hover:underline">marcar todos os {a.eps_no_ar} como vistos</button>
            )}
          </div>

          <Recomendado opcoes={opcoes} procurando={procurando} procurou={procurou} trocando={trocando} olhando={opcoes.find((o) => o.url === olhando)?.nome} busca={soNome(a.ingles || a.titulo)} continuacao={info.continuacao} onAbrir={abrirOpcao} />

          {/* Assistir */}
          <div className="mt-3">
            <div className="flex items-center gap-2 flex-wrap">
              <button onClick={assistir}
                className="inline-flex items-center gap-2 px-4 py-2.5 rounded-lg bg-verde text-white font-semibold hover:brightness-110">
                ▶ Assistir {a.eps_no_ar > ep ? `episódio ${ep + 1}` : ''} ↗
              </button>
              <button onClick={() => setEscolher((v) => !v)}
                className="px-3 py-2.5 rounded-lg bg-painel2 border border-borda text-sm text-gray-200 hover:bg-painel">
                Escolher site ▾
              </button>
            </div>
            <span className="block text-[11px] text-gray-500 mt-1.5">
              {destinoLabel ? <>Abre em <b className="text-gray-300">{destinoLabel}</b>. </> : <>Nenhum site ainda — clique em “Escolher site”. </>}
              {avisoLeitura(linkSalvo || melhor?.url)}
            </span>

            {escolher && (
              <div className="mt-2 rounded-xl border border-borda bg-painel2/60 p-3 space-y-2.5">
                {siteAnime && (
                  <div className="flex items-center gap-2">
                    <button onClick={() => abrirLeitura(siteAnime, a.titulo, a.id)}
                      className="flex-1 text-left px-3 py-2 rounded-lg bg-verde/15 border border-verde/30 text-green-200 hover:bg-verde/25 text-sm truncate">
                      ▶ Abrir link salvo deste anime
                    </button>
                    <button onClick={() => salvar(null, undefined, '')} title="Esquecer link salvo"
                      className="px-2.5 py-2 rounded-lg bg-painel border border-borda text-gray-400 hover:text-red-300">🗑</button>
                  </div>
                )}

                {sites.length > 0 && nomes.length > 1 && (
                  <div className="space-y-1">
                    <div className="text-[11px] text-gray-400">Tenta os nomes nesta ordem até achar <span className="text-gray-300">(clique pra começar por outro)</span>:</div>
                    <div className="flex flex-wrap gap-1.5">
                      {nomes.map((n, i) => (
                        <button key={i} onClick={() => setTermoIdx(i)} title={n.valor}
                          className={'px-2 py-1 rounded-md text-[11px] border max-w-[46%] truncate ' + (i === termoIdx
                            ? 'bg-azul/20 border-azul/50 text-azul'
                            : 'bg-painel border-borda text-gray-300 hover:bg-painel2')}>
                          <span className="opacity-70">{n.rotulo}:</span> {n.valor}
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                {sites.length > 0 && (
                  <div className="space-y-1.5">
                    <div className="text-[11px] text-gray-400">Buscar o anime nos seus sites <span className="text-gray-300">(tenta vários nomes até achar)</span>:</div>
                    {sites.map((s) => (
                      <div key={s.id}><div className="flex items-center gap-2">
                        <button onClick={() => abrirLeituraBusca(urlsDoSite(s), a.titulo, a.id)}
                          className="flex-1 text-left px-3 py-2 rounded-lg bg-painel border border-borda text-sm text-gray-200 hover:bg-painel2 truncate">
                          🔎 {s.nome} {s.id === preferido && <span className="text-[10px] text-azul">★ preferido</span>}
                        </button>
                        {s.id !== preferido && (
                          <button onClick={() => apiPost('/anime/sites/preferido', { id: s.id }).then(carregarSites)} title="Tornar preferido"
                            className="px-2.5 py-2 rounded-lg bg-painel border border-borda text-gray-400 hover:text-azul">★</button>
                        )}
                        <button onClick={() => apiDelete('/anime/sites/' + s.id).then(carregarSites)} title="Remover site"
                          className="px-2.5 py-2 rounded-lg bg-painel border border-borda text-gray-400 hover:text-red-300">🗑</button>
                      </div><EstadoDaBusca s={s} onLegenda={podeLerSites() ? (pt) => apiPost('/anime/sites/' + s.id + '/legenda', { pt }).then(carregarSites).catch(() => {}) : undefined} /></div>
                    ))}
                  </div>
                )}

                <SiteForms
                  onAddSite={addSite}
                  onSalvarLink={(url) => salvar(null, undefined, url)} />
              </div>
            )}
          </div>

          {/* Onde tem: serviços oficiais + sites do usuário, todos com o mesmo cartão */}
          <div className="mt-4">
            <h3 className="text-sm font-semibold text-white mb-2">Onde tem (dublado ou legendado)</h3>
            {erroMarca && <p className="mb-2 text-xs text-red-300">{erroMarca}</p>}
            {cartoes(servicos.filter((o) => o.conhecido))}
            <h3 className="text-sm font-semibold text-white mt-4 mb-2">Nos seus sites</h3>
            {verOnde && !carregou ? <p className="text-sm text-gray-500">Carregando seus sites…</p> : verOnde
              ? <NosSites animes={[a]} sites={meusSites} nomes={nomes.map((n) => n.valor).slice(0, 5)} titulo={a.titulo} linkSalvo={siteAnime} animeId={a.id} qualidade={qualidade} legendas={legendas} onResultados={aoAchar} refazer={refazer} continuacao={info.continuacao} onUsarLink={(url) => salvar(null, undefined, url)} />
              : <button onClick={() => setVerOnde(true)} className="px-3 py-2 rounded-lg bg-painel2 border border-borda text-sm text-gray-200 hover:bg-painel">🔎 Procurar nos meus sites</button>}
            {outros.length > 0 && (
              <>
                <h3 className="text-sm font-semibold text-white mt-4 mb-2">Outros serviços (podem não funcionar no Brasil)</h3>
                {cartoes(outros)}
              </>
            )}
          </div>

          {a.trailer_url && (
            <a href={a.trailer_url} target="_blank" rel="noreferrer"
              className="inline-block mt-3 text-xs px-2.5 py-1.5 rounded-lg bg-red-500/15 text-red-300 border border-red-500/30 hover:bg-red-500/25">▶ Trailer</a>
          )}

          {/* Gêneros */}
          {a.generos_pt?.length > 0 && (
            <div className="flex flex-wrap gap-1.5 mt-4">
              {a.generos_pt.map((g) => <span key={g} className="text-[11px] px-2 py-0.5 rounded-md bg-painel2 text-gray-300 border border-borda">{g}</span>)}
            </div>
          )}

        </div>
      </div>
    </div>
  );
}

// O melhor lugar pra assistir este anime, e por quê.
function Recomendado({ opcoes, procurando, procurou, trocando, olhando, busca, continuacao, onAbrir }) {
  const [m, ...outras] = opcoes;
  const qual = (o) => (o.oficial ? o.qualidade : nomeQualidade(o.altura));
  const confira = continuacao ? ' Confira se já inclui esta temporada.' : ' Confira se tem a 1ª temporada; se não tiver, marque 👎 na lista abaixo.';
  return (
    <div className="mt-3 rounded-xl border border-verde/40 bg-verde/10 p-3">
      <div className="text-[11px] font-semibold text-green-300 mb-1.5">Recomendado pra assistir</div>
      {m ? (
        <div className="flex items-center gap-3">
          <div className="flex-1 min-w-0">
            <div className="text-sm font-semibold text-white">{m.nome}
              {qual(m) && <span className="ml-2 text-[11px] px-1.5 py-0.5 rounded bg-verde/25 text-green-200">{qual(m)}</span>}
              {m.audio && <span className="ml-1.5 text-[11px] font-normal text-gray-300">{m.audio}</span>}
            </div>
            <div className="text-[11px] text-gray-400 mt-0.5">
              {m.oficial ? 'Serviço oficial, sem vírus nem abas.'
                : m.idioma ? `Tem o anime, mas ${m.idioma === 'sem legenda em português' ? 'está' : 'é'} ${m.idioma}${procurando || olhando ? '. Ainda estou conferindo os outros.' : ': não achei com legenda em português nos seus sites.'}`
                : !m.altura ? 'Tem o anime. Ainda não sei a qualidade: eu meço quando você der play.'
                  : m.altura >= 1080 ? 'Tem o anime, e já medi Full HD nesse site.' : 'É o melhor dos seus sites que eu achei, mas não chegou a Full HD.'}
              {m.temporada === 'serie' && confira}
              {m.estrangeiro && m.pt && <span className="block text-green-300">Tem legenda em português. O site é em outro idioma, mas eu tento ligar a legenda sozinho quando o vídeo começa. Se não ligar, escolha português no botão CC do player.</span>}
            </div>
          </div>
          <button onClick={() => onAbrir(m)} disabled={trocando} className="px-3 py-2 rounded-lg bg-verde text-white text-sm font-semibold hover:brightness-110 disabled:opacity-50">▶ Abrir</button>
        </div>
      ) : (
        <p className="text-sm text-gray-300">{procurando ? 'Procurando nos seus sites…' : procurou ? 'Não achei este anime em serviço oficial nem nos seus sites.' : 'Não sei de nenhum serviço oficial com este anime. Procure nos seus sites, na lista abaixo.'}</p>
      )}
      {m && procurando && <p className="text-[11px] text-gray-500 mt-1.5">Ainda procurando nos seus sites…</p>}
      {olhando && <p className="text-[11px] text-gray-500 mt-1.5">Vendo se o {olhando} tem legenda em português…</p>}
      {outras.length > 0 && <p className="mt-2 text-[11px] text-gray-400">Também tem em {outras.map((o) => o.nome).join(', ')}. Estão todos na lista abaixo.</p>}
      <button onClick={() => abrirServico('https://www.justwatch.com/br/busca?q=' + encodeURIComponent(busca))} className="block mt-2 text-[11px] text-azul hover:underline">
        Ver todos os serviços do Brasil que têm este anime (JustWatch) ↗
      </button>
    </div>
  );
}

// Formulários pra cadastrar um site (vale pra todos) ou colar o link exato deste anime.
function SiteForms({ onAddSite, onSalvarLink }) {
  const [site, setSite] = useState('');
  const [link, setLink] = useState('');
  return (
    <div className="space-y-2 pt-2 border-t border-borda">
      <div className="flex items-center gap-2">
        <input value={site} onChange={(e) => setSite(e.target.value)} placeholder="Adicionar site (ex.: meusite.com)"
          className="flex-1 min-w-0 px-3 py-2 rounded-lg bg-painel border border-borda text-sm text-gray-200 placeholder-gray-500 outline-none focus:border-azul" />
        <button onClick={() => { if (site.trim()) { onAddSite(site.trim()); setSite(''); } }}
          className="px-3 py-2 rounded-lg bg-azul text-white text-sm hover:bg-blue-600 whitespace-nowrap">＋ Add</button>
      </div>
      <div className="flex items-center gap-2">
        <input value={link} onChange={(e) => setLink(e.target.value)} placeholder="Colar link exato DESTE anime (abre direto)"
          className="flex-1 min-w-0 px-3 py-2 rounded-lg bg-painel border border-borda text-sm text-gray-200 placeholder-gray-500 outline-none focus:border-verde" />
        <button onClick={() => { if (link.trim()) { onSalvarLink(link.trim()); setLink(''); } }}
          className="px-3 py-2 rounded-lg bg-verde text-white text-sm hover:brightness-110 whitespace-nowrap">Salvar</button>
      </div>
      <p className="text-[10px] text-gray-500">O site cadastrado vale pra todos os animes (abre a busca pelo nome). O link exato é lembrado só deste anime e abre direto na próxima vez.</p>
    </div>
  );
}
