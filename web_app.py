"""Zero-dependency local web server for the Campus Weekly News Ticker Workbench."""

from __future__ import annotations

import argparse
import json
import os
import sys
import threading
import time
import urllib.parse
import webbrowser
from datetime import datetime, timedelta
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any, Dict, List, Optional

from config import CCTV_SOURCES, DEFAULT_DAYS, DEFAULT_LIMIT, SINA_SOURCES, build_rss_sources
from custom_sources import import_shared_content, load_custom_config, save_custom_config
from fetchers import LOCAL_TZ, fetch_all_news
from models import NewsItem
from processor import deduplicate_and_rank, select_items
from reporter import build_ticker_text, generate_markdown_report
from storage import load_from_sqlite, save_to_json, save_to_sqlite

def _resolve_data_dir() -> Path:
    """Store runtime cache, SQLite DB, and user settings inside Documents/CampusWeeklyNews."""
    docs = Path.home() / "Documents"
    root = (docs / "CampusWeeklyNews") if docs.exists() else (Path.home() / ".CampusWeeklyNews")
    root.mkdir(parents=True, exist_ok=True)
    return root


IS_FROZEN = bool(getattr(sys, "frozen", False))
APP_DIR = Path(sys.executable).resolve().parent if IS_FROZEN else Path(__file__).resolve().parent
RESOURCE_DIR = Path(getattr(sys, "_MEIPASS", Path(__file__).resolve().parent))
WEB_DIR = RESOURCE_DIR / "web"
BASE_DIR = _resolve_data_dir()
OUTPUT_DIR = BASE_DIR / "output"
DB_PATH = OUTPUT_DIR / "news.db"
UI_SETTINGS_PATH = BASE_DIR / "settings.json"


def _load_ui_settings() -> Dict[str, Any]:
    if not UI_SETTINGS_PATH.is_file():
        return {}
    try:
        data = json.loads(UI_SETTINGS_PATH.read_text(encoding="utf-8"))
        return data if isinstance(data, dict) else {}
    except Exception:
        return {}


def _save_ui_settings(patch: Dict[str, Any]) -> Dict[str, Any]:
    cur = _load_ui_settings()
    if isinstance(patch, dict):
        cur.update(patch)
    UI_SETTINGS_PATH.parent.mkdir(parents=True, exist_ok=True)
    UI_SETTINGS_PATH.write_text(json.dumps(cur, ensure_ascii=False, indent=2), encoding="utf-8")
    return cur


def _is_valid_proxy_url(raw: str) -> bool:
    if not raw:
        return True
    parsed = urllib.parse.urlparse(raw)
    return parsed.scheme.lower() in ("http", "https", "socks5", "socks5h", "socks") and bool(parsed.hostname)

_LAST_STATUSES: List[Dict[str, Any]] = []
_STATE_LOCK = threading.Lock()
_HAS_CLIENT = False
_LAST_HEARTBEAT = 0.0
_BYE_AT: Optional[float] = None


def _json_response(handler: BaseHTTPRequestHandler, data: Dict[str, Any], status: int = 200) -> None:
    body = json.dumps(data, ensure_ascii=False).encode("utf-8")
    handler.send_response(status)
    handler.send_header("Content-Type", "application/json; charset=utf-8")
    handler.send_header("Content-Length", str(len(body)))
    handler.send_header("Cache-Control", "no-store")
    handler.end_headers()
    handler.wfile.write(body)


def _read_json_body(handler: BaseHTTPRequestHandler) -> Dict[str, Any]:
    length = int(handler.headers.get("Content-Length", "0") or "0")
    if length <= 0:
        return {}
    raw = handler.rfile.read(length)
    return json.loads(raw.decode("utf-8", errors="replace"))


