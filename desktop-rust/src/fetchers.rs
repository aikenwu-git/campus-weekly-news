use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Utc};
use futures::future::join_all;
use regex::Regex;
use reqwest::Client;
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::config::{
    build_rss_sources, CctvSource, RssSource, SinaSource, CCTV_SOURCES, REQUEST_TIMEOUT_SECS,
    SINA_SOURCES, USER_AGENT,
};
use crate::custom_sources::{load_custom_config, parse_news_bundle_items};
use crate::models::{category_label, NewsItem, SourceStatus};

fn tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"<[^>]+>").expect("valid tag regex"))
}

fn ws_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s+").expect("valid ws regex"))
}

fn bare_amp_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"&(?:amp|lt|gt|quot|apos|#\d+|#x[0-9A-Fa-f]+);|&").expect("valid amp regex")
    })
}

pub fn local_tz() -> FixedOffset {
    FixedOffset::east_opt(8 * 3600).expect("valid UTC+8")
}

pub fn sanitize_xml_bare_amp(xml: &str) -> String {
    let trimmed = xml.trim_start_matches('\u{feff}').trim_start();
    bare_amp_re()
        .replace_all(trimmed, |caps: &regex::Captures<'_>| {
            let m = caps.get(0).map(|x| x.as_str()).unwrap_or("&");
            if m == "&" {
                "&amp;".to_string()
            } else {
                m.to_string()
            }
        })
        .into_owned()
}

pub fn decode_bytes_auto(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        let head: String = s.chars().take(200).collect::<String>().to_lowercase();
        if !head.contains("encoding=\"gb") && !head.contains("encoding='gb") {
            return s.to_string();
        }
    }
    let head_ascii: String = bytes
        .iter()
        .take(200)
        .map(|&b| if b.is_ascii() { b as char } else { ' ' })
        .collect::<String>()
        .to_lowercase();
    if head_ascii.contains("gbk") || head_ascii.contains("gb2312") || head_ascii.contains("gb18030") {
        let (cow, _, _) = encoding_rs::GB18030.decode(bytes);
        return cow.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => {
            let (cow, _, _) = encoding_rs::GB18030.decode(bytes);
            cow.into_owned()
        }
    }
}

pub fn clean_text(raw: Option<&str>, max_chars: usize) -> String {
    let Some(text) = raw else {
        return String::new();
    };
    let no_tags = tag_re().replace_all(text, " ");
    let unescaped = html_escape::decode_html_entities(&no_tags);
    let collapsed = ws_re().replace_all(&unescaped, " ").trim().to_string();
    let count = collapsed.chars().count();
    if count > max_chars && max_chars > 1 {
        let mut cut: String = collapsed.chars().take(max_chars - 1).collect();
        cut = cut.trim_end().to_string();
        cut.push('…');
        cut
    } else {
        collapsed
    }
}

pub fn make_id(region: &str, title: &str, url: &str) -> String {
    let norm_title: String = title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    let base_url = url.split('?').next().unwrap_or(url);
    let raw = format!("{region}|{norm_title}|{base_url}");
    let mut hasher = Sha1::new();
    hasher.update(raw.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(16);
    for b in digest.iter().take(8) {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

pub fn build_http_client(proxy_url: &str) -> Result<Client, String> {
    let mut builder = Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .connect_timeout(Duration::from_secs(6))
        .user_agent(USER_AGENT)
        .pool_max_idle_per_host(8);
    let p = proxy_url.trim();
    if !p.is_empty() {
        let proxy = reqwest::Proxy::all(p).map_err(|e| format!("代理格式错误: {e}"))?;
        builder = builder.proxy(proxy);
    }
    builder.build().map_err(|e| format!("HTTP客户端初始化失败: {e}"))
}

pub fn parse_datetime(raw: Option<&str>) -> Option<DateTime<FixedOffset>> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    let tz = local_tz();
    if let Ok(dt) = DateTime::parse_from_rfc2822(s) {
        return Some(dt.with_timezone(&tz));
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&tz));
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S%z",
        "%Y-%m-%dT%H:%M:%S%.f%z",
        "%Y-%m-%d %H:%M:%S %z",
        "%a, %d %b %Y %H:%M:%S GMT",
        "%a, %d %b %Y %H:%M:%S UTC",
    ] {
        if let Ok(dt) = DateTime::parse_from_str(s, fmt) {
            return Some(dt.with_timezone(&tz));
        }
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%SZ",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y/%m/%d %H:%M:%S",
        "%Y/%m/%d %H:%M",
    ] {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(s, fmt) {
            if fmt.ends_with('Z') {
                return Some(Utc.from_utc_datetime(&ndt).with_timezone(&tz));
            }
            if let Some(dt) = tz.from_local_datetime(&ndt).single() {
                return Some(dt);
            }
        }
    }
    if let Ok(nd) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        if let Some(ndt) = nd.and_hms_opt(0, 0, 0) {
            if let Some(dt) = tz.from_local_datetime(&ndt).single() {
                return Some(dt);
            }
        }
    }
    None
}

