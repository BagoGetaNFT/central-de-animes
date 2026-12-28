// Barra de endereço no rodapé da Netflix: a pessoa cola o link de acesso dela e entra.
// Não guarda nem manda o link pra lugar nenhum, só abre. Só aparece deslogado.
(function () {
  if (window !== window.top || !/(^|\.)netflix\.com$/.test(location.hostname)) return;
  const novo = (tag, estilo, mais) => { const e = Object.assign(document.createElement(tag), mais); Object.assign(e.style, estilo); return e; };
  const letra = { font: '13px Segoe UI, sans-serif', borderRadius: '6px', padding: '6px 10px', boxSizing: 'border-box' };
  const caixa = novo('div', { position: 'fixed', left: '0', right: '0', bottom: '0', zIndex: '2147483647', display: 'none' });
  const barra = novo('form', { display: 'flex', gap: '8px', alignItems: 'center', padding: '6px 10px', background: '#0b0f17', borderTop: '1px solid #263045' });
  const rotulo = novo('label', { font: letra.font, color: '#9ca3af' }, { textContent: 'Endereço' });
  const campo = novo('input', { ...letra, flex: '1', minWidth: '0', background: '#151c2b', color: '#fff', border: '1px solid #263045' },
    { type: 'text', placeholder: 'Cole seu link de acesso aqui e aperte Enter', spellcheck: false, autocomplete: 'off' });
  campo.setAttribute('aria-label', 'Endereço');
  const ir = novo('button', { ...letra, background: '#22c55e', color: '#fff', border: '0', fontWeight: '600', cursor: 'pointer' }, { type: 'submit', textContent: 'Ir' });
  barra.append(rotulo, campo, ir);
  caixa.attachShadow({ mode: 'closed' }).append(barra);
  // O site não pode tratar o que é digitado aqui como atalho dele.
  for (const t of ['keydown', 'keyup', 'keypress', 'paste']) barra.addEventListener(t, (e) => e.stopPropagation());
  let editando = false;
  campo.addEventListener('focus', () => { editando = true; campo.select(); });
  campo.addEventListener('blur', () => { editando = false; });
  barra.addEventListener('submit', (e) => {
    e.preventDefault();
    let v = campo.value.trim();
    if (!v) return;
    if (!/^https?:\/\//i.test(v)) v = 'https://' + v;
    campo.blur();
    location.href = v;
  });
  // Deslogado, toda página da Netflix tem o botão Entrar.
  const deslogado = () => /\/login\b/i.test(location.pathname) || !!document.querySelector('a[href*="/login" i]');
  setInterval(() => {
    if (!document.body) return;
    if (!caixa.isConnected) document.documentElement.append(caixa);
    caixa.style.display = deslogado() && !document.fullscreenElement ? 'block' : 'none';
    if (!editando) campo.value = location.href;
  }, 500);
})();
