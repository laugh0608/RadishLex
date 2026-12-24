---
maintenance: living
status: open
---

# 产品审阅与改进跟踪：2026-09

本文面向维护者与后续实现者，保存 2026-09-05 综合审阅的证据、风险、建议和关闭条件。源码基线为 `a5345b8`；审阅是文档与关键路径抽查，不是全面安全审计、真实系统验收或发布认证。当前执行顺位与现场停止线仍只读 [current](../status/current.md)。

[初审与首批记录](../archive/product-review-2026-09-evidence.md#初审授权与首批范围)保留 9 月时点的判断和已消费的授权。本专题不改写既有里程碑退出记录，不把历史证据扩展为未测能力。关闭事项必须关联修复提交、实际验证及剩余限制；全部处理后按文档规则退出日常阅读链。

## 总体判断

保留本地优先、成熟 engine adapter、Rust 业务真相源、原生平台薄壳和密文同步的主体方向。近期应优先验证“不学习、不丢输入、删除不复活”等核心承诺，补输入质量与性能证据，再收敛验收工具和日常管理体验。平台数量、代码行数和阶段退出记录不能单独代表用户可用性。

下表的优先级是审阅建议，实际顺位及系统操作停止线见[当前状态](../status/current.md)。本文使用“首要、次要、后续”，避免与 P0–P3 数据分级混淆。

| 编号 | 建议优先级 | 事项 | 当前证据性质 | 状态 |
| --- | --- | --- | --- | --- |
| REV-01 | 首要 | Rime 自有学习与隐私控制 | 源码与隔离 native 存储/重启对照 | Linux `40-4` 已验 Rime 自有学习隔离、显式隐私开关和受保护路径。Firefox 密码框走键盘旁路，Qt 敏感框与 unknown 身份有重叠。其余平台与质量评测继续跟踪。[读取对照](../devlogs/2026-W49.md#密码未知应用与原生终端的读取对照) |
| REV-02 | 首要 | SQLite WAL-reset 修复版本 | bundled 升级、WAL/旧库回归与新 FFI 身份 | Rust 随包 SQLite 3.51.3。Linux `40-4` 已验会话、双端重开和相同 schema 冷启动后的六表一致性。macOS 升级与工具链事项仍开放。[双端重开](../devlogs/2026-W49.md#rev-02-双进程正常重开) · [冷启动](../devlogs/2026-W49.md#d-批冷启动与最终停机) |
| REV-03 | 次要 | 学习写入阻塞输入回调 | IME 热连接 10 ms，长锁组 `commit` 返回 P95 12.59 ms | 仓库回归及 IMK 合同通过，已确认 [TextEdit 普通选词会学习](../devlogs/2026-W50.md#2026-12-13-build-41-数字选词与学习回读)。普通与争锁上屏延迟待测。[修复验证](#2026-12-08-ime-热连接等待方案与验证) |
| REV-04 | 次要 | 新词召回与个人化实际收益 | 真实 Rime 的 14 个合成用例、四组同码选择与 AppKit 合同 | TextEdit [翻回首屏恢复六项](../devlogs/2026-W50.md#2026-12-13-build-41-翻页往返与取消)，[数字 6、5 各选中一次](../devlogs/2026-W50.md#2026-12-13-build-41-数字选词与学习回读)。分段、其他选词方式和布局边界待验。[首屏追加与分页对照](#2026-12-13-首屏追加与分页对照) |
| REV-05 | 次要 | 删词、事件保留与用户预期 | 删除事务和 Manager 文案 | 已验证删除后普通选词可产生本地事件，删除版本与零词频保持。事件保留策略和交互方案待定。[删除与再导入](../devlogs/2026-W49.md#删除时后的会话与再导入) |
| REV-06 | 次要 | MSRV、依赖与 CI 覆盖 | manifest、依赖元数据与 workflow | 工作流已分层，MSRV 与依赖安全证据待补 |
| REV-07 | 后续 | ranker 对持久化模块的依赖 | Cargo 依赖树 | 待相关改动时评估窄类型边界 |
| REV-08 | 后续 | Linux 验收环境维护成本 | 受跟踪文件统计与近期提交主题 | 待工具复用与环境投入评估 |
| REV-09 | 后续 | Manager 日常操作与反馈 | 页面源码抽查 | 待可用性方案与验收 |
| REV-10 | 后续 | 发布反馈节点与许可说明 | 路线图、LICENSE、产品定位 | 待产品决策，不改变发布停止线 |

### 各项由谁承接

| 主要能力 | 事项与触发条件 | 判断范围 |
| --- | --- | --- |
| 本地输入与引擎 | REV-03、REV-04 在[受管输入准入](../runbooks/macos-inputmethodkit-development.md#受管版本输入准入)后交由 runtime 与 IMK 复验 | 先看分段和取消，再分组比较提交、学习、误伤和延迟。锁等待不等于真实上屏耗时 |
| 个人化、隐私与本地数据 | REV-01、REV-02 按平台和候选复验，REV-05 待保留政策决策，REV-07 随相关模块修改评估 | 适用产物、底层学习隔离、删除及恢复和事件留存分别核对 |
| 平台输入与管理体验 | REV-09 在输入复验达标后接续 | [导入与错误恢复](#rev-09-词库操作与偏好)优先。区分未写入、已写入但刷新失败和候选可达性 |
| 质量、供应链与发布 | REV-06 评审支持工具链与覆盖，REV-08 随 Linux 验收准备复核，REV-10 留待产品决策 | 验证提交、平台限制、环境投入、试用与分发范围独立判断 |

本表分配职责，关闭仍按下文原条件。专项实施和平台验收的顺序只读 [current](../status/current.md#接下来的事项)。

## REV-01：Rime 自有学习与隐私控制

[产品 schema](../../packaging/rime/data/radishlex_pinyin.schema.yaml) 已关闭 Rime 自有学习。普通输入由 RadishLex 管理学习，隐私路径仍须分别观察 SQLite、Rime 用户词典、日志与候选变化。

关闭条件：批准的方案覆盖所有输入衍生存储，native 正负向验证与重启观察通过，相关平台回归完成，历史证据仍按原观察范围保留。

<a id="2026-09-08修复前隔离复现与方案讨论"></a>
<a id="2026-09-08批准后的仓库修复与隔离回归"></a>
<a id="2026-09-09错误呈现修复与合法-wal-隔离诊断"></a>

[9 月隔离对照与修复](../archive/product-review-2026-09-evidence.md#rev-01-底层学习)保留底层 Rime 与 RadishLex 两条学习路径的修复前后读数。后续按平台分别核对受保护输入、隐私切换和重启，不从单库零增量推断底层行为。

## REV-02：SQLite WAL-reset 修复版本

Rust 客户端已更新 bundled SQLite。分别核对客户端、Go 服务和实际载体使用的版本，不能从系统工具或当前锁文件反推历史包。

关闭条件：实际产物确认包含修复，依赖和 lockfile 变更可追溯，多连接写入/checkpoint、迁移、备份恢复及适用平台门禁通过。未命中罕见竞争的普通压力测试不能单独证明旧版本安全。

<a id="2026-09-08版本核验与依赖候选"></a>
<a id="2026-09-08rust-客户端升级与数据回归"></a>
<a id="2026-09-08rev-01--rev-02-macos-联合候选准备"></a>
<a id="2026-09-09build-39-首次安装与-manager-启动"></a>
<a id="2026-09-09普通选词与同会话学习"></a>
<a id="2026-09-09全程隐私输入与普通恢复观察"></a>
<a id="2026-09-09composition-切换部分执行与上下文差异"></a>
<a id="2026-09-09输入客户端身份仓库修复"></a>
<a id="2026-09-09build-40-双组件与受控-installer-完成"></a>
<a id="2026-09-09真实升级停在数据候选验证之后"></a>
<a id="2026-09-15wal-源库准备仓库推进"></a>
<a id="2026-09-25旧事务材料保留接续"></a>
<a id="2026-09-25-收尾准备接续与取消源库收尾"></a>

[版本、候选与恢复记录](../archive/product-review-2026-09-evidence.md#rev-02-版本与联合候选)覆盖 Rust bundled SQLite 升级、39/40 联合候选和 9 月准备接续工作。39 → 40 实机中止后的[WAL 恢复结论](macos-wal-upgrade-recovery-2026-09.md)不证明成功升级。Linux 40-4 的同 schema 结果见[九项审计](linux-m5-delivery-baseline-audit.md#40-4-退出评审材料)。

## REV-03：输入线程的数据库等待

修复前，[候选选择](../../crates/ime-runtime/src/session.rs)在返回结果前同步执行 `record_selection`；[学习事务](../../crates/ime-userdb/src/store/learning.rs)取得 `Immediate` 写事务，[通用连接策略](../../crates/ime-userdb/src/store/connection.rs)配置 `busy_timeout = 5000 ms`。平台收到结果后才向宿主提交文本，写锁竞争会延迟输入回调。

[SQLite busy timeout](https://www.sqlite.org/c3ref/busy_timeout.html)明确允许锁冲突等待；WAL 不能消除写者竞争。当前“学习失败仍返回 commit”合同保障错误结果，不等于返回延迟已有约束。9 月审阅时尚无秒级延迟的实测数据。

建议先用文件数据库和合成词测量短锁、长锁、Manager 导入、多 session、checkpoint 与故障条件，记录从按键/选择到 commit 返回的分位延迟和超时结果。选定受支持硬件上的延迟预算后，再决定短等待、显式跳过学习或受控异步方案；异步必须说明队列上限、退出、隐私切换、删除顺序与失败诊断。

关闭条件：批准的延迟与学习持久化合同有可重复竞争测试；commit 不丢失，原始事件不会越过隐私边界，低性能环境的结果如实记录。

### 2026-12-08 文件库写锁延迟基线

在 `a18f8094`、macOS 27.0.1 arm64、Rust 1.96.0 上复用 runtime 的合成引擎与真实 bundled SQLite。每次用独立临时库，先打开 session 并取到合成候选，再用第二条连接持有 `BEGIN IMMEDIATE` 写事务。计时从公开 `select_candidate` 入口到包含 `commit` 的结果返回。短锁组在选择开始时计时持锁约 50 ms，长锁组保持写锁直到调用返回。各组使用同一计时边界，独立读取事件条数与排序词频。IMK 合同检查覆盖 wrapper 及控制器，实际应用 `insertText` 的耗时留给平台实测。[runtime 选词](../../crates/ime-runtime/src/session.rs) · [IMK 控制器](../../platforms/macos-imk/Sources/RadishLexInputController.m)

| 场景 | 样本 | 返回耗时 | 学习与落库 |
| --- | ---: | --- | --- |
| 无竞争 | 30 | 中位 0.128 ms，P95 0.286 ms | 30/30 `Recorded`，每次一条事件，词频为 1 |
| 第二连接持锁约 50 ms | 20 | 中位 63.52 ms，P95 66.38 ms | 20/20 `Recorded`，每次一条事件，词频为 1 |
| 第二连接持锁至返回 | 5 | 5.153–5.181 s，中位 5.177 s | 5/5 `Failed`，事件和词频均未落库。释放锁后下一次选词均记录一次 |
| P0 且第二连接持锁至返回 | 10 | 2.3–5.3 µs，中位 3.9 µs | 10/10 `SkippedByPolicy`，个性化状态为 `PolicyBlocked`，事件和词频均未落库 |

65 次均返回期望的提交文本。普通学习与写锁等待位于同一次选词调用，长锁可把返回拖到约 5.18 秒；释放后下一次选词可以继续学习。推进修复设计前先确定选词返回的延迟预算和学习失败反馈，并明确隐私切换、删除和持久化的顺序。Manager 实际导入、多 session、checkpoint 及 Rime 与真实 IMK 回调的分位延迟继续按各自边界取证。[原始样本](/private/tmp/radishlex-rev03.75uqqs/samples.csv) · [复现源码](/private/tmp/radishlex-rev03.75uqqs/rev03_lock_probe_local.rs) · [复现入口](/private/tmp/radishlex-rev03.75uqqs/run-runtime.sh)

### 2026-12-08 IME 热连接等待方案与验证

经项目所有者批准，已完成初始化的普通产品 IME 会话通过 `UserDb::open_for_input_session` 使用 10 ms 的 SQLite `busy_timeout`。候选读取和学习写入走同一 Rust 会话连接。Manager、开库初始化、迁移和维护使用通用连接策略；只读升级候选检查使用其专用入口。macOS 和 Linux 产品会话沿用同一 Rust 入口和 FFI ABI。10 ms 是 SQLite 锁等待设置，冷开库、完整性检查、迁移、Rime 冷启动与文件 I/O 各有独立耗时。[会话与 FFI 入口](../../crates/ime-ffi/src/session.rs) · [连接策略](../../crates/ime-userdb/src/store/connection.rs) · [SQLite busy timeout](https://www.sqlite.org/c3ref/busy_timeout.html)

普通选词以 engine 的提交为准。写锁在等待期内释放且事务成功时，回报 `Recorded`，一次性落下已有学习事务的事件、词条与权重。等待耗尽时仍返回原 `commit`，沿用 `Failed` 和 macOS 枚举诊断，本次学习零写入、零补写。基线中约 50 ms 的锁释放后原本还能学习，该类竞争在新预算下会少记本次选词。下一次普通选词按当时的隐私和删除状态重新判定。分段确认的 `Deferred` 仍只表示等待最终 `commit`，P0 继续按现有策略 `SkippedByPolicy`，排序查询失败沿用 `ReadFailed` 与引擎候选。[学习事务](../../crates/ime-userdb/src/store/learning.rs) · [runtime 选词与确认](../../crates/ime-runtime/src/session.rs) · [macOS 提交和失败枚举](../../platforms/macos-imk/Sources/RadishLexInputController.m)

可行性探针用仓库依赖的 bundled SQLite，在第二条连接持有写锁时执行 `BEGIN IMMEDIATE`。设为 10 ms 的连接连续 10 次返回 `SQLITE_BUSY`，耗时 11.36–12.63 ms，中位 12.26 ms；另一条连接的 5,000 ms 设置读数一致，释放锁后受限连接可再次开启事务。该探针测量 SQLite 取锁，实施后用 runtime 与平台入口分别取证。[探针源码](/private/tmp/radishlex-rev03-design.2cHkXV/rev03_sqlite_wait_local.rs) · [10 次试验日志](/private/tmp/radishlex-rev03-design.2cHkXV/connection-policy.log)

修复后以 `2306feb4` 及已保存的实现差异复测，沿用 macOS arm64 宿主、合成引擎和 `nice +19`。五组各 30 次，全部返回期望文本。无竞争组的 P95 为 0.15 ms，锁持有约 2 ms 的组为 4.09 ms，两组都每次学习一次。约 50 ms 锁及持续持锁组的 P95 均为 12.59 ms，全部返回 `Failed` 且没有学习写入，释放后均可在下一次选词恢复。无竞争及持续持锁组达到 P95 ≤ 25 ms 的本机目标。P0 组均按策略跳过。另经 Manager 词库导入共用的入口导入 8,000 条合成词；确认写锁存在后，两个 IME 会话分别于 12.55 ms 和 11.78 ms 返回，均未学习。导入成功后两个会话各恢复一次学习。[实现差异](/private/tmp/radishlex-rev03-after.uU7wmx/production.patch) · [150 次原始样本](/private/tmp/radishlex-rev03-after.uU7wmx/samples.csv) · [同库导入日志](/private/tmp/radishlex-rev03-after.uU7wmx/manager.log)

定向回归覆盖普通连接与 IME 锁等待差异、直接选词和分段确认保留提交、等待失败零写入及释放后只学习新的选词。既有候选映射、P0、删除防复活与事务回滚回归一并复验。真实应用的 IMK 上屏耗时仍按授权批次取证。[IMK 验证入口](../runbooks/macos-inputmethodkit-development.md)

## REV-04：新词召回与输入收益

[runtime](../../crates/ime-runtime/src/session.rs) 先取得引擎候选，再读取身份匹配的摘要。[ranker](../../crates/ime-ranker/src/ranker.rs) 只重排这组候选。macOS 召回会话在符合条件的首屏末尾追加一条显式用户词，保留原页全部候选。当前对照见[首屏追加与分页](#2026-12-13-首屏追加与分页对照)。

现有 [ranker 评测](../../crates/ime-ranker/tests/evaluation.rs)固定 5 个合成 case，Top-1 为 0.8、Top-3 为 1.0、MRR 为 0.9，属于规则回归。[runtime 延迟测试](../../crates/ime-runtime/tests/personalized_session.rs)使用合成引擎和内存数据库，不覆盖真实文件、完整平台回调或锁竞争。

已有 14 个固定样本和四组同码对照。分别记录前五命中、首屏可见、原候选能否选回，以及整词提交或分段确认的结果。扩展样本仍需覆盖长句、同音词、中英混输、标点、错拼、重启与删除后普通选择。

关闭前须固定输入集及规模，比较基础引擎与个人化后的 Top-1/Top-3/MRR、选词次数、改善和误伤，并记录冷启动、持续输入、并发管理下的延迟。[实机验收](../runbooks/macos-inputmethodkit-development.md#受管版本输入准入)独立记录真实应用行为。

### 2026-12-08 Rime 首屏输入收益基线

以 `353652b5` 构建 native CLI，使用宿主机 `librime 1.17.0` 和锁定的 `radishlex_pinyin`，Rime 自有学习关闭。固定 14 个合成用例，分别用新建私有 Rime 数据目录取得基础首屏及个性化首屏。学习组用当前真实候选的身份写一笔合成事件，导入组用实际词库导入入口写一条词并核对落库。主对照中 28 份快照均未选择或提交，逐条回查 `engine_index` 后，两组候选成员完全相同。用同一批输入、独立目录复跑后，CSV 和摘要逐字节一致。[固定用例与复现脚本](/private/tmp/radishlex-rev04.ERu6WG/evaluate.py) · [明细](/private/tmp/radishlex-rev04.ERu6WG/run.ntzvsb2v/first-page.csv) · [重复执行日志](/private/tmp/radishlex-rev04.ERu6WG/evaluation-repeat.log)

| 首屏指标 | 基础 Rime | 个性化 |
| --- | ---: | ---: |
| Top-1 | 5/14 | 7/14 |
| Top-3 | 9/14 | 10/14 |
| 首屏可见 | 10/14 | 10/14 |
| MRR@5（未见词为 0） | 0.494 | 0.607 |

- 三个已在首屏的学习目标从第 2 或第 3 位升至首位。「时」及「实践」得到提升时，同码的常用目标「是」「时间」各从首位降至第 2 位。空库的地名和两个整句对照顺序一致。该固定样本刻意覆盖增益与竞争，分数只描述这组用例。[指标与环境摘要](/private/tmp/radishlex-rev04.ERu6WG/run.ntzvsb2v/summary.json)
- 无读音的「世间」与引擎候选身份匹配，导入后从第 4 位升至首位。删除后降至第 5 位，普通再导入被 tombstone 跳过，显式恢复后回到首位。显式 `reading=shi` 的「时」仍为第 2 位，native Rime 候选在当前适配器中用无读音身份。[适配器候选映射](../../crates/ime-engine-rime/src/session.rs) · [删除后再导入回读](/private/tmp/radishlex-rev04.ERu6WG/run.ntzvsb2v/term-reimport.stdout)
- 三条已落库的合成短语及已知在第二页的「室」均未进入首屏。单独的 CLI 分页对照确认「室」位于 `shi` 的第二页，这一对照与无提交的主样本独立。首屏采样只证明当前 5 个候选的覆盖。[缺词样本](/private/tmp/radishlex-rev04.ERu6WG/run.ntzvsb2v/first-page.csv) · [分页对照](/private/tmp/radishlex-rev04.ERu6WG/pilot-paging-second.stdout)

### 2026-12-08 显式用户词召回方案与验证

本节保留首批方案与当时的指标。满页替换第五项的规则已于 12 月 13 日撤销。复验使用[仓库固定用例](../../crates/ime-ffi/tests/native_rime_behavior/recall_quality.rs)和[追加方案](#2026-12-13-首屏追加与分页对照)，旧临时路径只作历史记录。

在 `d5f9a098` 用同一锁定 `radishlex_pinyin` 和 `librime 1.17.0` 探测页与分段状态。`shi` 的页号随翻页从 0 到 1 再回到 0。`shijian` 左移光标后原始输入仍为 7 字节，原始光标移到 3。`luobo` 选中首段后原始输入与光标仍为 `luobo` 和 5，展示选择范围从 `0..6` 变为 `3..5`，页号仍为 0，且无 commit。缺词夹具 `shiqiqingma` 则满足首屏、光标位于原始输入末端和当前段覆盖整个预编辑。清空后预编辑和候选皆空，无引擎 commit。这些观察支持同时检查原始光标、页号和当前段范围。[探针源码](/private/tmp/radishlex-rev04-origin.mMDDTw/rime_page_probe.c) · [原始记录](/private/tmp/radishlex-rev04-origin.mMDDTw/probe.tsv)

用宿主 Python 的 SQLite 3.50.4 对独立合成库执行只读 SQL 探针。完整码得到一条导入词，缩短输入码、排除同文和仅有 engine 学习记录的对照都返回空。查询计划用现有用户词和删除身份索引缩小候选范围；按权重排序仍使用临时 B-tree，同码词条多时的开销留给实现后用 bundled SQLite 测量。[只读查询记录](/private/tmp/radishlex-rev04-origin.mMDDTw/recall-query.log)

| 范围 | 已批准合同 |
| --- | --- |
| 触发 | macOS IMK 首批显式启用。仅在有效策略为 `ReadWrite`、锁定产品拼音 schema、首屏整段且原始光标在末尾时查询。用 Rime 同次读取的当前段范围验证其覆盖整个预编辑。分段、后续页、原始输入中间光标、ASCII 模式或无法取得可靠元数据时沿用原候选；P0 与未知上下文沿用 engine-only，隐私模式沿用只读重排。 |
| 取词和位置 | 用完整原始输入码精确查询 active `manual_add` / `manual_import`，按 `(input_code, text, reading)` 排除 tombstone。当前页已有同文时保留已有展示与索引。其余按词条权重降序、文本和读音升序选一条；页面不足五项时追加，满五项时替换重排后的第五项。被替换项在该快照中不可见，翻页沿用 Rime 原页边界。普通再导入受 tombstone 约束；显式恢复后可在新快照中进入召回。沿用现有库 schema 和完整输入码索引，先验证同码高基数下的开销。 |
| 来源与 FFI | Rust 区分真实引擎页内索引与带身份的本地词条。新增显式启用的会话入口、快照代号读取和带快照代号的选择入口，沿用现有 C 结构体布局。仅显式启用的会话会为召回项返回 `source=user_dictionary` 和 `engine_index=SIZE_MAX`，真实引擎候选照常返回原始索引。快照代号归属本会话；数字、空格与鼠标都回传选择发生时所见的代号和 display index。旧入口、Linux Fcitx5 和 Manager 沿用现有合同。 |
| 确认与状态变化 | runtime 在本地提交前复核快照、有效隐私策略以及词条精确身份、active 状态、来源、恢复版本与 tombstone。快照过期、词被删除或无法核验时，消费本次选择并返回无 commit 的刷新结果，保留当前预编辑。通过核验后由 runtime 清空 Rime 预编辑并返回一次所选文本，平台继续使用同一 owned key result 上屏。普通选择学习沿用一次 P1 事务，写锁超时仍上屏且本次 `Failed`，事务继续检查 tombstone 防复活。 |

项目所有者已批准上述范围。实现由 Rust runtime 处理词条目标和一次上屏，清空 Rime 后确认原始码与预编辑均已结束，再返回提交。词条资格以确认时的 SQLite 读取为准，后续学习写入仍按 tombstone 防复活。撤销上下文、过期或跨会话的快照代号、删除与恢复后的旧词条身份都使本次选择失效。用户词复核读失败时保留预编辑并刷新；已确认提交后的写锁超时仍返回文本并标记 `Failed`，本次零写入。[候选提交入口](../../crates/ime-runtime/src/session.rs) · [快照选择 ABI](../ffi-boundary.md#key-result-与候选选择)

在同一 `librime 1.17.0`、锁定拼音数据、构建的 release FFI 和隔离合成词库中，复用上文的 14 个输入，用旧入口和启用召回入口逐例对比。首屏可见从 10/14 到 14/14，MRR@5 从 0.607 到 0.664，Top-1 均为 7/14、Top-3 均为 10/14。三个新短语及原在第二页的「室」进入首屏第五项，分别替换「士气」「兰」「波」「市」。四个变化下首屏前四项逐项一致。[逐例候选与来源](/private/tmp/radishlex-rev04-test.jT8KJJ/compare-5d_madp2/quality.json)

宿主以 `nice +19` 在同一合成输入最后一个键的 FFI `handle_key_event` 上交替测旧入口与召回入口，各预热 10 次、采样 100 次。普通合成库的 P95 从 0.112 ms 到 0.140 ms。另添加 8,000 条同码合成词后，P95 从 6.116 ms 到 10.784 ms。这组分位反映单机上候选生成与查询开销，保留为后续优化的比较基线。[复现脚本](/private/tmp/radishlex-rev04-test.jT8KJJ/compare.py) · [计时明细](/private/tmp/radishlex-rev04-test.jT8KJJ/compare-5d_madp2/timings.json)

定向验证使用真实 Rime、隔离 SQLite 和 AppKit 合同进程，覆盖第一屏／后续页、原始光标、分段与普通引擎映射、权限切换、读写失败、删除再导入和显式恢复，以及数字、空格、鼠标和辅助功能点击。标点与非拼音字符继续交给宿主输入，未触发合成词自动提交。macOS 原生 bundle 构建与签名核对属于 repository-only 验证，完整门禁与已启用输入法在真实应用中的上屏验收留待授权批次。[原生 bundle 与 FFI 日志](/private/tmp/radishlex-rev04-test.jT8KJJ/imk-native-verified.log) · [IMK 合同日志](/private/tmp/radishlex-rev04-test.jT8KJJ/imk.log)

### 2026-12-13 首屏追加与分页对照

12 月 8 日的首批实现满页时截去最后一项。Rime 翻页仍从下一组五项开始，导致四个原第五候选从这些完整输入码的正常翻页路径中消失。经所有者确认，[runtime](../../crates/ime-runtime/src/session.rs) 现保留全部重排后的引擎项与原页内索引，将一条合格的显式用户词追加到末尾。满页时它使用数字 6，未满页时使用下一个连续编号。Rime 分页、旧入口、FFI 结构、隐私和学习策略不变。

[固定用例与选择验证](../../crates/ime-ffi/tests/native_rime_behavior/recall_quality.rs)沿用 12 月 8 日的 14 个输入与目标。使用 `librime 1.17.0`、锁定的 `radishlex_pinyin`、`editor` 上下文与隔离 SQLite。每例以同一词库起点对照未启用召回的个人化入口和启用入口。先读取首屏，按 PageDown 逐页检查至列表不再前进，再用 PageUp 逐页核对返回路径。每个可见目标另建等价词库，按显示位置执行一次选择，检查实际 commit、预编辑和学习计数。

| 固定样本 | 首选 | 前三 | 前五 | 首屏可见 | MRR@5 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 旧入口 | 7/14 | 10/14 | 10/14 | 10/14 | 0.607 |
| 修复前替换第五项 | 7/14 | 10/14 | 14/14 | 14/14 | 0.664 |
| 修复后追加第六项 | 7/14 | 10/14 | 10/14 | 14/14 | 0.607 |

| 输入码 | 对照页数 | 新增首屏目标 | 旧入口选取该目标 | 保留的第 5 项及选择结果 |
| --- | ---: | --- | --- | --- |
| `shiqiqingma` | 31 | 拾柒晴码 | 未找到整词 | 士气，分段 |
| `lanlvzhou` | 14 | 兰铝轴 | 未找到整词 | 兰，分段 |
| `boluonadeng` | 16 | 菠萝拿灯 | 未找到整词 | 波，分段 |
| `shi` | 29 | 室 | 翻一页后选择第 1 项 | 市，直接提交 |

四个新增目标都可零翻页、一次选择提交。「室」少翻一页，原第二页仍保留引擎提供的「室」。另外三条在旧入口未找到，不换算成节省的次数。四个原第五项都与旧入口相同，零翻页、一次选择。前三组只确认分段，未产生即时提交或学习。修复后在这四组中没有目标需要增加翻页或选择次数。

这些数据只描述固定样本。新增可见项来自面板容量变化，前五顺序保持不变。真实应用中的宽度、焦点、上屏耗时与输入收益按[实机复验](../runbooks/macos-inputmethodkit-development.md#受管版本输入准入)另行记录。

[build 41 在 TextEdit 的两组观察](../devlogs/2026-W50.md#2026-12-13-build-41-首屏六项与取消)使用四词合成库。开发者确认 `shi` 首屏有六项，第 5 项仍为「市」，第 6 项显示「室」，Esc 取消正常。两组均通过运行来源核验，未实际选词。旧入口的翻页次数仍取自上面的原生对照，实机节省次数待测。

[TextEdit 翻页实测](../devlogs/2026-W50.md#2026-12-13-build-41-翻页往返与取消)中，`shi` 首屏六项，第二、三页各五项，回到首屏恢复六项及「市」「室」的位置。Esc 取消后文稿为空。[合成客户端合同](../../platforms/macos-imk/Tests/input_context_contract.m)覆盖过期按钮拒绝提交，本次实机未触发旧按钮。

[两组数字选词](../devlogs/2026-W50.md#2026-12-13-build-41-数字选词与学习回读)中，开发者在首屏按 6 选「室」，下一组按 5 选「市」。每组零翻页、一次选择，只上屏对应的一个字，候选与预编辑消失。每组选择总数和对应词的 `editor` 频次各加一。第二组保留了第一组学习，复核了目标位置。未测旧入口的实机操作差值，不能从这两例推断首选率或上屏延迟。

## REV-05：删除与保留策略

[删除事务](../../crates/ime-userdb/src/store/learning.rs)保留 deleted 词条和 tombstone 身份、移除 ranker 权重并追加负反馈；不会同时清除既有 `selection_events`。降权或删除学习偏好也不保证基础 engine 再不提供同文候选。

当前合同解决防复活与显式恢复，不提供全部记录的物理擦除承诺。建议区分“删除学习偏好”“清除原始事件”“清除本地数据”的用户预期，明确 P1 保留期限、清除入口、备份影响及为防复活必须保留的最小信息。不得为了清理空间直接删除 tombstone。

关闭条件：经批准的保留与删除策略明确数据范围、默认值、恢复和同步影响，Manager 文案与实现一致，相应事务与旧状态回归通过。原始事件自动清理、物理擦除和新删除协议均未在本批实现。

## REV-06：工具链与验证覆盖

- [workspace](../../Cargo.toml)声明 `rust-version = 1.80`；锁定的 `base64ct 1.8.3` 依赖元数据要求 Rust 1.85，且该库出现在 [sync](../../crates/ime-sync/Cargo.toml)正常依赖中。这是声明不一致，本次未安装 Rust 1.80 重跑。
- 9 月审阅基线（已被下述分层工作流取代）。[PR workflow](../../.github/workflows/pr-check.yml)提供 baseline、Clippy、Flutter、Go race/vet；[Release workflow](../../.github/workflows/release-check.yml)仅安排文本与 repository baseline，未完整复用这些检查。
- [check-repo](../../scripts/check-repo.py)具有平台条件分支；Ubuntu 上通过不代表 macOS adapter 或 native product 已验证。当前没有从这两个 workflow 得到完整 MSRV、依赖安全和真实平台产物验证证据。

沿用现行分层，候选记录绑定提交、工具链、feature、平台和产物身份。MSRV 应根据实际依赖与支持范围决策，不直接把 1.85 当作全 workspace 已验证下限。

关闭条件：支持版本声明和实际最低版本构建一致，关键检查在相应层运行，发布候选能追溯实际平台产物及依赖版本。

2026-12-08，PR #15 已验证新的分层工作流。PR 与发布 tag 复用 Ubuntu 24.04 上的日常检查和 macOS Installer payload 作业；适用的本机 macOS 原生与恢复检查另行记录。MSRV 与依赖安全证据继续开放。[门禁分层](../runbooks/repository-validation.md#ci-触发与聚合) · [PR #15 候选记录](../devlogs/2026-W50.md#2026-12-08-pr-15-与分支同步)

## REV-07 至 REV-10：维护与产品决策

| 编号 | 依据与建议 | 关闭或决策所需结果 |
| --- | --- | --- |
| REV-07 | [ranker](../../crates/ime-ranker/Cargo.toml)依赖 userdb，传递包含 SQLite、sync、crypto；在相关改动时评估由窄摘要类型承载排序输入，不为此立即做全仓重构 | 依赖方向方案批准，转换与排序语义回归通过 |
| REV-08 | 基线中 `scripts/linux-product` 有 162 个 Python/Shell 文件、88,302 行，其中实现 60,472 行、测试 27,830 行；最近 100 个提交自 2026-08-26 起有 99 个以 Linux 为主题。统计只说明维护规模与主题分布，不代表工时或代码质量 | 分开列产品事务、验收环境与单次历史证据的职责；提出环境故障投入上限、切换条件及真实可复用部分，不创建通用框架占位，不清理冻结材料 |
| REV-09 | [Manager 弹窗](../../apps/radishlex-manager/lib/src/screens/dictionary/dictionary_dialogs.dart)暴露 tombstone、suppressed 等内部词，并要求输入导入路径；建议用户语言、文件选择、预览及错误恢复，技术字段归入诊断 | 完成主要任务的可用性方案、合成数据测试及适用人工验收；原生文件选择涉及的新依赖或权限另行评估 |
| REV-10 | 全平台统一发布会延后反馈；建议讨论稳定平台的小范围试用或提前用户研究，并澄清当前 LICENSE 下试用、自部署与贡献的授权路径 | 明确目标人群、反馈范围、许可与发布决策；现有平台顺序、统一发布政策、同步关闭态和许可证继续有效 |

## 日常输入与管理体验的后续计划

2026-12-22 将 [WowType 对标研究](../reference/wowtype-input-experience.md)中适用的评测和交互问题归入现有两项审阅。按 [current](../status/current.md#接下来的事项)进入对应工作时使用，保留既定实机复验、关闭条件和平台顺序。以下产出用于评估改进方向，不增加里程碑门禁。

### REV-04 日常输入对照

保留[原生 14 例和四组选择路径](#2026-12-13-首屏追加与分页对照)。扩充输入集时另列合成观察组，先固定正确全拼目标，再配对换位、邻键、多按、漏按、合法简拼与末尾未完成输入。覆盖同码竞争、现代词缺词、长句改尾、中英混输、标点、删除与重启。调参与留出样本分离。

- **交付逐例差异表。** 按[评测维度](../reference/wowtype-input-experience.md#怎样量出收益和误伤)做两组对照。先比较基础引擎与个人化，再从相同的合成词库起点比较关闭与开启显式召回。区分词表未收录、已查页未见、名次下降、翻页路径丢失。先记首个出现差异的输入前缀，再查最终名次和操作次数。
- **交付分段选择记录。** 先按[受管输入入口](../runbooks/macos-inputmethodkit-development.md#受管版本输入准入)核对分段与取消。扩展观察再分别记录整句、前段续选、退格改选、Esc 取消、隐私切换和旧快照。对照余码、应用正文、提交次数与学习增量。原生自动用例和真人观察分列，未验证的交互保持开放。
- **按证据决定改进层。** 先区分缺词、切分、重排和展示问题。发现原候选无法选回、重复提交或受限输入产生学习，单独登记回归，不用平均命中率抵消。若只发现少量名次波动，保留反例，暂缓改算法。

### REV-09 词库操作与偏好

既有导入、预览与错误提示优先。结合[词库管理研究](../reference/wowtype-input-experience.md#词库管理与输入偏好)，以合成词库梳理两条用户路径。

| 用户任务 | 设计与验证产出 |
| --- | --- |
| 导入前看懂变化，失败后能继续 | 对照文件检查、试运行、确认写入和刷新。按 Rust 摘要区分新增、更新、重复和删除跳过。分别设计取消、无效文件、写入失败和已写入但刷新失败的提示，核对批次与词条是否变化 |
| 只添加一个词并确认生效范围 | 评估复用现有添加接口。设计词语、输入码和可选读音的校验与回读，覆盖同文异码、受抑制、已删除、显式恢复。把保存结果和平台实际候选分开说明，不承诺首位 |

产出任务流程、失败恢复与合成验证清单，人工可用性和实际输入按平台分别取证。输入偏好只先列能力表，记录按键归属、配置生效条件、回读和冲突。涉及新依赖、词库、模型、FFI、隐私、系统快捷键或候选交互变更时另行评审。未获得实施授权前不修改这些边界。

## 本次审阅证据与后续维护

2026-09-05 在 `a5345b8` 执行：

```bash
cargo test --offline --locked -p radishlex-ime-runtime -p radishlex-ime-ranker
cargo test --offline --locked -p radishlex-ime-userdb --lib
./scripts/check-docs.sh
./scripts/check-text-files.sh
git diff --check
```

前两项共 96 项测试通过；文本与差异检查通过，文档检查对两份已有长文档给出预算警告。未执行完整 repository gate、Flutter/Go 全套、真实平台操作或密码协议全面审计。此处只记录审阅轮次，不替代后续文档整理或实现轮次的验证记录。

更新事项时保留原始证据及其观察范围，追加新的判断、批准与验证；不能仅因文档完成、普通测试通过或阶段曾退出就关闭风险。待决策建议不能自动生成真实系统或外部发布授权。
