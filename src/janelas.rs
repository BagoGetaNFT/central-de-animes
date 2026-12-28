//! Janela do app, janelas de assistir (protegidas) e a busca nos sites do usuário.
use crate::{protecao, sites, Estado, NOME};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        Arc, LazyLock, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{
    webview::{Color, NewWindowFeatures, NewWindowResponse},
    Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use std::result::Result; // o webview2_com tem um Result próprio
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{w, Interface, HSTRING, PCWSTR, PWSTR};

const FUNDO: Color = Color(11, 15, 23, 255);

fn espera(ms: u64) -> tokio::time::Sleep {
    tokio::time::sleep(Duration::from_millis(ms))
}

// ---- Janela do app ----

/// Abre a janela do app, ou traz pra frente se já estiver aberta.
pub fn principal(e: &Arc<Estado>) -> tauri::Result<()> {
    if let Some(w) = e.app.get_webview_window("principal") {
        let _ = w.unminimize();
        return w.set_focus();
    }
    // Só esta janela recebe a ponte com o app (e a senha dela).
    let ponte = format!(
        r#"if (location.origin === {base}) {{
  const pedir = (acao, dados) => fetch('/api/desktop/' + acao, {{ method: 'POST',
    headers: {{ 'Content-Type': 'application/json', 'x-central': {senha} }}, body: JSON.stringify(dados) }})
    .then((r) => {{ if (!r.ok) throw new Error('Erro ' + r.status); return r.json(); }});
  window.centralDesktop = {{
    ehDesktop: true,
    abrirLeitor: (url, titulo, animeId) => pedir('abrir-leitor', {{ url, titulo, animeId }}),
    abrirLeitorBusca: (urls, titulo, animeId) => pedir('abrir-leitor-busca', {{ urls, titulo, animeId }}),
    tocaOficial: true,
    buscarNoSite: (pedido) => pedir('buscar-no-site', pedido),
  }};
}}"#,
        base = json!(e.base),
        senha = json!(e.senha)
    );
    let (base, app, e2) = (e.base.clone(), e.app.clone(), e.clone());
    let endereco: Url = e.base.parse().expect("endereço local");
    let w = WebviewWindowBuilder::new(&e.app, "principal", WebviewUrl::External(endereco))
        .title(NOME)
        .inner_size(1280.0, 860.0)
        .min_inner_size(900.0, 600.0)
        .background_color(FUNDO)
        .data_directory(e.pasta.join("tela"))
        .initialization_script(ponte)
        .on_navigation(move |u| u.origin().ascii_serialization() == base)
        // Link clicado no app (trailer, ficha da AniList) também abre na janela protegida.
        .on_new_window(move |u, _| {
            if matches!(u.scheme(), "http" | "https") {
                assistir(&e2, vec![u.to_string()], String::new(), None);
            }
            NewWindowResponse::Deny
        })
        .build()?;
    // Fechou o app: não deixa busca invisível segurando o programa aberto.
    w.on_window_event(move |ev| {
        if let WindowEvent::Destroyed = ev {
            for (nome, w) in app.webview_windows() {
                if nome.starts_with("busca-") {
                    let _ = w.destroy();
                }
            }
        }
    });
    Ok(())
}

// ---- Janela protegida ----

/// Prende a janela no site que o usuário abriu.
#[derive(Default)]
struct Trava {
    site: Mutex<String>,
    /// Até a 1ª página carregar: aqui o site ainda pode ter mudado de endereço.
    abrindo: AtomicBool,
    /// Quantas páginas já ficaram prontas nesta janela.
    prontas: AtomicUsize,
    /// Último destino recusado.
    negado: Mutex<String>,
    invisivel: bool,
}

impl Trava {
    fn site(&self) -> String {
        self.site.lock().unwrap().clone()
    }

    /// Pode navegar pra este endereço?
    fn pode(&self, e: &Estado, destino: &str) -> bool {
        if destino == "about:blank" || protecao::pode_ir(destino, &self.site()) {
            return true;
        }
        // O JustWatch mostra onde passa cada anime e leva até o serviço.
        if self.site() == "justwatch.com" && crate::navegador::eh_oficial(destino) {
            *self.site.lock().unwrap() = protecao::site_de(destino);
            return true;
        }
        let abrindo = self.abrindo.load(SeqCst);
        if abrindo && protecao::mudou_de_endereco(destino, &self.site()) && !e.protecao.eh_anuncio(destino, "document", "") {
            *self.site.lock().unwrap() = protecao::site_de(destino);
            return true;
        }
        *self.negado.lock().unwrap() = destino.to_owned();
        if abrindo && !self.invisivel {
            avisar_desvio(protecao::host_de(destino));
        }
        false
    }
}

