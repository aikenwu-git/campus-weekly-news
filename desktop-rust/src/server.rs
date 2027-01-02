use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Path as AxumPath, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{Duration, Utc};
use serde_json::{json, Value};
use tokio::sync::RwLock;

use crate::config::{build_rss_sources, CCTV_SOURCES, DEFAULT_DAYS, DEFAULT_LIMIT, SINA_SOURCES};
use crate::custom_sources::{import_shared_content, load_custom_config, save_custom_config};
use crate::fetchers::{build_http_client, fetch_all_news, local_tz};
use crate::models::{NewsItem, SourceStatus, UiSettings};
use crate::processor::{deduplicate_and_rank, is_overseas_source, select_items, RankOptions};
use crate::reporter::{build_ticker_text, generate_markdown_report};
use crate::storage::{
    load_from_pool, load_ui_settings, save_to_json, save_to_pool, save_ui_settings,
};

const INDEX_HTML: &[u8] = include_bytes!("../../web/index.html");
const FAVICON_PNG: &[u8] = include_bytes!("../../web/favicon.png");
const FONT_SOURCE_HAN_REGULAR: &[u8] =
    include_bytes!("../../web/fonts/SourceHanSansCN-Regular.otf");

pub struct AppState {
    pub base_dir: PathBuf,
    pub output_dir: PathBuf,
    pub last_statuses: RwLock<Vec<SourceStatus>>,
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/index.html", get(serve_index))
        .route("/favicon.png", get(serve_favicon))
        .route("/favicon.ico", get(serve_favicon))
        .route("/fonts/{name}", get(serve_font))
        .route("/api/health", get(api_health))
        .route("/api/config", get(api_config))
        .route("/api/settings", post(api_settings))
        .route("/api/fetch", post(api_fetch))
        .route("/api/import", post(api_import))
        .route("/api/sources/toggle", post(api_toggle_source))
        .route("/api/sources/delete", post(api_delete_source))
        .route("/api/proxy", post(api_proxy))
        .route("/api/export", post(api_export))
        .route("/api/heartbeat", post(api_ok))
        .route("/api/bye", post(api_ok))
        .with_state(state)
}

async fn serve_index() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store, no-cache, must-revalidate"),
        ],
        INDEX_HTML,
    )
        .into_response()
}

async fn serve_favicon() -> Response {
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        FAVICON_PNG,
    )
        .into_response()
}

async fn serve_font(AxumPath(name): AxumPath<String>) -> Response {
    if name == "SourceHanSansCN-Regular.otf" {
        return (
            [
                (header::CONTENT_TYPE, "font/otf"),
                (header::CACHE_CONTROL, "public, max-age=86400"),
            ],
            FONT_SOURCE_HAN_REGULAR,
        )
            .into_response();
    }
    (StatusCode::NOT_FOUND, "Font not found").into_response()
}

async fn api_health() -> Json<Value> {
    Json(json!({ "ok": true, "engine": "rust-native", "version": env!("CARGO_PKG_VERSION") }))
}

async fn api_ok() -> Json<Value> {
    Json(json!({ "ok": true }))
}

async fn api_config(State(st): State<Arc<AppState>>) -> Json<Value> {
    let cfg = load_custom_config(&st.base_dir);
    let campus_rss = build_rss_sources(7, "campus");
    let global_rss: Vec<String> = build_rss_sources(7, "global")
        .into_iter()
        .filter(|s| !s.campus_direct)
        .map(|s| s.name)
        .collect();

    let cutoff_14d = (Utc::now().with_timezone(&local_tz()) - Duration::days(14))
        .format("%Y-%m-%d")
        .to_string();
    let cached_items = load_from_pool(&st.output_dir, &cutoff_14d, "all");
    let statuses = st.last_statuses.read().await.clone();

    let mut builtin_campus: Vec<String> = CCTV_SOURCES.iter().map(|s| s.name.to_string()).collect();
    builtin_campus.extend(SINA_SOURCES.iter().map(|s| s.name.to_string()));
    builtin_campus.extend(campus_rss.into_iter().map(|s| s.name));

    let ui_settings = load_ui_settings(&st.base_dir);
    Json(json!({
        "ok": true,
        "proxy_url": cfg.proxy_url,
        "ui_settings": ui_settings,
        "custom_sources": cfg.sources,
        "builtin_campus_sources": builtin_campus,
        "builtin_global_sources": global_rss,
        "cached_count": cached_items.len(),
        "last_statuses": statuses,
    }))
}

