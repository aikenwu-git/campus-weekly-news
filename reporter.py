"""Markdown weekly digest and broadcast ticker text report generator."""

from __future__ import annotations

from collections import defaultdict
from datetime import datetime
from pathlib import Path
from typing import Dict, List, Optional

from models import CATEGORY_LABELS, NewsItem, SourceStatus


def _escape_md(text: str) -> str:
    return text.replace("[", "\\[").replace("]", "\\]").replace("|", "\\|").strip()


def _format_item_line(idx: int, item: NewsItem) -> str:
    title = _escape_md(item.title)
    pub_time = item.published_at[5:16].replace("T", " ")
    cat_cn = CATEGORY_LABELS.get(item.category, item.category)
    meta_parts = [cat_cn, item.publisher]
    if item.also_seen_in:
        extra = "、".join(item.also_seen_in[:2])
        meta_parts.append(f"多源报道(+{len(item.also_seen_in)}: {extra})")
    meta_parts.append(pub_time)
    meta = " | ".join(meta_parts)
    return f"{idx}. [{title}]({item.url}) — *{meta}*"


def _group_by_date(items: List[NewsItem]) -> Dict[str, List[NewsItem]]:
    grouped: Dict[str, List[NewsItem]] = defaultdict(list)
    for item in items:
        grouped[item.published_date].append(item)
    for date_key in grouped:
        grouped[date_key].sort(key=lambda x: x.hot_score, reverse=True)
    return dict(sorted(grouped.items(), reverse=True))


def build_ticker_text(
    items: List[NewsItem], separator: str = "   ◆   ", include_tag: bool = True
) -> str:
    parts: List[str] = []
    for item in items:
        if include_tag:
            tag = CATEGORY_LABELS.get(item.category, "资讯")[:2]
            parts.append(f"【{tag}】{item.title}")
        else:
            parts.append(item.title)
    return separator.join(parts)


def generate_markdown_report(
    output_dir: Path,
    items: List[NewsItem],
    statuses: List[SourceStatus],
    cutoff: datetime,
    now: datetime,
    days: int,
    max_per_day: int = 20,
    keyword: Optional[str] = None,
    prefix_line: str = "gztv.com/news",
) -> Path:
    output_dir.mkdir(parents=True, exist_ok=True)
    date_tag = now.strftime("%Y-%m-%d")
    dated_path = output_dir / f"weekly_news_{date_tag}.md"
    latest_path = output_dir / "latest.md"

    domestic_news = [i for i in items if i.region == "domestic"]
    intl_news = [i for i in items if i.region == "international"]

    lines: List[str] = []
    lines.append(f"# 过去 {days} 天国内外新闻精选周报")
    lines.append("")
    lines.append(
        f"- **覆盖时间**：`{cutoff.strftime('%Y-%m-%d %H:%M')}` ~ `{now.strftime('%Y-%m-%d %H:%M')}` (UTC+8)"
    )
    lines.append(f"- **生成时间**：`{now.strftime('%Y-%m-%d %H:%M:%S')}`")
    if keyword:
        lines.append(f"- **关键词过滤**：`{keyword}`")
    lines.append(
        f"- **精选真新闻总计**：`{len(items)}` 条（国内 `{len(domestic_news)}` 条 · 国际 `{len(intl_news)}` 条）"
    )
    if statuses:
        ok_sources = sum(1 for s in statuses if s.ok)
        lines.append(f"- **数据源状态**：`{ok_sources}/{len(statuses)}` 抓取成功")
    lines.append("")

    # 纯标题列表（可直接复制）
    if items:
        lines.append("## 📰 精选新闻标题（可直接复制）")
        lines.append("")
        lines.append("```text")
        pref = (prefix_line or "").strip()
        if pref:
            lines.append(pref)
        for it in items:
            lines.append(it.title)
        lines.append("```")
        lines.append("")

    # 国内
    if domestic_news:
        lines.append(f"## 🇨🇳 过去 {days} 天国内要闻与科技科教（按日期）")
        lines.append("")
        for d, d_items in _group_by_date(domestic_news).items():
            lines.append(f"### {d}（{len(d_items)} 条）")
            lines.append("")
            for idx, item in enumerate(d_items[:max_per_day], start=1):
                lines.append(_format_item_line(idx, item))
            lines.append("")

    # 国际
    if intl_news:
        lines.append(f"## 🌍 过去 {days} 天国际要闻（按日期）")
        lines.append("")
        for d, d_items in _group_by_date(intl_news).items():
            lines.append(f"### {d}（{len(d_items)} 条）")
            lines.append("")
            for idx, item in enumerate(d_items[:max_per_day], start=1):
                lines.append(_format_item_line(idx, item))
            lines.append("")

    if statuses:
        lines.append("## 📡 数据源抓取明细")
        lines.append("")
        lines.append(f"| 区域 | 数据源 | 校园直连 | 状态 | 原始条数 | 近{days}天保留 | 耗时 |")
        lines.append("| --- | --- | :---: | --- | ---: | ---: | ---: |")
        for s in statuses:
            region_cn = "国内" if s.region == "domestic" else "国际"
            direct_cn = "免代理" if s.campus_direct else "配合代理"
            st_str = "✅ 正常" if s.ok else f"❌ 失败 ({_escape_md(s.error[:35])})"
            lines.append(
                f"| {region_cn} | {s.name} | {direct_cn} | {st_str} | {s.fetched_count} | {s.kept_count} | {s.elapsed_ms} ms |"
            )
        lines.append("")

    content = "\n".join(lines)
    dated_path.write_text(content, encoding="utf-8")
    latest_path.write_text(content, encoding="utf-8")
    return dated_path
