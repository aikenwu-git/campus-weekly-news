package com.campusweekly.news

import java.util.Locale
import kotlin.math.min
import kotlin.math.round

object NewsProcessor {
    private val PUNCT_RE = Regex("[\\p{Punct}\\p{IsPunctuation}\\s_]+")
    private val LEADING_BRACKET_RE = Regex("^\\s*(?:[（(][^（）()]{1,32}[）)]|[【\\[][^【】\\[\\]]{1,32}[】\\]])\\s*")
    private val TRAILING_BRACKET_RE = Regex("\\s*(?:[（(][^（）()]{1,32}[）)]|[【\\[][^【】\\[\\]]{1,32}[】\\]])\\s*$")
    private val BAR_SPLIT_RE = Regex("\\s*[｜|丨]\\s*")
    private val PURE_ASCII_TAG_RE = Regex("^[（(\\[\\s]*[A-Za-z0-9.+-]{1,8}[\\s）)\\]]*$")
    private val TERM_SPLIT_RE = Regex("[,，、;；\\s]+")

    private val NOISE_PATTERNS = listOf(
        "冲上热搜", "热搜第一", "登上热搜", "网友刷屏", "追星", "官宣恋情",
        "绯闻", "粉丝", "八卦", "综艺", "塌房", "红毯", "造型曝光", "生图",
        "大片", "穿搭", "种草", "好物推荐", "优惠券", "抽奖", "福利来了",
        "年度阅读报告", "点击领取", "直播预告", "今晚播出", "今晚九点档",
        "敬请期待", "早安", "晚安", "微视频", "图集", "高清大图", "组图",
        "短视频", "辟谣｜"
    )

    private val DOMESTIC_TRUSTED_PREFIXES = listOf(
        "央视网", "中新网", "新浪", "IT之家"
    )

    private val INTL_SENSITIVE_DIRECT_TERMS = listOf(
        "强权", "极权", "专制", "独裁", "威权", "中共", "共产党", "政权",
        "六四", "天安门", "法轮功", "达赖", "藏独", "疆独", "台独", "港独",
        "集中营", "再教育营", "维吾尔", "人权迫害", "异见人士", "异议人士",
        "政治犯", "言论审查", "新闻审查", "网络审查", "政治清洗", "政变",
        "颠覆政权", "反共", "民主运动", "镇压抗议", "国安法打压", "武统",
        "入侵台湾", "中国崩溃", "体制崩溃", "牢不可破的强权",
        "ccp", "chinese communist", "communist party of china", "xi jinping",
        "tiananmen", "uyghur", "uighur", "xinjiang", "falun gong", "dalai lama",
        "tibetan independence", "taiwan independence", "hong kong crackdown",
        "hong kong protest", "national security law", "dissident", "political prisoner",
        "authoritarian", "totalitarian", "dictator", "dictatorship", "autocrat",
        "regime collapse", "human rights abuse", "forced labor", "censorship",
        "pro-democracy", "china crackdown", "beijing crackdown", "invade taiwan",
        "taiwan invasion", "political purge"
    )

    private val INTL_CHINA_SUBJECT_TERMS = listOf(
        "中国", "中方", "北京", "大陆", "两岸", "台湾", "香港", "澳门",
        "china", "chinese", "beijing", "prc", "taiwan", "hong kong"
    )

    private val INTL_CHINA_NEGATIVE_FRAME_TERMS = listOf(
        "苏联", "崩溃", "脆弱", "威胁", "野心", "霸权", "渗透", "间谍",
        "打压", "监控", "洗脑", "宣传战", "倒退", "危机四伏", "清算", "镇压",
        "人权", "自由倒退", "制裁中国", "脱钩断链", "敌对", "恐吓", "胁迫",
        "soviet", "fragile", "brittle", "collapse", "threat", "spy", "espionage",
        "surveillance", "propaganda", "aggression", "coercion", "coerce",
        "backslide", "repression", "suppress", "suppression", "human rights",
        "sanction", "intimidation", "purge", "crackdown", "tyranny"
    )

    fun isOverseasSource(item: NewsItem): Boolean {
        if (item.category == "custom" && item.region == "domestic") return false
        val src = item.source.trim()
        return DOMESTIC_TRUSTED_PREFIXES.none { src.startsWith(it) }
    }

