/* Android WebView native bridge & Material 3 mobile interactions (Campus Weekly News) */
(function () {
  if (!window.AndroidBridge) return;

  // 1. Strictly plain-text clipboard copy (zero font/HTML metadata -> safe for Premiere Pro!)
  window.copyOutput = async function () {
    const el = document.getElementById("outputText");
    const text = (el && el.value || "").trim();
    if (!text) {
      if (typeof showToast === "function") showToast("输出区暂无内容");
      return;
    }
    const ok = window.AndroidBridge.copyText(text);
    if (typeof showToast === "function") {
      showToast(ok ? "已复制纯文本到剪贴板" : "复制失败");
    }
  };

  function formatLocalDate() {
    const d = new Date();
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, "0");
    const day = String(d.getDate()).padStart(2, "0");
    return `${y}-${m}-${day}`;
  }

  // 2. Native Android Downloads/CampusWeeklyNews TXT export
  window.downloadTxt = function () {
    const el = document.getElementById("outputText");
    const text = (el && el.value || "").trim();
    if (!text) {
      if (typeof showToast === "function") showToast("输出区暂无内容");
      return;
    }
    const dateStr = formatLocalDate();
    const res = window.AndroidBridge.saveTextFile(`news_titles_${dateStr}.txt`, text, "text/plain");
    if (typeof showToast === "function") {
      showToast(res.startsWith("ERROR:") ? res.slice(6) : `已保存至 ${res}`);
    }
  };

  // 3. Native Android bundle export (Markdown / JSON)
  window.exportBundle = async function (format) {
    if (typeof currentItems === "undefined" || !currentItems || !currentItems.length) {
      if (typeof showToast === "function") showToast("请先获取新闻");
      return;
    }
    const doClean = document.getElementById("cleanTitleCheck")?.checked;
    const itemsToExport = currentItems.map(it => ({
      ...it,
      title: doClean && typeof cleanTitleClient === "function" ? cleanTitleClient(it.title) : it.title,
    }));
    const prefixInput = document.getElementById("prefixLineInput");
    const prefixLine = prefixInput ? prefixInput.value.trim() : "gztv.com/news";
    try {
      const res = await fetch("/api/export", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          items: itemsToExport,
          format,
          days: Number(document.getElementById("daysSelect")?.value) || 7,
          prefix_line: prefixLine,
        }),
      });
      const data = await res.json();
      if (!data.ok) {
        if (typeof showToast === "function") showToast(data.message || "导出失败");
        return;
      }
      const mime = format === "json_bundle" ? "application/json" : (format === "markdown" ? "text/markdown" : "text/plain");
      const saved = window.AndroidBridge.saveTextFile(data.filename, data.content, mime);
      if (typeof showToast === "function") {
        showToast(saved.startsWith("ERROR:") ? saved.slice(6) : `已保存至 ${saved}`);
      }
    } catch (err) {
      if (typeof showToast === "function") showToast(`导出失败：${err && err.message ? err.message : err}`);
    }
  };

  // 4. Flicker-free Settings modal open/close + strict background scroll lock
  function lockPageScroll(lock) {
    document.documentElement.classList.toggle("modal-locked", lock);
    document.body.classList.toggle("modal-locked", lock);
  }

  const origOpen = window.openSettings;
  const origClose = window.closeSettings;
  window.openSettings = function (tab) {
    lockPageScroll(true);
    const backdrop = document.getElementById("settingsBackdrop");
    if (backdrop) {
      backdrop.inert = false;
      // Set tab state BEFORE revealing backdrop to eliminate multi-frame flash
      if (typeof switchTab === "function") switchTab(tab || "general", true);
      requestAnimationFrame(() => backdrop.classList.add("open"));
    } else if (typeof origOpen === "function") {
      origOpen(tab);
    }
  };
  window.closeSettings = function () {
    lockPageScroll(false);
    if (typeof origClose === "function") origClose();
  };

  // 5. Enhance mobile UI once DOM is ready
  window.addEventListener("DOMContentLoaded", function () {
    // Prevent dragging on dark modal scrim from scrolling the background page
    const backdrop = document.getElementById("settingsBackdrop");
    if (backdrop) {
      backdrop.addEventListener("touchmove", function (e) {
        if (!e.target.closest(".tab-pane")) {
          e.preventDefault();
        }
      }, { passive: false });
    }

    // Add native "分享" button inside .output-tools (exact class used in web/index.html!)
    const tools = document.querySelector(".output-tools");
    if (tools && !document.getElementById("androidShareBtn")) {
      const btn = document.createElement("button");
      btn.id = "androidShareBtn";
      btn.className = "btn btn-subtle btn-sm";
      btn.textContent = "分享";
      btn.onclick = function () {
        const text = (document.getElementById("outputText")?.value || "").trim();
        if (!text) {
          if (typeof showToast === "function") showToast("输出区暂无内容");
          return;
        }
        window.AndroidBridge.shareText(text);
      };
      tools.insertBefore(btn, tools.lastElementChild);
    }

    // Wrap advanced filter fields (days, keyword, exclude) into a clean Material 3 collapsible drawer on phone
    if (window.innerWidth <= 900) {
      const daysField = document.getElementById("daysSelect")?.closest(".field");
      const kwField = document.getElementById("keywordInput")?.closest(".field");
      const exField = document.getElementById("excludeInput")?.closest(".field");
      if (daysField && kwField && exField && !document.getElementById("m3FilterToggle")) {
        const toggleBtn = document.createElement("button");
        toggleBtn.id = "m3FilterToggle";
        toggleBtn.type = "button";
        toggleBtn.className = "m3-filter-toggle";
        toggleBtn.innerHTML = `<span>时间范围与关键词筛选</span><span id="m3FilterArrow">展开 ▾</span>`;

        const drawer = document.createElement("div");
        drawer.className = "m3-filter-drawer";
        const inner = document.createElement("div");
        inner.className = "m3-filter-inner";
        drawer.appendChild(inner);

        daysField.parentNode.insertBefore(toggleBtn, daysField);
        daysField.parentNode.insertBefore(drawer, daysField);
        inner.appendChild(daysField);
        inner.appendChild(kwField);
        inner.appendChild(exField);

        toggleBtn.onclick = function () {
          const isOpen = drawer.classList.toggle("open");
          document.getElementById("m3FilterArrow").textContent = isOpen ? "收起 ▴" : "展开 ▾";
        };
      }
    }
  });
})();
