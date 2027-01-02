use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use regex::Regex;

use crate::models::NewsItem;

fn leading_bracket_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\s*(?:[（(][^（）()]{1,32}[）)]|[【\[][^【】\[\]]{1,32}[】\]])\s*")
            .expect("valid leading bracket regex")
    })
}

fn trailing_bracket_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\s*(?:[（(][^（）()]{1,32}[）)]|[【\[][^【】\[\]]{1,32}[】\]])\s*$")
            .expect("valid trailing bracket regex")
    })
}

fn pure_ascii_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[（(\[]\s*[A-Za-z0-9.+\-]{1,8}\s*[）)\]]$").expect("valid ascii tag regex")
    })
}

fn bar_split_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s*[｜|丨]\s*").expect("valid bar split regex"))
}

fn terms_split_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[,，、;；\s]+").expect("valid terms regex"))
}

const NOISE_PATTERNS: &[&str] = &[
    "冲上热搜", "热搜第一", "登上热搜", "网友刷屏", "追星", "官宣恋情", "绯闻", "粉丝",
    "八卦", "综艺", "塌房", "红毯", "造型曝光", "生图", "大片", "穿搭", "种草",
    "好物推荐", "优惠券", "抽奖", "福利来了", "年度阅读报告", "点击领取", "直播预告",
    "今晚播出", "今晚九点档", "敬请期待", "早安", "晚安", "微视频", "图集", "高清大图",
    "组图", "短视频", "辟谣｜",
];

const DOMESTIC_TRUSTED_SOURCE_PREFIXES: &[&str] = &["央视网", "中新网", "新浪", "IT之家"];

const INTL_SENSITIVE_DIRECT_TERMS: &[&str] = &[
    "强权", "极权", "专制", "独裁", "威权", "中共", "共产党", "政权",
    "六四", "天安门", "法轮功", "达赖", "藏独", "疆独", "台独", "港独",
    "集中营", "再教育营", "维吾尔", "人权迫害", "异见人士", "异议人士",
    "政治犯", "言论审查", "新闻审查", "网络审查", "政治清洗", "政变",
    "颠覆政权", "反共", "民主运动", "镇压抗议", "国安法打压", "武统",
    "入侵台湾", "中国崩溃", "体制崩溃", "牢不可破的强权",
    "ccp", "chinese communist", "communist party of china", "xi jinping",
    "tiananmen", "uyghur", "uighur", "xinjiang", "falun gong", "dalai lama",
    "tibetan independence", "taiwan independence", "hong kong crackdown",
    "hong kong protest", "national security law", "dissident", "political prisoner",
    "authoritarian", "totalitarian", "dictator", "dictatorship", "autocrat",
    "regime collapse", "human rights abuse", "forced labor", "censorship",
    "pro-democracy", "china crackdown", "beijing crackdown", "invade taiwan",
    "taiwan invasion", "political purge",
];

const INTL_CHINA_SUBJECT_TERMS: &[&str] = &[
    "中国", "中方", "北京", "大陆", "两岸", "台湾", "香港", "澳门",
    "china", "chinese", "beijing", "prc", "taiwan", "hong kong",
];

const INTL_CHINA_NEGATIVE_FRAME_TERMS: &[&str] = &[
    "苏联", "崩溃", "脆弱", "威胁", "野心", "霸权", "渗透", "间谍",
    "打压", "监控", "洗脑", "宣传战", "倒退", "危机四伏", "清算", "镇压",
    "人权", "自由倒退", "制裁中国", "脱钩断链", "敌对", "恐吓", "胁迫",
    "soviet", "fragile", "brittle", "collapse", "threat", "spy", "espionage",
    "surveillance", "propaganda", "aggression", "coercion", "coerce",
    "backslide", "repression", "suppress", "suppression", "human rights",
    "sanction", "intimidation", "purge", "crackdown", "tyranny",
];

const HARD_NEWS_BOOST_TERMS: &[&str] = &[
    "发布", "出台", "实施", "通过", "启动", "通车", "发射", "突破", "公布", "签署",
    "宣布", "达成", "获批", "优化", "调整", "增长", "下降", "同比", "首次", "全球",
    "联合国", "教育部", "科技部", "外交部", "国家统计局", "央行", "关税", "协议",
    "峰会", "人工智能", "AI", "新能源", "航天", "高校",
];

