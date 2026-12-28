//! Sinopse em PT-BR pelo MyMemory (grátis, sem chave). Só recebe texto público.
use crate::anilist::HTTP;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

const MAX: usize = 480; // limite por pedido, contando como o JavaScript

fn tam(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Corta em pedaços por frase, cada um dentro do limite.
pub fn pedacos(texto: &str) -> Vec<String> {
    let texto = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut frases: Vec<String> = vec![String::new()];
    for p in texto.split(' ') {
        let f = frases.last_mut().unwrap();
        if !f.is_empty() {
            f.push(' ');
        }
        f.push_str(p);
        if p.ends_with(['.', '!', '?']) {
            frases.push(String::new());
        }
    }
    let mut out = Vec::new();
    let mut buf = String::new();
    for f in frases.into_iter().filter(|f| !f.is_empty()) {
        if tam(&buf) + 1 + tam(&f) <= MAX || (buf.is_empty() && tam(&f) <= MAX) {
            if !buf.is_empty() {
                buf.push(' ');
            }
            buf.push_str(&f);
            continue;
        }
        if !buf.is_empty() {
            out.push(std::mem::take(&mut buf));
        }
        if tam(&f) <= MAX {
            buf = f;
        } else {
            let letras: Vec<char> = f.chars().collect();
            out.extend(letras.chunks(MAX / 2).map(|c| c.iter().collect()));
        }
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

pub async fn para_pt(texto: &str) -> Option<String> {
    static AVISO: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)MYMEMORY WARNING|QUERY LENGTH LIMIT|INVALID").unwrap());
    let mut out = Vec::new();
    for p in pedacos(texto) {
        let u = url::Url::parse_with_params("https://api.mymemory.translated.net/get", [("q", p.as_str()), ("langpair", "en|pt-BR")]).ok()?;
        let r = HTTP.get(u.as_str()).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        let j: Value = r.json().await.ok()?;
        let t = j["responseData"]["translatedText"].as_str().filter(|t| !t.is_empty() && !AVISO.is_match(t))?.to_owned();
        out.push(t);
    }
    let r = out.join(" ").trim().to_owned();
    (!r.is_empty()).then_some(r)
}
