package com.campusweekly.news

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import org.json.JSONArray
import org.json.JSONObject
import org.w3c.dom.Element
import java.io.ByteArrayInputStream
import java.io.File
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import javax.xml.parsers.DocumentBuilderFactory

class NewsStorage(context: Context) : SQLiteOpenHelper(context, "campus_weekly_news.db", null, 1) {
    private val cfgFile = File(context.filesDir, "custom_sources.json")
    private val uiSettingsFile = File(context.filesDir, "ui_settings.json")

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS news_items (
                id TEXT PRIMARY KEY,
                region TEXT,
                category TEXT,
                source TEXT,
                publisher TEXT,
                title TEXT,
                url TEXT,
                published_at TEXT,
                published_date TEXT,
                hot_score REAL,
                metric_label TEXT,
                summary TEXT,
                fetched_at TEXT,
                also_seen_in TEXT
            )
            """.trimIndent()
        )
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_pub_date ON news_items(published_date)")
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {}

    @Synchronized
    fun saveItems(items: List<NewsItem>) {
        if (items.isEmpty()) return
        val db = writableDatabase
        db.beginTransaction()
        try {
            for (it in items) {
                val cv = ContentValues().apply {
                    put("id", it.id)
                    put("region", it.region)
                    put("category", it.category)
                    put("source", it.source)
                    put("publisher", it.publisher)
                    put("title", it.title)
                    put("url", it.url)
                    put("published_at", it.publishedAt)
                    put("published_date", it.publishedDate)
                    put("hot_score", it.hotScore)
                    put("metric_label", it.metricLabel)
                    put("summary", it.summary)
                    put("fetched_at", it.fetchedAt)
                    put("also_seen_in", JSONArray(it.alsoSeenIn).toString())
                }
                db.insertWithOnConflict("news_items", null, cv, SQLiteDatabase.CONFLICT_REPLACE)
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    @Synchronized
    fun loadItemsSince(cutoffDate: String): List<NewsItem> {
        val out = mutableListOf<NewsItem>()
        val db = readableDatabase
        db.rawQuery(
            "SELECT id,region,category,source,publisher,title,url,published_at,published_date,hot_score,metric_label,summary,fetched_at,also_seen_in FROM news_items WHERE published_date >= ? ORDER BY published_at DESC",
            arrayOf(cutoffDate)
        ).use { c ->
            while (c.moveToNext()) {
                val also = mutableListOf<String>()
                try {
                    val arr = JSONArray(c.getString(13) ?: "[]")
                    for (i in 0 until arr.length()) also.add(arr.optString(i))
                } catch (_: Throwable) {}
                out.add(
                    NewsItem(
                        id = c.getString(0) ?: "",
                        region = c.getString(1) ?: "domestic",
                        category = c.getString(2) ?: "domestic",
                        source = c.getString(3) ?: "",
                        publisher = c.getString(4) ?: "",
                        title = c.getString(5) ?: "",
                        url = c.getString(6) ?: "#",
                        publishedAt = c.getString(7) ?: "",
                        publishedDate = c.getString(8) ?: "",
                        hotScore = c.getDouble(9),
                        metricLabel = c.getString(10) ?: "",
                        summary = c.getString(11) ?: "",
                        fetchedAt = c.getString(12) ?: "",
                        alsoSeenIn = also,
                    )
                )
            }
        }
        return out
    }

    @Synchronized
    fun loadCustomConfig(): JSONObject {
        if (!cfgFile.exists()) {
            return JSONObject().put("proxy_url", "").put("sources", JSONArray())
        }
        return try {
            val obj = JSONObject(cfgFile.readText(Charsets.UTF_8))
            if (!obj.has("proxy_url")) obj.put("proxy_url", "")
            if (!obj.has("sources")) obj.put("sources", JSONArray())
            obj
        } catch (_: Throwable) {
            JSONObject().put("proxy_url", "").put("sources", JSONArray())
        }
    }

    @Synchronized
    fun saveCustomConfig(cfg: JSONObject) {
        cfgFile.parentFile?.mkdirs()
        cfgFile.writeText(cfg.toString(2), Charsets.UTF_8)
    }

    @Synchronized
    fun loadUiSettings(): JSONObject {
        if (!uiSettingsFile.exists()) return JSONObject()
        return try {
            JSONObject(uiSettingsFile.readText(Charsets.UTF_8))
        } catch (_: Throwable) {
            JSONObject()
        }
    }

    @Synchronized
    fun saveUiSettings(patch: JSONObject): JSONObject {
        val current = loadUiSettings()
        val keys = patch.keys()
        while (keys.hasNext()) {
            val k = keys.next()
            current.put(k, patch.get(k))
        }
        uiSettingsFile.parentFile?.mkdirs()
        uiSettingsFile.writeText(current.toString(2), Charsets.UTF_8)
        return current
    }

    fun importSharedContent(rawInput: String, defaultName: String, region: String, category: String): JSONObject {
        val text = rawInput.trim()
        if (text.isEmpty()) {
            return JSONObject().put("ok", false).put("message", "请输入至少一个共享链接或文件内容")
        }
        val cfg = loadCustomConfig()
        val sources = cfg.optJSONArray("sources") ?: JSONArray()
        val existingUrls = HashSet<String>()
        for (i in 0 until sources.length()) {
            existingUrls.add(sources.optJSONObject(i)?.optString("url").orEmpty())
        }
        val added = JSONArray()
        fun addSource(name: String, url: String, reg: String, cat: String) {
            val u = url.trim()
            if (u.isEmpty() || !existingUrls.add(u)) return
            val host = u.substringAfter("://", u).substringBefore("/")
            val entry = JSONObject().apply {
                put("name", name.ifBlank { host }.take(45))
                put("url", u)
                put("region", if (reg == "international") "international" else "domestic")
                put("category", cat.ifBlank { "custom" })
                put("enabled", true)
            }
            sources.put(entry)
            added.put(entry)
        }

        // 1. Direct JSON
        if (text.startsWith("{") || text.startsWith("[")) {
            val items = parseNewsBundleItems(text)
            if (items.isNotEmpty()) {
                saveItems(items)
                return JSONObject().apply {
                    put("ok", true)
                    put("kind", "news_bundle")
                    put("message", "成功导入共享新闻包，共 ${items.size} 条新闻")
                    put("imported_news_count", items.size)
                    put("custom_sources", sources)
                }
            }
            try {
                val arr = if (text.startsWith("[")) JSONArray(text) else JSONObject(text).optJSONArray("sources")
                if (arr != null) {
                    for (i in 0 until arr.length()) {
                        val s = arr.optJSONObject(i) ?: continue
                        val u = s.optString("url")
                        if (u.isNotEmpty()) addSource(s.optString("name"), u, s.optString("region", region), s.optString("category", category))
                    }
                    cfg.put("sources", sources)
                    saveCustomConfig(cfg)
                    return JSONObject().apply {
                        put("ok", true)
                        put("kind", "source_list")
                        put("message", "成功从共享配置导入 ${added.length()} 个新闻源")
                        put("imported_news_count", 0)
                        put("custom_sources", sources)
                    }
                }
            } catch (_: Throwable) {}
        }

        // 2. Direct OPML
        if (text.lowercase().contains("<opml")) {
            for (s in parseOpmlSources(text)) addSource(s.first, s.second, region, category)
            cfg.put("sources", sources)
            saveCustomConfig(cfg)
            return JSONObject().apply {
                put("ok", true)
                put("kind", "opml")
                put("message", "成功从 OPML 导入 ${added.length()} 个订阅源")
                put("imported_news_count", 0)
                put("custom_sources", sources)
            }
        }

        // 3. URLs
        val urls = Regex("https?://[^\\s<>\"']+").findAll(text).map { it.value }.toList()
        if (urls.isEmpty()) {
            return JSONObject().put("ok", false).put("message", "未识别到有效的 http/https 链接或共享 JSON/OPML 内容")
        }

        if (urls.size == 1) {
            val single = urls[0]
            try {
                val body = String(NewsFetcher.httpGet(single, cfg.optString("proxy_url")), Charsets.UTF_8).trimStart()
                if (body.startsWith("{") || body.startsWith("[")) {
                    val items = parseNewsBundleItems(body)
                    if (items.isNotEmpty()) {
                        saveItems(items)
                        return JSONObject().apply {
                            put("ok", true)
                            put("kind", "remote_news_bundle")
                            put("message", "已从共享链接拉取新闻包，共 ${items.size} 条新闻")
                            put("imported_news_count", items.size)
                            put("custom_sources", sources)
                        }
                    }
                } else if (body.take(500).lowercase().contains("<opml")) {
                    for (s in parseOpmlSources(body)) addSource(s.first, s.second, region, category)
                    cfg.put("sources", sources)
                    saveCustomConfig(cfg)
                    return JSONObject().apply {
                        put("ok", true)
                        put("kind", "remote_opml")
                        put("message", "已从共享 OPML 链接导入 ${added.length()} 个新闻源")
                        put("imported_news_count", 0)
                        put("custom_sources", sources)
                    }
                }
            } catch (_: Throwable) {}
        }

        urls.forEachIndexed { idx, u ->
            val lbl = if (idx == 0 && urls.size == 1) defaultName else ""
            addSource(lbl, u, region, category)
        }
        cfg.put("sources", sources)
        saveCustomConfig(cfg)
        return JSONObject().apply {
            put("ok", true)
            put("kind", "urls")
            put("message", "已添加 ${added.length()} 个共享链接源（已跳过重复项）")
            put("imported_news_count", 0)
            put("custom_sources", sources)
        }
    }

    companion object {
        private val ISO_SEC_FMT = DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ssXXX")
        private val DATE_FMT = DateTimeFormatter.ofPattern("yyyy-MM-dd")

        fun parseNewsBundleItems(rawJson: String): List<NewsItem> {
            val rawArr: JSONArray? = try {
                if (rawJson.trimStart().startsWith("[")) {
                    JSONArray(rawJson)
                } else {
                    val obj = JSONObject(rawJson)
                    obj.optJSONArray("items") ?: obj.optJSONArray("news")
                }
            } catch (_: Throwable) {
                null
            }
            if (rawArr == null || rawArr.length() == 0) return emptyList()

            val now = ZonedDateTime.now(NewsFetcher.LOCAL_ZONE)
            val nowIso = now.format(ISO_SEC_FMT)
            val today = now.format(DATE_FMT)
            val out = mutableListOf<NewsItem>()
            for (i in 0 until rawArr.length()) {
                val obj = rawArr.optJSONObject(i) ?: continue
                val title = obj.optString("title").trim()
                if (title.isEmpty()) continue
                val url = obj.optString("url").ifBlank { obj.optString("link", "#") }.trim()
                val pubAt = obj.optString("published_at").ifBlank { nowIso }
                val pubDate = obj.optString("published_date").ifBlank { pubAt.take(10).ifBlank { today } }
                val reg = obj.optString("region", "domestic").let { if (it == "international") it else "domestic" }
                val cat = obj.optString("category", "custom").ifBlank { "custom" }
                val id = obj.optString("id").ifBlank { "shared-$i-${kotlin.math.abs(title.hashCode()) % 1000000}" }
                out.add(
                    NewsItem(
                        id = id,
                        region = reg,
                        category = cat,
                        source = obj.optString("source", "共享新闻包"),
                        publisher = obj.optString("publisher").ifBlank { obj.optString("source", "共享导入") },
                        title = title,
                        url = url.ifEmpty { "#" },
                        publishedAt = pubAt,
                        publishedDate = pubDate,
                        hotScore = obj.optDouble("hot_score", 110.0),
                        metricLabel = obj.optString("metric_label", "共享导入"),
                        summary = obj.optString("summary", ""),
                        fetchedAt = nowIso,
                    )
                )
            }
            return out
        }

        private fun parseOpmlSources(xml: String): List<Pair<String, String>> {
            val out = mutableListOf<Pair<String, String>>()
            try {
                val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder()
                    .parse(ByteArrayInputStream(xml.toByteArray(Charsets.UTF_8)))
                val nodes = doc.getElementsByTagName("outline")
                for (i in 0 until nodes.length) {
                    val el = nodes.item(i) as? Element ?: continue
                    val u = el.getAttribute("xmlUrl").ifBlank { el.getAttribute("xmlurl") }.trim()
                    if (u.isEmpty()) continue
                    val nm = el.getAttribute("title").ifBlank { el.getAttribute("text") }.ifBlank { u.substringAfter("://", u).substringBefore("/") }
                    out.add(nm.take(40) to u)
                }
            } catch (_: Throwable) {}
            return out
        }
    }
}
