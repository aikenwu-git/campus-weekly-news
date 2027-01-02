"""Hard-news quality filtering, cross-source deduplication, and 7-day balanced selection."""

from __future__ import annotations

import re
from collections import defaultdict
from dataclasses import replace
from typing import Dict, Iterable, List, Optional, Set

from models import NewsItem

PUNCT_RE = re.compile(r"[\W_]+", re.UNICODE)

# 标题修缮正则：去除首尾媒体栏目括号标签（含中英文混用括号）、首尾竖线栏目名等非正文装饰
LEADING_BRACKET_RE = re.compile(r"^\s*(?:[（(][^（）()]{1,32}[）)]|[【\[][^【】\[\]]{1,32}[】\]])\s*")
TRAILING_BRACKET_RE = re.compile(r"\s*(?:[（(][^（）()]{1,32}[）)]|[【\[][^【】\[\]]{1,32}[】\]])\s*$")
BAR_SPLIT_RE = re.compile(r"\s*[｜|丨]\s*")
PURE_ASCII_TAG_RE = re.compile(r"^[（(\[]\s*[A-Za-z0-9.+-]{1,8}\s*[）)\]]$")


def clean_news_title(title: str) -> str:
    """Strip editorial column prefixes/suffixes (e.g. '（国际观察）', '【央视快评】', '校馆弦歌｜', '丨经参年终特稿')
    while preserving meaningful mid-sentence parentheses like '中欧班列（西安）' or '刚果（金）'.
    """
    text = (title or "").strip()
    if not text:
        return ""

    # Iterate a few rounds in case decorations are stacked (e.g., '【视频】栏目名｜标题（社论）')
    for _ in range(4):
        before = text

        # 1. Remove leading bracketed tags: （国际观察） / 【央视快评】 / [快讯]
        m_lead = LEADING_BRACKET_RE.match(text)
        if m_lead:
            cand = text[m_lead.end():].strip()
            if len(cand) >= 6:
                text = cand

        # 2. Remove trailing bracketed editorial notes: （社论） / （和音） / （美丽中国·年终特别报道）
        m_trail = TRAILING_BRACKET_RE.search(text)
        if m_trail:
            tag = m_trail.group(0).strip()
            cand = text[:m_trail.start()].strip()
            # Keep short pure-ASCII acronyms at end if any, strip Chinese editorial notes
            if len(cand) >= 6 and not PURE_ASCII_TAG_RE.match(tag):
                text = cand

        # 3. Strip column name separated by vertical bar: ｜ | 丨
        if any(sep in text for sep in ("｜", "|", "丨")):
            parts = [p.strip() for p in BAR_SPLIT_RE.split(text) if p.strip()]
            if len(parts) >= 2:
                left = parts[0]
                right_all = " ".join(parts[1:]).strip()
                left_all = " ".join(parts[:-1]).strip()
                right = parts[-1]

                # Case A: Trailing column tag, e.g. '看中国经济三本账：读懂韧性与活力丨经参年终特稿'
                if (
                    len(right) <= 14
                    and len(left_all) >= 10
                    and len(left_all) >= len(right) + 3
                    and not any(ch in right for ch in ("？", "！", "，", "："))
                ):
                    text = left_all
                # Case B: Leading column prefix, e.g. '校馆弦歌｜从AI解析到跨校借阅...' or '视频丨...'
                elif len(right_all) >= 7 and (len(left) <= 22 or len(right_all) >= len(left)):
                    text = right_all

        # Clean stray leading/trailing separators left behind
        text = text.strip(" \t\r\n｜|丨·—-")
        if text == before:
            break

    return text or title.strip()

# 过滤空洞热搜词条、八卦娱乐、广告软文、栏目预告等非实质新闻噪音
NOISE_PATTERNS = [
    "冲上热搜",
    "热搜第一",
    "登上热搜",
    "网友刷屏",
    "追星",
    "官宣恋情",
    "绯闻",
    "粉丝",
    "八卦",
    "综艺",
    "塌房",
    "红毯",
    "造型曝光",
    "生图",
    "大片",
    "穿搭",
    "种草",
    "好物推荐",
    "优惠券",
    "抽奖",
    "福利来了",
    "年度阅读报告",
    "点击领取",
    "直播预告",
    "今晚播出",
    "今晚九点档",
    "敬请期待",
    "早安",
    "晚安",
    "微视频",
    "图集",
    "高清大图",
    "组图",
    "短视频",
    "辟谣｜",
]

