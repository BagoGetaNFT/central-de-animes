import { useState, useEffect } from 'react';
import { useRota } from './lib/router.js';
import { MENU, APP } from './lib/const.js';
import Sidebar, { DrawerMenu } from './components/Sidebar.jsx';
import AnimeInicio from './views/AnimeInicio.jsx';
import AnimeAdaptacoes from './views/AnimeAdaptacoes.jsx';
import AnimeTemporada from './views/AnimeTemporada.jsx';
import AnimeCalendario from './views/AnimeCalendario.jsx';
import AnimeLancamentos from './views/AnimeLancamentos.jsx';
import AnimePesquisa from './views/AnimePesquisa.jsx';
import AnimeFavoritos from './views/AnimeFavoritos.jsx';
import ConfigAnime from './views/ConfigAnime.jsx';
import Login from './views/Login.jsx';

// Qualquer outra rota cai no início.
const TELAS = {
  'pesquisa-anime': AnimePesquisa, 'favoritos-anime': AnimeFavoritos, temporada: AnimeTemporada,
  calendario: AnimeCalendario, lancamentos: AnimeLancamentos, anime: AnimeAdaptacoes, login: Login, config: ConfigAnime,
};

export default function App() {
  const { base } = useRota();
  const [menuAberto, setMenuAberto] = useState(false);
  useEffect(() => { setMenuAberto(false); }, [base]);
  const Tela = TELAS[base] || AnimeInicio;

  const rotaAtiva = '/' + base;
  const itemAtual = MENU.find((m) => !m.sep && m.rota === rotaAtiva);

  return (
    <div className="flex min-h-screen bg-fundo">
      <Sidebar rotaAtiva={rotaAtiva} />
      <DrawerMenu aberto={menuAberto} onFechar={() => setMenuAberto(false)} rotaAtiva={rotaAtiva} />

      <div className="flex-1 min-w-0 flex flex-col">
        {/* Topo mobile */}
        <div className="md:hidden sticky top-0 z-30 bg-fundo/95 backdrop-blur border-b border-borda px-3 py-2 flex items-center gap-2"
          style={{ paddingTop: 'calc(env(safe-area-inset-top) + 0.5rem)' }}>
          <button onClick={() => setMenuAberto(true)} aria-label="Abrir menu"
            className="p-2 -ml-1 rounded-lg text-gray-200 hover:bg-painel2 active:bg-painel2">
            <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
              <path d="M4 6h16M4 12h16M4 18h16" />
            </svg>
          </button>
          <span className="text-xl leading-none">{itemAtual?.icone || APP.icone}</span>
          <span className="font-bold text-white flex-1 truncate">{itemAtual?.label || APP.nome}</span>
        </div>

        <main className="flex-1 px-4 sm:px-6 py-5 max-w-[1500px] w-full mx-auto">
          <Tela />
        </main>
      </div>
    </div>
  );
}
