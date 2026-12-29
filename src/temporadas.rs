//! Temporada anterior e seguinte de um anime: a tela precisa saber quais links elas também usam
//! (o da AniList costuma ser da série inteira) e a marca "aqui tem / não tem esta temporada".
use crate::db::{Banco, Res};
use crate::anilist;
use serde_json::{json, Map, Value};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

const CHAVE: &str = "anime_temporada";
const VALIDADE: Duration = Duration::from_secs(24 * 3600);
const MAXIMO: usize = 500;
const CONSULTA: &str = "query($id:Int){ Media(id:$id, type:ANIME){ format relations{ edges{ relationType
  node{ id type format title{ romaji english native } externalLinks{ site url type } } } } } }";

static GUARDADAS: LazyLock<Mutex<HashMap<i64, (Instant, Value)>>> = LazyLock::new(Default::default);
// Duas marcas ao mesmo tempo não podem apagar uma à outra.
static TRAVA: Mutex<()> = Mutex::new(());

/// JSON da AniList (o "Media") -> resposta das telas, ainda sem as marcas.
pub fn montar(media: &Value) -> Value {
    let vizinhas: Vec<Value> = anilist::lista(&media["relations"]["edges"])
        .iter()
        .filter_map(|e| {
            let (tipo, n) = (e["relationType"].as_str()?, &e["node"]);
            let serve = matches!(tipo, "PREQUEL" | "SEQUEL") && n["type"] == "ANIME" && matches!(n["format"].as_str(), Some("TV" | "TV_SHORT" | "ONA"));
            let t = &n["title"];
            serve.then(|| json!({ "id": n["id"], "titulo": anilist::primeiro(&[&t["english"], &t["romaji"], &t["native"]]), "tipo": tipo, "streaming": anilist::streaming(n) }))
        })
        .collect();
    let prequela = vizinhas.iter().any(|v| v["tipo"] == "PREQUEL");
    json!({ "formato": media["format"], "prequela": prequela, "vizinhas": vizinhas })
}

/// O mesmo que montar, vindo da AniList. Só resposta boa fica guardada.
pub async fn buscar(id: i64) -> Res<Value> {
    if let Some((quando, v)) = GUARDADAS.lock().unwrap().get(&id) {
        if quando.elapsed() < VALIDADE {
            return Ok(v.clone());
        }
    }
    let d = anilist::dados(CONSULTA, json!({ "id": id })).await?;
    if !d["Media"].is_object() {
        return Err("A AniList não respondeu. Tente de novo em instantes.".into());
    }
    let v = montar(&d["Media"]);
    let mut guardadas = GUARDADAS.lock().unwrap();
    if guardadas.len() >= MAXIMO {
        guardadas.clear();
    }
    guardadas.insert(id, (Instant::now(), v.clone()));
    Ok(v)
}

/// Tudo o que foi marcado: { host: { id: tem } }
fn ler(b: &Banco) -> Map<String, Value> {
    b.config(CHAVE).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn do_anime(tudo: &Map<String, Value>, id: i64) -> Value {
    let id = id.to_string();
    Value::Object(tudo.iter().filter_map(|(host, a)| Some((host.clone(), a.get(&id)?.clone()))).collect())
}
/// As marcas deste anime: { host: tem }
pub fn marcas(b: &Banco, id: i64) -> Value {
    do_anime(&ler(b), id)
}

/// Guarda { host, tem } (null apaga) e devolve as marcas deste anime.
pub fn marcar(b: &Banco, id: i64, pedido: &Value) -> Res<Value> {
    let host = pedido["host"].as_str().unwrap_or("");
    // Mesma regra do sites::medir, mais o limite de tamanho e sem "www.".
    let host_ok = !host.is_empty()
        && host.len() <= 100
        && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
        && !host.to_ascii_lowercase().starts_with("www.");
    let tem = pedido.get("tem").filter(|t| t.is_boolean() || t.is_null());
    let (true, true, Some(tem)) = (host_ok, id > 0, tem) else {
        return Err("marca inválida".into());
    };
    let _vez = TRAVA.lock().unwrap();
    let mut tudo = ler(b);
    let mut animes = tudo.get(host).and_then(Value::as_object).cloned().unwrap_or_default();
    if tem.is_null() {
        animes.remove(&id.to_string());
    } else {
        animes.insert(id.to_string(), tem.clone());
    }
    if animes.is_empty() {
        tudo.remove(host);
    } else {
        tudo.insert(host.to_owned(), animes.into());
    }
    let resposta = do_anime(&tudo, id);
    b.gravar_config(CHAVE, &Value::Object(tudo).to_string())?;
    Ok(resposta)
}
