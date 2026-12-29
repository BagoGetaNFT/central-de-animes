//! Descobre sozinho como um site pesquisa: lê o formulário e os links da página inicial,
//! ou digita no campo de pesquisa e olha pra onde o site foi. Quem abre as páginas é o janelas.rs.
use crate::{protecao, sites};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

/// Animes que quase todo site tem. Uma busca de verdade muda de um pro outro.
/// Os dois últimos só entram quando os primeiros deixam dúvida.
pub const SONDAS: [&str; 4] = ["Naruto", "One Piece", "Bleach", "Death Note"];

/// Endereços comuns, pra quando o site não dá nenhuma pista.
pub const PALPITES: [&str; 7] = ["/search?q={q}", "/search?keyword={q}", "/?s={q}", "/busca?q={q}", "/animes?search={q}", "/browse?search={q}", "/filter?keyword={q}"];

/// Página com a lista de animes do site: muitas pesquisam ali mesmo (/browse?q=).
const LISTAS: [&str; 13] = ["search", "browse", "busca", "buscar", "pesquisa", "catalog", "catalogo", "explore", "explorar", "filter", "animes", "anime", "lista-de-animes"];
/// Das páginas do próprio site, os endereços de busca que valem testar (os `?q=`, mais comuns, primeiro).
pub fn das_listas(links: &[String], site: &str) -> Vec<String> {
    let mut v: Vec<(usize, String)> = links
        .iter()
        .filter(|l| protecao::site_de(l) == site)
        .filter_map(|l| {
            let mut u = url::Url::parse(l).ok()?;
            let n = LISTAS.iter().position(|p| u.path().trim_matches('/').eq_ignore_ascii_case(p))?;
            u.set_query(None);
            u.set_fragment(None);
            Some((n, u.to_string()))
        })
        .collect();
    v.sort();
    v.dedup();
    v.truncate(2);
    ["q", "search", "keyword", "query"].iter().flat_map(|c| v.iter().map(move |(_, u)| format!("{u}?{c}={{q}}"))).collect()
}

const CHAVES: [&str; 13] = ["q", "s", "search", "keyword", "query", "busca", "buscar", "pesquisa", "term", "k", "title", "nome", "phrase"];
const PASTAS: [&str; 6] = ["search", "busca", "buscar", "pesquisa", "pesquisar", "procurar"];
const MARCA: &str = "centralmarca";

/// Pistas da página inicial, da mais certa pra menos: o que o site conta pro Google,
/// os formulários e os links de busca prontos.
pub const PISTAS: &str = r#"(function(){
  var r = [], M = 'centralmarca';
  var CH = /^(q|s|search|keyword|query|busca|buscar|pesquisa|term|k|title|nome|phrase)$/i;
  function add(u){ u = u.replace(M, '{q}'); if (r.indexOf(u) < 0 && r.length < 6) r.push(u); }
  document.querySelectorAll('script[type="application/ld+json"]').forEach(function(s){
    if (s.textContent.length > 200000) return;
    var d; try { d = JSON.parse(s.textContent); } catch(e) { return; }
    (function ver(o, n){
      if (!o || typeof o !== 'object' || n > 6) return;
      if (/SearchAction/.test([].concat(o['@type'] || []).join())) [].concat(o.target || []).forEach(function(t){
        t = typeof t === 'string' ? t : t && t.urlTemplate;
        if (typeof t === 'string') try { add(new URL(t.replace(/\{[^}]+\}/, M), location.href).href); } catch(e) {}
      });
      Object.keys(o).forEach(function(k){ ver(o[k], n + 1); });
    })(d, 0);
  });
  document.querySelectorAll('form').forEach(function(f){
    if (/post/i.test(f.getAttribute('method') || '') || f.querySelector('input[type=password],input[type=email]')) return;
    var c = [].slice.call(f.querySelectorAll('input[name]')).filter(function(i){
      return i.type === 'search' || (i.type === 'text' && (CH.test(i.name) || /busc|pesq|search|procur/i.test(i.placeholder + ' ' + i.id + ' ' + i.className)));
    })[0];
    if (!c) return;
    try {
      var u = new URL(f.getAttribute('action') || location.href, location.href); u.search = ''; u.hash = '';
      [].slice.call(f.querySelectorAll('input[type=hidden][name]'), 0, 4).forEach(function(h){ if (h.value) u.searchParams.append(h.name, h.value); });
      u.searchParams.append(c.name, M); add(u.href);
    } catch(e) {}
  });
  document.querySelectorAll('a[href*="="]').forEach(function(a){
    try {
      var u = new URL(a.href), k = Array.from(u.searchParams).filter(function(p){ return CH.test(p[0]) && /[a-z]{3}/i.test(p[1]); })[0];
      if (k) { u.search = ''; u.hash = ''; u.searchParams.append(k[0], M); add(u.href); }
    } catch(e) {}
  });
  return r;
})()"#;