# 国内权威/主流数据源前缀（不受国际源敏感词过滤影响）
DOMESTIC_TRUSTED_SOURCE_PREFIXES = (
    "央视网",
    "中新网",
    "新浪",
    "IT之家",
)

# 国际源校园播报内容安全过滤：仅对海外媒体生效，默认开启（可在设置中手动切换）
INTL_SENSITIVE_DIRECT_TERMS = (
    # 中文涉政/体制攻击/领土主权敏感词
    "强权", "极权", "专制", "独裁", "威权", "中共", "共产党", "政权",
    "六四", "天安门", "法轮功", "达赖", "藏独", "疆独", "台独", "港独",
    "集中营", "再教育营", "维吾尔", "人权迫害", "异见人士", "异议人士",
    "政治犯", "言论审查", "新闻审查", "网络审查", "政治清洗", "政变",
    "颠覆政权", "反共", "民主运动", "镇压抗议", "国安法打压", "武统",
    "入侵台湾", "中国崩溃", "体制崩溃", "牢不可破的强权",
    # 英文对应敏感词
    "ccp", "chinese communist", "communist party of china", "xi jinping",
    "tiananmen", "uyghur", "uighur", "xinjiang", "falun gong", "dalai lama",
    "tibetan independence", "taiwan independence", "hong kong crackdown",
    "hong kong protest", "national security law", "dissident", "political prisoner",
    "authoritarian", "totalitarian", "dictator", "dictatorship", "autocrat",
    "regime collapse", "human rights abuse", "forced labor", "censorship",
    "pro-democracy", "china crackdown", "beijing crackdown", "invade taiwan",
    "taiwan invasion", "political purge",
)

# 海外媒体涉及中国时的负面政治评论/意识形态框架组合词（须同时提及中国相关主体才过滤）
INTL_CHINA_SUBJECT_TERMS = (
    "中国", "中方", "北京", "大陆", "两岸", "台湾", "香港", "澳门",
    "china", "chinese", "beijing", "prc", "taiwan", "hong kong",
)

INTL_CHINA_NEGATIVE_FRAME_TERMS = (
    "苏联", "崩溃", "脆弱", "威胁", "野心", "霸权", "渗透", "间谍",
    "打压", "监控", "洗脑", "宣传战", "倒退", "危机四伏", "清算", "镇压",
    "人权", "自由倒退", "制裁中国", "脱钩断链", "敌对", "恐吓", "胁迫",
    "soviet", "fragile", "brittle", "collapse", "threat", "spy", "espionage",
    "surveillance", "propaganda", "aggression", "coercion", "coerce",
    "backslide", "repression", "suppress", "suppression", "human rights",
    "sanction", "intimidation", "purge", "crackdown", "tyranny",
)


def is_overseas_source(item: NewsItem) -> bool:
    """Return True if the item comes from an overseas/non-domestic-trusted media source."""
    if item.category == "custom" and item.region == "domestic":
        return False
    src = (item.source or "").strip()
    if any(src.startswith(prefix) for prefix in DOMESTIC_TRUSTED_SOURCE_PREFIXES):
        return False
    return True


def is_safe_international_news(item: NewsItem) -> bool:
    """Filter politically sensitive or hostile commentary from overseas sources for campus broadcast.

    Domestic authoritative sources are never filtered by this check.
    """
    if not is_overseas_source(item):
        return True

    text = f"{item.title} {item.summary}".lower()
    for term in INTL_SENSITIVE_DIRECT_TERMS:
        if term in text:
            return False

    if any(subj in text for subj in INTL_CHINA_SUBJECT_TERMS):
        if any(neg in text for neg in INTL_CHINA_NEGATIVE_FRAME_TERMS):
            return False

    return True

