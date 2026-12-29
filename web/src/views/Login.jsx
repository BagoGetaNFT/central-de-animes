import { useEffect, useState } from 'react';
import { apiGet } from '../api.js';
import { abrirLeitura, ehOficial, entrarNaConta, temLogins } from '../lib/leitor.js';
import { Secao } from './ConfigAnime.jsx';

const DICA = {
  netflix: 'Entre com email e senha, ou cole seu link de acesso na barra do rodapé da janela.',
  prime: 'A conta é a mesma da Amazon.',
};

// Contas dos serviços: a pessoa entra uma vez na janela do app, e assistir já abre logado.
export default function Login() {
  const [servicos, setServicos] = useState(null);
  const [sites, setSites] = useState([]);
  const [erro, setErro] = useState('');

  useEffect(() => {
    if (!temLogins()) return undefined;
    // Atualiza sozinho enquanto a pessoa entra na outra janela.
    const ver = () => apiGet('/logins').then((s) => { setServicos(s); setErro(''); }).catch(() => setErro('Não consegui ver os logins.'));
    ver();
    apiGet('/anime/sites').then((d) => setSites(d.sites.filter((s) => !ehOficial(s.home)))).catch(() => {});
    const t = setInterval(ver, 2500);
    return () => clearInterval(t);
  }, []);

  const entrar = (s) => entrarNaConta(s.id).then(() => setErro('')).catch(() => setErro(`Não consegui abrir: ${s.nome}.`));

  return (
    <div className="max-w-2xl">
      <h1 className="text-2xl font-bold text-white mb-1">🔑 Login</h1>
      <p className="text-sm text-gray-400 mb-5">Entre na sua conta uma vez. Depois, quando você clicar pra assistir, já abre logado.</p>
      {!temLogins() ? <p className="text-sm text-gray-400">Os logins ficam no app do PC. Abra esta aba por lá.</p> : (
        <>
          {erro && <p className="mb-3 text-sm text-red-300">{erro}</p>}
          <Secao titulo="Serviços">
            <div className="flex flex-col gap-2">
              {!servicos && !erro && <p className="text-sm text-gray-500">Carregando…</p>}
              {(servicos || []).map((s) => (
                <div key={s.id} className="flex items-center gap-3 bg-painel2 border border-borda rounded-lg px-4 py-3">
                  <div className="flex-1 min-w-0">
                    <div className="text-[15px] font-semibold text-white">{s.nome}</div>
                    <div className={`text-xs mt-0.5 ${s.entrou ? 'text-green-300' : 'text-gray-400'}`}>
                      {s.entrou ? '✓ Logado e salvo' : s.entrou === false ? 'Você ainda não entrou' : 'Clique em Entrar pra conferir'}
                    </div>
                    {!s.entrou && DICA[s.id] && <div className="text-xs text-gray-500 mt-0.5">{DICA[s.id]}</div>}
                  </div>
                  <button onClick={() => entrar(s)}
                    className={`px-4 py-2 rounded-lg text-sm font-medium whitespace-nowrap ${s.entrou ? 'bg-painel border border-borda text-gray-200 hover:bg-fundo' : 'bg-azul text-white hover:bg-blue-600'}`}>
                    {s.entrou ? 'Abrir' : 'Entrar'}
                  </button>
                </div>
              ))}
            </div>
            <p className="text-xs text-gray-500 mt-3">
              Depois de entrar, espere aparecer “Logado e salvo” aqui e pode fechar a janela. Sua senha vai direto pro site: o app não vê nem guarda ela.
            </p>
          </Secao>
          {sites.length > 0 && (
            <Secao titulo="Seus sites">
              <div className="flex flex-col gap-1.5">
                {sites.map((s) => (
                  <div key={s.id} className="flex items-center gap-3 bg-painel2 border border-borda rounded-lg px-4 py-2">
                    <span className="flex-1 min-w-0 truncate text-sm text-gray-200">{s.nome}</span>
                    <button onClick={() => abrirLeitura(s.home, s.nome)} className="text-xs text-azul hover:underline">abrir</button>
                  </div>
                ))}
              </div>
              <p className="text-xs text-gray-500 mt-2">Se algum pedir conta, entre por aqui. O login fica salvo do mesmo jeito.</p>
            </Secao>
          )}
        </>
      )}
    </div>
  );
}
