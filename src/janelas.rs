//! Janela do app, janelas de assistir (protegidas) e a busca nos sites do usuário.
use crate::{busca, logins, protecao, sites, Estado, NOME};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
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

/// Só nos testes (CENTRAL_JANELA_EM=x,y): abre no monitor que não atrapalha.
fn onde(b: WebviewWindowBuilder<'_, tauri::Wry, tauri::AppHandle>) -> WebviewWindowBuilder<'_, tauri::Wry, tauri::AppHandle> {
    let lugar = std::env::var("CENTRAL_JANELA_EM").ok();
    match lugar.as_deref().and_then(|v| v.split_once(',')).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
        Some((x, y)) => b.position(x, y),
        None => b,
    }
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
    entrar: (servico) => pedir('entrar', {{ servico }}),
    buscarNoSite: (pedido) => pedir('buscar-no-site', pedido),
    verLegenda: (url, animeId) => pedir('ver-legenda', {{ url, animeId }}),
  }};
}}"#,
        base = json!(e.base),
        senha = json!(e.senha)
    );
    let (base, app, e2) = (e.base.clone(), e.app.clone(), e.clone());
    let endereco: Url = e.base.parse().expect("endereço local");
    let w = onde(WebviewWindowBuilder::new(&e.app, "principal", WebviewUrl::External(endereco)))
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
    anonima: bool,
    /// Escondida, mas pra olhar o player.
    player: bool,
}

impl Trava {
    fn site(&self) -> String {
        self.site.lock().unwrap().clone()
    }