# 具备实质信息价值的新闻特征词（用于提升“真新闻”排序权重）
HARD_NEWS_BOOST_TERMS = [
    "发布",
    "出台",
    "实施",
    "通过",
    "启动",
    "通车",
    "发射",
    "突破",
    "公布",
    "签署",
    "宣布",
    "达成",
    "获批",
    "优化",
    "调整",
    "增长",
    "下降",
    "同比",
    "首次",
    "全球",
    "联合国",
    "教育部",
    "科技部",
    "外交部",
    "国家统计局",
    "央行",
    "关税",
    "协议",
    "峰会",
    "人工智能",
    "AI",
    "新能源",
    "航天",
    "高校",
]


def _normalize_title(title: str) -> str:
    return PUNCT_RE.sub("", title.lower())


def _char_ngrams(text: str, n: int = 3) -> Set[str]:
    if len(text) <= n:
        return {text} if text else set()
    return {text[i : i + n] for i in range(len(text) - n + 1)}


def _parse_terms(raw: Optional[str]) -> List[str]:
    if not raw:
        return []
    parts = re.split(r"[,，、;；\s]+", raw.strip())
    return [p.lower() for p in parts if p.strip()]


def is_substantive_news(item: NewsItem) -> bool:
    """Return True if item looks like genuine substantive news rather than gossip/fluff."""
    title = item.title.strip()
    # Filter overly short fragment titles (typical of vague hot-search tags)
    cjk_count = sum(1 for ch in title if "\u4e00" <= ch <= "\u9fff")
    if cjk_count > 0:
        if len(title) < 9:
            return False
    else:
        if len(title.split()) < 4:
            return False

    lower_t = title.lower()
    for bad in NOISE_PATTERNS:
        if bad.lower() in lower_t:
            return False

    # Pure clickbait question marks without factual meat
    if title.endswith("？") and len(title) < 16 and not any(
        k in title for k in ("为何", "如何", "是否", "能否")
    ):
        return False

    return True


def _apply_quality_boost(item: NewsItem) -> float:
    score = item.hot_score
    text = f"{item.title} {item.summary}"
    hits = sum(1 for term in HARD_NEWS_BOOST_TERMS if term in text)
    score += min(24.0, hits * 5.0)
    # Ideal broadcast ticker headline length (12–36 Chinese chars)
    if 12 <= len(item.title) <= 36:
        score += 8.0
    if item.summary and len(item.summary) >= 25:
        score += 5.0
    return round(score, 2)


