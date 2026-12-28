import { useEffect, useMemo, useState } from 'react';
import { abrirLeitura, abrirLeituraBusca, ehDesktop, ehOficial, paginasOficiais, podeLerSites, buscarNoSite } from '../lib/leitor.js';
import { urlsDeBusca } from '../lib/animeNomes.js';
import { alturaMedida, nomeQualidade } from '../lib/recomenda.js';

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
//  onDetalhes / onUsarLink = ações opcionais em cada resultado
export default function NosSites({ sites, animes, nomes, aceitar, titulo, onDetalhes, onUsarLink, linkSalvo, continuacao = false, animeId, qualidade, onResultados }) {
  const [res, setRes] = useState({});
  const chave = JSON.stringify([sites.map((s) => s.id), nomes, aceitar]);
  const pode = podeLerSites();

  useEffect(() => {
    let vivo = true;
    setRes({});
    if (pode) for (const s of sites) {
      if (ehOficial(s.home)) {
        const itens = paginasOficiais(s, animes);
        setRes((m) => ({ ...m, [s.id]: { status: itens.length ? 'achou' : 'oficial', itens } }));
        continue;
      }
      buscarNoSite({ urls: urlsDeBusca(s, nomes), nomes: aceitar || nomes })
        .catch(() => ({ status: 'erro', itens: [] }))
        .then((r) => { if (vivo) setRes((m) => ({ ...m, [s.id]: r })); });
    }
    return () => { vivo = false; };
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
      {sites.map((s) => {
        const r = res[s.id];
        const medida = nomeQualidade(alturaMedida(qualidade, s, animeId, r?.itens[0]?.url));
        return (
          <div key={s.id} className="rounded-xl border border-borda bg-painel2/50 p-3">
            <div className="flex items-center gap-2 text-sm">
              <span className="font-semibold text-white truncate flex-1">{s.nome}{medida && <span className="ml-2 text-[11px] font-normal text-green-300" title="Medido no player enquanto você assistia">{medida}</span>}</span>
              {pode && (
                <span className="text-[11px] text-gray-400">
                  {!r ? 'procurando…' : r.status === 'achou' ? `${r.itens.length} encontrado${r.itens.length > 1 ? 's' : ''}` : r.status === 'oficial' ? 'não sei se tem: abra a busca' : r.status === 'nada' ? 'não encontrou' : 'não consegui ler o site'}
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
