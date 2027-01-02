package com.campusweekly.news

import android.text.Html
import org.json.JSONArray
import org.json.JSONObject
import org.w3c.dom.Element
import java.io.ByteArrayInputStream
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.URI
import java.net.URL
import java.security.MessageDigest
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.math.max
import kotlin.math.round

object NewsFetcher {
    val LOCAL_ZONE: ZoneId = ZoneId.of("Asia/Shanghai")
    private val TAG_RE = Regex("<[^>]+>")
    private val WS_RE = Regex("\\s+")
    private val NON_WORD_RE = Regex("[\\W_]+")
    private val ISO_SEC_FMT = DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ssXXX")
    private val DATE_FMT = DateTimeFormatter.ofPattern("yyyy-MM-dd")

    fun cleanText(text: String?, maxLen: Int = 240): String {
        if (text.isNullOrBlank()) return ""
        val noTags = TAG_RE.replace(text, " ")
        val unescaped = try {
            Html.fromHtml(noTags, Html.FROM_HTML_MODE_LEGACY).toString()
        } catch (_: Throwable) {
            noTags
        }
        val cleaned = WS_RE.replace(unescaped, " ").trim()
        return if (cleaned.length > maxLen) cleaned.take(maxLen - 1).trimEnd() + "…" else cleaned
    }

    fun makeId(region: String, title: String, url: String): String {
        val normTitle = NON_WORD_RE.replace(title.lowercase(Locale.ROOT), "")
        val raw = "$region|$normTitle|${url.substringBefore('?')}"
        val digest = MessageDigest.getInstance("SHA-1").digest(raw.toByteArray(Charsets.UTF_8))
        return digest.joinToString("") { "%02x".format(it) }.take(16)
    }

    fun httpGet(urlStr: String, proxyUrl: String = "", timeoutMs: Int = NewsConfig.REQUEST_TIMEOUT_MS): ByteArray {
        val url = URL(urlStr)
        val conn = openConnectionWithProxy(url, proxyUrl)
        conn.requestMethod = "GET"
        conn.connectTimeout = timeoutMs
        conn.readTimeout = timeoutMs
        conn.instanceFollowRedirects = true
        conn.setRequestProperty("User-Agent", NewsConfig.USER_AGENT)
        conn.setRequestProperty("Accept", "application/json, application/rss+xml, application/xml, text/xml, */*")
        conn.setRequestProperty("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.8")
        try {
            val code = conn.responseCode
            if (code !in 200..299) {
                throw RuntimeException("HTTP $code")
            }
            return conn.inputStream.use { it.readBytes() }
        } finally {
            conn.disconnect()
        }
    }

    private fun openConnectionWithProxy(url: URL, proxyUrl: String): HttpURLConnection {
        val p = proxyUrl.trim()
        if (p.isNotEmpty()) {
            val normalized = if ("://" in p) p else "http://$p"
            val uri = URI(normalized)
            val host = uri.host
            val port = if (uri.port > 0) uri.port else 7890
            if (!host.isNullOrEmpty()) {
                val type = if (uri.scheme.equals("socks", true) || uri.scheme.equals("socks5", true)) {
                    Proxy.Type.SOCKS
                } else {
                    Proxy.Type.HTTP
                }
                return url.openConnection(Proxy(type, InetSocketAddress(host, port))) as HttpURLConnection
            }
        }
        return url.openConnection() as HttpURLConnection
    }

    fun parseDateTime(raw: String?): ZonedDateTime? {
        val s = raw?.trim() ?: return null
        if (s.isEmpty()) return null
        // RFC 1123 (RSS pubDate)
        try {
            return ZonedDateTime.parse(s, DateTimeFormatter.RFC_1123_DATE_TIME).withZoneSameInstant(LOCAL_ZONE)
        } catch (_: Throwable) {}
        // ISO Offset / Zoned
        try {
            return ZonedDateTime.parse(s, DateTimeFormatter.ISO_DATE_TIME).withZoneSameInstant(LOCAL_ZONE)
        } catch (_: Throwable) {}
        try {
            return Instant.parse(s).atZone(LOCAL_ZONE)
        } catch (_: Throwable) {}

        val patterns = listOf(
            "yyyy-MM-dd HH:mm:ss",
            "yyyy-MM-dd HH:mm",
            "yyyy/MM/dd HH:mm:ss",
            "EEE, dd MMM yyyy HH:mm:ss Z",
            "EEE, d MMM yyyy HH:mm:ss Z",
            "EEE, dd MMM yyyy HH:mm:ss zzz",
        )
        for (pat in patterns) {
            try {
                val fmt = DateTimeFormatter.ofPattern(pat, Locale.ENGLISH)
                return if (pat.contains("Z") || pat.contains("z")) {
                    ZonedDateTime.parse(s, fmt).withZoneSameInstant(LOCAL_ZONE)
                } else {
                    LocalDateTime.parse(s, fmt).atZone(LOCAL_ZONE)
                }
            } catch (_: Throwable) {}
        }
        try {
            return LocalDate.parse(s.take(10), DATE_FMT).atStartOfDay(LOCAL_ZONE)
        } catch (_: Throwable) {}
        return null
    }