// O endereço aberto mandou direto pra outro site (morto, vendido ou invadido).
fn avisar_desvio(host: String) {
    std::thread::spawn(move || {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Desvio bloqueado")
            .set_description(format!(
                "Esse site tentou te mandar pra outro endereço, e eu bloqueei.\n\nDestino: {host}\n\nO site pode ter saído do ar ou mudado de dono. Se ele só mudou de endereço, troque o link no app."
            ))
            .show();
    });
}

/// Mede a altura real do vídeo, em qualquer quadro da página, e junta tudo na principal.
const MEDIDOR: &str = r#"(function(){
  function medir(){ var m=0;
    document.querySelectorAll('video').forEach(function(v){
      if (v.readyState < 2 || !(v.duration > 180)) return;           // ignora vinheta e anúncio
      m = Math.max(m, v.videoHeight, Math.round(v.videoWidth*9/16)); // filme em tela larga conta pela largura
    }); return m; }
  if (window === window.top) {
    var maior = 0;
    window.addEventListener('message', function(e){ var a = e.data && e.data.__centralAltura; if (typeof a === 'number' && a > maior) maior = a; });
    window.__centralAltura = function(){ return Math.max(maior, medir()); };
  } else setInterval(function(){ var a = medir(); if (a) window.top.postMessage({ __centralAltura: a }, '*'); }, 5000);
})()"#;

type W = WebviewWindow;

struct Janela {
    w: W,
    trava: Arc<Trava>,
}

impl Janela {
    /// Cria a janela já com toda a proteção ligada, ainda sem abrir nada.
    async fn nova(e: &Arc<Estado>, titulo: &str, invisivel: bool) -> Result<Self, String> {
        let trava = Arc::new(Trava { invisivel, ..Default::default() });
        let w = montar(e, titulo, trava.clone(), None).map_err(|x| x.to_string())?;
        proteger(e, &w, trava.clone()).await?;
        Ok(Self { w, trava })
    }

    fn ir(&self, url: &str) -> Result<(), String> {
        *self.trava.site.lock().unwrap() = protecao::site_de(url);
        self.trava.abrindo.store(true, SeqCst);
        self.w.navigate(url.parse().map_err(|_| "link inválido")?).map_err(|x| x.to_string())
    }

    /// Abre e espera a página ficar pronta.
    async fn carregar(&self, url: &str, limite: Duration) -> bool {
        let antes = self.trava.prontas.load(SeqCst);
        if self.ir(url).is_err() {
            return false;
        }
        let ate = Instant::now() + limite;
        while Instant::now() < ate && self.aberta() {
            if self.trava.prontas.load(SeqCst) > antes {
                return true;
            }
            espera(100).await;
        }
        false
    }

    fn aberta(&self) -> bool {
        self.w.app_handle().get_webview_window(self.w.label()).is_some()
    }

    async fn js(&self, codigo: &str) -> Value {
        let (envia, recebe) = tokio::sync::oneshot::channel();
        let envia = Mutex::new(Some(envia));
        let ok = self.w.eval_with_callback(codigo, move |r| {
            if let Some(s) = envia.lock().unwrap().take() {
                let _ = s.send(r);
            }
        });
        if ok.is_err() {
            return Value::Null;
        }
        match tokio::time::timeout(Duration::from_secs(5), recebe).await {
            Ok(Ok(r)) => serde_json::from_str(&r).unwrap_or(Value::Null),
            _ => Value::Null,
        }
    }
}

