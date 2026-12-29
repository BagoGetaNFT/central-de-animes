import { useEffect, useState } from 'react';
import { apiGet, apiPost, apiDelete } from '../api.js';
import { ToggleNsfw } from '../components/ui.jsx';
import EstadoDaBusca from '../components/EstadoDaBusca.jsx';
import { useEsperarBusca } from '../lib/esperarBusca.js';
import { ehDesktop, podeLerSites } from '../lib/leitor.js';

export default function ConfigAnime() {
  return (
    <div className="max-w-2xl">
      <h1 className="text-2xl font-bold text-white mb-1">⚙️ Configurações</h1>
      <p className="text-sm text-gray-400 mb-5">Seus sites, preferências e backup.</p>
      <SitesSecao />
      <NavegadoresSecao />
      <Secao titulo="Capas +18">
        <ToggleNsfw />
        <p className="text-xs text-gray-500 mt-2">Marcado, as capas +18 ficam embaçadas até você clicar em “Mostrar capa”.</p>
      </Secao>
      <BackupSecao />
    </div>
  );
}

const SEM_LISTA = 'Não consegui carregar os sites.';

function SitesSecao() {
  const [d, setD] = useState({ sites: [], preferido: null });
  const [url, setUrl] = useState('');
  const [erro, setErro] = useState('');
  const carregar = () => apiGet('/anime/sites').then((r) => { setD(r); setErro((e) => (e === SEM_LISTA ? '' : e)); }).catch(() => setErro(SEM_LISTA));
  useEffect(() => { carregar(); }, []);
  useEsperarBusca(d.sites, carregar);
  const fazer = async (acao, falha) => { setErro(''); try { await acao(); await carregar(); return true; } catch { setErro(falha); return false; } };

  async function adicionar(e) {
    e.preventDefault();
    if (url.trim() && await fazer(() => apiPost('/anime/sites', { url: url.trim() }), 'Esse link não é válido.')) setUrl('');
  }

  return (
    <Secao titulo="Sites pra assistir">
      <form onSubmit={adicionar} className="flex gap-2 mb-3">
        <input value={url} onChange={(e) => setUrl(e.target.value)} placeholder="Link do site (ex.: crunchyroll.com)" aria-label="Link do site"
          className="flex-1 min-w-0 bg-painel2 border border-borda rounded-lg px-3 py-2 text-sm outline-none focus:border-azul" />
        <button className="px-4 py-2 rounded-lg bg-azul text-white text-sm hover:bg-blue-600">＋ Adicionar</button>
      </form>
      {erro && <p className="mb-2 text-sm text-red-300">{erro}</p>}
      <div className="flex flex-col gap-1.5">
        {d.sites.length === 0 && <p className="text-sm text-gray-500">Nenhum site ainda. A Crunchyroll não precisa: ela já aparece sozinha nos animes que têm lá.</p>}
        {d.sites.map((s) => (
          <div key={s.id} className="flex items-center gap-3 bg-painel2 border border-borda rounded-lg px-3 py-2">
            <div className="flex-1 min-w-0">
              <div className="truncate text-sm text-gray-200">{s.nome}</div>
              <EstadoDaBusca s={s} onLegenda={podeLerSites() ? (pt) => fazer(() => apiPost('/anime/sites/' + s.id + '/legenda', { pt }), 'Não consegui guardar.') : undefined} />
            </div>
            {s.id === d.preferido
              ? <span className="text-xs text-amber-300 whitespace-nowrap">★ preferido</span>
              : <button onClick={() => fazer(() => apiPost('/anime/sites/preferido', { id: s.id }), 'Não consegui mudar o preferido.')} className="text-xs text-azul hover:underline whitespace-nowrap">tornar preferido</button>}
            <button onClick={() => fazer(() => apiDelete('/anime/sites/' + s.id), 'Não consegui remover.')} className="text-xs text-gray-400 hover:text-red-300">remover</button>
          </div>
        ))}
      </div>
      <p className="text-xs text-gray-500 mt-2">O botão Assistir procura primeiro no site preferido. A Pesquisa anime procura em todos. Site novo: o app descobre sozinho como ele pesquisa.</p>
    </Secao>
  );
}

