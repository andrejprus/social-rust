//! Asks a page what it is called. Off unless switched on, and then never anywhere inside this
//! network: every address, and every address it is sent on to, is checked and then used as
//! checked. Nothing of the author goes with the request.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use laravel::http::client::{self, reqwest};
use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::storage;
use laravel::stream::StreamExt;
use laravel::time::{Timestamp, ToSpan};
use scraper::{Html, Selector};

use super::links;
use crate::config::posts::PostsConfig;
use crate::domain::media;
use crate::domain::shared::{self, Source};
use crate::models::{LinkCard, LinkStatus, MEDIA_DISK};

const MAX_REDIRECTS: usize = 3;
const MAX_PAGE: usize = 512 * 1024;
const MAX_PICTURE: usize = 2 * 1024 * 1024;
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
const AGENT: &str = "LinkPreview/1.0";
/// After this many days a description is asked for again.
const STALE_DAYS: i64 = 30;

/// Whether an address of the internet at large may be asked. Everything private, local,
/// reserved or translated into those is refused.
pub fn allowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => allowed_v4(ip),
        IpAddr::V6(ip) => allowed_v6(ip),
    }
}

fn allowed_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let reserved = a == 0
        || a >= 224
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation()
        // Shared by carriers, benchmarking and protocol assignments.
        || (a == 100 && (64..128).contains(&b))
        || (a == 198 && (18..20).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 88 && c == 99);

    !reserved
}

/// Only global unicast, and of it none that carries another address inside.
fn allowed_v6(ip: Ipv6Addr) -> bool {
    let [first, second, ..] = ip.segments();
    let global = first & 0xe000 == 0x2000;
    let special = (first == 0x2001 && (second < 0x0200 || second == 0x0db8)) || first == 0x2002;

    global && !special
}

/// An address that may be asked: the web's two ports and nothing else.
pub fn checked(url: &str) -> Option<reqwest::Url> {
    let url = links::web(url)?;
    let port = url.port_or_known_default()?;

    matches!(port, 80 | 443).then_some(url)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// Not an address that may be asked.
    Unsafe,
    Network,
    /// The site says no.
    Forbidden,
}

/// The one address a name is used with. All it resolves to must be allowed, and the request is
/// pinned to it, so that a second look-up cannot point elsewhere.
async fn resolve(url: &reqwest::Url) -> Result<(String, SocketAddr), Failure> {
    let host = url.host_str().ok_or(Failure::Unsafe)?;
    let port = url.port_or_known_default().ok_or(Failure::Unsafe)?;
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let found: Vec<SocketAddr> = match bare.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => tokio::net::lookup_host((bare, port))
            .await
            .map_err(|_| Failure::Network)?
            .collect(),
    };
    if found.iter().any(|address| !allowed_ip(address.ip())) {
        return Err(Failure::Unsafe);
    }

    found
        .first()
        .map(|address| (host.to_owned(), *address))
        .ok_or(Failure::Network)
}

struct Got {
    url: reqwest::Url,
    kind: String,
    refused: bool,
    body: Vec<u8>,
    /// There was more than was read.
    cut: bool,
}

/// Follows redirects by hand, checking each, and reads no more than `max` bytes.
async fn get(mut url: reqwest::Url, accept: &str, max: usize) -> Result<Got, Failure> {
    for _ in 0..=MAX_REDIRECTS {
        let (host, address) = resolve(&url).await?;
        let response = client::get(url.as_str())
            .header("user-agent", AGENT)
            .header("accept", accept)
            .timeout(5.seconds())
            .configure_transport(move |transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    // A proxy would look the name up itself.
                    .no_proxy()
                    .resolve(&host, address)
            })
            .stream()
            .await
            .map_err(|_| Failure::Network)?;
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            let location = response.header("location").ok_or(Failure::Network)?;
            let next = url.join(location).map_err(|_| Failure::Unsafe)?;
            url = checked(next.as_str()).ok_or(Failure::Unsafe)?;
            continue;
        }
        if matches!(status, 401 | 403 | 410 | 451) {
            return Err(Failure::Forbidden);
        }
        if !(200..300).contains(&status) {
            return Err(Failure::Network);
        }
        let kind = response.header("content-type").unwrap_or_default().to_ascii_lowercase();
        let refused = response
            .header("x-robots-tag")
            .is_some_and(|value| value.to_ascii_lowercase().contains("nosnippet"));
        let mut chunks = response.chunks();
        let mut body = Vec::new();
        let mut cut = false;
        while let Some(chunk) = chunks.next().await {
            let chunk = chunk.map_err(|_| Failure::Network)?;
            let room = max - body.len();
            if chunk.len() > room {
                body.extend_from_slice(&chunk[..room]);
                cut = true;
                break;
            }
            body.extend_from_slice(&chunk);
        }

        return Ok(Got {
            url,
            kind,
            refused,
            body,
            cut,
        });
    }

    Err(Failure::Network)
}

