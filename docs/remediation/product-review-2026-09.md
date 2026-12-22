---
maintenance: living
status: open
---

# 产品审阅与改进跟踪：2026-09

本文面向维护者与后续实现者，保存 2026-09-05 综合审阅的证据、风险、建议和关闭条件。源码基线为 `a5345b8`；审阅是文档与关键路径抽查，不是全面安全审计、真实系统验收或发布认证。当前执行顺位与现场停止线仍只读 [current](../status/current.md)。

初次登记只获文档整理授权。2026-09-08 项目所有者先批准隔离诊断与版本核验、REV-01 单一学习存储方案及 REV-02 Rust SQLite 依赖升级与回归，随后批准 macOS 候选准备和本机旧记录的精确保留式归档。2026-09-09 另行批准并完成 build 39 首次安装及固定路径 Manager 启动，随后由项目所有者手动添加/选择输入源，完成普通选词与同会话学习用例；隐私等其余输入矩阵和发布仍未完成。本专题不改写既有里程碑退出记录，不把历史证据扩展为未测能力。关闭事项必须关联修复提交、实际验证及剩余限制；全部处理后按文档规则退出日常阅读链。

## 总体判断

保留本地优先、成熟 engine adapter、Rust 业务真相源、原生平台薄壳和密文同步的主体方向。近期应优先验证“不学习、不丢输入、删除不复活”等核心承诺，补输入质量与性能证据，再收敛验收工具和日常管理体验。平台数量、代码行数和阶段退出记录不能单独代表用户可用性。

下表的优先级是审阅建议，尚不替代现有 M5 系统操作顺位。本文使用“首要、次要、后续”，避免与 P0–P3 数据分级混淆。

