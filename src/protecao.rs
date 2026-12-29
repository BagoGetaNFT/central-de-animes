//! Decide o que é anúncio/vírus e pra onde uma janela de assistir pode ir.
//!  - Listas públicas (EasyList, uBlock, AdGuard português e URLhaus), renovadas todo dia.
//!  - A janela só anda dentro do próprio site. Qualquer outro destino é negado.
use crate::anilist::HTTP;
use adblock::{lists::{FilterSet, ParseOptions}, request::Request, Engine};
use regex::Regex;
use std::{
    path::PathBuf,
    sync::{Arc, LazyLock, RwLock},
    time::{Duration, SystemTime},
};
use url::Url;

const BASE: &str = "https://raw.githubusercontent.com/ghostery/adblocker/master/packages/adblocker/assets/";
const LISTAS: [&str; 17] = [
    "easylist/easylist.txt",
    "easylist/easyprivacy.txt",
    "peter-lowe/serverlist.txt",
    "ublock-origin/badware.txt",
    "ublock-origin/filters-2020.txt",
    "ublock-origin/filters-2021.txt",
    "ublock-origin/filters-2022.txt",
    "ublock-origin/filters-2023.txt",
    "ublock-origin/filters-2024.txt",
    "ublock-origin/filters.txt",
    "ublock-origin/quick-fixes.txt",
    "ublock-origin/resource-abuse.txt",
    "ublock-origin/unbreak.txt",
    "ublock-origin/privacy.txt",
    "ublock-origin/annoyances-others.txt",
    "https://filters.adtidy.org/extension/ublock/filters/9.txt", // AdGuard espanhol/português
    "https://malware-filter.gitlab.io/malware-filter/urlhaus-filter-agh-online.txt", // sites espalhando vírus agora
];
const UM_DIA: Duration = Duration::from_secs(24 * 3600);

// Vale mesmo sem as listas (1º uso sem internet, por exemplo).
const ANUNCIOS: &str = "doubleclick.net googlesyndication.com googleadservices.com adservice.google.com \
google-analytics.com googletagmanager.com googletagservices.com analytics.google.com amazon-adsystem.com \
adnxs.com rubiconproject.com pubmatic.com openx.net criteo.com criteo.net taboola.com outbrain.com \
revcontent.com mgid.com popads.net popcash.net popmyads.com poptm.com clickadu.com adcash.com \
propellerads.com propellerclick.com propu.sh propellerpops.com onclickalgo.com onclickmax.com \
onclicksuper.com onclickperformance.com hilltopads.com hilltopads.net adsterra.com adsterra.net \
adskeeper.com exoclick.com exosrv.com juicyads.com trafficjunky.com trafficjunky.net admaven.com \
ad-maven.com bidvertiser.com galaksion.com adprovider.net a-ads.com coinzilla.com mediago.io \
clickaine.com pushwhy.com pushpro.net pushnest.com pushengage.com onesignal.com \
push.services.mozilla.com histats.com quantserve.com scorecardresearch.com moatads.com yandex.ru \
zedo.com adroll.com sharethrough.com teads.tv smartadserver.com contentabc.com luckyforbet.com \
highperformanceformat.com effectivecpmgate.com displaycontentnetwork.com vidcrunch.com aclwebsvc.com \
runative-syndicate.com";

#[derive(Clone)]
pub struct Protecao {
    motor: Arc<RwLock<Option<Engine>>>,
    arquivo: PathBuf,
}

impl Protecao {
    pub fn nova(arquivo: PathBuf) -> Self {
        let motor = std::fs::read(&arquivo).ok().and_then(|b| {
            let mut m = Engine::default();
            m.deserialize(&b).ok().map(|_| m) // de outra versão do motor: baixa de novo
        });
        Self { motor: Arc::new(RwLock::new(motor)), arquivo }
    }

    fn vencida(&self) -> bool {
        let feito = std::fs::metadata(&self.arquivo).and_then(|m| m.modified()).ok();
        !self.pronta() || feito.is_none_or(|t| SystemTime::now().duration_since(t).unwrap_or_default() > UM_DIA)
    }

