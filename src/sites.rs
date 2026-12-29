//! Sites do usuário pra assistir: cadastro, qualidade medida e leitura dos resultados de busca.
use crate::{busca, db::{agora_ms, Banco, Res}, navegador, protecao};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{cmp::Reverse, collections::HashSet, sync::{LazyLock, Mutex, MutexGuard}};
use unicode_normalization::UnicodeNormalization;

// Sites que não usam a busca padrão do WordPress (?s=).
const BUSCA_POR_DOMINIO: [(&str, &str); 3] = [
    ("crunchyroll.com", "/pt-br/search?q={q}"),
    ("netflix.com", "/search?q={q}"),
    ("primevideo.com", "/search?phrase={q}"),
];

/// Quem lê a lista pra mudar e gravar segura isto, senão uma mudança apaga a outra.
static MUDANDO: Mutex<()> = Mutex::new(());
fn mudar() -> MutexGuard<'static, ()> {
    MUDANDO.lock().unwrap_or_else(|x| x.into_inner())
}

fn sem_prefixo(home: &str) -> String {
    let h = home.to_lowercase();
    let h = h.trim_start_matches("https://").trim_start_matches("http://");
    h.strip_prefix("www.").unwrap_or(h).to_owned()
}
fn busca_conhecida(home: &str) -> Option<String> {
    let h = sem_prefixo(home);
    BUSCA_POR_DOMINIO.iter().find(|(d, _)| h == *d || h.ends_with(&format!(".{d}"))).map(|(_, c)| format!("{home}{c}"))
}

