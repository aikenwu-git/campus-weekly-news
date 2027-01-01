"""Concurrent fetchers for campus-direct authoritative media, custom shared links, and optional global media."""

from __future__ import annotations

import concurrent.futures
import email.utils
import hashlib
import html
import json
import re
import ssl
import time
import urllib.request
import xml.etree.ElementTree as ET
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

from config import (
    CCTV_SOURCES,
    MAX_WORKERS,
    REQUEST_TIMEOUT,
    SINA_SOURCES,
    USER_AGENT,
    CCTVSource,
    RSSSource,
    SinaSource,
    build_rss_sources,
)
from custom_sources import load_custom_config
from models import CATEGORY_LABELS, NewsItem, SourceStatus

LOCAL_TZ = timezone(timedelta(hours=8))
SSL_CTX = ssl.create_default_context()
TAG_RE = re.compile(r"<[^>]+>")
WS_RE = re.compile(r"\s+")


def _clean_text(text: Optional[str], max_len: int = 240) -> str:
    if not text:
        return ""
    cleaned = html.unescape(TAG_RE.sub(" ", text))
    cleaned = WS_RE.sub(" ", cleaned).strip()
    if len(cleaned) > max_len:
        cleaned = cleaned[: max_len - 1].rstrip() + "…"
    return cleaned


def _make_id(region: str, title: str, url: str) -> str:
    norm_title = re.sub(r"[\W_]+", "", title.lower())
    raw = f"{region}|{norm_title}|{url.split('?')[0]}"
    return hashlib.sha1(raw.encode("utf-8")).hexdigest()[:16]


def _http_get(
    url: str, timeout: int = REQUEST_TIMEOUT, proxy_url: str = ""
) -> bytes:
    handlers: List[urllib.request.BaseHandler] = [
        urllib.request.HTTPSHandler(context=SSL_CTX)
    ]
    if proxy_url and proxy_url.strip():
        p = proxy_url.strip()
        handlers.append(urllib.request.ProxyHandler({"http": p, "https": p}))
    opener = urllib.request.build_opener(*handlers)
    req = urllib.request.Request(
        url,
        headers={
            "User-Agent": USER_AGENT,
            "Accept": "application/json, application/rss+xml, application/xml, text/xml, */*",
            "Accept-Language": "zh-CN,zh;q=0.9,en;q=0.8",
        },
    )
    with opener.open(req, timeout=timeout) as resp:
        return resp.read()


def _parse_datetime(raw: Optional[str]) -> Optional[datetime]:
    if not raw:
        return None
    raw = raw.strip()
    try:
        dt = email.utils.parsedate_to_datetime(raw)
        if dt.tzinfo is None:
            dt = dt.replace(tzinfo=timezone.utc)
        return dt.astimezone(LOCAL_TZ)
    except Exception:
        pass

    for fmt in (
        "%Y-%m-%dT%H:%M:%S%z",
        "%Y-%m-%dT%H:%M:%SZ",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d",
        "%Y/%m/%d %H:%M:%S",
    ):
        try:
            dt = datetime.strptime(raw, fmt)
            if dt.tzinfo is None:
                dt = dt.replace(tzinfo=LOCAL_TZ)
            return dt.astimezone(LOCAL_TZ)
        except ValueError:
            continue
    return None


def _split_google_title(title: str) -> Tuple[str, str]:
    if " - " in title:
        headline, publisher = title.rsplit(" - ", 1)
        if headline.strip() and len(publisher.strip()) <= 40:
            return headline.strip(), publisher.strip()
    return title.strip(), ""