fn montar(e: &Arc<Estado>, titulo: &str, trava: Arc<Trava>, popup: Option<NewWindowFeatures>) -> tauri::Result<W> {
    let tipo = if trava.invisivel { "busca" } else { "assistir" };
    let nome = format!("{tipo}-{}", e.contador.fetch_add(1, SeqCst));
    let (e1, t1) = (e.clone(), trava.clone());
    let (e2, t2, nome2) = (e.clone(), trava.clone(), nome.clone());
    let invisivel = trava.invisivel;
    let mut b = WebviewWindowBuilder::new(&e.app, &nome, WebviewUrl::External("about:blank".parse().unwrap()))
        .title(titulo)
        .inner_size(1100.0, 880.0)
        .visible(!trava.invisivel)
        .skip_taskbar(trava.invisivel)
        .focused(!trava.invisivel)
        .background_color(FUNDO)
        .zoom_hotkeys_enabled(true)
        .data_directory(e.pasta.join("leitura")) // aqui ficam os logins de cada site
        .initialization_script_for_all_frames(MEDIDOR)
        .on_navigation(move |u| t1.pode(&e1, u.as_str()))
        .on_download(|_, _| false)
        .on_new_window(move |u, detalhes| {
            let destino = u.to_string();
            if protecao::eh_login(&destino) && !t2.invisivel {
                return match janela_de_login(&e2, &t2.site(), detalhes) {
                    Ok(window) => NewWindowResponse::Create { window },
                    Err(_) => NewWindowResponse::Deny,
                };
            }
            // Link do próprio site que abriria outra aba: abre aqui mesmo. Resto: negado.
            if protecao::pode_ir(&destino, &t2.site()) {
                if let Some(w) = e2.app.get_webview_window(&nome2) {
                    if w.url().is_ok_and(|atual| atual != u) {
                        let _ = w.navigate(u);
                    }
                }
            }
            NewWindowResponse::Deny
        });
    if !invisivel {
        b = b.initialization_script(include_str!("barra.js"));
    }
    if let Some(p) = popup {
        b = b.window_features(p);
    }
    b.build()
}

/// Janelinha de "Entrar com Google": mesma trava e mesmo bloqueio.
fn janela_de_login(e: &Arc<Estado>, site: &str, detalhes: NewWindowFeatures) -> tauri::Result<W> {
    let trava = Arc::new(Trava { site: Mutex::new(site.to_owned()), ..Default::default() });
    let w = montar(e, "Entrar", trava.clone(), Some(detalhes))?;
    let (e, w2) = (e.clone(), w.clone());
    tauri::async_runtime::spawn(async move {
        let _ = proteger(&e, &w2, trava).await;
    });
    Ok(w)
}

/// Liga no WebView2 o que o Tauri não cobre: bloqueio de anúncio, permissões, avisos,
/// programas externos, CSS e logins.
async fn proteger(e: &Arc<Estado>, w: &W, trava: Arc<Trava>) -> Result<(), String> {
    let (envia, recebe) = tokio::sync::oneshot::channel();
    let (e, w2) = (e.clone(), w.clone());
    w.with_webview(move |v| {
        let _ = envia.send(unsafe { ligar(e, w2, trava, v.controller(), v.environment()) }.map_err(|x| x.to_string()));
    })
    .map_err(|x| x.to_string())?;
    recebe.await.map_err(|x| x.to_string())?
}

unsafe fn texto(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    match f(&mut p) {
        Ok(()) => take_pwstr(p),
        Err(_) => String::new(),
    }
}