    fun isSafeInternationalNews(item: NewsItem): Boolean {
        if (!isOverseasSource(item)) return true
        val text = "${item.title} ${item.summary}".lowercase(Locale.ROOT)
        if (INTL_SENSITIVE_DIRECT_TERMS.any { text.contains(it) }) return false
        if (INTL_CHINA_SUBJECT_TERMS.any { text.contains(it) } &&
            INTL_CHINA_NEGATIVE_FRAME_TERMS.any { text.contains(it) }
        ) {
            return false
        }
        return true
    }

    private val HARD_NEWS_BOOST_TERMS = listOf(
        "发布", "出台", "实施", "通过", "启动", "通车", "发射", "突破",
        "公布", "签署", "宣布", "达成", "获批", "优化", "调整", "增长",
        "下降", "同比", "首次", "全球", "联合国", "教育部", "科技部",
        "外交部", "国家统计局", "央行", "关税", "协议", "峰会",
        "人工智能", "AI", "新能源", "航天", "高校"
    )

    fun cleanNewsTitle(title: String?): String {
        var text = (title ?: "").trim()
        if (text.isEmpty()) return ""

        repeat(4) {
            val before = text
            val mLead = LEADING_BRACKET_RE.find(text)
            if (mLead != null) {
                val cand = text.substring(mLead.range.last + 1).trim()
                if (cand.length >= 6) text = cand
            }
            val mTrail = TRAILING_BRACKET_RE.find(text)
            if (mTrail != null) {
                val tag = mTrail.value.trim()
                val cand = text.substring(0, mTrail.range.first).trim()
                if (cand.length >= 6 && !PURE_ASCII_TAG_RE.matches(tag)) {
                    text = cand
                }
            }
            if (text.any { it == '｜' || it == '|' || it == '丨' }) {
                val parts = BAR_SPLIT_RE.split(text).map { it.trim() }.filter { it.isNotEmpty() }
                if (parts.size >= 2) {
                    val left = parts.first()
                    val rightAll = parts.drop(1).joinToString(" ").trim()
                    val leftAll = parts.dropLast(1).joinToString(" ").trim()
                    val right = parts.last()
                    if (
                        right.length <= 14 &&
                        leftAll.length >= 10 &&
                        leftAll.length >= right.length + 3 &&
                        right.none { it == '？' || it == '！' || it == '，' || it == '：' }
                    ) {
                        text = leftAll
                    } else if (rightAll.length >= 7 && (left.length <= 22 || rightAll.length >= left.length)) {
                        text = rightAll
                    }
                }
            }
            text = text.trim(' ', '\t', '\r', '\n', '｜', '|', '丨', '·', '—', '-')
            if (text == before) return@repeat
        }
        return text.ifEmpty { (title ?: "").trim() }
    }

    private fun normalizeTitle(title: String): String =
        PUNCT_RE.replace(title.lowercase(Locale.ROOT), "")

    private fun charNgrams(text: String, n: Int = 3): Set<String> {
        if (text.isEmpty()) return emptySet()
        if (text.length <= n) return setOf(text)
        val out = HashSet<String>(text.length)
        for (i in 0..(text.length - n)) {
            out.add(text.substring(i, i + n))
        }
        return out
    }

    private fun parseTerms(raw: String?): List<String> {
        if (raw.isNullOrBlank()) return emptyList()
        return TERM_SPLIT_RE.split(raw.trim()).map { it.lowercase(Locale.ROOT) }.filter { it.isNotEmpty() }
    }

    fun isSubstantiveNews(item: NewsItem): Boolean {
        val title = item.title.trim()
        val cjkCount = title.count { it in '\u4e00'..'\u9fff' }
        if (cjkCount > 0) {
            if (title.length < 9) return false
        } else {
            if (title.split(Regex("\\s+")).size < 4) return false
        }
        val lower = title.lowercase(Locale.ROOT)
        for (bad in NOISE_PATTERNS) {
            if (lower.contains(bad.lowercase(Locale.ROOT))) return false
        }
        if (title.endsWith("？") && title.length < 16 &&
            listOf("为何", "如何", "是否", "能否").none { title.contains(it) }
        ) {
            return false
        }
        return true
    }

