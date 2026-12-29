//! Confere a leitura da AniList e da busca nos sites, e as regras de segurança.
use crate::{anilist, api, calendario, db, protecao, sites, temporadas, traduzir};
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

#[test]
fn login_da_prime_passa_pela_amazon() {
    use crate::logins;
    let prime = protecao::site_de("https://www.primevideo.com/auth-redirect?signin=1");
    for bom in ["https://www.amazon.com/ap/signin?x=1", "https://www.amazon.com.br/ap/mfa", "https://www.primevideo.com/"] {
        assert!(protecao::pode_ir(bom, &prime), "{bom}");
    }
    for ruim in ["https://amazon.com.golpe.xyz/ap/signin", "https://amazon-premios.com/", "https://www.netflix.com/"] {
        assert!(!protecao::pode_ir(ruim, &prime), "{ruim}");
    }
    // Só vale entre domínios do serviço: site comum continua preso nele mesmo.
    assert!(!protecao::pode_ir("https://www.amazon.com/", "exemplo.to"));

    let c = |v: &[(&str, &str)]| logins::pelos_cookies(&v.iter().map(|(d, n)| (d.to_string(), n.to_string())).collect::<Vec<_>>());
    let sem = c(&[(".primevideo.com", "session-id"), (".primevideo.com", "lc-main-av"), (".crunchyroll.com", "device_id"), (".amazon.com", "at-main")]);
    assert_eq!(sem, [("prime", false), ("crunchyroll", false)]);
    let com = c(&[(".primevideo.com", "at-main-av"), ("www.crunchyroll.com", "etp_rt")]);
    assert_eq!(com, [("prime", true), ("crunchyroll", true)]);
}

#[test]
fn vizinhas_so_a_temporada_antes_e_depois() {
    let rel = |tipo: &str, id: i64, classe: &str, formato: &str| {
        json!({ "relationType": tipo, "node": { "id": id, "type": classe, "format": formato,
            "title": { "romaji": "Kage 2", "english": null, "native": "影" },
            "externalLinks": [
                { "site": "Netflix", "url": "https://www.netflix.com/title/1", "type": "STREAMING" },
                { "site": "Twitter", "url": "https://x.com/a", "type": "SOCIAL" }] } })
    };
    let media = |edges: Vec<Value>| json!({ "format": "TV", "relations": { "edges": edges } });
    let r = temporadas::montar(&media(vec![
        rel("SEQUEL", 161964, "ANIME", "TV"),
        rel("SEQUEL", 2, "ANIME", "MOVIE"),
        rel("PREQUEL", 3, "MANGA", "MANGA"),
        rel("PREQUEL", 4, "ANIME", "SPECIAL"),
        rel("SIDE_STORY", 5, "ANIME", "TV"),
    ]));
    let netflix = json!([{ "site": "Netflix", "url": "https://www.netflix.com/title/1" }]);
    assert_eq!(r, json!({ "formato": "TV", "prequela": false, "vizinhas": [{ "id": 161964, "titulo": "Kage 2", "tipo": "SEQUEL", "streaming": netflix }] }));

    for formato in ["TV", "TV_SHORT", "ONA"] {
        let r = temporadas::montar(&media(vec![rel("PREQUEL", 6, "ANIME", formato)]));
        assert_eq!((&r["prequela"], &r["vizinhas"][0]["tipo"]), (&json!(true), &json!("PREQUEL")), "{formato}");
    }
    let vazio = temporadas::montar(&json!({ "format": null, "relations": null }));
    assert_eq!(vazio, json!({ "formato": null, "prequela": false, "vizinhas": [] }));
}

#[test]
fn marca_da_temporada() {
    let b = banco("temporadas");
    let marcar = |id: i64, corpo: Value| temporadas::marcar(&b, id, &corpo);
    assert_eq!(temporadas::marcas(&b, 130298), json!({}));
    assert_eq!(marcar(130298, json!({ "host": "netflix.com", "tem": false })), Ok(json!({ "netflix.com": false })));
    assert_eq!(marcar(130298, json!({ "host": "primevideo.com", "tem": true })), Ok(json!({ "netflix.com": false, "primevideo.com": true })));
    marcar(161964, json!({ "host": "netflix.com", "tem": true })).unwrap();
    assert_eq!(temporadas::marcas(&b, 161964), json!({ "netflix.com": true }));
    let salvo: Value = serde_json::from_str(&b.config("anime_temporada").unwrap()).unwrap();
    assert_eq!(salvo["netflix.com"], json!({ "130298": false, "161964": true }));
    assert_eq!(marcar(130298, json!({ "host": "netflix.com", "tem": null })), Ok(json!({ "primevideo.com": true })));
    assert_eq!(temporadas::marcas(&b, 161964), json!({ "netflix.com": true }));
    apagar(b);
}

