use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use chrono::{FixedOffset, Utc};
use regex::Regex;
use serde_json::{json, Value};

use crate::fetchers::{build_http_client, decode_bytes_auto, make_id, sanitize_xml_bare_amp};
use crate::models::{CustomConfig, CustomSource, NewsItem};

fn url_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"https?://[^\s<>"']+"#).expect("valid url regex"))
}

pub fn default_config_path(base_dir: &Path) -> PathBuf {
    base_dir.join("custom_sources.json")
}

pub fn load_custom_config(base_dir: &Path) -> CustomConfig {
    let path = default_config_path(base_dir);
    let Ok(text) = fs::read_to_string(&path) else {
        return CustomConfig::default();
    };
    serde_json::from_str::<CustomConfig>(&text).unwrap_or_default()
}

pub fn save_custom_config(base_dir: &Path, cfg: &CustomConfig) {
    let path = default_config_path(base_dir);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let tmp = path.with_extension("tmp");
        if fs::write(&tmp, text.as_bytes()).is_ok() && fs::rename(&tmp, &path).is_err() {
            let _ = fs::write(&path, text.as_bytes());
            let _ = fs::remove_file(&tmp);
        }
    }
}

fn local_now() -> chrono::DateTime<FixedOffset> {
    let tz = FixedOffset::east_opt(8 * 3600).expect("valid UTC+8");
    Utc::now().with_timezone(&tz)
}

pub fn parse_news_bundle_items(payload: &Value) -> Vec<NewsItem> {
    let raw_list = if let Some(obj) = payload.as_object() {
        obj.get("items")
            .and_then(Value::as_array)
            .or_else(|| obj.get("news").and_then(Value::as_array))
    } else {
        payload.as_array().filter(|arr| {
            arr.first()
                .and_then(Value::as_object)
                .map(|o| o.contains_key("title"))
                .unwrap_or(false)
        })
    };

    let Some(arr) = raw_list else {
        return Vec::new();
    };

    let now = local_now();
    let now_iso = now.format("%Y-%m-%dT%H:%M:%S%:z").to_string();
    let today = now.format("%Y-%m-%d").to_string();
    let mut parsed = Vec::new();

    for obj in arr {
        let Some(map) = obj.as_object() else {
            continue;
        };
        let title = map
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let url = map
            .get("url")
            .or_else(|| map.get("link"))
            .and_then(Value::as_str)
            .unwrap_or("#")
            .trim()
            .to_string();
        let pub_at = map
            .get("published_at")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&now_iso)
            .to_string();
        let pub_date = map
            .get("published_date")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| {
                let d: String = pub_at.chars().take(10).collect();
                if d.len() == 10 { d } else { today.clone() }
            });
        let raw_region = map
            .get("region")
            .and_then(Value::as_str)
            .unwrap_or("domestic");
        let region = if raw_region == "international" {
            "international".to_string()
        } else {
            "domestic".to_string()
        };
        let category = map
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or("custom")
            .to_string();
        let source = map
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or("共享新闻包")
            .to_string();
        let publisher = map
            .get("publisher")
            .and_then(Value::as_str)
            .unwrap_or(&source)
            .to_string();
        let id = map
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| make_id(&region, &title, &url));
        let hot_score = map
            .get("hot_score")
            .and_then(Value::as_f64)
            .unwrap_or(110.0);
        let metric_label = map
            .get("metric_label")
            .and_then(Value::as_str)
            .unwrap_or("共享导入")
            .to_string();
        let summary = map
            .get("summary")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let also_seen_in = map
            .get("also_seen_in")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();

        parsed.push(
            NewsItem {
                id,
                region,
                category,
                source,
                publisher,
                title,
                url: if url.is_empty() { "#".into() } else { url },
                published_at: pub_at,
                published_date: pub_date,
                hot_score,
                metric_label,
                summary,
                fetched_at: now_iso.clone(),
                also_seen_in,
                category_label: String::new(),
            }
            .with_category_label(),
        );
    }

    parsed
}

fn parse_opml_sources(xml_text: &str) -> Result<Vec<CustomSource>, String> {
    let clean_xml = sanitize_xml_bare_amp(xml_text);
    let doc = roxmltree::Document::parse(&clean_xml).map_err(|e| e.to_string())?;
    let mut found = Vec::new();
    for node in doc.descendants() {
        if !node.tag_name().name().eq_ignore_ascii_case("outline") {
            continue;
        }
        let xml_url = node
            .attribute("xmlUrl")
            .or_else(|| node.attribute("xmlurl"));
        let Some(u) = xml_url.map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let fallback_host = u.split('/').nth(2).unwrap_or(u);
        let name: String = node
            .attribute("title")
            .or_else(|| node.attribute("text"))
            .unwrap_or(fallback_host)
            .trim()
            .chars()
            .take(40)
            .collect();
        found.push(CustomSource {
            name,
            url: u.to_string(),
            region: "domestic".into(),
            category: "custom".into(),
            enabled: true,
        });
    }
    Ok(found)
}

