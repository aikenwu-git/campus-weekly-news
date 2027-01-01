"""Data models for normalized hard-news items and source diagnostics."""

from dataclasses import asdict, dataclass, field
from typing import Any, Dict, List


CATEGORY_LABELS = {
    "domestic": "国内要闻",
    "international": "国际要闻",
    "tech_finance": "科技财经",
    "society_edu": "社会科教",
    "custom": "共享导入",
}


@dataclass
class NewsItem:
    id: str
    region: str          # "domestic" | "international"
    category: str        # "domestic" | "international" | "tech_finance" | "society_edu" | "custom"
    source: str          # Feed / channel name
    publisher: str       # Specific authoritative publisher
    title: str
    url: str
    published_at: str    # ISO 8601 string in UTC+8
    published_date: str  # YYYY-MM-DD
    hot_score: float     # Quality + importance score
    metric_label: str    # Category / source badge
    summary: str = ""
    fetched_at: str = ""
    also_seen_in: List[str] = field(default_factory=list)

    def to_dict(self) -> Dict[str, Any]:
        d = asdict(self)
        d["category_label"] = CATEGORY_LABELS.get(self.category, self.category)
        return d


@dataclass
class SourceStatus:
    name: str
    region: str
    ok: bool
    fetched_count: int
    kept_count: int
    elapsed_ms: int
    campus_direct: bool = True
    error: str = ""

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)