fn split_google_title(title: &str) -> (String, String) {
    if let Some((head, pub_name)) = title.rsplit_once(" - ") {
        if !head.trim().is_empty() && pub_name.trim().chars().count() <= 40 {
            return (head.trim().to_string(), pub_name.trim().to_string());
        }
    }
    (title.trim().to_string(), String::new())
}

async fn fetch_cctv_source(
    client: Client,
    source: CctvSource,
    cutoff: DateTime<FixedOffset>,
    now: DateTime<FixedOffset>,
) -> (Vec<NewsItem>, SourceStatus) {
    let t0 = Instant::now();
    let fetched_iso = now.format("%Y-%m-%dT%H:%M:%S%:z").to_string();
    let mut total_fetched = 0usize;
    let mut results = Vec::new();
    let max_future = now + chrono::Duration::hours(6);

    for page in 1..=source.pages {
        let url = format!(
            "https://news.cctv.com/2019/07/gaiban/cmsdatainterface/page/{}_{}.jsonp?cb={}",
            source.channel, page, source.channel
        );
        let resp = match client.get(&url).send().await {
            Ok(r) => r,
            Err(e) => {
                return (
                    Vec::new(),
                    SourceStatus {
                        name: source.name.into(),
                        region: source.region.into(),
                        ok: false,
                        fetched_count: total_fetched,
                        kept_count: 0,
                        elapsed_ms: t0.elapsed().as_millis() as u64,
                        campus_direct: true,
                        error: e.to_string(),
                    },
                );
            }
        };
        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(e) => {
                return (
                    Vec::new(),
                    SourceStatus {
                        name: source.name.into(),
                        region: source.region.into(),
                        ok: false,
                        fetched_count: total_fetched,
                        kept_count: 0,
                        elapsed_ms: t0.elapsed().as_millis() as u64,
                        campus_direct: true,
                        error: e.to_string(),
                    },
                );
            }
        };
        let txt = decode_bytes_auto(&bytes);
        let trimmed = txt.trim();
        let (Some(lp), Some(rp)) = (trimmed.find('('), trimmed.rfind(')')) else {
            continue;
        };
        if rp <= lp {
            continue;
        }
        let Ok(data) = serde_json::from_str::<Value>(&trimmed[lp + 1..rp]) else {
            continue;
        };
        let Some(arr) = data
            .get("data")
            .and_then(|d| d.get("list"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        total_fetched += arr.len();

        let mut reached_older = false;
        for (idx, item) in arr.iter().enumerate() {
            let title = clean_text(item.get("title").and_then(Value::as_str), 180);
            let link = item
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if title.is_empty() || link.is_empty() {
                continue;
            }
            let Some(pub_dt) = parse_datetime(item.get("focus_date").and_then(Value::as_str)) else {
                continue;
            };
            if pub_dt < cutoff {
                reached_older = true;
                continue;
            }
            if pub_dt > max_future {
                continue;
            }
            let rank_bonus = (100.0 - (idx as f64) * 0.6).max(25.0);
            let hot_score = ((rank_bonus * source.weight) * 100.0).round() / 100.0;
            results.push(
                NewsItem {
                    id: make_id(source.region, &title, &link),
                    region: source.region.into(),
                    category: source.category.into(),
                    source: source.name.into(),
                    publisher: "央视网".into(),
                    title,
                    url: link,
                    published_at: pub_dt.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
                    published_date: pub_dt.format("%Y-%m-%d").to_string(),
                    hot_score,
                    metric_label: category_label(source.category).into(),
                    summary: clean_text(item.get("brief").and_then(Value::as_str), 220),
                    fetched_at: fetched_iso.clone(),
                    also_seen_in: Vec::new(),
                    category_label: String::new(),
                }
                .with_category_label(),
            );
        }
        if reached_older {
            break;
        }
    }

    let kept_count = results.len();
    (
        results,
        SourceStatus {
            name: source.name.into(),
            region: source.region.into(),
            ok: true,
            fetched_count: total_fetched,
            kept_count,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            campus_direct: true,
            error: String::new(),
        },
    )
}

async fn fetch_sina_source(
    client: Client,
    source: SinaSource,
    cutoff: DateTime<FixedOffset>,
    now: DateTime<FixedOffset>,
) -> (Vec<NewsItem>, SourceStatus) {
    let t0 = Instant::now();
    let fetched_iso = now.format("%Y-%m-%dT%H:%M:%S%:z").to_string();
    let mut total_fetched = 0usize;
    let mut results = Vec::new();
    let max_future = now + chrono::Duration::hours(6);
    let tz = local_tz();

    for page in 1..=source.pages {
        let url = format!(
            "https://feed.mix.sina.com.cn/api/roll/get?pageid=153&lid={}&k=&num=50&page={}",
            source.lid, page
        );
        let resp = match client.get(&url).send().await {
            Ok(r) => r,
            Err(e) => {
                return (
                    Vec::new(),
                    SourceStatus {
                        name: source.name.into(),
                        region: source.region.into(),
                        ok: false,
                        fetched_count: total_fetched,
                        kept_count: 0,
                        elapsed_ms: t0.elapsed().as_millis() as u64,
                        campus_direct: true,
                        error: e.to_string(),
                    },
                );
            }
        };
        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(e) => {
                return (
                    Vec::new(),
                    SourceStatus {
                        name: source.name.into(),
                        region: source.region.into(),
                        ok: false,
                        fetched_count: total_fetched,
                        kept_count: 0,
                        elapsed_ms: t0.elapsed().as_millis() as u64,
                        campus_direct: true,
                        error: e.to_string(),
                    },
                );
            }
        };
        let txt = decode_bytes_auto(&bytes);
        let Ok(data) = serde_json::from_str::<Value>(&txt) else {
            continue;
        };
        let Some(arr) = data
            .get("result")
            .and_then(|r| r.get("data"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        total_fetched += arr.len();

        let mut reached_older = false;
        for (idx, item) in arr.iter().enumerate() {
            let title = clean_text(item.get("title").and_then(Value::as_str), 180);
            let link = item
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if title.is_empty() || link.is_empty() {
                continue;
            }
            let ctime_opt = item.get("ctime").and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_f64().map(|f| f as i64))
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
            });
            let Some(ctime) = ctime_opt else {
                continue;
            };
            let Some(pub_dt) = Utc.timestamp_opt(ctime, 0).single().map(|u| u.with_timezone(&tz)) else {
                continue;
            };
            if pub_dt < cutoff {
                reached_older = true;
                continue;
            }
            if pub_dt > max_future {
                continue;
            }
            let publisher = {
                let p = clean_text(item.get("media_name").and_then(Value::as_str), 30);
                if p.is_empty() { source.name.to_string() } else { p }
            };
            let summary = clean_text(
                item.get("intro")
                    .or_else(|| item.get("summary"))
                    .and_then(Value::as_str),
                200,
            );
            let rank_bonus = (92.0 - (idx as f64) * 0.8).max(20.0);
            let hot_score = ((rank_bonus * source.weight) * 100.0).round() / 100.0;
            results.push(
                NewsItem {
                    id: make_id(source.region, &title, &link),
                    region: source.region.into(),
                    category: source.category.into(),
                    source: source.name.into(),
                    publisher,
                    title,
                    url: link,
                    published_at: pub_dt.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
                    published_date: pub_dt.format("%Y-%m-%d").to_string(),
                    hot_score,
                    metric_label: category_label(source.category).into(),
                    summary,
                    fetched_at: fetched_iso.clone(),
                    also_seen_in: Vec::new(),
                    category_label: String::new(),
                }
                .with_category_label(),
            );
        }
        if reached_older {
            break;
        }
    }

    let kept_count = results.len();
    (
        results,
        SourceStatus {
            name: source.name.into(),
            region: source.region.into(),
            ok: true,
            fetched_count: total_fetched,
            kept_count,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            campus_direct: true,
            error: String::new(),
        },
    )
}