pub fn clean_news_title(title: &str) -> String {
    let mut text = title.trim().to_string();
    if text.is_empty() {
        return String::new();
    }

    for _ in 0..4 {
        let before = text.clone();

        if let Some(m) = leading_bracket_re().find(&text) {
            let cand = text[m.end()..].trim();
            if cand.chars().count() >= 6 {
                text = cand.to_string();
            }
        }

        if let Some(m) = trailing_bracket_re().find(&text) {
            let tag = m.as_str().trim();
            let cand = text[..m.start()].trim();
            if cand.chars().count() >= 6 && !pure_ascii_tag_re().is_match(tag) {
                text = cand.to_string();
            }
        }

        if text.contains('｜') || text.contains('|') || text.contains('丨') {
            let parts: Vec<&str> = bar_split_re()
                .split(&text)
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect();
            if parts.len() >= 2 {
                let left = parts[0];
                let right = parts[parts.len() - 1];
                let right_all = parts[1..].join(" ").trim().to_string();
                let left_all = parts[..parts.len() - 1].join(" ").trim().to_string();

                let right_len = right.chars().count();
                let left_len = left.chars().count();
                let left_all_len = left_all.chars().count();
                let right_all_len = right_all.chars().count();

                let right_has_punct = right.contains('？')
                    || right.contains('！')
                    || right.contains('，')
                    || right.contains('：');

                if right_len <= 14
                    && left_all_len >= 10
                    && left_all_len >= right_len + 3
                    && !right_has_punct
                {
                    text = left_all;
                } else if right_all_len >= 7 && (left_len <= 22 || right_all_len >= left_len) {
                    text = right_all;
                }
            }
        }

        text = text
            .trim_matches(|c: char| matches!(c, ' ' | '\t' | '\r' | '\n' | '｜' | '|' | '丨' | '·' | '—' | '-'))
            .to_string();

        if text == before {
            break;
        }
    }

    if text.is_empty() {
        title.trim().to_string()
    } else {
        text
    }
}

pub fn is_overseas_source(item: &NewsItem) -> bool {
    let src = item.source.trim();
    if DOMESTIC_TRUSTED_SOURCE_PREFIXES
        .iter()
        .any(|prefix| src.starts_with(prefix))
    {
        return false;
    }
    // User-imported domestic custom feeds are not overseas media
    if item.category == "custom" && item.region == "domestic" {
        return false;
    }
    true
}

pub fn is_safe_international_news(item: &NewsItem) -> bool {
    if !is_overseas_source(item) {
        return true;
    }

    let text = format!("{} {}", item.title, item.summary).to_lowercase();
    if INTL_SENSITIVE_DIRECT_TERMS.iter().any(|term| text.contains(term)) {
        return false;
    }

    if INTL_CHINA_SUBJECT_TERMS.iter().any(|subj| text.contains(subj))
        && INTL_CHINA_NEGATIVE_FRAME_TERMS.iter().any(|neg| text.contains(neg))
    {
        return false;
    }

    true
}

fn normalize_title(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn char_ngrams(text: &str, n: usize) -> HashSet<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return HashSet::new();
    }
    if chars.len() <= n {
        let mut s = HashSet::with_capacity(1);
        s.insert(text.to_string());
        return s;
    }
    let mut out = HashSet::with_capacity(chars.len() - n + 1);
    for w in chars.windows(n) {
        out.insert(w.iter().collect());
    }
    out
}

fn parse_terms(raw: Option<&str>) -> Vec<String> {
    let Some(s) = raw else {
        return Vec::new();
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    terms_split_re()
        .split(trimmed)
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty())
        .collect()
}

pub fn is_substantive_news(item: &NewsItem) -> bool {
    let title = item.title.trim();
    let cjk_count = title
        .chars()
        .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c))
        .count();
    let char_len = title.chars().count();

    if cjk_count > 0 {
        if char_len < 9 {
            return false;
        }
    } else if title.split_whitespace().count() < 4 {
        return false;
    }

    let lower_t = title.to_lowercase();
    if NOISE_PATTERNS
        .iter()
        .any(|bad| lower_t.contains(&bad.to_lowercase()))
    {
        return false;
    }

    if title.ends_with('？')
        && char_len < 16
        && !["为何", "如何", "是否", "能否"].iter().any(|k| title.contains(k))
    {
        return false;
    }

    true
}

fn apply_quality_boost(item: &NewsItem) -> f64 {
    let mut score = item.hot_score;
    let text = format!("{} {}", item.title, item.summary);
    let hits = HARD_NEWS_BOOST_TERMS
        .iter()
        .filter(|term| text.contains(**term))
        .count();
    score += ((hits as f64) * 5.0).min(24.0);
    let tlen = item.title.chars().count();
    if (12..=36).contains(&tlen) {
        score += 8.0;
    }
    if item.summary.chars().count() >= 25 {
        score += 5.0;
    }
    (score * 100.0).round() / 100.0
}

#[derive(Debug, Clone)]
pub struct RankOptions<'a> {
    pub keyword: Option<&'a str>,
    pub exclude_keyword: Option<&'a str>,
    pub categories: Option<&'a [String]>,
    pub strict_news: bool,
    pub clean_titles: bool,
    pub safe_intl_filter: bool,
    pub sort_mode: &'a str,
    pub limit: Option<usize>,
}