    async fn baixar(&self) -> Result<(), String> {
        let mut textos = Vec::new();
        for l in LISTAS {
            let url = if l.starts_with("https:") { l.to_owned() } else { format!("{BASE}{l}") };
            let r = HTTP.get(&url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
            textos.push(r.text().await.map_err(|e| e.to_string())?);
        }
        let (motor, bytes) = tauri::async_runtime::spawn_blocking(move || {
            let mut f = FilterSet::new(false);
            for t in textos {
                f.add_filter_list(t, ParseOptions::default());
            }
            let m = Engine::new_with_filter_set(f);
            let b = m.serialize();
            (m, b)
        })
        .await
        .map_err(|e| e.to_string())?;
        *self.motor.write().unwrap() = Some(motor);
        let tmp = self.arquivo.with_extension("tmp");
        std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, &self.arquivo)).map_err(|e| e.to_string())
    }

    /// Chamar uma vez ao abrir o app.
    pub fn manter_atualizada(&self) {
        let p = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let mut espera = 3600;
                if p.vencida() {
                    if let Err(e) = p.baixar().await {
                        eprintln!("listas de bloqueio: {e}");
                        espera = 60;
                    }
                }
                tokio::time::sleep(Duration::from_secs(espera)).await;
            }
        });
    }

    pub fn pronta(&self) -> bool {
        self.motor.read().unwrap().is_some()
    }
    /// Espera as listas no 1º uso, sem travar se a internet estiver ruim.
    pub async fn esperar(&self) {
        for _ in 0..150 {
            if self.pronta() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    pub fn eh_anuncio(&self, url: &str, tipo: &str, origem: &str) -> bool {
        let host = host_de(url);
        // O antivírus Kaspersky se liga às páginas por este endereço.
        if host.is_empty() || host.ends_with(".kaspersky-labs.com") {
            return false;
        }
        if ANUNCIOS.split_whitespace().any(|h| host == h || host.strip_suffix(h).is_some_and(|r| r.ends_with('.'))) {
            return true;
        }
        let m = self.motor.read().unwrap();
        match (m.as_ref(), Request::new(url, origem, tipo, "GET")) {
            (Some(m), Ok(r)) => m.check_network_request(&r).should_block(),
            _ => false,
        }
    }

    /// CSS que esconde os espaços de anúncio que sobram na página.
    pub fn css(&self, url: &str) -> String {
        let m = self.motor.read().unwrap();
        let Some(m) = m.as_ref() else { return String::new() };
        // Uma regra por seletor: se um for inválido, os outros continuam valendo.
        m.url_cosmetic_resources(url).hide_selectors.iter().map(|s| format!("{s}{{display:none!important}}\n")).collect()
    }
}

pub fn host_de(url: &str) -> String {
    Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_lowercase)).unwrap_or_default()
}
/// "www.site.com" e "cdn.site.com" -> "site.com". IP e localhost ficam como estão.
pub fn site_de(url: &str) -> String {
    let h = host_de(url);
    if h.parse::<std::net::IpAddr>().is_ok() || !h.contains('.') {
        return h;
    }
    psl::domain_str(&h).map(str::to_owned).unwrap_or(h)
}
fn web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// Telas de "Entrar com Google/Discord/Facebook": únicas páginas de fora permitidas.
pub fn eh_login(url: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^https://(accounts\.google\.com/|discord\.com/(oauth2|login|api/oauth2)|(www|m)\.facebook\.com/(login|dialog|v\d))").unwrap()
    });
    R.is_match(url)
}
/// Mesmo site, ou domínios do mesmo serviço (a Prime Video entra pela Amazon e volta).
pub fn mesmo_site(a: &str, b: &str) -> bool {
    let servico = |d| crate::logins::do_dominio(d).map(|s| s.id);
    a == b || (servico(a).is_some() && servico(a) == servico(b))
}
pub fn pode_ir(destino: &str, site: &str) -> bool {
    web(destino) && (mesmo_site(&site_de(destino), site) || eh_login(destino))
}
/// O site mudou de endereço (animes.to -> animes.cc)? Só vale se o nome continua o mesmo.
pub fn mudou_de_endereco(destino: &str, site: &str) -> bool {
    let nome = |d: &str| d.split('.').next().unwrap_or("").chars().filter(char::is_ascii_alphabetic).collect::<String>().to_lowercase();
    let (a, b) = (nome(site), nome(&site_de(destino)));
    // Serviço com conta não troca de endereço: netflix.xyz é golpe.
    crate::logins::do_dominio(site).is_none() && crate::logins::do_dominio(&site_de(destino)).is_none() && web(destino) && a.len() >= 5 && b.len() >= 5 && (a.contains(&b) || b.contains(&a))
}
