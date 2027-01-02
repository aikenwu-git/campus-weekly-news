<div align="center">

<img src="docs/app-icon.png" alt="Campus Weekly News Icon" width="88" height="88" />

# Campus Weekly News

### ✨ 过去一周国内外权威新闻采集与筛选工作台 ✨

专为 **校园新闻、资讯播报、社团周报与快速出稿** 打造的轻量级工具  
**校园网免代理直连** · **支持代理扩展多元外媒** · **严格真新闻过滤** · **自动标题修缮** · **极简超椭圆界面**

<p>
  <a href="https://github.com/aikenwu-git/campus-weekly-news/releases/latest">
    <img src="https://img.shields.io/github/v/release/aikenwu-git/campus-weekly-news?style=flat-square&logo=github&color=2563eb&label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Python-3.9%2B-3776ab?style=flat-square&logo=python&logoColor=white" alt="Python 3.9+" />
  <img src="https://img.shields.io/badge/依赖-零第三方库-10b981?style=flat-square" alt="Zero Dependencies" />
  <img src="https://img.shields.io/badge/平台-Windows%20%7C%20Android%20%7C%20macOS%20%7C%20Linux-6366f1?style=flat-square" alt="Platforms" />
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

> 采用极简两栏布局与超椭圆（Squircle）连续曲率圆角设计，左侧调控参数、右侧纯净输出标题，支持一键复制与导出 TXT。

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