pub struct ImportResult {
    pub json_body: Value,
    pub imported_items: Vec<NewsItem>,
    pub ok: bool,
}

pub async fn import_shared_content(
    base_dir: &Path,
    raw_input: &str,
    default_name: &str,
    region: &str,
    category: &str,
    proxy_url: &str,
) -> ImportResult {
    let text = raw_input.trim();
    if text.is_empty() {
        return ImportResult {
            ok: false,
            imported_items: Vec::new(),
            json_body: json!({ "ok": false, "message": "请输入至少一个共享链接或文件内容" }),
        };
    }

    let mut cfg = load_custom_config(base_dir);
    let mut existing_urls: HashSet<String> = cfg.sources.iter().map(|s| s.url.clone()).collect();
    let mut added_sources: Vec<CustomSource> = Vec::new();

    let mut add_source = |name: &str, url: &str, reg: &str, cat: &str| {
        let u = url.trim();
        if u.is_empty() || existing_urls.contains(u) {
            return;
        }
        if !u.starts_with("http://") && !u.starts_with("https://") {
            return;
        }
        existing_urls.insert(u.to_string());
        let host = u.split('/').nth(2).unwrap_or(u);
        let final_name: String = if name.trim().is_empty() {
            host.chars().take(45).collect()
        } else {
            name.trim().chars().take(45).collect()
        };
        let entry = CustomSource {
            name: final_name,
            url: u.to_string(),
            region: if reg == "international" { "international".into() } else { "domestic".into() },
            category: if cat.is_empty() { "custom".into() } else { cat.to_string() },
            enabled: true,
        };
        cfg.sources.push(entry.clone());
        added_sources.push(entry);
    };

    // Case 1: Direct JSON pasted
    if text.starts_with('{') || text.starts_with('[') {
        if let Ok(payload) = serde_json::from_str::<Value>(text) {
            let items = parse_news_bundle_items(&payload);
            if !items.is_empty() {
                let count = items.len();
                return ImportResult {
                    ok: true,
                    imported_items: items,
                    json_body: json!({
                        "ok": true,
                        "kind": "news_bundle",
                        "message": format!("成功导入共享新闻包，共 {count} 条新闻"),
                        "added_sources": [],
                    }),
                };
            }
            let src_list = payload
                .as_object()
                .and_then(|o| o.get("sources"))
                .and_then(Value::as_array)
                .or_else(|| payload.as_array());
            if let Some(arr) = src_list {
                for s in arr {
                    if let Some(u) = s.get("url").and_then(Value::as_str) {
                        add_source(
                            s.get("name").and_then(Value::as_str).unwrap_or(""),
                            u,
                            s.get("region").and_then(Value::as_str).unwrap_or(region),
                            s.get("category").and_then(Value::as_str).unwrap_or(category),
                        );
                    }
                }
                save_custom_config(base_dir, &cfg);
                let cnt = added_sources.len();
                return ImportResult {
                    ok: true,
                    imported_items: Vec::new(),
                    json_body: json!({
                        "ok": true,
                        "kind": "source_list",
                        "message": format!("成功从共享配置导入 {cnt} 个新闻源"),
                        "added_sources": added_sources,
                    }),
                };
            }
        }
    }

    // Case 2: Direct OPML pasted
    if text.to_lowercase().contains("<opml") {
        match parse_opml_sources(text) {
            Ok(opml_sources) => {
                for s in opml_sources {
                    add_source(&s.name, &s.url, region, category);
                }
                save_custom_config(base_dir, &cfg);
                let cnt = added_sources.len();
                return ImportResult {
                    ok: true,
                    imported_items: Vec::new(),
                    json_body: json!({
                        "ok": true,
                        "kind": "opml",
                        "message": format!("成功从 OPML 导入 {cnt} 个订阅源"),
                        "added_sources": added_sources,
                    }),
                };
            }
            Err(exc) => {
                return ImportResult {
                    ok: false,
                    imported_items: Vec::new(),
                    json_body: json!({ "ok": false, "message": format!("OPML 解析失败: {exc}") }),
                };
            }
        }
    }

    // Case 3: One or more URLs
    let urls: Vec<String> = url_re().find_iter(text).map(|m| m.as_str().to_string()).collect();
    if urls.is_empty() {
        return ImportResult {
            ok: false,
            imported_items: Vec::new(),
            json_body: json!({ "ok": false, "message": "未识别到有效的 http/https 链接或共享 JSON/OPML 内容" }),
        };
    }

    if urls.len() == 1 {
        let single_url = &urls[0];
        let eff_proxy = if proxy_url.trim().is_empty() {
            cfg.proxy_url.as_str()
        } else {
            proxy_url.trim()
        };
        if let Ok(client) = build_http_client(eff_proxy) {
            if let Ok(resp) = client.get(single_url).send().await {
                if let Ok(bytes) = resp.bytes().await {
                    let body = decode_bytes_auto(&bytes);
                    let stripped = body.trim_start_matches('\u{feff}').trim_start();
                    let head_lower: String = stripped.chars().take(500).collect::<String>().to_lowercase();

                    if stripped.starts_with('{') || stripped.starts_with('[') {
                        if let Ok(payload) = serde_json::from_str::<Value>(stripped) {
                            let items = parse_news_bundle_items(&payload);
                            if !items.is_empty() {
                                let count = items.len();
                                return ImportResult {
                                    ok: true,
                                    imported_items: items,
                                    json_body: json!({
                                        "ok": true,
                                        "kind": "remote_news_bundle",
                                        "message": format!("已从共享链接拉取新闻包，共 {count} 条新闻"),
                                        "added_sources": [],
                                    }),
                                };
                            }
                            let src_list = payload
                                .as_object()
                                .and_then(|o| o.get("sources"))
                                .and_then(Value::as_array)
                                .or_else(|| payload.as_array());
                            if let Some(arr) = src_list {
                                for s in arr {
                                    if let Some(u) = s.get("url").and_then(Value::as_str) {
                                        add_source(
                                            s.get("name").and_then(Value::as_str).unwrap_or(""),
                                            u,
                                            s.get("region").and_then(Value::as_str).unwrap_or(region),
                                            s.get("category").and_then(Value::as_str).unwrap_or(category),
                                        );
                                    }
                                }
                                save_custom_config(base_dir, &cfg);
                                let cnt = added_sources.len();
                                return ImportResult {
                                    ok: true,
                                    imported_items: Vec::new(),
                                    json_body: json!({
                                        "ok": true,
                                        "kind": "remote_source_list",
                                        "message": format!("已从共享配置链接导入 {cnt} 个新闻源"),
                                        "added_sources": added_sources,
                                    }),
                                };
                            }
                        }
                    }

                    if head_lower.contains("<opml") {
                        if let Ok(opml_sources) = parse_opml_sources(stripped) {
                            for s in opml_sources {
                                add_source(&s.name, &s.url, region, category);
                            }
                            save_custom_config(base_dir, &cfg);
                            let cnt = added_sources.len();
                            return ImportResult {
                                ok: true,
                                imported_items: Vec::new(),
                                json_body: json!({
                                    "ok": true,
                                    "kind": "remote_opml",
                                    "message": format!("已从共享 OPML 链接导入 {cnt} 个新闻源"),
                                    "added_sources": added_sources,
                                }),
                            };
                        }
                    }

                    if head_lower.contains("<rss") || head_lower.contains("<feed") {
                        let mut feed_title = default_name.trim().to_string();
                        if feed_title.is_empty() {
                            let clean_xml = sanitize_xml_bare_amp(stripped);
                            if let Ok(doc) = roxmltree::Document::parse(&clean_xml) {
                                for node in doc.descendants() {
                                    if node.tag_name().name().eq_ignore_ascii_case("title") {
                                        if let Some(t) = node.text().map(str::trim).filter(|s| !s.is_empty()) {
                                            feed_title = t.to_string();
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        let msg_label = if feed_title.is_empty() {
                            single_url.clone()
                        } else {
                            feed_title.clone()
                        };
                        add_source(&feed_title, single_url, region, category);
                        save_custom_config(base_dir, &cfg);
                        return ImportResult {
                            ok: true,
                            imported_items: Vec::new(),
                            json_body: json!({
                                "ok": true,
                                "kind": "rss_feed",
                                "message": format!("已验证并添加共享 RSS 源：{msg_label}"),
                                "added_sources": added_sources,
                            }),
                        };
                    }

                    let nested: Vec<String> = url_re().find_iter(stripped).map(|m| m.as_str().to_string()).collect();
                    if nested.len() >= 2 && !head_lower.contains("<html") {
                        for u in nested.into_iter().take(50) {
                            add_source("", &u, region, category);
                        }
                        save_custom_config(base_dir, &cfg);
                        let cnt = added_sources.len();
                        return ImportResult {
                            ok: true,
                            imported_items: Vec::new(),
                            json_body: json!({
                                "ok": true,
                                "kind": "remote_url_list",
                                "message": format!("已从共享链接清单导入 {cnt} 个新闻源"),
                                "added_sources": added_sources,
                            }),
                        };
                    }
                }
            }
        }
    }

    for (idx, u) in urls.iter().enumerate() {
        let lbl = if idx == 0 && !default_name.trim().is_empty() && urls.len() == 1 {
            default_name
        } else {
            ""
        };
        add_source(lbl, u, region, category);
    }

    save_custom_config(base_dir, &cfg);
    let cnt = added_sources.len();
    ImportResult {
        ok: true,
        imported_items: Vec::new(),
        json_body: json!({
            "ok": true,
            "kind": "urls",
            "message": format!("已添加 {cnt} 个共享链接源（已跳过重复项）"),
            "added_sources": added_sources,
        }),
    }
}
