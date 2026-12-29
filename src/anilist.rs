//! AniList: busca os animes e deixa no formato que as telas usam.
use crate::db::Res;
use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{sync::LazyLock, time::Duration};

const API: &str = "https://graphql.anilist.co";
const CAMPOS: &str = "
  id
  title{ romaji english native }
  synonyms
  coverImage{ extraLarge large color }
  bannerImage
  episodes
  format
  status
  isAdult
  genres
  countryOfOrigin
  source
  season
  seasonYear
  averageScore
  popularity
  startDate{ year month day }
  studios(isMain:true){ nodes{ name } }
  siteUrl
  duration
  description(asHtml:false)
  nextAiringEpisode{ airingAt episode }
  streamingEpisodes{ title url site thumbnail }
  trailer{ id site }
  externalLinks{ site url type }
  tags{ name rank }
  relations{ edges{ relationType node{ type countryOfOrigin coverImage{ extraLarge } } } }";

pub static HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent("central-de-animes/1.0")
        .timeout(Duration::from_secs(30))
        .build()
        .expect("cliente http")
});

/// Faz o pedido, insistindo com calma se o site estiver ocupado (respeita o limite dele).
pub async fn tentar(pedido: impl Fn() -> reqwest::RequestBuilder) -> Res<reqwest::Response> {
    let mut erro = String::new();
    for i in 0..4u64 {
        match pedido().send().await {
            Err(e) => {
                erro = e.to_string();
                tokio::time::sleep(Duration::from_millis(800 * (i + 1))).await;
            }
            Ok(r) if r.status().as_u16() == 429 || r.status().is_server_error() => {
                let ra = r.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse::<u64>().ok()).filter(|x| *x > 0);
                erro = format!("código {}", r.status());
                tokio::time::sleep(Duration::from_secs(ra.unwrap_or((i + 1) * 2).min(10))).await;
            }
            Ok(r) => return Ok(r),
        }
    }
    eprintln!("sem resposta: {erro}");
    Err("O site não respondeu. Tente de novo em instantes.".into())
}

/// Resposta da AniList (o "data"); null quando ela não acha ou recusa.
pub async fn dados(query: &str, variaveis: Value) -> Res<Value> {
    let corpo = json!({ "query": query, "variables": variaveis });
    let r = tentar(|| HTTP.post(API).header("Accept", "application/json").json(&corpo)).await?;
    Ok(r.json::<Value>().await.map(|mut j| j["data"].take()).unwrap_or(Value::Null))
}

async fn consultar(query: &str, variaveis: Value) -> Res<Value> {
    match dados(query, variaveis).await {
        Ok(mut d) if d["Page"].is_object() => Ok(d["Page"].take()),
        _ => Err("A AniList não respondeu. Tente de novo em instantes.".into()),
    }
}

fn midias(p: &Value) -> Vec<Value> {
    p["media"].as_array().cloned().unwrap_or_default()
}

async fn paginado(filtro: &str, paginas: u32) -> Res<Vec<Value>> {
    let q = format!("query($p:Int,$n:Int){{ Page(page:$p, perPage:$n){{ pageInfo{{ hasNextPage }} media({filtro}){{ {CAMPOS} }} }} }}");
    let mut out = Vec::new();
    for p in 1..=paginas {
        let d = consultar(&q, json!({ "p": p, "n": 50 })).await?;
        out.extend(midias(&d));
        if d["pageInfo"]["hasNextPage"] != true {
            break;
        }
    }
    Ok(out)
}

/// Todos os animes de uma temporada (WINTER/SPRING/SUMMER/FALL).
pub async fn da_temporada(season: &str, ano: i32) -> Res<Vec<Value>> {
    paginado(&format!("season:{season}, seasonYear:{ano}, type:ANIME, sort:POPULARITY_DESC"), 6).await
}

/// Os mais populares, só com o que a sugestão da pesquisa precisa.
pub async fn populares() -> Res<Vec<Value>> {
    let q = "query($p:Int){ Page(page:$p, perPage:50){ media(type:ANIME, sort:POPULARITY_DESC){ id title{ romaji english native } synonyms coverImage{ large } format seasonYear isAdult popularity } } }";
    let mut out = Vec::new();
    for p in 1..=10 {
        out.extend(midias(&consultar(q, json!({ "p": p })).await?).iter().map(normalizar));
        tokio::time::sleep(Duration::from_secs(3)).await; // deixa folga no limite pra quem está usando o app
    }
    Ok(out)
}