    private fun applyQualityBoost(item: NewsItem): Double {
        var score = item.hotScore
        val text = "${item.title} ${item.summary}"
        val hits = HARD_NEWS_BOOST_TERMS.count { text.contains(it) }
        score += min(24.0, hits * 5.0)
        if (item.title.length in 12..36) score += 8.0
        if (item.summary.length >= 25) score += 5.0
        return round(score * 100.0) / 100.0
    }

    fun deduplicateAndRank(
        items: List<NewsItem>,
        keyword: String? = null,
        excludeKeyword: String? = null,
        categories: Collection<String>? = null,
        strictNews: Boolean = true,
        cleanTitles: Boolean = true,
        safeIntlFilter: Boolean = true,
        sortMode: String = "balanced",
        limit: Int? = null,
    ): List<NewsItem> {
        val incTerms = parseTerms(keyword)
        val excTerms = parseTerms(excludeKeyword)
        val catSet = categories?.toSet()

        val filtered = ArrayList<NewsItem>(items.size)
        for (raw in items) {
            val item = raw.copy(alsoSeenIn = raw.alsoSeenIn.toMutableList())
            if (catSet != null && item.category !in catSet) continue
            if (safeIntlFilter && !isSafeInternationalNews(item)) continue
            if (strictNews && item.category != "custom" && !isSubstantiveNews(item)) continue
            if (cleanTitles) {
                val cleaned = cleanNewsTitle(item.title)
                if (cleaned.isNotEmpty()) item.title = cleaned
                if (strictNews && item.category != "custom" && !isSubstantiveNews(item)) continue
            }
            val haystack = "${item.title} ${item.summary} ${item.publisher} ${item.source}".lowercase(Locale.ROOT)
            if (incTerms.isNotEmpty() && incTerms.none { haystack.contains(it) }) continue
            if (excTerms.isNotEmpty() && excTerms.any { haystack.contains(it) }) continue
            item.hotScore = applyQualityBoost(item)
            filtered.add(item)
        }

        filtered.sortWith(compareByDescending<NewsItem> { it.hotScore }.thenByDescending { it.publishedAt })

        val kept = ArrayList<NewsItem>()
        val keptNorms = ArrayList<String>()
        val keptGrams = ArrayList<Set<String>>()
        val gramIndex = HashMap<String, MutableList<Int>>()
        val seenUrls = HashMap<String, Int>()
        val seenExact = HashMap<String, Int>()

        for (item in filtered) {
            val normUrl = item.url.substringBefore("#").trim()
            val normTitle = normalizeTitle(item.title)
            val grams = charNgrams(normTitle, 3)

            var matchedIdx: Int? = null
            if (normUrl.isNotEmpty() && normUrl != "#" && seenUrls.containsKey(normUrl)) {
                matchedIdx = seenUrls[normUrl]
            } else if (normTitle.isNotEmpty() && seenExact.containsKey(normTitle)) {
                matchedIdx = seenExact[normTitle]
            } else if (grams.isNotEmpty()) {
                val overlap = HashMap<Int, Int>()
                for (g in grams) {
                    val ids = gramIndex[g] ?: continue
                    for (idx in ids) {
                        overlap[idx] = (overlap[idx] ?: 0) + 1
                    }
                }
                for ((idx, shared) in overlap) {
                    if (shared < 2 && grams.size >= 4) continue
                    val existing = keptNorms[idx]
                    if (normTitle.length >= 8 && existing.length >= 8 &&
                        (normTitle.contains(existing) || existing.contains(normTitle))
                    ) {
                        matchedIdx = idx
                        break
                    }
                    val unionLen = grams.size + keptGrams[idx].size - shared
                    if (unionLen > 0 && shared.toDouble() / unionLen >= 0.65) {
                        matchedIdx = idx
                        break
                    }
                }
            }

            if (matchedIdx != null) {
                val primary = kept[matchedIdx]
                if (item.source != primary.source && item.source !in primary.alsoSeenIn) {
                    primary.alsoSeenIn.add(item.source)
                    primary.hotScore = round((primary.hotScore + 16.0) * 100.0) / 100.0
                }
                if (primary.summary.isEmpty() && item.summary.isNotEmpty()) {
                    primary.summary = item.summary
                }
                continue
            }

            val newIdx = kept.size
            if (normUrl.isNotEmpty() && normUrl != "#") seenUrls[normUrl] = newIdx
            if (normTitle.isNotEmpty()) seenExact[normTitle] = newIdx
            for (g in grams) {
                gramIndex.getOrPut(g) { mutableListOf() }.add(newIdx)
            }
            kept.add(item)
            keptNorms.add(normTitle)
            keptGrams.add(grams)
        }

        return selectItems(kept, sortMode, limit)
    }

