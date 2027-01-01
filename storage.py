"""SQLite and JSON persistence for weekly trending news."""

from __future__ import annotations

import json
import sqlite3
from datetime import datetime
from pathlib import Path
from typing import Dict, List, Optional

from models import NewsItem, SourceStatus


def init_db(db_path: Path) -> None:
    db_path.parent.mkdir(parents=True, exist_ok=True)
    with sqlite3.connect(db_path) as conn:
        conn.execute(
            """
            CREATE TABLE IF NOT EXISTS news_items (
                id TEXT PRIMARY KEY,
                region TEXT NOT NULL,
                category TEXT NOT NULL,
                source TEXT NOT NULL,
                publisher TEXT NOT NULL,
                title TEXT NOT NULL,
                url TEXT NOT NULL,
                published_at TEXT NOT NULL,
                published_date TEXT NOT NULL,
                hot_score REAL NOT NULL,
                metric_label TEXT NOT NULL,
                summary TEXT NOT NULL DEFAULT '',
                also_seen_in TEXT NOT NULL DEFAULT '[]',
                first_seen_at TEXT NOT NULL,
                last_seen_at TEXT NOT NULL
            )
            """
        )
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_news_date_region "
            "ON news_items (published_date DESC, region, hot_score DESC)"
        )
        conn.commit()


def save_to_sqlite(db_path: Path, items: List[NewsItem]) -> int:
    init_db(db_path)
    with sqlite3.connect(db_path) as conn:
        for item in items:
            conn.execute(
                """
                INSERT INTO news_items (
                    id, region, category, source, publisher, title, url,
                    published_at, published_date, hot_score, metric_label,
                    summary, also_seen_in, first_seen_at, last_seen_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    hot_score = MAX(news_items.hot_score, excluded.hot_score),
                    metric_label = excluded.metric_label,
                    summary = CASE
                        WHEN LENGTH(excluded.summary) > LENGTH(news_items.summary)
                        THEN excluded.summary
                        ELSE news_items.summary
                    END,
                    also_seen_in = excluded.also_seen_in,
                    last_seen_at = excluded.last_seen_at
                """,
                (
                    item.id,
                    item.region,
                    item.category,
                    item.source,
                    item.publisher,
                    item.title,
                    item.url,
                    item.published_at,
                    item.published_date,
                    item.hot_score,
                    item.metric_label,
                    item.summary,
                    json.dumps(item.also_seen_in, ensure_ascii=False),
                    item.fetched_at,
                    item.fetched_at,
                ),
            )
        conn.commit()
    return len(items)


def load_from_sqlite(
    db_path: Path, cutoff_date: str, region: str = "all"
) -> List[NewsItem]:
    if not db_path.exists():
        return []
    query = """
        SELECT id, region, category, source, publisher, title, url,
               published_at, published_date, hot_score, metric_label,
               summary, also_seen_in, last_seen_at
        FROM news_items
        WHERE published_date >= ?
    """
    params: List[str] = [cutoff_date]
    if region != "all":
        query += " AND region = ?"
        params.append(region)
    query += " ORDER BY published_date DESC, hot_score DESC"

    items: List[NewsItem] = []
    with sqlite3.connect(db_path) as conn:
        for row in conn.execute(query, params):
            items.append(
                NewsItem(
                    id=row[0],
                    region=row[1],
                    category=row[2],
                    source=row[3],
                    publisher=row[4],
                    title=row[5],
                    url=row[6],
                    published_at=row[7],
                    published_date=row[8],
                    hot_score=float(row[9]),
                    metric_label=row[10],
                    summary=row[11] or "",
                    also_seen_in=json.loads(row[12] or "[]"),
                    fetched_at=row[13] or "",
                )
            )
    return items


def save_to_json(
    output_dir: Path,
    items: List[NewsItem],
    statuses: List[SourceStatus],
    cutoff: datetime,
    now: datetime,
    days: int,
    keyword: Optional[str] = None,
) -> Path:
    output_dir.mkdir(parents=True, exist_ok=True)
    date_tag = now.strftime("%Y-%m-%d")
    dated_path = output_dir / f"weekly_news_{date_tag}.json"
    latest_path = output_dir / "latest.json"

    payload: Dict[str, object] = {
        "generated_at": now.isoformat(timespec="seconds"),
        "window_days": days,
        "window_start": cutoff.strftime("%Y-%m-%d %H:%M:%S"),
        "window_end": now.strftime("%Y-%m-%d %H:%M:%S"),
        "keyword_filter": keyword or "",
        "summary_stats": {
            "total_items": len(items),
            "domestic_count": sum(1 for i in items if i.region == "domestic"),
            "international_count": sum(1 for i in items if i.region == "international"),
            "sources_ok": sum(1 for s in statuses if s.ok),
            "sources_total": len(statuses),
        },
        "source_status": [s.to_dict() for s in statuses],
        "items": [i.to_dict() for i in items],
    }

    text = json.dumps(payload, ensure_ascii=False, indent=2)
    dated_path.write_text(text, encoding="utf-8")
    latest_path.write_text(text, encoding="utf-8")
    return dated_path