/// What a page says about itself.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Described {
    pub title: Option<String>,
    pub description: Option<String>,
    pub publisher: Option<String>,
    pub lang: Option<String>,
    pub icon: Option<String>,
    pub image: Option<String>,
    /// The address it says is its own.
    pub canonical: Option<String>,
    /// It asks not to be quoted.
    pub refused: bool,
}

fn attribute(page: &Html, selector: &str, name: &str) -> Option<String> {
    let selector = Selector::parse(selector).ok()?;

    page.select(&selector)
        .filter_map(|element| element.value().attr(name))
        .map(|value| value.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|value| !value.is_empty())
}

fn short(text: Option<String>, max: usize) -> Option<String> {
    text.map(|text| text.chars().take(max).collect())
}

pub fn describe(html: &str) -> Described {
    let page = Html::parse_document(html);
    let meta = |selector: &str| attribute(&page, selector, "content");
    let heading = Selector::parse("title").ok().and_then(|selector| {
        page.select(&selector)
            .next()
            .map(|element| element.text().collect::<String>().trim().to_owned())
            .filter(|text| !text.is_empty())
    });

    Described {
        title: short(meta(r#"meta[property="og:title"]"#).or(heading), 200),
        description: short(
            meta(r#"meta[property="og:description"]"#).or_else(|| meta(r#"meta[name="description"]"#)),
            500,
        ),
        publisher: short(meta(r#"meta[property="og:site_name"]"#), 100),
        lang: short(attribute(&page, "html", "lang"), 20),
        icon: attribute(&page, r#"link[rel~="icon"]"#, "href"),
        image: meta(r#"meta[property="og:image"]"#),
        canonical: attribute(&page, r#"link[rel~="canonical"]"#, "href").or_else(|| meta(r#"meta[property="og:url"]"#)),
        refused: meta(r#"meta[name="robots"]"#).is_some_and(|value| value.to_ascii_lowercase().contains("nosnippet")),
    }
}

/// What became of a picture a page names.
enum Picture {
    Kept(String),
    /// The page names none that can be kept.
    Absent,
    /// It could not be asked for: whatever was kept before stays.
    Unreachable,
}

impl Picture {
    fn over(self, before: Option<String>) -> Option<String> {
        match self {
            Self::Kept(path) => Some(path),
            Self::Absent => None,
            Self::Unreachable => before,
        }
    }
}

/// Fetches a picture the page names, writes it anew and keeps it here.
async fn keep(base: &reqwest::Url, address: Option<String>) -> laravel::Result<Picture> {
    let Some(url) = address
        .and_then(|address| base.join(&address).ok())
        .and_then(|url| checked(url.as_str()))
    else {
        return Ok(Picture::Absent);
    };
    let got = tokio::time::timeout(TIMEOUT, get(url, "image/png,image/jpeg,image/webp", MAX_PICTURE)).await;
    let got = match got.unwrap_or(Err(Failure::Network)) {
        Ok(got) => got,
        Err(Failure::Network) => return Ok(Picture::Unreachable),
        Err(_) => return Ok(Picture::Absent),
    };
    if got.cut || !got.kind.starts_with("image/") {
        return Ok(Picture::Absent);
    }
    let encoded = tokio::task::spawn_blocking(move || media::reencode(&got.body))
        .await
        .map_err(std::io::Error::other)?;
    let Some(encoded) = encoded else {
        return Ok(Picture::Absent);
    };
    let path = format!("card-{}.{}", laravel::str::random(24), encoded.extension);
    storage::disk(MEDIA_DISK)?.put(&path, encoded.bytes).await?;

    Ok(Picture::Kept(path))
}

/// The address a page declares as its own, taken only where it names the same host: a page
/// must not be able to pass itself off as another site's. Nothing is asked of it.
pub fn declared(base: &reqwest::Url, address: Option<&str>) -> Option<String> {
    let url = base.join(address?).ok()?;
    let host = |url: &reqwest::Url| url.host_str().map(|host| host.trim_start_matches("www.").to_owned());

    links::web(url.as_str())
        .filter(|url| host(url) == host(base))
        .map(|url| url.to_string())
}

/// Takes back what was kept of a page.
async fn clear(mut card: LinkCard, status: LinkStatus) -> laravel::Result<()> {
    let files: Vec<String> = [card.icon_path.clone(), card.image_path.clone()]
        .into_iter()
        .flatten()
        .collect();
    update!(card {
        status: status,
        title: None::<String>,
        description: None::<String>,
        publisher: None::<String>,
        lang: None::<String>,
        icon_path: None::<String>,
        image_path: None::<String>,
        declared_url: None::<String>,
        fetched_at: Some(laravel::now().timestamp()),
    })
    .await?;
    shared::changed(Source::Cards).await?;

    media::delete_files(files).await
}

/// Asks the page and stores what it says. A network failure keeps what was there.
pub async fn refresh(card: u64) -> laravel::Result<()> {
    if !laravel::config().section::<PostsConfig>().link_previews {
        return Ok(());
    }
    let Some(mut card) = LinkCard::find(card).await? else {
        return Ok(());
    };
    let got = match checked(&card.url) {
        Some(url) => tokio::time::timeout(TIMEOUT, get(url, "text/html", MAX_PAGE))
            .await
            .unwrap_or(Err(Failure::Network)),
        None => Err(Failure::Unsafe),
    };
    let got = match got {
        Ok(got) if got.kind.starts_with("text/html") => got,
        Err(Failure::Forbidden) => return clear(card, LinkStatus::Forbidden).await,
        _ => {
            // Keeps the old description, looked at again only after another while; a card
            // without one says it failed and waits to be asked.
            if card.status == LinkStatus::Ready {
                update!(card {
                    fetched_at: Some(laravel::now().timestamp())
                })
                .await?;
            } else {
                update!(card {
                    status: LinkStatus::Failed
                })
                .await?;
            }
            shared::changed(Source::Cards).await?;
            return Ok(());
        }
    };
    let said = describe(&String::from_utf8_lossy(&got.body));
    if got.refused || said.refused {
        return clear(card, LinkStatus::Forbidden).await;
    }
    let icon = keep(&got.url, said.icon.or_else(|| Some("/favicon.ico".to_owned()))).await?;
    let image = keep(&got.url, said.image).await?;
    let before = [card.icon_path.clone(), card.image_path.clone()];
    let icon = icon.over(card.icon_path.clone());
    let image = image.over(card.image_path.clone());
    let old: Vec<String> = before
        .into_iter()
        .flatten()
        .filter(|path| Some(path) != icon.as_ref() && Some(path) != image.as_ref())
        .collect();
    update!(card {
        status: LinkStatus::Ready,
        final_url: Some(got.url.to_string()),
        declared_url: declared(&got.url, said.canonical.as_deref()),
        title: said.title,
        description: said.description,
        publisher: said.publisher,
        lang: said.lang,
        icon_path: icon,
        image_path: image,
        fetched_at: Some(laravel::now().timestamp()),
    })
    .await?;
    shared::changed(Source::Cards).await?;

    media::delete_files(old).await
}

fn stale(fetched: Option<Timestamp>) -> bool {
    fetched.is_some_and(|at| at < laravel::now().timestamp() - (STALE_DAYS * 24).hours())
}

/// Queues the first look at a page, and another once the last one has grown old. A failure is
/// not tried again by itself.
pub(crate) async fn queue_if_due(card: &LinkCard) -> laravel::Result<()> {
    if !laravel::config().section::<PostsConfig>().link_previews {
        return Ok(());
    }
    let first = matches!(card.status, LinkStatus::Pending | LinkStatus::Manual) && card.fetched_at.is_none();
    if first || (card.status == LinkStatus::Ready && stale(card.fetched_at)) {
        queue(card).await?;
    }

    Ok(())
}

/// Asks for the page again at the author's request. `false` while previews are switched off.
pub async fn queue(card: &LinkCard) -> laravel::Result<bool> {
    if !laravel::config().section::<PostsConfig>().link_previews {
        return Ok(false);
    }
    FetchLinkCard {
        card_id: card.id,
        url_key: card.url_key.clone(),
    }
    .dispatch()
    .await?;

    Ok(true)
}

#[derive(Queueable)]
pub struct FetchLinkCard {
    pub card_id: u64,
    pub url_key: String,
}

// One at a time for one address, and a failure waits for somebody to ask again.
#[job(tries = 1, unique_for = 10.minutes())]
impl FetchLinkCard {
    fn unique_id(&self) -> String {
        self.url_key.clone()
    }

    async fn handle(self) -> laravel::Result<()> {
        refresh(self.card_id).await
    }
}