async fn api_settings(State(st): State<Arc<AppState>>, Json(body): Json<Value>) -> Json<Value> {
    let mut s: UiSettings = load_ui_settings(&st.base_dir);
    if let Some(v) = body.get("limit").and_then(Value::as_u64) {
        s.limit = (v as usize).clamp(1, 200);
    }
    if let Some(v) = body.get("days").and_then(Value::as_i64) {
        s.days = v.clamp(1, 30);
    }
    if let Some(v) = body.get("mode").and_then(Value::as_str) {
        s.mode = if v == "global" { "global".into() } else { "campus".into() };
    }
    if let Some(v) = body.get("sort").and_then(Value::as_str) {
        s.sort = match v {
            "latest" | "score" => v.to_string(),
            _ => "balanced".to_string(),
        };
    }
    if let Some(arr) = body.get("categories").and_then(Value::as_array) {
        s.categories = arr
            .iter()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect();
    }
    if let Some(v) = body.get("strict").and_then(Value::as_bool) {
        s.strict = v;
    }
    if let Some(v) = body.get("safe_intl").and_then(Value::as_bool) {
        s.safe_intl = v;
    }
    if let Some(v) = body.get("clean_title").and_then(Value::as_bool) {
        s.clean_title = v;
    }
    if let Some(v) = body.get("auto_fetch").and_then(Value::as_bool) {
        s.auto_fetch = v;
    }
    if let Some(v) = body.get("prefix_line").and_then(Value::as_str) {
        s.prefix_line = v.to_string();
    }
    save_ui_settings(&st.base_dir, &s);
    Json(json!({ "ok": true, "ui_settings": s }))
}

