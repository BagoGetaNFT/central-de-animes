//! Cópias de segurança do banco em <dados>/backups.
use crate::db::{txt, Banco, Res};
use serde_json::{json, Value};
use std::{fs, path::Path, time::SystemTime};

const MANTER: usize = 20;
const PREFIXO: &str = "central-";

pub fn listar(b: &Banco) -> Vec<Value> {
    let mut v: Vec<(SystemTime, Value)> = fs::read_dir(b.pasta.join("backups"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let nome = e.file_name().into_string().ok()?;
            let m = e.metadata().ok()?;
            let quando = m.modified().ok()?;
            let data = chrono::DateTime::<chrono::Utc>::from(quando).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
            nome.ends_with(".db").then(|| (quando, json!({ "arquivo": nome, "tamanho": m.len(), "data": data })))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|x| x.1).collect()
}

pub fn criar(b: &Banco, rotulo: &str) -> Res<Value> {
    let dir = b.pasta.join("backups");
    fs::create_dir_all(&dir).map_err(txt)?;
    let limpo: String = rotulo.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let sufixo = if limpo.is_empty() { limpo } else { format!("-{limpo}") };
    let nome = format!("{PREFIXO}{}{sufixo}.db", chrono::Utc::now().format("%Y-%m-%dT%H-%M-%S"));
    let destino = dir.join(&nome);
    b.copiar_para(&destino)?;
    // Só limpa os deste app, e nunca os de segurança feitos antes de restaurar.
    let velhos = listar(b)
        .into_iter()
        .filter_map(|x| x["arquivo"].as_str().map(str::to_owned))
        .filter(|a| a.starts_with(PREFIXO) && !a.contains("prerestauro"))
        .skip(MANTER);
    for a in velhos {
        let _ = fs::remove_file(dir.join(a));
    }
    Ok(json!({ "arquivo": nome, "tamanho": fs::metadata(&destino).map_err(txt)?.len() }))
}

pub fn restaurar(b: &Banco, pedido: &str) -> Res<Value> {
    let nome = Path::new(pedido).file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
    let origem = b.pasta.join("backups").join(&nome);
    if !nome.ends_with(".db") || !origem.exists() {
        return Err("backup não encontrado".into());
    }
    criar(b, "prerestauro")?;
    b.trazer_de(&origem)?;
    Ok(json!({ "restaurado": nome }))
}

/// Backup automático se o último tiver mais de 24 horas.
pub fn automatico(b: &Banco) {
    let recente = listar(b).iter().any(|x| {
        x["arquivo"].as_str().is_some_and(|a| a.contains("auto"))
            && crate::db::agora_ms() - crate::db::ms_de(x["data"].as_str().unwrap_or("")) < 24 * 3600 * 1000
    });
    if !recente {
        let _ = criar(b, "auto");
    }
}