    /// Pode navegar pra este endereço?
    fn pode(&self, e: &Estado, destino: &str) -> bool {
        // Janela escondida nunca vai pra tela de login: ninguém está vendo.
        if destino == "about:blank" || (protecao::pode_ir(destino, &self.site()) && !(self.invisivel && protecao::eh_login(destino) && protecao::site_de(destino) != self.site())) {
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

const LEGENDA: &str = include_str!("legenda.js");

type W = WebviewWindow;

struct Janela {
    w: W,
    trava: Arc<Trava>,
}

impl Janela {
    /// Cria a janela já com toda a proteção ligada, ainda sem abrir nada.
    async fn nova(e: &Arc<Estado>, titulo: &str, invisivel: bool) -> Result<Self, String> {
        Self::com(e, titulo, Trava { invisivel, ..Default::default() }).await
    }
    /// Escondida e sem lembrar de nada.
    async fn anonima(e: &Arc<Estado>) -> Result<Self, String> {
        Self::com(e, "Busca", Trava { invisivel: true, anonima: true, ..Default::default() }).await
    }
    async fn com(e: &Arc<Estado>, titulo: &str, trava: Trava) -> Result<Self, String> {
        let trava = Arc::new(trava);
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

    /// Daqui pra frente esta janela pede as páginas em inglês.
    async fn pedir_em_ingles(&self) -> bool {
        let Value::String(navegador) = self.js("navigator.userAgent").await else { return false };
        let pedido = json!({ "userAgent": navegador, "acceptLanguage": "en-US" }).to_string();
        let (envia, recebe) = tokio::sync::oneshot::channel();
        let ok = self.w.with_webview(move |v| {
            let foi = unsafe { v.controller().CoreWebView2() }.and_then(|c| unsafe { c.CallDevToolsProtocolMethod(w!("Emulation.setUserAgentOverride"), &HSTRING::from(pedido), None) });
            let _ = envia.send(foi.is_ok());
        });
        ok.is_ok() && recebe.await.unwrap_or(false)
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
    let mut b = onde(WebviewWindowBuilder::new(&e.app, &nome, WebviewUrl::External("about:blank".parse().unwrap())))
        .title(titulo)
        .inner_size(1100.0, 880.0)
        .visible(!trava.invisivel)
        .skip_taskbar(trava.invisivel)
        .focused(!trava.invisivel)
        .background_color(FUNDO)
        .zoom_hotkeys_enabled(true)
        .incognito(trava.anonima)
        // Os logins ficam em "leitura". A janela escondida abre sites sozinha, então não chega perto deles.
        .data_directory(e.pasta.join(if invisivel { "busca" } else { "leitura" }))
        .initialization_script_for_all_frames(MEDIDOR)
        .initialization_script_for_all_frames(LEGENDA)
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
    // Nada do que é digitado fica guardado (email, senha, cartão).
    if let Ok(s) = core.Settings()?.cast::<ICoreWebView2Settings4>() {
        s.SetIsGeneralAutofillEnabled(false)?;
        s.SetIsPasswordAutosaveEnabled(false)?;
    }
    if !invisivel {
        let _ = apagar_rastro(&core, false);
    }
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
            // A busca invisível só lê texto: não gasta internet com imagem e vídeo (o vídeo só passa
            // quando ela abriu justamente pra olhar o player).
            let pesado = invisivel && (matches!(tipo, "image" | "font") || tipo == "media" && !t1.player);
            // Destino proibido não recebe nem o pedido (a navegação em si é barrada no `pode`).
            let fora = *t1.negado.lock().unwrap() == url;
            // A própria página do site nunca é anúncio. Num serviço oficial, nada que vem dele é
            // (a Netflix pode parar o vídeo se os avisos dela não passam).
            let propria = protecao::mesmo_site(&protecao::site_de(&url), &t1.site()) && (tipo == "subdocument" || crate::navegador::eh_oficial(&url));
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

/// O login fica cifrado pelo Windows, mas o histórico não: um link de acesso colado na barra da
/// Netflix ficaria legível no disco. Aqui o histórico e o que foi digitado são apagados. Com
/// `copias`, também as cópias de páginas (deixa a próxima abertura mais lenta: só ao entrar).
unsafe fn apagar_rastro(core: &ICoreWebView2, copias: bool) -> windows::core::Result<()> {
    let mut tipos = COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY | COREWEBVIEW2_BROWSING_DATA_KINDS_GENERAL_AUTOFILL | COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE;
    if copias {
        tipos |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE;
    }
    core.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile2>()?.ClearBrowsingData(
        tipos,
        &ClearBrowsingDataCompletedHandler::create(Box::new(|_| Ok(()))),
    )
}

/// Muito site guarda o login num cookie que some ao fechar. Aqui ele passa a valer 60 dias.
unsafe fn manter_logins(m: &ICoreWebView2CookieManager, e: Arc<Estado>) -> windows::core::Result<()> {
    let m2 = m.clone();
    m.GetCookies(
        PCWSTR::null(),
        &GetCookiesCompletedHandler::create(Box::new(move |_, lista| {
            let Some(lista) = lista else { return Ok(()) };
            let mut nomes = Vec::new();
            let mut n = 0;
            lista.Count(&mut n)?;
            let validade = (crate::db::agora_ms() / 1000 + 60 * 24 * 3600) as f64;
            for i in 0..n {
                let c = lista.GetValueAtIndex(i)?;
                nomes.push((texto(|p| c.Domain(p)), texto(|p| c.Name(p))));
                let mut sessao = Default::default();
                c.IsSession(&mut sessao)?;
                if sessao.as_bool() {
                    c.SetExpires(validade)?;
                    let _ = m2.AddOrUpdateCookie(&c); // o que o WebView2 não aceitar fica como estava
                }
            }
            for (id, entrou) in logins::pelos_cookies(&nomes) {
                let _ = logins::marcar(&e, id, entrou);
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
    let titulo = if titulo.is_empty() { "Assistir".into() } else { format!("📺 {titulo}") };
    abrir(e, urls, titulo, anime);
}

fn abrir(e: &Arc<Estado>, urls: Vec<String>, titulo: String, anime: Option<i64>) {
    let e = e.clone();
    tauri::async_runtime::spawn(async move {
        e.protecao.esperar().await;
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

/// Aba Login: abre a página de entrar do serviço (ou a inicial, se já entrou).
pub fn entrar(e: &Arc<Estado>, s: &'static logins::Servico) {
    let ja = logins::entrou(e, s.id) == Some(true);
    abrir(e, vec![if ja { s.casa } else { s.entrar }.to_owned()], format!("🔑 {}", s.nome), None);
}

/// Enquanto a janela está aberta: guarda os logins e mede a qualidade do vídeo.
async fn acompanhar(e: &Arc<Estado>, j: &Janela, anime: Option<i64>, url: &str) {
    let host = protecao::host_de(url);
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let pagina = Url::parse(url).ok().and_then(|u| u.path_segments()?.rfind(|p| !p.is_empty()).map(str::to_owned)).unwrap_or_default();
    let mut antes = None;
    // Quem já estava dentro quando a janela abriu: não precisa limpar de novo.
    let mut dentro: HashSet<&str> = logins::SERVICOS.iter().map(|s| s.id).filter(|id| logins::entrou(e, id) == Some(true)).collect();
    let (mut maior, mut legenda) = (0, None);
    loop {
        let servico = logins::do_dominio(&j.trava.site()); // o JustWatch pula pra um serviço
        // Na conta, confere mais vezes: a pessoa entra e já fecha a janela.
        espera(if servico.is_some() { 2_000 } else { 5_000 }).await;
        if !j.aberta() {
            return;
        }
        let e2 = e.clone();
        let _ = j.w.with_webview(|v| unsafe {
            let _ = v.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_2>()?.CookieManager()).and_then(|m| manter_logins(&m, e2));
        });
        if let Some(s) = servico {
            // Só vale se der a mesma resposta duas vezes: no meio do caminho a página engana.
            let agora = j.js(logins::OLHAR).await.as_bool();
            if let (Some(entrou), true) = (agora, agora == antes) {
                let _ = logins::marcar(e, s.id, entrou);
            }
            antes = agora;
            // Acabou de entrar: o endereço usado pra isso não fica no disco.
            if logins::entrou(e, s.id) == Some(true) && dentro.insert(s.id) {
                let _ = j.w.with_webview(|v| unsafe {
                    let _ = v.controller().CoreWebView2().and_then(|c| apagar_rastro(&c, true));
                });
            }
        }
        let Some(anime) = anime else { continue };
        let a = sites::arredondar(j.js("window.__centralAltura ? window.__centralAltura() : 0").await.as_i64().unwrap_or(0));
        if a > maior && sites::medir(&e.db, host, anime, a).is_ok() {
            maior = a;
        }
        // A pessoa pode ter ido pra outro anime nesta mesma janela: a legenda é do que estiver na tela.
        let no_anime = pagina.len() > 2 && j.js("location.pathname").await.as_str().is_some_and(|p| p.contains(&pagina));
        let l = if no_anime { legenda_vista(j).await } else { None };
        if l > legenda && sites::anotar_legenda(&e.db, host, anime, l).is_ok() {
            legenda = l;
        }
    }
}

/// O player tem legenda em português? None = ainda não mostrou legenda nenhuma.
async fn legenda_vista(j: &Janela) -> Option<bool> {
    let l = j.js("window.__centralLegenda ? window.__centralLegenda() : null").await;
    if l["pt"] == true {
        Some(true)
    } else {
        l["outras"].as_i64().filter(|n| *n > 0).map(|_| false)
    }
}

/// Da página do anime pro primeiro episódio, quando ela ainda não tem player.
const EPISODIO: &str = r#"(function(){
  var aqui = location.href.split('#')[0], parte = location.pathname.split('/').filter(Boolean).pop() || '';
  var l = [].slice.call(document.links).map(function(a){ return a.href.split('#')[0]; }).filter(function(u){
    try { u = new URL(u); } catch(e) { return false; }
    return u.host === location.host && u.href !== aqui && !/together|2gether/i.test(u.pathname) && /\/watch\/|\/assistir\/|epis[oó]d[a-z]*[-\/]0*1(\D|$)|\/ep[-\/]?0*1(\D|$)|[?&]ep=/i.test(u.pathname + u.search);
  });
  return l.filter(function(u){ return parte && u.indexOf(parte) >= 0; })[0] || null;
})()"#;

/// Abre o anime escondido e sem som só pra ver, no player, as legendas e a qualidade.
pub async fn ver_legenda(e: &Arc<Estado>, url: &str, anime: i64) -> Value {
    let nada = json!({ "pt": null, "altura": 0 });
    let site = protecao::site_de(url);
    if !sites::ler(&e.db).iter().any(|s| protecao::site_de(s["home"].as_str().unwrap_or("")) == site) || crate::navegador::eh_oficial(url) {
        return nada;
    }
    e.protecao.esperar().await;
    // Um por vez: vários players juntos não carregam a tempo.
    let _lugar = VENDO.acquire().await;
    if e.app.get_webview_window("principal").is_none() {
        return nada; // fechou o app enquanto esperava a vez
    }
    let trava = Trava { invisivel: true, player: true, ..Default::default() };
    let Ok(j) = Janela::com(e, "Busca", trava).await.inspect_err(|x| eprintln!("ver a legenda: {x}")) else { return nada };
    let host = protecao::host_de(url);
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let (mut pt, mut altura, mut sobra) = (None, 0, 4);
    if j.carregar(url, Duration::from_secs(20)).await {
        let mut foi = false;
        for n in 0..32 {
            espera(1000).await;
            if !j.aberta() {
                break;
            }
            altura = altura.max(sites::arredondar(j.js("window.__centralAltura ? window.__centralAltura() : 0").await.as_i64().unwrap_or(0)));
            pt = pt.max(legenda_vista(&j).await);
            if pt.is_some() && altura > 0 {
                // Com português já está respondido; sem, o player pode estar acabando de montar a lista.
                sobra -= 1;
                if pt == Some(true) || sobra == 0 {
                    break;
                }
            }
            if n >= 4 && !foi && pt.is_none() && altura == 0 {
                if let Some(u) = j.js(EPISODIO).await.as_str().filter(|u| protecao::site_de(u) == site) {
                    foi = true;
                    let _ = j.ir(u);
                }
            }
        }
    }
    let terminou = j.aberta();
    let _ = j.w.destroy();
    if !terminou {
        return nada; // fechou o app no meio
    }
    if altura > 0 {
        let _ = sites::medir(&e.db, host, anime, altura).inspect_err(|x| eprintln!("guardar a qualidade: {x}"));
    }
    // Sem resposta também anota, pra não abrir tudo de novo a cada vez que olhar a ficha.
    let _ = sites::anotar_legenda(&e.db, host, anime, pt).inspect_err(|x| eprintln!("guardar a legenda: {x}"));
    json!({ "pt": pt, "altura": altura })
}

// ---- Procurar nos sites ----

static CACHE: LazyLock<Mutex<HashMap<String, (Instant, Value)>>> = LazyLock::new(Default::default);

/// Um site por vez descobrindo a busca, e quem está nisso agora (a tela mostra).
static VEZ: LazyLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = LazyLock::new(Default::default);
static DESCOBRINDO: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

pub fn descobrindo(id: &str) -> bool {
    DESCOBRINDO.lock().unwrap().contains(id)
}
/// Marca o site enquanto existir; some sozinha, mesmo se parar no meio.
struct Marca(String);
impl Marca {
    fn nova(id: &str) -> Self {
        DESCOBRINDO.lock().unwrap().insert(id.to_owned());
        Self(id.to_owned())
    }
}
impl Drop for Marca {
    fn drop(&mut self) {
        DESCOBRINDO.lock().unwrap().remove(&self.0);
    }
}
/// Muita janela junta engasga o PC e nenhuma abre a tempo.
static VENDO: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
static FILA: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
/// Uma janela escondida em branco: sem ela o navegador desliga e liga do zero a cada busca (uns 5 s).
/// Fecha junto com o app, como as outras "busca-".
static LIGADA: tokio::sync::Mutex<String> = tokio::sync::Mutex::const_new(String::new());
async fn manter_ligado(e: &Arc<Estado>) {
    let mut nome = LIGADA.lock().await;
    if e.app.get_webview_window(&nome).is_none() && e.app.get_webview_window("principal").is_some() {
        if let Ok(j) = Janela::nova(e, "Busca", true).await {
            *nome = j.w.label().to_owned();
        }
    }
}
fn urls_de(modelo: &str, termos: &[String]) -> Vec<String> {
    termos.iter().map(|t| modelo.replace("{q}", &percent_encoding::utf8_percent_encode(t, percent_encoding::NON_ALPHANUMERIC).to_string())).collect()
}

/// Abre a busca do site numa janela invisível e lê os títulos que apareceram.
/// Não achou e ainda não sei como o site pesquisa? Descobre e procura de novo.
/// Devolve { status: achou | nada | erro, itens, site }.
pub async fn buscar_no_site(e: &Arc<Estado>, urls: Vec<String>, nomes: Vec<String>, id: &str, termos: Vec<String>) -> Value {
    let modelo = |s: &Value| s["busca"].as_str().unwrap_or("").to_owned();
    // A tela pode estar com o endereço antigo: vale o que está guardado.
    let site = sites::um(&e.db, id).filter(|_| !termos.is_empty());
    // Pede pra provar que é uma pessoa: não adianta esperar. Volta a tentar quando for hora de conferir.
    if let Some(s) = site.as_ref().filter(|s| s["humano"] == true && !sites::falta_descobrir(s)) {
        return json!({ "status": "erro", "itens": [], "site": s });
    }
    let urls = site.as_ref().map_or(urls, |s| urls_de(&modelo(s), &termos));
    let chave = json!([urls, nomes]).to_string();
    if let Some((quando, r)) = CACHE.lock().unwrap().get(&chave) {
        if quando.elapsed() < Duration::from_secs(600) {
            return r.clone();
        }
    }
    e.protecao.esperar().await;
    manter_ligado(e).await;
    let _lugar = FILA.acquire().await;
    let j = match Janela::nova(e, "Busca", true).await {
        Ok(j) => j,
        Err(x) => {
            eprintln!("busca: {x}");
            return json!({ "status": "erro", "itens": [] });
        }
    };
    let demora = |s: Option<&Value>| s.and_then(|s| s["demora"].as_u64()).unwrap_or(2) as usize;
    let mut r = procurar(&j, &urls, &nomes, demora(site.as_ref())).await;
    if let Some(s) = site {
        let antes = modelo(&s);
        if r["status"] != "achou" && sites::falta_descobrir(&s) {
            if s["busca_ok"].is_null() {
                descobrir(e, &j, id).await; // nunca conferido: espera, pra já responder certo
            } else {
                let (e, id) = (e.clone(), id.to_owned());
                tauri::async_runtime::spawn(async move { descobrir_em(&e, &id).await });
            }
        }
        let agora = sites::um(&e.db, id).unwrap_or(s);
        if modelo(&agora) != antes && r["status"] != "achou" {
            r = procurar(&j, &urls_de(&modelo(&agora), &termos), &nomes, demora(Some(&agora))).await;
        }
        r["site"] = json!({ "busca": agora["busca"], "busca_ok": agora["busca_ok"], "idioma": agora["idioma"], "humano": agora["humano"], "busca_em": agora["busca_em"] });
    }
    let _ = j.w.destroy();
    if r["status"] == "achou" {
        CACHE.lock().unwrap().insert(chave, (Instant::now(), r.clone()));
    }
    r
}

/// `demora`: quantas olhadas o site levou pra mostrar os resultados quando o app o conheceu.
async fn procurar(j: &Janela, urls: &[String], nomes: &[String], demora: usize) -> Value {
    let mut leu = false;
    for (n, u) in urls.iter().enumerate() {
        if !j.carregar(u, Duration::from_secs(if n == 0 { 25 } else { 15 })).await {
            continue;
        }
        // Olha pelo menos o tempo que o site costuma levar, e mais um pouco se a página ainda está carregando.
        for olhada in 0..10 {
            let p = j.js(sites::LER_ANIMES).await;
            let itens = sites::filtrar(&sites::do_site(&p, &j.trava.site()), nomes);
            if !itens.is_empty() {
                return json!({ "status": "achou", "itens": itens });
            }
            leu |= p["texto"].as_i64().unwrap_or(0) > 200;
            if olhada >= demora + 2 && p["pronta"] == true {
                break;
            }
            espera(700).await;
        }
    }
    // "nada" só quando a página abriu de verdade; bloqueio ou queda vira "erro".
    json!({ "status": if leu { "nada" } else { "erro" }, "itens": [] })
}

// ---- Descobrir como o site pesquisa ----

/// Site novo, ou guardado de antes disto existir: descobre sem ninguém pedir, um de cada vez.
pub async fn descobrir_novos(e: &Arc<Estado>) {
    e.protecao.esperar().await;
    for s in sites::ler(&e.db).iter().filter(|s| sites::nunca_conferido(s)) {
        descobrir_em(e, s["id"].as_str().unwrap_or("")).await;
    }
    for s in sites::ler(&e.db).iter().filter(|s| sites::sem_idioma(s)) {
        if e.app.get_webview_window("principal").is_none() {
            return;
        }
        let id = s["id"].as_str().unwrap_or("");
        let vez = VEZ.lock().unwrap().entry(id.to_owned()).or_default().clone();
        let _minha_vez = vez.lock().await;
        let i = idioma(e, s["home"].as_str().unwrap_or("")).await;
        let _ = sites::guardar_idioma(&e.db, id, &i).inspect_err(|x| eprintln!("guardar o idioma: {x}"));
    }
}
async fn descobrir_em(e: &Arc<Estado>, id: &str) {
    if e.app.get_webview_window("principal").is_none() {
        return; // fechou o app: não segura ele aberto
    }
    match Janela::nova(e, "Busca", true).await {
        Ok(j) => {
            descobrir(e, &j, id).await;
            let _ = j.w.destroy();
        }
        Err(x) => eprintln!("descobrir a busca: {x}"),
    }
}

async fn descobrir(e: &Arc<Estado>, j: &Janela, id: &str) {
    let vez = VEZ.lock().unwrap().entry(id.to_owned()).or_default().clone();
    let _minha_vez = vez.lock().await;
    // Outra janela pode ter acabado de descobrir enquanto esta esperava.
    let Some(s) = sites::um(&e.db, id).filter(sites::falta_descobrir) else { return };
    let _marca = Marca::nova(id);
    let atual = s["busca"].as_str().unwrap_or("");
    // Fechou o app ou o site está fora do ar: não anota nada, tenta na próxima.
    let home = s["home"].as_str().unwrap_or("");
    let Some(mut achado) = achar_modelo(j, home, atual).await else {
        if j.aberta() {
            let _ = sites::nao_abriu(&e.db, id).inspect_err(|x| eprintln!("guardar a busca: {x}"));
        }
        return;
    };
    if !achado.humano {
        achado.idioma = idioma(e, home).await;
    }
    if !j.aberta() {
        return;
    }
    if let Err(x) = sites::aprender(&e.db, id, atual, &achado) {
        eprintln!("guardar a busca: {x}");
    }
}

/// None: o site não abriu.
async fn achar_modelo(j: &Janela, home: &str, atual: &str) -> Option<sites::Achado> {
    let ate = Instant::now() + Duration::from_secs(90);
    let site = protecao::site_de(home);
    let (mut testados, mut demora) = (HashSet::new(), 0);
    let achou = |m: &str, demora| Some(sites::Achado { modelo: Some(m.to_owned()), certo: true, demora, ..Default::default() });
    let mut primeira = testar(j, atual, &mut testados, &mut demora).await;
    if primeira == Resposta::NaoAbriu {
        testados.clear();
        primeira = testar(j, atual, &mut testados, &mut demora).await;
    }
    if primeira == Resposta::Certa {
        return achou(atual, demora);
    }
    if !abrir_inicio(j, home).await {
        let humano = j.js(busca::HUMANO).await == true;
        return humano.then(|| sites::Achado { humano, ..Default::default() });
    }
    let textos = |v: Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|p| Some(p.as_str()?.to_owned())).collect() };
    let pistas = textos(j.js(busca::PISTAS).await);
    let listas = busca::das_listas(&textos(j.js(busca::LINKS).await), &site);
    let mut quase = None; // pista do próprio site que trouxe Naruto, mas sem dar pra ter certeza
    for p in pistas.iter().filter(|p| busca::valido(p, &site)).take(4) {
        if Instant::now() > ate {
            break;
        }
        match testar(j, p, &mut testados, &mut demora).await {
            Resposta::Certa => return achou(p, demora),
            Resposta::Talvez => quase = quase.or(Some(p.clone())),
            Resposta::Nao | Resposta::NaoAbriu => {}
        }
    }
    // Digita no campo e vê pra onde o site vai.
    if Instant::now() < ate && abrir_inicio(j, home).await && j.js(busca::DIGITAR).await == true {
        for _ in 0..12 {
            espera(400).await;
            let aqui = j.js("location.href").await;
            let Some(m) = aqui.as_str().and_then(|u| busca::modelo_do_link(u, Some(busca::SONDAS[0]))) else { continue };
            if busca::valido(&m, &site) && testar(j, &m, &mut testados, &mut demora).await == Resposta::Certa {
                return achou(&m, demora);
            }
            break;
        }
    }
    // A lista de animes do próprio site, os endereços mais comuns, e o que sobrar da lista.
    let base = home.trim_end_matches('/');
    let (antes, depois) = listas.split_at(listas.len().min(2));
    for m in antes.iter().cloned().chain(busca::PALPITES.map(|p| format!("{base}{p}"))).chain(depois.iter().cloned()) {
        if Instant::now() > ate || !j.aberta() {
            break;
        }
        if testar(j, &m, &mut testados, &mut demora).await == Resposta::Certa {
            return achou(&m, demora);
        }
    }
    // O endereço de sempre nem carregou: é lentidão, não prova que ele parou de funcionar.
    if primeira == Resposta::NaoAbriu {
        return None;
    }
    // O palpite do próprio site é melhor que o endereço padrão, mas não que o link que a pessoa colou.
    Some(sites::Achado { modelo: quase.filter(|_| atual.ends_with("/?s={q}")), demora, ..Default::default() })
}

/// Site de fora costuma traduzir só os botões pro idioma do navegador. Pedindo em inglês,
/// só continua em português quem é brasileiro mesmo.
/// Numa janela anônima, senão o site lembra do idioma das outras visitas.
async fn idioma(e: &Arc<Estado>, home: &str) -> String {
    let j = match Janela::anonima(e).await {
        Ok(j) => j,
        Err(x) => {
            eprintln!("idioma do site: {x}");
            return String::new();
        }
    };
    let abriu = j.pedir_em_ingles().await && abrir_inicio(&j, home).await;
    let i = if abriu { j.js(busca::IDIOMA).await } else { Value::Null };
    let _ = j.w.destroy();
    i.as_str().filter(|i| i.len() == 2 && i.chars().all(|c| c.is_ascii_lowercase())).unwrap_or("").to_owned()
}
async fn abrir_inicio(j: &Janela, home: &str) -> bool {
    if !j.carregar(home, Duration::from_secs(15)).await {
        return false;
    }
    // Deixa a página montar; tem site que passa por outro endereço antes.
    for _ in 0..5 {
        espera(1200).await;
        if j.js(busca::ABRIU).await == true {
            return true;
        }
    }
    false
}

#[derive(PartialEq)]
enum Resposta {
    Certa,
    Talvez,
    Nao,
    NaoAbriu,
}
async fn testar(j: &Janela, modelo: &str, testados: &mut HashSet<String>, demora: &mut u64) -> Resposta {
    if !modelo.contains("{q}") || !testados.insert(modelo.to_owned()) {
        return Resposta::Nao;
    }
    let mut paginas = Vec::new();
    *demora = 0;
    for (n, (sonda, url)) in busca::SONDAS.iter().zip(urls_de(modelo, &busca::SONDAS.map(str::to_owned))).enumerate() {
        // Um acerto só pode ser sorte: tira a dúvida com mais dois animes.
        if n == 2 && busca::acertos(&paginas) != 1 {
            break;
        }
        // Sem as duas páginas não dá pra comparar.
        if !j.carregar(&url, Duration::from_secs(if paginas.is_empty() { 20 } else { 10 })).await {
            if cfg!(debug_assertions) {
                eprintln!("busca testada: {url} nao abriu a tempo");
            }
            return Resposta::NaoAbriu;
        }
        let mut itens = Vec::new();
        for olhada in 0..8 {
            itens = sites::do_site(&j.js(sites::LER_ANIMES).await, &j.trava.site());
            if !sites::filtrar(&itens, &[(*sonda).to_owned()]).is_empty() {
                *demora = olhada.max(*demora);
                break;
            }
            espera(700).await;
        }
        paginas.push(itens);
    }
    if cfg!(debug_assertions) {
        eprintln!("busca testada: {modelo} -> {:?}", paginas.iter().map(|p| (p.len(), busca::SONDAS.map(|n| sites::filtrar(p, &[n.to_owned()]).len()))).collect::<Vec<_>>());
    }
    if busca::acertos(&paginas) >= 2 {
        Resposta::Certa
    } else if !sites::filtrar(&paginas[0], &[busca::SONDAS[0].to_owned()]).is_empty() {
        Resposta::Talvez
    } else {
        Resposta::Nao
    }
}
