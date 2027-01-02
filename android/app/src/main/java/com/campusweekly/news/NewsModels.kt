package com.campusweekly.news

import org.json.JSONArray
import org.json.JSONObject

val CATEGORY_LABELS = mapOf(
    "domestic" to "国内要闻",
    "international" to "国际要闻",
    "tech_finance" to "科技财经",
    "society_edu" to "社会科教",
    "custom" to "共享导入",
)

data class NewsItem(
    val id: String,
    val region: String,
    val category: String,
    val source: String,
    val publisher: String,
    var title: String,
    val url: String,
    val publishedAt: String,
    val publishedDate: String,
    var hotScore: Double,
    val metricLabel: String,
    var summary: String = "",
    val fetchedAt: String = "",
    val alsoSeenIn: MutableList<String> = mutableListOf(),
) {
    fun toJson(): JSONObject = JSONObject().apply {
        put("id", id)
        put("region", region)
        put("category", category)
        put("source", source)
        put("publisher", publisher)
        put("title", title)
        put("url", url)
        put("published_at", publishedAt)
        put("published_date", publishedDate)
        put("hot_score", hotScore)
        put("metric_label", metricLabel)
        put("summary", summary)
        put("fetched_at", fetchedAt)
        put("also_seen_in", JSONArray(alsoSeenIn))
    }

    companion object {
        fun fromJson(obj: JSONObject): NewsItem {
            val also = mutableListOf<String>()
            val arr = obj.optJSONArray("also_seen_in")
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    val v = arr.optString(i).trim()
                    if (v.isNotEmpty()) also.add(v)
                }
            }
            return NewsItem(
                id = obj.optString("id"),
                region = obj.optString("region", "domestic"),
                category = obj.optString("category", "domestic"),
                source = obj.optString("source"),
                publisher = obj.optString("publisher"),
                title = obj.optString("title"),
                url = obj.optString("url", "#"),
                publishedAt = obj.optString("published_at"),
                publishedDate = obj.optString("published_date"),
                hotScore = obj.optDouble("hot_score", 0.0),
                metricLabel = obj.optString("metric_label"),
                summary = obj.optString("summary"),
                fetchedAt = obj.optString("fetched_at"),
                alsoSeenIn = also,
            )
        }
    }
}

data class SourceStatus(
    val name: String,
    val region: String,
    val ok: Boolean,
    val fetchedCount: Int,
    val keptCount: Int,
    val elapsedMs: Long,
    val campusDirect: Boolean,
    val error: String = "",
) {
    fun toJson(): JSONObject = JSONObject().apply {
        put("name", name)
        put("region", region)
        put("ok", ok)
        put("fetched_count", fetchedCount)
        put("kept_count", keptCount)
        put("elapsed_ms", elapsedMs)
        put("campus_direct", campusDirect)
        put("error", error)
    }
}

data class CCTVSource(
    val name: String,
    val channel: String,
    val pages: Int,
    val region: String,
    val category: String,
    val weight: Double = 1.35,
)

data class SinaSource(
    val name: String,
    val lid: Int,
    val pages: Int,
    val region: String,
    val category: String,
    val weight: Double = 1.05,
)

data class RSSSource(
    val name: String,
    val url: String,
    val region: String,
    val category: String,
    val weight: Double = 1.0,
    val campusDirect: Boolean = true,
    val isGoogleNews: Boolean = false,
)

object NewsConfig {
    const val DEFAULT_DAYS = 7
    const val DEFAULT_LIMIT = 45
    const val REQUEST_TIMEOUT_MS = 10_000
    const val USER_AGENT =
        "Mozilla/5.0 (Linux; Android 14; Mobile) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Mobile Safari/537.36"

    val CCTV_SOURCES = listOf(
        CCTVSource("央视网·国内要闻", "china", 3, "domestic", "domestic", 1.45),
        CCTVSource("央视网·国际要闻", "world", 2, "international", "international", 1.45),
        CCTVSource("央视网·社会民生", "society", 2, "domestic", "society_edu", 1.30),
        CCTVSource("央视网·科技前沿", "tech", 1, "domestic", "tech_finance", 1.30),
        CCTVSource("央视网·财经资讯", "economy_zixun", 1, "domestic", "tech_finance", 1.30),
    )

    val SINA_SOURCES = listOf(
        SinaSource("新浪科技·正规资讯", 2515, 2, "domestic", "tech_finance", 1.05),
        SinaSource("新浪财经·环球市场", 2516, 2, "international", "tech_finance", 1.10),
    )

    fun buildRssSources(days: Int = DEFAULT_DAYS, mode: String = "campus"): List<RSSSource> {
        val d = days.coerceAtLeast(1)
        val window = "${d}d"
        val list = mutableListOf(
            RSSSource("中新网·国内要闻", "https://www.chinanews.com.cn/rss/china.xml", "domestic", "domestic", 1.35, true),
            RSSSource("中新网·国际要闻", "https://www.chinanews.com.cn/rss/world.xml", "international", "international", 1.35, true),
            RSSSource("中新网·财经要闻", "https://www.chinanews.com.cn/rss/finance.xml", "domestic", "tech_finance", 1.20, true),
            RSSSource("中新网·社会民生", "https://www.chinanews.com.cn/rss/society.xml", "domestic", "society_edu", 1.20, true),
            RSSSource("中新网·科教文化", "https://www.chinanews.com.cn/rss/culture.xml", "domestic", "society_edu", 1.25, true),
            RSSSource("IT之家·科技资讯", "https://www.ithome.com/rss/", "domestic", "tech_finance", 0.95, true),
        )
        if (mode == "global") {
            list.addAll(
                listOf(
                    RSSSource("BBC World News", "https://feeds.bbci.co.uk/news/world/rss.xml", "international", "international", 1.35, false),
                    RSSSource("The Guardian World", "https://www.theguardian.com/world/rss", "international", "international", 1.30, false),
                    RSSSource("NYTimes World", "https://rss.nytimes.com/services/xml/rss/nyt/World.xml", "international", "international", 1.30, false),
                    RSSSource("NPR World", "https://feeds.npr.org/1004/rss.xml", "international", "international", 1.20, false),
                    RSSSource("Al Jazeera", "https://www.aljazeera.com/xml/rss/all.xml", "international", "international", 1.15, false),
                    RSSSource(
                        "Google News 中文(近${d}天)",
                        "https://news.google.com/rss/search?q=%E4%B8%AD%E5%9B%BD+when:$window&hl=zh-CN&gl=CN&ceid=CN:zh-Hans",
                        "domestic", "domestic", 1.15, false, isGoogleNews = true
                    ),
                    RSSSource(
                        "Google News Global(近${d}天)",
                        "https://news.google.com/rss/search?q=(world+OR+global+OR+economy)+when:$window&hl=en-US&gl=US&ceid=US:en",
                        "international", "international", 1.15, false, isGoogleNews = true
                    ),
                )
            )
        }
        return list
    }
}