pub fn deduplicate_and_rank(items: &[NewsItem], opts: &RankOptions<'_>) -> Vec<NewsItem> {
    let inc_terms = parse_terms(opts.keyword);
    let exc_terms = parse_terms(opts.exclude_keyword);
    let cat_set: Option<HashSet<&str>> = opts
        .categories
        .filter(|c| !c.is_empty())
        .map(|c| c.iter().map(String::as_str).collect());

    let mut filtered: Vec<NewsItem> = Vec::with_capacity(items.len());
    for raw in items {
        let mut item = raw.clone();
        if let Some(ref cats) = cat_set {
            if !cats.contains(item.category.as_str()) {
                continue;
            }
        }
        if opts.safe_intl_filter && !is_safe_international_news(&item) {
            continue;
        }
        if opts.strict_news && item.category != "custom" && !is_substantive_news(&item) {
            continue;
        }

        if opts.clean_titles {
            let cleaned = clean_news_title(&item.title);
            if !cleaned.is_empty() {
                item.title = cleaned;
            }
            if opts.strict_news && item.category != "custom" && !is_substantive_news(&item) {
                continue;
            }
        }

        let haystack = format!(
            "{} {} {} {}",
            item.title, item.summary, item.publisher, item.source
        )
        .to_lowercase();
        if !inc_terms.is_empty() && !inc_terms.iter().any(|t| haystack.contains(t.as_str())) {
            continue;
        }
        if !exc_terms.is_empty() && exc_terms.iter().any(|t| haystack.contains(t.as_str())) {
            continue;
        }

        item.hot_score = apply_quality_boost(&item);
        filtered.push(item.with_category_label());
    }

    filtered.sort_by(|a, b| {
        b.hot_score
            .total_cmp(&a.hot_score)
            .then_with(|| b.published_at.cmp(&a.published_at))
    });

    let mut kept: Vec<NewsItem> = Vec::new();
    let mut kept_norms: Vec<String> = Vec::new();
    let mut kept_grams: Vec<HashSet<String>> = Vec::new();
    let mut gram_index: HashMap<String, Vec<usize>> = HashMap::new();
    let mut seen_urls: HashMap<String, usize> = HashMap::new();
    let mut seen_exact: HashMap<String, usize> = HashMap::new();

    for item in filtered {
        let norm_url = item.url.split('#').next().unwrap_or("").trim().to_string();
        let norm_title = normalize_title(&item.title);
        let grams = char_ngrams(&norm_title, 3);

        let mut matched_idx: Option<usize> = None;
        if !norm_url.is_empty() && norm_url != "#" {
            if let Some(&idx) = seen_urls.get(&norm_url) {
                matched_idx = Some(idx);
            }
        }
        if matched_idx.is_none() && !norm_title.is_empty() {
            if let Some(&idx) = seen_exact.get(&norm_title) {
                matched_idx = Some(idx);
            }
        }
        if matched_idx.is_none() && !grams.is_empty() {
            let mut overlap_counts: HashMap<usize, usize> = HashMap::new();
            for g in &grams {
                if let Some(indices) = gram_index.get(g) {
                    for &idx in indices {
                        *overlap_counts.entry(idx).or_insert(0) += 1;
                    }
                }
            }
            for (idx, shared) in overlap_counts {
                if shared < 2 && grams.len() >= 4 {
                    continue;
                }
                let existing_norm = &kept_norms[idx];
                if norm_title.chars().count() >= 8
                    && existing_norm.chars().count() >= 8
                    && (existing_norm.contains(&norm_title) || norm_title.contains(existing_norm))
                {
                    matched_idx = Some(idx);
                    break;
                }
                let union_len = grams.len() + kept_grams[idx].len() - shared;
                if union_len > 0 && (shared as f64 / union_len as f64) >= 0.65 {
                    matched_idx = Some(idx);
                    break;
                }
            }
        }

        if let Some(idx) = matched_idx {
            let primary = &mut kept[idx];
            if item.source != primary.source && !primary.also_seen_in.contains(&item.source) {
                primary.also_seen_in.push(item.source);
                primary.hot_score = ((primary.hot_score + 16.0) * 100.0).round() / 100.0;
            }
            if primary.summary.is_empty() && !item.summary.is_empty() {
                primary.summary = item.summary;
            }
            continue;
        }

        let new_idx = kept.len();
        if !norm_url.is_empty() && norm_url != "#" {
            seen_urls.insert(norm_url, new_idx);
        }
        if !norm_title.is_empty() {
            seen_exact.insert(norm_title.clone(), new_idx);
        }
        for g in &grams {
            gram_index.entry(g.clone()).or_default().push(new_idx);
        }
        kept.push(item);
        kept_norms.push(norm_title);
        kept_grams.push(grams);
    }

    select_items(&kept, opts.sort_mode, opts.limit)
}

