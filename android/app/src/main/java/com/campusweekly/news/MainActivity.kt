package com.campusweekly.news

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.MediaStore
import android.view.ViewGroup
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import java.io.File

class MainActivity : AppCompatActivity() {
    private lateinit var storage: NewsStorage
    private lateinit var server: LocalNewsServer
    private lateinit var webView: WebView

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        // Explicit edge-to-edge with dark status-bar icons on light Material 3 surface
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowCompat.getInsetsController(window, window.decorView).apply {
            isAppearanceLightStatusBars = true
            isAppearanceLightNavigationBars = true
        }

        storage = NewsStorage(this)
        server = LocalNewsServer(this, storage)
        val port = server.start()

        val root = FrameLayout(this).apply {
            setBackgroundColor(0xFFF4F7FC.toInt())
        }

        webView = WebView(this).apply {
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.allowFileAccess = false
            settings.builtInZoomControls = false
            settings.displayZoomControls = false
            settings.useWideViewPort = true
            settings.loadWithOverviewMode = true
            overScrollMode = WebView.OVER_SCROLL_NEVER
            setBackgroundColor(0xFFF4F7FC.toInt())
            webChromeClient = WebChromeClient()
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                    val uri = request?.url ?: return false
                    if (uri.host == "127.0.0.1" || uri.host == "localhost") return false
                    try {
                        startActivity(Intent(Intent.ACTION_VIEW, uri))
                    } catch (_: Throwable) {}
                    return true
                }
            }
            addJavascriptInterface(AndroidBridge(), "AndroidBridge")
        }

        root.addView(
            webView,
            FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        )
        setContentView(root)

        // Apply systemBars + displayCutout (punch-hole/notch) + IME insets to the outer FrameLayout
        // so the WebView itself starts strictly below the status bar & camera cutout!
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val safe = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or
                    WindowInsetsCompat.Type.displayCutout() or
                    WindowInsetsCompat.Type.ime()
            )
            v.setPadding(safe.left, safe.top, safe.right, safe.bottom)
            insets
        }
        ViewCompat.requestApplyInsets(root)

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                webView.evaluateJavascript(
                    "(function(){var bd=document.getElementById('settingsBackdrop');if(bd&&bd.classList.contains('open')){closeSettings();return 'closed';}return 'pass';})()"
                ) { res ->
                    if (res != "\"closed\"") {
                        isEnabled = false
                        onBackPressedDispatcher.onBackPressed()
                    }
                }
            }
        })

        webView.loadUrl("http://127.0.0.1:$port/")
    }

    override fun onDestroy() {
        super.onDestroy()
        webView.destroy()
        server.stop()
        storage.close()
    }

    inner class AndroidBridge {
        @JavascriptInterface
        fun copyText(text: String): Boolean {
            return try {
                // Strictly text/plain — zero font/style metadata so Premiere Pro templates stay untouched!
                val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                cm.setPrimaryClip(ClipData.newPlainText("campus_weekly_news", text))
                true
            } catch (_: Throwable) {
                false
            }
        }

        @JavascriptInterface
        fun shareText(text: String) {
            runOnUiThread {
                try {
                    val intent = Intent(Intent.ACTION_SEND).apply {
                        type = "text/plain"
                        putExtra(Intent.EXTRA_SUBJECT, "过去一周新闻标题")
                        putExtra(Intent.EXTRA_TEXT, text)
                    }
                    startActivity(Intent.createChooser(intent, "分享新闻标题"))
                } catch (_: Throwable) {}
            }
        }

        @JavascriptInterface
        fun saveTextFile(filename: String, content: String, mimeType: String): String {
            return try {
                val safeName = filename.replace(Regex("[\\\\/:*?\"<>|]"), "_")
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    val values = ContentValues().apply {
                        put(MediaStore.Downloads.DISPLAY_NAME, safeName)
                        put(MediaStore.Downloads.MIME_TYPE, mimeType.ifBlank { "text/plain" })
                        put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/CampusWeeklyNews")
                        put(MediaStore.Downloads.IS_PENDING, 1)
                    }
                    val uri = contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                        ?: return "ERROR:无法创建下载文件"
                    contentResolver.openOutputStream(uri)?.use { it.write(content.toByteArray(Charsets.UTF_8)) }
                    values.clear()
                    values.put(MediaStore.Downloads.IS_PENDING, 0)
                    contentResolver.update(uri, values, null, null)
                    "Download/CampusWeeklyNews/$safeName"
                } else {
                    @Suppress("DEPRECATION")
                    val dir = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "CampusWeeklyNews")
                    dir.mkdirs()
                    val file = File(dir, safeName)
                    file.writeText(content, Charsets.UTF_8)
                    file.absolutePath
                }
            } catch (e: Throwable) {
                "ERROR:${e.message ?: "保存失败"}"
            }
        }
    }
}
