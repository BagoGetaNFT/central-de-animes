// Roda em todos os quadros da janela de assistir. Olha no player quais legendas existem e:
//  - liga a de português, uma vez por vídeo (depois disso vale o que a pessoa escolher);
//  - sai do "H-Sub" (legenda grudada na imagem, em inglês) pro "Sub", onde dá pra escolher o idioma.
(function () {
  if (window.__centralLegendaLigada) return;
  // Serviço oficial já lembra a legenda que a pessoa escolheu na conta dela.
  if (/(^|\.)(netflix|crunchyroll|primevideo|amazon|disneyplus|hbomax|max|hidive|hulu|bilibili|youtube)\.[a-z.]+$/i.test(location.hostname)) return;
  window.__centralLegendaLigada = true;
  var PT = /portugu|brazil|brasil|\bpt[-_ ]?br\b/i;
  var MENU = /^(portugu[eê]s|portuguese|brazilian portuguese|pt-br)\b.{0,25}$/i;
  var ARQUIVO = /\.(vtt|srt|ass)([?#]|$)/i, MINIATURA = /thumb|preview|sprite|storyboard/i;
  var ARQUIVO_PT = /[\/_.-](por|pob|pt|pt[-_]?br|portuguese)([_.-][\w-]*)?\.(vtt|srt|ass)([?#]|$)/i;

  function lista(t) { return t ? (t.toArray ? t.toArray() : Array.prototype.slice.call(t)) : []; }
  function legendas(dono) {
    return lista(dono.textTracks).filter(function (t) { return t.kind === 'subtitles' || t.kind === 'captions'; });
  }
  function ehPt(t) { return PT.test(t.label || '') || /^(pt|por|pob)\b/i.test(t.language || ''); }
  // O player "vidstack" tem a lista dele, que é a que vale; nos outros, a do próprio vídeo.
  function faixas() {
    var r = [];
    document.querySelectorAll('media-player').forEach(function (p) { try { r = r.concat(legendas(p)); } catch (e) {} });
    if (!r.length) document.querySelectorAll('video').forEach(function (v) { r = r.concat(legendas(v)); });
    return r;
  }
  function doMenu() {
    if (!document.querySelector('video')) return null;
    var c = document.querySelectorAll('li,button,[role^="menuitem"],[role="option"]'), r = [];
    for (var i = 0; i < c.length && i < 3000; i++) if (MENU.test((c[i].textContent || '').trim()) && ehLegenda(c[i])) r.push(c[i]);
    // Num <li><button>, quem recebe o clique é o de dentro.
    r = r.filter(function (x) { return !r.some(function (y) { return y !== x && x.contains(y); }); });
    return brasil(r, function (x) { return x.textContent; });
  }
  // Só opção dentro do menu de legendas: nunca a de áudio nem a de idioma do site.
  function ehLegenda(x) {
    for (var i = 0, e = x; i < 6 && e && e !== document.body; i++, e = e.parentElement) {
      var nome = [e.id, e.getAttribute('class'), e.getAttribute('aria-label'), e.getAttribute('data-name')].join(' ');
      if (/audio|dub|site-lang|locale/i.test(nome)) return false;
      if (/subtitle|caption|legenda|\bsubs?\b|[-_]cc\b|\bcc[-_]/i.test(nome)) return true;
    }
    return false;
  }
  // Tendo as duas, a do Brasil vem antes da de Portugal.
  function brasil(l, nome) { return l.filter(function (x) { return /bra[sz]il|pt[-_ ]?br/i.test(nome(x) || ''); })[0] || l[0] || null; }
  // O player "artplayer" só monta a lista de legendas quando o menu abre: abre escondido, lê, já
  // escolhe a de português se tiver, e volta. Uma vez por vídeo.
  var art = null;
  function doArt() {
    var p = document.querySelector('.art-video-player'), v = p && p.querySelector('video');
    if (!v || !(v.duration > 180)) return art;
    var qual = location.href + '|' + Math.round(v.duration);
    if (art && (art.qual === qual && (art.leu || art.vezes > 8))) return art;
    if (!art || art.qual !== qual) art = { qual: qual, vezes: 0, leu: false, pt: false, outras: 0 };
    art.vezes++;
    var texto = function (x) { return (x.textContent || '').replace(/\s+/g, ' ').trim(); };
    var itens = function () { return Array.prototype.slice.call(p.querySelectorAll('.art-setting-panel.art-current .art-setting-item')); };
    if (p.classList.contains('art-setting-show')) return art; // a pessoa está no menu: não atrapalha
    var menu = itens().filter(function (x) { return /^(subtitles?|captions?|legendas?)$/i.test(texto(x.querySelector('.art-setting-item-left') || x)); })[0];
    if (!menu) return art;
    menu.click();
    var volta = p.querySelector('.art-setting-panel.art-current .art-setting-item-back');
    if (!volta) return art;
    var opcoes = itens().filter(function (x) { return x !== volta && !/^(off|none|desligad[ao])$/i.test(texto(x)); });
    var pt = brasil(opcoes.filter(function (x) { return PT.test(texto(x)); }), texto);
    art.outras = opcoes.length;
    art.leu = opcoes.length > 0;
    art.pt = !!pt;
    if (pt) pt.click();
    volta = p.querySelector('.art-setting-panel.art-current .art-setting-item-back');
    if (volta) volta.click();
    return art;
  }

  function olhar() {
    var a = doArt();
    if (a) return { faixas: [], faixa: null, menu: null, pt: a.pt, outras: a.leu ? a.outras : 0 };
    var f = faixas(), pt = brasil(f.filter(ehPt), function (t) { return (t.label || '') + ' ' + (t.language || ''); }), menu = pt ? null : doMenu();
    var arquivos = performance.getEntriesByType('resource').map(function (r) { return r.name; }).filter(function (n) { return ARQUIVO.test(n) && !MINIATURA.test(n); });
    return { faixas: f, faixa: pt, menu: menu, pt: !!pt || !!menu || arquivos.some(function (n) { return ARQUIVO_PT.test(n); }), outras: Math.max(f.length, arquivos.length) };
  }

  // vezes = quantas conferidas já fez em cada vídeo; 4 = não mexe mais.
  var vezes = {}, atual = '';
  function mexeu(e) { if (e.isTrusted && vezes[atual]) vezes[atual] = 4; } // depois de ligar, quem manda é a pessoa
  ['pointerdown', 'keydown'].forEach(function (t) { window.addEventListener(t, mexeu, true); });
  function ligar(o) {
    var v = document.querySelector('video');
    if (!v || !(v.duration > 180)) return; // ainda carregando, ou é propaganda
    // Pela duração, não pelo endereço: trocar a qualidade não é outro vídeo.
    var chave = atual = location.href.split('#')[0] + '|' + Math.round(v.duration);
    vezes[chave] = vezes[chave] || 0;
    if (vezes[chave] >= 4) return; // os primeiros segundos bastam pra vencer o padrão do player
    if (o.faixa) {
      vezes[chave]++;
      if (o.faixa.mode !== 'showing') {
        o.faixas.forEach(function (t) { if (t !== o.faixa && t.mode === 'showing') t.mode = 'disabled'; });
        o.faixa.mode = 'showing';
      }
    } else if (o.menu) {
      vezes[chave] = 4;
      o.menu.click();
    }
  }

  var trocados = {}, HSUB = /^(h-?sub|hard ?sub)$/i, FICA = '__centralFicaNoHsub';
  // Escolheu o H-Sub com a própria mão: o app não troca mais neste site.
  document.addEventListener('click', function (e) {
    var b = e.isTrusted && e.target.closest && e.target.closest('button,[role="tab"],[role="radio"]');
    if (topo && b && HSUB.test((b.innerText || '').trim())) try { sessionStorage.setItem(FICA, '1'); } catch (x) {}
  }, true);
  function sairDoHsub() {
    try { if (sessionStorage.getItem(FICA)) return; } catch (x) {}
    var b = Array.prototype.slice.call(document.querySelectorAll('button,[role="tab"],[role="radio"]'));
    var ativo = function (x) { return [x.getAttribute('aria-pressed'), x.getAttribute('aria-selected'), x.getAttribute('aria-checked')].indexOf('true') >= 0; };
    var texto = function (x) { return (x.innerText || '').trim(); };
    var h = b.filter(function (x) { return HSUB.test(texto(x)) && ativo(x); })[0];
    if (!h) return;
    var s = b.filter(function (x) { return x.parentElement === h.parentElement && /^(s-?sub|sub|soft ?sub)$/i.test(texto(x)) && !x.disabled; })[0];
    var u = new URLSearchParams(location.search), ep = location.pathname + '|' + (u.get('ep') || '');
    if (!s || trocados[ep]) return;
    trocados[ep] = true;
    s.click();
  }

  var topo = window === window.top, achou = { pt: false, outras: 0 };
  function juntar(r) { achou.pt = achou.pt || r.pt === true; achou.outras = Math.max(achou.outras, +r.outras || 0); }
  if (topo) {
    window.addEventListener('message', function (e) { var r = e.data && e.data.__centralLegenda; if (r && typeof r === 'object') juntar(r); });
    window.__centralLegenda = function () { return achou; };
  }
  setInterval(function () {
    try {
      if (topo) sairDoHsub();
      var o = olhar();
      ligar(o);
      if (!o.pt && !o.outras) return;
      var r = { pt: o.pt, outras: o.outras };
      if (topo) juntar(r); else window.top.postMessage({ __centralLegenda: r }, '*');
    } catch (e) { /* player estranho: fica sem a legenda automática */ }
  }, 1500);
})();
