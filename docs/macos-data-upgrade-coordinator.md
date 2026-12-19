# macOS 数据升级协调器边界

本文定义 RadishLex M4-P02 在 `application-support-v1` 布局内的数据升级协调器、SQLite migration、产品双端验证、receipt 和失败恢复边界。读者是 `ime-userdb`、macOS Manager、InputMethodKit、产品装配与后续安装载体的维护者。本文不包含真实用户目录操作步骤、安装器选型、Apple 签名凭据、公证流程或历史命令流水；真实安装与发布仍属于 M4-P03。

## 目标与停止线

M4-P02 要证明程序升级不会把用户数据置于只有新版本能打开、旧版本又无法恢复的中间状态。首个发布候选继续使用：

```text
~/Library/Application Support/RadishLex/
  userdb.sqlite3
  userdb.sqlite3-wal
  userdb.sqlite3-shm
  manager-settings.json
  Rime/
```

本批只处理同一 Application Support 容器内的程序版本与 userdb schema 升级，不迁入 App Group，不改变真实用户同步 gate，也不把安装器变成数据库 migration 真相源。

在进程静止、安全快照、隔离 migration、双端验证、原子切换和失败回滚全部形成可复验证据前：

- 不得对真实原库原地执行升级；
- 不得用空数据库、默认 settings、fixture 或静默重建掩盖失败；
- 不得逐个复制活动 SQLite 的主库、WAL 和 SHM 后声称得到一致快照；
- 不得删除原库、备份或 receipt 来解除失败状态；
- 不得把一次成功 migration 称为产品升级闭环。

## 参与者与职责

### 产品升级协调层

协调层负责编排升级，不解释词条、学习事件、同步对象或 settings 业务字段：

- 解析固定 `application-support-v1` 路径和固定文件槽位；
- 拒绝 symlink、非普通文件、异常 owner/mode/link count 和未知 SQLite sidecar；
- 取得 Manager 与 InputMethod 不再持有数据库连接的静止证明；
- 创建 SQLite 一致快照和 settings 保留副本；
- 只在隔离候选副本上请求 `ime-userdb` migration；
- 调度新版本 Manager 与 InputMethod validation host 分别打开候选数据；
- 持久化版本化 receipt，执行原子切换、切换后验证和失败回滚；
- 在重启后依据 receipt 与固定对象身份继续或停止，不猜测现场归属。

协调层不进入输入热路径，不负责停止任意进程，不接受调用方自定义数据路径，也不读取用户表正文决定升级行为。

首个实现使用独立 `ime-product-upgrade` Rust crate 保存平台无关的状态机、receipt schema 和恢复判断。`platforms/macos-product/UpgradePreflightHost` 负责固定数据根、可用容量、双 bundle 运行状态与受控文件打开句柄的只读适配；这避免把平台调用塞入 `forbid(unsafe_code)` 的核心，也避免把产品升级状态塞入 `ime-userdb`、Flutter UI 或 InputMethodKit 薄壳。crate API 与副作用见 [ime-product-upgrade 组件说明](../crates/ime-product-upgrade/README.md)，macOS executable 的固定输入、输出和门禁见 [产品升级宿主说明](../platforms/macos-product/README.md)。

### `ime-userdb`

`ime-userdb` 继续是 SQLite schema、事务 migration 与数据库结构校验的唯一真相源。既有产品链使用以下四类能力：

1. `inspect_file`：以只读方式读取 schema 并执行完整性检查，不创建数据库、不配置 WAL、不收紧权限、不执行 migration；
2. `estimate_snapshot` / `create_consistent_snapshot`：在只读事务中估算 logical bytes，并通过 SQLite backup API 把 WAL 可见内容复制到调用方已创建的独立空文件，不迁移源或目标；
3. `migrate_and_validate`：对调用方已经证明为隔离候选的文件执行现有事务 migration，随后验证目标 schema 与完整性，并把候选收敛为不带 WAL/SHM/journal 的单文件 `DELETE` journal 状态；
4. `open_read_only_current`：只接受当前 schema，以 read-only/query-only connection 支持 Manager 查询、personalized runtime 候选信号和协调核心最终复验，不创建文件、不配置 WAL、不 migration 或 chmod。

`ime-userdb` 不负责证明候选是否真的隔离，不停止进程，不生成产品 receipt，也不切换 Application Support 文件。

现有运行时 `UserDb::open` 仍可以为正常产品连接执行 migration。升级协调器不能用该入口检查原库，因为它会改变现场。

### 新升级的源库维护原语

已批准的 [WAL 准备与接续方案](remediation/macos-wal-source-preparation-design.md)已实现以下仓库原语，并由专用 Executor 任务连接准备与 handoff；初始接续准入、同锁执行/进展态恢复及接续 Bridge action `10` 已接线，新准备/取消 dispatch 和独立旧程序资格仍未完成，不改变冻结活动事务：

- `UserDb::verify_maintenance_snapshot` 在只读事务中比较源库与独立 standalone 保护快照。比较受支持的表和索引定义、数据库属性、所有表的 rowid 与逐列 storage class/值，保留重复记录和 sequence 语义；未知表、视图、trigger、未支持的隐藏列或 WITHOUT ROWID 表失败关闭。不向协调层输出行内容。
- `UserDb::prepare_source_for_upgrade` 在调用方已持久化意图、证明静止并验证文件 family 后，使用不含 CREATE 且带 NOFOLLOW 的连接，完整 truncate WAL、转为 DELETE、显式检查关闭、复验内容等价及零 sidecar；不调用普通 `UserDb::open` 或 migration。错误只返回固定分类，物理文件可能已变化，错误不表示回滚。
- `UserDb::verify_prepared_source` 只读复核已准备结果：必须为 DELETE、零 sidecar、相同 schema 和与保护快照全量等价；不能把“打开前没有 sidecar”的持久 WAL 库视为已准备。
- snapshot 估算与复制的成功返回也检查连接显式关闭。普通维护 API 继续拒绝已有 journal。独立 `qualify_maintenance_journal` 只读检查受限单库日志与保护快照，不通过 SQLite 打开源库；协调层持久化恢复身份后才调用 `recover_maintenance_journal`，由 SQLite 加锁和重放，随后验证全量等价并完成原准备原语。不能以这些原语单独证明所有 crash 已恢复。

准备记录的版本化类型由 `ime-product-upgrade::PreparationReceipt` 提供，绑定不同的前一 outer/data operation、产品摘要、root/state identity、初始源 family、保护快照、准备后源 identity 和 v1 handoff。已记录证据只能保留并单步追加；格式/字段/身份不符、跳阶段或跨 operation 替换均拒绝。此类型本身没有文件写入或系统操作权限。

`PreparationJournalStore` 的 journal 读写层复用原状态目录 inode 与 inner guard，支持严格 canonical 写入、重载和单步比较替换。rename 后未确认目录 fsync 的同字节重放必须重新同步文件和目录；未完成的临时对象保留并阻断，不自动认领。原 v1 reader/startup 白名单不变，准备 marker 仍阻止业务初始化；单独持久化记录不认证其产品、DB family 或历史 artifact。

专用 `prepare_userdb_source` 编排已经串接保护快照、持久维护意图、SQLite 准备及 `source_prepared` 复核；固定路径与实际文件的 owner/mode/link/device/inode/length/SHA-256 由核心检查。快照读取阶段允许受限 SHM/零长 WAL 辅助变化，原主库和既有 WAL 内容不变；进入维护窗口后仍要求同一主 inode、保护快照和全量逻辑内容一致。文件/目录 fsync、rename、记录回读及后置静止缺一不可；无证明 snapshot 残留或不满足下述资格的 journal 阻断，不自动清理或用快照覆盖源库。