pub fn ler(b: &Banco) -> Vec<Value> {
    let mut v: Vec<Value> = b.config("anime_sites").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut mudou = false;
    // Só troca o endereço padrão: o que a pessoa colou ou o app descobriu fica.
    for s in v.iter_mut().filter(|s| s["busca"].as_str().is_none_or(|b| b.is_empty() || b.ends_with("/?s={q}"))) {
        if let Some(certo) = busca_conhecida(s["home"].as_str().unwrap_or("")) {
            if s["busca"] != certo.as_str() {
                s["busca"] = certo.into();
                mudou = true;
            }
        }
    }
    if mudou {
        let _ = gravar(b, &v);
    }
    v
}
pub fn um(b: &Banco, id: &str) -> Option<Value> {
    ler(b).into_iter().find(|s| s["id"] == id)
}
fn gravar(b: &Banco, v: &[Value]) -> Res<()> {
    b.gravar_config("anime_sites", &Value::from(v.to_vec()).to_string())
}
pub fn preferido(b: &Banco) -> Value {
    b.config("anime_site_pref").filter(|s| !s.is_empty()).map_or(Value::Null, Value::from)
}
pub fn qualidade(b: &Banco) -> Value {
    b.config("anime_qualidade").and_then(|s| serde_json::from_str(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}
pub fn resumo(b: &Banco) -> Value {
    json!({ "sites": ler(b), "preferido": preferido(b) })
}

/// O app novo já vem com os serviços oficiais. Só na primeira vez: o que a pessoa tirar não volta.
pub fn primeira_vez(b: &Banco) -> Res<()> {
    if b.config("semente").is_some() {
        return Ok(());
    }
    if b.config("anime_sites").is_none() {
        let v = ["crunchyroll.com", "netflix.com"].map(|d| {
            let home = format!("https://www.{d}");
            json!({ "id": d, "nome": d, "busca": busca_conhecida(&home), "home": home })
        });
        gravar(b, &v)?;
        b.gravar_config("anime_site_pref", "crunchyroll.com")?;
    }
    b.gravar_config("semente", "1")
}

pub fn adicionar(b: &Banco, link: &str, nome: &str) -> Res<Value> {
    let link = link.trim();
    let com_http = if link.to_lowercase().starts_with("http://") || link.to_lowercase().starts_with("https://") { link.to_owned() } else { format!("https://{link}") };
    let u = url::Url::parse(&com_http).map_err(|_| "link inválido")?;
    if !u.host_str().is_some_and(|h| h.contains('.')) {
        return Err("link inválido".into());
    }
    let home = u.origin().ascii_serialization();
    // Colou o link de uma busca feita no site: já mostra como ele pesquisa.
    let colada = busca::modelo_do_link(&com_http, None).filter(|m| busca::valido(m, &protecao::site_de(&home)));
    let _so_eu = mudar();
    let mut v = ler(b);
    if let Some(s) = v.iter_mut().find(|s| s["home"] == home.as_str()) {
        if let (Some(m), false) = (colada, navegador::eh_oficial(&home)) {
            s["busca"] = m.into();
            s.as_object_mut().unwrap().retain(|k, _| !["busca_ok", "busca_em", "demora", "humano", "busca_tentou"].contains(&k.as_str()));
            gravar(b, &v)?;
        }
    } else {
        let id = format!("s{}", agora_ms());
        let nome = if nome.trim().is_empty() { sem_prefixo(&home) } else { nome.trim().to_owned() };
        let busca = busca_conhecida(&home).or(colada).unwrap_or_else(|| format!("{home}/?s={{q}}"));
        v.push(json!({ "id": id, "nome": nome, "home": home, "busca": busca }));
        gravar(b, &v)?;
        if preferido(b).is_null() {
            b.gravar_config("anime_site_pref", &id)?;
        }
    }
    Ok(resumo(b))
}
/// Muda quando a conferência fica mais exigente, pra refazer o que foi guardado antes.
const CONFERENCIA: i64 = 2;
pub fn nunca_conferido(s: &Value) -> bool {
    !navegador::eh_oficial(s["home"].as_str().unwrap_or("")) && (s["busca_ok"].is_null() || s["busca_v"] != CONFERENCIA) && !tentou_agora(s)
}
/// O site não abriu na última tentativa: espera um pouco antes de insistir.
fn tentou_agora(s: &Value) -> bool {
    agora_ms() - s["busca_tentou"].as_i64().unwrap_or(0) < 3600 * 1000
}
pub fn nao_abriu(b: &Banco, id: &str) -> Res<()> {
    let _so_eu = mudar();
    let mut v = ler(b);
    let Some(s) = v.iter_mut().find(|s| s["id"] == id) else { return Ok(()) };
    s["busca_tentou"] = agora_ms().into();
    gravar(b, &v)
}
/// Vale a pena descobrir como este site pesquisa? Nunca conferido: já. Não deu certo: tenta de
/// novo no dia seguinte. Funcionava: confere uma vez por semana, se um anime não aparecer.
pub fn falta_descobrir(s: &Value) -> bool {
    if tentou_agora(s) {
        return false;
    }
    if nunca_conferido(s) {
        return true;
    }
    let dias = match s["busca_ok"].as_bool() {
        None => 0,
        Some(false) => 1,
        Some(true) => 7,
    };
    !navegador::eh_oficial(s["home"].as_str().unwrap_or("")) && agora_ms() - s["busca_em"].as_i64().unwrap_or(0) >= dias * 86_400_000
}
/// O que foi descoberto sobre a busca de um site.
#[derive(Default)]
pub struct Achado {
    pub modelo: Option<String>,
    /// A busca respondeu ao que foi pedido.
    pub certo: bool,
    pub idioma: String,
    pub demora: u64,
    /// O site pede pra provar que é uma pessoa.
    pub humano: bool,
}
/// `antes` = o endereço de quando começou: se a pessoa trocou no meio, vale o dela.
pub fn aprender(b: &Banco, id: &str, antes: &str, a: &Achado) -> Res<()> {
    let _so_eu = mudar();
    let mut v = ler(b);
    let Some(s) = v.iter_mut().find(|s| s["id"] == id && s["busca"] == antes) else { return Ok(()) }; // tirou ou trocou no meio
    if let Some(m) = &a.modelo {
        s["busca"] = m.as_str().into();
    }
    let velho = s["busca_v"] != CONFERENCIA;
    s["busca_ok"] = a.certo.into();
    s["busca_v"] = CONFERENCIA.into();
    s["busca_em"] = agora_ms().into();
    s["demora"] = a.demora.into();
    s["humano"] = a.humano.into();
    if !a.idioma.is_empty() {
        s["idioma"] = a.idioma.as_str().into();
    } else if a.humano || velho {
        // Não deu pra medir agora, e o que tinha veio da página de verificação ou do jeito antigo de medir.
        s.as_object_mut().unwrap().remove("idioma");
    }
    s.as_object_mut().unwrap().remove("busca_tentou");
    gravar(b, &v)
}
/// A pessoa diz se o site tem legenda em português (vale mais que o idioma que o app viu).
pub fn marcar_legenda(b: &Banco, id: &str, pt: Option<bool>) -> Res<Value> {
    let _so_eu = mudar();
    let mut v = ler(b);
    let s = v.iter_mut().find(|s| s["id"] == id).ok_or("site não existe")?;
    s["legenda_pt"] = pt.into();
    gravar(b, &v)?;
    Ok(resumo(b))
}
pub fn remover(b: &Banco, id: &str) -> Res<Value> {
    let _so_eu = mudar();
    let mut v = ler(b);
    v.retain(|s| s["id"] != id);
    gravar(b, &v)?;
    if preferido(b) == id {
        b.gravar_config("anime_site_pref", v.first().and_then(|s| s["id"].as_str()).unwrap_or(""))?;
    }
    Ok(resumo(b))
}
pub fn preferir(b: &Banco, id: &str) -> Res<Value> {
    if !id.is_empty() && !ler(b).iter().any(|s| s["id"] == id) {
        return Err("site não existe".into());
    }
    b.gravar_config("anime_site_pref", id)?;
    Ok(json!({ "ok": true, "preferido": preferido(b) }))
}

/// Guarda a altura real do vídeo: { host: { max, animes: { id: altura } } }
pub fn medir(b: &Banco, host: &str, anime: i64, altura: i64) -> Res<()> {
    let host_ok = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
    if !host_ok || anime <= 0 || !(100..=4320).contains(&altura) {
        return Err("medida inválida".into());
    }
    let _so_eu = mudar();
    let mut q = qualidade(b);
    let s = q.as_object_mut().unwrap().entry(host).or_insert_with(|| json!({ "max": 0, "animes": {} }));
    s["max"] = s["max"].as_i64().unwrap_or(0).max(altura).into();
    if !s["animes"].is_object() {
        s["animes"] = Map::new().into();
    }
    let antes = s["animes"][anime.to_string()].as_i64().unwrap_or(0);
    s["animes"][anime.to_string()] = antes.max(altura).into();
    b.gravar_config("anime_qualidade", &q.to_string())
}
/// O que o player mostrou: { host: { animeId: { pt, em } } }. Cada anime do mesmo site é um caso.
pub fn legendas(b: &Banco) -> Value {
    b.config("anime_legenda").and_then(|s| serde_json::from_str(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}
pub fn anotar_legenda(b: &Banco, host: &str, anime: i64, pt: Option<bool>) -> Res<()> {
    let _so_eu = mudar();
    // Só dos sites da pessoa: numa página qualquer isto não quer dizer nada.
    let site = protecao::site_de(&format!("https://{host}"));
    if anime <= 0 || !ler(b).iter().any(|s| protecao::site_de(s["home"].as_str().unwrap_or("")) == site) {
        return Ok(());
    }
    let mut l = legendas(b);
    let do_site = l.as_object_mut().unwrap().entry(host).or_insert_with(|| json!({}));
    let id = anime.to_string();
    // Já viu com português: um servidor sem a legenda não apaga isso (vale por um mês).
    if pt != Some(true) && do_site[&id]["pt"] == true && agora_ms() - do_site[&id]["em"].as_i64().unwrap_or(0) < 30 * 86400 * 1000 {
        return Ok(());
    }
    do_site[&id] = json!({ "pt": pt, "em": agora_ms() });
    b.gravar_config("anime_legenda", &l.to_string())
}
/// Site que já pesquisa, mas que ainda não deu pra saber o idioma.
pub fn sem_idioma(s: &Value) -> bool {
    s["busca_ok"] == true && s["idioma"].is_null() && agora_ms() - s["idioma_tentou"].as_i64().unwrap_or(0) > 6 * 3600 * 1000 && !navegador::eh_oficial(s["home"].as_str().unwrap_or(""))
}
pub fn guardar_idioma(b: &Banco, id: &str, idioma: &str) -> Res<()> {
    let _so_eu = mudar();
    let mut v = ler(b);
    let Some(s) = v.iter_mut().find(|s| s["id"] == id) else { return Ok(()) };
    if idioma.is_empty() {
        s["idioma_tentou"] = agora_ms().into(); // o site não respondeu: outra hora
    } else {
        s["idioma"] = idioma.into();
    }
    gravar(b, &v)
}
/// 1072 -> 1080, 712 -> 720…
pub fn arredondar(h: i64) -> i64 {
    [2160, 1440, 1080, 720, 480, 360, 240].into_iter().find(|p| h as f64 >= *p as f64 * 0.93).unwrap_or(h)
}

// ---- Resultado da busca num site ----

/// Roda dentro da página de busca: todo link que parece ser a página de um anime.
pub const LER_ANIMES: &str = r#"(function(){
  var host = location.host.replace(/^www\./,''), mapa = {};
  document.querySelectorAll('a[href]').forEach(function(a){
    var u; try { u = new URL(a.href); } catch(e) { return; }
    if (u.host.replace(/^www\./,'') !== host) return;
    var normal = /^\/(an?|animes?|filmes?|series?|tvshows|movies?|assistir)\/[^/]+/i.test(u.pathname);
    // Site que usa outra pasta. Só vale se nenhum resultado vier do jeito normal.
    var outro = !normal && !/epis[oó]d|\/ep(\/|-?\d)/i.test(u.pathname)
      && /^\/((watch|ver|info|titles?|titulo|shows?|serie|details?|obra|catalogo?)\/[^/]+|[^/]+-[^/]+\/?$)/i.test(u.pathname);
    if (!normal && !outro) return;
    var img = a.querySelector('img'), cab = a.querySelector('h1,h2,h3,h4,h5,h6');
    var todas = [img && img.alt, a.title, a.innerText, cab && cab.textContent].concat((a.innerText||'').split('\n'))
      .map(function(x){ return (x||'').replace(/\s+/g,' ').trim(); }).filter(function(x){ return x && x.length < 200; });
    var t = todas.slice().sort(function(x,y){ return y.length - x.length; })[0];
    if (!t) return;
    var chave = u.origin + u.pathname, m = mapa[chave] = mapa[chave] || { t: '', o: [], n: normal };
    if (t.length > m.t.length) m.t = t;
    todas.forEach(function(x){ if (m.o.length < 12 && m.o.indexOf(x) < 0) m.o.push(x); });
  });
  return { itens: Object.keys(mapa).slice(0, 500).map(function(k){ return { url: k, titulo: mapa[k].t, opcoes: mapa[k].o, outra: !mapa[k].n }; }),
           pronta: document.readyState === 'complete', texto: (document.body ? document.body.innerText : '').length };
})()"#;

macro_rules! re {
    ($nome:ident, $r:expr) => {
        static $nome: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap());
    };
}
re!(ASSISTIR, r"(?i)^\s*assistir\s+");
re!(ONLINE, r"(?i)\s+(todos os epis[oó]dios\s*)?online(\s+em\s+hd)?\s*$");
re!(ENFEITE, r"\b(dublad[oa]|legendad[oa]|classico|hd|full|remastered|remasterizado|(19|20)\d\d)\b");
re!(DUBLADO, r"\bdublad[oa]s?\b");
re!(LEGENDADO, r"\blegendad[oa]s?\b");
const VAZIAS: [&str; 20] = ["the", "of", "no", "na", "ni", "wo", "wa", "ga", "to", "de", "do", "da", "dos", "das", "and", "os", "as", "um", "uma", "em"];

/// Minúsculas, sem acento e sem pontuação.
fn norm(s: &str) -> String {
    let s: String = s.nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>().to_lowercase();
    s.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}
fn palavras(s: &str) -> Vec<String> {
    norm(s).split(' ').filter(|p| !p.is_empty() && !VAZIAS.contains(p)).map(str::to_owned).collect()
}
/// "Assistir Naruto Dublado Online em HD" -> "Naruto Dublado"
pub fn limpar_titulo(s: &str) -> String {
    ONLINE.replace(&ASSISTIR.replace(s, ""), "").trim().to_owned()
}
re!(RUIDO, r"^(\d+|\d+m(in)?|tv|hd|sub|dub|cc|ep|eps|r|pg|play|watch|action|adventure|comedy|drama|ecchi|fantasy|horror|mystery|psychological|romance|sci|fi|sports|supernatural|thriller)$");
/// "Overlord 2": o número sozinho logo depois do nome é a temporada. "Naruto 20 20 20 TV" é contagem.
fn numero_da_temporada(todo: &str, nome: &str) -> bool {
    let depois: Vec<&str> = todo.split_once(&format!(" {nome} ")).map(|x| x.1.split_whitespace().take(2).collect()).unwrap_or_default();
    let so_numero = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    depois.first().is_some_and(|p| p.len() == 1 && so_numero(p)) && !depois.get(1).is_some_and(|p| so_numero(p))
}
/// O cartão do site vem com nota, contagem e tipo grudados no nome ("8.1 20/20 Naruto TV 24m").
/// Se um pedaço do cartão é o nome e o resto é só isso, fica o pedaço.
fn sem_ruido(titulo: &str, opcoes: &Value) -> String {
    let todo = format!(" {} ", norm(titulo));
    let so_ruido = |s: &str| s.split_whitespace().all(|p| RUIDO.is_match(p));
    opcoes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|o| {
            let n = norm(o);
            !so_ruido(&n) && !numero_da_temporada(&todo, &n) && todo.contains(&format!(" {n} ")) && so_ruido(&todo.replace(&format!(" {n} "), " "))
        })
        .min_by_key(|o| o.len())
        .unwrap_or(titulo)
        .to_owned()
}
// Exige quase todas as palavras do nome, senão os "populares" da lateral entrariam.
fn combina(titulo: &str, nomes: &[String]) -> bool {
    let tem: HashSet<String> = palavras(titulo).into_iter().collect();
    nomes.iter().any(|n| {
        let p = palavras(n);
        let iguais = p.iter().filter(|x| tem.contains(*x)).count();
        !p.is_empty() && if p.len() <= 2 { iguais == p.len() } else { iguais as f64 / p.len() as f64 >= 0.7 }
    })
}
// Tira o que não muda a obra: áudio, "clássico", qualidade e ano.
fn essencia(s: &str) -> String {
    ENFEITE.replace_all(&norm(s), " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A lista vem de uma página qualquer: só vale link do próprio site, e nada gigante.
pub fn do_site(pagina: &Value, site: &str) -> Vec<Value> {
    let bom = |i: &&Value| i["titulo"].as_str().is_some_and(|t| t.len() <= 800) && i["url"].as_str().is_some_and(|u| u.len() <= 500 && (u.starts_with("https://") || u.starts_with("http://")) && protecao::site_de(u) == site);
    pagina["itens"].as_array().into_iter().flatten().take(500).filter(bom).cloned().collect()
}

pub fn filtrar(itens: &[Value], nomes: &[String]) -> Vec<Value> {
    let iguais: HashSet<String> = nomes.iter().map(|n| essencia(n)).collect();
    let mut v: Vec<(bool, bool, String, String, Option<&str>)> = itens
        .iter()
        .filter_map(|i| Some((i["outra"] == true, i["url"].as_str()?.to_owned(), limpar_titulo(&sem_ruido(i["titulo"].as_str()?, &i["opcoes"])))))
        .filter(|(_, _, t)| combina(t, nomes))
        .map(|(outra, u, t)| {
            let caminho = percent_encoding::percent_decode_str(u.splitn(4, '/').nth(3).unwrap_or("")).decode_utf8_lossy();
            let alvo = norm(&format!("{t} {caminho}"));
            let audio = if DUBLADO.is_match(&alvo) { Some("dublado") } else if LEGENDADO.is_match(&alvo) { Some("legendado") } else { None };
            (outra, iguais.contains(&essencia(&t)), u, t, audio)
        })
        .collect();
    if v.iter().any(|x| !x.0) {
        v.retain(|x| !x.0);
    }
    v.sort_by_key(|x| (Reverse(x.1), x.3.encode_utf16().count()));
    v.truncate(20);
    v.into_iter().map(|(_, exato, url, titulo, audio)| json!({ "url": url, "titulo": titulo, "exato": exato, "audio": audio })).collect()
}
