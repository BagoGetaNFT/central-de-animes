import { useEffect, useMemo, useRef, useState } from 'react';
import { abrirLeitura, abrirLeituraBusca, ehDesktop, ehOficial, paginasOficiais, podeLerSites, buscarNoSite } from '../lib/leitor.js';
import { urlsDeBusca } from '../lib/animeNomes.js';
import { alturaMedida, idiomaDeFora, legendaPt, nomeQualidade } from '../lib/recomenda.js';

function SeloAudio({ audio }) {
  if (audio === 'dublado') return <span className="flex-shrink-0 text-[10px] font-bold px-1.5 py-0.5 rounded bg-verde/20 text-green-300 border border-verde/40">DUBLADO</span>;
  if (audio === 'legendado') return <span className="flex-shrink-0 text-[10px] font-bold px-1.5 py-0.5 rounded bg-azul/20 text-sky-300 border border-azul/40">LEGENDADO</span>;
  return <span className="flex-shrink-0 text-[10px] px-1.5 py-0.5 rounded bg-painel text-gray-500 border border-borda" title="O título no site não diz se é dublado ou legendado">áudio não informado</span>;
}

// Mostra o que cada site do usuário tem com esse nome.
//  nomes   = nomes pesquisados no site, em ordem
//  aceitar = nomes que valem como "é esse" (padrão: os mesmos)
//  continuacao = é 2ª temporada em diante (o dublado do site pode ser só da 1ª)
//  animes = fichas da AniList, de onde sai a página na Crunchyroll e na Netflix
//  refazer = { idDoSite: n } muda quando a busca daquele site foi trocada e vale procurar de novo
//  onDetalhes / onUsarLink = ações opcionais em cada resultado
export default function NosSites({ sites, animes, nomes, aceitar, titulo, onDetalhes, onUsarLink, linkSalvo, continuacao = false, animeId, qualidade, legendas, onResultados, refazer }) {
  const [res, setRes] = useState({});
  // Procura só nos sites que faltam: pôr um site novo não refaz a busca nos outros.
  const base = JSON.stringify([nomes, aceitar]);
  const vez = (s) => refazer?.[s.id] || 0;
  const chave = JSON.stringify([sites.map((s) => [s.id, vez(s), s.busca]), base]);
  const feito = useRef({ base: null, vezes: new Map() });
  const pode = podeLerSites();

  useEffect(() => {
    if (feito.current.base !== base) { feito.current = { base, vezes: new Map() }; setRes({}); }
    const agora = feito.current;
    if (pode) for (const s of sites) {
      const ja = agora.vezes.get(s.id);
      // O app aprendeu a pesquisar no site depois da resposta: só procura de novo se ainda não tinha achado.
      const aprendeu = ja && ja.busca !== s.busca && res[s.id] && res[s.id].status !== 'achou';
      if (ja && ja.n === vez(s) && !aprendeu) continue;
      agora.vezes.set(s.id, { n: vez(s), busca: s.busca });
      setRes(({ [s.id]: _velho, ...m }) => m);
      if (ehOficial(s.home)) {
        const itens = paginasOficiais(s, animes);
        setRes((m) => ({ ...m, [s.id]: { status: itens.length ? 'achou' : 'oficial', itens } }));
        continue;
      }
      buscarNoSite({ urls: urlsDeBusca(s, nomes), nomes: aceitar || nomes, site: s.id, termos: nomes })
        .catch(() => ({ status: 'erro', itens: [] }))
        // Resposta de uma busca que já foi trocada por outra não entra.
        .then((r) => { if (feito.current === agora) setRes((m) => ({ ...m, [s.id]: r })); });
    }
    // eslint-disable-next-line
  }, [chave]);

  useEffect(() => { onResultados?.(res); /* eslint-disable-next-line */ }, [res]);

  // Só afirma "tem dublado" quando o título é o próprio anime; nome parecido é outro aviso.
  const dub = useMemo(() => {
    const com = (f) => sites.filter((s) => res[s.id]?.itens.some((i) => i.audio === 'dublado' && f(i))).map((s) => s.nome);
    return { exato: com((i) => i.exato), parecido: com((i) => !i.exato) };
  }, [res, sites]);
  const terminou = sites.every((s) => res[s.id]);

  if (sites.length === 0) return <p className="text-sm text-gray-500">Você ainda não cadastrou nenhum site de anime.</p>;

  return (
    <div className="space-y-2.5">
      <p className="text-xs text-gray-400">
        {!pode
          ? (ehDesktop() ? 'Feche e abra o app de novo pra ativar a busca nos sites.' : 'A lista de cada site (com dublado/legendado) só aparece no app do PC. Aqui dá pra abrir a busca direto no site.')
          : !terminou ? 'Procurando nos seus sites…'
            : dub.exato.length ? <><b className="text-green-300">Tem dublado</b> em: {dub.exato.join(', ')}.{continuacao && ' Confira se já inclui esta temporada.'}</>
              : dub.parecido.length ? 'Dublado só apareceu em títulos parecidos; confira na lista se é o mesmo anime.'
                : 'Nenhum resultado marcado como dublado nos seus sites.'}
      </p>
      {sites.map((cadastro) => {
        const r = res[cadastro.id];
        // O app pode ter acabado de descobrir como ele pesquisa: vale o que foi conferido por último.
        const s = r?.site && (r.site.busca_em || 0) >= (cadastro.busca_em || 0) ? { ...cadastro, ...r.site } : cadastro;
        const naoSabe = r && r.status !== 'achou' && s.busca_ok === false;
        const pt = legendaPt(s, legendas, animeId, r?.itens[0]?.url), fora = idiomaDeFora(s, pt);
        const medida = nomeQualidade(alturaMedida(qualidade, s, animeId, r?.itens[0]?.url));
        return (
          <div key={s.id} className="rounded-xl border border-borda bg-painel2/50 p-3">
            <div className="flex items-center gap-2 text-sm">
              <span className="font-semibold text-white truncate flex-1">{s.nome}{medida && <span className="ml-2 text-[11px] font-normal text-green-300" title="Medido no player enquanto você assistia">{medida}</span>}{fora && <span className="ml-2 text-[11px] font-normal text-amber-300">{fora}</span>}{pt && s.idioma && s.idioma !== 'pt' && <span className="ml-2 text-[11px] font-normal text-green-300">legenda em português</span>}</span>
              {pode && (
                <span className="text-[11px] text-gray-400">
                  {!r ? 'procurando…' : r.status === 'achou' ? `${r.itens.length} encontrado${r.itens.length > 1 ? 's' : ''}` : r.status === 'oficial' ? 'não sei se tem: abra a busca' : s.humano ? 'pede verificação: abra a busca' : naoSabe ? 'não sei pesquisar neste site' : r.status === 'nada' ? 'não encontrou' : 'não consegui ler o site'}
                </span>
              )}
              <button onClick={() => abrirLeituraBusca(urlsDeBusca(s, nomes), titulo, animeId)}
                className="text-[11px] px-2 py-1 rounded-md bg-painel border border-borda text-gray-300 hover:text-white">Abrir busca ↗</button>
            </div>
            {r?.itens.length > 0 && (
              <ul className="mt-2 divide-y divide-borda max-h-64 overflow-y-auto">
                {r.itens.map((i) => (
                  <li key={i.url} className="flex items-center gap-2 py-1.5">
                    {onDetalhes
                      ? <button onClick={() => onDetalhes(i)} title="Ver sinopse e episódios" className="flex-1 min-w-0 text-left text-[13px] text-gray-200 hover:text-white hover:underline truncate">{i.titulo}</button>
                      : <span className="flex-1 min-w-0 text-[13px] text-gray-200 truncate" title={i.titulo}>{i.titulo}</span>}
                    {ehOficial(i.url) ? <span className="flex-shrink-0 text-[10px] text-gray-500">áudio na página</span> : <SeloAudio audio={i.audio} />}
                    {onUsarLink && (linkSalvo === i.url
                      ? <span className="text-[11px] text-green-400 px-1.5">✓ salvo</span>
                      : <button onClick={() => onUsarLink(i.url)} title="O botão Assistir deste anime passa a abrir aqui"
                          className="text-[11px] px-2 py-1 rounded-md bg-painel border border-borda text-gray-300 hover:text-white">Usar este</button>)}
                    <button onClick={() => abrirLeitura(i.url, i.titulo, animeId)}
                      className="text-[11px] px-2 py-1 rounded-md bg-verde text-white font-semibold hover:brightness-110">▶ Abrir</button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        );
      })}
    </div>
  );
}
