//! Temporada atual, próxima, lançamentos e adaptações. Guarda em cache e renova de hora
//! em hora; a temporada sai da data de hoje, então na virada a lista troca sozinha.
use crate::db::{agora, agora_ms, ms_de, Res};
use crate::{anilist, Estado};
use chrono::{Datelike, Utc};
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};

const VALIDADE_MS: i64 = 3600 * 1000;
const FORMATO: &str = ":v2"; // muda quando o formato salvo mudar
const MESES: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
const TEMPORADAS: [(&str, &str, &str); 4] = [("WINTER", "Inverno", "❄️"), ("SPRING", "Primavera", "🌸"), ("SUMMER", "Verão", "☀️"), ("FALL", "Outono", "🍂")];

/// (posição em TEMPORADAS, ano)
pub type Temporada = (usize, i32);
pub fn temporada_de(mes: u32, ano: i32) -> Temporada {
    ((mes as usize - 1) / 3, ano)
}
pub fn proxima((i, ano): Temporada) -> Temporada {
    if i == 3 { (0, ano + 1) } else { (i + 1, ano) }
}
fn hoje() -> Temporada {
    let d = Utc::now();
    temporada_de(d.month(), d.year())
}
fn maiuscula(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
}
pub fn meta((i, ano): Temporada) -> Value {
    let (season, nome, emoji) = TEMPORADAS[i];
    let (ini, fim) = (i * 3, i * 3 + 2);
    json!({
        "season": season, "year": ano, "nome": nome, "emoji": emoji,
        "rotulo": format!("{emoji} {nome} de {ano}"),
        "periodo": format!("{} a {} de {ano}", maiuscula(MESES[ini]), maiuscula(MESES[fim])),
        "inicio_iso": format!("{ano}-{:02}-01", ini + 1),
        "inicio_texto": format!("1º de {} de {ano}", MESES[ini]),
    })
}

fn gravar(e: &Estado, chave: &str, dados: &Value) -> Res<()> {
    e.db.executar(
        "INSERT INTO anime_cache (chave, dados, atualizado_em) VALUES (?,?,?)
         ON CONFLICT(chave) DO UPDATE SET dados = excluded.dados, atualizado_em = excluded.atualizado_em",
        &[&format!("{chave}{FORMATO}"), &dados.to_string(), &agora()],
    )
    .map(|_| ())
}
fn ler(e: &Estado, chave: &str) -> Option<(Value, String)> {
    let l = e.db.linhas("SELECT dados, atualizado_em FROM anime_cache WHERE chave = ?", &[&format!("{chave}{FORMATO}")]).ok()?;
    let l = l.first()?;
    Some((serde_json::from_str(l["dados"].as_str()?).ok()?, l["atualizado_em"].as_str()?.to_owned()))
}
pub fn atualizado_em(e: &Estado) -> Option<String> {
    ler(e, "calendario").map(|c| c.1)
}

/// Quais dados buscar: a temporada e os lançamentos vêm juntos; as adaptações, à parte.
#[derive(Clone, Copy, PartialEq)]
pub enum Qual {
    Calendario,
    Adaptacoes,
}

pub async fn atualizar(e: &Estado, qual: Qual) -> Res<()> {
    let (trava, chave) = match qual {
        Qual::Calendario => (&e.trava_calendario, "calendario"),
        Qual::Adaptacoes => (&e.trava_adaptacoes, "adaptacoes"),
    };
    let pedido = agora_ms();
    let _vez = trava.lock().await;
    // Outra chamada acabou de atualizar enquanto esta esperava.
    if ler(e, chave).is_some_and(|c| ms_de(&c.1) >= pedido) {
        return Ok(());
    }
    if qual == Qual::Adaptacoes {
        let l = anilist::de_manga(false).await?;
        return gravar(e, chave, &json!({ "animes": anilist::normalizar_todos(&l) }));
    }
    let atual = hoje();
    let prox = proxima(atual);
    // Um de cada vez, pra não estourar o limite da AniList.
    let a = anilist::da_temporada(TEMPORADAS[atual.0].0, atual.1).await?;
    let p = anilist::da_temporada(TEMPORADAS[prox.0].0, prox.1).await?;
    let l = anilist::de_manga(true).await?;
    let bloco = |t: Temporada, animes: &[Value]| {
        let mut m = meta(t);
        m["animes"] = anilist::normalizar_todos(animes);
        m
    };
    gravar(e, "calendario", &json!({ "atual": bloco(atual, &a), "proxima": bloco(prox, &p) }))?;
    gravar(e, "lancamentos", &json!({ "proxima_meta": meta(prox), "animes": anilist::normalizar_todos(&l) }))
}

/// Dados do cache (busca na hora só se nunca buscou; se está velho, renova por trás).
pub async fn obter(e: &Arc<Estado>, chave: &str) -> Res<Value> {
    let qual = if chave == "adaptacoes" { Qual::Adaptacoes } else { Qual::Calendario };
    let mut c = ler(e, chave);
    match &c {
        None => {
            atualizar(e, qual).await?;
            c = ler(e, chave);
        }
        Some((_, quando)) if agora_ms() - ms_de(quando) >= VALIDADE_MS => {
            let e = e.clone();
            tauri::async_runtime::spawn(async move {
                let _ = atualizar(&e, qual).await;
            });
        }
        _ => {}
    }
    let (mut dados, quando) = c.ok_or("sem dados")?;
    dados["atualizado_em"] = quando.into();
    Ok(dados)
}

const POPULARES_MS: i64 = 7 * 24 * VALIDADE_MS;

/// Nomes que o app já conhece, do mais popular pro menos, pra sugerir enquanto a pessoa digita.
pub fn nomes(e: &Estado) -> Value {
    let guardados: Vec<Value> = ["populares", "adaptacoes", "calendario", "lancamentos"].iter().filter_map(|c| ler(e, c)).map(|c| c.0).collect();
    let listas = guardados.iter().flat_map(|d| [&d["animes"], &d["atual"]["animes"], &d["proxima"]["animes"]]);
    let mut vistos = std::collections::HashSet::new();
    let mut l: Vec<&Value> = listas.filter_map(Value::as_array).flatten().filter(|a| vistos.insert(a["id"].as_i64())).collect();
    l.sort_by_key(|a| std::cmp::Reverse(a["popularidade"].as_i64()));
    l.iter()
        .map(|a| {
            let outros = a["sinonimos"].as_array().into_iter().flatten();
            let nomes: Vec<&Value> = [&a["ingles"], &a["romaji"], &a["nativo"]].into_iter().chain(outros).filter(|n| n.is_string()).collect();
            json!({ "id": a["id"], "titulo": a["titulo"], "nomes": nomes, "capa_url": a["capa_url"], "seasonYear": a["seasonYear"], "formato_pt": a["formato_pt"], "adulto": a["adulto"] })
        })
        .collect()
}

pub fn agendar(e: Arc<Estado>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(6)).await; // deixa o app abrir primeiro
        loop {
            if atualizado_em(&e).is_none_or(|q| agora_ms() - ms_de(&q) >= VALIDADE_MS) {
                if let Err(x) = atualizar(&e, Qual::Calendario).await {
                    eprintln!("calendário: {x}");
                }
            }
            if ler(&e, "populares").is_none_or(|c| agora_ms() - ms_de(&c.1) >= POPULARES_MS) {
                let r = anilist::populares().await.and_then(|l| gravar(&e, "populares", &json!({ "animes": l })));
                if let Err(x) = r {
                    eprintln!("populares: {x}");
                }
            }
            tokio::time::sleep(Duration::from_secs(300)).await;
        }
    });
}