async fn fetch_rss_source(
    client: Client,
    source: RssSource,
    cutoff: DateTime<FixedOffset>,
    now: DateTime<FixedOffset>,
) -> (Vec<NewsItem>, SourceStatus) {
    let t0 = Instant::now();
    let fetched_iso = now.format("%Y-%m-%dT%H:%M:%S%:z").to_string();
    let max_future = now + chrono::Duration::hours(6);

    let bytes = match client.get(&source.url).send().await {
        Ok(resp) => match resp.bytes().await {
            Ok(b) => b,
            Err(e) => {
                return (
                    Vec::new(),
                    SourceStatus {
                        name: source.name,
                        region: source.region,
                        ok: false,
                        fetched_count: 0,
                        kept_count: 0,
                        elapsed_ms: t0.elapsed().as_millis() as u64,
                        campus_direct: source.campus_direct,
                        error: e.to_string(),
                    },
                );
            }
        },
        Err(e) => {
            return (
                Vec::new(),
                SourceStatus {
                    name: source.name,
                    region: source.region,
                    ok: false,
                    fetched_count: 0,
                    kept_count: 0,
                    elapsed_ms: t0.elapsed().as_millis() as u64,
                    campus_direct: source.campus_direct,
                    error: e.to_string(),
                },
            );
        }
    };

    let decoded = decode_bytes_auto(&bytes);
    let trimmed = decoded.trim_start_matches('\u{feff}').trim_start();

    // Support shared JSON news feeds directly!
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(payload) = serde_json::from_str::<Value>(trimmed) {
            let bundle_items = parse_news_bundle_items(&payload);
            let total = bundle_items.len();
            let cutoff_date = cutoff.format("%Y-%m-%d").to_string();
            let kept: Vec<NewsItem> = bundle_items
                .into_iter()
                .filter(|it| it.published_date >= cutoff_date)
                .collect();
            let kept_count = kept.len();
            return (
                kept,
                SourceStatus {
                    name: source.name,
                    region: source.region,
                    ok: true,
                    fetched_count: total,
                    kept_count,
                    elapsed_ms: t0.elapsed().as_millis() as u64,
                    campus_direct: source.campus_direct,
                    error: String::new(),
                },
            );
        }
    }

    let safe_xml = sanitize_xml_bare_amp(trimmed);
    let doc = match roxmltree::Document::parse(&safe_xml) {
        Ok(d) => d,
        Err(e) => {
            return (
                Vec::new(),
                SourceStatus {
                    name: source.name,
                    region: source.region,
                    ok: false,
                    fetched_count: 0,
                    kept_count: 0,
                    elapsed_ms: t0.elapsed().as_millis() as u64,
                    campus_direct: source.campus_direct,
                    error: format!("XML ParseError: {e}"),
                },
            );
        }
    };

    let mut entries: Vec<roxmltree::Node<'_, '_>> = doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("item"))
        .collect();
    let is_atom = if entries.is_empty() {
        entries = doc
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("entry"))
            .collect();
        !entries.is_empty()
    } else {
        false
    };

    let fetched_count = entries.len();
    let mut results = Vec::new();
    let default_pub = source
        .name
        .split('·')
        .next()
        .unwrap_or(&source.name)
        .to_string();

    for (idx, entry) in entries.into_iter().enumerate() {
        let child_text = |tag: &str| -> Option<String> {
            entry
                .children()
                .find(|c| c.is_element() && c.tag_name().name().eq_ignore_ascii_case(tag))
                .and_then(|c| c.text().map(String::from))
        };

        let (mut title, url, pub_raw, mut desc, mut publisher) = if is_atom {
            let t = clean_text(child_text("title").as_deref(), 200);
            let l = entry
                .children()
                .find(|c| c.is_element() && c.tag_name().name().eq_ignore_ascii_case("link"))
                .and_then(|c| c.attribute("href").or_else(|| c.text()))
                .unwrap_or("")
                .trim()
                .to_string();
            let pr = child_text("published").or_else(|| child_text("updated"));
            let d = clean_text(child_text("summary").or_else(|| child_text("content")).as_deref(), 240);
            (t, l, pr, d, String::new())
        } else {
            let t = clean_text(child_text("title").as_deref(), 200);
            let l = child_text("link").unwrap_or_default().trim().to_string();
            let pr = child_text("pubDate").or_else(|| child_text("date"));
            let d = clean_text(child_text("description").as_deref(), 240);
            let p = clean_text(child_text("source").as_deref(), 60);
            (t, l, pr, d, p)
        };

        if title.is_empty() || url.is_empty() {
            continue;
        }

        if source.is_google_news {
            let (clean_t, extracted_pub) = split_google_title(&title);
            title = clean_t;
            if publisher.is_empty() && !extracted_pub.is_empty() {
                publisher = extracted_pub;
            }
            desc.clear();
        }

        let pub_dt = match parse_datetime(pub_raw.as_deref()) {
            Some(dt) => dt,
            None => {
                if source.category == "custom" {
                    now
                } else {
                    continue;
                }
            }
        };

        if pub_dt < cutoff || pub_dt > max_future {
            continue;
        }

        let rank_bonus = (100.0 - (idx as f64) * 1.1).max(20.0);
        let hot_score = ((rank_bonus * source.weight) * 100.0).round() / 100.0;

        results.push(
            NewsItem {
                id: make_id(&source.region, &title, &url),
                region: source.region.clone(),
                category: source.category.clone(),
                source: source.name.clone(),
                publisher: if publisher.is_empty() {
                    default_pub.clone()
                } else {
                    publisher
                },
                title,
                url,
                published_at: pub_dt.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
                published_date: pub_dt.format("%Y-%m-%d").to_string(),
                hot_score,
                metric_label: category_label(&source.category).into(),
                summary: desc,
                fetched_at: fetched_iso.clone(),
                also_seen_in: Vec::new(),
                category_label: String::new(),
            }
            .with_category_label(),
        );
    }

    let kept_count = results.len();
    (
        results,
        SourceStatus {
            name: source.name,
            region: source.region,
            ok: true,
            fetched_count,
            kept_count,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            campus_direct: source.campus_direct,
            error: String::new(),
        },
    )
}

