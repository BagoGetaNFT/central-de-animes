//! Aba Login: os serviços que pedem conta e se a pessoa já entrou em cada um.
//! A senha nunca passa por aqui: ela é digitada na página do próprio serviço, e quem guarda o
//! login é o navegador da janela. Aqui fica só "entrou / não entrou".
use crate::{db::{agora_ms, Res}, protecao, Estado};
use serde_json::{json, Map, Value};
use std::sync::Mutex;

pub struct Servico {
    pub id: &'static str,
    pub nome: &'static str,
    /// Página de entrar.
    pub entrar: &'static str,
    /// Página inicial, pra quem já entrou.
    pub casa: &'static str,
    /// Domínios do serviço. A conta da Prime Video é a da Amazon: o login passa por lá e volta.
    dominios: &'static [&'static str],
    /// Nome do cookie que só existe com a conta aberta (domínio, começos aceitos).
    cookie: Option<(&'static str, &'static [&'static str])>,
}

pub const SERVICOS: [Servico; 5] = [
    Servico { id: "netflix", nome: "Netflix", entrar: "https://www.netflix.com/login", casa: "https://www.netflix.com/browse", dominios: &["netflix.com"], cookie: None },
    Servico {
        id: "prime",
        nome: "Prime Video",
        entrar: "https://www.primevideo.com/auth-redirect?signin=1&returnUrl=%2F",
        casa: "https://www.primevideo.com/",
        dominios: &["primevideo.com", "amazon.com", "amazon.com.br"],
        cookie: Some(("primevideo.com", &["at-"])),
    },
    Servico { id: "crunchyroll", nome: "Crunchyroll", entrar: "https://sso.crunchyroll.com/pt-br/login", casa: "https://www.crunchyroll.com/pt-br/", dominios: &["crunchyroll.com"], cookie: Some(("crunchyroll.com", &["etp_rt"])) },
    Servico { id: "disney", nome: "Disney+", entrar: "https://www.disneyplus.com/identity/login", casa: "https://www.disneyplus.com/home", dominios: &["disneyplus.com"], cookie: None },
    Servico { id: "hbo", nome: "HBO Max", entrar: "https://auth.hbomax.com/login", casa: "https://play.hbomax.com/", dominios: &["hbomax.com", "max.com"], cookie: None },
];

/// De qual serviço é este domínio ("primevideo.com")?
pub fn do_dominio(site: &str) -> Option<&'static Servico> {
    SERVICOS.iter().find(|s| s.dominios.contains(&site))
}

/// Serviços sem cookie próprio de conta: olha a página aberta. true/false só quando dá certeza.
pub const OLHAR: &str = r#"(function(){
  if (document.readyState !== 'complete' || !document.body || document.body.innerText.length < 40) return null;
  var h = location.hostname, p = location.pathname, tem = function(s){ return !!document.querySelector(s); };
  if (/(^|\.)netflix\.com$/.test(h)) {
    if (/\/login\b/i.test(p) || tem('a[href*="/login" i]')) return false;
    return /^\/([a-z]{2}(-[a-z]{2})?\/)?(browse|profiles|watch|title|search|latest|my-list)\b/i.test(p) ? true : null;
  }
  if (/(^|\.)disneyplus\.com$/.test(h)) {
    if (/\/identity\/|\/login\b/i.test(p) || tem('a[href*="/identity/login" i]')) return false;
    return /^\/([a-z]{2}(-[a-z]{2,3})?\/)?(home|select-profile|play|browse)\b/i.test(p) ? true : null;
  }
  if (/(^|\.)(hbomax|max)\.com$/.test(h)) {
    if (/^auth\./.test(h) || /\/login\b/i.test(p) || tem('a[href*="auth.hbomax.com/login" i]')) return false;
    return /^play\./.test(h) ? true : null;
  }
  return null;
})()"#;

/// O que os cookies da janela dizem: (serviço, entrou?). Só o nome interessa, nunca o conteúdo.
pub fn pelos_cookies(lista: &[(String, String)]) -> Vec<(&'static str, bool)> {
    SERVICOS
        .iter()
        .filter_map(|s| {
            let (dominio, comecos) = s.cookie?;
            let tem = |(d, n): &(String, String)| protecao::site_de(&format!("https://{}/", d.trim_start_matches('.'))) == dominio && comecos.iter().any(|c| n.starts_with(c));
            Some((s.id, lista.iter().any(tem)))
        })
        .collect()
}

// Fica junto dos logins, na pasta do app: não entra no banco nem no backup.
static TRAVA: Mutex<()> = Mutex::new(());
fn ler(e: &Estado) -> Map<String, Value> {
    std::fs::read_to_string(e.pasta.join("logins.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn marcar(e: &Estado, id: &str, entrou: bool) -> Res<()> {
    let _g = TRAVA.lock().unwrap();
    let mut m = ler(e);
    if m.get(id).and_then(|v| v["entrou"].as_bool()) == Some(entrou) {
        return Ok(());
    }
    m.insert(id.into(), json!({ "entrou": entrou, "em": agora_ms() }));
    std::fs::write(e.pasta.join("logins.json"), Value::from(m).to_string()).map_err(|x| x.to_string())
}

pub fn entrou(e: &Estado, id: &str) -> Option<bool> {
    ler(e).get(id).and_then(|v| v["entrou"].as_bool())
}

pub fn resumo(e: &Estado) -> Value {
    let m = ler(e);
    SERVICOS.iter().map(|s| json!({ "id": s.id, "nome": s.nome, "entrou": m.get(s.id).map(|v| v["entrou"].clone()) })).collect::<Vec<_>>().into()
}
