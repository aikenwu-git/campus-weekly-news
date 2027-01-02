use serde::{Deserialize, Serialize};

pub fn category_label(category: &str) -> &'static str {
    match category {
        "domestic" => "国内要闻",
        "international" => "国际要闻",
        "tech_finance" => "科技财经",
        "society_edu" => "社会科教",
        "custom" => "共享导入",
        _ => "资讯",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsItem {
    pub id: String,
    pub region: String,
    pub category: String,
    pub source: String,
    pub publisher: String,
    pub title: String,
    pub url: String,
    pub published_at: String,
    pub published_date: String,
    pub hot_score: f64,
    pub metric_label: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub fetched_at: String,
    #[serde(default)]
    pub also_seen_in: Vec<String>,
    #[serde(default)]
    pub category_label: String,
}

impl NewsItem {
    pub fn with_category_label(mut self) -> Self {
        self.category_label = category_label(&self.category).to_string();
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceStatus {
    pub name: String,
    pub region: String,
    pub ok: bool,
    pub fetched_count: usize,
    pub kept_count: usize,
    pub elapsed_ms: u64,
    #[serde(default = "default_true")]
    pub campus_direct: bool,
    #[serde(default)]
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomSource {
    pub name: String,
    pub url: String,
    #[serde(default = "default_domestic")]
    pub region: String,
    #[serde(default = "default_custom")]
    pub category: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CustomConfig {
    #[serde(default)]
    pub proxy_url: String,
    #[serde(default)]
    pub sources: Vec<CustomSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiSettings {
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default = "default_days")]
    pub days: i64,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default = "default_sort")]
    pub sort: String,
    #[serde(default = "default_categories")]
    pub categories: Vec<String>,
    #[serde(default = "default_true")]
    pub strict: bool,
    #[serde(default = "default_true")]
    pub safe_intl: bool,
    #[serde(default = "default_true")]
    pub clean_title: bool,
    #[serde(default = "default_true")]
    pub auto_fetch: bool,
    #[serde(default = "default_prefix_line")]
    pub prefix_line: String,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            limit: default_limit(),
            days: default_days(),
            mode: default_mode(),
            sort: default_sort(),
            categories: default_categories(),
            strict: true,
            safe_intl: true,
            clean_title: true,
            auto_fetch: true,
            prefix_line: default_prefix_line(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_limit() -> usize {
    45
}

fn default_days() -> i64 {
    7
}

fn default_mode() -> String {
    "campus".to_string()
}

fn default_sort() -> String {
    "balanced".to_string()
}

fn default_categories() -> Vec<String> {
    vec![
        "domestic".into(),
        "international".into(),
        "tech_finance".into(),
        "society_edu".into(),
        "custom".into(),
    ]
}

fn default_prefix_line() -> String {
    "gztv.com/news".to_string()
}

fn default_domestic() -> String {
    "domestic".to_string()
}

fn default_custom() -> String {
    "custom".to_string()
}
