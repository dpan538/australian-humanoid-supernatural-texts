# AusFigures 阅读模式与文本分析

2026-12-13 · 数据版本 `ausfigures-207a37df787f` · 本地 Rust 站点

## 入口和读法

| 要看什么 | 在哪里打开 | 如何理解 |
| --- | --- | --- |
| 两个来源怎样描述相近的内容 | [Source → Text similarity](http://127.0.0.1:3187/source#text-similarity) | [两段摘录](screens/source-reading.png)都可打开独立记录页。查看来源与年份，再比对共同词和原文。无候选时不补位。 |
| 年份高峰里是否出现相近措辞 | [Density](http://127.0.0.1:3187/density) → Narrative clusters → Reading the peaks | [展开高峰年份](screens/reading-peaks.png)，核对参与分析的记录数、候选组和来源。 |
| 同一类语言在各期的比重 | [Dashboard](http://127.0.0.1:3187/dashboard) → 展开 Source Field 或 Records → Narrative clusters & peak years | [六期矩阵](screens/reading-matrix.png)按列计算，时间筛选标记对应列。展开一行可查看全组的代表文本。 |
| 一个词条内有哪些叙述差异 | [Yowie](http://127.0.0.1:3187/figures/yowie) → Narrative Clusters | [独立分组](screens/reading-yowie.png)只比较该词条中的文本。下方 Regional counts 保留原地区图。 |

### P1 跨来源相似文本

7,226 条公开记录中，6,667 条可进入搜索。按原规则剔除敏感记录、标有原住民知识的记录、仅有元数据或摘录不足六个有效词项的记录后，6,330 条参与分析。模型处理公开标题和可用摘录。部分摘录本身经过编辑，不能据此推断原始文献全文相同。

TF-IDF 使用词和相邻词对产生候选，继续保留此前的词汇比较示例。新检索要求登记来源 ID、标准化来源名和域名均不同。词汇余弦下限 0.015，至少一个共同词。共享两个及以上词时 MiniLM 余弦下限 0.60，只有一个时为 0.74。按 80% MiniLM 和 20% TF-IDF 排序，单条记录最多展示三个不同来源名。完全没有共同词的改写仍可能漏检。

1,583 条记录有候选，共 2,373 个有向推荐，忽略方向得到 1,941 对。84 个来源条目可展示示例。不同网站可能收录同一本书。模型分数衡量文本接近程度，无法证明传播、抄录或独立佐证。尚未对候选逐对盲评。后续应按年份、来源、词面重合程度分层抽样，把同一作品的不同版本放在同一验证组，分别检查误配和漏检。

Text similarity 从选定来源的候选中按综合得分选出最多五对，跳过已用记录和重复标题组合。左右按钮翻页。点击 Shared terms 可以切换高亮。高亮只表示两个可见片段或标题里都有这个词，无法说明 MiniLM 给分的原因。[Cross-source matches](screens/source-compare.png) 收录十个手选案例。Shared detail 把 Sydney、Guyra 和 City Hall 三例放在一起，便于对照两种模型的分数、排名和原文细节。点击 Show excerpts 可同时展开六段公开摘要。两个模型的分数尺度不同，名次更适合用来比较检索顺序。切换排序时保留当前案例。进入记录页再用浏览器返回，可恢复排序、案例、摘录开关和阅读位置。记录页中的[相关记录](screens/related-hover.png)在悬停或键盘聚焦时整块换色。

### P3 六期分布与年度高峰

归一化向量用球面 k-means 分成九组。固定记录顺序和初始化，标签取组内出现较多且相对其他组更突出的词。色块表示同一时期内该组的样本占比。分母依次为 27、1,399、2,035、517、659、1,635，共 6,272 条。另有 58 条无年份文本只参与分组。各期显示比例受四舍五入影响。九组是探索性参数，组号不代表原叙事类型。

年度高峰基于原有公开记录条数，每期选最高年份，同值取较早年份。仅在当年的可分析文本中，查找与同一个中心文本共享至少四个有效摘录词、MiniLM 余弦至少 0.78 且 TF-IDF 余弦至少 0.35 的记录。允许同源。显示包含中心文本的最大一组，组员两两之间未必接近。

| 年份 | 原曲线公开数 | 可分析 | 最大候选组，含中心文本 |
| --- | ---: | ---: | ---: |
| 1842 | 18 | 17 | 2 |
| 1878 | 243 | 240 | 7 |
| 1904 | 187 | 177 | 6 |
| 1930 | 30 | 28 | 无匹配 |
| 1979 | 54 | 29 | 无匹配 |
| 2019 | 181 | 127 | 4 |

1878 年最大一组占可分析样本的 2.9%，七条均来自 Internet Archive。这一组不足以解释全年高峰。相同卷名、相邻段落和编辑模板都可能产生匹配。页面没有扣除、合并、补年或平滑任何记录。

### Figures 局部分析

记录量达到全库 1% 且至少有 20 条可分析文本的词条单独分组，本版共 11 个。每个词条各拟合四组，色条与百分比只覆盖词条内可分析的子集。Yowie 有 1,121 条记录，其中 835 条可分析，四组分别有 303、213、203、116 条。其他词条继续展示原地区分布。小组的关键词可能体现措辞习惯或机构偏好。

## 阅读性与浅色版评估

深色版保留等宽字体、面板和地图构图。[Source 三栏](screens/reading-source.png)把百分比、样本量和比较对象移到图上方，解释文字放在图下方。实线与虚线、点与菱形继续区分比较对象。绿色、天蓝、橙色与粉色标示数据，边线和辅助文字退到次级。

### 浅色版与深色版

浅色版取消页面大外框。接近白色的背景 `#FFFEFA` 和浅沙色陆地让地图稍微回暖。钴蓝 `#1B61C4` 用于标题、当前选择和主要操作。用留白分隔各组内容，明细表内保留浅色刻度和必要的行线。

- [Atlas](screens/atlas-layout.png) 将地区、数量和来源图例排到左栏。地图右下方的时间轴独立成带。东南沿海的 VIC、ACT 和 TAS 用引线标注，避免挡住密集记录。[手机布局](screens/folio-mobile.png) 将时间轴紧接在地图下方。桌面版的七个地形符号支持鼠标悬停和键盘聚焦。点击或按回车固定纹理，再次激活或按 Esc 取消。
- [Figures](screens/folio-figures.png) 左侧用单列编号和蓝点标记词条。右侧先读名称、索引量和别名，再读蓝色横带中的地区、年代、上图量。[相关词条](screens/folio-highlight.png)在悬停或键盘聚焦时显示蓝底白字和白色箭头。
- [Dashboard](screens/folio-dashboard.png) 左栏切换指标和时期，右栏显示图表。选择 Records 并打开 Detailed view，可在时间曲线下方查看[六期叙事矩阵](screens/folio-matrix.png)。每格显示该类叙事在当期的公开记录数。选中[一个时期](screens/folio-period.png)后，表格改为九行水平条和计数。再次点击选中时期，返回完整矩阵。[来源图例](screens/folio-source-mix.png)已列出数量和占比，悬停或键盘聚焦时联动圆环。图形上的补充信息只显示一层提示。
- [Sources](screens/folio-register.png) 左栏汇总来源家族和类型。右栏先展示选中的来源，再列出可检索的名录。打开 Source analysis 后，浅色桌面版在[左栏选择指标](screens/source-chart-index.png)，右侧放大显示对应图表。切换集中度、上图率或地区分布时保留选中的来源。
- [Density 年度趋势](screens/folio-annual-trend.png)沿用公开记录和上图记录两条曲线，图例与曲线同色。[时期分布](screens/folio-period-distribution.png)保留原有数据。[Figure frequency](screens/figure-frequency.png) 将公开记录数最多的 32 个标签排在同一张气泡图中。圆面积与记录数成正比。选择 Mapped 时按相同比例显示上图数量，外圈保留公开总量，Sources 用双环比较两者的来源构成，Regions 用地图对照地区清单。打开[交叉分析](screens/density-cross.png)可按时期对比九个 MiniLM 文本聚类在各来源中的数量或占比。分母是该来源当期参与分析的文本。破折号表示没有可分析文本。下拉菜单可切回 Figures × periods。[About](screens/folio-about.png) 将档案介绍与数据摘要分栏展示。
- [上一版地图](screens/white-atlas.png) 和 [上一版词条](screens/white-figure.png) 留作对照。

[浅色 About](screens/about-light.png) 左栏概述研究范围，右栏按章阅读。[深色 About](screens/about-dark.png) 把四项总数放在顶部，左侧是六期出版记录，右侧是章节索引。[手机深色版](screens/about-compact.png) 改为分行显示统计。方法、收录标准、文化敏感性等说明按需展开。第一节列出[六项限制](screens/about-limits.png)，最后一节可直接[复制四种格式的引用](screens/about-citations.png)。

#### Dashboard 概览

在[时期选择器](screens/dashboard-periods.png)中选择年份，左侧编号、居中年份和右侧记录数按列对齐。

[Records](screens/dashboard-narratives.png) 的折线和热力图使用相同的出版年份区间。上方是公开和上图记录数，下方每格显示一种叙事在该列的记录数。色深按该列总量计算。表头标出各区间起始年份。悬停或键盘聚焦可查看完整年份范围、数量和占比。未注明年份的记录计入全库总数，时间轴和热力图只统计有年份的记录。

[Mapped](screens/dashboard-precision.png) 按州或领地对比公开记录数和上图数。圆点表示该地的上图比例，虚线标出所选范围内的总上图比例。缺少州或领地编码的记录包含在总数中。下方定位精度以已上图记录为分母。例如 1970–1999 年有 949 条记录，712 条上图，其中 667 条定位到 locality，3 条定位到具体地点。

#### 如何读关系图

[Relation network](http://127.0.0.1:3187/dashboard#relations) 始终使用全时期来比较时间分布。浅色版从侧栏进入，[手机端](screens/relation-phone.png)默认收起。

- [Clusters](screens/relation-map.png) 默认汇集 113 组关系，包括 30 组来源与叙事、50 组[地区与叙事](screens/relation-states.png)、33 组来源与地区。每个点至少有 10 条带日期记录。同一条记录可以参与多个组合，不能跨维度累加记录量。
- 先将每个组合在六个时期的记录占比开平方，再用 K-means 分成三组。每组直接标出记录最多的组合，以及其余组合里最接近组中心的两个。峰值取组内各组合等权平均占比最高的时期。组内连线显示时间分布的两个近邻和最小生成树。每两组之间最多画三条跨组线，要求两端共享一个类别，再按时间分布距离从小到大选取。画面上的距离只服务于排版。
- [Fit](screens/relation-fit-all.png) 的斜线表示实际数等于预期数。假设同一时期内两类标签独立，每期预期数为两个类别的边际计数相乘再除以该期总数，最后合计六期。基准包含低于显示门槛的组合。来源分析使用 7,163 条带日期记录，地区分析使用其中有州或领地编码的 5,017 条。两个坐标轴采用 log(1 + 计数)，刻度标出原计数。
- 选中点后，右侧色柱表示实际数，横线表示预期数。Similar timing 可跳转到同组最相近的组合。[Read one text](screens/record-reader.png) 只在当前组合或路径内翻页。最多展示八条有公开摘录的示例，跳过重复网址、标题和摘录。只有一个示例时隐藏翻页键。[桌面版 Paths](screens/relation-paths.png) 收录全部 484 条实际存在的来源、时期、叙事及地区组合。各列节点为全库边际计数，下方记录数只统计所选四项同时匹配的记录。这些比较描述档案收录情况，无法据此推断因果或事件发生率。

How it works 默认展开。点阵按六期分别比较实际数与预期数。上方为高于预期，下方为低于预期。每个点是一对关系，颜色按实际数与预期数的比值分档，分界为 0.25、0.5、0.8、1、1.25、2 和 4。预期为零或两数相等时省略。描边标出当前选中的关系。

浅色版用底线和蓝点分别表示 Density 和 Dashboard 的当前选择。[键盘焦点](screens/folio-keyboard-focus.png)用浅蓝底和左侧蓝线标记。

[主题切换录像](screens/folio-switch.mp4) 展示 Dashboard 在两种主题间的切换。浅色从左向右展开，深色从右向左收回。系统启用减少动态效果时立即切换。两种主题共用同一份筛选状态。

[地图播放对照](screens/folio-motion.mp4) 先显示浅色的雨滴和涟漪，再显示深色的定位十字和脉冲环。两个片段均从 1930 年附近播放到全部记录。页面刷新时仍从时间轴左端播放。支持跨页过渡的浏览器中，浅色页面从下方短距离淡入，深色面板沿水平方向切换。

地图只给新出现的位置叠加短动画。同一年内邻近位置合并强调，每期最多突出 8 个位置，最多保留 12 批动画。实际记录点仍按年份全部出现，点击区域和坐标固定不动。拖动时间轴或切换主题时清除旧动效。开启减少动态效果时直接显示全量记录。

## 复现与验收

常规 `make site` 直接读取 `website/data/minilm-v1.bin`，无需下载模型。Rust 按记录 ID、文本 SHA-256 和准入条件校验，文本改变则跳过旧向量。模型文件及审核清单没有公开下载路由。浏览器只接收渲染后的摘要和链接。

语料更新时先生成当前导出，再在已缓存模型的环境重算向量。脚本只使用本地 PyTorch 和 Transformers，CPU 两线程，每批 16 条。模型为 `sentence-transformers/all-MiniLM-L6-v2`，版本 `1110a243fdf4706b3f48f1d95db1a4f5529b4d41`。截取最多 256 个 token，按掩码平均池化，384 维逐条量化成 int8。Rust 读取后归一化。

```sh
make site
research/.venv/bin/python -B website/tools/encode.py
make site
cargo test --release --locked --offline -j2 -- --include-ignored --test-threads=1
```

启动新构建的服务后，串行运行 `node website/tests/semantic.mjs`、`node website/tests/analysis.mjs`、`node website/tests/interaction.mjs`、`node website/tests/timeline.mjs`、`node website/tests/editions.mjs` 和 `node website/tests/reading-layout.mjs`。浏览器检查使用本机 Chrome 单页测试，手机为视口模拟。

七份公开 JSON 已逐份比对。新版复核了 Dashboard 的折线、关系连线和 Source 的累计曲线。此前版本的 Density 图形和数据校验值保留在[历史记录](reading-checksums.json)中。桌面 1680 × 962 和手机 390 × 844 视口下，地图、Density、Dashboard、Source、Yowie、About、Records 的浅色底部按键位置和尺寸均与原站一致。
