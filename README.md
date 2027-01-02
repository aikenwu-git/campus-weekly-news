<div align="center">

<img src="docs/app-icon.png" alt="Campus Weekly News Icon" width="88" height="88" />

# Campus Weekly News

### ✨ 过去一周国内外权威新闻采集、筛选与纯标题输出工作台 ✨

专为 **校园新闻、资讯播报、社团周报与快速出稿** 打造的跨平台工具  
**校园网免代理直连** · **支持代理扩展多元外媒** · **自动标题修缮与真新闻过滤** · **纯文本一键复制 / 导出**

<p>
  <a href="https://github.com/aikenwu-git/campus-weekly-news/releases/latest">
    <img src="https://img.shields.io/github/v/release/aikenwu-git/campus-weekly-news?style=flat-square&logo=github&color=2563eb&label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Desktop-Rust%20Native-f97316?style=flat-square&logo=rust&logoColor=white" alt="Rust Native Desktop" />
  <img src="https://img.shields.io/badge/Android-Kotlin%20APK-10b981?style=flat-square&logo=android&logoColor=white" alt="Android APK" />
  <img src="https://img.shields.io/badge/平台-Windows%20%7C%20Android%20%7C%20Linux%20%7C%20macOS-6366f1?style=flat-square" alt="Platforms" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-f59e0b?style=flat-square" alt="MIT License" />
  </a>
</p>

<p>
  <a href="#-一键下载使用">⬇️ 一键下载</a> •
  <a href="#-界面预览">🖼️ 界面预览</a> •
  <a href="#-核心功能">✨ 核心功能</a> •
  <a href="#-源码编译与运行">💻 源码运行</a> •
  <a href="#-项目结构">🗂️ 项目结构</a>
</p>

</div>

---

## 🖼️ 界面预览

> 采用极简两栏布局与超椭圆圆角风格：左侧控制条数、时间范围与关键词，右侧输出干净的纯标题文本，支持在线直接手动增删改（实时刷新计数）、一键复制纯文本或导出 TXT。

<p align="center">
  <img src="docs/preview-main-1080p.png" alt="主工作台界面 1080p 预览" width="96%" />
</p>

<details>
<summary>⚙️ <strong>点击展开：设置面板 1080p 预览（网络模式 / 板块筛选 / 共享链接导入 / 数据源状态）</strong></summary>
<br />
<p align="center">
  <img src="docs/preview-settings-1080p.png" alt="设置面板界面 1080p 预览" width="92%" />
</p>
</details>

---

## ⬇️ 一键下载使用