unsafe fn ligar(e: Arc<Estado>, w: W, trava: Arc<Trava>, ctl: ICoreWebView2Controller, amb: ICoreWebView2Environment) -> windows::core::Result<()> {
    let core = ctl.CoreWebView2()?;
    let mut id = 0i64;
    let invisivel = trava.invisivel;

    // Sem alert/confirm: site de anúncio usa pra prender a pessoa na página.
    core.Settings()?.SetAreDefaultScriptDialogsEnabled(false)?;
    if invisivel {
        core.cast::<ICoreWebView2_8>()?.SetIsMuted(true)?;
    }

    // Todo pedido passa pelo bloqueio, inclusive os de quadros de outros sites (os players).
    match core.cast::<ICoreWebView2_22>() {
        Ok(c) => c.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?,
        Err(_) => core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?,
    }
    let (e1, t1) = (e.clone(), trava.clone());
    core.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |v, args| {
            let (Some(v), Some(args)) = (v, args) else { return Ok(()) };
            let pedido = args.Request()?;
            let url = texto(|p| pedido.Uri(p));
            let cab = pedido.Headers()?;
            let ler = |n: PCWSTR| texto(|p| cab.GetHeader(n, p));
            let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            args.ResourceContext(&mut ctx)?;
            let tipo = match ctx {
                // A navegação da janela já passou pela trava: aqui interessam os quadros.
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
                _ => "other",
            };
            let origem = match ler(w!("Referer")) {
                r if r.is_empty() => texto(|p| v.Source(p)),
                r => r,
            };
            // A busca invisível só lê texto: não gasta internet com imagem e vídeo.
            let pesado = invisivel && matches!(tipo, "image" | "media" | "font");
            // Destino proibido não recebe nem o pedido (a navegação em si é barrada no `pode`).
            let fora = *t1.negado.lock().unwrap() == url;
            // A própria página do site nunca é anúncio. Num serviço oficial, nada que vem dele é
            // (a Netflix pode parar o vídeo se os avisos dela não passam).
            let propria = protecao::site_de(&url) == t1.site() && (tipo == "subdocument" || crate::navegador::eh_oficial(&url));
            if pesado || fora || (!propria && e1.protecao.eh_anuncio(&url, tipo, &origem)) {
                args.SetResponse(&amb.CreateWebResourceResponse(None, 403, w!("Bloqueado"), w!(""))?)?;
            }
            Ok(())
        })),
        &mut id,
    )?;

    // Notificação, câmera, área de transferência, vários downloads: não.
    core.add_PermissionRequested(
        &PermissionRequestedEventHandler::create(Box::new(|_, args| match args {
            Some(a) => a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY),
            None => Ok(()),
        })),
        &mut id,
    )?;
    // Site não abre programa do PC.
    if let Ok(c) = core.cast::<ICoreWebView2_18>() {
        c.add_LaunchingExternalUriScheme(
            &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| match args {
                Some(a) => a.SetCancel(true),
                None => Ok(()),
            })),
            &mut id,
        )?;
    }

    let c2 = core.cast::<ICoreWebView2_2>()?;
    let e2 = e.clone();
    c2.add_DOMContentLoaded(
        &DOMContentLoadedEventHandler::create(Box::new(move |v, _| {
            let Some(v) = v else { return Ok(()) };
            let url = texto(|p| v.Source(p));
            if !url.starts_with("http") {
                return Ok(());
            }
            trava.abrindo.store(false, SeqCst);
            trava.prontas.fetch_add(1, SeqCst);
            if trava.invisivel {
                return Ok(());
            }
            let css = e2.protecao.css(&url);
            if !css.is_empty() {
                let js = format!("try{{const s=new CSSStyleSheet();s.replaceSync({});document.adoptedStyleSheets=[...document.adoptedStyleSheets,s]}}catch(e){{}}", json!(css));
                v.ExecuteScript(&HSTRING::from(js), None)?;
            }
            Ok(())
        })),
        &mut id,
    )?;

    // F11: tela cheia. Esc: sai dela. (O zoom com Ctrl já é do próprio WebView2.)
    ctl.add_AcceleratorKeyPressed(
        &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut tipo = COREWEBVIEW2_KEY_EVENT_KIND::default();
            let mut tecla = 0u32;
            args.KeyEventKind(&mut tipo)?;
            args.VirtualKey(&mut tecla)?;
            let cheia = w.is_fullscreen().unwrap_or(false);
            match (tipo, tecla) {
                (COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, 0x7A) => {
                    let _ = w.set_fullscreen(!cheia);
                    args.SetHandled(true)?;
                }
                (COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, 0x1B) if cheia => {
                    let _ = w.set_fullscreen(false);
                }
                _ => {}
            }
            Ok(())
        })),
        &mut id,
    )
}

/// Muito site guarda o login num cookie que some ao fechar. Aqui ele passa a valer 60 dias.
unsafe fn manter_logins(m: &ICoreWebView2CookieManager) -> windows::core::Result<()> {
    let m2 = m.clone();
    m.GetCookies(
        PCWSTR::null(),
        &GetCookiesCompletedHandler::create(Box::new(move |_, lista| {
            let Some(lista) = lista else { return Ok(()) };
            let mut n = 0;
            lista.Count(&mut n)?;
            let validade = (crate::db::agora_ms() / 1000 + 60 * 24 * 3600) as f64;
            for i in 0..n {
                let c = lista.GetValueAtIndex(i)?;
                let mut sessao = Default::default();
                c.IsSession(&mut sessao)?;
                if sessao.as_bool() {
                    c.SetExpires(validade)?;
                    let _ = m2.AddOrUpdateCookie(&c); // o que o WebView2 não aceitar fica como estava
                }
            }
            Ok(())
        })),
    )
}