前往右侧 **[📦 Releases（发布页）](https://github.com/aikenwu-git/campus-weekly-news/releases/latest)** 下载对应版本，解压或双击即可使用：

| 平台 / 版本 | 文件名 | 特点 |
| :--- | :--- | :--- |
| 🪟 **Windows 单文件版** | `CampusWeeklyNews-*-win64.exe` | **推荐**：无需安装 Python，直接双击无黑框打开网页，关掉网页自动退出 |
| 🪟 **Windows 压缩包版** | `CampusWeeklyNews-*-win64.zip` | 含 EXE 与说明文档，方便归档与传输 |
| 🤖 **Android 手机版 (APK)** | `CampusWeeklyNews-*-android.apk` | **安卓 8.0+ 原生客户端**：Material 3 手机端适配、自适应图标、纯文本一键复制/系统分享与导出 TXT |
| 🐧 **Linux 版 (x86_64)** | `CampusWeeklyNews-*-linux-x86_64.tar.gz` / `.zip` | 独立二进制可执行文件，解压运行 `./CampusWeeklyNews` |
| 📦 **全平台源码绿色版** | `CampusWeeklyNews-*-portable-source.zip` | 零 `pip` 依赖、内嵌离线思源黑体，支持 Windows / macOS（含 `.command` 启动器）/ Linux |

> 💡 **贴心设计**：无论哪种方式启动，正常按 `F5` 刷新页面都不会掉线；关闭浏览器标签页约 **4 秒** 后，后台服务会自动干净退出；所有缓存与设置统一保存在系统 `文档\CampusWeeklyNews` 目录中，绝不在 `.exe` 旁边生成杂乱文件。

---

## ✨ 核心亮点

| 功能 | 说明 |
| :--- | :--- |
| 🏫 **校园网免代理直连** | 默认接入 **央视网官方频道**（国内 / 国际 / 社会 / 科技 / 财经）、**中新网多频道**、**新浪科技/环球财经** 与 **IT之家**，无代理环境下即可稳定回溯过去 7 天国内与国际中文要闻 |
| 🌐 **支持代理扩展多元外媒 + 国际内容安全筛选** | 如果本机配有 **HTTP 代理工具**，可在「设置」中填写代理地址并切换为 **「全源模式」**，一键扩展抓取 **BBC World、The Guardian、NYTimes World、NPR、Al Jazeera、Google News** 等外媒，并默认开启「国际源校园播报内容安全筛选」（仅对海外源生效，国内权威源不受影响，可在设置中自由切换） |
| 🚫 **拒绝空洞热搜，只抓真新闻** | 内置严格真新闻质量过滤器，自动剔除娱乐八卦、综艺热搜水贴、促销软文与过短碎片标题 |
| 🧹 **自动标题修缮** | 智能去除新闻源自带的栏目名与首尾括号标签（如 `（国际观察）`、`校馆弦歌｜`、`丨经参年终特稿`、`（社论）`），同时安全保留句中有效括号（如 `刚果（金）`、`中欧班列（西安）`） |
| ⚖️ **过去一周均衡精选** | 支持自定义条数（快捷 `20 / 30 / 45 / 60`，默认 `45`）、时间范围（3/7/14 天）与包含/排除关键词，按日期与板块均衡抽取 |
| ⚡ **毫秒级倒排索引去重** | 基于 3-gram 倒排索引实现跨源近似标题去重，数百条缓存筛选仅需几十毫秒 |
| 🔗 **共享链接 & 新闻包导入** | 设置中支持直接导入 RSS / Atom / OPML / 共享源清单或他人导出的 `.json` 新闻包，方便社团协作或跨设备流转 |
| 📋 **播报友好的一键输出** | 右侧直接输出干净的纯标题文本，支持自定义输出首行固定文案（如资讯网址，可在设置中随时修改或留空），支持一键复制与导出 TXT |

---

## 💻 源码与命令行运行

如果你希望从源码直接运行（支持 Windows / macOS / Linux，仅需 **Python 3.9+**，无需 `pip install` 任何第三方依赖）：

```bash
# 1. 克隆仓库
git clone https://github.com/aikenwu-git/campus-weekly-news.git
cd campus-weekly-news

# 2. 启动可视化网页工作台
python web_app.py
# Windows 推荐直接双击「启动校园新闻工作台.vbs」（全程无黑框）
```

### ⌨️ 纯命令行模式（自动生成 Markdown 周报 / JSON / SQLite）

```bash
# 默认校园网免代理模式，精选过去 7 天 45 条真新闻
python main.py

# 如有本地代理，可开启全源模式获取多元外国主流媒体
python main.py --mode global --limit 45

# 自定义天数、条数、包含关键词与排除关键词
python main.py --days 7 --limit 45 --keyword "AI 航天 教育" --exclude "股市"

# 仅从本地 SQLite 缓存秒速筛选导出
python main.py --from-db --keyword "科技"
```

---

## 🗂️ 项目结构

```text
campus-weekly-news/
├── .github/workflows/
│   └── release.yml             # 🏷️ 推送 v* 标签自动打包 Windows EXE 与源码包并发布 Release
├── assets/
│   ├── app.ico                  # 🎨 多尺寸 Windows EXE 应用图标（16–256px）
│   └── app.svg                  # 📐 矢量图标源文件
├── docs/
│   ├── app-icon.png             # 🎨 项目展示图标
│   ├── preview-main-1080p.png   # 🖼️ 主工作台界面 1080p 预览图
│   └── preview-settings-1080p.png # 🖼️ 设置弹窗界面 1080p 预览图
├── web/
│   ├── index.html               # 🎨 极简两栏超椭圆风格可视化前端
│   ├── favicon.png              # 🔖 网页标签页图标
│   └── fonts/                   # 🔤 内嵌开源离线字体（思源黑体 Regular）
├── web_app.py                  # 🌐 本地多线程 HTTP 服务（含心跳自动退出与打包适配）
├── main.py                     # ⌨️ 命令行入口
├── config.py                   # 📡 国内外权威数据源配置
├── fetchers.py                 # ⚡ 并发 RSS / JSONP / API 抓取器
├── processor.py                # 🧹 真新闻过滤、标题修缮、3-gram 去重与均衡精选
├── custom_sources.py           # 🔗 共享链接（RSS / OPML / JSON 新闻包）导入管理
├── storage.py                  # 💾 SQLite 本地库与 JSON 持久化
├── reporter.py                 # 📝 Markdown 周报导出
├── models.py                   # 📦 数据模型定义
├── 启动校园新闻工作台.vbs       # 🚀 Windows 无黑框一键启动器（推荐）
├── 启动校园新闻工作台.bat       # 🚀 Windows 快捷批处理启动器
├── .gitignore
├── LICENSE
└── README.md
```

---

## 📄 开源协议

本项目基于 [MIT License](LICENSE) 开源，欢迎自由使用与二次定制。
