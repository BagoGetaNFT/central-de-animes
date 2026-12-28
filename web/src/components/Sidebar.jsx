import { MENU, APP } from '../lib/const.js';
import { navegar } from '../lib/router.js';

// Conteúdo do menu (cabeçalho + navegação + rodapé), usado tanto no
// menu lateral do PC quanto na gaveta do celular.
function Conteudo({ rotaAtiva, contagens = {}, onNavegar }) {
  const ir = (rota) => {
    navegar(rota);
    if (onNavegar) onNavegar();
  };
  return (
    <>
      {/* Cabeçalho */}
      <div className="px-5 py-5 flex items-center gap-3 border-b border-borda">
        <span className="text-2xl leading-none">{APP.icone}</span>
        <div className="leading-tight">
          <div className="font-bold text-white tracking-tight">{APP.nome}</div>
          <div className="text-[11px] text-gray-500 mt-0.5">{APP.sub}</div>
        </div>
      </div>

      {/* Navegação */}
      <nav className="flex-1 px-2.5 py-3 space-y-0.5 overflow-y-auto">
        {MENU.map((item, i) =>
          item.sep ? (
            <div key={'s' + i} className="px-3 pt-4 pb-1.5 text-[10px] font-semibold uppercase tracking-[0.12em] text-gray-600">
              {item.sep}
            </div>
          ) : (
            <button
              key={item.rota}
              onClick={() => ir(item.rota)}
              className={`group w-full flex items-center gap-3 rounded-lg px-3 py-2.5 text-[14px] font-medium transition-colors
                ${rotaAtiva === item.rota
                  ? 'bg-azul/15 text-white'
                  : 'text-gray-400 hover:bg-painel2 hover:text-gray-100 active:bg-painel2'}`}
            >
              {/* Barrinha do item ativo */}
              <span className={`w-0.5 h-5 rounded-full -ml-1.5 ${rotaAtiva === item.rota ? 'bg-azul' : 'bg-transparent'}`} />
              <span className="w-5 text-center text-base leading-none">{item.icone}</span>
              <span className="flex-1 text-left truncate">{item.label}</span>
              {contagens[item.rota] > 0 && (
                <span className={`text-[10px] rounded-full px-1.5 py-0.5 font-semibold
                  ${rotaAtiva === item.rota ? 'bg-azul/30 text-azul' : 'bg-painel2 text-gray-500 group-hover:text-gray-300'}`}>
                  {contagens[item.rota]}
                </span>
              )}
            </button>
          )
        )}
      </nav>

      <div className="px-5 py-3 border-t border-borda text-[10px] text-gray-600">
        Feito para você · 100% local
      </div>
    </>
  );
}

// Menu lateral fixo (somente no PC / telas largas).
export default function Sidebar({ rotaAtiva, contagens = {} }) {
  return (
    <aside className="w-64 flex-shrink-0 bg-painel border-r border-borda h-screen sticky top-0 overflow-y-auto hidden md:flex flex-col">
      <Conteudo rotaAtiva={rotaAtiva} contagens={contagens} />
    </aside>
  );
}

// Gaveta deslizante (somente no celular). Abre por cima do conteúdo.
export function DrawerMenu({ aberto, onFechar, rotaAtiva, contagens = {} }) {
  return (
    <div className={`md:hidden fixed inset-0 z-40 ${aberto ? '' : 'pointer-events-none'}`} aria-hidden={!aberto}>
      {/* Fundo escurecido */}
      <div
        onClick={onFechar}
        className={`absolute inset-0 bg-black/60 transition-opacity duration-200 ${aberto ? 'opacity-100' : 'opacity-0'}`}
      />
      {/* Painel que desliza da esquerda */}
      <aside
        className={`absolute left-0 top-0 h-full w-[80%] max-w-[300px] bg-painel border-r border-borda flex flex-col shadow-2xl
          transition-transform duration-200 ease-out ${aberto ? 'translate-x-0' : '-translate-x-full'}`}
        style={{ paddingTop: 'env(safe-area-inset-top)' }}
      >
        <Conteudo rotaAtiva={rotaAtiva} contagens={contagens} onNavegar={onFechar} />
      </aside>
    </div>
  );
}