pub async fn buscar(nome: &str) -> Res<Vec<Value>> {
    let q = format!("query($s:String,$n:Int){{ Page(perPage:$n){{ media(search:$s, type:ANIME, sort:SEARCH_MATCH){{ {CAMPOS} }} }} }}");
    Ok(midias(&consultar(&q, json!({ "s": nome, "n": 30 })).await?))
}

pub async fn por_ids(ids: &[i64]) -> Res<Vec<Value>> {
    let q = format!("query($ids:[Int]){{ Page(perPage:50){{ media(id_in:$ids, type:ANIME){{ {CAMPOS} }} }} }}");
    let mut out = Vec::new();
    for grupo in ids.chunks(50) {
        out.extend(midias(&consultar(&q, json!({ "ids": grupo })).await?));
    }
    Ok(out)
}

/// Animes que vêm de mangá/manhwa/manhua: os que vão estrear ou os que já saíram.
pub async fn de_manga(futuros: bool) -> Res<Vec<Value>> {
    let status = if futuros { "status:NOT_YET_RELEASED" } else { "status_in:[FINISHED,RELEASING]" };
    let base = format!("type:ANIME, {status}, source:MANGA, sort:POPULARITY_DESC");
    let mut out = paginado(&base, 6).await?;
    for pais in ["KR", "CN"] {
        out.extend(paginado(&format!("{base}, countryOfOrigin:{pais}"), 2).await?);
    }
    let mut vistos = std::collections::HashSet::new();
    out.retain(|m| vistos.insert(m["id"].as_i64()));
    Ok(out)
}

// ---- Formato das telas ----

const MESES: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
const DIAS: [&str; 7] = ["Domingo", "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado"];
const DIAS_LONGOS: [&str; 7] = ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"];

/// O valor, ou null se estiver vazio (0, "" e false também contam como vazio).
pub fn ou_nulo(v: &Value) -> Value {
    match v {
        Value::String(s) if s.is_empty() => Value::Null,
        Value::Number(n) if n.as_f64() == Some(0.0) => Value::Null,
        Value::Bool(false) => Value::Null,
        v => v.clone(),
    }
}
pub fn primeiro(opcoes: &[&Value]) -> Value {
    opcoes.iter().map(|v| ou_nulo(v)).find(|v| !v.is_null()).unwrap_or(Value::Null)
}
pub fn lista(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

pub fn data_iso(d: &Value) -> Value {
    let Some(ano) = d["year"].as_i64() else { return Value::Null };
    let mut s = ano.to_string();
    for k in ["month", "day"] {
        if let Some(x) = d[k].as_i64() {
            s += &format!("-{x:02}");
        }
    }
    s.into()
}
fn data_texto(d: &Value) -> String {
    match (d["year"].as_i64(), d["month"].as_i64(), d["day"].as_i64()) {
        (None, ..) => "Data a confirmar".into(),
        (Some(a), Some(m), Some(dia)) => format!("{dia:02}/{m:02}/{a}"),
        (Some(a), Some(m), None) => format!("{} de {a}", MESES[(m as usize - 1).min(11)]),
        (Some(a), ..) => a.to_string(),
    }
}

// Rótulo da origem pelo país da OBRA (um manhwa coreano vira anime feito no Japão).
fn tipo_obra(n: &Value) -> Value {
    match n["source"].as_str().unwrap_or("") {
        "MANGA" => {
            let mangas: Vec<&Value> = lista(&n["relations"]["edges"]).iter().filter(|e| e["node"]["type"] == "MANGA").collect();
            let fonte = ["SOURCE", "ADAPTATION", "PARENT"]
                .iter()
                .find_map(|r| mangas.iter().find(|e| e["relationType"] == *r))
                .or(mangas.first());
            let pais = primeiro(&[fonte.map_or(&Value::Null, |e| &e["node"]["countryOfOrigin"]), &n["countryOfOrigin"]]);
            match pais.as_str().unwrap_or("").to_uppercase().as_str() {
                "KR" => "Manhwa",
                "CN" => "Manhua",
                _ => "Mangá",
            }
            .into()
        }
        "LIGHT_NOVEL" | "NOVEL" | "WEB_NOVEL" => "Novel".into(),
        "ORIGINAL" => "Original".into(),
        "VISUAL_NOVEL" => "Visual Novel".into(),
        "VIDEO_GAME" | "GAME" => "Jogo".into(),
        _ => Value::Null,
    }
}

fn formato_pt(f: &str) -> &str {
    match f {
        "TV_SHORT" => "TV curta",
        "MOVIE" => "Filme",
        "SPECIAL" => "Especial",
        "MUSIC" => "Música",
        f => f,
    }
}
fn genero_pt(g: &str) -> &str {
    match g {
        "Action" => "Ação",
        "Adventure" => "Aventura",
        "Comedy" => "Comédia",
        "Fantasy" => "Fantasia",
        "Horror" => "Terror",
        "Music" => "Música",
        "Mystery" => "Mistério",
        "Psychological" => "Psicológico",
        "Sci-Fi" => "Ficção científica",
        "Slice of Life" => "Cotidiano",
        "Sports" => "Esportes",
        "Supernatural" => "Sobrenatural",
        "Thriller" => "Suspense",
        g => g,
    }
}
// Isekai e parecidos são "tags" na AniList, não gêneros: entram quando a tag é forte.
fn generos_pt(n: &Value) -> Vec<Value> {
    let forte = |nome: &str| lista(&n["tags"]).iter().any(|t| t["name"] == nome && t["rank"].as_i64().is_none_or(|r| r >= 60));
    [("Isekai", "Isekai"), ("Reincarnation", "Reencarnação"), ("Time Loop", "Time Loop")]
        .iter()
        .filter(|(en, _)| forte(en))
        .map(|(_, pt)| (*pt).into())
        .chain(lista(&n["genres"]).iter().filter_map(|g| g.as_str()).map(|g| genero_pt(g).into()))
        .collect()
}

static RE_BR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").unwrap());
static RE_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
static RE_LINHAS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{3,}").unwrap());
static RE_FIM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+\S*$").unwrap());
static RE_SEM_CAPA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)/default\.\w+(\?|$)").unwrap());
static RE_STREAM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)crunchyroll|netflix|funimation|hidive|disney|prime|bilibili").unwrap());