#[test]
fn marca_recusa_host_e_id_invalidos() {
    let b = banco("temporadas-ruim");
    let longo = format!("{}.com", "a".repeat(97));
    for host in [json!(""), json!("netflix.com/../"), json!("www.netflix.com"), json!("WWW.netflix.com"), json!("net flix.com"), json!("nétflix.com"), json!(longo), json!(5), Value::Null] {
        assert!(temporadas::marcar(&b, 1, &json!({ "host": host, "tem": true })).is_err(), "{host}");
    }
    for corpo in [json!({ "host": "netflix.com" }), json!({ "host": "netflix.com", "tem": 1 }), json!({ "host": "netflix.com", "tem": "false" }), Value::Null] {
        assert!(temporadas::marcar(&b, 1, &corpo).is_err(), "{corpo}");
    }
    for id in [0, -1] {
        assert!(temporadas::marcar(&b, id, &json!({ "host": "netflix.com", "tem": true })).is_err(), "{id}");
    }
    assert!(b.config("anime_temporada").is_none());
    apagar(b);
}

#[test]
fn descobrir_a_busca_do_site() {
    use crate::busca::{acertos, das_listas, modelo_do_link as modelo, valido};
    // O endereço pra onde o site foi, ou o link que a pessoa colou, vira modelo.
    assert_eq!(modelo("https://a.com/search?q=Naruto&page=2&tipo=tv#x", Some("Naruto")).unwrap(), "https://a.com/search?q={q}&tipo=tv");
    assert_eq!(modelo("https://a.com/busca/naruto", Some("Naruto")).unwrap(), "https://a.com/busca/{q}");
    assert_eq!(modelo("https://a.com/search?keyword=one+piece", None).unwrap(), "https://a.com/search?keyword={q}");
    assert_eq!(modelo("https://a.com/pesquisa/bleach/", None).unwrap(), "https://a.com/pesquisa/{q}/");
    assert_eq!(modelo("https://a.com/qualquer/coisa?ref=1", None), None);
    assert_eq!(modelo("https://a.com/", Some("Naruto")), None);
    assert_eq!(modelo("https://a.com/anime/naruto", Some("Naruto")), None); // página do anime
    // O que vem da página não pode levar pra outro lugar.
    assert!(valido("https://a.com/search?q={q}", "a.com") && valido("https://www.a.com/s/{q}", "a.com"));
    for ruim in ["https://b.com/?q={q}", "javascript:{q}", "https://{q}.a.com/", "https://a.com/", "https://a.com/{q}/{q}", "https://x:y@a.com/{q}", "https://a.com/logout?q={q}", "https://a.com/carrinho/?q={q}", "file:///c:/{q}"] {
        assert!(!valido(ruim, "a.com"), "{ruim}");
    }
    // Site que ignora a busca mostra a mesma lista pra tudo.
    let p = |t: &[&str]| t.iter().enumerate().map(|(i, t)| json!({ "url": format!("https://a.com/anime/{t}{i}"), "titulo": t })).collect::<Vec<_>>();
    let inicio = p(&["Naruto", "One Piece", "Bleach"]);
    assert_eq!(acertos(&[inicio.clone(), inicio.clone()]) + acertos(&[vec![], vec![]]), 0);
    assert_eq!(acertos(&[p(&["Naruto", "Naruto Shippuden"]), p(&["One Piece"])]), 2);
    // Página inicial que sorteou One Piece bem na segunda vez: um acerto não basta.
    let sorte = p(&["Dandadan", "One Piece"]);
    assert_eq!(acertos(&[p(&["Frieren"]), sorte.clone()]), 1);
    assert_eq!(acertos(&[p(&["Frieren"]), sorte, p(&["Frieren"]), p(&["Naruto"])]), 1);
    // Site sem One Piece, mas que pesquisa de verdade.
    assert_eq!(acertos(&[p(&["Naruto"]), vec![], p(&["Bleach"]), vec![]]), 2);
    // A lista de animes do próprio site vira tentativa; link de fora e página comum, não.
    let links = ["https://a.com/browse?sort=new", "https://a.com/browse", "https://b.com/search", "https://a.com/title/x", "https://a.com/community"].map(str::to_owned);
    assert_eq!(das_listas(&links, "a.com"), ["q", "search", "keyword", "query"].map(|c| format!("https://a.com/browse?{c}={{q}}")));
    let duas = ["https://a.com/animes", "https://a.com/browse"].map(str::to_owned);
    assert_eq!(das_listas(&duas, "a.com")[..2], ["https://a.com/browse?q={q}", "https://a.com/animes?q={q}"]);
}

