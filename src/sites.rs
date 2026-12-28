//! Sites do usuário pra assistir: cadastro, qualidade medida e leitura dos resultados de busca.
use crate::db::{agora_ms, Banco, Res};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{cmp::Reverse, collections::HashSet, sync::LazyLock};
use unicode_normalization::UnicodeNormalization;

// Sites que não usam a busca padrão do WordPress (?s=).
const BUSCA_POR_DOMINIO: [(&str, &str); 2] = [
    ("crunchyroll.com", "/pt-br/search?q={q}"),
    ("netflix.com", "/search?q={q}"),
];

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
    for s in &mut v {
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
fn gravar(b: &Banco, v: &[Value]) -> Res<()> {
    b.gravar_config("anime_sites", &Value::from(v.to_vec()).to_string())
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
pub fn preferido(b: &Banco) -> Value {
    b.config("anime_site_pref").filter(|s| !s.is_empty()).map_or(Value::Null, Value::from)
}
pub fn qualidade(b: &Banco) -> Value {
    b.config("anime_qualidade").and_then(|s| serde_json::from_str(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}
pub fn resumo(b: &Banco) -> Value {
    json!({ "sites": ler(b), "preferido": preferido(b) })
}

pub fn adicionar(b: &Banco, link: &str, nome: &str) -> Res<Value> {
    let link = link.trim();
    let com_http = if link.to_lowercase().starts_with("http://") || link.to_lowercase().starts_with("https://") { link.to_owned() } else { format!("https://{link}") };
    let u = url::Url::parse(&com_http).map_err(|_| "link inválido")?;
    if !u.host_str().is_some_and(|h| h.contains('.')) {
        return Err("link inválido".into());
    }
    let home = u.origin().ascii_serialization();
    let mut v = ler(b);
    if !v.iter().any(|s| s["home"] == home.as_str()) {
        let id = format!("s{}", agora_ms());
        let nome = if nome.trim().is_empty() { sem_prefixo(&home) } else { nome.trim().to_owned() };
        let busca = busca_conhecida(&home).unwrap_or_else(|| format!("{home}/?s={{q}}"));
        v.push(json!({ "id": id, "nome": nome, "home": home, "busca": busca }));
        gravar(b, &v)?;
        if preferido(b).is_null() {
            b.gravar_config("anime_site_pref", &id)?;
        }
    }
    Ok(resumo(b))
}
pub fn remover(b: &Banco, id: &str) -> Res<Value> {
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
    if (!/^\/(an?|animes?|filmes?|series?|tvshows|movies?|assistir)\/[^/]+/i.test(u.pathname)) return;
    var img = a.querySelector('img');
    var t = [img && img.alt, a.title, a.innerText].map(function(x){ return (x||'').replace(/\s+/g,' ').trim(); })
      .sort(function(x,y){ return y.length - x.length; })[0];
    var chave = u.origin + u.pathname, antes = mapa[chave];
    if (t && t.length < 200 && (!antes || t.length > antes.length)) mapa[chave] = t;
  });
  return { itens: Object.keys(mapa).map(function(k){ return { url: k, titulo: mapa[k] }; }),
           texto: (document.body ? document.body.innerText : '').length };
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

pub fn filtrar(itens: &[Value], nomes: &[String]) -> Vec<Value> {
    let iguais: HashSet<String> = nomes.iter().map(|n| essencia(n)).collect();
    let mut v: Vec<(bool, String, String, Option<&str>)> = itens
        .iter()
        .filter_map(|i| Some((i["url"].as_str()?.to_owned(), limpar_titulo(i["titulo"].as_str()?))))
        .filter(|(_, t)| combina(t, nomes))
        .map(|(u, t)| {
            let caminho = percent_encoding::percent_decode_str(u.splitn(4, '/').nth(3).unwrap_or("")).decode_utf8_lossy();
            let alvo = norm(&format!("{t} {caminho}"));
            let audio = if DUBLADO.is_match(&alvo) { Some("dublado") } else if LEGENDADO.is_match(&alvo) { Some("legendado") } else { None };
            (iguais.contains(&essencia(&t)), u, t, audio)
        })
        .collect();
    v.sort_by_key(|x| (Reverse(x.0), x.2.encode_utf16().count()));
    v.truncate(20);
    v.into_iter().map(|(exato, url, titulo, audio)| json!({ "url": url, "titulo": titulo, "exato": exato, "audio": audio })).collect()
}