快照及维护前 fresh 容量预算为 `6 * max(logical_bytes, source_main_bytes) + settings_bytes + 64 MiB`，覆盖原三份工作余量、准备快照、源库增长和 journal，使用 checked arithmetic。`SourcePreparationPort` 的真实产品实现必须持有 outer guard，逐 checkpoint 复验同一 `prepared` outer、两代受控产品、旧 receipt/inventory 和静止状态；`MacOsPreparationHasher` 只提供现有 SHA-256 实现，不替代上述授权。新准备与取消 Executor 已按专用任务入口接线，后续执行和终态封存已由专用接续任务连接；下述 handoff、终态释放和取消源库收尾已实现核心编排，不能以 `source_prepared` 或单独 journal `handoff_ready` 声称产品交接完成。

#### 旧事务 inventory 与保留接续

新 reservation 前，产品入口用 `stage_previous_inventory` 核验旧 canonical receipt 和私有 artifact，分别绑定前一 outer/data operation；只接受首次无前驱或 `completed` / `aborted_preserved` / `rolled_back`，旧非终态、manual recovery、重复 ID、错误前驱、未知或无证明对象失败关闭。需要新建清单时，先在按新操作号隔离的私有目录写入 `inventory.json`。首次准备记录耐久后再独占发布到旧数据操作的历史目录；准备记录在首次持久化前绑定 inventory 文件身份，此后不可改认。每个准备 checkpoint 在 SQLite 写入前也核验这一实物关系，合成产品 port 不能免除核心检查。

`archive_previous_upgrade` 保持活动状态目录与 inner guard，逐项把旧 receipt 和实际仍在私有槽的 snapshot/candidate/backup/settings 移入历史 `data/`；每项先同步文件，rename 后按目标目录、源目录顺序 fsync，再持久化不可回退的 `archived_slots`。运行中的 DB/settings/Rime 不在清单内；正常学习造成的活动库长度/内容变化不按旧 receipt 否定，本次源库仍须符合 fresh 准备证据。

只有精确的两槽互斥位置和有序移动前缀可以重放；最多一个移动可领先其持久位置证明，重放必须补做同步。冲突、缺失、inode/owner/mode/link/hash 漂移、未知对象和无证明临时记录保留并阻断。初始化产生的已有私有 operation 不认领；仅空共享父目录可重新核验并同步。首次无 data receipt 且无历史目录可用显式空清单；已释放历史前驱通过下述固定索引核验，缺少明确前驱时仍拒绝扫描猜测。

原 v1 data receipt 编码与普通 reader 不变；新增准备字段只在使用时编码，旧严格准备 reader 拒绝它们。归档核心推进至 `previous_archived` 时，marker 和准备快照仍留在活动目录，之后必须经过独立 handoff。新准备 Executor 在 reservation 前独占暂存前一 outer canonical 字节，并以可选 `previous_install_evidence` 固定其文件和目录身份；该证据不能在持久替换中追加、移除或改认。准备和取消任务均连续持有真实双 guard，终态封存已连接同锁产品执行，独立旧程序资格及实机验收仍未完成；仓库接线不能授权对冻结真实目录执行升级。

#### 新 v1 handoff 与准备证明封存

`handoff_userdb_source` 已实现从 `previous_archived` 到新 v1 `preflighted` 的受控交接，调用方须明确预期新 operation 并持有原 guard。新回执取准备后 DB 身份、已绑定 release/schema、当前可选 settings/Rime，数据前驱不与 outer 前驱混用。先在新 operation 历史固定 `receipt.json` 创建并同步回执，于准备记录追加 `handoff_intent`，绑定 canonical 回执、文件 inode/metadata/hash、两层目录和 settings 身份，才允许移入活动槽；已有未知目标保留阻断。

新 v1 活动回执完成两侧目录同步与精确回读后记录 `handoff_ready`，再移动保护快照，最后将 marker 封存为 `preparation.json`。每个检查点复验授权、guard、旧材料、源库/快照等价、settings/Rime 和唯一槽位关系；同字节 inode 替换仍拒绝。完成交接后重放也重新同步 data receipt 及两侧父目录，再同步快照/proof；阶段可见不能替代持久化重验。已绑定中断位置支持 fresh guard 下精确重放，不重复维护、不另开 ID、不改写证明；未知或未绑定对象保持阻断。成功返回原 guard 可用的 v1 store，后续 migration snapshot 与保护快照独立；marker 移出后普通 reader 可读回执，但非终态 gate 仍阻断。真实文件/SQLite、合成观察和子进程重载测试不等于真实双产品升级资格。

