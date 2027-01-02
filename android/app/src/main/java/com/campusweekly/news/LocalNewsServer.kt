package com.campusweekly.news

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.OutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

class LocalNewsServer(
    private val context: Context,
    private val storage: NewsStorage,
) {
    private val running = AtomicBoolean(false)
    private var serverSocket: ServerSocket? = null
    private val executor = Executors.newCachedThreadPool()
    private val statusLock = Any()
    private val lastStatuses = mutableListOf<JSONObject>()
    private val fontCache = HashMap<String, ByteArray>()

    var port: Int = 0
        private set

    fun start(): Int {
        val ss = ServerSocket(0, 64, InetAddress.getByName("127.0.0.1"))
        serverSocket = ss
        port = ss.localPort
        running.set(true)
        executor.execute {
            while (running.get()) {
                try {
                    val client = ss.accept()
                    executor.execute { handleClient(client) }
                } catch (_: Throwable) {
                    if (!running.get()) break
                }
            }
        }
        return port
    }

    fun stop() {
        running.set(false)
        try { serverSocket?.close() } catch (_: Throwable) {}
        executor.shutdownNow()
    }

    private fun handleClient(socket: Socket) {
        socket.use { sock ->
            sock.soTimeout = 30_000
            val input = BufferedInputStream(sock.getInputStream())
            val out = sock.getOutputStream()

            val requestLine = readLine(input) ?: return
            val parts = requestLine.split(" ")
            if (parts.size < 2) return
            val method = parts[0].uppercase()
            val rawPath = parts[1].substringBefore("?")

            val headers = HashMap<String, String>()
            while (true) {
                val line = readLine(input) ?: break
                if (line.isEmpty()) break
                val colon = line.indexOf(':')
                if (colon > 0) {
                    headers[line.substring(0, colon).trim().lowercase()] = line.substring(colon + 1).trim()
                }
            }

            val contentLen = headers["content-length"]?.toIntOrNull() ?: 0
            val bodyBytes = if (contentLen > 0) readExact(input, contentLen) else ByteArray(0)

            try {
                when {
                    method == "GET" && (rawPath == "/" || rawPath == "/index.html") -> serveIndex(out)
                    method == "GET" && rawPath == "/android-mobile.css" -> serveAsset(out, "android-mobile.css", "text/css; charset=utf-8", false)
                    method == "GET" && rawPath == "/android-bridge.js" -> serveAsset(out, "android-bridge.js", "application/javascript; charset=utf-8", false)
                    method == "GET" && (rawPath == "/favicon.png" || rawPath == "/favicon.ico") -> serveAsset(out, "web/favicon.png", "image/png", true)
                    method == "GET" && rawPath.startsWith("/fonts/") -> serveFont(out, rawPath.removePrefix("/fonts/"))
                    method == "GET" && rawPath == "/api/config" -> handleGetConfig(out)
                    method == "POST" && (rawPath == "/api/heartbeat" || rawPath == "/api/bye") -> sendJson(out, JSONObject().put("ok", true))
                    method == "POST" && rawPath == "/api/fetch" -> handleFetch(out, parseJson(bodyBytes))
                    method == "POST" && rawPath == "/api/import" -> handleImport(out, parseJson(bodyBytes))
                    method == "POST" && rawPath == "/api/sources/toggle" -> handleToggleSource(out, parseJson(bodyBytes))
                    method == "POST" && rawPath == "/api/sources/delete" -> handleDeleteSource(out, parseJson(bodyBytes))
                    method == "POST" && rawPath == "/api/proxy" -> handleProxy(out, parseJson(bodyBytes))
                    method == "POST" && rawPath == "/api/settings" -> handleSaveSettings(out, parseJson(bodyBytes))
                    method == "POST" && rawPath == "/api/export" -> handleExport(out, parseJson(bodyBytes))
                    else -> sendBytes(out, 404, "text/plain; charset=utf-8", "Not Found".toByteArray(), false)
                }
            } catch (e: Throwable) {
                sendJson(out, JSONObject().put("ok", false).put("message", e.message ?: e.javaClass.simpleName), 500)
            }
        }
    }

    private fun serveIndex(out: OutputStream) {
        var html = context.assets.open("web/index.html").use { it.readBytes() }.toString(Charsets.UTF_8)
        html = html.replace(
            "</head>",
            """  <link rel="stylesheet" href="/android-mobile.css" />
</head>"""
        )
        html = html.replace(
            "</body>",
            """  <script src="/android-bridge.js"></script>
</body>"""
        )
        sendBytes(out, 200, "text/html; charset=utf-8", html.toByteArray(Charsets.UTF_8), false)
    }

    private fun serveAsset(out: OutputStream, assetPath: String, contentType: String, cache: Boolean) {
        val bytes = try {
            context.assets.open(assetPath).use { it.readBytes() }
        } catch (_: Throwable) {
            sendBytes(out, 404, "text/plain", "Not Found".toByteArray(), false)
            return
        }
        sendBytes(out, 200, contentType, bytes, cache)
    }

    private fun serveFont(out: OutputStream, rawName: String) {
        val name = rawName.substringAfterLast('/').substringAfterLast('\\')
        if (name.isEmpty() || ".." in name) {
            sendBytes(out, 400, "text/plain", "Bad Request".toByteArray(), false)
            return
        }
        val bytes = synchronized(fontCache) {
            fontCache.getOrPut(name) {
                context.assets.open("web/fonts/$name").use { it.readBytes() }
            }
        }
        val ctype = when {
            name.endsWith(".woff2", true) -> "font/woff2"
            name.endsWith(".woff", true) -> "font/woff"
            name.endsWith(".otf", true) -> "font/otf"
            name.endsWith(".ttf", true) -> "font/ttf"
            else -> "application/octet-stream"
        }
        sendBytes(out, 200, ctype, bytes, true)
    }

    private fun handleGetConfig(out: OutputStream) {
        val cfg = storage.loadCustomConfig()
        val campusRss = NewsConfig.buildRssSources(7, "campus")
        val globalRss = NewsConfig.buildRssSources(7, "global").filter { !it.campusDirect }
        val cutoff14 = ZonedDateTime.now(NewsFetcher.LOCAL_ZONE).minusDays(14).format(DateTimeFormatter.ofPattern("yyyy-MM-dd"))
        val cachedCnt = storage.loadItemsSince(cutoff14).size
        val statuses = synchronized(statusLock) { JSONArray(lastStatuses) }

        val builtinCampus = JSONArray().apply {
            NewsConfig.CCTV_SOURCES.forEach { put(it.name) }
            NewsConfig.SINA_SOURCES.forEach { put(it.name) }
            campusRss.forEach { put(it.name) }
        }
        val builtinGlobal = JSONArray().apply { globalRss.forEach { put(it.name) } }

        val resp = JSONObject().apply {
            put("ok", true)
            put("proxy_url", cfg.optString("proxy_url", ""))
            put("custom_sources", cfg.optJSONArray("sources") ?: JSONArray())
            put("builtin_campus_sources", builtinCampus)
            put("builtin_global_sources", builtinGlobal)
            put("cached_count", cachedCnt)
            put("last_statuses", statuses)
            put("ui_settings", storage.loadUiSettings())
        }
        sendJson(out, resp)
    }

    private fun handleFetch(out: OutputStream, body: JSONObject) {
        val days = body.optInt("days", NewsConfig.DEFAULT_DAYS).coerceIn(1, 30)
        val limit = if (body.has("limit")) body.optInt("limit", NewsConfig.DEFAULT_LIMIT).coerceIn(0, 300) else NewsConfig.DEFAULT_LIMIT
        val mode = body.optString("mode", "campus").let { if (it == "global") "global" else "campus" }
        val catArr = body.optJSONArray("categories")
        val categories: List<String>? = if (catArr != null && catArr.length() > 0) {
            List(catArr.length()) { catArr.optString(it) }
        } else null
        val keyword = body.optString("keyword").trim().ifEmpty { null }
        val excludeKeyword = body.optString("exclude_keyword").trim().ifEmpty { null }
        val strictNews = body.optBoolean("strict_news", true)
        val cleanTitles = body.optBoolean("clean_titles", true)
        val safeIntlFilter = body.optBoolean("safe_intl_filter", true)
        val sortMode = body.optString("sort_mode", "balanced")
        val fromCache = body.optBoolean("from_cache", false)

        val dateFmt = DateTimeFormatter.ofPattern("yyyy-MM-dd")
        val tsFmt = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss")

        val now: ZonedDateTime
        val cutoff: ZonedDateTime
        val rawItems: List<NewsItem>
        val statusesJson: JSONArray

        if (fromCache) {
            now = ZonedDateTime.now(NewsFetcher.LOCAL_ZONE)
            cutoff = now.minusDays(days.toLong())
            val cached = storage.loadItemsSince(cutoff.format(dateFmt))
            rawItems = if (mode == "campus") {
                cached.filter { !NewsProcessor.isOverseasSource(it) }
            } else {
                cached
            }
            statusesJson = synchronized(statusLock) { JSONArray(lastStatuses) }
        } else {
            val res = NewsFetcher.fetchAll(days, mode, storage)
            now = res.now
            cutoff = res.cutoff
            val stObjs = res.statuses.map { it.toJson() }
            synchronized(statusLock) {
                lastStatuses.clear()
                lastStatuses.addAll(stObjs)
            }
            statusesJson = JSONArray(stObjs)
            val fullClean = NewsProcessor.deduplicateAndRank(res.items, strictNews = false, safeIntlFilter = false, sortMode = "latest", limit = null)
            storage.saveItems(fullClean)
            val cachedCustom = storage.loadItemsSince(cutoff.format(dateFmt)).filter { it.category == "custom" }
            rawItems = res.items + cachedCustom
        }

        val allMatched = NewsProcessor.deduplicateAndRank(
            rawItems,
            keyword = keyword,
            excludeKeyword = excludeKeyword,
            categories = categories,
            strictNews = strictNews,
            cleanTitles = cleanTitles,
            safeIntlFilter = safeIntlFilter,
            sortMode = sortMode,
            limit = null,
        )
        val selected = NewsProcessor.selectItems(allMatched, sortMode, if (limit > 0) limit else null)

        val itemsArr = JSONArray().apply { selected.forEach { put(it.toJson()) } }
        val stats = JSONObject().apply {
            put("domestic", selected.count { it.region == "domestic" })
            put("international", selected.count { it.region == "international" })
            put("dates_covered", selected.map { it.publishedDate }.toSet().size)
        }
        val resp = JSONObject().apply {
            put("ok", true)
            put("generated_at", now.format(tsFmt))
            put("window_start", cutoff.format(dateFmt))
            put("window_end", now.format(dateFmt))
            put("total_pool", rawItems.size)
            put("matched_count", allMatched.size)
            put("returned_count", selected.size)
            put("stats", stats)
            put("statuses", statusesJson)
            put("items", itemsArr)
        }
        sendJson(out, resp)
    }

    private fun handleImport(out: OutputStream, body: JSONObject) {
        val res = storage.importSharedContent(
            rawInput = body.optString("content"),
            defaultName = body.optString("name").trim(),
            region = body.optString("region", "domestic"),
            category = body.optString("category", "custom"),
        )
        sendJson(out, res, if (res.optBoolean("ok")) 200 else 400)
    }

    private fun handleToggleSource(out: OutputStream, body: JSONObject) {
        val url = body.optString("url").trim()
        val enabled = body.optBoolean("enabled", true)
        val cfg = storage.loadCustomConfig()
        val arr = cfg.optJSONArray("sources") ?: JSONArray()
        for (i in 0 until arr.length()) {
            val s = arr.optJSONObject(i) ?: continue
            if (s.optString("url") == url) s.put("enabled", enabled)
        }
        storage.saveCustomConfig(cfg)
        sendJson(out, JSONObject().put("ok", true).put("custom_sources", arr))
    }

    private fun handleDeleteSource(out: OutputStream, body: JSONObject) {
        val url = body.optString("url").trim()
        val cfg = storage.loadCustomConfig()
        val oldArr = cfg.optJSONArray("sources") ?: JSONArray()
        val newArr = JSONArray()
        for (i in 0 until oldArr.length()) {
            val s = oldArr.optJSONObject(i) ?: continue
            if (s.optString("url") != url) newArr.put(s)
        }
        cfg.put("sources", newArr)
        storage.saveCustomConfig(cfg)
        sendJson(out, JSONObject().put("ok", true).put("custom_sources", newArr))
    }

    private fun isValidProxyUrl(raw: String): Boolean {
        if (raw.isEmpty()) return true
        val lower = raw.lowercase()
        val okScheme = lower.startsWith("http://") || lower.startsWith("https://") ||
            lower.startsWith("socks5://") || lower.startsWith("socks5h://") || lower.startsWith("socks://")
        if (!okScheme) return false
        return try {
            val uri = java.net.URI(raw)
            !uri.host.isNullOrBlank()
        } catch (_: Throwable) {
            false
        }
    }

    private fun handleProxy(out: OutputStream, body: JSONObject) {
        val proxyUrl = body.optString("proxy_url").trim()
        if (!isValidProxyUrl(proxyUrl)) {
            sendJson(out, JSONObject().put("ok", false).put("message", "代理地址格式无效，请使用 http:// 或 socks5:// 开头（例如 http://127.0.0.1:7890）"), 400)
            return
        }
        val cfg = storage.loadCustomConfig()
        cfg.put("proxy_url", proxyUrl)
        storage.saveCustomConfig(cfg)
        sendJson(out, JSONObject().put("ok", true).put("proxy_url", proxyUrl))
    }

    private fun handleSaveSettings(out: OutputStream, body: JSONObject) {
        val saved = storage.saveUiSettings(body)
        sendJson(out, JSONObject().put("ok", true).put("ui_settings", saved))
    }

    private fun handleExport(out: OutputStream, body: JSONObject) {
        val rawArr = body.optJSONArray("items") ?: JSONArray()
        val items = mutableListOf<NewsItem>()
        for (i in 0 until rawArr.length()) {
            rawArr.optJSONObject(i)?.let { items.add(NewsItem.fromJson(it)) }
        }
        val fmt = body.optString("format", "ticker_line")
        val sep = body.optString("separator", "   ◆   ")
        val includeTag = body.optBoolean("include_tag", true)
        val days = body.optInt("days", NewsConfig.DEFAULT_DAYS)
        val now = ZonedDateTime.now(NewsFetcher.LOCAL_ZONE)
        val cutoff = now.minusDays(days.toLong())
        val dateTag = now.format(DateTimeFormatter.ofPattern("yyyy-MM-dd"))

        val (filename, content) = when (fmt) {
            "ticker_line" -> "campus_ticker_scroll_$dateTag.txt" to NewsProcessor.buildTickerText(items, sep, includeTag)
            "ticker_lines" -> {
                val lines = items.mapIndexed { idx, it ->
                    val prefix = if (includeTag) "【${it.metricLabel.take(2)}】" else ""
                    "%02d. %s%s（%s %s）".format(idx + 1, prefix, it.title, it.publisher, it.publishedDate.drop(5))
                }.joinToString("\n")
                "campus_ticker_list_$dateTag.txt" to lines
            }
            "markdown" -> {
                val prefixLine = if (body.has("prefix_line")) body.optString("prefix_line") else "gztv.com/news"
                val md = NewsProcessor.buildMarkdown(
                    items, days,
                    cutoff.format(DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm")),
                    now.format(DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm")),
                    prefixLine,
                )
                "campus_weekly_news_$dateTag.md" to md
            }
            else -> {
                val payload = JSONObject().apply {
                    put("generated_at", now.format(DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ssXXX")))
                    put("window_days", days)
                    put("source_type", "campus_news_shared_bundle")
                    put("items", JSONArray().apply { items.forEach { put(it.toJson()) } })
                }
                "campus_news_shared_bundle_$dateTag.json" to payload.toString(2)
            }
        }
        sendJson(out, JSONObject().put("ok", true).put("filename", filename).put("content", content))
    }

    private fun parseJson(bytes: ByteArray): JSONObject {
        if (bytes.isEmpty()) return JSONObject()
        return JSONObject(bytes.toString(Charsets.UTF_8))
    }

    private fun sendJson(out: OutputStream, obj: JSONObject, status: Int = 200) {
        sendBytes(out, status, "application/json; charset=utf-8", obj.toString().toByteArray(Charsets.UTF_8), false)
    }

    private fun sendBytes(out: OutputStream, status: Int, contentType: String, data: ByteArray, cache: Boolean) {
        val statusText = when (status) {
            200 -> "OK"
            400 -> "Bad Request"
            404 -> "Not Found"
            else -> "Internal Server Error"
        }
        val cacheHdr = if (cache) "public, max-age=86400" else "no-store, no-cache, must-revalidate"
        val header = "HTTP/1.1 $status $statusText\r\n" +
            "Content-Type: $contentType\r\n" +
            "Content-Length: ${data.size}\r\n" +
            "Cache-Control: $cacheHdr\r\n" +
            "Connection: close\r\n\r\n"
        out.write(header.toByteArray(Charsets.US_ASCII))
        out.write(data)
        out.flush()
    }

    private fun readLine(input: BufferedInputStream): String? {
        val baos = ByteArrayOutputStream()
        var prev = -1
        while (true) {
            val b = input.read()
            if (b == -1) return if (baos.size() == 0) null else baos.toString("UTF-8")
            if (b == '\n'.code) {
                val bytes = baos.toByteArray()
                val len = if (prev == '\r'.code && bytes.isNotEmpty()) bytes.size - 1 else bytes.size
                return String(bytes, 0, len, Charsets.UTF_8)
            }
            baos.write(b)
            prev = b
        }
    }

    private fun readExact(input: BufferedInputStream, len: Int): ByteArray {
        val buf = ByteArray(len)
        var off = 0
        while (off < len) {
            val n = input.read(buf, off, len - off)
            if (n <= 0) break
            off += n
        }
        return buf
    }
}
