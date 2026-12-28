//! Banco SQLite.
use rusqlite::{params, types::ValueRef, Connection, OptionalExtension, ToSql, TransactionBehavior};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub type Res<T> = Result<T, String>;
pub fn txt<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Só cria o que falta: num banco já existente nada muda.
const SCHEMA: &str = include_str!("schema.sql");

pub struct Banco {
    pub pasta: PathBuf,
    pub arquivo: PathBuf,
    con: Mutex<Connection>,
}

fn abrir(arquivo: &Path) -> Res<Connection> {
    let c = Connection::open(arquivo).map_err(txt)?;
    c.busy_timeout(std::time::Duration::from_secs(5)).map_err(txt)?;
    c.execute_batch(SCHEMA).map_err(txt)?;
    let mut tem = Vec::new();
    {
        let mut st = c.prepare("PRAGMA table_info(anime_tracking)").map_err(txt)?;
        let nomes = st.query_map([], |r| r.get::<_, String>(1)).map_err(txt)?;
        tem.extend(nomes.flatten());
    }
    for (col, def) in [("site_url", "TEXT"), ("favorito", "INTEGER NOT NULL DEFAULT 0"), ("meta_json", "TEXT"), ("meta_em", "INTEGER")] {
        if !tem.iter().any(|t| t == col) {
            c.execute_batch(&format!("ALTER TABLE anime_tracking ADD COLUMN {col} {def}")).map_err(txt)?;
        }
    }
    Ok(c)
}

/// Número como o JavaScript escreve: 140.0 vira 140.
pub fn numero(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9e15 {
        (x as i64).into()
    } else {
        x.into()
    }
}

/// Linhas como objetos JSON, com os nomes das colunas.
pub fn linhas(c: &Connection, sql: &str, p: &[&dyn ToSql]) -> Res<Vec<Map<String, Value>>> {
    let mut st = c.prepare_cached(sql).map_err(txt)?;
    let nomes: Vec<String> = st.column_names().map(str::to_owned).collect();
    let linhas = st
        .query_map(p, |r| {
            let mut m = Map::new();
            for (i, n) in nomes.iter().enumerate() {
                let v = match r.get_ref(i)? {
                    ValueRef::Null | ValueRef::Blob(_) => Value::Null,
                    ValueRef::Integer(x) => x.into(),
                    ValueRef::Real(x) => numero(x),
                    ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned().into(),
                };
                m.insert(n.clone(), v);
            }
            Ok(m)
        })
        .map_err(txt)?;
    linhas.collect::<Result<_, _>>().map_err(txt)
}
pub fn linha(c: &Connection, sql: &str, p: &[&dyn ToSql]) -> Res<Option<Value>> {
    Ok(linhas(c, sql, p)?.into_iter().next().map(Value::Object))
}
impl Banco {
    pub fn novo(pasta: PathBuf) -> Res<Self> {
        std::fs::create_dir_all(pasta.join("backups")).map_err(txt)?;
        let arquivo = pasta.join("manga.db"); // nome antigo, pra não perder os dados de quem já usa
        let con = Mutex::new(abrir(&arquivo)?);
        Ok(Self { pasta, arquivo, con })
    }

    pub fn con(&self) -> MutexGuard<'_, Connection> {
        self.con.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn linhas(&self, sql: &str, p: &[&dyn ToSql]) -> Res<Vec<Map<String, Value>>> {
        linhas(&self.con(), sql, p)
    }
    pub fn linha(&self, sql: &str, p: &[&dyn ToSql]) -> Res<Option<Value>> {
        linha(&self.con(), sql, p)
    }

    /// Várias mudanças juntas: ou grava tudo, ou nada.
    pub fn tx<T, E: From<String>>(&self, f: impl FnOnce(&Connection) -> Result<T, E>) -> Result<T, E> {
        let mut c = self.con();
        let t = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(txt)?;
        let r = f(&t)?;
        t.commit().map_err(txt)?;
        Ok(r)
    }

    /// Copia o banco inteiro pra outro arquivo, mesmo com ele em uso.
    pub fn copiar_para(&self, destino: &Path) -> Res<()> {
        self.con().backup("main", destino, None::<fn(rusqlite::backup::Progress)>).map_err(txt)
    }
    /// Troca o conteúdo pelo de uma cópia, mesmo com outro programa usando o banco.
    pub fn trazer_de(&self, origem: &Path) -> Res<()> {
        let mut c = self.con();
        c.restore("main", origem, None::<fn(rusqlite::backup::Progress)>).map_err(txt)?;
        *c = abrir(&self.arquivo)?;
        Ok(())
    }

    pub fn executar(&self, sql: &str, p: &[&dyn ToSql]) -> Res<usize> {
        self.con().execute(sql, p).map_err(txt)
    }

    pub fn config(&self, chave: &str) -> Option<String> {
        self.con()
            .query_row("SELECT valor FROM config WHERE chave = ?", params![chave], |r| r.get::<_, Option<String>>(0))
            .optional()
            .ok()
            .flatten()
            .flatten()
    }

    pub fn gravar_config(&self, chave: &str, valor: &str) -> Res<()> {
        self.executar(
            "INSERT INTO config (chave, valor) VALUES (?, ?) ON CONFLICT(chave) DO UPDATE SET valor = excluded.valor",
            &[&chave, &valor],
        )
        .map(|_| ())
    }
}

/// Data e hora no mesmo formato do JavaScript: 2026-12-27T18:50:12.345Z
pub fn agora() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}
pub fn agora_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
pub fn ms_de(iso: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(iso).map(|d| d.timestamp_millis()).unwrap_or(0)
}