fn sinopse(bruta: &str) -> String {
    let s = RE_BR.replace_all(bruta, "\n");
    let s = RE_TAG.replace_all(&s, "");
    let s = RE_LINHAS.replace_all(&s, "\n\n");
    let s = s.trim();
    let u: Vec<u16> = s.encode_utf16().collect(); // mesma conta de tamanho do JavaScript
    if u.len() <= 900 {
        return s.to_owned();
    }
    let corte = String::from_utf16_lossy(&u[..900]);
    format!("{}…", RE_FIM.replace(&corte, ""))
}

pub fn trailer(n: &Value) -> Value {
    match (n["trailer"]["site"].as_str(), n["trailer"]["id"].as_str()) {
        (Some("youtube"), Some(id)) if !id.is_empty() => format!("https://www.youtube.com/watch?v={id}").into(),
        (Some("dailymotion"), Some(id)) if !id.is_empty() => format!("https://www.dailymotion.com/video/{id}").into(),
        _ => Value::Null,
    }
}
pub fn streaming(n: &Value) -> Vec<Value> {
    lista(&n["externalLinks"])
        .iter()
        .filter(|l| l["type"] == "STREAMING" || RE_STREAM.is_match(l["site"].as_str().unwrap_or("")))
        .map(|l| json!({ "site": l["site"], "url": l["url"] }))
        .collect()
}

/// Anime sem capa ainda: usa a do mangá de origem; se não tiver, a da temporada anterior.
fn capa_da_origem(n: &Value, tem: impl Fn(&Value) -> bool) -> Value {
    ["ADAPTATION", "SOURCE", "PREQUEL", "PARENT"]
        .iter()
        .flat_map(|r| lista(&n["relations"]["edges"]).iter().filter(move |e| e["relationType"] == *r))
        .map(|e| &e["node"]["coverImage"]["extraLarge"])
        .find(|c| tem(c))
        .cloned()
        .unwrap_or(Value::Null)
}

