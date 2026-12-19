//! Public link cards. Every outbound destination and redirect is checked before fetching.
use futures_util::StreamExt;
use regex::Regex;
use serde_json::{Value, json};
use std::{net::IpAddr, sync::LazyLock};
use url::{Host, Url};
use worker::{Env, Method, Request, Response, Result};

const HTML_LIMIT: usize = 512 * 1024;
const IMAGE_LIMIT: usize = 5 * 1024 * 1024;

fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(a == 0
                || a == 10
                || a == 127
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && b == 168)
                || (a == 192 && b == 0)
                || (a == 192 && b == 2)
                || (a == 198 && (b == 18 || b == 19 || (b == 51 && c == 100)))
                || (a == 203 && b == 0 && c == 113))
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            (s[0] & 0xe000) == 0x2000
                && !(s[0] == 0x2001 && (s[1] == 0xdb8 || s[1] == 0))
                && s[0] != 0x2002
        }
    }
}

fn destination(raw: &str) -> Option<Url> {
    if raw.len() > 2048 {
        return None;
    }
    let mut url = Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let Host::Domain(host) = url.host()? else {
        return None;
    };
    let host = host.trim_end_matches('.');
    if !host.contains('.')
        || [
            "localhost",
            "local",
            "internal",
            "test",
            "invalid",
            "example",
            "onion",
        ]
        .iter()
        .any(|suffix| host == *suffix || host.ends_with(&format!(".{suffix}")))
    {
        return None;
    }
    url.set_fragment(None);
    Some(url)
}

async fn read_limited(res: &mut Response, limit: usize) -> Option<Vec<u8>> {
    if res
        .headers()
        .get("Content-Length")
        .ok()
        .flatten()
        .and_then(|s| s.parse::<usize>().ok())
        .is_some_and(|n| n > limit)
    {
        return None;
    }
    let mut stream = res.stream().ok()?;
    let mut data = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.ok()?;
        if chunk.len() > limit.saturating_sub(data.len()) {
            return None;
        }
        data.extend_from_slice(&chunk);
    }
    Some(data)
}

async fn fetch_url(url: &Url, accept: &str) -> Option<Response> {
    let headers = worker::Headers::new();
    headers.set("Accept", accept).ok()?;
    let mut init = worker::RequestInit::new();
    init.with_method(Method::Get)
        .with_headers(headers)
        .with_redirect(worker::RequestRedirect::Manual);
    let req = Request::new_with_init(url.as_str(), &init).ok()?;
    worker::Fetch::Request(req).send().await.ok()
}

async fn public_dns(host: &str) -> bool {
    let mut found = false;
    for kind in ["A", "AAAA"] {
        let Ok(mut url) = Url::parse("https://cloudflare-dns.com/dns-query") else {
            return false;
        };
        url.query_pairs_mut()
            .append_pair("name", host)
            .append_pair("type", kind);
        let Some(mut response) = fetch_url(&url, "application/dns-json").await else {
            return false;
        };
        if response.status_code() != 200 {
            return false;
        }
        let Some(bytes) = read_limited(&mut response, 32 * 1024).await else {
            return false;
        };
        let Ok(dns) = serde_json::from_slice::<Value>(&bytes) else {
            return false;
        };
        if dns["Status"] != 0 {
            return false;
        }
        if let Some(answers) = dns["Answer"].as_array() {
            for answer in answers {
                if matches!(answer["type"].as_u64(), Some(1 | 28)) {
                    let Some(ip) = answer["data"]
                        .as_str()
                        .and_then(|s| s.parse::<IpAddr>().ok())
                    else {
                        return false;
                    };
                    if !public_ip(ip) {
                        return false;
                    }
                    found = true;
                }
            }
        }
    }
    found
}

async fn fetch_public(raw: &str, accept: &str) -> Option<(Url, Response)> {
    let mut url = destination(raw)?;
    for _ in 0..4 {
        if !public_dns(url.host_str()?).await {
            return None;
        }
        let response = fetch_url(&url, accept).await?;
        if matches!(response.status_code(), 301 | 302 | 303 | 307 | 308) {
            url = destination(
                url.join(&response.headers().get("Location").ok()??)
                    .ok()?
                    .as_str(),
            )?;
        } else if response.status_code() == 200 {
            return Some((url, response));
        } else {
            return None;
        }
    }
    None
}

static TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)<(meta|link)\b(?:[^>"']|"[^"]*"|'[^']*')*>"#).unwrap());
static ATTR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)([\w:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#).unwrap()
});
static TITLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<title\b[^>]*>(.*?)</title\s*>").unwrap());

fn decode(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn metadata(html: &str, base: &Url) -> Value {
    let mut tags = std::collections::HashMap::<String, String>::new();
    let mut icon = None;
    for tag in TAG.captures_iter(html) {
        let attrs: std::collections::HashMap<_, _> = ATTR
            .captures_iter(&tag[0])
            .map(|a| {
                (
                    a[1].to_ascii_lowercase(),
                    decode(a.get(2).or(a.get(3)).or(a.get(4)).unwrap().as_str()),
                )
            })
            .collect();
        if tag[1].eq_ignore_ascii_case("meta") {
            if let (Some(key), Some(value)) = (
                attrs.get("property").or(attrs.get("name")),
                attrs.get("content"),
            ) {
                tags.entry(key.to_ascii_lowercase())
                    .or_insert_with(|| value.clone());
            }
        } else if attrs
            .get("rel")
            .is_some_and(|r| r.split_whitespace().any(|v| v.eq_ignore_ascii_case("icon")))
        {
            icon = icon.or_else(|| attrs.get("href").cloned());
        }
    }
    let title = tags
        .get("og:title")
        .or_else(|| tags.get("twitter:title"))
        .cloned()
        .or_else(|| TITLE.captures(html).map(|c| decode(&c[1])));
    let description = tags
        .get("og:description")
        .or_else(|| tags.get("description"))
        .or_else(|| tags.get("twitter:description"))
        .cloned();
    let absolute = |s: &str| {
        base.join(s)
            .ok()
            .and_then(|u| destination(u.as_str()))
            .map(|u| u.to_string())
    };
    let image = tags
        .get("og:image")
        .or_else(|| tags.get("twitter:image"))
        .and_then(|s| absolute(s));
    let icon = icon
        .and_then(|s| absolute(&s))
        .or_else(|| absolute("/favicon.ico"));
    json!({"title":title.map(|s| s.chars().take(300).collect::<String>()),
        "description":description.map(|s| s.chars().take(1000).collect::<String>()),
        "image":image,"icon":icon})
}

fn proxy_url(base: &Url, mode: &str, target: &str) -> String {
    let mut url = base.clone();
    url.set_path("/social/link-preview");
    url.set_query(None);
    url.set_fragment(None);
    url.query_pairs_mut()
        .append_pair("mode", mode)
        .append_pair("url", target);
    url.to_string()
}

pub(super) async fn handle(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin.is_some() && !super::request_origin_allowed(origin.as_deref(), env) {
        return super::api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return super::api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return super::api_error(origin.as_deref(), 429, "RATE_LIMITED", "limite excedido");
    }
    let base = request.url()?;
    let params: std::collections::HashMap<_, _> = base.query_pairs().into_owned().collect();
    let target = params.get("url").map(String::as_str).unwrap_or("");
    let mode = params.get("mode").map(String::as_str).unwrap_or("meta");
    if mode == "asset" {
        return image_response(target, origin.as_deref()).await;
    }
    let failure = || super::api_error(origin.as_deref(), 400, "INVALID_LINK", "link indisponível");
    if !matches!(mode, "meta" | "icon") {
        return failure();
    }
    let Some((final_url, mut response)) = fetch_public(target, "text/html").await else {
        return failure();
    };
    let content_type = response
        .headers()
        .get("Content-Type")?
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !content_type.contains("text/html") && !content_type.contains("application/xhtml+xml") {
        return failure();
    }
    let Some(bytes) = read_limited(&mut response, HTML_LIMIT).await else {
        return failure();
    };
    let html = String::from_utf8_lossy(&bytes);
    let mut meta = metadata(&html, &final_url);
    if mode == "icon" {
        let Some(icon) = meta["icon"].as_str() else {
            return failure();
        };
        return image_response(icon, origin.as_deref()).await;
    }
    if mode != "meta" {
        return failure();
    }
    let image = meta["image"].as_str().map(|s| proxy_url(&base, "asset", s));
    meta["image"] = json!(image);
    meta["url"] = json!(final_url.as_str());
    meta["error"] = json!("");
    meta.as_object_mut().unwrap().remove("icon");
    super::api_cors_response(Response::from_json(&meta)?, origin.as_deref())
}

async fn image_response(target: &str, origin: Option<&str>) -> Result<Response> {
    let failure = || super::api_error(origin, 400, "INVALID_IMAGE", "imagem indisponível");
    let Some((_, mut res)) = fetch_public(target, "image/*").await else {
        return failure();
    };
    let mime = res
        .headers()
        .get("Content-Type")?
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if !matches!(
        mime.as_str(),
        "image/png"
            | "image/jpeg"
            | "image/webp"
            | "image/gif"
            | "image/avif"
            | "image/x-icon"
            | "image/vnd.microsoft.icon"
    ) {
        return failure();
    }
    let Some(bytes) = read_limited(&mut res, IMAGE_LIMIT).await else {
        return failure();
    };
    let mut response = Response::from_bytes(bytes)?;
    response.headers_mut().set("Content-Type", &mime)?;
    response
        .headers_mut()
        .set("X-Content-Type-Options", "nosniff")?;
    super::api_cors_response(response, origin)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_local_destinations_and_non_web_urls() {
        for url in [
            "http://127.0.0.1",
            "http://2130706433",
            "https://localhost",
            "http://a.local",
            "https://user@example.com",
            "https://example.com:8443",
            "file:///etc/passwd",
            "https://[::1]/",
        ] {
            assert!(destination(url).is_none(), "{url}");
        }
        assert!(destination("https://example.com/a#fragment").is_some());
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "::1",
            "::ffff:127.0.0.1",
            "2001:db8::1",
        ] {
            assert!(!public_ip(ip.parse().unwrap()));
        }
        assert!(public_ip("8.8.8.8".parse().unwrap()));
    }
    #[test]
    fn reads_metadata_and_resolves_relative_images() {
        let base = Url::parse("https://example.com/page").unwrap();
        let value = metadata(
            r#"<title>Fallback</title><meta property="og:title" content="A &amp; B"><meta content="/cover.png" property="og:image"><link rel="icon" href="/icon.png">"#,
            &base,
        );
        assert_eq!(value["title"], "A & B");
        assert_eq!(value["image"], "https://example.com/cover.png");
        assert_eq!(value["icon"], "https://example.com/icon.png");
    }
}