`inspect_maintenance` 对中间位置执行物理核验，交接完成后返回 `PreparationHandedOff`；`rebind_handed_off_upgrade` / 产品 `rebind_prepared_upgrade` 核验封存历史与现有 v1 的完整绑定及合法进展，不打开 SQLite、不补同步或授权执行。产品初始接续另走 `authorize_prepared_continuation` / `admit_prepared_continuation`，仅接受 outer `prepared` / data `preflighted`，持双锁重验本次授权、实际程序、静止、交接持久化与源库/快照等价。准入成功不推进状态；实际接续通过同锁任务完成程序/data/终态，进展态重取精确授权，活动 v1 补同步而不改 receipt inode，封存态用 `inspect_terminal_release` 核验移动位置；只读 `PreparationTerminalRelease` 观察不授予执行权。详细接口与动作开放条件见 [Installer 边界](macos-installer-app-boundary.md#专用接续准入与待开放动作合同)。

#### 终态封存、外层确认与释放索引

`TerminalReleaseStore` 已实现刚完成的三类合法 v1 数据终态的保留封存，当前 outer/data ID 必须相同，manual recovery、非终态、错误安装 release/product、sidecar 或身份漂移均拒绝。初始化还核验既有 handoff canonical 证明、两层历史目录及保护快照，或走无准备证明的独立 v1 终态路径；不认领未知 operation/data 目录。完整 inventory 内嵌于严格 canonical、最大 256 KiB 的终态释放记录；新意图使用 `radishlex-terminal-release-v2`，已有 v1 意图/历史保持原格式，外层批准和真实产品验证仍由 port 负责。

`prepare_terminal_release` 在 outer 非终态下持久化意图，逐个把 receipt/snapshot/candidate/backup/settings 私有槽移入历史 `data/`，保留 inode/字节/权限，逐项同步并追加进度。准备证据、运行 DB/settings/Rime 保持；原状态目录和 guard 不换对象。归档完整后记录 `release_ready`，以最终证明摘要原子发布 `latest-release.json`，旧索引的值和身份留在意图内；任何无法证明的临时对象或冲突保留阻断。

只有 `finish_terminal_release` 的每个检查点都证明外层已针对同一完整 release 证明和实际安装版本落到匹配终态，才最后移走 marker 并回读空活动 v1 槽。普通 reader 的白名单保持，因此 marker 期间继续拒绝；合成资格覆盖 marker 移出后 `AllowedNoUpgradeState` 和正常 WAL 学习/删除，不等于真实产品启动资格。无 proof 的索引、错误外层终态或不同证明均不得解除阻断。

`load_latest_release` 为后续生命周期提供只读定位和历史材料核验，不授予 startup 或 mutation 权限；已释放后的运行数据允许正常变化。取消由独立完整证明和 `load_latest_lifecycle` 的类型化结果承接；`load_latest_release` 对取消类型拒绝，不能伪造 data receipt。outer/Executor 的同锁终态接线已完成，独立真实程序资格仍开放。不得用该入口搬移被冻结的 source 39 事务。

历史核验沿证明内绑定的 `previous_index` 迭代至链首，每代检查对应版本的严格格式、证明/目录/私有材料/准备证据及实际 data 前驱、source release 连续性；重复 operation、缺失或漂移失败关闭。保存的旧索引须与其 canonical 字节长度和摘要一致，已绑定的准备证据还须匹配原索引及前代证明身份。旧索引被原子替换后不要求其 inode 仍位于当前索引槽，不制造历史索引副本。查询完成前复验当前索引身份；准备接续及终态释放的初始化、记录写入、索引发布和 marker 协调回调前后都复验祖先链。此核验不重写 v1 历史，也不检查已经恢复正常使用的旧运行库 hash。

v2 索引使用 `radishlex-latest-release-v2`，显式包含 `operation_id`、`legacy_outer_operation_id`、可空类型的 `data_operation_id` 和带 `kind` / `sha256` 的 `proof`，同时保留 installed release 与 data root。真实终态的 `terminal_release` 仍要求三个 ID 相同且 data 非空；`preparation_cancellation` 则绑定独立完整取消证明，legacy outer 保持旧事务，data 可为空。v2 可绑定原 v1 或 v2 前驱，v1 证明不能绑定 v2 前驱；索引和最终证明必须同版本、同类型、同摘要。首次 v2 的空索引须以当前 operation 及明确绑定的旧未释放 inventory 证明，已有不相关历史或丢失索引拒绝；旧 inventory 的原件及实物继续核验。v1→v2→v2 新准备/真实终态释放保持三类 v1 数据终态合同和原持久化顺序。

#### 已释放前驱的连续准备

活动 v1 槽为空时，新 reservation 可通过明确 data 前驱（取消类型允许显式空）读取最新 lifecycle 索引及其完整证明；必须保留真实 outer/data 两条前驱，不能从目录扫描或旧 target 猜测当前产品。`capture_previous_inventory` 返回已封存 inventory 的只读投影，`previous_inventory_identity` 为 release 证明身份，`release_index_identity` 为索引身份；以 `bind_released_predecessor` 在首次持久化前同时固定，不再向旧历史写 `inventory.json`。

新增可选 `previous_release_index_identity` 不改变无字段编码或旧 v1 合同；旧严格准备 reader 拒绝新字段。新准备每个 checkpoint 核验索引和证明的 inode/metadata/hash、目录、私有材料、安装 release/product 与显式 data 前驱；源库从当前 family 新建保护快照，保留正常学习及 tombstone。错误前驱、索引漂移、无证明的新 operation 目录或活动 v1 残留在 SQLite 写入前拒绝。

已释放的旧槽从不再归档，`archived_slots` 必须为空；核心核验后推进 `previous_archived`，后续按既有 handoff 意图接入新 v1。重复调用须按当前阶段路由：`previous_archived` 直接继续 handoff，不能重新归档已有新回执。连续多次准备/释放及检查点重载已纳入合成资格，仍不代表真实 outer finalization、旧 source 程序副本或实机升级通过。

#### 准备取消请求、源库收尾与普通入口阻断

已批准的[取消兼容补充设计](remediation/macos-preparation-cancellation-compatibility.md)先以 `PreparationCancellationStore` 持久化独立 `requested` / `user_requested`，不改变双层 v1 失败码。请求绑定原完整准备记录及文件身份、当前源 family，核对保护快照和活动/部分归档/已释放的旧私有材料。产品 port 须每次持有 outer guard、复验前一 outer 原字节及匹配源程序/静止；合成 port 仅用于仓库资格。

取消 marker 与 `.tmp` 都不进入普通准备或 v1 白名单，已有普通 store 句柄也不能继续准备、归档或 handoff。请求写入/重载不执行 SQLite；一旦源库收尾进度存在，原请求入口拒绝重放，转由专用 `load_source_guarded` / `finish_source` 继续。

源库收尾已接入独立 `CancellationSourceReceipt`，在固定 `cancellation-source.json` / `.tmp` 中绑定不可改认的请求文件身份与工作准备副本；只允许 `finishing`、受限 journal 恢复身份追加及 `source_ready`，不改原准备记录、请求或保护快照。维护意图前不打开 SQLite，保持请求 family 原身份/字节；维护意图后在 `CancellationSourcePort` 的 fresh outer/产品/静止与容量证明下完成原准备，核验 standalone、源 schema、全量内容/删除语义和显式关闭，再同步主文件与数据根。已准备/已归档路径重新校验等价，旧私有材料只核验，不搬动。

请求入口仍拒绝现存 journal；只有取消收尾意图已持久化，专用恢复才可在同一主 inode、无 WAL/SHM 和下述单 journal 资格成立后记录恢复身份并重放。物理 `load_source_guarded` 不代表 fresh 授权或逻辑复验；这些由 `finish_source` 完成。未知临时进度、身份/内容漂移、busy 或授权/容量不足均保留阻断。`source_ready` 不等于 `cancel_ready`。后续 `CancellationArchiveStore` 已实现取消材料封存与 outer 兼容恢复，固定原件、目录和逐槽位置证明；组合层持有真实 outer guard 并调用安装核心严格校验旧/新 v1 合同。返回 `preserved` 仍保留活动取消请求与封存进度；独立 `CancellationReleaseStore` 已接入完整不可变证明、v2 取消索引和受资格约束的最后 marker 协调，取消 Executor 已组合真实产品观察与双锁任务，旧程序资格及 Bridge/action 仍缺；只读 UI 按完整证明和 marker 位置区分状态，不开放执行按钮。固定槽位、顺序与验证口径见[取消兼容设计](remediation/macos-preparation-cancellation-compatibility.md)。

`CancellationReleaseStore::prepare_cancellation_release` 消费完整封存证据，独占发布历史 `cancellation-release.json`，封存原 archive，再发布唯一索引；活动原请求继续阻断。独立 `finish_cancellation_release` 必须在每个检查点取得 `QualifiedSource` port 证明，才最后原 inode 移走请求、同步两目录并回读。组合层 `CancellationReleaseAuthority` 持有真实 outer guard，核验严格旧/新 v1 原件及活动旧终态，并绑定 source 完整双程序身份、schema 和本次完整证明的资格返回值；资格回调后复验产品/静止，两类回调前后核对外层。Executor 已提供绑定完整 proof/source、可撤销且最长 5 分钟的内存任务授权与专用 native 静止观察，helper 前后复核授权及 target manifest，核对实际 root。结构化资格返回值不是独立旧程序资格本身；资格提供者及 Bridge/action 尚未接线，不能放行真实产品取消。源库等价在每次恢复入口重新验证，各 I/O 回调前后复验全部实物。

取消 Executor 的 preservation 任务完整接续请求、源库收尾、封存与证明发布，成功只表示等待资格；最终释放另需完整 proof 授权和显式独立资格。两个入口在同一调用中连续持有 outer → inner 双锁，阶段切换不释放再取；root guard 复验与下述目录身份合同一致，创建历史目录引起的链接数变化不改变锁归属。程序实物、专用 native 静止及容量、任务撤销/到期均在回调前后重新核验。未绑定临时材料不接纳，执行器不清理证据，详见 [Installer 任务入口](macos-installer-app-boundary.md#取消-executor-任务入口)。

历史查询不检查旧运行库 hash，但继续验证请求、封存证明、准备/保护快照、旧 outer 原件、兼容关系及真实 data 材料。取消首次封存但没有旧 release proof 的 inventory 由取消证明承载，不能猜造终态；连续取消及取消后新准备分别绑定 lifecycle、outer、data 链。缺失索引且存在历史不能回退首次路径。新记录、索引、归档及最后 marker 的子进程中断测试只证明仓库恢复语义，不代表内部 pager 断电或旧程序资格。

#### 维护中断的受限 journal 恢复

只在已持久化 `maintenance_intent` 下恢复。核心重新证明 guard、授权、静止、容量、原主 inode 和保护快照 SHA-256，再对固定 `userdb.sqlite3-journal` 检查私有单链接身份、无 WAL/SHM、有效非零首段头、页/扇区边界及与快照相符的原始页数；末尾带 super-journal magic 一律拒绝，避免 SQLite 跟随多库日志路径。资格检查不执行自行编写的页重放；SQLite 继续负责锁、busy、校验和、回滚及删除日志。[SQLite 日志格式](https://www.sqlite.org/fileformat2.html#the_rollback_journal)、[SQLite hot journal 恢复](https://www.sqlite.org/lockingv3.html)

恢复前在同一阶段追加一次 `journal_recovery` family 身份，持久化并回读后再进行可写 SQLite 访问。续跑时 journal 的 inode、metadata、长度和摘要必须精确匹配；主库只允许同一 inode 内的页恢复变化。恢复字段永久保留，无字段记录的 canonical 字节不变，旧严格准备 reader 拒绝新字段。日志被 SQLite 删除后，仍须执行 schema、全量内容、DELETE、零 sidecar、显式关闭及文件/目录同步验证，才可记录 `source_prepared`。

重放失败或内容不等价可能发生在 SQLite 已改主库、已删除 journal 之后，错误不代表物理回滚。保留保护快照和意图，不自动覆盖源库或改认新 journal。当前测试覆盖真实 spill 生成的单库热日志及 API 边界进程退出；WAL 页一恢复是显式构造的合成变体，编排测试是组合 fixture。WAL→DELETE 内部断电、pager 中途断电、混合 sidecar 和多库日志没有恢复资格；不据此解除 marker 或宣称完整产品升级可用。

### Manager 与 InputMethod

Manager 和 InputMethod 不实现 migration。两端分别在真实 bundle 的 `Contents/Helpers/RadishLexUpgradeValidationHost` 提供受控 host，使用当前 ABI v9 中兼容保留的 v8 validation contract、各自产品 native library 和固定路径规则打开数据库：

- 无参数模式固定验证 migration candidate；唯一可选参数 `--post-switch` 固定验证最终 `userdb.sqlite3`，不得接受路径或其他模式；
- Manager 验证管理查询、对应固定 settings 兼容和关闭连接；
- InputMethod 验证 personalized runtime 创建、只读候选信号访问和关闭连接；
- validation 不产生选择、负反馈、导入、同步或其他业务写入；
- 任一端缺失、版本不匹配、打开失败或未关闭连接，候选不得切换。

双端验证不是用同一个 `UserDb::open` 单元测试冒充两个产品宿主。Manager host 通过只读 current-schema connection 执行 active/deleted/import/learning 管理查询；candidate 模式检查固定 `source-settings.json`，post-switch 模式检查固定 `manager-settings.json`，两者都只验证 settings format v1 类型兼容。InputMethod host 从本 bundle 固定只读 `RimeData` 创建短生命周期隔离 Rime user data；锁定 YAML 只允许部署到该临时目录，不得写回 bundle、共享产品数据或 Application Support。随后使用 privacy-mode `LearningContext` 驱动 personalized runtime 的固定 `luobo` 候选读取，不选择、不提交也不学习。两端都在调用前后比较目标数据库全字节并拒绝 WAL/SHM/journal。

协调核心只接受 `UPGRADE_VALIDATION_EVIDENCE_VERSION = 1` 的固定摘要。Manager evidence 必须同时声明目标 schema、管理查询与 settings 检查完成；InputMethod evidence 必须同时声明同一目标 schema、personalized runtime 与候选信号检查完成。Manager 失败或 evidence 漂移优先记录 `manager_validation_failed`，Manager 通过后 InputMethod 失败或 evidence 漂移记录 `input_method_validation_failed`；这两类切换前失败都原子进入 `aborted_preserved`，原固定数据库不变。只有两端精确通过且协调核心再次以 read-only current-schema connection 复验 candidate，receipt 才从 `candidate_migrated` 单步推进 `candidate_verified`。

receipt 的 `candidate_verified` 状态本身是双端成功的持久化证明，不另存 host stdout/stderr、调用路径、候选正文、内容 hash 或可重放的任意布尔数组。调用方必须是后续固定产品协调入口；UI、安装参数和普通业务代码不能直接构造或覆盖 receipt。

### 安装载体

M4-P03 已选择未公证社区 ad-hoc DMG 中的独立用户域 Installer app。Installer 只能调用稳定协调入口并展示结果；它负责程序 bundle 的安装与恢复，不创建数据库 migration SQL，不解析数据 receipt 内部字段，不删除真实用户数据。载体、固定目标与外层程序事务见 [ADR 0008](adr/0008-macos-installation-carrier.md)。

## 显式切换前中止的保留证据

macOS 安装组合层提供 `abort_pre_switch_install_upgrade`，只接受数据无失败的 `candidate_verified` 和外层 `data_coordinating`，或同一 operation 已由本入口产生的 `aborted_preserved / switch_failed / failure_after=candidate_verified` 恢复阶段。核心 receipt 格式与既有合法转换保持不变，普通数据升级流程仍严格拒绝非 standalone 源库。

生产 Executor 在首次中止前持有外层/内层 guard，重新验证 root、两份 receipt、受控程序 source/target 与静止条件。平台 adapter 独占创建 `.radishlex-pre-switch-recovery-v1/<operation>/evidence.json`，格式 v1、最大 256 KiB、目录 0700、普通单链接文件 0600。证据保存初始外层 receipt、原始数据 receipt 字节和固定文件槽的 device/inode/owner/mode/length/SHA-256：active DB 及 WAL/SHM/journal、settings、snapshot/candidate 及 sidecar、settings backup、source backup 及 sidecar；缺失本身也是证据。可选 Rime 只记录根身份，不读取部署正文。初始 snapshot/candidate 必须存在，原库 journal、source backup 和非 active DB sidecar 必须不存在。

所有文件通过只读流式 hash 和打开前/后 metadata 比较取证，不使用 SQLite connection、checkpoint 或迁移。证据写入使用 `create_new`、fsync 和回读；部分写、未知目录项、link、owner/mode、inode 或摘要漂移停止，不删除、重建或采用新基线。目录位于旧 receipt 状态目录之外，避免破坏 source 程序的旧状态目录白名单。Rime 内部字节不在此保留摘要合同内。

中止通过既有 `abort_preserved(SwitchFailed, false)` 原子推进；两个 source 程序恢复前、`programs_restored` 前及 `rolled_back` 前均重验同一证据、当前双 receipt、全部程序树/签名与静止条件。恢复不切换数据库，不调用 validation host 打开原库，不清理 snapshot/candidate/backup/sidecar。重放只接受初始双 receipt 的合法派生状态；证据缺失的专用中止状态禁止退回普通 Installer resume。原 DB/WAL 字节/inode 保留与学习/tombstone 语义由隔离测试验证，真实系统行为仍需独立授权和证据。

## 受控数据范围

| 对象 | M4-P02 行为 | 边界 |
| --- | --- | --- |
| `userdb.sqlite3` | 一致快照、隔离 migration、双端验证、原子切换和回滚 | schema 与内容只由 `ime-userdb` 解释 |
| `-wal` / `-shm` / `-journal` | 作为 SQLite 状态处理，不作为独立可复制用户文件 | 静止后仍有未知 sidecar 时失败关闭 |
| `manager-settings.json` | 原样保留、固定身份校验、与程序切换一起恢复 | 当前没有 settings migration，不解析或改写业务字段 |
| `Rime/` | 保留并验证根对象身份，不进入 userdb 候选切换 | Rime 部署与数据升级由独立产品边界管理 |
| 其他对象 | 拒绝自动升级 | 不扫描、移动或删除未知内容 |

原 v1 协调器支持在数据库不存在时记录 `absent` 并跳过数据 migration，由新版本在正常首次启动时创建数据库。[生产 WAL 新准备入口](macos-installer-app-boundary.md#新准备-executor-任务入口)缺少主库时在暂存旧安装回执前阻断。已验证前驱记录过主库时返回 `MissingRecordedDatabase`，证据不足时返回 `UnprovenDatabaseAbsence`。孤立附属文件仍属完整性错误。新建空根的判断仅限本次独占创建窗口，不能留作今后无库升级凭据。preflight 本身不得创建空库。空的现存 SQLite 文件则作为 schema 0 候选处理，必须经过隔离 migration 和双端验证。

## 升级状态机

正常状态严格单向推进：

```text
preflighted
  -> quiesced
  -> snapshot_ready
  -> candidate_migrated
  -> candidate_verified
  -> switch_prepared
  -> switched
  -> post_switch_verified
  -> completed
```

状态含义：

- `preflighted`：固定布局、产品版本、schema、对象类型、owner/mode/link 和空间预算已检查；
- `quiesced`：两端进程与所有已知连接均已关闭，并在快照前再次复核；
- `snapshot_ready`：SQLite 一致快照和 settings 保留副本已落盘、权限已验证、父目录已 `fsync`；
- `candidate_migrated`：候选副本已迁移到目标 schema 并通过 `ime-userdb` 校验；
- `candidate_verified`：新版本两个 validation host 都已打开并关闭候选；
- `switch_prepared`：切换所需原对象/候选/备份身份已固化，重新启动产品仍被阻止；
- `switched`：固定文件名已经原子指向候选，原版本数据仍由备份身份保护；
- `post_switch_verified`：两端已在最终固定路径打开并关闭新数据；
- `completed`：升级结果稳定，产品可以启动；备份仍按保留策略存在。

失败状态：

- 切换前失败进入 `aborted_preserved`，原固定路径没有变化；
- `switched` 后验证失败只能进入 `rollback_required`；
- 原对象恢复、目录持久化和旧版本兼容复验通过后进入 `rolled_back`；
- 无法证明对象身份、静止状态或恢复完成时保持当前 receipt，不自动跨过阶段。

`completed`、`aborted_preserved` 与 `rolled_back` 是终态。同一 operation receipt 不得从终态重新进入升级；新尝试必须使用新的 operation ID，同时保留旧结果的明确关联。

## Receipt contract

receipt 使用 UTF-8 JSON、固定字段顺序和末尾换行，当前格式为 `radishlex-product-upgrade-receipt-v1`。写入必须采用同目录普通 `0600` 临时文件、文件 `fsync`、原子 rename 和父目录 `fsync`；不得覆盖无法严格解析或身份异常的既有 receipt。

当前持久化布局固定为：

```text
<verified-data-root>/
  .radishlex-upgrade-v1/       # 0700
    receipt.json               # 0600
    receipt.json.tmp           # 仅可能由中断写入留下
    source-snapshot.sqlite3    # snapshot evidence 已固化后存在
    source-snapshot.sqlite3.tmp # backup 或 rename 中断时保留
    migration-candidate.sqlite3 # candidate evidence 已固化后存在
    migration-candidate.sqlite3.tmp # copy、migration 或 rename 中断时保留
    source-backup.sqlite3       # switch_prepared 后保存原 userdb 对象
    source-settings.json        # settings backup evidence 已固化后存在
    source-settings.json.tmp    # copy 或 rename 中断时保留
```

状态目录只接受上述固定文件名。读取前重新验证 data root 与状态目录的 canonical path、device、inode、owner 和 mode；receipt 还必须是 `link count = 1`、不超过 64 KiB 的普通文件，并在打开前、打开后和读取后保持同一身份。写入使用 `create_new` 创建临时文件，完成文件 `fsync` 后再次验证 root、guard 与旧 receipt 身份，再原子替换并 `fsync` 状态目录；写回结果必须与预期 canonical bytes 完全一致。

每次持久化最多推进一个合法状态，artifact 证据只能追加，operation、版本、layout 与既有证据不能被改写。相同 bytes 可以幂等重放；新 operation 不得覆盖仍存在的 operation。发现 `receipt.json.tmp` 时当前实现返回中断写入错误并保留现场，不自动猜测应提交还是丢弃。

settings backup、snapshot 或 candidate 的最终 identity 已写入 receipt 而下一状态尚未持久化时，协调核心允许幂等收敛：再次复验源对象、固定目标 identity、sidecar 与 SQLite schema/integrity，再只补写缺失的下一状态。rename 已完成但 identity 尚未写入、临时文件仍存在或任一对象漂移时仍失败关闭，不从“文件能否打开”反推归属。

`candidate_verified` 不新增 artifact 或 validation 明细字段。协调核心在同一 guard 下复核当前 persisted receipt、candidate identity、sidecar 零残留、evidence version/schema/check bits，并用既有 receipt 原子替换链只写一个状态转换。写入前失败保持 `candidate_migrated`；端点明确失败则持久化 `aborted_preserved` 与对应稳定 failure code。

如果 preflight 记录了 `SourceSettings`，协调层必须在仍为 `quiesced` 时从固定 `manager-settings.json` 创建 `source-settings.json.tmp`。复制使用已打开并复验身份的源文件与 `create_new` 私有目标，不解析、不规范化也不改写 JSON；文件 `fsync`、源身份复验、原子 rename 和目录 `fsync` 后，先把 `BackupSettings` identity 追加到 receipt。settings 不存在时两个槽位都不存在；出现 source/backup 单边证据时不得进入 `snapshot_ready`。

settings 故障注入覆盖 staged 创建、copy、rename 和 receipt evidence。staged 文件或无 identity 的最终备份会使加载失败关闭；identity 已持久化而状态仍为 `quiesced` 时可以读取证据，但不自动跨状态。原 settings 文件保持原字节与身份，路径替换、symlink/hardlink、owner/mode/link 或 byte length 漂移均拒绝。

receipt 只允许保存：

- format、operation ID、固定 data layout；
- source/target 产品版本与 build number；
- source/target userdb schema；
- 当前状态、稳定 failure code 与是否需要人工恢复；
- 固定逻辑槽位的 device、inode、owner、mode、link count 和 byte length；
- 上一 operation ID（仅用于显式重试关联）。

receipt 不保存：

- 用户词、reading、输入 code、选择/负反馈事件或同步 payload；
- 数据库、WAL、settings 或 Rime 文件正文；
- 用户 home、真实绝对路径、进程命令行或环境变量；
- token、密钥、签名、恢复码、wrapped material；
- 数据内容 hash、可跨设备关联的用户数据指纹或调试 SQL。

上述“不保存内容 hash”约束针对 v1 数据 receipt；显式切换前中止的本地保留证据独立存放固定槽位摘要，范围见[保留证据合同](#显式切换前中止的保留证据)，不把这些摘要输出到普通日志或同步数据。

operation ID 只接受协调层生成的固定长度小写十六进制随机标识。产品版本、build、layout、状态与 failure code 使用封闭类型；未知字段、未知枚举、格式漂移和不一致状态一律拒绝。

普通文件必须保持 `link count = 1`。APFS 目录的 link count 会随目录项变化，只作为观察字段记录，不参与稳定身份等值；目录稳定身份由对象类型、device、inode、owner、mode 与 canonical path 共同证明。

## SQLite 快照与切换语义

### 快照

进程静止是产品升级前置条件，但不能单独证明 SQLite 主文件包含 WAL 中的最新提交。协调器必须通过 SQLite backup API 或等价的 SQLite 一致快照能力生成候选基础，不能用普通文件复制拼装数据库 family。

当前 `ime-userdb` 使用[组件依赖声明](../crates/ime-userdb/Cargo.toml)与 Cargo.lock 锁定的 `rusqlite` backup feature 提供两个分离入口：`estimate_snapshot` 在只读事务中读取 schema、`page_size`、`page_count` 并执行 `quick_check(1)`；`create_consistent_snapshot` 只接受调用方已创建的独立空普通文件，以同一只读事务通过 SQLite backup API 复制全部页。backup 完成后目标必须转为单文件 `DELETE` journal、再次通过 `quick_check(1)`，并与源事务的 schema/page 元数据一致；目标不得留下 WAL/SHM，也不执行 migration。schema 0 的零字节数据库按一个将被 materialize 的 SQLite header page 计入预算。

协调层只允许固定 `userdb.sqlite3` 作为源、固定 `source-snapshot.sqlite3.tmp` / `source-snapshot.sqlite3` 作为目标；源主文件与 snapshot 在操作前后都校验 type、device、inode、owner、`0600`、`link count = 1` 和 byte length。当前保守空间预算为 `3 * logical_snapshot_bytes + 64 MiB`，覆盖 snapshot、后续 migration candidate、切换/rollback 工作余量和最低文件系统余量；真实 available bytes 必须由固定 data root 的平台文件系统端口提供，不能接受 UI 或任意路径调用方自报。预算不足或算术溢出在创建临时文件前失败。

snapshot 写入顺序固定为：`create_new` 私有临时文件、SQLite backup/validation、文件 `fsync`、原子 rename、状态目录 `fsync`、先把 snapshot identity 追加到仍为 `quiesced` 的 receipt，再单独持久化 `snapshot_ready`。故障注入覆盖临时文件创建后、backup 后、rename 后和 receipt evidence 后：临时文件残留或已 rename 但尚未记录 identity 时启动加载失败关闭；identity 已持久化而状态仍为 `quiesced` 时，`resume_recorded_snapshot` 重新验证源/快照身份、schema/page 元数据与空间预算，再只补写 `snapshot_ready`；不重新复制快照。

快照完成后必须：

- 在独立连接上执行完整 `quick_check`；
- 记录原对象和快照对象身份，不记录内容 hash；
- 把候选、备份和 receipt 放在同一受控父目录或已证明支持所需原子语义的位置；
- 保持目录 `0700`、普通数据文件 `0600`，拒绝 hardlink、symlink 和未知对象；
- 在进入 migration 前再次确认原固定路径身份未漂移。

如果空间预算不足以同时保留原库、settings 副本、快照、迁移候选和切换恢复余量，preflight 失败，不边复制边删除旧文件腾空间。当前 crate 已固定 SQLite 工作预算、settings 私有副本和拒绝语义；macOS preflight host 针对固定 data root 同时查询 `volumeAvailableCapacityForImportantUsage` 与普通 available capacity，取两者可用正值中的保守值。后续协调入口必须在 settings copy 前把 settings byte length 纳入总预算，再把原始 available bytes 交给 Rust 预算判断。

### 隔离 migration candidate

协调层只允许从 receipt 已记录身份的固定 `source-snapshot.sqlite3` 创建固定 `migration-candidate.sqlite3.tmp`，不接受调用方自定义源或目标。复制使用已打开并复验身份的 snapshot 文件句柄与 `create_new` 私有目标；复制完成、文件持久化和 snapshot 身份复验后，才把临时 candidate 交给 `UserDb::migrate_and_validate`。该 API 可以在迁移过程中使用 WAL，但返回前必须切回 `DELETE` journal、再次执行完整性与目标 schema 校验，并确认没有 `-wal`、`-shm` 或 `-journal` 残留。

candidate 成功顺序固定为：复制 snapshot 到临时 candidate、隔离 migration/validation、文件 `fsync`、复验临时文件与 snapshot 身份、原子 rename、状态目录 `fsync`、先把 candidate identity 追加到仍为 `snapshot_ready` 的 receipt，再单独持久化 `candidate_migrated`。当前 schema 返回 `migrated = false`，schema 0 与受支持旧 schema 返回真实源/目标版本；未来 schema、损坏 snapshot、目标版本不符或身份漂移均不得生成可切换 candidate。

故障注入覆盖临时文件创建后、snapshot copy 后、migration 后、rename 后和 receipt evidence 后。临时 candidate 或无 receipt identity 的最终 candidate 会使加载失败关闭；identity 已持久化而状态仍为 `snapshot_ready` 时，`resume_recorded_candidate` 复验 snapshot/candidate 状态与 schema/integrity，再只补写 `candidate_migrated`，不重复 migration。原 `userdb.sqlite3` 和 `source-snapshot.sqlite3` 在整个 migration 过程中保持不变。

### 切换

候选只有在 migration 与双端验证都通过后才能进入 `switch_prepared`。切换操作必须有明确的原对象、备份对象和候选对象身份，并通过同文件系统 rename、文件与目录持久化形成可恢复序列。

首个实现固定三个路径，不接受调用方覆盖：

```text
<data-root>/userdb.sqlite3
<data-root>/.radishlex-upgrade-v1/migration-candidate.sqlite3
<data-root>/.radishlex-upgrade-v1/source-backup.sqlite3
```

`SourceDatabase` 与 `BackupDatabase` 表示同一个旧库 inode 在切换前后的两个固定路径；`CandidateDatabase` 表示同一个新库 inode 在 candidate 路径和最终固定路径之间移动。准备切换时先确认 data root、状态目录、原库和 candidate 的 device 相同，backup 路径不存在，三个数据库路径均没有 WAL/SHM/journal。协调器随后把旧库 identity 以 `BackupDatabase` 槽位追加到仍为 `candidate_verified` 的 receipt，再单独持久化 `switch_prepared`。任何 rename 都只能发生在这两个 receipt 写入完成之后。

切换顺序固定为：

1. `userdb.sqlite3 -> source-backup.sqlite3`；复验 backup 仍是 receipt 记录的旧库对象，依次 `fsync` 目标状态目录和源 data root；
2. `migration-candidate.sqlite3 -> userdb.sqlite3`；复验最终固定路径仍是 receipt 记录的 candidate 对象，依次 `fsync` 目标 data root 和源状态目录；
3. 再次复验 backup、最终固定路径、sidecar 零残留和同文件系统身份，最后持久化 `switched`。

不能假设一次 rename 就覆盖完整数据库 family。最终固定路径切换前后必须确保没有遗留 WAL/SHM/journal 使另一代主库被错误重放。切换函数允许从 `candidate_verified`、`switch_prepared` 或已持久化的 `switched` 幂等调用，但只接受以下现场：

| persisted state | 原固定路径 | candidate 路径 | backup 路径 | 唯一动作 |
| --- | --- | --- | --- | --- |
| `candidate_verified` | 旧库 | candidate | 不存在 | 记录 backup identity 并进入 `switch_prepared` |
| `switch_prepared` | 旧库 | candidate | 不存在 | 执行两次 rename |
| `switch_prepared` | 不存在 | candidate | 旧库 | 从第二次 rename 继续 |
| `switch_prepared` | candidate | 不存在 | 旧库 | 复验后只持久化 `switched` |
| `switched` | candidate | 不存在 | 旧库 | 幂等返回，不重复 rename |

其他组合全部失败关闭并保留现场，包括同一对象出现在错误路径、对象缺失或替换、backup 提前存在、candidate 与旧库 identity 混淆、跨文件系统、未知 sidecar 或未知状态目录对象。恢复不能根据“哪个文件能打开”猜测世代，也不能自动删除任何对象。

### 最终路径验证与回滚

`switched` 后协调器在同一 guard 下分别以 Manager/InputMethod helper 的 `--post-switch` 模式打开最终固定 `userdb.sqlite3`。核心只接受 post-switch evidence v1、目标 schema 和两端固定检查位，并再次复验最终路径仍是 receipt 的 `CandidateDatabase` inode、backup 仍是 `BackupDatabase` inode且 sidecar 为零：

- 双端通过后先持久化 `post_switch_verified`；再次复验固定现场与 current schema 后单独持久化 `completed`；
- 任一端失败、evidence 漂移、核心复验失败或完成前重复复验失败都持久化 `rollback_required` 与 `post_switch_validation_failed`，不能直接覆盖为 `rolled_back`；
- `post_switch_verified` 本身是双端成功的持久化证明，崩溃恢复不重放 host，只复验固定现场与 current schema；成功推进 `completed`，失败进入 rollback。

回滚复用现有固定 candidate 槽，不新增任意文件名：

1. `userdb.sqlite3 -> migration-candidate.sqlite3`，把验证失败的新库移回 receipt 已记录的 candidate identity；依次 `fsync` 目标状态目录和源 data root；
2. `source-backup.sqlite3 -> userdb.sqlite3`，把旧库原 inode 恢复到固定路径；依次 `fsync` 目标 data root 和源状态目录；
3. receipt 保持 `rollback_required`，直到 source-release validation evidence v1 与核心只读 `inspect_file` 同时证明恢复库 schema、integrity 和旧版本打开检查完成，才持久化 `rolled_back`。

`rollback_required` 只接受三类可恢复现场：切换后原现场、只把新库移回 candidate 的中间现场、旧库已恢复但尚待 source-release evidence 的现场。每次恢复调用都先重复必要目录 `fsync`；其他对象组合失败关闭。失败的新库、snapshot、settings 副本和 receipt 均继续保留，不在本批清理。

## 启动门禁与中断恢复

Manager 与 InputMethod 在产品启动前必须检查是否存在非终态升级 receipt：

- `preflighted` 至 `switch_prepared`：阻止产品写连接，由协调器确认原库未变后继续或进入 `aborted_preserved`；
- `switched`：阻止正常启动，必须执行最终路径验证或进入 `rollback_required`；
- `rollback_required`：只允许精确恢复动作；
- receipt 无法解析、身份不符或出现未知对象：失败关闭并保留现场，不能删除 receipt 后继续；
- 终态 receipt 可以用于诊断和后续备份清理，但不授权删除数据。

升级协调器的互斥范围是同一用户、同一固定产品数据根。单进程 mutex 不足以跨安装器、Manager 和 InputMethod 进程证明所有权；实现必须使用带身份校验的跨进程 guard，并覆盖异常退出后的恢复。

macOS 在外层 guard 内先独占打开数据状态目录，再绑定原 socket，所有准备、取消和终态释放路径复用同一顺序。只读观察在已有目录上持非阻塞共享锁，socket 丢失也不能越过仍在持有的写锁。创建状态目录后先核对原数据根再刷新链接数。锁与 v1 文件身份的边界见[生产设计](remediation/macos-restart-identity.md#同一启动内的锁顺序)。

原 socket 位于 root 所有的 sticky `01777` 短临时根，命名为 `rlx-upgrade-<uid>-<data-root-device>-<data-root-inode>.sock`。短路径避免 macOS `sockaddr_un` 长度限制，名称不含 home、用户路径或数据摘要。只有目标用户的 0600 单链接 socket 返回 `ConnectionRefused`，且探测前后与删除前身份一致时才可回收。连接成功视为活动事务。其他连接错误、链接、类型、属主或权限异常均阻断并保留。释放只移除本次取得的同一 socket。

macOS preflight host 不接受调用方路径或进程名。它从产品 manifest 固定 Manager/InputMethod bundle ID，通过 `NSRunningApplication` 判断双端是否仍运行，并以系统固定 `/usr/sbin/lsof` 检查已存在的 `userdb.sqlite3` family、`manager-settings.json` 与其原子写临时文件是否仍有打开句柄；输出只包含 format、result、available bytes、quiescent 和稳定 blocker，不回显路径、进程详情或 `lsof` 内容。unsafe root/file、容量不可得或检测工具异常都失败关闭。

专用 `--cancellation-release` 模式另用严格 `radishlex-cancellation-preflight-v1`，增加实际 root 的 device/inode/owner/mode 与固定双 bundle ID；观察前后 root 身份不一致即拒绝。旧无参数响应不变，取消 reader 不接受旧响应作为证明。此模式不接收 proof 或路径，也不打开 SQLite；proof/source/当前任务授权绑定由 Rust 组合层完成，完整合同见[取消设计](remediation/macos-preparation-cancellation-compatibility.md)。

这份结果只是同一时刻的只读证据：它不停止进程，也不能阻止旧版本在检测后、snapshot 前重新启动。数据 startup gate 继续由 ABI v9 兼容保留，并位于外层 install gate 之后、Manager `super.applicationWillFinishLaunching` 与 InputMethod `IMKServer` 之前；只读允许 data root/state absent 与终态 receipt，active guard、所有非终态、损坏 receipt、中断 artifact、未知对象和身份漂移均阻止业务初始化。它不创建目录、不改权限、不连接或清理 guard。

`resume_userdb_upgrade` 已把 `preflighted` 至终态的既有原语纳入同一 `UpgradeProcessGuard`。平台 port 必须在进入 `quiesced`、settings/snapshot/candidate、切换、完成和回滚前重新证明静止，并在 candidate/post-switch/source-release host 返回后再次证明静止；任一 checkpoint 失败都保持最后已持久化状态。该核心驱动不定位 executable、不启动进程、不接受路径；macOS adapter 仍须把每个 checkpoint 接到固定 preflight host，并把双端与 source-release helper 绑定到受 manifest 证明的固定 bundle。

### macOS 固定产品适配器

macOS adapter 只接受两个已经形成产品装配的根目录，不接受独立 helper 路径、bundle ID、版本、build、schema 或 data root 覆盖：

```text
<source-product-root>/
  ProductManifest.json
  Components/
    radishlex_manager.app/
    RadishLexInputMethod.app/
<target-product-root>/
  ProductManifest.json
  Components/
    radishlex_manager.app/
    RadishLexInputMethod.app/
```

两个根目录都必须是 canonical 的真实目录。adapter 严格解析 `ProductManifest.json`，固定要求 `radishlex-macos`、`application-support-v1`、唯一 Manager/InputMethod component、正整数 build 与 schema，并把 manifest release/schema 与 receipt 的 source/target 字段逐次比较。helper 只能从 component 固定相对路径解析：

- target Manager `Contents/Helpers/RadishLexUpgradePreflightHost`：所有 quiescence checkpoint；
- target Manager 与 InputMethod `Contents/Helpers/RadishLexUpgradeValidationHost`：candidate 和 `--post-switch`；
- source Manager 与 InputMethod `Contents/Helpers/RadishLexUpgradeValidationHost`：恢复后的 `--post-switch` 兼容验证。

每次执行前都必须重新确认 executable 是非 symlink、单 link 普通文件，长度和 SHA-256 与所属 manifest 的 file record 一致；manifest 缺少固定 record、重复 component/path、hash/size 漂移或 receipt release/schema 不一致均失败关闭。adapter 不把 stdout/stderr、绝对路径或 checkpoint 写入 receipt；preflight 只接受严格的 `radishlex-upgrade-preflight-v1` ready JSON，validation host 只以受控退出码形成固定 evidence。source-release evidence 只有旧 Manager 和旧 InputMethod 都在恢复后的最终固定路径成功打开并关闭后才能形成。

`ProductManifest.json` 在 M4-P02 证明组件与 helper 的内容绑定，不单独证明 Apple 发布者身份。M4-P03 另以版本化 distribution identity、strict ad-hoc code identity、sealed requirement 集合、安装位置所有权和 DMG SHA-256 evidence 绑定社区首发；这些约束不能由 manifest hash 替代。

### 隔离产品协调资格

产品协调资格 harness 只在 Cargo `qualification-harness` feature 下编译，不进入普通产品构建或安装载体。它仍执行与产品相同且受 manifest 绑定的 preflight/validation executable，唯一测试差异是为子进程设置固定 `CFFIXED_USER_HOME`，使 Foundation 用户域解析到合成 home。production runner 必须主动移除调用环境中的 `CFFIXED_USER_HOME`，不能继承或开放这项覆盖。

合成 home 必须同时满足：

- 位于当前系统 canonical temp root 之下，且 home 本身是非 symlink、当前进程可访问的 `0700` 目录；
- 同级资格根存在内容精确为 `radishlex-upgrade-qualification-v1` 的固定 marker；
- `Library/Application Support/RadishLex` 由 harness 以 `0700` 创建，所有数据库/settings 只使用合成内容；
- 产品根、合成 home 和场景名只从仓库固定资格脚本传入测试进程，不形成产品 CLI、UI 参数或 receipt 字段；
- 场景结束删除整个短生命周期资格根，不扫描或修改其他 temp 内容。

资格脚本从同一次构建输出形成 target `26.7.1 (35)` 与 source qualification `26.6.1 (34)` 两份完整装配。source qualification 只改写两端 bundle 的版本/build 元数据并重新 ad-hoc 签名，再以固定测试 metadata 生成独立 manifest；其 helper/native code 与当前受测源码一致，userdb schema 仍为 9。它证明 source/target manifest 路由、真实双端打开、切换和原 inode 回滚，不冒充历史 schema 8 产品二进制。旧 schema migration 正确性继续由 `ime-userdb` 与协调核心的逐版本合成测试证明；未来真实跨发布升级还必须保留并验证实际 source release 装配。

故障场景先让真实 helper 完成对应调用，再在 `UpgradeCoordinatorPort` 结果边界注入稳定 Manager/InputMethod failure、指定 checkpoint 静止丢失或一次 source evidence 不可得。这样既保留真实产品打开证据，也能确定性验证 `aborted_preserved`、最后已证明状态、`rollback_required` 和重启续跑；故障注入不能修改产品 helper、数据库正文或 receipt。

## 稳定错误分类

首批 error code 至少覆盖：

- `unsupported_receipt`、`receipt_inconsistent`、`operation_already_active`；
- `unsafe_data_root`、`unexpected_data_object`、`identity_changed`；
- `process_not_quiescent`、`database_busy`；
- `database_corrupt`、`future_schema`、`migration_failed`；
- `insufficient_space`、`permission_denied`、`snapshot_failed`；
- `manager_validation_failed`、`input_method_validation_failed`；
- `switch_failed`、`post_switch_validation_failed`、`rollback_failed`。

对用户和日志只返回阶段、稳定 code 与非敏感处置建议。底层 SQLite、文件路径和 validation host 细节只进入本地受控诊断，不进入 receipt、遥测或同步数据。

## 验证矩阵

### 自动隔离验证

必须使用临时合成目录覆盖：

- 数据库 absent、空库、当前 schema、每个仍受支持的旧 schema；
- 未来 schema、损坏 SQLite、歧义旧 schema 和 migration 事务回滚；
- 活动 WAL 数据、busy/locked、未静止连接和未知 sidecar；
- 数据根、数据库、候选、备份或 receipt 为 symlink/hardlink；
- owner/mode/link 漂移、只读目录、磁盘空间不足和 rename/fsync 故障；
- receipt 未知字段、未知状态、字段不一致、篡改和重复 operation；
- 每个持久化阶段之前和之后的故障注入；
- 切换前失败保持原字节可用，切换后失败完成精确回滚；
- 重启恢复幂等，不跨越未被持久化证明的状态；
- receipt、错误和测试日志不包含合成词正文、SQL、绝对 home 或 secret。

### 产品验证

自动状态机和 userdb 测试通过后，还必须以产品构建验证：

- Manager validation host 打开候选并关闭；
- InputMethod validation host 打开同一候选并关闭；
- 切换后的固定路径由两端再次打开；
- 回滚后的原数据由旧版本兼容 host 打开；
- 产品 manifest 的版本、build 和 userdb schema 与 receipt 目标一致；
- 没有启动 GUI、安装输入法、选择输入源或访问真实用户目录。

真实 Application Support、真实进程停止、安装升级和回滚演练必须进入后续专用 runbook，并按仓库规则另行授权。

## 实现顺序

1. 固定本文、状态机、receipt schema、错误枚举和负向解析测试；
2. 在 `ime-userdb` 增加只读 inspection 与显式 migration/validation summary；
3. 实现临时目录内的 receipt 原子持久化和跨进程 guard；
4. 实现 settings 原样保留副本、SQLite 一致快照、空间预算、身份校验与故障注入文件系统端口；
5. 从固定 snapshot 创建隔离 migration candidate，固化 standalone SQLite 与 receipt evidence；
6. 已接入固定 macOS available-space、点时静止探针、双端 startup gate 和 Manager/InputMethod 候选 validation host；
7. 已把双端验证结果以 `candidate_verified` 或端点 failure 原子持久化，并完成固定 backup、同文件系统双 rename、目录持久化与逐边界重启恢复；
8. 已在最终固定路径完成双端验证、`post_switch_verified` / `completed` 和精确 rollback；
9. 已补齐 settings/snapshot/candidate evidence-only 恢复，并实现同一 guard 下逐 checkpoint 复验静止的核心协调驱动；
10. 已实现 macOS 固定 host adapter、source/target manifest 绑定、target Manager preflight 装配和 adapter contract；
11. 已在隔离合成 Application Support 中以真实产品 helper 完成成功、双端失败、静止丢失、回滚和重启恢复协调资格；
12. M4-P03 已选定安装载体并建立未安装 payload 装配说明；真实安装升级 runbook 要在外层程序事务、Installer 和授权实机入口完成后编写。

## M4-P02 退出标准

M4-P02 只有同时满足以下条件才可退出：

- 原数据库永不由协调器原地 migration；
- WAL 数据通过 SQLite 一致快照进入隔离候选；
- 旧 schema、当前 schema、未来 schema、损坏和并发占用具有稳定结果；
- Manager 与 InputMethod 在候选和最终固定路径分别完成真实产品打开验证；
- 每个持久化阶段的中断都能幂等继续、保留原数据或精确回滚；
- receipt 严格、私有、无敏感内容，且不能被删除或篡改来绕过启动门禁；
- 备份清理是有版本、receipt 与固定目标的后续动作，默认升级不删除恢复材料；
- 全部证据来自隔离合成数据和产品 host，不触碰真实用户数据。

截至 2026-07-25，上述条件已由核心 61 项测试、manifest-bound adapter contract 与真实双产品协调资格覆盖，M4-P02 对首个发布候选退出。资格 source 使用独立 `26.6.1 (34)` metadata、重新 ad-hoc 签名与 manifest，但因尚不存在上一版正式发布包，native code/schema 与 target 同源；这一限制不影响首发数据协调器退出，也不得被描述成历史二进制兼容证据。M4-P03 保留 source/target 程序版本回滚边界；从首个发布包形成后，后续版本必须用实际 source release 装配重跑跨发布资格。

稳定验证入口：

```bash
./scripts/check-macos-upgrade-coordinator.sh
./scripts/check-macos-upgrade-product-coordination.sh
```