def fetch_cctv_source(
    source: CCTVSource, cutoff: datetime, now: datetime, proxy_url: str = ""
) -> Tuple[List[NewsItem], SourceStatus]:
    t0 = time.perf_counter()
    fetched_iso = now.isoformat(timespec="seconds")
    total_fetched = 0
    results: List[NewsItem] = []

    try:
        for page in range(1, source.pages + 1):
            url = (
                f"https://news.cctv.com/2019/07/gaiban/cmsdatainterface/page/"
                f"{source.channel}_{page}.jsonp?cb={source.channel}"
            )
            txt = _http_get(url, proxy_url=proxy_url).decode("utf-8", errors="replace").strip()
            lp = txt.find("(")
            rp = txt.rfind(")")
            if lp < 0 or rp <= lp:
                continue
            data = json.loads(txt[lp + 1 : rp])
            arr = data.get("data", {}).get("list", [])
            total_fetched += len(arr)

            reached_older = False
            for idx, item in enumerate(arr, start=1):
                title = _clean_text(item.get("title"), 180)
                link = (item.get("url") or "").strip()
                if not title or not link:
                    continue
                pub_dt = _parse_datetime(item.get("focus_date"))
                if pub_dt is None:
                    continue
                if pub_dt < cutoff:
                    reached_older = True
                    continue
                if pub_dt > now + timedelta(hours=6):
                    continue

                rank_bonus = max(25.0, 100.0 - (idx - 1) * 0.6)
                hot_score = round(rank_bonus * source.weight, 2)
                results.append(
                    NewsItem(
                        id=_make_id(source.region, title, link),
                        region=source.region,
                        category=source.category,
                        source=source.name,
                        publisher="央视网",
                        title=title,
                        url=link,
                        published_at=pub_dt.isoformat(timespec="seconds"),
                        published_date=pub_dt.strftime("%Y-%m-%d"),
                        hot_score=hot_score,
                        metric_label=CATEGORY_LABELS.get(source.category, source.category),
                        summary=_clean_text(item.get("brief"), 220),
                        fetched_at=fetched_iso,
                    )
                )
            if reached_older:
                break

        elapsed = int((time.perf_counter() - t0) * 1000)
        return results, SourceStatus(
            name=source.name,
            region=source.region,
            ok=True,
            fetched_count=total_fetched,
            kept_count=len(results),
            elapsed_ms=elapsed,
            campus_direct=True,
        )
    except Exception as exc:
        elapsed = int((time.perf_counter() - t0) * 1000)
        return [], SourceStatus(
            name=source.name,
            region=source.region,
            ok=False,
            fetched_count=total_fetched,
            kept_count=0,
            elapsed_ms=elapsed,
            campus_direct=True,
            error=f"{type(exc).__name__}: {exc}",
        )


def fetch_sina_source(
    source: SinaSource, cutoff: datetime, now: datetime, proxy_url: str = ""
) -> Tuple[List[NewsItem], SourceStatus]:
    t0 = time.perf_counter()
    fetched_iso = now.isoformat(timespec="seconds")
    total_fetched = 0
    results: List[NewsItem] = []

    try:
        for page in range(1, source.pages + 1):
            url = (
                f"https://feed.mix.sina.com.cn/api/roll/get"
                f"?pageid=153&lid={source.lid}&k=&num=50&page={page}"
            )
            data = json.loads(_http_get(url, proxy_url=proxy_url).decode("utf-8", errors="replace"))
            arr = data.get("result", {}).get("data", [])
            total_fetched += len(arr)

            reached_older = False
            for idx, item in enumerate(arr, start=1):
                title = _clean_text(item.get("title"), 180)
                link = (item.get("url") or "").strip()
                if not title or not link:
                    continue
                ctime = item.get("ctime")
                if not ctime:
                    continue
                pub_dt = datetime.fromtimestamp(int(ctime), tz=LOCAL_TZ)
                if pub_dt < cutoff:
                    reached_older = True
                    continue
                if pub_dt > now + timedelta(hours=6):
                    continue

                publisher = _clean_text(item.get("media_name"), 30) or source.name
                summary = _clean_text(item.get("intro") or item.get("summary"), 200)
                rank_bonus = max(20.0, 92.0 - (idx - 1) * 0.8)
                hot_score = round(rank_bonus * source.weight, 2)
                results.append(
                    NewsItem(
                        id=_make_id(source.region, title, link),
                        region=source.region,
                        category=source.category,
                        source=source.name,
                        publisher=publisher,
                        title=title,
                        url=link,
                        published_at=pub_dt.isoformat(timespec="seconds"),
                        published_date=pub_dt.strftime("%Y-%m-%d"),
                        hot_score=hot_score,
                        metric_label=CATEGORY_LABELS.get(source.category, source.category),
                        summary=summary,
                        fetched_at=fetched_iso,
                    )
                )
            if reached_older:
                break

        elapsed = int((time.perf_counter() - t0) * 1000)
        return results, SourceStatus(
            name=source.name,
            region=source.region,
            ok=True,
            fetched_count=total_fetched,
            kept_count=len(results),
            elapsed_ms=elapsed,
            campus_direct=True,
        )
    except Exception as exc:
        elapsed = int((time.perf_counter() - t0) * 1000)
        return [], SourceStatus(
            name=source.name,
            region=source.region,
            ok=False,
            fetched_count=total_fetched,
            kept_count=0,
            elapsed_ms=elapsed,
            campus_direct=True,
            error=f"{type(exc).__name__}: {exc}",
        )