pub async fn fetch_all_news(
    days: i64,
    region: &str,
    mode: &str,
    base_dir: &Path,
    proxy_override: Option<&str>,
) -> (Vec<NewsItem>, Vec<SourceStatus>, DateTime<FixedOffset>, DateTime<FixedOffset>) {
    let now = Utc::now().with_timezone(&local_tz());
    let cutoff = now - chrono::Duration::days(days);
    let cfg = load_custom_config(base_dir);
    let eff_proxy = proxy_override.unwrap_or(&cfg.proxy_url).trim();

    let client = build_http_client(eff_proxy).unwrap_or_else(|_| {
        build_http_client("").expect("fallback HTTP client")
    });

    let mut rss_sources = build_rss_sources(days, mode);
    for cs in &cfg.sources {
        if !cs.enabled {
            continue;
        }
        let label = if cs.name.trim().is_empty() {
            cs.url.chars().take(28).collect::<String>()
        } else {
            cs.name.clone()
        };
        rss_sources.push(RssSource {
            name: format!("[共享] {label}"),
            url: cs.url.clone(),
            region: cs.region.clone(),
            category: cs.category.clone(),
            weight: 1.35,
            campus_direct: true,
            is_google_news: false,
        });
    }

    let cctv_futs: Vec<_> = CCTV_SOURCES
        .iter()
        .copied()
        .filter(|s| region == "all" || s.region == region)
        .map(|s| fetch_cctv_source(client.clone(), s, cutoff, now))
        .collect();

    let sina_futs: Vec<_> = SINA_SOURCES
        .iter()
        .copied()
        .filter(|s| region == "all" || s.region == region)
        .map(|s| fetch_sina_source(client.clone(), s, cutoff, now))
        .collect();

    let rss_futs: Vec<_> = rss_sources
        .into_iter()
        .filter(|s| region == "all" || s.region == region)
        .map(|s| fetch_rss_source(client.clone(), s, cutoff, now))
        .collect();

    let (cctv_res, sina_res, rss_res) =
        tokio::join!(join_all(cctv_futs), join_all(sina_futs), join_all(rss_futs));

    let mut all_items = Vec::new();
    let mut statuses = Vec::new();
    for (items, st) in cctv_res.into_iter().chain(sina_res).chain(rss_res) {
        all_items.extend(items);
        statuses.push(st);
    }

    statuses.sort_by(|a, b| {
        (!a.campus_direct)
            .cmp(&(!b.campus_direct))
            .then_with(|| (!a.ok).cmp(&(!b.ok)))
            .then_with(|| a.region.cmp(&b.region))
            .then_with(|| a.name.cmp(&b.name))
    });

    (all_items, statuses, cutoff, now)
}