function NavegadoresSecao() {
  const [d, setD] = useState(null);
  const [erro, setErro] = useState('');
  useEffect(() => { if (ehDesktop()) apiGet('/navegadores').then(setD).catch(() => {}); }, []);
  if (!d?.servicos) return null;
  const mudar = async (servico, navegador) => {
    setErro('');
    try { setD(await apiPost('/navegadores', { servico, navegador })); } catch { setErro('Não consegui salvar.'); }
  };
  return (
    <Secao titulo="Netflix e Crunchyroll: onde abrir">
      <div className="flex flex-col gap-2">
        {d.servicos.map((s) => (
          <label key={s.id} className="flex items-center gap-3 text-sm text-gray-300">
            <span className="w-28">{s.nome}</span>
            <select value={s.navegador} onChange={(e) => mudar(s.id, e.target.value)}
              className="bg-painel border border-borda rounded-lg px-2 py-1.5 text-sm outline-none focus:border-azul">
              <option value="">Dentro do app</option>
              {d.navegadores.map((n) => <option key={n.id} value={n.id}>{n.nome}</option>)}
            </select>
          </label>
        ))}
      </div>
      {erro && <p className="mt-2 text-sm text-red-300">{erro}</p>}
      <p className="text-xs text-gray-500 mt-2">Dentro do app, você entra na sua conta uma vez e o login fica salvo. Se algum não funcionar, escolha um navegador.</p>
    </Secao>
  );
}

function BackupSecao() {
  const [lista, setLista] = useState([]);
  const [msg, setMsg] = useState('');
  const carregar = () => apiGet('/backups').then(setLista);
  useEffect(() => { carregar(); }, []);

  async function criar() { setMsg(''); try { await apiPost('/backups', {}); setMsg('Backup criado.'); carregar(); } catch (e) { setMsg('Erro: ' + e.message); } }
  async function restaurar(arquivo) {
    if (!confirm(`Restaurar o backup "${arquivo}"? O estado atual será salvo antes como segurança.`)) return;
    setMsg('');
    try { await apiPost('/backups/restaurar', { arquivo }); setMsg('Backup restaurado. Recarregue a página.'); carregar(); }
    catch (e) { setMsg('Erro: ' + e.message); }
  }

  return (
    <Secao titulo="Backups">
      <div className="flex items-center gap-2 mb-3">
        <button onClick={criar} className="px-4 py-2 rounded-lg bg-azul text-white text-sm hover:bg-blue-600">Criar backup agora</button>
        <span className="text-xs text-gray-500">Um backup automático é feito a cada 24h ao abrir o app.</span>
      </div>
      {msg && <div className="mb-3 text-sm text-gray-300 bg-painel2 border border-borda rounded-lg px-3 py-2">{msg}</div>}
      <div className="flex flex-col gap-1 max-h-56 overflow-y-auto">
        {lista.length === 0 && <div className="text-sm text-gray-500">Nenhum backup ainda.</div>}
        {lista.map((b) => (
          <div key={b.arquivo} className="flex items-center gap-2 bg-painel2 border border-borda rounded-lg px-2 py-1.5">
            <span className="flex-1 min-w-0 text-sm text-gray-300 truncate">{b.arquivo}</span>
            <span className="text-[11px] text-gray-500 whitespace-nowrap">{Math.round(b.tamanho / 1024)} KB · {new Date(b.data).toLocaleString('pt-BR')}</span>
            <button onClick={() => restaurar(b.arquivo)} className="text-xs text-azul hover:underline whitespace-nowrap">restaurar</button>
          </div>
        ))}
      </div>
    </Secao>
  );
}

export function Secao({ titulo, children }) {
  return (
    <div className="bg-painel border border-borda rounded-xl p-4 mb-4">
      <div className="text-sm font-semibold text-white mb-3">{titulo}</div>
      {children}
    </div>
  );
}