    private fun splitGoogleTitle(title: String): Pair<String, String> {
        val idx = title.lastIndexOf(" - ")
        if (idx > 0) {
            val head = title.substring(0, idx).trim()
            val pub = title.substring(idx + 3).trim()
            if (head.isNotEmpty() && pub.length <= 40) return head to pub
        }
        return title.trim() to ""
    }

    private fun fetchCctv(source: CCTVSource, cutoff: ZonedDateTime, now: ZonedDateTime, proxyUrl: String): Pair<List<NewsItem>, SourceStatus> {
        val t0 = System.nanoTime()
        val fetchedIso = now.format(ISO_SEC_FMT)
        var totalFetched = 0
        val results = mutableListOf<NewsItem>()
        try {
            for (page in 1..source.pages) {
                val url = "https://news.cctv.com/2019/07/gaiban/cmsdatainterface/page/${source.channel}_$page.jsonp?cb=${source.channel}"
                val txt = String(httpGet(url, proxyUrl), Charsets.UTF_8).trim()
                val lp = txt.indexOf('(')
                val rp = txt.lastIndexOf(')')
                if (lp < 0 || rp <= lp) continue
                val data = JSONObject(txt.substring(lp + 1, rp))
                val arr = data.optJSONObject("data")?.optJSONArray("list") ?: JSONArray()
                totalFetched += arr.length()

                var reachedOlder = false
                for (i in 0 until arr.length()) {
                    val item = arr.optJSONObject(i) ?: continue
                    val title = cleanText(item.optString("title"), 180)
                    val link = item.optString("url").trim()
                    if (title.isEmpty() || link.isEmpty()) continue
                    val pubDt = parseDateTime(item.optString("focus_date")) ?: continue
                    if (pubDt.isBefore(cutoff)) {
                        reachedOlder = true
                        continue
                    }
                    if (pubDt.isAfter(now.plusHours(6))) continue
                    val rankBonus = max(25.0, 100.0 - i * 0.6)
                    val hotScore = round(rankBonus * source.weight * 100.0) / 100.0
                    results.add(
                        NewsItem(
                            id = makeId(source.region, title, link),
                            region = source.region,
                            category = source.category,
                            source = source.name,
                            publisher = "央视网",
                            title = title,
                            url = link,
                            publishedAt = pubDt.format(ISO_SEC_FMT),
                            publishedDate = pubDt.format(DATE_FMT),
                            hotScore = hotScore,
                            metricLabel = CATEGORY_LABELS[source.category] ?: source.category,
                            summary = cleanText(item.optString("brief"), 220),
                            fetchedAt = fetchedIso,
                        )
                    )
                }
                if (reachedOlder) break
            }
            val ms = (System.nanoTime() - t0) / 1_000_000
            return results to SourceStatus(source.name, source.region, true, totalFetched, results.size, ms, true)
        } catch (e: Throwable) {
            val ms = (System.nanoTime() - t0) / 1_000_000
            return emptyList<NewsItem>() to SourceStatus(source.name, source.region, false, totalFetched, 0, ms, true, "${e.javaClass.simpleName}: ${e.message}")
        }
    }

