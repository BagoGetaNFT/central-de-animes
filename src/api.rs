//! API local que as telas usam (só este PC acessa) e os arquivos das telas.
use crate::db::{agora, agora_ms, Res};
use crate::{anilist, backups, calendario, janelas, logins, navegador, sites, temporadas, traduzir, Estado, VERSAO};
use axum::{
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{header, HeaderMap, Method, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use include_dir::{include_dir, Dir};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, sync::Arc};

static TELAS: Dir = include_dir!("$CARGO_MANIFEST_DIR/telas");
pub type E = State<Arc<Estado>>;

/// Erro com o código HTTP que as telas esperam.
pub struct Falha(pub StatusCode, pub String);
impl IntoResponse for Falha {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "erro": self.1 }))).into_response()
    }
}
impl From<String> for Falha {
    fn from(e: String) -> Self {
        Falha(INTERNO, e)
    }
}
pub type R = Result<Json<Value>, Falha>;
pub const RUIM: StatusCode = StatusCode::BAD_REQUEST;
pub const INTERNO: StatusCode = StatusCode::INTERNAL_SERVER_ERROR;
pub const FORA: StatusCode = StatusCode::BAD_GATEWAY;
pub fn com(codigo: StatusCode) -> impl Fn(String) -> Falha {
    move |e| Falha(codigo, e)
}

pub fn rotas(e: Arc<Estado>) -> Router {
    Router::new()
        .route("/api/version", get(versao))
        .route("/api/anime/calendario", get(ver_calendario))
        .route("/api/anime/calendario/atualizar", post(renovar_calendario))
        .route("/api/anime/lancamentos", get(|s: E| ver_lista(s, "lancamentos")))
        .route("/api/anime/adaptacoes", get(|s: E| ver_lista(s, "adaptacoes")))
        .route("/api/anime/adaptacoes/atualizar", post(renovar_adaptacoes))
        .route("/api/anime/temporada", get(temporada))
        .route("/api/anime/temporadas/{id}", get(vizinhas).post(marcar_temporada))
        .route("/api/anime/buscar", get(buscar))
        .route("/api/anime/nomes", get(|State(e): E| async move { Json(calendario::nomes(&e)) }))
        .route("/api/anime/favoritos", get(favoritos))
        .route("/api/anime/tracking/{id}", post(tracking))
        .route("/api/anime/sinopse/{id}", post(sinopse))
        .route("/api/anime/sites", get(ver_sites).post(novo_site))
        .route("/api/anime/sites/preferido", post(site_preferido))
        .route("/api/anime/sites/{id}", delete(tirar_site))
        .route("/api/anime/sites/{id}/legenda", post(legenda_do_site))
        .route("/api/anime/qualidade", post(qualidade))
        .route("/api/navegadores", get(|State(e): E| async move { Json(navegador::resumo(&e.db)) }).post(escolher_navegador))
        .route("/api/backups", get(|State(e): E| async move { Json(Value::from(backups::listar(&e.db))) }).post(novo_backup))
        .route("/api/backups/restaurar", post(restaurar))
        .route("/api/logins", get(|State(e): E| async move { Json(logins::resumo(&e)) }))
        .route("/api/desktop/{acao}", post(desktop))
        .fallback(tela)
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(middleware::from_fn_with_state(e.clone(), so_o_app))
        .with_state(e)
}

// Um site aberto na janela de assistir não pode mexer nos dados: só vale pedido vindo
// da própria tela do app.
async fn so_o_app(State(e): E, cab: HeaderMap, req: Request, prox: Next) -> Response {
    let ler = |n: header::HeaderName| cab.get(n).map(|v| v.as_bytes());
    let host_ok = ler(header::HOST) == Some(e.base.trim_start_matches("http://").as_bytes());
    let origem_ok = ler(header::ORIGIN).is_none_or(|o| o == e.base.as_bytes());
    // Imagem ou link de outra página não manda Origin, mas o navegador diz de onde veio.
    let de_fora = ler("sec-fetch-site".parse().unwrap()).is_some_and(|s| s != b"same-origin" && s != b"none");
    if !host_ok || !origem_ok || de_fora {
        return Falha(StatusCode::FORBIDDEN, "acesso negado".into()).into_response();
    }
    prox.run(req).await
}