async fn api_fetch(State(st): State<Arc<AppState>>, Json(body): Json<Value>) -> Json<Value> {
    let days = body
        .get("days")
        .and_then(Value::as_i64)
        .unwrap_or(DEFAULT_DAYS)
        .clamp(1, 30);
    let limit = body
        .get("limit")
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(DEFAULT_LIMIT)
        .min(300);
    let mode_raw = body.get("mode").and_then(Value::as_str).unwrap_or("campus");
    let mode = if mode_raw == "global" { "global" } else { "campus" };

    let categories: Option<Vec<String>> = body
        .get("categories")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty());

    let keyword = body
        .get("keyword")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let exclude_keyword = body
        .get("exclude_keyword")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let strict_news = body
        .get("strict_news")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let clean_titles = body
        .get("clean_titles")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let safe_intl_filter = body
        .get("safe_intl_filter")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let sort_mode = body
        .get("sort_mode")
        .and_then(Value::as_str)
        .unwrap_or("balanced");
    let from_cache = body
        .get("from_cache")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let tz = local_tz();
    let mut now = Utc::now().with_timezone(&tz);
    let mut cutoff = now - Duration::days(days);
    let statuses: Vec<SourceStatus>;
    let mut raw_items: Vec<NewsItem>;

    if from_cache {
        let cutoff_str = cutoff.format("%Y-%m-%d").to_string();
        let pooled = load_from_pool(&st.output_dir, &cutoff_str, "all");
        // Strictly prevent overseas global items from leaking into campus direct mode on cached filter!
        raw_items = if mode == "campus" {
            pooled
                .into_iter()
                .filter(|it| it.category == "custom" || !is_overseas_source(it))
                .collect()
        } else {
            pooled
        };
        statuses = st.last_statuses.read().await.clone();
    } else {
        let (fetched, fetched_statuses, c, n) =
            fetch_all_news(days, "all", mode, &st.base_dir, None).await;
        cutoff = c;
        now = n;
        statuses = fetched_statuses.clone();
        *st.last_statuses.write().await = fetched_statuses;

        let full_clean = deduplicate_and_rank(
            &fetched,
            &RankOptions {
                keyword: None,
                exclude_keyword: None,
                categories: None,
                strict_news: false,
                clean_titles: true,
                safe_intl_filter: false,
                sort_mode: "latest",
                limit: None,
            },
        );
        save_to_pool(&st.output_dir, &full_clean);

        let cutoff_str = cutoff.format("%Y-%m-%d").to_string();
        let cached_custom: Vec<NewsItem> = load_from_pool(&st.output_dir, &cutoff_str, "all")
            .into_iter()
            .filter(|it| it.category == "custom")
            .collect();
        raw_items = fetched;
        raw_items.extend(cached_custom);
    }

    let all_matched = deduplicate_and_rank(
        &raw_items,
        &RankOptions {
            keyword,
            exclude_keyword,
            categories: categories.as_deref(),
            strict_news,
            clean_titles,
            safe_intl_filter,
            sort_mode,
            limit: None,
        },
    );
    let selected = select_items(&all_matched, sort_mode, if limit > 0 { Some(limit) } else { None });

    let ui_settings = load_ui_settings(&st.base_dir);
    save_to_json(&st.output_dir, &selected, &statuses, cutoff, now, days, keyword);
    let _ = generate_markdown_report(
        &st.output_dir,
        &selected,
        &statuses,
        cutoff,
        now,
        days,
        keyword,
        &ui_settings.prefix_line,
    );

    let domestic = selected.iter().filter(|i| i.region == "domestic").count();
    let international = selected.iter().filter(|i| i.region == "international").count();
    let dates_covered: HashSet<&str> = selected.iter().map(|i| i.published_date.as_str()).collect();

    Json(json!({
        "ok": true,
        "generated_at": now.format("%Y-%m-%d %H:%M:%S").to_string(),
        "window_start": cutoff.format("%Y-%m-%d").to_string(),
        "window_end": now.format("%Y-%m-%d").to_string(),
        "total_pool": raw_items.len(),
        "matched_count": all_matched.len(),
        "returned_count": selected.len(),
        "stats": {
            "domestic": domestic,
            "international": international,
            "dates_covered": dates_covered.len(),
        },
        "statuses": statuses,
        "items": selected,
    }))
}

async fn api_import(
    State(st): State<Arc<AppState>>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let raw_input = body.get("content").and_then(Value::as_str).unwrap_or("");
    let name = body.get("name").and_then(Value::as_str).unwrap_or("").trim();
    let region = body.get("region").and_then(Value::as_str).unwrap_or("domestic");
    let category = body.get("category").and_then(Value::as_str).unwrap_or("custom");

    let mut res = import_shared_content(&st.base_dir, raw_input, name, region, category, "").await;
    if !res.ok {
        return (StatusCode::BAD_REQUEST, Json(res.json_body));
    }

    let imported_count = res.imported_items.len();
    if imported_count > 0 {
        save_to_pool(&st.output_dir, &res.imported_items);
    }
    let cfg = load_custom_config(&st.base_dir);
    if let Some(obj) = res.json_body.as_object_mut() {
        obj.insert("imported_news_count".into(), json!(imported_count));
        obj.insert("custom_sources".into(), json!(cfg.sources));
    }
    (StatusCode::OK, Json(res.json_body))
}

async fn api_toggle_source(
    State(st): State<Arc<AppState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let url = body.get("url").and_then(Value::as_str).unwrap_or("").trim();
    let enabled = body.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    let mut cfg = load_custom_config(&st.base_dir);
    for s in &mut cfg.sources {
        if s.url == url {
            s.enabled = enabled;
        }
    }
    save_custom_config(&st.base_dir, &cfg);
    Json(json!({ "ok": true, "custom_sources": cfg.sources }))
}

