"""Management for user-imported shared links, custom RSS feeds, OPML, and shared news bundles."""

from __future__ import annotations

import json
import re
import ssl
import urllib.request
import xml.etree.ElementTree as ET
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any, Dict, List

from config import REQUEST_TIMEOUT, USER_AGENT
from models import NewsItem

LOCAL_TZ = timezone(timedelta(hours=8))
SSL_CTX = ssl.create_default_context()
URL_RE = re.compile(r"https?://[^\s<>\"']+")


def default_config_path(base_dir: Path) -> Path:
    return base_dir / "custom_sources.json"


def load_custom_config(base_dir: Path) -> Dict[str, Any]:
    path = default_config_path(base_dir)
    if not path.exists():
        return {"proxy_url": "", "sources": []}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(data, dict):
            return {"proxy_url": "", "sources": []}
        data.setdefault("proxy_url", "")
        data.setdefault("sources", [])
        return data
    except Exception:
        return {"proxy_url": "", "sources": []}


def save_custom_config(base_dir: Path, cfg: Dict[str, Any]) -> None:
    path = default_config_path(base_dir)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(cfg, ensure_ascii=False, indent=2), encoding="utf-8")


def _build_opener(proxy_url: str = "") -> urllib.request.OpenerDirector:
    handlers: List[urllib.request.BaseHandler] = [
        urllib.request.HTTPSHandler(context=SSL_CTX)
    ]
    if proxy_url and proxy_url.strip():
        p = proxy_url.strip()
        handlers.append(urllib.request.ProxyHandler({"http": p, "https": p}))
    return urllib.request.build_opener(*handlers)


def _download_text(url: str, proxy_url: str = "", timeout: int = REQUEST_TIMEOUT) -> str:
    opener = _build_opener(proxy_url)
    req = urllib.request.Request(
        url,
        headers={
            "User-Agent": USER_AGENT,
            "Accept": "application/json, application/rss+xml, application/xml, text/xml, text/plain, */*",
        },
    )
    with opener.open(req, timeout=timeout) as resp:
        return resp.read().decode("utf-8", errors="replace")


def _parse_news_bundle_items(payload: Any) -> List[NewsItem]:
    """Extract NewsItem list from a shared JSON bundle (exported by this app or compatible JSON)."""
    raw_list = None
    if isinstance(payload, dict):
        if isinstance(payload.get("items"), list):
            raw_list = payload["items"]
        elif isinstance(payload.get("news"), list):
            raw_list = payload["news"]
    elif isinstance(payload, list) and payload and isinstance(payload[0], dict) and "title" in payload[0]:
        raw_list = payload

    if not raw_list:
        return []

    now_iso = datetime.now(tz=LOCAL_TZ).isoformat(timespec="seconds")
    today = datetime.now(tz=LOCAL_TZ).strftime("%Y-%m-%d")
    parsed: List[NewsItem] = []

    for idx, obj in enumerate(raw_list):
        if not isinstance(obj, dict):
            continue
        title = str(obj.get("title") or "").strip()
        url = str(obj.get("url") or obj.get("link") or "").strip()
        if not title:
            continue
        pub_at = str(obj.get("published_at") or now_iso)
        pub_date = str(obj.get("published_date") or pub_at[:10] or today)
        region = str(obj.get("region") or "domestic")
        if region not in ("domestic", "international"):
            region = "domestic"
        category = str(obj.get("category") or "custom")
        item_id = str(obj.get("id") or f"shared-{idx}-{abs(hash(title)) % 1000000}")
        parsed.append(
            NewsItem(
                id=item_id,
                region=region,
                category=category,
                source=str(obj.get("source") or "共享新闻包"),
                publisher=str(obj.get("publisher") or obj.get("source") or "共享导入"),
                title=title,
                url=url or "#",
                published_at=pub_at,
                published_date=pub_date,
                hot_score=float(obj.get("hot_score") or 110.0),
                metric_label=str(obj.get("metric_label") or "共享导入"),
                summary=str(obj.get("summary") or ""),
                fetched_at=now_iso,
                also_seen_in=list(obj.get("also_seen_in") or []),
            )
        )
    return parsed