    private fun fetchSina(source: SinaSource, cutoff: ZonedDateTime, now: ZonedDateTime, proxyUrl: String): Pair<List<NewsItem>, SourceStatus> {
        val t0 = System.nanoTime()
        val fetchedIso = now.format(ISO_SEC_FMT)
        var totalFetched = 0
        val results = mutableListOf<NewsItem>()
        try {
            for (page in 1..source.pages) {
                val url = "https://feed.mix.sina.com.cn/api/roll/get?pageid=153&lid=${source.lid}&k=&num=50&page=$page"
                val data = JSONObject(String(httpGet(url, proxyUrl), Charsets.UTF_8))
                val arr = data.optJSONObject("result")?.optJSONArray("data") ?: JSONArray()
                totalFetched += arr.length()

                var reachedOlder = false
                for (i in 0 until arr.length()) {
                    val item = arr.optJSONObject(i) ?: continue
                    val title = cleanText(item.optString("title"), 180)
                    val link = item.optString("url").trim()
                    if (title.isEmpty() || link.isEmpty()) continue
                    val ctime = item.optString("ctime").toLongOrNull() ?: continue
                    val pubDt = Instant.ofEpochSecond(ctime).atZone(LOCAL_ZONE)
                    if (pubDt.isBefore(cutoff)) {
                        reachedOlder = true
                        continue
                    }
                    if (pubDt.isAfter(now.plusHours(6))) continue
                    val publisher = cleanText(item.optString("media_name"), 30).ifEmpty { source.name }
                    val summary = cleanText(item.optString("intro").ifEmpty { item.optString("summary") }, 200)
                    val rankBonus = max(20.0, 92.0 - i * 0.8)
                    val hotScore = round(rankBonus * source.weight * 100.0) / 100.0
                    results.add(
                        NewsItem(
                            id = makeId(source.region, title, link),
                            region = source.region,
                            category = source.category,
                            source = source.name,
                            publisher = publisher,
                            title = title,
                            url = link,
                            publishedAt = pubDt.format(ISO_SEC_FMT),
                            publishedDate = pubDt.format(DATE_FMT),
                            hotScore = hotScore,
                            metricLabel = CATEGORY_LABELS[source.category] ?: source.category,
                            summary = summary,
                            fetchedAt = fetchedIso,
                        )
                    )
                }
                if (reachedOlder) break
            }
            val ms = (System.nanoTime() - t0) / 1_000_000
            return results to SourceStatus(source.name, source.region, true, totalFetched, results.size, ms, true)
        } catch (e: Throwable) {
            val ms = (System.nanoTime() - t0) / 1_000_000
            return emptyList<NewsItem>() to SourceStatus(source.name, source.region, false, totalFetched, 0, ms, true, "${e.javaClass.simpleName}: ${e.message}")
        }
    }

    private fun childText(el: Element, vararg tagNames: String): String {
        for (tn in tagNames) {
            val nodes = el.getElementsByTagName(tn)
            if (nodes.length > 0) {
                val txt = nodes.item(0)?.textContent?.trim()
                if (!txt.isNullOrEmpty()) return txt
            }
        }
        return ""
    }

    private fun fetchRss(source: RSSSource, cutoff: ZonedDateTime, now: ZonedDateTime, proxyUrl: String): Pair<List<NewsItem>, SourceStatus> {
        val t0 = System.nanoTime()
        val fetchedIso = now.format(ISO_SEC_FMT)
        try {
            val raw = String(httpGet(source.url, proxyUrl), Charsets.UTF_8).trimStart('\uFEFF', ' ', '\t', '\r', '\n')
            if (raw.startsWith("{") || raw.startsWith("[")) {
                val bundle = NewsStorage.parseNewsBundleItems(raw)
                val cutoffDate = cutoff.format(DATE_FMT)
                val kept = bundle.filter { it.publishedDate >= cutoffDate }
                val ms = (System.nanoTime() - t0) / 1_000_000
                return kept to SourceStatus(source.name, source.region, true, bundle.size, kept.size, ms, source.campusDirect)
            }

            val sanitizedXml = raw.replace(Regex("&(?!(?:amp|lt|gt|quot|apos|#\\d+|#x[0-9a-fA-F]+);)"), "&amp;")
            val factory = DocumentBuilderFactory.newInstance().apply {
                isNamespaceAware = false
                try { setFeature("http://apache.org/xml/features/disallow-doctype-decl", false) } catch (_: Throwable) {}
            }
            val doc = factory.newDocumentBuilder().parse(ByteArrayInputStream(sanitizedXml.toByteArray(Charsets.UTF_8)))
            var nodes = doc.getElementsByTagName("item")
            val isAtom = nodes.length == 0
            if (isAtom) nodes = doc.getElementsByTagName("entry")

            val results = mutableListOf<NewsItem>()
            for (i in 0 until nodes.length) {
                val entry = nodes.item(i) as? Element ?: continue
                var title = cleanText(childText(entry, "title"), 200)
                val url = if (isAtom) {
                    val links = entry.getElementsByTagName("link")
                    var href = ""
                    if (links.length > 0) {
                        val le = links.item(0) as? Element
                        href = le?.getAttribute("href")?.trim().orEmpty()
                        if (href.isEmpty()) href = le?.textContent?.trim().orEmpty()
                    }
                    href
                } else {
                    childText(entry, "link")
                }
                val pubRaw = if (isAtom) {
                    childText(entry, "published", "updated")
                } else {
                    childText(entry, "pubDate", "dc:date", "date")
                }
                var desc = cleanText(childText(entry, if (isAtom) "summary" else "description"))
                var publisher = if (isAtom) "" else cleanText(childText(entry, "source"), 60)

                if (title.isEmpty() || url.isEmpty()) continue
                if (source.isGoogleNews) {
                    val (cleanT, extPub) = splitGoogleTitle(title)
                    title = cleanT
                    if (publisher.isEmpty() && extPub.isNotEmpty()) publisher = extPub
                    desc = ""
                }

                var pubDt = parseDateTime(pubRaw)
                if (pubDt == null) {
                    if (source.category == "custom") pubDt = now else continue
                }
                if (pubDt.isBefore(cutoff) || pubDt.isAfter(now.plusHours(6))) continue

                val rankBonus = max(20.0, 100.0 - i * 1.1)
                val hotScore = round(rankBonus * source.weight * 100.0) / 100.0
                results.add(
                    NewsItem(
                        id = makeId(source.region, title, url),
                        region = source.region,
                        category = source.category,
                        source = source.name,
                        publisher = publisher.ifEmpty { source.name.substringBefore("·") },
                        title = title,
                        url = url,
                        publishedAt = pubDt.format(ISO_SEC_FMT),
                        publishedDate = pubDt.format(DATE_FMT),
                        hotScore = hotScore,
                        metricLabel = CATEGORY_LABELS[source.category] ?: source.category,
                        summary = desc,
                        fetchedAt = fetchedIso,
                    )
                )
            }
            val ms = (System.nanoTime() - t0) / 1_000_000
            return results to SourceStatus(source.name, source.region, true, nodes.length, results.size, ms, source.campusDirect)
        } catch (e: Throwable) {
            val ms = (System.nanoTime() - t0) / 1_000_000
            return emptyList<NewsItem>() to SourceStatus(source.name, source.region, false, 0, 0, ms, source.campusDirect, "${e.javaClass.simpleName}: ${e.message}")
        }
    }