/// Digita a 1ª sonda no campo de pesquisa e manda. Só mexe em campo de busca, nunca em login.
pub const DIGITAR: &str = r#"(function(){
  var c = [].slice.call(document.querySelectorAll('input')).filter(function(i){
    var f = i.form;
    if (f && (/post/i.test(f.getAttribute('method') || '') || f.querySelector('input[type=password],input[type=email]'))) return false;
    if (i.disabled || i.readOnly || !i.getClientRects().length) return false;
    return i.type === 'search' || (i.type === 'text' && /busc|pesq|search|procur/i.test([i.placeholder, i.id, i.name, i.className, i.getAttribute('aria-label')].join(' ')));
  })[0];
  if (!c) return false;
  c.focus();
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(c, 'Naruto');
  ['input', 'change'].forEach(function(t){ c.dispatchEvent(new Event(t, { bubbles: true })); });
  setTimeout(function(){
    var segue = true;
    ['keydown', 'keypress', 'keyup'].forEach(function(t){
      if (!c.dispatchEvent(new KeyboardEvent(t, { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true }))) segue = false;
    });
    if (segue && c.form) c.form.requestSubmit();
  }, 300);
  return true;
})()"#;

pub const LINKS: &str = "[].slice.call(document.links, 0, 400).map(function(a){ return a.href; })";

/// O site está pedindo pra provar que é uma pessoa. O app não tenta passar: só avisa.
pub const HUMANO: &str = r#"(function(){
  return document.links.length < 5 && !!document.querySelector('#challenge-form,#challenge-running,#cf-challenge-running,input[name="cf-turnstile-response"],script[src*="challenge-platform"],script[src*="challenges.cloudflare.com"]');
})()"#;

/// Abriu o site mesmo? Página de erro ou de "confirme que é humano" quase não tem link.
pub const ABRIU: &str = r#"(function(){
  return /^https?:$/.test(location.protocol) && document.links.length >= 5 && !document.querySelector('#challenge-form,#challenge-running,script[src*="challenge-platform"][src*="orchestrate"]');
})()"#;

/// Tem site brasileiro com a página marcada como inglês: o texto desempata.
pub const IDIOMA: &str = r#"(function(){
  var t = (document.body ? document.body.innerText : '').toLowerCase(), pt = t.match(/assistir|dublado|legendado|epis[oó]dio|in[ií]cio|temporada|lan[cç]amento|g[eê]nero/g) || [];
  return pt.length > 1 ? 'pt' : (document.documentElement.lang || '').slice(0, 2).toLowerCase();
})()"#;

/// O endereço de uma busca pronta vira modelo: /search?q=naruto -> /search?q={q}
/// Sem `termo` (link colado pela pessoa), vale o campo que tem cara de busca.
pub fn modelo_do_link(link: &str, termo: Option<&str>) -> Option<String> {
    let mut u = url::Url::parse(link).ok()?;
    u.set_fragment(None);
    let igual = |v: &str| termo.map_or(v.chars().any(char::is_alphanumeric), |t| v.eq_ignore_ascii_case(t));
    let pares: Vec<(String, String)> = u.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    let campo = pares.iter().position(|(k, v)| igual(v) && (termo.is_some() || CHAVES.contains(&k.to_lowercase().as_str())));
    if let Some(i) = campo {
        u.set_query(None);
        let mut q = u.query_pairs_mut();
        for (j, (k, v)) in pares.iter().enumerate() {
            if j == i {
                q.append_pair(k, MARCA);
            } else if !v.is_empty() && !["page", "p", "pagina"].contains(&k.as_str()) {
                q.append_pair(k, v);
            }
        }
        drop(q);
    } else {
        let partes: Vec<String> = u.path_segments()?.map(str::to_owned).collect();
        let i = (1..partes.len()).find(|&i| {
            let v = percent_encoding::percent_decode_str(&partes[i]).decode_utf8_lossy().replace(['+', '-'], " ");
            igual(&v) && PASTAS.contains(&partes[i - 1].to_lowercase().as_str()) // /anime/naruto é a página do anime, não uma busca
        })?;
        let novas: Vec<&str> = partes.iter().enumerate().map(|(j, p)| if j == i { MARCA } else { p }).collect();
        u.set_path(&novas.join("/"));
        u.set_query(None);
    }
    Some(u.to_string().replacen(MARCA, "{q}", 1))
}

/// Endereço que faz alguma coisa (sair, comprar, apagar…) nunca é aberto como se fosse busca.
static ACAO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)log-?out|sign-?out|\bsair\b|delete|excluir|remov|\bcart\b|carrinho|compra|checkout|\bvot[eao]|unsubscribe|login|signup|cadastr").unwrap());

/// O modelo veio de uma página da internet: só vale se for do próprio site e tiver um lugar pro nome.
pub fn valido(modelo: &str, site: &str) -> bool {
    let com = |t: &str| modelo.replace("{q}", t);
    let limpo = url::Url::parse(&com("a")).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.username().is_empty() && u.password().is_none());
    limpo && !ACAO.is_match(modelo) && modelo.len() <= 300 && modelo.matches("{q}").count() == 1
        && protecao::host_de(&com("a")) == protecao::host_de(&com("b"))
        && protecao::site_de(&com("a")) == site
}

/// Quantos animes de cada página são da sonda pedida.
fn conta(pagina: &[Value], sonda: &str) -> usize {
    sites::filtrar(pagina, &[sonda.to_owned()]).len()
}
/// Em quantas páginas (na ordem das SONDAS) apareceu mais do anime pedido que em todas as outras.
/// Uma só pode ser sorte: a página inicial de muitos sites sorteia os animes da vez.
pub fn acertos(paginas: &[Vec<Value>]) -> usize {
    (0..paginas.len()).filter(|&i| (0..paginas.len()).all(|j| i == j || conta(&paginas[i], SONDAS[i]) > conta(&paginas[j], SONDAS[i]))).count()
}
