use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset};
use serde_json::json;

use crate::models::{NewsItem, SourceStatus, UiSettings};

fn atomic_write(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content.as_bytes())?;
    if fs::rename(&tmp, path).is_err() {
        fs::write(path, content.as_bytes())?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

pub fn pool_path(output_dir: &Path) -> PathBuf {
    output_dir.join("news_pool.json")
}

pub fn settings_path(base_dir: &Path) -> PathBuf {
    base_dir.join("settings.json")
}

pub fn load_ui_settings(base_dir: &Path) -> UiSettings {
    let path = settings_path(base_dir);
    let Ok(text) = fs::read_to_string(&path) else {
        return UiSettings::default();
    };
    serde_json::from_str::<UiSettings>(&text).unwrap_or_default()
}

pub fn save_ui_settings(base_dir: &Path, settings: &UiSettings) {
    let path = settings_path(base_dir);
    if let Ok(text) = serde_json::to_string_pretty(settings) {
        let _ = atomic_write(&path, &text);
    }
}

pub fn save_to_pool(output_dir: &Path, items: &[NewsItem]) -> usize {
    let path = pool_path(output_dir);
    let mut map: HashMap<String, NewsItem> = load_all_from_pool(output_dir)
        .into_iter()
        .map(|it| (it.id.clone(), it))
        .collect();

    for item in items {
        map.entry(item.id.clone())
            .and_modify(|existing| {
                existing.title = item.title.clone();
                if item.hot_score > existing.hot_score {
                    existing.hot_score = item.hot_score;
                }
                existing.metric_label = item.metric_label.clone();
                if item.summary.len() > existing.summary.len() {
                    existing.summary = item.summary.clone();
                }
                existing.also_seen_in = item.also_seen_in.clone();
                existing.fetched_at = item.fetched_at.clone();
            })
            .or_insert_with(|| item.clone());
    }

    // Cap pool at 2500 freshest items so disk stays tiny and load stays < 2ms
    let mut all: Vec<NewsItem> = map.into_values().collect();
    all.sort_by(|a, b| {
        b.published_date
            .cmp(&a.published_date)
            .then_with(|| b.hot_score.total_cmp(&a.hot_score))
    });
    all.truncate(2500);

    if let Ok(text) = serde_json::to_string(&all) {
        let _ = atomic_write(&path, &text);
    }
    items.len()
}

fn load_all_from_pool(output_dir: &Path) -> Vec<NewsItem> {
    let path = pool_path(output_dir);
    let Ok(text) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<NewsItem>>(&text).unwrap_or_default()
}

pub fn load_from_pool(output_dir: &Path, cutoff_date: &str, region: &str) -> Vec<NewsItem> {
    let mut items: Vec<NewsItem> = load_all_from_pool(output_dir)
        .into_iter()
        .filter(|it| it.published_date.as_str() >= cutoff_date)
        .filter(|it| region == "all" || it.region == region)
        .map(NewsItem::with_category_label)
        .collect();
    items.sort_by(|a, b| {
        b.published_date
            .cmp(&a.published_date)
            .then_with(|| b.hot_score.total_cmp(&a.hot_score))
    });
    items
}

pub fn save_to_json(
    output_dir: &Path,
    items: &[NewsItem],
    statuses: &[SourceStatus],
    cutoff: DateTime<FixedOffset>,
    now: DateTime<FixedOffset>,
    days: i64,
    keyword: Option<&str>,
) -> PathBuf {
    let date_tag = now.format("%Y-%m-%d").to_string();
    let dated_path = output_dir.join(format!("weekly_news_{date_tag}.json"));
    let latest_path = output_dir.join("latest.json");

    let payload = json!({
        "generated_at": now.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        "window_days": days,
        "window_start": cutoff.format("%Y-%m-%d %H:%M:%S").to_string(),
        "window_end": now.format("%Y-%m-%d %H:%M:%S").to_string(),
        "keyword_filter": keyword.unwrap_or(""),
        "summary_stats": {
            "total_items": items.len(),
            "domestic_count": items.iter().filter(|i| i.region == "domestic").count(),
            "international_count": items.iter().filter(|i| i.region == "international").count(),
            "sources_ok": statuses.iter().filter(|s| s.ok).count(),
            "sources_total": statuses.len(),
        },
        "source_status": statuses,
        "items": items,
    });

    if let Ok(text) = serde_json::to_string_pretty(&payload) {
        let _ = atomic_write(&dated_path, &text);
        let _ = atomic_write(&latest_path, &text);
    }
    dated_path
}