    data class FetchAllResult(
        val items: List<NewsItem>,
        val statuses: List<SourceStatus>,
        val cutoff: ZonedDateTime,
        val now: ZonedDateTime,
    )

    fun fetchAll(days: Int, mode: String, storage: NewsStorage): FetchAllResult {
        val now = ZonedDateTime.now(LOCAL_ZONE)
        val cutoff = now.minusDays(days.toLong())
        val cfg = storage.loadCustomConfig()
        val proxyUrl = cfg.optString("proxy_url", "").trim()

        val rssSources = NewsConfig.buildRssSources(days, mode).toMutableList()
        val customArr = cfg.optJSONArray("sources") ?: JSONArray()
        for (i in 0 until customArr.length()) {
            val cs = customArr.optJSONObject(i) ?: continue
            if (!cs.optBoolean("enabled", true)) continue
            val u = cs.optString("url").trim()
            if (u.isEmpty()) continue
            val nm = cs.optString("name").ifBlank { u.take(28) }
            rssSources.add(
                RSSSource(
                    name = "[共享] $nm",
                    url = u,
                    region = cs.optString("region", "domestic"),
                    category = cs.optString("category", "custom"),
                    weight = 1.35,
                    campusDirect = true,
                )
            )
        }

        val pool = Executors.newFixedThreadPool(12)
        try {
            val tasks = mutableListOf<Callable<Pair<List<NewsItem>, SourceStatus>>>()
            for (c in NewsConfig.CCTV_SOURCES) tasks.add(Callable { fetchCctv(c, cutoff, now, proxyUrl) })
            for (s in NewsConfig.SINA_SOURCES) tasks.add(Callable { fetchSina(s, cutoff, now, proxyUrl) })
            for (r in rssSources) tasks.add(Callable { fetchRss(r, cutoff, now, proxyUrl) })

            val futures = pool.invokeAll(tasks)
            val allItems = mutableListOf<NewsItem>()
            val statuses = mutableListOf<SourceStatus>()
            for (f in futures) {
                try {
                    val (its, st) = f.get()
                    allItems.addAll(its)
                    statuses.add(st)
                } catch (_: Throwable) {}
            }
            statuses.sortWith(compareBy<SourceStatus>({ !it.campusDirect }, { !it.ok }, { it.region }, { it.name }))
            return FetchAllResult(allItems, statuses, cutoff, now)
        } finally {
            pool.shutdownNow()
        }
    }
}
