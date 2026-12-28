//! Confere a leitura da AniList e da busca nos sites, e as regras de segurança.
use crate::{anilist, api, calendario, db, protecao, sites, traduzir};
use serde_json::{json, Value};

fn amostra() -> Value {
    serde_json::from_str(include_str!("../testes/amostra.json")).unwrap()
}

#[test]
fn anime_da_anilist() {
    let a = amostra();
    let brutos = a["brutos"].as_array().unwrap();
    assert!(brutos.len() > 30);
    for (n, esperado) in brutos.iter().zip(a["esperado"].as_array().unwrap()) {
        let r = anilist::normalizar(n);
        for (k, v) in esperado.as_object().unwrap() {
            assert_eq!(&r[k], v, "campo {k} do anime {}", n["id"]);
        }
    }
}

#[test]
fn busca_nos_sites() {
    let a = amostra();
    for b in a["buscas"].as_array().unwrap() {
        let nomes: Vec<String> = b["nomes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().into()).collect();
        assert_eq!(Value::from(sites::filtrar(a["itens"].as_array().unwrap(), &nomes)), b["esperado"], "{nomes:?}");
    }
}

#[test]
fn nome_curto_nao_confunde() {
    let um = |t: &str, n: &str| sites::filtrar(&[json!({ "url": "https://x.com/anime/y", "titulo": t })], &[n.to_owned()]).len();
    assert_eq!(um("A Wild Last Boss Appeared", "A Wild Last Boss Appeared!"), 1);
    assert_eq!(um("Solo Camping", "Solo Leveling"), 0);
}

#[test]
fn trava_so_anda_no_proprio_site() {
    let site = protecao::site_de("https://www.meusite.to/anime/naruto");
    assert_eq!(site, "meusite.to");
    assert!(protecao::pode_ir("https://cdn.meusite.to/ep/2", &site));
    assert!(protecao::pode_ir("https://accounts.google.com/o/oauth2/auth", &site));
    for ruim in ["https://propaganda.com/", "https://meusite.to.golpe.net/", "https://discord.com/invite/abc", "intent://abrir#x", "javascript:alert(1)"] {
        assert!(!protecao::pode_ir(ruim, &site), "{ruim}");
    }
    assert!(protecao::mudou_de_endereco("https://meusite.net/", &site));
    assert!(!protecao::mudou_de_endereco("https://aposta-gratis.com/", &site));
}

#[test]
fn anuncio_cai_mesmo_sem_listas() {
    let p = protecao::Protecao::nova("nao-existe.bin".into());
    assert!(p.eh_anuncio("https://a.popads.net/x.js", "script", "https://meusite.to/"));
    assert!(!p.eh_anuncio("https://naopopads.net/x.js", "script", "https://meusite.to/"));
    assert!(!p.eh_anuncio("https://gc.kis.v2.scr.kaspersky-labs.com/x", "script", "https://meusite.to/"));
}

#[test]
fn temporadas() {
    assert_eq!(calendario::temporada_de(12, 2026), (3, 2026));
    assert_eq!(calendario::proxima((3, 2026)), (0, 2027));
    let m = calendario::meta((0, 2027));
    assert_eq!(m["rotulo"], "❄️ Inverno de 2027");
    assert_eq!(m["periodo"], "Janeiro a Março de 2027");
    assert_eq!(m["inicio_texto"], "1º de janeiro de 2027");
}

#[test]
fn traducao_respeita_o_limite() {
    let longo = format!("Primeira frase. {} Fim!", "palavra ".repeat(200));
    let p = traduzir::pedacos(&longo);
    assert!(p.len() >= 3 && p.iter().all(|x| x.encode_utf16().count() <= 480));
    assert_eq!(traduzir::pedacos("Oi. Tudo\n bem?"), ["Oi. Tudo bem?"]);
}

#[test]
fn pagina_do_app_certo() {
    let h = api::pagina();
    assert!(h.contains("<title>Central de Animes</title>") && h.contains("/central-icon.svg"));
}

#[test]
fn sites_e_backup() {
    let pasta = std::env::temp_dir().join(format!("central-teste-{}", std::process::id()));
    let b = db::Banco::novo(pasta.clone()).unwrap();
    assert!(sites::adicionar(&b, "nao e link", "").is_err());
    let r = sites::adicionar(&b, "https://www.Exemplo.com/qualquer/coisa", "").unwrap();
    assert_eq!(r["sites"][0]["home"], "https://www.exemplo.com");
    assert_eq!(r["sites"][0]["busca"], "https://www.exemplo.com/?s={q}");
    assert_eq!(r["preferido"], r["sites"][0]["id"]);
    sites::medir(&b, "x.com", 7, 1072).unwrap();
    assert!(sites::medir(&b, "x.com/../", 7, 1080).is_err());
    assert_eq!(sites::arredondar(1072), 1080);

    let copia = crate::backups::criar(&b, "").unwrap();
    sites::remover(&b, r["sites"][0]["id"].as_str().unwrap()).unwrap();
    assert!(sites::ler(&b).is_empty());
    crate::backups::restaurar(&b, copia["arquivo"].as_str().unwrap()).unwrap();
    assert_eq!(sites::ler(&b).len(), 1);
    assert!(crate::backups::restaurar(&b, "../../manga.db").is_err());
    drop(b);
    let _ = std::fs::remove_dir_all(pasta);
}

#[test]
fn servicos_oficiais() {
    let b = banco("servicos");
    let r = sites::adicionar(&b, "https://www.crunchyroll.com/pt-br/", "").unwrap();
    assert_eq!(r["sites"][0]["busca"], "https://www.crunchyroll.com/pt-br/search?q={q}");
    let serv = |u: &str| crate::navegador::servico_de(&u.parse().unwrap());
    assert_eq!((serv("https://www.netflix.com/title/1"), serv("https://netflix.com.golpe.xyz/")), (Some("netflix"), None));
    assert!(crate::navegador::escolher(&b, "netflix", "calc.exe").is_err());
    crate::navegador::escolher(&b, "netflix", "chrome").unwrap();
    assert_eq!(crate::navegador::resumo(&b)["servicos"][0]["navegador"], "chrome");
    apagar(b);
}

fn banco(nome: &str) -> db::Banco {
    let pasta = std::env::temp_dir().join(format!("central-teste-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    db::Banco::novo(pasta).unwrap()
}
fn apagar(b: db::Banco) {
    let pasta = b.pasta.clone();
    drop(b);
    let _ = std::fs::remove_dir_all(pasta);
}

#[test]
fn erro_no_meio_desfaz_tudo() {
    let b = banco("tx");
    let r: Result<(), String> = b.tx(|c| {
        c.execute("INSERT INTO config VALUES ('a', '1')", []).map_err(db::txt)?;
        Err("falhou".into())
    });
    assert!(r.is_err() && b.config("a").is_none());
    apagar(b);
}

#[test]
fn servicos_de_fabrica_entram_uma_vez() {
    let b = banco("fabrica");
    sites::primeira_vez(&b).unwrap();
    assert_eq!((sites::ler(&b).len(), sites::preferido(&b)), (2, json!("crunchyroll.com")));
    sites::remover(&b, "netflix.com").unwrap();
    sites::primeira_vez(&b).unwrap();
    assert_eq!(sites::ler(&b).len(), 1);
    apagar(b);
}