pub fn select_items(kept: &[NewsItem], sort_mode: &str, limit: Option<usize>) -> Vec<NewsItem> {
    let mut items = kept.to_vec();
    if sort_mode == "latest" {
        items.sort_by(|a, b| {
            b.published_at
                .cmp(&a.published_at)
                .then_with(|| b.hot_score.total_cmp(&a.hot_score))
        });
        if let Some(lim) = limit.filter(|&l| l > 0) {
            items.truncate(lim);
        }
        return items;
    }

    if sort_mode == "score" {
        items.sort_by(|a, b| {
            b.hot_score
                .total_cmp(&a.hot_score)
                .then_with(|| b.published_at.cmp(&a.published_at))
        });
        if let Some(lim) = limit.filter(|&l| l > 0) {
            items.truncate(lim);
        }
        return items;
    }

    // Default: "balanced" — round-robin across dates and categories
    let Some(lim) = limit.filter(|&l| l > 0 && l < items.len()) else {
        items.sort_by(|a, b| {
            b.published_date
                .cmp(&a.published_date)
                .then_with(|| b.hot_score.total_cmp(&a.hot_score))
        });
        return items;
    };

    let mut by_date_cat: HashMap<String, HashMap<String, Vec<NewsItem>>> = HashMap::new();
    for item in items {
        by_date_cat
            .entry(item.published_date.clone())
            .or_default()
            .entry(item.category.clone())
            .or_default()
            .push(item);
    }

    let mut dates: Vec<String> = by_date_cat.keys().cloned().collect();
    dates.sort_by(|a, b| b.cmp(a));

    for cat_map in by_date_cat.values_mut() {
        for bucket in cat_map.values_mut() {
            bucket.sort_by(|a, b| b.hot_score.total_cmp(&a.hot_score));
        }
    }

    let cat_order = ["domestic", "international", "tech_finance", "society_edu", "custom"];
    let mut selected: Vec<NewsItem> = Vec::with_capacity(lim);
    let mut used_ids: HashSet<String> = HashSet::with_capacity(lim);

    let mut made_progress = true;
    while selected.len() < lim && made_progress {
        made_progress = false;
        for &cat in &cat_order {
            for d in &dates {
                if selected.len() >= lim {
                    break;
                }
                if let Some(bucket) = by_date_cat.get_mut(d).and_then(|m| m.get_mut(cat)) {
                    if !bucket.is_empty() {
                        let cand = bucket.remove(0);
                        if used_ids.insert(cand.id.clone()) {
                            selected.push(cand);
                            made_progress = true;
                        }
                    }
                }
            }
        }
    }

    selected.sort_by(|a, b| {
        b.published_date
            .cmp(&a.published_date)
            .then_with(|| b.hot_score.total_cmp(&a.hot_score))
    });
    selected
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(source: &str, title: &str) -> NewsItem {
        NewsItem {
            id: "1".into(),
            region: "international".into(),
            category: "international".into(),
            source: source.into(),
            publisher: source.into(),
            title: title.into(),
            url: "https://example.com/1".into(),
            published_at: "2027-01-01T12:00:00+08:00".into(),
            published_date: "2027-01-01".into(),
            hot_score: 90.0,
            metric_label: "国际要闻".into(),
            summary: String::new(),
            fetched_at: String::new(),
            also_seen_in: Vec::new(),
            category_label: "国际要闻".into(),
        }
    }

    #[test]
    fn cleans_editorial_brackets_and_preserves_mid_parens() {
        assert_eq!(
            clean_news_title("【央视快评】中欧班列（西安）年度开行量突破5000列（年终特稿）"),
            "中欧班列（西安）年度开行量突破5000列"
        );
        assert_eq!(
            clean_news_title("校馆弦歌｜高校联合实验室发布新一代人工智能开源模型"),
            "高校联合实验室发布新一代人工智能开源模型"
        );
    }

    #[test]
    fn filters_sensitive_overseas_but_never_domestic() {
        let bad_intl = sample_item(
            "BBC World News",
            "从苏联到中国，为何看似牢不可破的强权可能比想像中脆弱？",
        );
        assert!(!is_safe_international_news(&bad_intl));

        let good_intl = sample_item(
            "BBC World News",
            "Global renewable energy capacity reaches record high in annual UN report",
        );
        assert!(is_safe_international_news(&good_intl));

        let domestic = sample_item(
            "央视网·国内要闻",
            "外交部就中美经贸磋商与地区和平稳定发表声明",
        );
        assert!(is_safe_international_news(&domestic));
    }
}
