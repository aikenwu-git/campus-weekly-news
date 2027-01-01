"""CLI entry point for fetching past-week campus-ready domestic and international hard news."""

from __future__ import annotations

import argparse
import sys
from datetime import datetime, timedelta
from pathlib import Path

from config import DEFAULT_DAYS, DEFAULT_LIMIT
from fetchers import LOCAL_TZ, fetch_all_news
from processor import deduplicate_and_rank
from reporter import generate_markdown_report
from storage import load_from_sqlite, save_to_json, save_to_sqlite

BASE_DIR = Path(__file__).resolve().parent


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="校园新闻过去一周国内外权威资讯抓取工具（默认免代理校园网直连模式）。"
    )
    parser.add_argument("--days", type=int, default=DEFAULT_DAYS, help="回溯天数，默认 7 天")
    parser.add_argument(
        "--limit",
        type=int,
        default=DEFAULT_LIMIT,
        help=f"精选输出条数（0 表示不限，默认 {DEFAULT_LIMIT} 条）",
    )
    parser.add_argument(
        "--mode",
        choices=["campus", "global"],
        default="campus",
        help="网络模式：campus（免代理校园网直连，默认）/ global（含多元外国媒体，可配合代理）",
    )
    parser.add_argument(
        "--region",
        choices=["all", "domestic", "international"],
        default="all",
        help="区域过滤：all / domestic / international",
    )
    parser.add_argument("--keyword", type=str, default=None, help="包含关键词（空格或逗号分隔）")
    parser.add_argument("--exclude", type=str, default=None, help="排除关键词（屏蔽词）")
    parser.add_argument(
        "--sort",
        choices=["balanced", "latest", "score"],
        default="balanced",
        help="排序策略：balanced（近7天均衡精选，默认）/ latest / score",
    )
    parser.add_argument("--no-strict", action="store_true", help="关闭严格真新闻质量过滤")
    parser.add_argument("--no-clean", action="store_true", help="关闭标题前后括号与栏目名自动修缮")
    parser.add_argument("--output-dir", type=Path, default=BASE_DIR / "output", help="输出目录")
    parser.add_argument("--db-path", type=Path, default=None, help="SQLite 数据库路径")
    parser.add_argument("--from-db", action="store_true", help="从本地 SQLite 导出而不重新联网")
    return parser.parse_args()


def main() -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")

    args = parse_args()
    db_path = args.db_path or (args.output_dir / "news.db")

    if args.from_db:
        now = datetime.now(tz=LOCAL_TZ)
        cutoff = now - timedelta(days=args.days)
        raw_items = load_from_sqlite(db_path, cutoff.strftime("%Y-%m-%d"), region=args.region)
        statuses = []
    else:
        print(f"[抓取中] 模式={args.mode}，正在并发拉取过去 {args.days} 天权威真新闻...")
        raw_items, statuses, cutoff, now = fetch_all_news(
            days=args.days, region=args.region, mode=args.mode, base_dir=BASE_DIR
        )
        ok_count = sum(1 for s in statuses if s.ok)
        print(f"[抓取完成] 数据源成功 {ok_count}/{len(statuses)}，原始条数 {len(raw_items)}")
        for s in statuses:
            flag = "OK  " if s.ok else "FAIL"
            detail = f"kept={s.kept_count}/{s.fetched_count}" if s.ok else s.error[:60]
            print(f"  - [{flag}] {s.name:<28s} ({s.elapsed_ms:>4d} ms) {detail}")

        # Persist full deduplicated hard-news pool to SQLite before applying display limit
        full_pool = deduplicate_and_rank(
            raw_items, strict_news=not args.no_strict, sort_mode="latest", limit=None
        )
        save_to_sqlite(db_path, full_pool)
        print(f"[落库完成] 已入库 {len(full_pool)} 条真新闻 -> {db_path}")

    items = deduplicate_and_rank(
        raw_items,
        keyword=args.keyword,
        exclude_keyword=args.exclude,
        strict_news=not args.no_strict,
        clean_titles=not args.no_clean,
        sort_mode=args.sort,
        limit=args.limit if args.limit > 0 else None,
    )

    json_path = save_to_json(
        output_dir=args.output_dir,
        items=items,
        statuses=statuses,
        cutoff=cutoff,
        now=now,
        days=args.days,
        keyword=args.keyword,
    )
    md_path = generate_markdown_report(
        output_dir=args.output_dir,
        items=items,
        statuses=statuses,
        cutoff=cutoff,
        now=now,
        days=args.days,
        keyword=args.keyword,
    )

    dom_cnt = sum(1 for i in items if i.region == "domestic")
    intl_cnt = sum(1 for i in items if i.region == "international")
    print("")
    print("=" * 60)
    print(f"精选完成！共 {len(items)} 条真新闻（国内 {dom_cnt} 条 / 国际 {intl_cnt} 条）")
    print(f"Markdown 周报 : {md_path}")
    print(f"JSON 共享包   : {json_path}")
    print(f"SQLite 数据库 : {db_path}")
    print("=" * 60)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