def _dict_to_item(d: Dict[str, Any]) -> NewsItem:
    return NewsItem(
        id=str(d.get("id") or ""),
        region=str(d.get("region") or "domestic"),
        category=str(d.get("category") or "domestic"),
        source=str(d.get("source") or ""),
        publisher=str(d.get("publisher") or ""),
        title=str(d.get("title") or ""),
        url=str(d.get("url") or "#"),
        published_at=str(d.get("published_at") or ""),
        published_date=str(d.get("published_date") or ""),
        hot_score=float(d.get("hot_score") or 0.0),
        metric_label=str(d.get("metric_label") or ""),
        summary=str(d.get("summary") or ""),
        fetched_at=str(d.get("fetched_at") or ""),
        also_seen_in=list(d.get("also_seen_in") or []),
    )


class NewsWorkbenchHandler(BaseHTTPRequestHandler):
    def log_message(self, format: str, *args: Any) -> None:  # noqa: A002
        # Keep console output tidy
        pass

    def do_GET(self) -> None:  # noqa: N802
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path

        if path in ("/", "/index.html"):
            index_file = WEB_DIR / "index.html"
            if not index_file.exists():
                self.send_error(HTTPStatus.NOT_FOUND, "web/index.html not found")
                return
            content = index_file.read_bytes()
            self.send_response(HTTPStatus.OK)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(content)))
            self.send_header("Cache-Control", "no-store, no-cache, must-revalidate")
            self.end_headers()
            self.wfile.write(content)
            return

        if path in ("/favicon.png", "/favicon.ico"):
            icon_file = WEB_DIR / "favicon.png"
            if not icon_file.is_file():
                self.send_error(HTTPStatus.NOT_FOUND, "favicon not found")
                return
            content = icon_file.read_bytes()
            self.send_response(HTTPStatus.OK)
            self.send_header("Content-Type", "image/png")
            self.send_header("Content-Length", str(len(content)))
            self.send_header("Cache-Control", "public, max-age=86400")
            self.end_headers()
            self.wfile.write(content)
            return

        if path.startswith("/fonts/"):
            fname = os.path.basename(path[len("/fonts/"):])
            if not fname or ".." in fname or "/" in fname or "\\" in fname:
                self.send_error(HTTPStatus.BAD_REQUEST, "Invalid font path")
                return
            font_file = WEB_DIR / "fonts" / fname
            if not font_file.is_file():
                self.send_error(HTTPStatus.NOT_FOUND, "Font not found")
                return
            ctype = {
                ".woff2": "font/woff2",
                ".woff": "font/woff",
                ".otf": "font/otf",
                ".ttf": "font/ttf",
            }.get(font_file.suffix.lower(), "application/octet-stream")
            content = font_file.read_bytes()
            self.send_response(HTTPStatus.OK)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(content)))
            self.send_header("Cache-Control", "public, max-age=86400")
            self.end_headers()
            self.wfile.write(content)
            return

        if path == "/api/config":
            cfg = load_custom_config(BASE_DIR)
            campus_rss = build_rss_sources(days=7, mode="campus")
            global_rss = [s for s in build_rss_sources(days=7, mode="global") if not s.campus_direct]
            cached_items = load_from_sqlite(
                DB_PATH, (datetime.now(tz=LOCAL_TZ) - timedelta(days=14)).strftime("%Y-%m-%d")
            )
            with _STATE_LOCK:
                statuses = list(_LAST_STATUSES)

            _json_response(
                self,
                {
                    "ok": True,
                    "proxy_url": cfg.get("proxy_url", ""),
                    "custom_sources": cfg.get("sources", []),
                    "builtin_campus_sources": (
                        [s.name for s in CCTV_SOURCES]
                        + [s.name for s in SINA_SOURCES]
                        + [s.name for s in campus_rss]
                    ),
                    "builtin_global_sources": [s.name for s in global_rss],
                    "cached_count": len(cached_items),
                    "last_statuses": statuses,
                    "ui_settings": _load_ui_settings(),
                },
            )
            return

        self.send_error(HTTPStatus.NOT_FOUND, "Not found")

    def do_POST(self) -> None:  # noqa: N802
        global _HAS_CLIENT, _LAST_HEARTBEAT, _BYE_AT
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path

        if path == "/api/heartbeat":
            with _STATE_LOCK:
                _HAS_CLIENT = True
                _LAST_HEARTBEAT = time.monotonic()
                _BYE_AT = None
            _json_response(self, {"ok": True})
            return

        if path == "/api/bye":
            with _STATE_LOCK:
                _BYE_AT = time.monotonic()
            _json_response(self, {"ok": True})
            return

        try:
            body = _read_json_body(self)
        except Exception as exc:
            _json_response(self, {"ok": False, "message": f"请求格式错误: {exc}"}, 400)
            return

        if path == "/api/fetch":
            self._handle_fetch(body)
            return
        if path == "/api/import":
            self._handle_import(body)
            return
        if path == "/api/sources/toggle":
            self._handle_toggle_source(body)
            return
        if path == "/api/sources/delete":
            self._handle_delete_source(body)
            return
        if path == "/api/proxy":
            self._handle_proxy(body)
            return
        if path == "/api/settings":
            self._handle_save_settings(body)
            return
        if path == "/api/export":
            self._handle_export(body)
            return

        self.send_error(HTTPStatus.NOT_FOUND, "API not found")

    def _handle_fetch(self, body: Dict[str, Any]) -> None:
        days = max(1, min(30, int(body.get("days") or DEFAULT_DAYS)))
        limit = max(0, min(300, int(body.get("limit") if body.get("limit") is not None else DEFAULT_LIMIT)))
        mode = str(body.get("mode") or "campus")
        if mode not in ("campus", "global"):
            mode = "campus"
        categories = body.get("categories")
        if isinstance(categories, list) and len(categories) == 0:
            categories = None
        keyword = str(body.get("keyword") or "").strip() or None
        exclude_keyword = str(body.get("exclude_keyword") or "").strip() or None
        strict_news = bool(body.get("strict_news", True))
        clean_titles = bool(body.get("clean_titles", True))
        safe_intl_filter = bool(body.get("safe_intl_filter", True))
        sort_mode = str(body.get("sort_mode") or "balanced")
        from_cache = bool(body.get("from_cache", False))

        now = datetime.now(tz=LOCAL_TZ)
        cutoff = now - timedelta(days=days)
        statuses_dicts: List[Dict[str, Any]] = []

        if from_cache:
            raw_items = load_from_sqlite(DB_PATH, cutoff.strftime("%Y-%m-%d"))
            if mode == "campus":
                from processor import is_overseas_source
                raw_items = [it for it in raw_items if not is_overseas_source(it)]
            with _STATE_LOCK:
                statuses_dicts = list(_LAST_STATUSES)
            statuses_objs = []
        else:
            raw_items, statuses_objs, cutoff, now = fetch_all_news(
                days=days, region="all", mode=mode, base_dir=BASE_DIR
            )
            statuses_dicts = [s.to_dict() for s in statuses_objs]
            with _STATE_LOCK:
                _LAST_STATUSES.clear()
                _LAST_STATUSES.extend(statuses_dicts)

            # Save full deduplicated pool to SQLite
            full_clean = deduplicate_and_rank(
                raw_items, strict_news=False, safe_intl_filter=False, sort_mode="latest", limit=None
            )
            save_to_sqlite(DB_PATH, full_clean)
            # Only merge previously imported custom shared bundles from SQLite
            # so campus mode does not accidentally mix in old global-mode English items
            cached_custom = [
                it
                for it in load_from_sqlite(DB_PATH, cutoff.strftime("%Y-%m-%d"))
                if it.category == "custom"
            ]
            raw_items = list(raw_items) + cached_custom

        # Deduplicate once, then select the requested subset
        all_matched = deduplicate_and_rank(
            raw_items,
            keyword=keyword,
            exclude_keyword=exclude_keyword,
            categories=categories,
            strict_news=strict_news,
            clean_titles=clean_titles,
            safe_intl_filter=safe_intl_filter,
            sort_mode=sort_mode,
            limit=None,
        )
        selected = select_items(
            all_matched,
            sort_mode=sort_mode,
            limit=limit if limit > 0 else None,
        )

        # Persist current selection to Markdown + JSON
        save_to_json(
            output_dir=OUTPUT_DIR,
            items=selected,
            statuses=statuses_objs,
            cutoff=cutoff,
            now=now,
            days=days,
            keyword=keyword,
        )
        generate_markdown_report(
            output_dir=OUTPUT_DIR,
            items=selected,
            statuses=statuses_objs,
            cutoff=cutoff,
            now=now,
            days=days,
            keyword=keyword,
        )

        _json_response(
            self,
            {
                "ok": True,
                "generated_at": now.strftime("%Y-%m-%d %H:%M:%S"),
                "window_start": cutoff.strftime("%Y-%m-%d"),
                "window_end": now.strftime("%Y-%m-%d"),
                "total_pool": len(raw_items),
                "matched_count": len(all_matched),
                "returned_count": len(selected),
                "stats": {
                    "domestic": sum(1 for i in selected if i.region == "domestic"),
                    "international": sum(1 for i in selected if i.region == "international"),
                    "dates_covered": len({i.published_date for i in selected}),
                },
                "statuses": statuses_dicts,
                "items": [i.to_dict() for i in selected],
            },
        )

    def _handle_import(self, body: Dict[str, Any]) -> None:
        raw_input = str(body.get("content") or "")
        name = str(body.get("name") or "").strip()
        region = str(body.get("region") or "domestic")
        category = str(body.get("category") or "custom")

        res = import_shared_content(
            base_dir=BASE_DIR,
            raw_input=raw_input,
            default_name=name,
            region=region,
            category=category,
        )
        if not res.get("ok"):
            _json_response(self, res, 400)
            return

        imported_items: List[NewsItem] = res.pop("imported_items", [])
        if imported_items:
            save_to_sqlite(DB_PATH, imported_items)
        res["imported_news_count"] = len(imported_items)
        res["custom_sources"] = load_custom_config(BASE_DIR).get("sources", [])
        _json_response(self, res)

    def _handle_toggle_source(self, body: Dict[str, Any]) -> None:
        url = str(body.get("url") or "").strip()
        enabled = bool(body.get("enabled", True))
        cfg = load_custom_config(BASE_DIR)
        for s in cfg["sources"]:
            if s.get("url") == url:
                s["enabled"] = enabled
        save_custom_config(BASE_DIR, cfg)
        _json_response(self, {"ok": True, "custom_sources": cfg["sources"]})

    def _handle_delete_source(self, body: Dict[str, Any]) -> None:
        url = str(body.get("url") or "").strip()
        cfg = load_custom_config(BASE_DIR)
        cfg["sources"] = [s for s in cfg["sources"] if s.get("url") != url]
        save_custom_config(BASE_DIR, cfg)
        _json_response(self, {"ok": True, "custom_sources": cfg["sources"]})

    def _handle_proxy(self, body: Dict[str, Any]) -> None:
        proxy_url = str(body.get("proxy_url") or "").strip()
        if not _is_valid_proxy_url(proxy_url):
            _json_response(
                self,
                {"ok": False, "message": "代理地址格式无效，请使用 http:// 或 socks5:// 开头（例如 http://127.0.0.1:7890）"},
                400,
            )
            return
        cfg = load_custom_config(BASE_DIR)
        cfg["proxy_url"] = proxy_url
        save_custom_config(BASE_DIR, cfg)
        _json_response(self, {"ok": True, "proxy_url": proxy_url})

    def _handle_save_settings(self, body: Dict[str, Any]) -> None:
        saved = _save_ui_settings(body)
        _json_response(self, {"ok": True, "ui_settings": saved})

    def _handle_export(self, body: Dict[str, Any]) -> None:
        raw_items = body.get("items") or []
        items = [_dict_to_item(d) for d in raw_items if isinstance(d, dict)]
        fmt = str(body.get("format") or "ticker_line")
        separator = str(body.get("separator") or "   ◆   ")
        include_tag = bool(body.get("include_tag", True))
        days = int(body.get("days") or DEFAULT_DAYS)
        now = datetime.now(tz=LOCAL_TZ)
        cutoff = now - timedelta(days=days)
        date_tag = now.strftime("%Y-%m-%d")

        if fmt == "ticker_line":
            content = build_ticker_text(items, separator=separator, include_tag=include_tag)
            filename = f"campus_ticker_scroll_{date_tag}.txt"
        elif fmt == "ticker_lines":
            lines = []
            for idx, it in enumerate(items, start=1):
                prefix = f"【{it.metric_label[:2]}】" if include_tag else ""
                lines.append(f"{idx:02d}. {prefix}{it.title}（{it.publisher} {it.published_date[5:]}）")
            content = "\n".join(lines)
            filename = f"campus_ticker_list_{date_tag}.txt"
        elif fmt == "markdown":
            prefix_line = str(body.get("prefix_line")) if "prefix_line" in body else "gztv.com/news"
            md_path = generate_markdown_report(OUTPUT_DIR, items, [], cutoff, now, days, prefix_line=prefix_line)
            content = md_path.read_text(encoding="utf-8")
            filename = f"campus_weekly_news_{date_tag}.md"
        else:
            payload = {
                "generated_at": now.isoformat(timespec="seconds"),
                "window_days": days,
                "source_type": "campus_news_shared_bundle",
                "items": [i.to_dict() for i in items],
            }
            content = json.dumps(payload, ensure_ascii=False, indent=2)
            filename = f"campus_news_shared_bundle_{date_tag}.json"

        _json_response(self, {"ok": True, "filename": filename, "content": content})