async fn api_delete_source(
    State(st): State<Arc<AppState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let url = body.get("url").and_then(Value::as_str).unwrap_or("").trim();
    let mut cfg = load_custom_config(&st.base_dir);
    cfg.sources.retain(|s| s.url != url);
    save_custom_config(&st.base_dir, &cfg);
    Json(json!({ "ok": true, "custom_sources": cfg.sources }))
}

async fn api_proxy(
    State(st): State<Arc<AppState>>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let proxy_url = body
        .get("proxy_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if !proxy_url.is_empty() {
        let lower = proxy_url.to_lowercase();
        if !lower.starts_with("http://")
            && !lower.starts_with("https://")
            && !lower.starts_with("socks5://")
        {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": "代理地址须以 http://、https:// 或 socks5:// 开头" })),
            );
        }
        if let Err(err) = build_http_client(&proxy_url) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "message": err })),
            );
        }
    }
    let mut cfg = load_custom_config(&st.base_dir);
    cfg.proxy_url = proxy_url.clone();
    save_custom_config(&st.base_dir, &cfg);
    (StatusCode::OK, Json(json!({ "ok": true, "proxy_url": proxy_url })))
}

async fn api_export(State(st): State<Arc<AppState>>, Json(body): Json<Value>) -> Json<Value> {
    let items: Vec<NewsItem> = body
        .get("items")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| serde_json::from_value::<NewsItem>(v.clone()).ok())
                .map(NewsItem::with_category_label)
                .collect()
        })
        .unwrap_or_default();

    let fmt = body
        .get("format")
        .and_then(Value::as_str)
        .unwrap_or("ticker_line");
    let separator = body
        .get("separator")
        .and_then(Value::as_str)
        .unwrap_or("   ◆   ");
    let include_tag = body
        .get("include_tag")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let days = body
        .get("days")
        .and_then(Value::as_i64)
        .unwrap_or(DEFAULT_DAYS);

    let now = Utc::now().with_timezone(&local_tz());
    let cutoff = now - Duration::days(days);
    let date_tag = now.format("%Y-%m-%d").to_string();

    let (filename, content) = match fmt {
        "ticker_line" => (
            format!("campus_ticker_scroll_{date_tag}.txt"),
            build_ticker_text(&items, separator, include_tag),
        ),
        "ticker_lines" => {
            let lines: Vec<String> = items
                .iter()
                .enumerate()
                .map(|(i, it)| {
                    let prefix = if include_tag {
                        let tag: String = it.metric_label.chars().take(2).collect();
                        format!("【{tag}】")
                    } else {
                        String::new()
                    };
                    let mmdd: String = it.published_date.chars().skip(5).collect();
                    format!("{:02}. {}{}（{} {}）", i + 1, prefix, it.title, it.publisher, mmdd)
                })
                .collect();
            (format!("campus_ticker_list_{date_tag}.txt"), lines.join("\n"))
        }
        "markdown" => {
            let ui_settings = load_ui_settings(&st.base_dir);
            let prefix_override = body
                .get("prefix_line")
                .and_then(Value::as_str)
                .unwrap_or(&ui_settings.prefix_line);
            let (_, md) = generate_markdown_report(
                &st.output_dir,
                &items,
                &[],
                cutoff,
                now,
                days,
                None,
                prefix_override,
            );
            (format!("campus_weekly_news_{date_tag}.md"), md)
        }
        _ => {
            let payload = json!({
                "generated_at": now.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
                "window_days": days,
                "source_type": "campus_news_shared_bundle",
                "items": items,
            });
            (
                format!("campus_news_shared_bundle_{date_tag}.json"),
                serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into()),
            )
        }
    };

    Json(json!({ "ok": true, "filename": filename, "content": content }))
}