// ---- Assistir ----

/// "Nenhum resultado" numa página de busca.
const VAZIO: &str = r"(function(){try{
  var t=(document.body.innerText||'').toLowerCase();
  return /(nenhum (anime|resultado|epis[oó]dio))|0 animes dispon|n[aã]o (foi |foram )?encontrad|nada (foi )?encontrad|sem resultados?|no results? found/.test(t);
}catch(e){return false;}})()";

/// Abre a janela de assistir. Com vários links (um por nome do anime), para no primeiro
/// que tiver resultado.
pub fn assistir(e: &Arc<Estado>, urls: Vec<String>, titulo: String, anime: Option<i64>) {
    let e = e.clone();
    tauri::async_runtime::spawn(async move {
        e.protecao.esperar().await;
        let titulo = if titulo.is_empty() { "Assistir".into() } else { format!("📺 {titulo}") };
        let j = match Janela::nova(&e, &titulo, false).await {
            Ok(j) => j,
            Err(x) => return eprintln!("janela de assistir: {x}"),
        };
        for (i, u) in urls.iter().enumerate() {
            if i + 1 == urls.len() {
                let _ = j.ir(u); // último: fica nele de qualquer jeito
                break;
            }
            if !j.carregar(u, Duration::from_secs(12)).await {
                if !j.aberta() {
                    return;
                }
                continue;
            }
            espera(800).await; // deixa a página assentar
            if j.js(VAZIO).await != true {
                break;
            }
        }
        acompanhar(&e, &j, anime, &urls[0]).await;
    });
}

/// Enquanto a janela está aberta: guarda os logins e mede a qualidade do vídeo.
async fn acompanhar(e: &Estado, j: &Janela, anime: Option<i64>, url: &str) {
    let host = protecao::host_de(url);
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let mut maior = 0;
    loop {
        espera(5_000).await;
        if !j.aberta() {
            return;
        }
        let _ = j.w.with_webview(|v| unsafe {
            let _ = v.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_2>()?.CookieManager()).and_then(|m| manter_logins(&m));
        });
        let Some(anime) = anime else { continue };
        let a = sites::arredondar(j.js("window.__centralAltura ? window.__centralAltura() : 0").await.as_i64().unwrap_or(0));
        if a > maior && sites::medir(&e.db, host, anime, a).is_ok() {
            maior = a;
        }
    }
}

// ---- Procurar nos sites ----

static CACHE: LazyLock<Mutex<HashMap<String, (Instant, Value)>>> = LazyLock::new(Default::default);

/// Abre a busca do site numa janela invisível e lê os títulos que apareceram.
/// Devolve { status: achou | nada | erro, itens }.
pub async fn buscar_no_site(e: &Arc<Estado>, urls: Vec<String>, nomes: Vec<String>) -> Value {
    let chave = json!([urls, nomes]).to_string();
    if let Some((quando, r)) = CACHE.lock().unwrap().get(&chave) {
        if quando.elapsed() < Duration::from_secs(600) {
            return r.clone();
        }
    }
    let j = match Janela::nova(e, "Busca", true).await {
        Ok(j) => j,
        Err(x) => {
            eprintln!("busca: {x}");
            return json!({ "status": "erro", "itens": [] });
        }
    };
    let r = procurar(&j, &urls, &nomes).await;
    let _ = j.w.destroy();
    if r["status"] == "achou" {
        CACHE.lock().unwrap().insert(chave, (Instant::now(), r.clone()));
    }
    r
}

async fn procurar(j: &Janela, urls: &[String], nomes: &[String]) -> Value {
    let mut leu = false;
    for u in urls {
        if !j.carregar(u, Duration::from_secs(15)).await {
            continue;
        }
        for _ in 0..3 {
            let p = j.js(sites::LER_ANIMES).await;
            let itens = sites::filtrar(p["itens"].as_array().map(Vec::as_slice).unwrap_or(&[]), nomes);
            if !itens.is_empty() {
                return json!({ "status": "achou", "itens": itens });
            }
            leu |= p["texto"].as_i64().unwrap_or(0) > 200;
            espera(700).await; // alguns sites montam a lista depois
        }
    }
    // "nada" só quando a página abriu de verdade; bloqueio ou queda vira "erro".
    json!({ "status": if leu { "nada" } else { "erro" }, "itens": [] })
}
