# 一周新闻采集工具（Weekly News Workbench）

零第三方依赖的 Python 过去一周国内外权威新闻采集与筛选工具，专为**校园新闻、资讯播报与快速出稿**打造。开箱即用，支持免梯子直连、自动去重与标题修缮、无黑框可视化网页操作，一键复制即可直接使用。

## 核心特性

- **零第三方依赖**：仅使用 Python 3 标准库（`urllib` / `xml` / `sqlite3` / `http.server` / `concurrent.futures`），无需 `pip install`。
- **校园网免梯子直连**：默认「校园网直连模式」接入 **央视网官方频道（国内 / 国际 / 社会 / 科技 / 财经）+ 中新网官方 RSS + 新浪科技/环球财经 + IT之家**，无代理环境下即可完整覆盖过去 7 天国内与国际中文要闻；可选切换「全源模式」补充海外原媒。
- **严格真新闻过滤 + 自动标题修缮**：
  - 自动剔除娱乐八卦、综艺热搜水贴、广告软文与过短碎片标题；
  - 自动清理新闻源自带的前后括号标签和竖线栏目名（如 `（国际观察）`、`校馆弦歌｜`、`丨经参年终特稿`、`（社论）`），同时安全保留句中有效括号（如 `刚果（金）`、`中欧班列（西安）`）。
- **过去一周均衡精选**：支持自定义条数（快捷 `20 / 30 / 45 / 60`，默认 `45`）、时间范围（3/7/14 天）、包含/排除关键词，按日期与板块均衡抽取。
- **极简两栏可视化工作台**：
  - 左侧操作台、右侧纯标题文本输出区（首行默认自动附带 `gztv.com/news`，可在设置中修改或清空），支持一键复制与导出 TXT；
  - Windows 下支持 **无黑框启动**，关闭浏览器标签页后后台服务自动退出；
  - 内置设置弹窗：支持导入共享 RSS / OPML / JSON 新闻包、管理自定义源、配置可选 HTTP 代理及查看数据源抓取状态。

## 快速开始

### 环境要求
- Python 3.9+（Windows 推荐安装官方 Python，自带 `py` / `pyw` 启动器）

### 方式 1：Windows 无黑框一键启动（推荐）
直接双击根目录的 **`启动校园新闻工作台.vbs`**（或 `启动校园新闻工作台.bat`）：
- 不弹黑色命令行窗口，自动在默认浏览器打开 `http://127.0.0.1:8765`；
- 关闭网页标签页约 4 秒后，后台进程自动退出。

### 方式 2：命令行启动网页工作台（Windows / macOS / Linux 通用）
```bash
python web_app.py
# Windows 若安装了 Python 启动器可使用：
py web_app.py
```

### 方式 3：纯命令行导出（生成 Markdown 周报 / JSON / SQLite）
```bash
# 默认校园网免梯子模式，精选过去 7 天 45 条真新闻
py main.py

# 自定义天数、条数、关键词与排除词
py main.py --days 7 --limit 45 --keyword "AI 航天 教育" --exclude "股市"

# 仅从本地 SQLite 缓存重新筛选导出
py main.py --from-db --keyword "科技"
```

## 项目结构

```text
weekly-trending-news/
├── web/
│   └── index.html              # 极简两栏超椭圆风格可视化前端
├── web_app.py                  # 本地多线程 HTTP 服务（含心跳自动退出）
├── main.py                     # 命令行入口
├── config.py                   # 国内外权威数据源配置
├── fetchers.py                 # 并发 RSS / JSONP / API 抓取器
├── processor.py                # 真新闻过滤、标题修缮、去重与均衡精选
├── custom_sources.py           # 共享链接（RSS/OPML/JSON新闻包）导入管理
├── storage.py                  # SQLite 本地库与 JSON 持久化
├── reporter.py                 # Markdown 周报导出
├── models.py                   # 数据结构定义
├── 启动校园新闻工作台.vbs       # Windows 无黑框一键启动器（推荐）
├── 启动校园新闻工作台.bat       # Windows 快捷批处理启动器
├── .gitignore
├── LICENSE
└── README.md
```

> 运行后会在本地自动生成 `output/`（包含 `news.db`、`latest.md`、`latest.json`）与 `custom_sources.json`，均已配置在 `.gitignore` 中，不会被提交到 Git 仓库。

## 开源协议

[MIT License](LICENSE)