def _parse_opml_sources(xml_text: str) -> List[Dict[str, Any]]:
    root = ET.fromstring(xml_text)
    found: List[Dict[str, Any]] = []
    for outline in root.findall(".//outline"):
        xml_url = outline.attrib.get("xmlUrl") or outline.attrib.get("xmlurl")
        if not xml_url:
            continue
        name = (
            outline.attrib.get("title")
            or outline.attrib.get("text")
            or xml_url.split("/")[2]
        ).strip()
        found.append(
            {
                "name": name[:40],
                "url": xml_url.strip(),
                "region": "domestic",
                "category": "custom",
                "enabled": True,
            }
        )
    return found


def import_shared_content(
    base_dir: Path,
    raw_input: str,
    default_name: str = "",
    region: str = "domestic",
    category: str = "custom",
    proxy_url: str = "",
) -> Dict[str, Any]:
    """Smartly import shared links or pasted content:
    - Single or multiple RSS/Atom URLs (one per line)
    - Remote shared URL pointing to a JSON news bundle, JSON source list, OPML, or plain URL list
    - Pasted JSON news bundle / JSON source list / OPML XML directly
    Returns summary dict with added_sources and imported_items (if news bundle).
    """
    text = raw_input.strip()
    if not text:
        return {"ok": False, "message": "请输入至少一个共享链接或文件内容"}

    cfg = load_custom_config(base_dir)
    existing_urls = {s["url"] for s in cfg["sources"]}
    added_sources: List[Dict[str, Any]] = []
    imported_items: List[NewsItem] = []

    def add_source(name: str, url: str, reg: str, cat: str) -> None:
        u = url.strip()
        if not u or u in existing_urls:
            return
        existing_urls.add(u)
        entry = {
            "name": (name or (u.split("/")[2] if "://" in u else u))[:45],
            "url": u,
            "region": reg if reg in ("domestic", "international") else "domestic",
            "category": cat or "custom",
            "enabled": True,
        }
        cfg["sources"].append(entry)
        added_sources.append(entry)

    # Case 1: Direct JSON pasted (news bundle or shared source config)
    if text.startswith("{") or text.startswith("["):
        try:
            payload = json.loads(text)
            items = _parse_news_bundle_items(payload)
            if items:
                imported_items.extend(items)
                return {
                    "ok": True,
                    "kind": "news_bundle",
                    "message": f"成功导入共享新闻包，共 {len(items)} 条新闻",
                    "added_sources": [],
                    "imported_items": items,
                }
            # Shared source list JSON
            src_list = payload.get("sources") if isinstance(payload, dict) else payload
            if isinstance(src_list, list):
                for s in src_list:
                    if isinstance(s, dict) and s.get("url"):
                        add_source(
                            str(s.get("name") or ""),
                            str(s["url"]),
                            str(s.get("region") or region),
                            str(s.get("category") or category),
                        )
                save_custom_config(base_dir, cfg)
                return {
                    "ok": True,
                    "kind": "source_list",
                    "message": f"成功从共享配置导入 {len(added_sources)} 个新闻源",
                    "added_sources": added_sources,
                    "imported_items": [],
                }
        except json.JSONDecodeError:
            pass

    # Case 2: Direct OPML pasted
    if "<opml" in text.lower():
        try:
            opml_sources = _parse_opml_sources(text)
            for s in opml_sources:
                add_source(s["name"], s["url"], region, category)
            save_custom_config(base_dir, cfg)
            return {
                "ok": True,
                "kind": "opml",
                "message": f"成功从 OPML 导入 {len(added_sources)} 个订阅源",
                "added_sources": added_sources,
                "imported_items": [],
            }
        except Exception as exc:
            return {"ok": False, "message": f"OPML 解析失败: {exc}"}

    # Case 3: One or more URLs
    urls = URL_RE.findall(text)
    if not urls:
        return {"ok": False, "message": "未识别到有效的 http/https 链接或共享 JSON/OPML 内容"}

    # If a single URL is provided, inspect its content to see if it's a shared news bundle / OPML / URL list / RSS
    if len(urls) == 1:
        single_url = urls[0]
        try:
            body = _download_text(single_url, proxy_url=proxy_url or cfg.get("proxy_url", ""))
            stripped = body.lstrip()
            # Check if remote URL is a JSON news bundle or source list
            if stripped.startswith("{") or stripped.startswith("["):
                payload = json.loads(stripped)
                items = _parse_news_bundle_items(payload)
                if items:
                    return {
                        "ok": True,
                        "kind": "remote_news_bundle",
                        "message": f"已从共享链接拉取新闻包，共 {len(items)} 条新闻",
                        "added_sources": [],
                        "imported_items": items,
                    }
                src_list = payload.get("sources") if isinstance(payload, dict) else payload
                if isinstance(src_list, list):
                    for s in src_list:
                        if isinstance(s, dict) and s.get("url"):
                            add_source(
                                str(s.get("name") or ""),
                                str(s["url"]),
                                str(s.get("region") or region),
                                str(s.get("category") or category),
                            )
                    save_custom_config(base_dir, cfg)
                    return {
                        "ok": True,
                        "kind": "remote_source_list",
                        "message": f"已从共享配置链接导入 {len(added_sources)} 个新闻源",
                        "added_sources": added_sources,
                        "imported_items": [],
                    }
            # Check if remote URL is OPML
            if "<opml" in stripped[:500].lower():
                for s in _parse_opml_sources(stripped):
                    add_source(s["name"], s["url"], region, category)
                save_custom_config(base_dir, cfg)
                return {
                    "ok": True,
                    "kind": "remote_opml",
                    "message": f"已从共享 OPML 链接导入 {len(added_sources)} 个新闻源",
                    "added_sources": added_sources,
                    "imported_items": [],
                }
            # Check if remote URL is RSS/Atom feed -> extract feed title automatically
            if "<rss" in stripped[:500].lower() or "<feed" in stripped[:500].lower():
                feed_title = default_name
                try:
                    root = ET.fromstring(stripped)
                    feed_title = (
                        default_name
                        or (root.findtext(".//channel/title") or "").strip()
                        or (root.findtext("{http://www.w3.org/2005/Atom}title") or "").strip()
                    )
                except Exception:
                    pass
                add_source(feed_title, single_url, region, category)
                save_custom_config(base_dir, cfg)
                return {
                    "ok": True,
                    "kind": "rss_feed",
                    "message": f"已验证并添加共享 RSS 源：{feed_title or single_url}",
                    "added_sources": added_sources,
                    "imported_items": [],
                }
            # Check if remote URL is a plain-text list of URLs (e.g. Gitee/GitHub raw text)
            nested_urls = URL_RE.findall(stripped)
            if len(nested_urls) >= 2 and "<html" not in stripped[:400].lower():
                for u in nested_urls[:50]:
                    add_source("", u, region, category)
                save_custom_config(base_dir, cfg)
                return {
                    "ok": True,
                    "kind": "remote_url_list",
                    "message": f"已从共享链接清单导入 {len(added_sources)} 个新闻源",
                    "added_sources": added_sources,
                    "imported_items": [],
                }
        except Exception:
            # Even if temporarily unreachable, still save as custom source so user can use later
            pass

    for idx, u in enumerate(urls):
        lbl = default_name if (idx == 0 and default_name and len(urls) == 1) else ""
        add_source(lbl, u, region, category)

    save_custom_config(base_dir, cfg)
    return {
        "ok": True,
        "kind": "urls",
        "message": f"已添加 {len(added_sources)} 个共享链接源（已跳过重复项）",
        "added_sources": added_sources,
        "imported_items": imported_items,
    }
