#[derive(Debug, Clone)]
pub struct RssSource {
    pub name: String,
    pub url: String,
    pub region: String,
    pub category: String,
    pub weight: f64,
    pub campus_direct: bool,
    pub is_google_news: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct CctvSource {
    pub name: &'static str,
    pub channel: &'static str,
    pub pages: usize,
    pub region: &'static str,
    pub category: &'static str,
    pub weight: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct SinaSource {
    pub name: &'static str,
    pub lid: u32,
    pub pages: usize,
    pub region: &'static str,
    pub category: &'static str,
    pub weight: f64,
}

pub const DEFAULT_DAYS: i64 = 7;
pub const DEFAULT_LIMIT: usize = 45;
pub const REQUEST_TIMEOUT_SECS: u64 = 10;

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
    AppleWebKit/537.36 (KHTML, like Gecko) \
    Chrome/124.0.0.0 Safari/537.36";

pub const CCTV_SOURCES: &[CctvSource] = &[
    CctvSource { name: "央视网·国内要闻", channel: "china", pages: 3, region: "domestic", category: "domestic", weight: 1.45 },
    CctvSource { name: "央视网·国际要闻", channel: "world", pages: 2, region: "international", category: "international", weight: 1.45 },
    CctvSource { name: "央视网·社会民生", channel: "society", pages: 2, region: "domestic", category: "society_edu", weight: 1.30 },
    CctvSource { name: "央视网·科技前沿", channel: "tech", pages: 1, region: "domestic", category: "tech_finance", weight: 1.30 },
    CctvSource { name: "央视网·财经资讯", channel: "economy_zixun", pages: 1, region: "domestic", category: "tech_finance", weight: 1.30 },
];

pub const SINA_SOURCES: &[SinaSource] = &[
    SinaSource { name: "新浪科技·正规资讯", lid: 2515, pages: 2, region: "domestic", category: "tech_finance", weight: 1.05 },
    SinaSource { name: "新浪财经·环球市场", lid: 2516, pages: 2, region: "international", category: "tech_finance", weight: 1.10 },
];

pub fn build_rss_sources(days: i64, mode: &str) -> Vec<RssSource> {
    let window = format!("{}d", days.max(1));
    let mut sources = vec![
        RssSource {
            name: "中新网·国内要闻".into(),
            url: "https://www.chinanews.com.cn/rss/china.xml".into(),
            region: "domestic".into(),
            category: "domestic".into(),
            weight: 1.35,
            campus_direct: true,
            is_google_news: false,
        },
        RssSource {
            name: "中新网·国际要闻".into(),
            url: "https://www.chinanews.com.cn/rss/world.xml".into(),
            region: "international".into(),
            category: "international".into(),
            weight: 1.35,
            campus_direct: true,
            is_google_news: false,
        },
        RssSource {
            name: "中新网·财经要闻".into(),
            url: "https://www.chinanews.com.cn/rss/finance.xml".into(),
            region: "domestic".into(),
            category: "tech_finance".into(),
            weight: 1.20,
            campus_direct: true,
            is_google_news: false,
        },
        RssSource {
            name: "中新网·社会民生".into(),
            url: "https://www.chinanews.com.cn/rss/society.xml".into(),
            region: "domestic".into(),
            category: "society_edu".into(),
            weight: 1.20,
            campus_direct: true,
            is_google_news: false,
        },
        RssSource {
            name: "中新网·科教文化".into(),
            url: "https://www.chinanews.com.cn/rss/culture.xml".into(),
            region: "domestic".into(),
            category: "society_edu".into(),
            weight: 1.25,
            campus_direct: true,
            is_google_news: false,
        },
        RssSource {
            name: "IT之家·科技资讯".into(),
            url: "https://www.ithome.com/rss/".into(),
            region: "domestic".into(),
            category: "tech_finance".into(),
            weight: 0.95,
            campus_direct: true,
            is_google_news: false,
        },
    ];

    if mode == "global" {
        sources.extend([
            RssSource {
                name: "BBC World News".into(),
                url: "https://feeds.bbci.co.uk/news/world/rss.xml".into(),
                region: "international".into(),
                category: "international".into(),
                weight: 1.35,
                campus_direct: false,
                is_google_news: false,
            },
            RssSource {
                name: "The Guardian World".into(),
                url: "https://www.theguardian.com/world/rss".into(),
                region: "international".into(),
                category: "international".into(),
                weight: 1.30,
                campus_direct: false,
                is_google_news: false,
            },
            RssSource {
                name: "NYTimes World".into(),
                url: "https://rss.nytimes.com/services/xml/rss/nyt/World.xml".into(),
                region: "international".into(),
                category: "international".into(),
                weight: 1.30,
                campus_direct: false,
                is_google_news: false,
            },
            RssSource {
                name: "NPR World".into(),
                url: "https://feeds.npr.org/1004/rss.xml".into(),
                region: "international".into(),
                category: "international".into(),
                weight: 1.20,
                campus_direct: false,
                is_google_news: false,
            },
            RssSource {
                name: "Al Jazeera".into(),
                url: "https://www.aljazeera.com/xml/rss/all.xml".into(),
                region: "international".into(),
                category: "international".into(),
                weight: 1.15,
                campus_direct: false,
                is_google_news: false,
            },
            RssSource {
                name: format!("Google News 中文(近{}天)", days.max(1)),
                url: format!("https://news.google.com/rss/search?q=%E4%B8%AD%E5%9B%BD+when:{window}&hl=zh-CN&gl=CN&ceid=CN:zh-Hans"),
                region: "domestic".into(),
                category: "domestic".into(),
                weight: 1.15,
                campus_direct: false,
                is_google_news: true,
            },
            RssSource {
                name: format!("Google News Global(近{}天)", days.max(1)),
                url: format!("https://news.google.com/rss/search?q=(world+OR+global+OR+economy)+when:{window}&hl=en-US&gl=US&ceid=US:en"),
                region: "international".into(),
                category: "international".into(),
                weight: 1.15,
                campus_direct: false,
                is_google_news: true,
            },
        ]);
    }

    sources
}