#[test]
fn nome_do_cartao_sem_nota_nem_contagem() {
    let um = |t: &str, o: &[&str]| sites::filtrar(&[json!({ "url": "https://x.com/anime/y", "titulo": t, "opcoes": o })], &["The Eminence in Shadow".to_owned()])[0].clone();
    let r = um("8.1 20 / 20 / 20 The Eminence in Shadow TV· 24m", &["8.1", "20 / 20 / 20", "The Eminence in Shadow", "TV· 24m"]);
    assert_eq!((r["titulo"].as_str(), r["exato"].as_bool()), (Some("The Eminence in Shadow"), Some(true)));
    let r = um("The Eminence in Shadow 20 20 20 TV", &["The Eminence in Shadow"]);
    assert_eq!(r["exato"], true);
    assert_eq!(um("The Eminence in Shadow 2", &["The Eminence in Shadow"])["exato"], false);
    // Tem site que repete o nome no mesmo cartão.
    let r = um("The Eminence in Shadow 8.1 PG-13 20 / 20 / ? The Eminence in Shadow TV", &["The Eminence in Shadow", "8.1", "PG-13"]);
    assert_eq!((r["titulo"].as_str(), r["exato"].as_bool()), (Some("The Eminence in Shadow"), Some(true)));
    // Temporada e dublado não são ruído: o nome inteiro fica.
    let r = um("The Eminence in Shadow Season 2", &["The Eminence in Shadow", "Season 2"]);
    assert_eq!((r["titulo"].as_str(), r["exato"].as_bool()), (Some("The Eminence in Shadow Season 2"), Some(false)));
    // "Play …" na frente do nome, e gênero e contagem no cartão.
    assert_eq!(um("Play The Eminence in Shadow", &["Play The Eminence in Shadow", "The Eminence in Shadow"])["exato"], true);
    assert_eq!(um("The Eminence in Shadow Action 20 20 8.2", &["The Eminence in Shadow", "Action", "20", "8.2"])["titulo"], "The Eminence in Shadow");
    assert_eq!(um("The Eminence in Shadow Season 2 Action 12 12 8.2", &["The Eminence in Shadow Season 2", "Action"])["titulo"], "The Eminence in Shadow Season 2");
    assert_eq!(um("The Eminence in Shadow Dublado", &["The Eminence in Shadow", "Dublado"])["audio"], "dublado");
}

#[test]
fn site_novo_aprende_a_busca() {
    let b = banco("aprende");
    let site = |b: &db::Banco| sites::ler(b)[0].clone();
    sites::adicionar(&b, "https://animes-novo.example/", "").unwrap();
    let id = site(&b)["id"].as_str().unwrap().to_owned();
    assert!(sites::falta_descobrir(&site(&b)));
    let padrao = "https://animes-novo.example/?s={q}";
    let achado = |m: &str, certo: bool, idioma: &str| sites::Achado { modelo: Some(m.to_owned()).filter(|m| !m.is_empty()), certo, idioma: idioma.to_owned(), ..Default::default() };
    sites::aprender(&b, &id, padrao, &achado("https://animes-novo.example/find/{q}", true, "en")).unwrap();
    // O que foi conferido por uma versão antiga do app é conferido de novo.
    let mut velho = site(&b);
    velho["busca_v"] = json!(1);
    assert!(sites::falta_descobrir(&velho) && sites::nunca_conferido(&velho));
    // O site não abriu: não insiste a cada busca, só depois de algumas horas.
    velho["busca_tentou"] = json!(db::agora_ms());
    assert!(!sites::falta_descobrir(&velho) && !sites::nunca_conferido(&velho));
    velho["busca_tentou"] = json!(db::agora_ms() - 2 * 3600 * 1000);
    assert!(sites::falta_descobrir(&velho));
    // A pessoa corrige se tem legenda em português.
    sites::marcar_legenda(&b, &id, Some(true)).unwrap();
    assert_eq!(site(&b)["legenda_pt"], true);
    assert!(sites::marcar_legenda(&b, "nao-existe", None).is_err());
    assert!(!sites::falta_descobrir(&site(&b)));
    assert_eq!((site(&b)["busca"].as_str(), site(&b)["idioma"].as_str()), (Some("https://animes-novo.example/find/{q}"), Some("en")));
    // Colar o link de uma busca troca o endereço e confere de novo.
    sites::adicionar(&b, "https://animes-novo.example/procurar?nome=bleach", "").unwrap();
    assert_eq!(site(&b)["busca"], "https://animes-novo.example/procurar?nome={q}");
    assert!(sites::falta_descobrir(&site(&b)) && sites::ler(&b).len() == 1);
    // Quem estava descobrindo com o endereço velho não passa por cima do que a pessoa colou.
    sites::aprender(&b, &id, padrao, &achado(padrao, true, "")).unwrap();
    assert_eq!(site(&b)["busca"], "https://animes-novo.example/procurar?nome={q}");
    // Não deu certo: fica o que tinha e só tenta amanhã. Serviço oficial nunca entra nisso.
    sites::aprender(&b, &id, "https://animes-novo.example/procurar?nome={q}", &sites::Achado { humano: true, ..Default::default() }).unwrap();
    assert!(!sites::falta_descobrir(&site(&b)));
    assert!(site(&b)["humano"] == true && site(&b)["idioma"].is_null());
    sites::aprender(&b, "sumiu", padrao, &achado("https://x.com/{q}", true, "")).unwrap();
    assert!(!sites::falta_descobrir(&json!({ "home": "https://www.crunchyroll.com" })));
    apagar(b);
}

