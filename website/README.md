# AusFigures 网站

[阅读模式、文本分析与复现](../docs/rust-migration/semantic-reading.zh.md) · [本次验收](../docs/rust-migration/verification.zh.md) · [公开增量](data/reviewed.csv) · [年度变化](../docs/rust-migration/annual-comparison.csv)

## 本机启动

在仓库根目录运行。使用 macOS 或 Linux、稳定版 Rust、Cargo 和 Python 3.11 以上版本。已在 Rust 1.97.1 验证。第一次构建需下载 Cargo.lock 锁定的依赖。生成网站本身不访问资料站，不需要 API 密钥或 Node。

```sh
make site
make site-check
make site-serve
```

打开 [Map](http://127.0.0.1:3187/)、[Density](http://127.0.0.1:3187/density)、[Dashboard](http://127.0.0.1:3187/dashboard) 或 [发布清单](http://127.0.0.1:3187/data/snapshot.json)。编译默认两个任务，可用 `make site CARGO_JOBS=1` 进一步节省内存。测试串行执行。服务默认只监听回环地址。更换端口可用 `PORT=3188 make site-serve`。服务退出后可直接重启，数据有变更时才需重新构建。

## 发布过程

1. `archive-build` 核对旧站 `public/data/frontend-data.json` 的 SHA-256、基线汇总、时间段和地图点。它保留 2026-07-06 的公开数据，读取 `website/data/reviewed.csv`，验证新增 ID、出处、文字摘要、日期依据、公开状态与地点证据。
2. Rust 复算全部页面使用的记录数、地图、逐年和分期图表、来源、关系网络与词条。Askama 和 SVG 生成页面及交互片段。CSS 沿用 `app/globals.css`、`app/mobile.css` 和原字体。浏览器按页面加载原生 JS，处理主题、焦点、搜索请求、指针与动画。运行时不需要 React、Next.js 或 Node。
3. 页面和片段预压缩后写入只读 SQLite。Axum 提供页面、FTS5 检索、词条匹配、静态资源和允许公开的导出。详情页生成、允许检索和站点地图收录各自沿用旧规则。浏览器无需下载整库。`/data/annual.json` 提供连续年份计数，`/data/snapshot.json` 单列缺年、未上图和采集进度。
4. 发布先在临时目录完成，然后原子切换 `website/dist/current`，常规重建保留一个 `current-previous`。运行中的进程固定使用启动时的版本。核验通过后再重启服务。可用 `make site-baseline` 和 `./target/release/archive-web --baseline` 重建并查看原始样本的 Rust 版。

## 增量与审计

用完整的 `reviewed.csv` 保存 ID、来源、定位信息、资料日期及坐标依据。请让这个文件随源代码一起保留。它也是清理临时阅读库后重新整理时的 ID 账本。采集批次保存在 `data/interim/collection-expansion/`。查阅笔记和待审 OCR 不参加构建。新增资料沿用既有查询矩阵，地点审核与文本审核分别完成。地图只接受叙事中的地点或有证据的流传地。GeoNames 坐标见各条的来源链接，遵循 [GeoNames 署名许可](https://www.geonames.org/about.html)。

研究环境中保留澳洲地名库 `data/interim/research_query_matrix/duckdb-harvest/gazetteers/AU.zip` 时，可以从审核笔记更新增量，并在重建后进行独立复核。日常运行网站只需上面的构建步骤。

```sh
python3 -B scripts/prepare_expansion.py
python3 -B scripts/audit_expansion.py
make site site-check
python3 -B docs/rust-migration/compare-years.py
```

`make site-check` 以 Mapped 至少 3,186 作为迁移条件。`decision` 另行跟踪总量 8,530 和 Mapped 3,186 两项目标。未完成的目标会保留实际差额。历史研究表、线索层、元数据层和 1926–2011 覆盖审计保持各自的日期与范围。

## 地图时间轴与转场

首页按公开记录的年份逐年累积，刷新后约 10 秒播放一次。拖动圆点或按方向键暂停并调整年份，空格继续，Home 回到首年，End 显示全部。从 ALL 往左一步是最后一个有年份的时点。缺年记录仅在 ALL 计入。系统启用减少动态效果时，首页直接显示 ALL。

Rust 预计算每年全国、各州与来源家族的计数。现有点的原始坐标和显示微偏移保持不变。同一坐标累计到两条后显示细圈，在桌面上悬停或聚焦可以查看该坐标的累计记录数。手机复用同一组点，按州选择。手机下方的分期图保留全库范围。

同源页面使用浏览器跨文档转场，浏览器不支持时以 CSS 入场动画补充。参见[1900 年](../docs/rust-migration/screens/map-timeline-1900.png)、[全部记录](../docs/rust-migration/screens/map-timeline.png)、[手机预览](../docs/rust-migration/screens/map-timeline-mobile.png)和[来源分析与文本检索说明](../docs/rust-migration/source-analysis.zh.md)。

## 本机回归

以下工具使用项目开发依赖中的 Playwright、Sharp 和本机 Chrome。每个脚本同时只打开一个本地页面，阻断其它来源。旧站对照使用已有 Next.js 构建和 3186 端口。分别在两个端口采集同一套基线截图，最后运行像素比较。新增数据在 3187 上可另设 `RUN_NAME=expanded`。使用 `MOTION=normal` 检查动画结束状态。测试截图位于已忽略的 `website/.work/`，可在验收后清理。

```sh
node website/tests/mobile-release.mjs
node website/tests/analysis.mjs
node website/tests/semantic.mjs
node website/tests/timeline.mjs
node website/tests/editions.mjs
node website/tests/reading-layout.mjs
node website/tests/interaction.mjs
node website/tests/performance.mjs
PORT=3187 RUN_NAME=expanded node website/tests/visual.mjs
PORT=3187 RUN_NAME=expanded MOTION=normal node website/tests/states.mjs
```

## 运行包与线上切换

Vercel 执行 `bash website/tools/vercel-build.sh`，生成 Build Output API v3 目录。静态目录只发布资源和指定的公开 JSON，原生 Rust 函数用 Axum 处理页面、检索和抓取入口。SQLite 和内部词典随函数部署，保留在静态目录之外。

自托管时，可在相同操作系统和架构上复制 `target/release/archive-web` 与 `website/dist/current/` 指向的完整目录。将目录实际内容放到 `/srv/ausfigures/current/`，包括资源、索引和导出。避免只复制符号链接。启动前设 `AUSFIGURES_DIST=/srv/ausfigures`。由 Axum 控制公开路由，目录内部的 SQLite、词典和构建文件不应当由反向代理直接暴露。

备选容器命令如下。容器镜像需要在 Docker 可用时另外验证。

```sh
docker build -t ausfigures:local .
docker run --rm -p 127.0.0.1:3187:3187 ausfigures:local
```

本机构建与测试不发布网站。向关联仓库的 main 分支推送后，核对 Vercel 的提交哈希、部署状态、生产域名和 `/data/snapshot.json`，再验证地图、搜索与手机端交互。