pub fn normalizar(n: &Value) -> Value {
    let t = &n["title"];
    let capa = primeiro(&[&n["coverImage"]["extraLarge"], &n["coverImage"]["large"]]);
    let tem = |c: &Value| c.as_str().is_some_and(|c| !c.is_empty() && !RE_SEM_CAPA.is_match(c));
    let capa = if tem(&capa) { capa } else { capa_da_origem(n, tem) };
    let (trailer, streaming) = (trailer(n), streaming(n));

    let (mut dia, mut proximo) = (None, Value::Null);
    let na = &n["nextAiringEpisode"];
    if let Some(ts) = na["airingAt"].as_i64().filter(|x| *x > 0) {
        if let Some(d) = Local.timestamp_opt(ts, 0).single() {
            let i = d.weekday().num_days_from_sunday() as usize;
            dia = Some(i);
            let quando = format!("{}, {:02}/{:02}, {:02}:{:02}", DIAS_LONGOS[i], d.day(), d.month(), d.hour(), d.minute());
            proximo = json!({ "num": na["episode"], "ts": ts, "data_texto": quando });
        }
    } else if let Some(ano) = n["startDate"]["year"].as_i64() {
        let parte = |k: &str| n["startDate"][k].as_u64().filter(|x| *x > 0).unwrap_or(1) as u32;
        dia = NaiveDate::from_ymd_opt(ano as i32, parte("month"), parte("day")).map(|d| d.weekday().num_days_from_sunday() as usize);
    }
    let no_ar = match na["episode"].as_i64() {
        Some(e) if e > 0 => (e - 1).max(0),
        _ if n["status"] == "FINISHED" => n["episodes"].as_i64().unwrap_or(0),
        _ => 0,
    };
    let eps: Vec<Value> = lista(&n["streamingEpisodes"])
        .iter()
        .map(|e| json!({ "titulo": ou_nulo(&e["title"]), "url": ou_nulo(&e["url"]), "site": ou_nulo(&e["site"]), "thumb": ou_nulo(&e["thumbnail"]) }))
        .collect();
    let estudio = lista(&n["studios"]["nodes"]).iter().filter_map(|s| s["name"].as_str()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    let titulo = primeiro(&[&t["english"], &t["romaji"], &t["native"]]);

    let mut o = Map::new();
    let mut por = |k: &str, v: Value| {
        o.insert(k.to_owned(), v);
    };
    por("id", n["id"].clone());
    por("titulo", if titulo.is_null() { "(sem título)".into() } else { titulo });
    por("ingles", ou_nulo(&t["english"]));
    por("romaji", ou_nulo(&t["romaji"]));
    por("nativo", ou_nulo(&t["native"]));
    por("sinonimos", lista(&n["synonyms"]).iter().filter(|s| s.as_str().is_some_and(|s| !s.is_empty())).cloned().collect());
    por("capa_url", capa);
    por("banner", ou_nulo(&n["bannerImage"]));
    por("cor", ou_nulo(&n["coverImage"]["color"]));
    por("episodios", ou_nulo(&n["episodes"]));
    por("formato", ou_nulo(&n["format"]));
    por("formato_pt", n["format"].as_str().map_or(Value::Null, |f| formato_pt(f).into()));
    por("status_raw", ou_nulo(&n["status"]));
    por("generos", lista(&n["genres"]).into());
    por("pais", ou_nulo(&n["countryOfOrigin"]));
    por("source", ou_nulo(&n["source"]));
    por("tipo_obra", tipo_obra(n));
    por("generos_pt", generos_pt(n).into());
    por("season", ou_nulo(&n["season"]));
    por("seasonYear", ou_nulo(&n["seasonYear"]));
    por("score", ou_nulo(&n["averageScore"]));
    por("popularidade", n["popularity"].as_i64().unwrap_or(0).into());
    por("data_iso", data_iso(&n["startDate"]));
    por("data_texto", data_texto(&n["startDate"]).into());
    por("estudio", ou_nulo(&estudio.into()));
    por("site_url", ou_nulo(&n["siteUrl"]));
    por("trailer_url", trailer);
    por("streaming", streaming.into());
    por("duracao", ou_nulo(&n["duration"]));
    por("sinopse", sinopse(n["description"].as_str().unwrap_or("")).into());
    por("adulto", (n["isAdult"] == true || lista(&n["genres"]).iter().any(|g| g == "Hentai")).into());
    por("dia_semana", dia.map_or(Value::Null, |d| d.into()));
    por("dia_semana_pt", dia.map_or(Value::Null, |d| DIAS[d].into()));
    por("eps_no_ar", no_ar.into());
    por("proximo_ep", proximo);
    por("streaming_eps", eps.into());
    o.into()
}

pub fn normalizar_todos(v: &[Value]) -> Value {
    v.iter().map(normalizar).collect()
}