前往右侧 **[📦 Releases（发布页）](https://github.com/aikenwu-git/campus-weekly-news/releases/latest)** 下载对应版本：

| 平台 / 版本 | 文件名 | 特点 |
| :--- | :--- | :--- |
| 🪟 **Windows 原生单文件版 (Rust)** | `CampusWeeklyNews-*-win64.exe` | **推荐**：免装 Python，单文件独立桌面窗口（依赖 Windows 自带 WebView2），无黑框、双击即用 |
| 🪟 **Windows 压缩包版 (Rust)** | `CampusWeeklyNews-*-win64.zip` | 含 Rust 原生 EXE 与说明文档，方便归档与传输 |
| 🤖 **Android 手机版 (APK)** | `CampusWeeklyNews-*-android.apk` | **安卓 8.0+ 原生客户端**：内置本地服务与 SQLite 缓存，支持 Material 3 手机端排版、配置持久化、纯文本一键复制 / 系统原生分享 / 导出至 `Download/CampusWeeklyNews` |
| 🐧 **Linux 原生版 (Rust x86_64)** | `CampusWeeklyNews-*-linux-x86_64.tar.gz` / `.zip` | 原生 Rust + WebKitGTK 独立桌面二进制，解压运行 `./CampusWeeklyNews` |
| 📦 **全平台源码绿色版 (macOS 可用)** | `CampusWeeklyNews-*-portable-source.zip` | 零第三方 `pip` 依赖、内嵌离线思源黑体，支持 macOS（双击 `macOS启动新闻工作台.command`）/ Windows / Linux |

> 💡 **纯净运行**：桌面版直接以原生独立应用窗口运行，关闭窗口即退出；所有缓存、SQLite 数据库与偏好设置统一保存在系统 **`文档/CampusWeeklyNews`** 目录中，不会在程序旁边生成杂乱文件。

---

## ✨ 核心功能

| 功能 | 说明 |
| :--- | :--- |
| 🏫 **校园网免代理直连（13 个内置源）** | 默认接入 **央视网官方频道**（国内 / 国际 / 社会 / 科技 / 财经）、**中新网多频道**（国内 / 国际 / 财经 / 社会 / 科教）、**新浪科技 / 环球财经** 与 **IT之家**，无需代理即可并发采集过去数天国内外权威中文要闻 |
| 🌐 **可选代理扩展外媒 + 国际源内容安全筛选** | 如本机配有 **HTTP / SOCKS5 代理工具**，可在「设置」中填入代理地址并切换为 **「全源模式」**，额外并发采集 **BBC World、The Guardian、NYTimes World、NPR、Al Jazeera、Google News** 等外媒；同时默认开启「国际源校园播报内容安全筛选」（仅对海外源生效，国内权威源及国内自定义共享源不受影响，可在设置中自由开关） |
| 🚫 **真新闻质量过滤** | 自动剔除娱乐八卦、综艺热搜水贴、促销软文与过短碎片标题，专注于有实质信息价值的新闻 |
| 🧹 **自动标题修缮** | 智能去除新闻源自带的栏目名与首尾括号标签（如 `（国际观察）`、`校馆弦歌｜`、`丨经参年终特稿`、`（社论）`），同时保留句中有效括号（如 `刚果（金）`、`中欧班列（西安）`） |
| ⚖️ **灵活筛选 + 离线缓存二次筛选** | 支持自定义获取条数（快捷 `20 / 30 / 45 / 60`，默认 `45`）、时间范围（`3 / 7 / 14` 天等）、板块勾选（国内 / 国际 / 科技财经 / 社会科教 / 共享导入）、包含/排除关键词与均衡/最新/热度排序；支持直接基于本地缓存离线重筛，且所有偏好自动持久化落盘 |
| ⚡ **3-gram 倒排索引去重** | 跨源合并近似标题与相同报道，避免同一事件重复出现 |
| 🔗 **共享链接 & 新闻包导入** | 设置中支持导入 RSS / Atom / OPML 订阅源或他人导出的 `.json` 共享新闻包，方便社团协作与跨设备传递 |
| 📋 **播报友好的纯文本输出与多格式导出** | 右侧直接输出无富文本样式的纯文本标题（复制到 Premiere / 剪映等软件不打乱字幕字体模板），支持自定义输出首行固定文案（如 `gztv.com/news`，可改可留空）、直接手动微调文本并实时计数，以及一键复制、导出 TXT / Markdown 周报 / JSON 共享包 |

---

## 💻 源码编译与运行

### 🦀 编译 Rust 原生桌面版

```bash
git clone https://github.com/aikenwu-git/campus-weekly-news.git
cd campus-weekly-news/desktop-rust
cargo build --release
```

### 🐍 Python 零依赖通用运行（支持 macOS / Linux / Windows，仅需 Python 3.9+）

```bash
cd campus-weekly-news
# 启动可视化网页工作台（macOS 可双击「macOS启动新闻工作台.command」，Windows 可双击「启动校园新闻工作台.vbs」）
python web_app.py

# 纯命令行模式（默认校园网免代理，精选过去 7 天 45 条真新闻）
python main.py
python main.py --mode global --limit 45 --keyword "AI 航天 教育"
```

---

## 🗂️ 项目结构

```text
campus-weekly-news/
├── .github/workflows/
│   └── release.yml             # 🏷️ 推送 v* 标签自动构建 Windows/Linux Rust 原生版 + Android APK + 源码绿色版
├── desktop-rust/               # 🦀 Rust 原生独立桌面引擎（tokio + axum + tao + wry）
├── android/                    # 🤖 Android 8.0+ 原生 Kotlin 客户端（Material 3 + 内置本地服务）
├── assets/                     # 🎨 多尺寸应用图标（app.ico / app.svg）
├── docs/                       # 🖼️ 项目图标与 1080p 界面预览图
├── web/                        # 🎨 极简两栏超椭圆前端 + 离线思源黑体 Regular
├── web_app.py                  # 🌐 Python 跨平台零依赖本地服务（macOS/Linux/Win 通用）
├── main.py                     # ⌨️ 命令行入口
├── config.py / fetchers.py / processor.py / custom_sources.py / storage.py / reporter.py / models.py
├── macOS启动新闻工作台.command  # 🚀 macOS 双击启动器
├── 启动校园新闻工作台.vbs / .bat # 🚀 Windows 无黑框 / 批处理启动器
└── LICENSE / README.md
```

---

## 📄 开源协议

本项目基于 [MIT License](LICENSE) 开源，欢迎自由使用与二次定制。
