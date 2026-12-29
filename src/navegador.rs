//! Netflix, Crunchyroll e outros serviços oficiais abrem dentro do app, como qualquer site.
//! Quem preferir pode mandar um serviço abrir num navegador do PC.
use crate::db::{Banco, Res};
use serde_json::{json, Map, Value};
use std::{path::PathBuf, process::Command};

const NAVEGADORES: [(&str, &str, &str); 3] = [
    ("chrome", "Google Chrome", r"Google\Chrome\Application\chrome.exe"),
    ("edge", "Microsoft Edge", r"Microsoft\Edge\Application\msedge.exe"),
    ("brave", "Brave", r"BraveSoftware\Brave-Browser\Application\brave.exe"),
];
const SERVICOS: [(&str, &str); 3] = [("netflix", "Netflix"), ("crunchyroll", "Crunchyroll"), ("outros", "Outros")];

fn programa(id: &str) -> Option<PathBuf> {
    let (_, _, resto) = NAVEGADORES.iter().find(|n| n.0 == id)?;
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(|v| Some(PathBuf::from(std::env::var_os(v)?).join(resto)))
        .find(|p| p.is_file())
}

/// Como o serviço aparece em "onde abrir", nas Configurações.
fn grupo(id: &'static str) -> &'static str {
    if SERVICOS.iter().any(|s| s.0 == id) { id } else { "outros" }
}

/// Quem entra na conta pela aba Login quer assistir por aqui.
pub fn usar_no_app(b: &Banco, id: &'static str) -> Res<()> {
    let atual = escolhas(b);
    match atual.get(grupo(id)).and_then(Value::as_str) {
        None | Some("") => Ok(()),
        Some(_) => escolher(b, grupo(id), "").map(|_| ()),
    }
}

pub fn servico_de(u: &url::Url) -> Option<&'static str> {
    crate::logins::do_dominio(&crate::protecao::site_de(u.as_str())).map(|s| grupo(s.id))
}

pub fn eh_oficial(link: &str) -> bool {
    url::Url::parse(link).is_ok_and(|u| servico_de(&u).is_some())
}

fn escolhas(b: &Banco) -> Map<String, Value> {
    b.config("navegadores").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn resumo(b: &Banco) -> Value {
    let e = escolhas(b);
    json!({
        "navegadores": NAVEGADORES.iter().filter(|n| programa(n.0).is_some()).map(|n| json!({ "id": n.0, "nome": n.1 })).collect::<Vec<_>>(),
        "servicos": SERVICOS.map(|(id, nome)| json!({ "id": id, "nome": nome, "navegador": e.get(id).and_then(Value::as_str).unwrap_or("") })),
    })
}

/// Navegador vazio = dentro do app.
pub fn escolher(b: &Banco, servico: &str, navegador: &str) -> Res<Value> {
    if !SERVICOS.iter().any(|s| s.0 == servico) || !(navegador.is_empty() || NAVEGADORES.iter().any(|n| n.0 == navegador)) {
        return Err("escolha inválida".into());
    }
    let mut e = escolhas(b);
    e.insert(servico.into(), navegador.into());
    b.gravar_config("navegadores", &Value::from(e).to_string())?;
    Ok(resumo(b))
}

/// Abre no navegador que a pessoa escolheu pra este serviço. false = é pra abrir dentro do app.
pub fn abrir(b: &Banco, link: &str) -> bool {
    let Ok(u) = url::Url::parse(link) else { return false };
    let Some(s) = servico_de(&u) else { return false };
    let escolhido = escolhas(b).get(s).and_then(Value::as_str).and_then(programa);
    escolhido.is_some_and(|p| Command::new(p).arg(u.as_str()).spawn().is_ok())
}