def deduplicate_and_rank(
    items: List[NewsItem],
    keyword: Optional[str] = None,
    exclude_keyword: Optional[str] = None,
    categories: Optional[Iterable[str]] = None,
    strict_news: bool = True,
    clean_titles: bool = True,
    safe_intl_filter: bool = True,
    sort_mode: str = "balanced",  # "balanced" | "latest" | "score"
    limit: Optional[int] = None,
) -> List[NewsItem]:
    """Filter, clean titles, deduplicate, score, and optionally pick a 7-day balanced set of `limit` items."""
    inc_terms = _parse_terms(keyword)
    exc_terms = _parse_terms(exclude_keyword)
    cat_set = set(categories) if categories else None

    filtered: List[NewsItem] = []
    for raw_item in items:
        item = replace(raw_item, also_seen_in=list(raw_item.also_seen_in))
        if cat_set is not None and item.category not in cat_set:
            continue
        if safe_intl_filter and not is_safe_international_news(item):
            continue
        if strict_news and item.category != "custom" and not is_substantive_news(item):
            continue

        if clean_titles:
            cleaned = clean_news_title(item.title)
            if cleaned:
                item.title = cleaned
            if strict_news and item.category != "custom" and not is_substantive_news(item):
                continue

        haystack = f"{item.title} {item.summary} {item.publisher} {item.source}".lower()
        if inc_terms and not any(term in haystack for term in inc_terms):
            continue
        if exc_terms and any(term in haystack for term in exc_terms):
            continue

        item.hot_score = _apply_quality_boost(item)
        filtered.append(item)

    # Deduplicate (highest score wins as primary representative) using a trigram inverted index (O(N))
    filtered.sort(key=lambda x: (x.hot_score, x.published_at), reverse=True)
    kept: List[NewsItem] = []
    kept_norms: List[str] = []
    kept_grams: List[Set[str]] = []
    gram_index: Dict[str, List[int]] = defaultdict(list)
    seen_urls: Dict[str, int] = {}
    seen_exact: Dict[str, int] = {}

    for item in filtered:
        norm_url = item.url.split("#")[0].strip()
        norm_title = _normalize_title(item.title)
        grams = _char_ngrams(norm_title, 3)

        matched_idx: Optional[int] = None
        if norm_url and norm_url != "#" and norm_url in seen_urls:
            matched_idx = seen_urls[norm_url]
        elif norm_title and norm_title in seen_exact:
            matched_idx = seen_exact[norm_title]
        elif grams:
            # Count shared trigrams via inverted index to narrow candidates to O(1)
            overlap_counts: Dict[int, int] = defaultdict(int)
            for g in grams:
                for idx in gram_index.get(g, ()):
                    overlap_counts[idx] += 1
            for idx, shared in overlap_counts.items():
                if shared < 2 and len(grams) >= 4:
                    continue
                existing_norm = kept_norms[idx]
                if len(norm_title) >= 8 and len(existing_norm) >= 8 and (
                    norm_title in existing_norm or existing_norm in norm_title
                ):
                    matched_idx = idx
                    break
                union_len = len(grams) + len(kept_grams[idx]) - shared
                if union_len > 0 and (shared / union_len) >= 0.65:
                    matched_idx = idx
                    break

        if matched_idx is not None:
            primary = kept[matched_idx]
            if item.source != primary.source and item.source not in primary.also_seen_in:
                primary.also_seen_in.append(item.source)
                primary.hot_score = round(primary.hot_score + 16.0, 2)
            if not primary.summary and item.summary:
                primary.summary = item.summary
            continue

        new_idx = len(kept)
        if norm_url and norm_url != "#":
            seen_urls[norm_url] = new_idx
        if norm_title:
            seen_exact[norm_title] = new_idx
        for g in grams:
            gram_index[g].append(new_idx)
        kept.append(item)
        kept_norms.append(norm_title)
        kept_grams.append(grams)

    return select_items(kept, sort_mode=sort_mode, limit=limit)


def select_items(
    kept: List[NewsItem],
    sort_mode: str = "balanced",
    limit: Optional[int] = None,
) -> List[NewsItem]:
    """Order deduplicated items and select up to `limit` items using the requested strategy."""
    items = list(kept)
    if sort_mode == "latest":
        items.sort(key=lambda x: (x.published_at, x.hot_score), reverse=True)
        return items[:limit] if limit and limit > 0 else items

    if sort_mode == "score":
        items.sort(key=lambda x: (x.hot_score, x.published_at), reverse=True)
        return items[:limit] if limit and limit > 0 else items

    # Default: "balanced" — round-robin across dates and categories
    if not limit or limit <= 0 or limit >= len(items):
        items.sort(key=lambda x: (x.published_date, x.hot_score), reverse=True)
        return items

    by_date_cat: Dict[str, Dict[str, List[NewsItem]]] = defaultdict(lambda: defaultdict(list))
    for item in items:
        by_date_cat[item.published_date][item.category].append(item)

    dates = sorted(by_date_cat.keys(), reverse=True)
    cat_order = ["domestic", "international", "tech_finance", "society_edu", "custom"]
    for d in dates:
        for c in by_date_cat[d]:
            by_date_cat[d][c].sort(key=lambda x: x.hot_score, reverse=True)

    selected: List[NewsItem] = []
    used_ids: Set[str] = set()

    made_progress = True
    while len(selected) < limit and made_progress:
        made_progress = False
        for c in cat_order:
            for d in dates:
                if len(selected) >= limit:
                    break
                bucket = by_date_cat[d].get(c)
                if bucket:
                    cand = bucket.pop(0)
                    if cand.id not in used_ids:
                        selected.append(cand)
                        used_ids.add(cand.id)
                        made_progress = True

    selected.sort(key=lambda x: (x.published_date, x.hot_score), reverse=True)
    return selected
