// Central de Animes: app de Windows em Rust (Tauri). As telas ficam em web/ e conversam com a API
// local de api.rs, que só este PC acessa.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anilist;
mod api;
mod backups;
mod busca;
mod calendario;
mod db;
mod janelas;
mod logins;
mod navegador;
mod protecao;
mod sites;
mod temporadas;
#[cfg(test)]
mod testes;
mod traduzir;

use std::{
    path::PathBuf,
    sync::{atomic::AtomicUsize, Arc},
    time::Duration,
};
use tauri::{AppHandle, Manager};

pub const VERSAO: &str = concat!("rust-", env!("CARGO_PKG_VERSION"));
pub const NOME: &str = "Central de Animes";

pub struct Estado {
    pub app: AppHandle,
    pub db: db::Banco,
    /// Endereço das telas: http://127.0.0.1:porta
    pub base: String,
    pub senha: String,
    /// Pasta do app em %LOCALAPPDATA% (logins das janelas e listas de bloqueio).
    pub pasta: PathBuf,
    pub protecao: protecao::Protecao,
    pub contador: AtomicUsize,
    pub trava_calendario: tokio::sync::Mutex<()>,
    pub trava_adaptacoes: tokio::sync::Mutex<()>,
}

fn avisar_e_sair(texto: &str) -> ! {
    rfd::MessageDialog::new().set_title(NOME).set_description(texto).set_level(rfd::MessageLevel::Error).show();
    std::process::exit(1)
}

fn preparar(app: AppHandle) -> Result<(), String> {
    let pasta = match std::env::var_os("CENTRAL_PASTA_TESTE") {
        Some(p) => PathBuf::from(p),
        None => app.path().app_local_data_dir().map_err(db::txt)?,
    };
    std::fs::create_dir_all(&pasta).map_err(db::txt)?;
    let dados = std::env::var_os("CENTRAL_DADOS_TESTE").map_or_else(|| pasta.join("dados"), PathBuf::from);
    let banco = db::Banco::novo(dados)?;
    sites::primeira_vez(&banco)?;

    // Só este PC enxerga. Se a porta estiver ocupada, usa a próxima.
    let escuta = (3210..3260).find_map(|p| std::net::TcpListener::bind(("127.0.0.1", p)).ok()).ok_or("nenhuma porta livre")?;
    escuta.set_nonblocking(true).map_err(db::txt)?;
    let base = format!("http://{}", escuta.local_addr().map_err(db::txt)?);
    let mut acaso = [0u8; 16];
    getrandom::fill(&mut acaso).map_err(db::txt)?;

    let e = Arc::new(Estado {
        db: banco,
        base,
        senha: acaso.iter().map(|b| format!("{b:02x}")).collect(),
        protecao: protecao::Protecao::nova(pasta.join("bloqueio.bin")),
        pasta,
        contador: AtomicUsize::new(0),
        trava_calendario: Default::default(),
        trava_adaptacoes: Default::default(),
        app: app.clone(),
    });
    app.manage(e.clone());

    let rotas = api::rotas(e.clone());
    tauri::async_runtime::spawn(async move {
        let escuta = tokio::net::TcpListener::from_std(escuta).expect("porta");
        if let Err(x) = axum::serve(escuta, rotas).await {
            eprintln!("servidor: {x}");
        }
    });
    backups::automatico(&e.db);
    e.protecao.manter_atualizada();
    let e2 = e.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(12)).await; // deixa o app abrir primeiro
        loop {
            janelas::descobrir_novos(&e2).await;
            tokio::time::sleep(Duration::from_secs(1800)).await; // o site que não abriu ganha outra chance
        }
    });
    calendario::agendar(e.clone());
    janelas::principal(&e).map_err(db::txt)
}

fn main() {
    if tauri::webview_version().is_err() {
        let _ = open::that_detached("https://go.microsoft.com/fwlink/p/?LinkId=2124703");
        avisar_e_sair("Falta o WebView2, uma peça do Windows que mostra as telas.\n\nAbri a página da Microsoft que baixa ele. Instale e abra o app de novo.");
    }
    let mut app = tauri::Builder::default();
    // Abrir de novo só traz a janela pra frente. (O teste roda junto com o app do usuário.)
    if std::env::var_os("CENTRAL_PASTA_TESTE").is_none() {
        app = app.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(e) = app.try_state::<Arc<Estado>>() {
                let e = e.inner().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = janelas::principal(&e);
                });
            }
        }));
    }
    app
        .setup(|app| {
            if let Err(x) = preparar(app.handle().clone()) {
                avisar_e_sair(&format!("Não consegui abrir: {NOME}.\n\n{x}"));
            }
            // Teste automático: abre um link na janela de assistir.
            if let (Some(_), Ok(u)) = (std::env::var_os("CENTRAL_PASTA_TESTE"), std::env::var("CENTRAL_TESTE_ABRIR")) {
                janelas::assistir(&app.state::<Arc<Estado>>(), vec![u], "TESTE".into(), None);
            }
            // Teste automático: fecha sozinho depois de alguns milissegundos.
            if let Some(ms) = std::env::var("CENTRAL_TESTE_MS").ok().and_then(|v| v.parse().ok()) {
                let app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    app.exit(0);
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erro ao abrir");
}