def fetch_rss_source(
    source: RSSSource, cutoff: datetime, now: datetime, proxy_url: str = ""
) -> Tuple[List[NewsItem], SourceStatus]:
    t0 = time.perf_counter()
    fetched_iso = now.isoformat(timespec="seconds")
    try:
        raw_bytes = _http_get(source.url, proxy_url=proxy_url)
        xml_text = raw_bytes.decode("utf-8", errors="replace").lstrip()

        # Also allow custom shared JSON news feeds!
        if xml_text.startswith("{") or xml_text.startswith("["):
            from custom_sources import _parse_news_bundle_items

            payload = json.loads(xml_text)
            bundle_items = _parse_news_bundle_items(payload)
            kept = [
                it
                for it in bundle_items
                if it.published_date >= cutoff.strftime("%Y-%m-%d")
            ]
            elapsed = int((time.perf_counter() - t0) * 1000)
            return kept, SourceStatus(
                name=source.name,
                region=source.region,
                ok=True,
                fetched_count=len(bundle_items),
                kept_count=len(kept),
                elapsed_ms=elapsed,
                campus_direct=source.campus_direct,
            )

        root = ET.fromstring(xml_text)
        items = root.findall(".//item")
        is_atom = False
        if not items:
            items = root.findall(".//{http://www.w3.org/2005/Atom}entry")
            is_atom = bool(items)

        results: List[NewsItem] = []
        for idx, entry in enumerate(items, start=1):
            if is_atom:
                title = _clean_text(entry.findtext("{http://www.w3.org/2005/Atom}title"), 200)
                link_el = entry.find("{http://www.w3.org/2005/Atom}link")
                url = link_el.attrib.get("href", "").strip() if link_el is not None else ""
                pub_raw = (
                    entry.findtext("{http://www.w3.org/2005/Atom}published")
                    or entry.findtext("{http://www.w3.org/2005/Atom}updated")
                )
                desc = _clean_text(entry.findtext("{http://www.w3.org/2005/Atom}summary"))
                publisher = ""
            else:
                title = _clean_text(entry.findtext("title"), 200)
                url = (entry.findtext("link") or "").strip()
                pub_raw = entry.findtext("pubDate") or entry.findtext(
                    "{http://purl.org/dc/elements/1.1/}date"
                )
                desc = _clean_text(entry.findtext("description"))
                publisher = _clean_text(entry.findtext("source"), 60)

            if not title or not url:
                continue

            if source.is_google_news:
                clean_title, extracted_pub = _split_google_title(title)
                title = clean_title
                if not publisher and extracted_pub:
                    publisher = extracted_pub
                desc = ""

            pub_dt = _parse_datetime(pub_raw)
            if pub_dt is None:
                # For custom feeds without dates, default to now so user sees them
                if source.category == "custom":
                    pub_dt = now
                else:
                    continue
            if pub_dt < cutoff or pub_dt > now + timedelta(hours=6):
                continue

            rank_bonus = max(20.0, 100.0 - (idx - 1) * 1.1)
            hot_score = round(rank_bonus * source.weight, 2)

            results.append(
                NewsItem(
                    id=_make_id(source.region, title, url),
                    region=source.region,
                    category=source.category,
                    source=source.name,
                    publisher=publisher or source.name.split("·")[0],
                    title=title,
                    url=url,
                    published_at=pub_dt.isoformat(timespec="seconds"),
                    published_date=pub_dt.strftime("%Y-%m-%d"),
                    hot_score=hot_score,
                    metric_label=CATEGORY_LABELS.get(source.category, source.category),
                    summary=desc,
                    fetched_at=fetched_iso,
                )
            )

        elapsed = int((time.perf_counter() - t0) * 1000)
        return results, SourceStatus(
            name=source.name,
            region=source.region,
            ok=True,
            fetched_count=len(items),
            kept_count=len(results),
            elapsed_ms=elapsed,
            campus_direct=source.campus_direct,
        )
    except Exception as exc:
        elapsed = int((time.perf_counter() - t0) * 1000)
        return [], SourceStatus(
            name=source.name,
            region=source.region,
            ok=False,
            fetched_count=0,
            kept_count=0,
            elapsed_ms=elapsed,
            campus_direct=source.campus_direct,
            error=f"{type(exc).__name__}: {exc}",
        )


