use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset};

use crate::models::{category_label, NewsItem, SourceStatus};

fn escape_md(text: &str) -> String {
    text.replace('[', "\\[")
        .replace(']', "\\]")
        .replace('|', "\\|")
        .trim()
        .to_string()
}

fn take_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

fn format_item_line(idx: usize, item: &NewsItem) -> String {
    let title = escape_md(&item.title);
    let pub_time: String = item
        .published_at
        .chars()
        .skip(5)
        .take(11)
        .collect::<String>()
        .replace('T', " ");
    let cat_cn = category_label(&item.category);
    let mut meta_parts = vec![cat_cn.to_string(), item.publisher.clone()];
    if !item.also_seen_in.is_empty() {
        let extra: Vec<&str> = item.also_seen_in.iter().take(2).map(String::as_str).collect();
        meta_parts.push(format!(
            "多源报道(+{}: {})",
            item.also_seen_in.len(),
            extra.join("、")
        ));
    }
    meta_parts.push(pub_time);
    format!(
        "{idx}. [{title}]({}) — *{}*",
        item.url,
        meta_parts.join(" | ")
    )
}

fn group_by_date<'a>(items: &[&'a NewsItem]) -> Vec<(String, Vec<&'a NewsItem>)> {
    let mut grouped: BTreeMap<String, Vec<&NewsItem>> = BTreeMap::new();
    for &item in items {
        grouped
            .entry(item.published_date.clone())
            .or_default()
            .push(item);
    }
    let mut out: Vec<(String, Vec<&NewsItem>)> = grouped.into_iter().rev().collect();
    for (_, list) in &mut out {
        list.sort_by(|a, b| b.hot_score.total_cmp(&a.hot_score));
    }
    out
}

pub fn build_ticker_text(items: &[NewsItem], separator: &str, include_tag: bool) -> String {
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            if include_tag {
                let tag = take_chars(category_label(&item.category), 2);
                format!("【{tag}】{}", item.title)
            } else {
                item.title.clone()
            }
        })
        .collect();
    parts.join(separator)
}

#[allow(clippy::too_many_arguments)]
pub fn generate_markdown_report(
    output_dir: &Path,
    items: &[NewsItem],
    statuses: &[SourceStatus],
    cutoff: DateTime<FixedOffset>,
    now: DateTime<FixedOffset>,
    days: i64,
    keyword: Option<&str>,
    prefix_line: &str,
) -> (PathBuf, String) {
    let _ = fs::create_dir_all(output_dir);
    let date_tag = now.format("%Y-%m-%d").to_string();
    let dated_path = output_dir.join(format!("weekly_news_{date_tag}.md"));
    let latest_path = output_dir.join("latest.md");

    let domestic_news: Vec<&NewsItem> = items.iter().filter(|i| i.region == "domestic").collect();
    let intl_news: Vec<&NewsItem> = items.iter().filter(|i| i.region == "international").collect();

    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("# 过去 {days} 天国内外新闻精选周报"));
    lines.push(String::new());
    lines.push(format!(
        "- **覆盖时间**：`{}` ~ `{}` (UTC+8)",
        cutoff.format("%Y-%m-%d %H:%M"),
        now.format("%Y-%m-%d %H:%M")
    ));
    lines.push(format!(
        "- **生成时间**：`{}`",
        now.format("%Y-%m-%d %H:%M:%S")
    ));
    if let Some(kw) = keyword.filter(|k| !k.trim().is_empty()) {
        lines.push(format!("- **关键词过滤**：`{kw}`"));
    }
    lines.push(format!(
        "- **精选真新闻总计**：`{}` 条（国内 `{}` 条 · 国际 `{}` 条）",
        items.len(),
        domestic_news.len(),
        intl_news.len()
    ));
    if !statuses.is_empty() {
        let ok_sources = statuses.iter().filter(|s| s.ok).count();
        lines.push(format!(
            "- **数据源状态**：`{ok_sources}/{}` 抓取成功",
            statuses.len()
        ));
    }
    lines.push(String::new());

    if !items.is_empty() {
        lines.push("## 📰 精选新闻标题（可直接复制）".into());
        lines.push(String::new());
        lines.push("```text".into());
        let trimmed_prefix = prefix_line.trim();
        if !trimmed_prefix.is_empty() {
            lines.push(trimmed_prefix.to_string());
        }
        for it in items {
            lines.push(it.title.clone());
        }
        lines.push("```".into());
        lines.push(String::new());
    }

    if !domestic_news.is_empty() {
        lines.push(format!("## 🇨🇳 过去 {days} 天国内要闻与科技科教（按日期）"));
        lines.push(String::new());
        for (d, d_items) in group_by_date(&domestic_news) {
            lines.push(format!("### {d}（{} 条）", d_items.len()));
            lines.push(String::new());
            for (idx, item) in d_items.into_iter().take(20).enumerate() {
                lines.push(format_item_line(idx + 1, item));
            }
            lines.push(String::new());
        }
    }

    if !intl_news.is_empty() {
        lines.push(format!("## 🌍 过去 {days} 天国际要闻（按日期）"));
        lines.push(String::new());
        for (d, d_items) in group_by_date(&intl_news) {
            lines.push(format!("### {d}（{} 条）", d_items.len()));
            lines.push(String::new());
            for (idx, item) in d_items.into_iter().take(20).enumerate() {
                lines.push(format_item_line(idx + 1, item));
            }
            lines.push(String::new());
        }
    }

    if !statuses.is_empty() {
        lines.push("## 📡 数据源抓取明细".into());
        lines.push(String::new());
        lines.push(format!(
            "| 区域 | 数据源 | 校园直连 | 状态 | 原始条数 | 近{days}天保留 | 耗时 |"
        ));
        lines.push("| --- | --- | :---: | --- | ---: | ---: | ---: |".into());
        for s in statuses {
            let region_cn = if s.region == "domestic" { "国内" } else { "国际" };
            let direct_cn = if s.campus_direct { "免代理" } else { "配合代理" };
            let st_str = if s.ok {
                "✅ 正常".to_string()
            } else {
                format!("❌ 失败 ({})", escape_md(&take_chars(&s.error, 35)))
            };
            lines.push(format!(
                "| {region_cn} | {} | {direct_cn} | {st_str} | {} | {} | {} ms |",
                s.name, s.fetched_count, s.kept_count, s.elapsed_ms
            ));
        }
        lines.push(String::new());
    }

    let content = lines.join("\n");
    let _ = fs::write(&dated_path, content.as_bytes());
    let _ = fs::write(&latest_path, content.as_bytes());
    (dated_path, content)
}