#[test]
fn resultado_so_do_proprio_site() {
    let p = json!({ "itens": [
        { "url": "https://a.com/anime/naruto", "titulo": "Naruto" },
        { "url": "https://www.netflix.com/SignOut", "titulo": "Naruto Dublado" },
        { "url": "javascript:alert(1)", "titulo": "Naruto" },
        { "url": format!("https://a.com/{}", "x".repeat(600)), "titulo": "Naruto" },
    ] });
    assert_eq!(sites::do_site(&p, "a.com").len(), 1);
    assert!(!protecao::mudou_de_endereco("https://www.netflix.com/", "netflix-animes.example"));
    // Resultado em outra pasta só entra se nenhum vier do jeito normal.
    let i = |u: &str, outra: bool| json!({ "url": u, "titulo": "Naruto", "outra": outra });
    let nomes = ["Naruto".to_owned()];
    assert_eq!(sites::filtrar(&[i("https://a.com/watch/n", true), i("https://a.com/anime/n", false)], &nomes).len(), 1);
    assert_eq!(sites::filtrar(&[i("https://a.com/watch/n", true), json!({ "url": "https://a.com/animes/dublados", "titulo": "Dublados" })], &nomes)[0]["url"], "https://a.com/watch/n");
}

#[test]
fn legenda_vista_no_player() {
    let b = banco("legenda");
    sites::adicionar(&b, "https://www.exemplo.to/", "").unwrap();
    let ver = |b: &db::Banco, id: &str| sites::legendas(b)["exemplo.to"][id]["pt"].clone();
    sites::anotar_legenda(&b, "exemplo.to", 7, Some(false)).unwrap();
    assert_eq!(ver(&b, "7"), false);
    sites::anotar_legenda(&b, "exemplo.to", 7, Some(true)).unwrap();
    sites::anotar_legenda(&b, "exemplo.to", 7, Some(false)).unwrap(); // outro servidor sem a legenda
    assert_eq!(ver(&b, "7"), true);
    assert!(ver(&b, "8").is_null()); // cada anime é um caso
    sites::anotar_legenda(&b, "outro.com", 7, Some(true)).unwrap(); // não é site da pessoa
    assert!(sites::legendas(&b)["outro.com"].is_null());
    // Pesquisa funcionando, mas o idioma não deu pra medir: tenta de novo sozinho.
    let mut s = json!({ "home": "https://a.com", "busca_ok": true });
    assert!(sites::sem_idioma(&s));
    s["idioma_tentou"] = json!(db::agora_ms()); // acabou de tentar: espera
    assert!(!sites::sem_idioma(&s));
    s["idioma"] = json!("pt");
    assert!(!sites::sem_idioma(&s) && !sites::sem_idioma(&json!({ "home": "https://www.netflix.com", "busca_ok": true })));
    apagar(b);
}

#[test]
fn anime_sem_capa_usa_a_do_manga() {
    let sem = "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/default.jpg";
    let liga = |r: &str, c: &str| json!({ "relationType": r, "node": { "type": "MANGA", "coverImage": { "extraLarge": c } } });
    let mut n = json!({ "id": 1, "title": {}, "coverImage": { "extraLarge": sem }, "relations": { "edges": [liga("PREQUEL", "antes.jpg"), liga("ADAPTATION", sem), liga("ADAPTATION", "manga.jpg")] } });
    assert_eq!(anilist::normalizar(&n)["capa_url"], "manga.jpg");
    n["coverImage"]["extraLarge"] = "propria.jpg".into();
    assert_eq!(anilist::normalizar(&n)["capa_url"], "propria.jpg");
    n["coverImage"] = json!({});
    n["relations"] = Value::Null;
    assert!(anilist::normalizar(&n)["capa_url"].is_null());
}
