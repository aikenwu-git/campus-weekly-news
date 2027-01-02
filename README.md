<div align="center">

<img src="docs/app-icon.png" alt="Campus Weekly News Icon" width="88" height="88" />

# Campus Weekly News

### ✨ 过去一周国内外权威新闻采集与筛选工作台 ✨

专为 **校园新闻、资讯播报、社团周报与快速出稿** 打造的原生跨平台工具  
**Rust 原生独立桌面引擎** · **校园网免代理直连** · **支持代理扩展多元外媒** · **自动标题修缮** · **极简超椭圆界面**

<p>
  <a href="https://github.com/aikenwu-git/campus-weekly-news/releases/latest">
    <img src="https://img.shields.io/github/v/release/aikenwu-git/campus-weekly-news?style=flat-square&logo=github&color=2563eb&label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Rust-Native%20Desktop-f97316?style=flat-square&logo=rust&logoColor=white" alt="Rust Native Desktop" />
  <img src="https://img.shields.io/badge/Android-Kotlin%20APK-10b981?style=flat-square&logo=android&logoColor=white" alt="Android APK" />
  <img src="https://img.shields.io/badge/平台-Windows%20%7C%20Android%20%7C%20Linux%20%7C%20macOS-6366f1?style=flat-square" alt="Platforms" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-f59e0b?style=flat-square" alt="MIT License" />
  </a>
</p>

<p>
  <a href="#-一键下载使用">⬇️ 一键下载</a> •
  <a href="#-界面预览">🖼️ 界面预览</a> •
  <a href="#-核心亮点">✨ 核心亮点</a> •
  <a href="#-源码与命令行运行">💻 源码运行</a> •
  <a href="#-项目结构">🗂️ 项目结构</a>
</p>

</div>

---

## 🖼️ 界面预览

> 采用极简两栏布局与超椭圆（Squircle）连续曲率圆角设计，独立原生桌面窗口，左侧调控参数、右侧纯净输出标题，支持一键复制与导出 TXT。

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

前往右侧 **[📦 Releases（发布页）](https://github.com/aikenwu-git/campus-weekly-news/releases/latest)** 下载对应版本，双击即可使用：

| 平台 / 版本 | 文件名 | 特点 |
| :--- | :--- | :--- |
| 🪟 **Windows 原生单文件版 (Rust)** | `CampusWeeklyNews-*-win64.exe` | **强烈推荐**：约 12 MB 原生 Rust 独立桌面应用，零外部 DLL、零黑框、启动秒开 |
| 🪟 **Windows 压缩包版 (Rust)** | `CampusWeeklyNews-*-win64.zip` | 含 Rust 原生 EXE 与说明文档，方便归档与传输 |
| 🤖 **Android 手机版 (APK)** | `CampusWeeklyNews-*-android.apk` | **安卓 8.0+ 原生客户端**：Material 3 手机端适配、自适应图标、配置落盘持久化、纯文本一键复制 / 系统分享与导出 TXT |
| 🐧 **Linux 原生版 (Rust x86_64)** | `CampusWeeklyNews-*-linux-x86_64.tar.gz` / `.zip` | 原生 Rust + WebKitGTK 独立桌面二进制，解压运行 `./CampusWeeklyNews` |
| 📦 **全平台源码绿色版 (macOS 可用)** | `CampusWeeklyNews-*-portable-source.zip` | 零 `pip` 依赖、内嵌离线思源黑体，支持 macOS（双击 `.command` 启动器）/ Windows / Linux |

> 💡 **纯净运行**：桌面版直接以原生独立应用窗口运行，关闭窗口即刻彻底退出；所有缓存、数据库与偏好设置统一保存在系统 **`文档\CampusWeeklyNews`** 目录中，绝不在程序旁边生成杂乱文件。

---

## ✨ 核心亮点

| 功能 | 说明 |
| :--- | :--- |
| 🦀 **Rust 原生独立桌面内核 (v2.0)** | Windows / Linux 桌面版全面采用 Rust（`tokio` + `axum` + `tao` + `wry`）原生编译，13 路并发全源抓取仅需约 `0.6s`，离线字体与页面资源全部内嵌于单一可执行文件 |
| 🏫 **校园网免代理直连** | 默认接入 **央视网官方频道**（国内 / 国际 / 社会 / 科技 / 财经）、**中新网多频道**、**新浪科技/环球财经** 与 **IT之家**，无代理环境下即可稳定回溯过去 7 天国内与国际中文要闻 |
| 🌐 **支持代理扩展多元外媒 + 国际内容安全筛选** | 如本机配有 **HTTP / SOCKS5 代理工具**，可在「设置」中填写代理地址并切换为 **「全源模式」**，一键扩展抓取 **BBC World、The Guardian、NYTimes World、NPR、Al Jazeera、Google News** 等外媒，并默认开启「国际源校园播报内容安全筛选」（仅对海外源生效，国内权威源与国内自定义源不受影响，可在设置中自由切换） |
| 🚫 **拒绝空洞热搜，只抓真新闻** | 内置严格真新闻质量过滤器，自动剔除娱乐八卦、综艺热搜水贴、促销软文与过短碎片标题 |
| 🧹 **自动标题修缮** | 智能去除新闻源自带的栏目名与首尾括号标签（如 `（国际观察）`、`校馆弦歌｜`、`丨经参年终特稿`、`（社论）`），同时安全保留句中有效括号（如 `刚果（金）`、`中欧班列（西安）`） |
| ⚖️ **过去一周均衡精选 + 配置持久化** | 支持自定义条数（快捷 `20 / 30 / 45 / 60`，默认 `45`）、时间范围（3/7/14 天）、板块勾选、包含/排除关键词与自定义首行，所有配置持久化落盘，重启零丢失 |
| ⚡ **毫秒级倒排索引去重** | 基于 3-gram 倒排索引实现跨源近似标题去重，数百条缓存筛选仅需几十毫秒 |
| 🔗 **共享链接 & 新闻包导入** | 设置中支持直接导入 RSS / Atom / OPML / 共享源清单或他人导出的 `.json` 新闻包，方便社团协作或跨设备流转 |
| 📋 **播报友好的一键输出** | 右侧直接输出干净纯文本标题（无隐藏富文本格式，复制到 Premiere / 剪映不串字体），支持实时手动微调计数、一键复制与导出 TXT / Markdown |

---

## 💻 源码与命令行运行

### 🦀 编译 Rust 原生桌面版

```bash
git clone https://github.com/aikenwu-git/campus-weekly-news.git
cd campus-weekly-news/desktop-rust
cargo build --release
```

### 🐍 Python 零依赖通用运行（支持 macOS / Linux / Windows，仅需 Python 3.9+）

```bash
cd campus-weekly-news
# 启动可视化网页工作台（macOS 可直接双击「启动校园新闻工作台.command」，Windows 可双击 .vbs）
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
├── 启动校园新闻工作台.command / .vbs / .bat
└── LICENSE / README.md
```

---

## 📄 开源协议

本项目基于 [MIT License](LICENSE) 开源，欢迎自由使用与二次定制。
