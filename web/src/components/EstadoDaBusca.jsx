import { idiomaDeFora } from '../lib/recomenda.js';
import { ehOficial } from '../lib/leitor.js';

// Se o app já sabe pesquisar neste site. Sem informação (fora do app), não mostra nada.
// onLegenda(true|false|null) = a pessoa corrige se o site tem legenda em português; null volta pro automático.
export default function EstadoDaBusca({ s, onLegenda }) {
  const [texto, cor] = s.descobrindo ? ['Descobrindo como este site pesquisa…', 'text-sky-300']
    : s.conferir ? ['Ainda não conferi a pesquisa deste site', 'text-gray-400']
    : s.busca_tentou && s.busca_ok == null ? ['O site não abriu quando tentei conferir a pesquisa. Tento de novo mais tarde.', 'text-amber-300']
    : s.humano ? ['Este site pede pra provar que você é humano, então o app não consegue pesquisar nele. Abra o site e procure por lá.', 'text-amber-300']
    : s.busca_ok === true ? ['✓ pesquisa funcionando', 'text-green-300']
      : s.busca_ok === false ? ['Não achei a pesquisa deste site. Procure um anime nele e cole o link da página de resultados no campo de adicionar site.', 'text-amber-300']
        : ['', ''];
  const fora = idiomaDeFora(s);
  if (!texto && !fora) return null;
  // O que a pessoa marcou, na ordem: automático, sim, não, e volta pro automático.
  const marcado = typeof s.legenda_pt === 'boolean' ? s.legenda_pt : null;
  const proximo = marcado === null ? s.idioma !== 'pt' : marcado === (s.idioma !== 'pt') ? !marcado : null;
  const sozinho = s.idioma === 'pt' ? 'sim' : s.idioma ? 'vejo em cada anime' : 'ainda não sei';
  return (
    <div className={'text-[11px] ' + cor}>
      {texto}{fora && <span className="text-amber-300">{texto && ' · '}{fora}</span>}
      {onLegenda && !s.descobrindo && !ehOficial(s.home) && (
        <button onClick={() => onLegenda(proximo)} title="Os sites com legenda em português são recomendados primeiro. Clique pra corrigir."
          className="ml-2 underline text-gray-400 hover:text-white">
          Legenda em português: {marcado === null ? sozinho : `${marcado ? 'sim' : 'não'} (você marcou)`}
        </button>
      )}
    </div>
  );
}