def _start_auto_exit_watchdog(server: ThreadingHTTPServer) -> None:
    """Shut down server cleanly once all browser tabs are closed."""
    start_ts = time.monotonic()

    def _watch() -> None:
        while True:
            time.sleep(0.5)
            now_ts = time.monotonic()
            with _STATE_LOCK:
                has_client = _HAS_CLIENT
                last_hb = _LAST_HEARTBEAT
                bye_at = _BYE_AT

            # Page sent 'bye' on close and no tab sent a newer heartbeat within 4s
            if bye_at is not None and (now_ts - bye_at) >= 4.0 and last_hb <= bye_at:
                server.shutdown()
                return
            # Fallback: client vanished without firing pagehide beacon
            if has_client and (now_ts - last_hb) >= 12.0:
                server.shutdown()
                return
            # Safety timeout if browser never connected
            if not has_client and (now_ts - start_ts) >= 45.0:
                server.shutdown()
                return

    threading.Thread(target=_watch, daemon=True).start()


def main() -> int:
    # Under pyw.exe (windowless Python on Windows), stdout/stderr are None
    if sys.stdout is None:
        sys.stdout = open(os.devnull, "w", encoding="utf-8")
    elif hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    if sys.stderr is None:
        sys.stderr = open(os.devnull, "w", encoding="utf-8")

    parser = argparse.ArgumentParser(description="启动一周新闻采集工作台")
    parser.add_argument("--host", default="127.0.0.1", help="监听地址，默认 127.0.0.1")
    parser.add_argument("--port", type=int, default=8765, help="端口，默认 8765")
    parser.add_argument("--no-browser", action="store_true", help="启动时不自动打开浏览器")
    parser.add_argument(
        "--auto-exit",
        action="store_true",
        default=IS_FROZEN,
        help="网页关闭后自动退出后台服务（独立打包版默认开启）",
    )
    args = parser.parse_args()

    ThreadingHTTPServer.allow_reuse_address = True
    url = f"http://{args.host}:{args.port}"
    try:
        server = ThreadingHTTPServer((args.host, args.port), NewsWorkbenchHandler)
    except OSError:
        print(f"提示：端口 {args.port} 已有工作台服务在运行，直接为您打开浏览器：{url}")
        if not args.no_browser:
            webbrowser.open(url)
        return 0

    print("=" * 62)
    print("  一周新闻采集工作台 已启动")
    print(f"  访问地址: {url}")
    print("  提示: 网页关闭后将自动退出" if args.auto_exit else "  提示: 保持此窗口开启即可使用网页；按 Ctrl+C 退出")
    print("=" * 62)

    if args.auto_exit:
        _start_auto_exit_watchdog(server)

    if not args.no_browser:
        threading.Timer(0.4, lambda: webbrowser.open(url)).start()

    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\n已停止服务。")
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
