import { abrirServico } from '../lib/leitor.js';

// O que se sabe deste serviço pra temporada em que a pessoa clicou.
function situacao(o, marca, info) {
  const esta = info.continuacao ? 'esta temporada' : 'a 1ª temporada';
  if (marca === false) return 'Você marcou que não dá pra assistir aqui.';
  if (marca === true) return 'Você marcou que dá pra assistir aqui.';
  if (!o.brasil || !o.conhecido) return 'Pode não funcionar no Brasil.';
  if (o.temporada === 'nao') return 'O link daqui é de outra temporada.';
  if (o.aluguel) return (o.temporada === 'nao_sei' ? 'Não sei se tem. ' : '') + 'Pode cobrar aluguel à parte, mesmo de quem assina.';
  if (o.temporada === 'nao_sei') return 'Não sei se tem: abra a busca.';
  if (o.temporada === 'serie') return `A página é da série inteira. Confira se tem ${esta}.`;
  return 'Pela AniList, esta página é desta temporada.';
}

// Crunchyroll, Netflix, Prime Video e companhia, com o mesmo cartão dos sites do usuário.
//  onMarcar(host, true | false | null) = dá / não dá pra assistir aqui / tirar a marca (sem ele, os
//  botões não aparecem)
export default function Servicos({ servicos, marcas, info, logins, titulo, animeId, linkSalvo, onUsarLink, onMarcar }) {
  const botao = 'text-[11px] px-2 py-1 rounded-md bg-painel border border-borda text-gray-300 hover:text-white';
  return (
    <div className="space-y-2.5">
      {servicos.map((o) => {
        const marca = marcas?.[o.host] ?? null;
        const fora = o.temporada === 'nao';
        return (
          <div key={o.chave} className={'rounded-xl border border-borda bg-painel2/50 p-3 ' + (fora ? 'opacity-60' : '')}>
            <div className="flex items-center gap-2 text-sm">
              <span className="font-semibold text-white truncate flex-1">{o.nome}
                {o.qualidade && !fora && <span className="ml-2 text-[11px] font-normal text-green-300">{o.qualidade}</span>}
              </span>
              {onUsarLink && !fora && o.temporada !== 'nao_sei' && (linkSalvo === o.url
                ? <span className="text-[11px] text-green-400 px-1.5">✓ salvo</span>
                : <button onClick={() => onUsarLink(o.url)} title="O botão Assistir deste anime passa a abrir aqui" className={botao}>Usar este</button>)}
              <button onClick={() => abrirServico(o.url, titulo, animeId)}
                className={o.temporada === 'nao_sei' || fora ? botao : 'text-[11px] px-2 py-1 rounded-md bg-verde text-white font-semibold hover:brightness-110'}>
                {o.temporada === 'nao_sei' ? 'Abrir busca ↗' : '▶ Abrir'}
              </button>
            </div>
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 mt-1.5 text-[11px] text-gray-400">
              <span className="flex-1 min-w-[12rem]">{situacao(o, marca, info)}{logins?.[o.chave] === false && ' Falta entrar na sua conta, na aba Login.'}</span>
              {onMarcar && (marca !== null
                ? <button onClick={() => onMarcar(o.host, null)} className="hover:text-white underline">desfazer</button>
                : (
                  <>
                    <button onClick={() => onMarcar(o.host, true)} className="hover:text-green-300">👍 Dá pra assistir</button>
                    <button onClick={() => onMarcar(o.host, false)} title="Não tem esta temporada, ou precisa alugar" className="hover:text-red-300">👎 Não dá</button>
                  </>
                ))}
            </div>
          </div>
        );
      })}
    </div>
  );
}
