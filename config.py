"""Configuration for campus-direct authoritative news sources and optional global sources."""

from dataclasses import dataclass
from typing import List


@dataclass(frozen=True)
class RSSSource:
    name: str
    url: str
    region: str          # "domestic" | "international"
    category: str        # "domestic" | "international" | "tech_finance" | "society_edu" | "custom"
    weight: float = 1.0
    campus_direct: bool = True  # True = works in Chinese campus networks without VPN
    is_google_news: bool = False


@dataclass(frozen=True)
class CCTVSource:
    name: str
    channel: str
    pages: int
    region: str
    category: str
    weight: float = 1.35


@dataclass(frozen=True)
class SinaSource:
    name: str
    lid: int
    pages: int
    region: str
    category: str
    weight: float = 1.05


DEFAULT_DAYS = 7
DEFAULT_LIMIT = 45
REQUEST_TIMEOUT = 10
MAX_WORKERS = 12

USER_AGENT = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
    "AppleWebKit/537.36 (KHTML, like Gecko) "
    "Chrome/124.0.0.0 Safari/537.36"
)

# 央视网官方频道（免代理直连、权威硬新闻、支持分页覆盖过去7天）
CCTV_SOURCES: List[CCTVSource] = [
    CCTVSource("央视网·国内要闻", "china", pages=3, region="domestic", category="domestic", weight=1.45),
    CCTVSource("央视网·国际要闻", "world", pages=2, region="international", category="international", weight=1.45),
    CCTVSource("央视网·社会民生", "society", pages=2, region="domestic", category="society_edu", weight=1.30),
    CCTVSource("央视网·科技前沿", "tech", pages=1, region="domestic", category="tech_finance", weight=1.30),
    CCTVSource("央视网·财经资讯", "economy_zixun", pages=1, region="domestic", category="tech_finance", weight=1.30),
]

# 新浪正规新闻频道（免代理直连，补充近7天科技与环球财经）
SINA_SOURCES: List[SinaSource] = [
    SinaSource("新浪科技·正规资讯", lid=2515, pages=2, region="domestic", category="tech_finance", weight=1.05),
    SinaSource("新浪财经·环球市场", lid=2516, pages=2, region="international", category="tech_finance", weight=1.10),
]


def build_rss_sources(days: int = DEFAULT_DAYS, mode: str = "campus") -> List[RSSSource]:
    """Build authoritative RSS source list.

    mode="campus": Only China campus-network direct-access authoritative sources (no VPN required).
    mode="global": Campus sources + overseas direct media (requires proxy/VPN in mainland China).
    """
    d = max(1, days)
    window = f"{d}d"
    sources: List[RSSSource] = [
        # --- 免代理直连权威中文媒体（国内 + 国际 + 财经 + 社会 + 科教文化） ---
        RSSSource(
            name="中新网·国内要闻",
            url="https://www.chinanews.com.cn/rss/china.xml",
            region="domestic",
            category="domestic",
            weight=1.35,
            campus_direct=True,
        ),
        RSSSource(
            name="中新网·国际要闻",
            url="https://www.chinanews.com.cn/rss/world.xml",
            region="international",
            category="international",
            weight=1.35,
            campus_direct=True,
        ),
        RSSSource(
            name="中新网·财经要闻",
            url="https://www.chinanews.com.cn/rss/finance.xml",
            region="domestic",
            category="tech_finance",
            weight=1.20,
            campus_direct=True,
        ),
        RSSSource(
            name="中新网·社会民生",
            url="https://www.chinanews.com.cn/rss/society.xml",
            region="domestic",
            category="society_edu",
            weight=1.20,
            campus_direct=True,
        ),
        RSSSource(
            name="中新网·科教文化",
            url="https://www.chinanews.com.cn/rss/culture.xml",
            region="domestic",
            category="society_edu",
            weight=1.25,
            campus_direct=True,
        ),
        RSSSource(
            name="IT之家·科技资讯",
            url="https://www.ithome.com/rss/",
            region="domestic",
            category="tech_finance",
            weight=0.95,
            campus_direct=True,
        ),
    ]

    if mode == "global":
        sources.extend(
            [
                RSSSource(
                    name="BBC World News",
                    url="https://feeds.bbci.co.uk/news/world/rss.xml",
                    region="international",
                    category="international",
                    weight=1.35,
                    campus_direct=False,
                ),
                RSSSource(
                    name="The Guardian World",
                    url="https://www.theguardian.com/world/rss",
                    region="international",
                    category="international",
                    weight=1.30,
                    campus_direct=False,
                ),
                RSSSource(
                    name="NYTimes World",
                    url="https://rss.nytimes.com/services/xml/rss/nyt/World.xml",
                    region="international",
                    category="international",
                    weight=1.30,
                    campus_direct=False,
                ),
                RSSSource(
                    name="NPR World",
                    url="https://feeds.npr.org/1004/rss.xml",
                    region="international",
                    category="international",
                    weight=1.20,
                    campus_direct=False,
                ),
                RSSSource(
                    name="Al Jazeera",
                    url="https://www.aljazeera.com/xml/rss/all.xml",
                    region="international",
                    category="international",
                    weight=1.15,
                    campus_direct=False,
                ),
                RSSSource(
                    name=f"Google News 中文(近{d}天)",
                    url=f"https://news.google.com/rss/search?q=%E4%B8%AD%E5%9B%BD+when:{window}&hl=zh-CN&gl=CN&ceid=CN:zh-Hans",
                    region="domestic",
                    category="domestic",
                    weight=1.15,
                    campus_direct=False,
                    is_google_news=True,
                ),
                RSSSource(
                    name=f"Google News Global(近{d}天)",
                    url=f"https://news.google.com/rss/search?q=(world+OR+global+OR+economy)+when:{window}&hl=en-US&gl=US&ceid=US:en",
                    region="international",
                    category="international",
                    weight=1.15,
                    campus_direct=False,
                    is_google_news=True,
                ),
            ]
        )

    return sources