| 编号 | 建议优先级 | 事项 | 当前证据性质 | 状态 |
| --- | --- | --- | --- | --- |
| REV-01 | 首要 | Rime 自有学习与隐私控制 | 源码与隔离 native 存储/重启对照 | Linux `40-4` 已验 Rime 自有学习隔离、显式隐私开关和受保护路径。Firefox 密码框走键盘旁路，Qt 敏感框与 unknown 身份有重叠。其余平台与质量评测继续跟踪。[读取对照](../devlogs/2026-W49.md#密码未知应用与原生终端的读取对照) |
| REV-02 | 首要 | SQLite WAL-reset 修复版本 | bundled 升级、WAL/旧库回归与新 FFI 身份 | Rust 随包 SQLite 3.51.3。Linux `40-4` 已验会话、双端重开和相同 schema 冷启动后的六表一致性。macOS 升级与工具链事项仍开放。[双端重开](../devlogs/2026-W49.md#rev-02-双进程正常重开) · [冷启动](../devlogs/2026-W49.md#d-批冷启动与最终停机) |
| REV-03 | 次要 | 学习写入阻塞输入回调 | IME 热连接 10 ms，长锁组 `commit` 返回 P95 12.59 ms | 仓库回归及 IMK 合同通过，已确认 [TextEdit 普通选词会学习](../devlogs/2026-W50.md#2026-12-13-build-41-数字选词与学习回读)。普通与争锁上屏延迟待测。[修复验证](#2026-12-08-ime-热连接等待方案与验证) |
| REV-04 | 次要 | 新词召回与个人化实际收益 | 真实 Rime 的 14 个合成用例、四组同码选择与 AppKit 合同 | TextEdit [翻回首屏恢复六项](../devlogs/2026-W50.md#2026-12-13-build-41-翻页往返与取消)，[数字 6、5 各选中一次](../devlogs/2026-W50.md#2026-12-13-build-41-数字选词与学习回读)。分段、其他选词方式和布局边界待验。[首屏追加与分页对照](#2026-12-13-首屏追加与分页对照) |
| REV-05 | 次要 | 删词、事件保留与用户预期 | 删除事务和 Manager 文案 | 已验证删除后普通选词可产生本地事件，删除版本与零词频保持。事件保留策略和交互方案待定。[删除与再导入](../devlogs/2026-W49.md#删除时后的会话与再导入) |
| REV-06 | 次要 | MSRV、依赖与 CI 覆盖 | manifest、依赖元数据与 workflow | 待工具链和门禁方案 |
| REV-07 | 后续 | ranker 对持久化模块的依赖 | Cargo 依赖树 | 待相关改动时评估窄类型边界 |
| REV-08 | 后续 | Linux 验收环境维护成本 | 受跟踪文件统计与近期提交主题 | 待工具复用与环境投入评估 |
| REV-09 | 后续 | Manager 日常操作与反馈 | 页面源码抽查 | 待可用性方案与验收 |
| REV-10 | 后续 | 发布反馈节点与许可说明 | 路线图、LICENSE、产品定位 | 待产品决策，不改变发布停止线 |

## REV-01：Rime 自有学习与隐私控制

诊断时（修复前）的源码事实：

- [产品 schema](../../packaging/rime/data/radishlex_pinyin.schema.yaml) 使用 `script_translator`，并设置 `enable_user_dict: true`。
- [runtime](../../crates/ime-runtime/src/session.rs) 的 `LearningContext` 控制 RadishLex SQLite 摘要读取、选择记录和学习结果；引擎处理按键与候选提交仍独立发生。
- 在 [Rime session](../../crates/ime-engine-rime/src/session.rs) 与 [进程 runtime](../../crates/ime-engine-rime/src/runtime.rs) 中未发现把该策略传递到底层学习控制的实现；声明 `set_option` ABI 本身不是接线证据。
- [native 测试](../../crates/ime-ffi/tests/native_rime_behavior.rs) 的隐私选择断言检查学习 disposition 和 RadishLex `selection_events`，未由这些断言证明 Rime 自有学习存储不变。
- [librime 1.13.1 Memory](https://github.com/rime/librime/blob/1.13.1/src/rime/gear/memory.cc) 监听 commit 并调用学习；[ScriptTranslator](https://github.com/rime/librime/blob/1.13.1/src/rime/gear/script_translator.cc) 实现用户词典更新。上游源码用于核对行为，不复制实现。

判断：对仍经过引擎的隐私模式输入，存在未被统一策略覆盖的底层学习路径。SQLite 零增量不能推导整个输入法零学习，engine-only 顺序也不能自动解释为没有既有个人化影响。本次未操作真实输入法、未检查用户数据，也未实测证明泄露或落盘。

建议先以新的隔离目录、产品 schema 和合成输入验证普通、隐私、unknown/sensitive、切换和重启路径；同时检查 RadishLex 数据、Rime 用户词典、日志和候选行为。区分初始化元数据变化与包含输入内容的学习变化。不得复用冻结的 P04/R01B 现场。

当时待决策：由 RadishLex 独占学习，或将 Rime 学习完整纳入隐私、删除、恢复与 explain 合同。不能只假设某个 option 能同时关闭读取、写入和日志。

关闭条件：批准的方案覆盖所有输入衍生存储，native 正负向验证与重启观察通过，相关平台回归完成，历史证据仍按原观察范围保留。

### 2026-09-08：修复前隔离复现与方案讨论

从 `1496901` 的产品实现开始，新增 [native 诊断测试](../../crates/ime-ffi/tests/native_rime_privacy_probe.rs)，使用本机 librime 1.17.0、锁定产品 schema 和全新合成目录。执行方法、48 个独立进程与观察限制见 [隔离诊断 runbook](../runbooks/rime-privacy-probe.md)。结果如下：

| 场景 | 提交后 RadishLex selection_events | 新进程后 Rime 导出词条 | 结论 |
| --- | --- | --- | --- |
| normal | 1 | 1 | 两套存储均学习，正向对照成立 |
| privacy / unknown / secure / sensitive | 各 0 | 各 1 | FFI 返回 skipped_by_policy，但底层仍持久化合成选择 |
| normal→privacy / normal→unknown | 各 0 | 各 1 | 提交前收紧策略不能阻止 Rime 学习 |
| privacy→normal / unknown→normal | 各 1 | 各 1 | 提交时的宽松策略允许此前受限 composition 进入 RadishLex 学习 |
| 临时关闭 Rime user_dict：normal | 1 | 0，未创建 Rime userdb | RadishLex 普通学习仍可执行 |
| 临时关闭 Rime user_dict：privacy / unknown | 各 0 | 0，未创建 Rime userdb | 新库 A/B 中未观察到两套词条学习 |

各场景 baseline 和输入后 cancel 均无导出词条、无 SQLite selection_events。产品 schema 九项场景重开后，受策略阻断 RadishLex ranker 的候选仍由原首候选变为刚选过的第二候选；这把持久化学习与 Rime 读取影响关联起来。指定日志目录未匹配合成选择的 UTF-8 文本，只能保留这一窄观察结论。未操作系统输入法，secure 测试不代表真实系统密码已泄露。

建议下一实现批采用 **RadishLex 独占学习，Rime 提供基础候选**，并为 composition 保留“曾经过禁学上下文”的状态：在 privacy/unknown/secure/sensitive 中产生或继续处理的 composition，恢复普通模式后也不得学习；仍允许完成输入，状态只在对应 composition 完成或 reset 后释放。实现应同时检查按键自动 commit、候选选择、分段选择、schema/context 切换与失败路径，不能只补一个选择入口。

该方案会改变候选质量与数据读取合同，当时尚未批准：停用 Rime 用户词典意味着不再依赖它的历史自学词和新词召回；RadishLex 现有重排不会自动补足缺失候选。既有 Rime 用户数据默认保留，不自动清除、迁移或宣称已物理擦除。实现前需明确产品配置强制性、旧部署配置/缓存的处理，以及混合新旧版本时的兼容边界；临时关闭一个 YAML flag 不足以交付产品修复。新词召回实现如需扩展，仍按 REV-04 单独批准。

备选方案是把 Rime 学习完整纳入统一策略，并补读取、写入、删除、防复活、恢复和 explain 的跨存储合同。它可争取保留 Rime 自学收益，但涉及更大的双存储一致性与 adapter 边界，当前不建议仅靠某个 incognito option 局部修补。

批准后的验证须将当前诊断观察改为明确的隐私正负向断言，补既有词典读取与配置漂移、上下文双向切换、多 session、重启、分段/自动 commit、删除恢复、普通输入质量对照，并运行 Rust/native/全仓及适用平台回归。以上为修复前记录；当时 REV-01 开放，生产实现与产品 schema 尚未修改。

### 2026-09-08：批准后的仓库修复与隔离回归

项目所有者批准提交诊断后继续实现推荐方案，实现提交为 `40cd1bd`。实现为 **RadishLex 独占学习，Rime 基础候选**，没有增加依赖或 FFI ABI：

- 产品 user_dict 明确关闭，adapter 在 native session 创建前检查实际 default 与全部可选 schema；拒绝启学、缺失关闭项、namespaced/custom translator 等未审阅路径。公开 config handles 保留到显式 shutdown，覆盖同进程多 session、切 schema、零 session 间隙与文件替换。部署仅运行 installation/workspace 更新，不触发用户词典升级或 trash 清理。
- runtime 的 composition 策略只能收紧，受限输入返回普通后仍禁学；曾 engine-only 的输入也保持禁读摘要。分段、自动 commit 余串、同 schema、失败重试与直接 engine 修改不提前释放限制，确认 composition/input code 都为空后恢复下一次普通学习。
- 旧 Rime 学习文件保留，未迁移或物理擦除。基础词典候选仍可重排，旧自学词和新词召回收益已停用。普通 native smoke 覆盖分段、翻页、同库学习与删除恢复，以及受限分段/自动 commit 切回普通后禁学、下一次普通输入恢复学习；尚无大规模输入质量损失量化，REV-04 不因此关闭。

存储回归 12 场景 / 48 个独立进程通过：全程普通各一条 SQLite 学习，其他场景零条；空库没有 Rime userdb，三组预置高频合成旧词库逐文件字节不变，基础候选与空库及重启前一致。配置回归六场景 / 12 个进程通过，包含编译配置、用户 custom、未选中不安全 schema，以及真实缓存生命周期。指定日志未匹配合成选择 UTF-8，仅保留窄观察结论。命令、断言与限制见 [runbook](../runbooks/rime-privacy-probe.md)。

Rime 来源锁变化使当前 Linux 产品不再满足冻结 L6 pair 的同合同约束。冻结 JSON、载体与实机证据保持原样；仓库门禁检查冻结声明与拒绝漂移的回归，实际 `validate-contract` / `validate-target` 和构建入口继续拒绝当前新合同。不可把新构建与旧 source package 混配；任何新 pair、系统升级或旧数据现场部署都须另批明确。macOS 旧 build 38 也没有被替换或重新验收，旧进程仍可能沿用旧学习行为。

REV-01 **未整体关闭**：本批完成仓库实现、Rust/native 回归与全仓门禁；仍缺少两平台新构建的真实隐私路由/输入回归、更多 librime 环境及广泛质量评测。该隐私批未改变 SQLite；后续独立批准的升级见 REV-02。

## REV-02：SQLite WAL-reset 修复版本

初审时 [userdb manifest](../../crates/ime-userdb/Cargo.toml) 使用 bundled `rusqlite 0.32.1`，[Cargo.lock](../../Cargo.lock) 锁定 `libsqlite3-sys 0.30.1`，其 `sqlite3.h` 声明 `SQLITE_VERSION = 3.46.0`；2026-09-08 已按独立授权升级，当前结果见本节后文。源码版本不替代每个已冻结发布产物的版本取证。

[SQLite 官方 WAL-reset 说明](https://www.sqlite.org/wal.html#walresetbug)列出受影响范围、罕见并发条件及修复：3.51.3 及之后版本，另有 3.44.6、3.50.7 回补。RadishLex 的多连接 WAL 布局符合相关必要条件；没有在本次审阅中复现数据损坏。引用核对日期为 2026-09-05，执行前重新核验上游与所选版本。

建议核对 Rust 客户端、Go 服务端及产品内其他 SQLite 使用者各自的实际版本，不能以系统 `sqlite3` 版本替代 bundled library。依赖方案需单独批准，冻结载体不原位替换。

关闭条件：实际产物确认包含修复，依赖和 lockfile 变更可追溯，多连接写入/checkpoint、迁移、备份恢复及适用平台门禁通过。未命中罕见竞争的普通压力测试不能单独证明旧版本安全。

### 2026-09-08：版本核验与依赖候选

- 新增 Rust/Go opt-in 身份入口，命令见 [runbook](../runbooks/rime-privacy-probe.md#sqlite-运行时身份)。Rust userdb 测试查询实际链接 SQLite 为 **3.46.0**，source id 为 `2024-05-23 13:25:27 96c92aba00c8375bc32fafcdf12429c58bd8aabfcadab6683e35bbb9cdebf19e`；Go `modernc.org/sqlite v1.53.0` 的测试为 **3.53.2**，source id 为 `2026-06-03 19:12:13 d6e03d8c777cfa2d35e3b60d8ec3e0187f3e9f99d8e2ee9cac695fd6fcdf1a24`。
- 只读扫描 macOS `26.7.1-38` 的 InputMethod/Manager FFI 二进制，两者都含 `3.46.0` 与同一 SQLite source id。SHA-256 分别为 `d90ce52dca275fd88b2c90a9c4e2ef859f81f9a5768d732bb33f07253c797172`、`9f9117f417d34d0bba528149a0670fffda48859f585851a98060dc008f300ad7`。这是静态内嵌身份，未启动 bundle、未查询其中运行时、未修改冻结载体；Linux 制品与部署服务尚未取证。
- 当日重新核对 [SQLite WAL-reset 公告](https://www.sqlite.org/wal.html#walresetbug)，Rust 版本位于公告受影响范围；Go 测试版本已晚于修复版本。本轮没有执行损坏复现，不能因 Go 通过版本核验就宣称部署服务或所有数据库安全。
- 可审议的具体候选为上游 [rusqlite v0.39.0](https://github.com/rusqlite/rusqlite/blob/v0.39.0/Cargo.toml) 与其 `libsqlite3-sys 0.37.0`，该 tag 的 [bundled header](https://github.com/rusqlite/rusqlite/blob/v0.39.0/libsqlite3-sys/sqlite3/sqlite3.h) 固定 SQLite 3.51.3。该候选用于缩小方案范围，不代表已选择最新版本或已通过兼容验证。
- 下一依赖批建议只升级 Rust 客户端 SQLite 链，保留 bundled、backup 与 WAL 数据格式合同；批准后才解析依赖和更新 lockfile，核查 API/feature 差异及完整依赖图的 MSRV，并验证多连接 write/checkpoint、迁移、备份恢复和两平台新产物身份。若需要提高支持工具链版本，应联动 REV-06 明确批准；不改变 Go 依赖，不替换冻结包，不以系统 SQLite 代替 bundled，也不自维护 SQLite 补丁分叉。

### 2026-09-08：Rust 客户端升级与数据回归

- 依赖与测试本地提交为 `a03c69b`。userdb 和 runtime dev-dependency 同步升级至 `rusqlite 0.39.0`，锁定 `libsqlite3-sys 0.37.0` / SQLite **3.51.3**；保留 bundled、backup 和默认 statement cache。schema 9、WAL/NORMAL、5 秒 busy timeout、FFI ABI、同步协议及 Go 依赖均未改变，REV-03 的等待问题仍独立存在。
- 对照上游 0.33–0.39 release notes 核查 SQL tail 检查、整数转换、Name/backup API 与 feature 差异。现有调用无需源码适配，工作区 check 与 Clippy 通过。native 依赖变化限于 SQLite 链及 hashlink/hashbrown/foldhash；lockfile 新增的 wasm 条件依赖不进入当前原生构建，也不构成新增平台支持。
- MSRV 审核：新 native 传递依赖声明的最低版本不高于 1.65；rusqlite/sys 未声明固定 `rust-version`，上游 [MSRV 策略](https://github.com/rusqlite/rusqlite/blob/v0.39.0/README.md#minimum-supported-rust-version-msrv)只承诺发布时最新 stable。变更前原生依赖图已含要求 1.88 的 `time 0.3.53`，与根 1.80 声明不一致。本机 Rust 1.96.0 验证通过；未安装旧工具链、提高根声明或声称 1.80 通过，REV-06 仍开放。
- 新增三个写者 × 64 轮学习与三种 checkpoint 交错回归，核对 192 条事件、频次、词数与完整 integrity_check；固定读事务证明 reset 返回 busy、读视图不变、释放后可 truncate 并继续写入。这是回归与并发覆盖，不是上游罕见损坏的确定性复现。
- [旧 SQLite 合成 fixture](../../crates/ime-userdb/tests/fixtures/README.md)保留 3.46.0 原始文件字节；升级打开保持 schema 9，继续学习、删除后迟到选择不复活、备份内删除语义和显式恢复后重开均通过。既有旧 schema migration、损坏/未来 schema 拒绝、事务失败回滚与未 checkpoint WAL backup 测试通过。
- 常规身份测试查询 SQLite **3.51.3**，source id 为 `2026-03-13 10:38:09 737ae4a34738ffa0c3ff7f9bb18df914dd1cad163f28fd6b6e114a344fe6d618`。新 `aarch64-apple-darwin` release FFI（native-rime、apple-keychain）静态库 SHA-256 为 `2d1463a91f2d83e7af0ce12408117714575fa004a0bd8f2bbe81f61e5bbb7b93`，dylib 为 `d48528d478ab7b956728ce7ac984d474661db03cd03a82337b70051e4202f9c4`；两者包含新 source id。C probe 从该静态库链接 SQLite，查询同一版本/source id 并完成内存 SQL 和 mock FFI session 生命周期。没有给产品 ABI 新增版本查询入口，也没有调用真实 Keychain。
- SQLite 升级后 48 进程隐私存储与 12 进程有效配置回归通过；具体根、命令、产物身份和最终全仓门禁见 [当周记录](../devlogs/2026-W37.md)。Rust 身份最低版本断言已纳入常规测试，打印命令见 [runbook](../runbooks/rime-privacy-probe.md#sqlite-运行时身份)。

该依赖批未制作或替换 macOS app/DMG、Linux `.deb`，也未执行实机输入/安装事务；后续已批准的候选准备结果如下。REV-02 **未整体关闭**，旧 build 38 与冻结 L6 资产仍保持原身份。

### 2026-09-08：REV-01 / REV-02 macOS 联合候选准备

- 项目所有者批准先准备新 macOS 候选、固定工具链与实际产物身份，并编写后续实机矩阵。版本元数据提交 `5e9b0a8` 将单一产品 build 提升至 39，联动 Linux 版本投影；未生成 Linux 新包、替换冻结 pair 或改变安装合同。
- 完成 `26.7.1 (39)` 双组件和本地 community ad-hoc Installer。ProductManifest、双份 payload、ReleaseIdentity、资源/native 依赖与签名验证通过；双 FFI 包含 SQLite 3.51.3 新 source id，旧 source id 不存在。具体 hash、工具链与边界见[联合验收入口](../runbooks/macos-rev01-rev02-acceptance.md)。
- 最终包内 InputMethod FFI 七个独立合成场景通过：普通学习为一条，六类受限/往返场景为零，commit 保留且无 Rime 自有学习库；包内 Manager FFI smoke 通过。C 上下文注入不等于真实 macOS 隐私路由；此前 native 分段/重启证据不填充本候选实机矩阵。
- 完整仓库门禁、平台元数据与 L6 合同、Flutter analyze 与 99 项测试通过。旧 build 38 的 104 项树记录一致，Cargo/pub 锁与冻结 L6 声明不变。新增 smoke 只使用新建合成临时数据。
- 未安装或启动产品 GUI、未制作新 DMG、未操作系统输入法/Keychain/guest，也未发布。Installer 的历史升级源为空，下一步应先明确首次安装资格，不能直接执行 build 38 → 39 升级。两平台真实复验、Linux 新 pair/产物、输入质量与 REV-06 继续开放。

候选准备后，项目所有者选择本机现有账户测试。旧数据及历史 operation 已按精确授权整体归档，正式安装路径为空；现场与归档证据以[联合验收入口](../runbooks/macos-rev01-rev02-acceptance.md)为准。旧 receipt 与实际 data-root 的 device id 不一致，触发原因及长期身份合同仍待评估；归档没有修复或放宽生产校验。后续从[2026-09-09 明日事项](../devlogs/2026-W37.md#2026-09-09明日事项)继续，不自动导入旧库或沿用归档授权执行安装。

### 2026-09-09：build 39 首次安装与 Manager 启动

- 按项目所有者本次明确授权，在现有账户从重新核验的空正式路径执行本地 Installer 首次安装。`prepared` 与再次静止确认分别执行，receipt 到达 `first_install/completed`；双程序 tree、strict ad-hoc identity、版本与无 quarantine 通过。
- Manager 从固定用户域路径启动，界面显示空词库与 `local_only`，新 userdb 为 `0600`；新 data-root identity 与 receipt 一致。旧资料未导入，原 device id 差异的长期处理仍未解决。具体身份、观察范围与证据见[联合验收入口](../runbooks/macos-rev01-rev02-acceptance.md#本机首次安装与-manager-启动2026-09-09)。
- 这只补齐本候选首次安装和 Manager 启动证据。InputMethod 尚未运行，隐私系统路由、真实输入/学习、删除恢复、重启及质量矩阵仍待执行；REV-01/REV-02 不因此关闭，Linux 新产物/pair 与其他开放项保持原范围。

### 2026-09-09：普通选词与同会话学习

项目所有者完成 TextEdit `shi → 时` 两次选择，反馈候选由 2 升至 1、提交正确且未感到卡顿。只读核对首轮 selection/term/ranker 各增 1，第二轮仅 selection 增 1，精确 `editor` frequency 从 1 增至 2；未发现 Rime 自有 userdb。固定路径 InputMethod 已运行，安装与数据身份不变。该组只覆盖普通选择和同会话候选变化，不替代隐私路由、重启、独立排序对照、输入质量或竞争延迟测试；REV-01/REV-02 继续开放。明细见[联合验收入口](../runbooks/macos-rev01-rev02-acceptance.md#普通输入与同会话学习2026-09-09)。

### 2026-09-09：全程隐私输入与普通恢复观察

Manager 隐私草案首次尚未保存时前置检查未通过；项目所有者保存后，平台 API 与设置文件均为 true。新的 TextEdit `shi → 时` composition 提交正确，全库聚合、目标频次与时间戳零变化，Rime 自有 userdb 为零；该全程隐私用例通过。关闭并保存后平台键为显式 false，目标频次 2→3；同区间全库 selection 增 3，项目所有者随后确认另有 RadishLex 输入，未索取或读取其内容。该区间保留目标词恢复学习结论，不当作单次全库精确用例，不再将额外增量列作未知缺陷。未提交 composition 中途双向切换及其余矩阵仍待执行，REV-01/REV-02 继续开放。具体边界见[联合验收入口](../runbooks/macos-rev01-rev02-acceptance.md#隐私模式与恢复普通学习2026-09-09)。

### 2026-09-09：composition 切换部分执行与上下文差异

项目所有者批准后台隐私控制和新 TextEdit 文稿合成按键。第一组隐私→普通在同一 marked `shi` 保留后提交“时”，全部聚合和固定合成身份零变化；随后新普通输入提交正确且选择事件增 1，却新增 `code` frequency=1，原 `editor` frequency=3 不变。执行者按停止线暂停，后两组未开始；隐私键已恢复 false、临时基线已消费、数据身份未漂移，输入源仍选中且进程运行。该组保留零学习与普通一次学习观察，但不作为 TextEdit 上下文路由完整通过，证据见[联合验收入口](../runbooks/macos-rev01-rev02-acceptance.md#未提交-composition-切换2026-09-09-部分执行后暂停)。

当时源码确认 build 39 控制器忽略 `sender`，按最前台应用分类；`code` 唯一映射为 Codex，与本次差异一致。尚未确定激活时点，也未实测真实敏感应用受影响。当时建议以公开 IMK 输入客户端 bundle identity 作为来源，缺失/无效时 unknown 禁学，不借最前台已知应用放宽；保留 secure/private/sensitive 与 composition 锁定策略。项目所有者随后批准仓库修复及回归，结果如下。

### 2026-09-09：输入客户端身份仓库修复

`6a55782` 已将应用分类来源改为当前 IMK client 的 `bundleIdentifier`；缺失/无效或查询异常保持 unknown，固定异常日志不包含 App ID 或异常正文。九类身份、五条提交路径、独立隐私/secure 信号、策略往返及更新失败合同通过；既有 native 12 场景 / 48 进程存储回归与完整仓库门禁通过。控制器合同记录 bridge 入参和调用顺序，native 回归验证 Rust 持久化，二者不合并宣称真实 IMK 路由通过。ABI/schema、应用允许表和 runtime 策略不变。已安装 build 39 与原候选仍是修复前版本；新候选、安装后实测及剩余矩阵未执行，REV-01/REV-02 继续开放，详情见[联合验收入口](../runbooks/macos-rev01-rev02-acceptance.md#客户端身份来源修复2026-09-09)。

### 2026-09-09：build 40 双组件与受控 Installer 完成

版本提交 `1636acf` 后已装配 build 40 双组件，二进制确认包含客户端身份修复且不含 contract 注入入口；包内 InputMethod 七场景与 Manager FFI smoke 通过，ABI/schema、双 FFI 与 Rime 来源不变。项目所有者随后明确批准以原 build 39 为本次 39→40 唯一受控本地升级源，Installer 已封装完成；最终双 payload、sealed requirements、source/target strict identity 和最终包内七场景通过，原载体与锁文件保持不变。已安装组件仍为 build 39；真实静止、升级与新版本定向输入复验尚待授权。本地候选例外不追认为历史正式发布，构建或合成测试不关闭 REV-01/REV-02。完整身份、动作及停止条件见[联合验收入口](../runbooks/macos-rev01-rev02-acceptance.md#build-40-installer-封装完成2026-09-09)。

### 2026-09-09：真实升级停在数据候选验证之后

项目所有者批准正常 39→40 升级及定向输入后，operation `aad9cf8a…a706` 已替换双程序，但外层停在 `data_coordinating`、数据停在 `candidate_verified`；一次继续后 receipt 未再推进，UI 仍显示 `error=none`。已暂停并冻结现场：固定原库 inode 和 WAL/SHM 保留，数据未切换，原 build 39 双程序备份身份已核实。源码表明 sidecar 会阻断切换，同时 bridge 的失败分支可丢弃执行错误并返回旧进度；具体生产错误枚举未被暴露，尚未证明唯一失败点。既有合成 sidecar 拒绝合同通过，但不能替代合法 WAL 残留全路径回归。新版本启动、TextEdit 分类及三组隐私切换均未开始，REV-01/REV-02 仍不关闭。仓库修复/隔离回归与真实现场恢复须按[冻结入口](../runbooks/macos-rev01-rev02-acceptance.md#build-3940-实机升级暂停2026-09-09)另行明确边界。

### 2026-09-09：错误呈现修复与合法 WAL 隔离诊断

随后获准的仓库修复已将执行失败投影为显式 blocked/refresh，并保留实际 receipt 进度；bridge、原生 UI 和完整仓库门禁通过。五项新隔离场景使用真实 SQLite WAL，确认未 checkpoint WAL 与正常关闭后只读快照重建的 sidecar 均阻断当前 standalone 切换；合成程序/平台 port 下，显式切换前中止可恢复 source 程序并保留原 DB/WAL、学习和 tombstone。随后另行批准的生产恢复入口已实现，八项恢复父测试、原生 Installer 门禁与真实 39/40 payload 副本隔离资格通过，独立载体已准备并核验。项目所有者随后单独确认实际恢复，同一 operation 已到外层 rolled_back / 数据 aborted_preserved，source 39 双程序原 inode 与完整身份恢复，原 DB/WAL/受控数据保留，target 40 留在 staging；只读 startup 正反例通过，双组件未启动。截至该次实机恢复，长期 WAL 源库准备仍未实现；后续仓库进展见下节，历史详情见 [WAL 升级与恢复方案](macos-wal-upgrade-recovery-2026-09.md)。这不改变 SQLite 依赖，也不关闭 REV-01/REV-02 或补齐新版本输入验收。

### 2026-09-15：WAL 源库准备仓库推进

按已批准方案实现源库维护原语、版本化准备记录及持久化、至 `source_prepared` 的 SQLite 编排和受限单库 journal 恢复；各批完整仓库门禁通过。新事务接续、终态封存、真实产品接线与独立程序副本资格尚未闭合，今天没有实机操作或新输入证据，REV-01/REV-02 保持开放。实现分段见[准备设计](macos-wal-source-preparation-design.md#实施分段与验收矩阵)，当日提交复盘见[本周周志](../devlogs/2026-W38.md#2026-09-15收尾复盘)。

### 2026-09-25：旧事务材料保留接续

B 段新增旧终态 inventory 的实物核验与持久封存、准备前前驱复验和逐槽保留接续，核心可到达 `previous_archived`，准备 marker 仍保持启动阻断。截至该批，新 v1 handoff、明确中止、终态封存和真实产品接线尚未完成；本批无实机或输入证据，REV-01/REV-02 仍开放。测试、工具链限制和后续顺位见[本周记录](../devlogs/2026-W39.md)。

### 2026-09-25 收尾：准备接续与取消源库收尾

后续提交已实现新 v1 handoff、三类真实数据终态的保留封存与 v1 释放索引、已释放前驱的连续准备，以及独立取消请求和源库收尾。双层 v1 均不能编码主动取消；补充设计已获确认，取消源库 `source_ready` 保留启动阻断，材料封存、outer 兼容恢复、v2 生命周期索引和最终释放尚未完成。今天最终代码完整仓库门禁通过，资格仍限于真实 SQLite/私有文件与合成产品 port；真实 outer 接线、旧程序副本、WAL/pager 内部断电及实机输入复验继续开放，REV-01/REV-02 不关闭。提交复盘及明日事项见[本周周志](../devlogs/2026-W39.md#2026-09-25收尾复盘)。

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

关闭前须固定输入集及规模，比较基础引擎与个人化后的 Top-1/Top-3/MRR、选词次数、改善和误伤，并记录冷启动、持续输入、并发管理下的延迟。[实机验收](../runbooks/macos-inputmethodkit-development.md#rev-03-与-rev-04-实机复验)独立记录真实应用行为。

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

这些数据只描述固定样本。新增可见项来自面板容量变化，前五顺序保持不变。真实应用中的宽度、焦点、上屏耗时与输入收益按[实机复验](../runbooks/macos-inputmethodkit-development.md#rev-03-与-rev-04-实机复验)另行记录。

[build 41 在 TextEdit 的两组观察](../devlogs/2026-W50.md#2026-12-13-build-41-首屏六项与取消)使用四词合成库。开发者确认 `shi` 首屏有六项，第 5 项仍为「市」，第 6 项显示「室」，Esc 取消正常。两组均通过运行来源核验，未实际选词。旧入口的翻页次数仍取自上面的原生对照，实机节省次数待测。

[TextEdit 翻页实测](../devlogs/2026-W50.md#2026-12-13-build-41-翻页往返与取消)中，`shi` 首屏六项，第二、三页各五项，回到首屏恢复六项及「市」「室」的位置。Esc 取消后文稿为空。[合成客户端合同](../../platforms/macos-imk/Tests/input_context_contract.m)覆盖过期按钮拒绝提交，本次实机未触发旧按钮。

[两组数字选词](../devlogs/2026-W50.md#2026-12-13-build-41-数字选词与学习回读)中，开发者在首屏按 6 选「室」，下一组按 5 选「市」。每组零翻页、一次选择，只上屏对应的一个字，候选与预编辑消失。每组选择总数和对应词的 `editor` 频次各加一。第二组保留了第一组学习，复核了目标位置。未测旧入口的实机操作差值，不能从这两例推断首选率或上屏延迟。

## REV-05：删除与保留策略

[删除事务](../../crates/ime-userdb/src/store/learning.rs)保留 deleted 词条和 tombstone 身份、移除 ranker 权重并追加负反馈；不会同时清除既有 `selection_events`。降权或删除学习偏好也不保证基础 engine 再不提供同文候选。

当前合同解决防复活与显式恢复，不提供全部记录的物理擦除承诺。建议区分“删除学习偏好”“清除原始事件”“清除本地数据”的用户预期，明确 P1 保留期限、清除入口、备份影响及为防复活必须保留的最小信息。不得为了清理空间直接删除 tombstone。

关闭条件：经批准的保留与删除策略明确数据范围、默认值、恢复和同步影响，Manager 文案与实现一致，相应事务与旧状态回归通过。原始事件自动清理、物理擦除和新删除协议均未在本批实现。

## REV-06：工具链与验证覆盖

- [workspace](../../Cargo.toml)声明 `rust-version = 1.80`；锁定的 `base64ct 1.8.3` 依赖元数据要求 Rust 1.85，且该库出现在 [sync](../../crates/ime-sync/Cargo.toml)正常依赖中。这是声明不一致，本次未安装 Rust 1.80 重跑。
- [PR workflow](../../.github/workflows/pr-check.yml)提供 baseline、Clippy、Flutter、Go race/vet；[Release workflow](../../.github/workflows/release-check.yml)仅安排文本与 repository baseline，未完整复用这些检查。
- [check-repo](../../scripts/check-repo.py)具有平台条件分支；Ubuntu 上通过不代表 macOS adapter 或 native product 已验证。当前没有从这两个 workflow 得到完整 MSRV、依赖安全和真实平台产物验证证据。

建议形成日常、集成、候选产物三层检查映射，绑定提交、工具链、feature、平台和产物身份；保留本地 `dev` 工作方式，但使阶段证据可独立复验。MSRV 应根据实际依赖与支持范围决策，不直接把 1.85 当作全 workspace 已验证下限。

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
- **交付分段选择记录。** 先按[原实机入口](../runbooks/macos-inputmethodkit-development.md#rev-03-与-rev-04-实机复验)核对分段与取消。扩展观察再分别记录整句、前段续选、退格改选、Esc 取消、隐私切换和旧快照。对照余码、应用正文、提交次数与学习增量。原生自动用例和真人观察分列，未验证的交互保持开放。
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