async fn tela(m: Method, u: Uri) -> Response {
    let caminho = u.path().trim_start_matches('/');
    if caminho.starts_with("api/") {
        return Falha(StatusCode::NOT_FOUND, "não existe".into()).into_response();
    }
    if m != Method::GET {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    match TELAS.get_file(caminho).filter(|_| caminho != "index.html") {
        Some(f) => {
            let tipo = match caminho.rsplit('.').next().unwrap_or("") {
                "js" => "text/javascript; charset=utf-8",
                "css" => "text/css; charset=utf-8",
                "svg" => "image/svg+xml",
                "png" => "image/png",
                "webmanifest" => "application/manifest+json",
                _ => "application/octet-stream",
            };
            ([(header::CONTENT_TYPE, tipo), (header::CACHE_CONTROL, "max-age=86400")], f.contents()).into_response()
        }
        // Página sempre sem cache, pra uma atualização aparecer na hora.
        None => (
            [(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-store, must-revalidate")],
            pagina(),
        )
            .into_response(),
    }
}

pub fn pagina() -> &'static str {
    TELAS.get_file("index.html").and_then(|f| f.contents_utf8()).unwrap_or("")
}

async fn versao() -> Json<Value> {
    Json(json!({ "version": VERSAO }))
}

// ---- Dados do anime + o que é do usuário ----

fn mapa(e: &Estado) -> Res<HashMap<i64, Map<String, Value>>> {
    let l = e.db.linhas("SELECT * FROM anime_tracking", &[])?;
    Ok(l.into_iter().filter_map(|t| Some((t["anilist_id"].as_i64()?, t))).collect())
}
fn juntar(a: &mut Value, t: Option<&Map<String, Value>>) {
    let num = |k: &str| t.and_then(|t| t[k].as_i64()).unwrap_or(0);
    let link = t.and_then(|t| t["site_url"].as_str()).filter(|s| !s.is_empty()).map_or(Value::Null, Value::from);
    let no_ar = a["eps_no_ar"].as_i64().unwrap_or(0);
    a["anilist_url"] = a.get("site_url").cloned().unwrap_or(Value::Null);
    a["ep_visto"] = num("ep_visto").into();
    a["seguindo"] = (num("seguindo") != 0).into();
    a["favorito"] = (num("favorito") != 0).into();
    a["site_url"] = link;
    a["tem_novo"] = (no_ar > num("ep_visto")).into();
}
fn juntar_todos(animes: &mut Value, tr: &HashMap<i64, Map<String, Value>>) {
    if !animes.is_array() {
        *animes = json!([]);
    }
    for a in animes.as_array_mut().unwrap() {
        let id = a["id"].as_i64().unwrap_or(0);
        juntar(a, tr.get(&id));
    }
}

async fn ver_calendario(State(e): E) -> R {
    let mut cal = calendario::obter(&e, "calendario").await.map_err(com(INTERNO))?;
    let tr = mapa(&e).map_err(com(INTERNO))?;
    for k in ["atual", "proxima"] {
        if cal[k].is_object() {
            juntar_todos(&mut cal[k]["animes"], &tr);
        }
    }
    Ok(Json(cal))
}
async fn ver_lista(State(e): E, chave: &'static str) -> R {
    let mut d = calendario::obter(&e, chave).await.map_err(com(FORA))?;
    juntar_todos(&mut d["animes"], &mapa(&e).map_err(com(INTERNO))?);
    Ok(Json(d))
}
async fn renovar_calendario(State(e): E) -> R {
    calendario::atualizar(&e, calendario::Qual::Calendario).await.map_err(com(FORA))?;
    Ok(Json(json!({ "ok": true, "rodando": false, "atualizado_em": calendario::atualizado_em(&e) })))
}
async fn renovar_adaptacoes(State(e): E) -> R {
    calendario::atualizar(&e, calendario::Qual::Adaptacoes).await.map_err(com(FORA))?;
    Ok(Json(json!({ "ok": true })))
}
async fn temporada(State(e): E, Query(q): Query<HashMap<String, String>>) -> R {
    let mut cal = calendario::obter(&e, "calendario").await.map_err(com(INTERNO))?;
    let qual = if q.get("qual").is_some_and(|x| x == "proxima") { "proxima" } else { "atual" };
    let mut b = cal[qual].take();
    if !b.is_object() {
        b = json!({});
    }
    juntar_todos(&mut b["animes"], &mapa(&e).map_err(com(INTERNO))?);
    let mut meta = Map::new();
    for k in ["nome", "emoji", "rotulo", "periodo", "inicio_texto"] {
        meta.insert(k.into(), b[k].clone());
    }
    Ok(Json(json!({ "qual": qual, "meta": meta, "atualizado_em": cal["atualizado_em"], "animes": b["animes"].take() })))
}
async fn vizinhas(State(e): E, Path(id): Path<i64>) -> R {
    if id <= 0 {
        return Err(Falha(RUIM, "id inválido".into()));
    }
    // Sem a AniList, as marcas da pessoa ainda valem.
    let mut r = temporadas::buscar(id).await.unwrap_or_else(|_| json!({ "formato": null, "prequela": null, "vizinhas": null }));
    r["marcas"] = temporadas::marcas(&e.db, id);
    Ok(Json(r))
}
async fn marcar_temporada(State(e): E, Path(id): Path<i64>, Json(b): Json<Value>) -> R {
    let marcas = temporadas::marcar(&e.db, id, &b).map_err(com(RUIM))?;
    Ok(Json(json!({ "ok": true, "marcas": marcas })))
}
async fn buscar(State(e): E, Query(q): Query<HashMap<String, String>>) -> R {
    let q: String = q.get("q").map(|s| s.trim().chars().take(120).collect()).unwrap_or_default();
    if q.chars().count() < 2 {
        return Err(Falha(RUIM, "Digite pelo menos 2 letras.".into()));
    }
    let mut animes = anilist::normalizar_todos(&anilist::buscar(&q).await.map_err(com(FORA))?);
    juntar_todos(&mut animes, &mapa(&e).map_err(com(INTERNO))?);
    Ok(Json(json!({ "q": q, "animes": animes })))
}

// Os favoritos ficam guardados e são renovados de hora em hora; se a AniList estiver
// fora do ar, mostra a última cópia.
async fn favoritos(State(e): E) -> R {
    let ler = || e.db.linhas("SELECT * FROM anime_tracking WHERE favorito = 1 ORDER BY titulo COLLATE NOCASE", &[]).map_err(com(INTERNO));
    let velhos: Vec<i64> = ler()?
        .iter()
        .filter(|t| t["meta_json"].is_null() || agora_ms() - t["meta_em"].as_i64().unwrap_or(0) > 3600 * 1000)
        .filter_map(|t| t["anilist_id"].as_i64())
        .collect();
    let mut desatualizado = false;
    if !velhos.is_empty() {
        match anilist::por_ids(&velhos).await {
            Ok(v) => {
                for m in v {
                    let (dados, id) = (anilist::normalizar(&m).to_string(), m["id"].as_i64());
                    e.db.executar("UPDATE anime_tracking SET meta_json = ?, meta_em = ? WHERE anilist_id = ?", &[&dados, &agora_ms(), &id]).map_err(com(INTERNO))?;
                }
            }
            Err(_) => desatualizado = true,
        }
    }
    let animes: Vec<Value> = ler()?
        .iter()
        .map(|t| {
            let salvo = t["meta_json"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).filter(Value::is_object);
            let mut a = salvo.unwrap_or_else(|| {
                let id = &t["anilist_id"];
                json!({ "id": id, "titulo": t["titulo"].as_str().map_or(format!("Anime #{id}"), str::to_owned) })
            });
            juntar(&mut a, Some(t));
            a
        })
        .collect();
    Ok(Json(json!({ "animes": animes, "desatualizado": desatualizado })))
}

/// Episódio visto, seguindo, favorito e link direto. O que não vier no pedido fica como está.
async fn tracking(State(e): E, Path(id): Path<i64>, corpo: Option<Json<Value>>) -> R {
    if id <= 0 {
        return Err(Falha(RUIM, "id inválido".into()));
    }
    let b = corpo.map(|c| c.0).unwrap_or(Value::Null);
    let t = e.db.linhas("SELECT * FROM anime_tracking WHERE anilist_id = ?", &[&id]).map_err(com(INTERNO))?.pop();
    let antes = |k: &str| t.as_ref().map_or(Value::Null, |t| t[k].clone());
    let sim = |v: &Value| !matches!(v, Value::Null | Value::Bool(false)) && v.as_i64() != Some(0);
    let marca = |k: &str| i64::from(if b[k].is_null() { sim(&antes(k)) } else { sim(&b[k]) });
    let ep = if b["ep_visto"].is_null() { antes("ep_visto").as_i64().unwrap_or(0) } else { b["ep_visto"].as_f64().unwrap_or(0.0).max(0.0) as i64 };
    let (seguindo, favorito) = (marca("seguindo"), marca("favorito"));
    let texto = |v: Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
    let link = texto(b.get("site_url").cloned().unwrap_or_else(|| antes("site_url")));
    if link.as_deref().is_some_and(|l| !l.starts_with("http://") && !l.starts_with("https://")) {
        return Err(Falha(RUIM, "O link precisa começar com http:// ou https://".into()));
    }
    let titulo = texto(b["titulo"].clone()).or(texto(antes("titulo")));
    e.db.executar(
        "INSERT INTO anime_tracking (anilist_id, titulo, ep_visto, seguindo, favorito, site_url, atualizado_em) VALUES (?,?,?,?,?,?,?)
         ON CONFLICT(anilist_id) DO UPDATE SET ep_visto=excluded.ep_visto, seguindo=excluded.seguindo, favorito=excluded.favorito,
         site_url=excluded.site_url, titulo=COALESCE(excluded.titulo, anime_tracking.titulo), atualizado_em=excluded.atualizado_em",
        &[&id, &titulo, &ep, &seguindo, &favorito, &link, &agora()],
    )
    .map_err(com(INTERNO))?;
    Ok(Json(json!({ "ok": true, "anilist_id": id, "ep_visto": ep, "seguindo": seguindo == 1, "favorito": favorito == 1, "site_url": link })))
}

/// Sinopse em PT-BR: traduz uma vez e guarda.
async fn sinopse(State(e): E, Path(id): Path<i64>, corpo: Option<Json<Value>>) -> R {
    let salva = e.db.linhas("SELECT pt FROM anime_sinopse WHERE anilist_id = ?", &[&id]).map_err(com(INTERNO))?;
    if let Some(pt) = salva.first().and_then(|l| l["pt"].as_str()).filter(|s| !s.is_empty()) {
        return Ok(Json(json!({ "pt": pt, "cache": true })));
    }
    let texto = corpo.and_then(|c| c.0["texto"].as_str().map(str::to_owned)).unwrap_or_default();
    let pt = if texto.trim().is_empty() { None } else { traduzir::para_pt(&texto).await };
    if pt.is_some() {
        e.db.executar(
            "INSERT INTO anime_sinopse (anilist_id, pt, atualizado_em) VALUES (?,?,?)
             ON CONFLICT(anilist_id) DO UPDATE SET pt=excluded.pt, atualizado_em=excluded.atualizado_em",
            &[&id, &pt, &agora()],
        )
        .map_err(com(INTERNO))?;
    }
    Ok(Json(json!({ "pt": pt })))
}

// ---- Sites ----

async fn ver_sites(State(e): E) -> Json<Value> {
    let mut r = sites::resumo(&e.db);
    r["qualidade"] = sites::qualidade(&e.db);
    r["legendas"] = sites::legendas(&e.db);
    for s in r["sites"].as_array_mut().into_iter().flatten() {
        s["descobrindo"] = janelas::descobrindo(s["id"].as_str().unwrap_or("")).into();
        s["conferir"] = sites::nunca_conferido(s).into();
    }
    Json(r)
}
async fn novo_site(State(e): E, Json(b): Json<Value>) -> R {
    let r = sites::adicionar(&e.db, b["url"].as_str().unwrap_or(""), b["nome"].as_str().unwrap_or("")).map_err(com(RUIM))?;
    tauri::async_runtime::spawn(async move { janelas::descobrir_novos(&e).await });
    Ok(Json(r))
}
async fn tirar_site(State(e): E, Path(id): Path<String>) -> R {
    sites::remover(&e.db, &id).map(Json).map_err(com(INTERNO))
}
async fn legenda_do_site(State(e): E, Path(id): Path<String>, Json(b): Json<Value>) -> R {
    sites::marcar_legenda(&e.db, &id, b["pt"].as_bool()).map(Json).map_err(com(RUIM))
}
async fn site_preferido(State(e): E, Json(b): Json<Value>) -> R {
    sites::preferir(&e.db, b["id"].as_str().unwrap_or("")).map(Json).map_err(com(RUIM))
}
async fn qualidade(State(e): E, Json(b): Json<Value>) -> R {
    let altura = b["altura"].as_f64().unwrap_or(0.0).round() as i64;
    sites::medir(&e.db, b["host"].as_str().unwrap_or(""), b["anime"].as_i64().unwrap_or(0), altura).map_err(com(RUIM))?;
    Ok(Json(json!({ "ok": true })))
}

async fn escolher_navegador(State(e): E, Json(b): Json<Value>) -> R {
    navegador::escolher(&e.db, b["servico"].as_str().unwrap_or(""), b["navegador"].as_str().unwrap_or("")).map(Json).map_err(com(RUIM))
}

// ---- Backup ----

async fn novo_backup(State(e): E, corpo: Option<Json<Value>>) -> R {
    let rotulo = corpo.and_then(|c| c.0["rotulo"].as_str().map(str::to_owned)).unwrap_or_default();
    backups::criar(&e.db, &rotulo).map(Json).map_err(com(INTERNO))
}
async fn restaurar(State(e): E, Json(b): Json<Value>) -> R {
    backups::restaurar(&e.db, b["arquivo"].as_str().unwrap_or("")).map(Json).map_err(com(RUIM))
}

// ---- O que só o app faz: abrir janelas e ler os sites ----

async fn desktop(State(e): E, Path(acao): Path<String>, cab: HeaderMap, Json(b): Json<Value>) -> R {
    // A senha muda a cada abertura e só a janela principal conhece.
    if cab.get("x-central").and_then(|v| v.to_str().ok()) != Some(e.senha.as_str()) {
        return Err(Falha(StatusCode::FORBIDDEN, "acesso negado".into()));
    }
    let web = |s: &str| (s.starts_with("http://") || s.starts_with("https://")).then(|| s.to_owned());
    let url = web(b["url"].as_str().unwrap_or(""));
    let urls: Vec<String> = b["urls"].as_array().into_iter().flatten().filter_map(|u| web(u.as_str()?)).take(5).collect();
    let titulo = b["titulo"].as_str().unwrap_or("").to_owned();
    let anime = b["animeId"].as_i64();
    Ok(Json(match (acao.as_str(), url) {
        ("abrir-leitor", Some(u)) if navegador::abrir(&e.db, &u) => true.into(),
        ("abrir-leitor", Some(u)) => {
            janelas::assistir(&e, vec![u], titulo, anime);
            true.into()
        }
        ("abrir-leitor-busca", _) if urls.first().is_some_and(|u| navegador::abrir(&e.db, u)) => true.into(),
        ("abrir-leitor-busca", _) if !urls.is_empty() => {
            janelas::assistir(&e, urls, titulo, anime);
            true.into()
        }
        ("entrar", _) => {
            let s = logins::SERVICOS.iter().find(|s| b["servico"] == s.id).ok_or(Falha(RUIM, "serviço desconhecido".into()))?;
            navegador::usar_no_app(&e.db, s.id).map_err(com(INTERNO))?;
            janelas::entrar(&e, s);
            true.into()
        }
        ("buscar-no-site", _) => {
            let nomes: Vec<String> = b["nomes"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(str::to_owned)).collect();
            let termos: Vec<String> = b["termos"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(str::to_owned)).take(5).collect();
            let id = b["site"].as_str().unwrap_or("").to_owned();
            // Numa tarefa à parte: se a tela desistir de esperar, a janela escondida fecha do mesmo jeito.
            tauri::async_runtime::spawn(async move { janelas::buscar_no_site(&e, urls, nomes, &id, termos).await }).await.map_err(|x| Falha(INTERNO, x.to_string()))?
        }
        ("ver-legenda", Some(u)) => {
            let anime = anime.filter(|a| *a > 0).ok_or(Falha(RUIM, "anime inválido".into()))?;
            tauri::async_runtime::spawn(async move { janelas::ver_legenda(&e, &u, anime).await }).await.map_err(|x| Falha(INTERNO, x.to_string()))?
        }
        _ => return Err(Falha(RUIM, "pedido inválido".into())),
    }))
}