def fetch_all_news(
    days: int = 7,
    region: str = "all",
    mode: str = "campus",
    base_dir: Optional[Path] = None,
    proxy_url: Optional[str] = None,
) -> Tuple[List[NewsItem], List[SourceStatus], datetime, datetime]:
    """Fetch authoritative hard news concurrently within the past `days` window."""
    now = datetime.now(tz=LOCAL_TZ)
    cutoff = now - timedelta(days=days)

    cfg: Dict[str, Any] = load_custom_config(base_dir) if base_dir else {"proxy_url": "", "sources": []}
    eff_proxy = proxy_url if proxy_url is not None else str(cfg.get("proxy_url") or "")

    rss_sources = build_rss_sources(days=days, mode=mode)

    # Append enabled user-imported custom/shared sources
    for cs in cfg.get("sources", []):
        if not cs.get("enabled", True):
            continue
        rss_sources.append(
            RSSSource(
                name=f"[共享] {cs.get('name') or cs['url'][:28]}",
                url=cs["url"],
                region=cs.get("region", "domestic"),
                category=cs.get("category", "custom"),
                weight=1.35,
                campus_direct=True,
            )
        )

    tasks = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=MAX_WORKERS) as pool:
        for csrc in CCTV_SOURCES:
            if region != "all" and csrc.region != region:
                continue
            tasks.append(pool.submit(fetch_cctv_source, csrc, cutoff, now, eff_proxy))

        for ssrc in SINA_SOURCES:
            if region != "all" and ssrc.region != region:
                continue
            tasks.append(pool.submit(fetch_sina_source, ssrc, cutoff, now, eff_proxy))

        for rsrc in rss_sources:
            if region != "all" and rsrc.region != region:
                continue
            tasks.append(pool.submit(fetch_rss_source, rsrc, cutoff, now, eff_proxy))

        all_items: List[NewsItem] = []
        statuses: List[SourceStatus] = []
        for fut in concurrent.futures.as_completed(tasks):
            items, status = fut.result()
            all_items.extend(items)
            statuses.append(status)

    statuses.sort(key=lambda s: (not s.campus_direct, not s.ok, s.region, s.name))
    return all_items, statuses, cutoff, now