    fun selectItems(kept: List<NewsItem>, sortMode: String = "balanced", limit: Int? = null): List<NewsItem> {
        val items = kept.toMutableList()
        if (sortMode == "latest") {
            items.sortWith(compareByDescending<NewsItem> { it.publishedAt }.thenByDescending { it.hotScore })
            return if (limit != null && limit > 0) items.take(limit) else items
        }
        if (sortMode == "score") {
            items.sortWith(compareByDescending<NewsItem> { it.hotScore }.thenByDescending { it.publishedAt })
            return if (limit != null && limit > 0) items.take(limit) else items
        }
        if (limit == null || limit <= 0 || limit >= items.size) {
            items.sortWith(compareByDescending<NewsItem> { it.publishedDate }.thenByDescending { it.hotScore })
            return items
        }

        val byDateCat = HashMap<String, HashMap<String, MutableList<NewsItem>>>()
        for (item in items) {
            byDateCat.getOrPut(item.publishedDate) { HashMap() }
                .getOrPut(item.category) { mutableListOf() }
                .add(item)
        }
        val dates = byDateCat.keys.sortedDescending()
        val catOrder = listOf("domestic", "international", "tech_finance", "society_edu", "custom")
        for (d in dates) {
            byDateCat[d]?.values?.forEach { list -> list.sortByDescending { it.hotScore } }
        }

        val selected = mutableListOf<NewsItem>()
        val usedIds = HashSet<String>()
        var progressed = true
        while (selected.size < limit && progressed) {
            progressed = false
            for (c in catOrder) {
                for (d in dates) {
                    if (selected.size >= limit) break
                    val bucket = byDateCat[d]?.get(c)
                    if (!bucket.isNullOrEmpty()) {
                        val cand = bucket.removeAt(0)
                        if (usedIds.add(cand.id)) {
                            selected.add(cand)
                            progressed = true
                        }
                    }
                }
            }
        }
        selected.sortWith(compareByDescending<NewsItem> { it.publishedDate }.thenByDescending { it.hotScore })
        return selected
    }

    fun buildTickerText(items: List<NewsItem>, separator: String = "   ◆   ", includeTag: Boolean = true): String {
        return items.joinToString(separator) { item ->
            if (includeTag) {
                val tag = (CATEGORY_LABELS[item.category] ?: "资讯").take(2)
                "【$tag】${item.title}"
            } else {
                item.title
            }
        }
    }

    fun buildMarkdown(
        items: List<NewsItem>,
        days: Int,
        cutoffStr: String,
        nowStr: String,
        prefixLine: String = "gztv.com/news",
    ): String {
        val sb = StringBuilder()
        sb.append("# 过去 $days 天国内外新闻精选周报\n\n")
        sb.append("- **覆盖时间**：`$cutoffStr` ~ `$nowStr` (UTC+8)\n")
        sb.append("- **精选真新闻总计**：`${items.size}` 条\n\n")
        if (items.isNotEmpty()) {
            sb.append("## 📰 精选新闻标题（可直接复制）\n\n```text\n")
            val pref = prefixLine.trim()
            if (pref.isNotEmpty()) sb.append(pref).append('\n')
            for (it in items) sb.append(it.title).append('\n')
            sb.append("```\n\n")
        }
        items.groupBy { it.publishedDate }.toSortedMap(compareByDescending { it }).forEach { (date, list) ->
            sb.append("### $date（${list.size} 条）\n\n")
            list.forEachIndexed { i, it ->
                sb.append("${i + 1}. [${it.title}](${it.url}) — *${it.publisher}*\n")
            }
            sb.append('\n')
        }
        return sb.toString()
    }
}
