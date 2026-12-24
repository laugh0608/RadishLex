---
maintenance: living
status: partial
statusNote: 已接入保存材料，实际前驱资格与最终释放仍关闭。
---

# macOS 准备中止的旧版本兼容补充设计

状态：**2026-09-25 项目所有者已确认，授权继续仓库实现与隔离验证。** 本文补充[已批准的 WAL 源库准备设计](macos-wal-source-preparation-design.md)，只处理新 v1 handoff 前的主动取消。设计批准不代表整条取消链已实现；分步实施范围见下节，执行顺位以 [current](../status/current.md) 为准。

本页供 Installer 与数据升级维护者审阅。动作 10–13 已接入，取消保存与最终释放分开判断。历史实施说明只适用于记录的批次，不延续原授权。参见[准备与取消保存产品动作](#2026-10-17准备与取消保存产品动作)、[旧版本评审归档](../archive/macos-source39-qualification-2026.md#取消兼容专题的历史评审摘录)。

## 本机连续升级的取消边界

2026-12-19 从 `9f58127c` 复核。保留动作 `13`，允许继续保存已有请求的材料。取消请求一旦记录，本次准备就不能继续升级。当前 Installer 没有完成取消的入口。保存后请求仍在活动槽，继续阻止旧程序启动。首次确认前、继续保存和等待页面均须告知这一后果。没有交接意图且合法的准备仍可在请求记录前选择动作 `12`。不自动替用户选择。

### 保存、归档与恢复

| 可核实的事实 | 允许的结果 | 必须停止的情况 |
| --- | --- | --- |
| 活动请求及精确的中间材料 | 只可重新授权继续保存同一请求的材料。已有新 outer 移走后，兼容回执发布前，只有绑定的封存进度可解释短暂缺位 | 交接已开始、未知临时对象、重复位置、回执或身份漂移 |
| 取消证明、已归档的封存记录和本次索引齐全，最后请求仍活动 | 显示等待资格。受双锁保护的源观察只接受这一状态，重核当前原件和源库族 | 仅有证明、仍为前驱索引、记录未移走或最后请求已移走 |
| 活动数据槽为空，最新取消的最后请求在历史目录 | 保留 ABI v1 的阶段值 `12` 和键 `cancellation_completed`，只显示请求已归档、结果待核实，只能刷新 | 当前旧 outer 缺失、字节或文件身份不符，历史链、目录或索引不完整 |

当前旧 outer 按证明核对仍活动的原文件，或已绑定的兼容副本。两者都必须保留原终态的规范字节。历史查询只在最新取消直接对应当前空槽时检查该活动文件，不能拿祖先的旧文件身份约束后继。若旧事务在快照前中止，取消证明保留的 data 回执可能是唯一私有材料。将同字节副本放回活动槽会造成冲突。维护查询、准备预检、持锁观察和清单采集均须拒绝，不能用取消证明中的旧回执说明活动终态合法。历史查询不重算已经恢复正常使用的业务库、设置和 Rime 内容。正在执行释放时仍需复验当次源库族和全部绑定。

最后请求改名先于两侧目录同步及最后四次资格复核。改名后退出、同步失败或资格被撤销，与全部检查完成可以留下相同的历史布局。现有证明和索引均在改名前写入，刷新无法区分这两种结果。不得从空槽推定旧程序必然受阻或可安全启动，也不搬回标记。未来开放最终释放前须解决旧 reader 在改名后失锁即可评估启动的窗口，以及如何持久区分收尾成功与中断。

### 改名与执行检查点

- 请求、收尾进度和封存进度首次发布，逐槽归档、兼容回执发布、不可变证明、首次索引和最后标记都要求目标缺失。复用已绑定父目录身份及系统独占改名。仅经核验的进度更新和已绑定前驱索引推进保留原替换语义。冲突保留两侧对象，禁止先删或覆盖。
- 保存全过程要求最后请求留在活动槽。单独的释放调用固定本次证明、精确最新索引及起始位置。前四个 `QualifiedSource` 检查点保持起始位置，后四个只接受历史位置。每个回调前后复核，索引退回或同字节换文件也中止。历史位置重入仍需新授权、原静止条件和全套复验，不能从头再搬一次。
- 既有 schema 观察入口限定为移动前待资格阶段。将来生产提供者还需绑定实际检查点、双锁和移动后位置，不能把移动前的观察缓存到后续检查点。本批不增加协议、资格签发、最终动作或新持久化文件。

### 旧程序资格与验证出口

新的受管安装须为**实际前驱版本**保留最终签名的双程序、装配清单和对应 Installer。按[实际前驱资格矩阵](#实际前驱资格矩阵)，重新证明正常双 gate、打开、学习、删除与 tombstone、设置、同步语义和重启，覆盖维护前后、三种旧终态、空或不同 data 前驱及重复取消。旧 39 的规划与开发签名的 41 均不提供新版本资格。当前没有已证明的隔离环境，不复跑临时 HOME 实验，不新建账号。

生产目录为空，[策略来源与撤销](macos-cancellation-qualification-reader-contract.md#f0-信任来源核查与准入清单)未定。操作确认、历史签名摘要、PostSwitch、schema 相等及合成测试均不能签发资格。无快照路径的[源观察](macos-source-schema-observation-contract.md)仍有独立敏感数据边界。当前只批准离线编译、静态检查、维护前合成目录和字节的定向测试，覆盖中断、误报、身份漂移与占位冲突。真实程序、SQLite、完整门禁和现场动作另议。[实施与定向验证记录](../devlogs/2026-W51.md#2026-12-19-macos-取消保存与归档)。

## 已批准的调整

建议以独立、严格版本化的准备取消证明表示用户意图。取消完成后，当前真实程序仍是 source，旧版本读取经过核验的原 outer 终态回执，活动 data 状态槽为空；新 Installer 从取消证明识别最近一次维护的真实结果。被取消的新 outer 原字节与准备材料完整封存，不伪造数据事务，不抹去操作历史。

这替代原设计中“维护后创建新 v1 `aborted_preserved`、新 outer 也调用 `abort_preserved`”的主动取消路径。真实失败仍使用既有失败终态，正常完成、回滚和 B6/B7 已实现路径不因此改名。原 v1 字段、失败枚举、`can_replace`、固定状态目录及 guard 身份保持；新增跨 operation 动作只进入专用、持久化的取消协调入口。

确认范围为仓库内的取消记录/索引、专用 outer 封存与原回执兼容恢复、取消接续投影，以及对应合成和独立程序副本资格。维护开始后点击取消，可能需要先完成同一源库准备以证明数据等价；这不等于立即停止 SQLite。范围不包含新依赖、schema、FFI ABI、正常 runtime WAL 策略、真实维护、冻结 39/40 或现场操作。

## 分步实施状态

首步已实现独立 `PreparationCancellationRequest` 与 `PreparationCancellationStore` 的不可撤回取消意图。`radishlex-preparation-cancellation-v1` 当前仅接受 `requested` / `user_requested`，绑定原完整准备记录及文件身份、fresh 源 family，沿用准备记录中的产品、outer/data 前驱和历史证明。核心验证实际准备 marker、保护快照、inventory/已释放索引及私有材料；outer guard、前一 outer 原 canonical 的保存和真实程序授权仍是产品 port 的责任，当前资格仅使用合成 port。

请求成功后，普通准备、归档、handoff、v1 与 startup reader 都保持阻断。请求自身及原准备记录不更新；开始源库收尾后，请求重放入口拒绝继续，改用 `load_source_guarded` / `finish_source` 恢复同一取消。维护意图后的初始 source identity 只固定请求观察，不能替代逻辑等价与最终释放证明。

第二步已接入 `CancellationSourceReceipt` 与专用源库收尾。固定 `cancellation-source.json` / `.tmp` 使用严格 `radishlex-cancellation-source-v1`，绑定取消请求的完整文件身份及工作准备副本，只允许 `finishing` → `source_ready` 和既有单 journal 恢复意图；原准备 marker、取消请求、保护快照及旧材料保持。维护前不打开 SQLite，以请求 family 原身份/字节证明保持；维护意图后在 fresh 授权/静止与容量证明下完成同一准备，核验 standalone、源 schema、完整持久内容/删除语义，关闭连接、同步源文件及数据根后才记录就绪。已经准备好的路径重新验证等价，不重做归档。

请求入口仍拒绝尚有 journal 的 family；只有取消收尾意图已持久化后，专用恢复才可检查同一源 inode、无 WAL/SHM 的单 journal，沿用现有资格验证、持久化恢复身份、恢复后再次准备/等价验证。未知或变化 journal、busy、身份/内容漂移、容量/授权失效均保留阻断。中断临时进度不自动认领或删除；已 rename 的精确记录可以补同步重载。`load_source_guarded` 只核验物理证据，不能代替 `finish_source` 的 fresh 授权和逻辑复验。

已存在 handoff 意图、无合法 outer 前驱绑定、未知/不安全对象、未绑定临时文件及身份漂移均阻断。原准备与 v1 序列化、正常状态转换和白名单不变；旧 reader 对新增取消槽失败关闭。源库 `source_ready` 不表示 `cancel_ready`，本轮已继续实现下述材料封存与 outer 兼容恢复；取消完整证明与核心释放已在下述 10-05 批次接入，真实产品/旧程序副本资格与 UI 入口仍开放，不宣称 B 段退出。

### 2026-09-29：取消材料封存与 outer 兼容恢复

`CancellationArchiveStore` 接续同一 `source_ready`，在固定活动 `cancellation-archive.json` / `.tmp` 中保存严格 `radishlex-cancellation-archive-v1` 进度。该记录绑定原请求、源库收尾原件、源 family、运行 settings/Rime 身份、旧 inventory 或释放证明、历史根目录项、两侧状态目录和 outer 原件；只允许逐槽追加位置、绑定兼容副本身份和最终 `preserved`。`preserved` 只表示本批材料与兼容投影就绪，不是 `cancel_ready`。

前一 outer 原件必须已封存在同一 data root 的 `.radishlex-install-history-v1/<previous-outer-operation>/receipt.json`，目录 `0700`、原件 `0600` 单链接，并匹配准备记录中的原摘要；本入口不扫描寻找前驱，也不负责事后制造旧原件。该固定槽是后续真实 Executor 接线的前置输入，冻结现场没有创建或搬动此目录。新 outer 尚未创建时核验仍活动的旧回执；已创建时必须是同 ID、同产品、无 artifact 的 `prepared`。

旧 data 私有材料依原 inventory 的固定 `data/` 槽逐项保留；已经释放的历史只核验原证明及对应版本的 v1/v2 真实终态索引，不重归档、不改写索引；本封存入口不发布取消类型索引；该步骤由后述取消释放协调器负责。当前 operation 的历史目录保留 `preparation.json`、可空 `preparation-snapshot.sqlite3`、`cancellation-source.json` 和可空 `cancelled-outer.json`，原文件 inode/字节不变。业务 DB/settings/Rime 不移入历史槽。

新 outer 原 inode 封存后，在当前 operation 的 `compatibility-outer.json` 独占创建旧 outer canonical 字节副本，先同步并在取消进度中持久绑定新 inode，再原子发布到活动 outer `receipt.json`，同步目标/源目录并回读。旧 outer 历史原件继续保留；普通 v1 `persist` / `can_replace` 不变。每次 rename 只接受唯一合法位置；已绑定中断可补同步接续，未绑定目录、临时进度、兼容临时副本、冲突或身份漂移全部保留阻断，不自动认领或清理。

组合层 `CancellationArchiveAuthority` 持有真实 outer guard，将取消证明的 root、两代 release/manifest 与 `ime-product-install` 的严格旧/新回执合同交叉核验，并逐检查点调用 fresh 产品授权接口。隔离测试使用真实双 guard、回执、文件和 SQLite，但产品观察仍为合成；真实双程序观察、Executor、UI 和独立旧程序副本资格仍待接入。源库等价在接续入口重新验证，之后每个回调前后固定物理摘要，任何内容变化均阻断。

本批始终保留活动 `preparation-cancellation.json` 和 `cancellation-archive.json`，不发布或修改 `latest-release.json`，不解除数据 startup gate。后续 v2 协调器须消费完整封存证明与兼容回执，再按批准顺序封存剩余活动记录、发布唯一生命周期索引及最后释放 marker。验证结果见[本周记录](../devlogs/2026-W40.md)。

## 2026-09-29 实施：真实终态 v2 接续

唯一定位索引现已支持严格 v1 与真实终态 v2。新 `radishlex-terminal-release-v2` 证明发布 `radishlex-latest-release-v2`，显式记录 `operation_id`、`legacy_outer_operation_id`、`data_operation_id` 与 `proof.kind = terminal_release` / `proof.sha256`；真实终态要求三者同 ID 且 data 非空。旧 v1 证明按原格式重放并发布 v1，不改写既有材料；v2 可绑定 v1/v2 前驱，v1 不接受 v2 前驱。每代继续校验保存的前驱 canonical、文件身份及完整祖先材料。

首次 v2 除精确绑定的旧索引外，只允许有证明的空值：历史根仅含当前 operation 和准备证明绑定的未释放旧 inventory，旧槽实物须逐一核验。已有其他历史但定位索引丢失时拒绝初始化，不能扫描选择或降级为首次。新准备复用同一 reader，真实 SQLite 合成资格覆盖 v1→v2→v2、三类旧终态、旧格式中断重放、历史原件保留及版本/类型/引用/空值漂移。

本步未开放取消 proof kind 或空 data 引用；`CancellationArchiveStore` 仅扩展保留 v1/v2 真实终态前驱的回归覆盖，仍停在 `preserved`。取消不可变证明、连续取消、取消后新准备及最终 marker 释放继续按下文设计推进，不宣称取消已完成或 B 段退出。

## 已验证的兼容约束

| 层 | 现行合同 | 对主动取消的影响 |
| --- | --- | --- |
| [数据回执](../../crates/ime-product-upgrade/src/lib.rs) | `aborted_preserved` 必须有已知 `UpgradeFailureCode` 和切换前阶段 | `user_cancelled` 未定义，null 失败码也不合法 |
| [外层回执](../../crates/ime-product-install/src/lib.rs) | `aborted_preserved` 必须有已知 `InstallFailureCode`、提交前阶段，manual recovery 为 false | 同样没有主动取消码，仅修数据层不能解决兼容 |
| 外层正常持久化 | 新事务只能接在匹配的旧终态之后；普通 `can_replace` 禁止逆向恢复 | 恢复兼容回执必须另有完整证明与专用入口，不放宽原方法 |
| 旧 reader | 严格枚举/回执与固定活动目录白名单 | 在 v1 中增加字段、取消状态或未知原因都不能声称旧版本可读 |
| B6 终态封存 | 真实 v1 数据终态，outer/data 同 ID；数据前驱非空 | 不能直接拿它表示尚未创建新 data receipt 的取消 |

[数据合同测试](../../crates/ime-product-upgrade/src/tests.rs)与[外层合同测试](../../crates/ime-product-install/src/tests.rs)均用合法失败终态作为正向对照，验证未知取消枚举、合法 JSON 形状但无失败码的记录被拒绝。外层接续用例同时验证不能逆向 `can_replace`。这些测试只证明仓库 v1 合同，未运行冻结二进制。

不选择用 `snapshot_failed`、`data_coordination_failed`、`io` 等既有失败码承载纯用户意图；没有对应真实失败就不能这样写。也不通过删除全部安装状态、关闭 gate、重开旧终态或把非终态 UI 显示成“取消完成”解决问题。

## 2026-10-05 实施：取消证明、生命周期接续与受资格约束的核心释放

`CancellationReleaseStore` 只接续已完成 `preserved` 的材料。新增严格 canonical、256 KiB 上限的 `radishlex-cancellation-release-v1`，固定在本 operation 历史目录的 `cancellation-release.json`；记录内嵌原封存证明、绑定其文件身份、可空的真实旧 data receipt 及前驱索引。请求和封存进度原字节不改写，`preserved` 本身仍不表示 `cancel_ready`。这份完整不可变证明承担 `cancel_ready`，原 `radishlex-preparation-cancellation-v1` 请求仍保持 `requested`。

核心顺序为：核验已保留材料、fresh port 与源库等价 → 独占写入/同步/原子发布完整证明 → 将原 `cancellation-archive.json` 原 inode 移入同历史目录并同步两侧 → 发布唯一 `latest-release.json` → 独立的资格检查 → 最后将原请求 marker 原 inode 移为历史 `preparation-cancellation.json`，同步两侧并回读。证明和索引的 `.tmp` 均为本次独占写入，崩溃后不认领未知临时对象；已绑定且位置唯一的 rename 可在 fresh guard 下补同步。

`prepare_cancellation_release` 返回后仍有活动请求，普通准备、v1 与 startup gate 继续拒绝。`finish_cancellation_release` 的每个回调要求 `QualifiedSource`：真实 outer guard、严格旧/新 canonical 回执、精确 source 双程序与静止条件，以及绑定该 source/schema 的独立旧程序 gate/打开/再学习/重启资格。核心没有提供生产 port；当前测试用的是显式合成资格，不能据此开放 Installer 取消入口、启动旧程序或操作真实用户库。

v2 索引增加 `proof.kind = preparation_cancellation`，`proof.sha256` 与 `proof.file_identity` 同时绑定完整证明的内容及原文件身份，二者摘要必须一致；lifecycle ID 为本次取消，legacy outer 为保留的旧安装事务，data 为最后真实数据事务或显式空。`load_latest_lifecycle` 返回明确的终态/取消类型并迭代核验全部祖先；旧 `load_latest_release` 对取消返回类型不匹配错误，不伪造数据终态。缺失索引但存在历史、缺失证明、活动同 ID marker、错误类型/版本/前驱、循环和身份漂移均拒绝。

取消时首次封存的旧 inventory 由完整取消证明直接绑定，其原件与实物持续核验；已释放 v1/v2 前驱继续核验原证明。新准备显式绑定当前 lifecycle 的证明与索引，同时保留实际 outer/data 前驱；无 data 时仍必须绑定取消证明，不能按首次路径绕过历史。无 data 的 `previous_inventory_sha256` 此时表示生命周期证明摘要；旧准备 reader 不具备此接续能力，原 v1 data/outer 格式及失败码保持。

连续取消、取消后新准备/新 v1/真实数据终态释放及 v1/v2→取消→新释放均使用同一解析器，运行 DB 的后续正常学习/WAL 不受历史物理摘要约束；尚在取消中的恢复仍要求原静止条件、源内容关系和 fresh 授权。B 段仍未退出，真实组合层/Executor/UI、独立旧程序资格与 WAL/pager 内部断电证据继续开放。验证见 [2026-W41](../devlogs/2026-W41.md)。

## 2026-10-05 后续：取消释放组合层与资格绑定

`InstallCoordinatorAdapter::CancellationReleaseAuthority` 已将核心 `Preserve` / `QualifiedSource` 要求接到真实 outer guard、共同 root、两代产品和严格旧/新 v1 原件核验；释放阶段还必须回读活动旧终态。产品观察与独立资格两类回调前后均复验外层，资格返回后再次观察程序和静止。核心在回调两侧继续核验 inner guard、源 family 与所有不可变材料，不允许提供者绕过实物关系。

`CancellationSourceQualification` 是可信资格提供者的结构化返回值，固定 source 完整双程序身份、source schema 和本次不可变取消证明；其他证明/程序、缺失或失效资格、与 snapshot 不同的 schema 均拒绝。构造该类型只验证结构，不运行旧程序、不形成资格证据。维护前可能无 snapshot schema，提供者必须以精确 source family 另证 schema，不能把 target schema 或字段缺失当作资格。尚无生产资格提供者；测试中的合成实现仅验证组合层拒绝和接续合同。

Executor 新增程序实物观察组合，复用安装适配器的签名/tree/manifest 校验，在静止/任务授权回调前后验证同一用户域 root、sealed target 和安装 source。它未接 Installer dispatch/UI；生产静止/任务授权提供者、独立旧程序 gate/打开/再学习/重启资格及其证据验证仍开放。既有 target-only preflight 不具备完整 proof/root/源双程序绑定，不能直接当作该提供者。

隔离合同覆盖维护前后、outer 创建前后、错误 root/双 guard/产品/schema/资格证明、各 marker 边界资格丢失、回调期间 outer/源库漂移和移动后重载。移动前资格失效保留活动 marker；移动后检查失败保留历史原件且不报告成功，重新接续仍须 fresh 资格。全量结果见[2026-W41](../devlogs/2026-W41.md)，B 段与实机停止线不变。

## 2026-10-05 后续：专用静止观察与当前任务授权

`UpgradePreflightHost --cancellation-release` 在固定用户域运行同一只读进程/句柄检查，以独立 `radishlex-cancellation-preflight-v1` 返回实际 root 的 device/inode/owner/mode 和固定双 bundle ID；观察前后再次验证同一安全 root。它不接受调用方路径、不打开 SQLite、不运行旧 runtime。Rust 专用 reader 在 helper 前后验证精确 target manifest 与 executable，严格核对 root、bundle ID 和 ready/quiescent，拒绝旧响应及未知/重复字段。普通无参数 v1 输出保持不变。

`authorize_cancellation_release` 只为当前明确确认的任务生成内存授权，固定完整取消证明和 source 双程序；要求保留数据、中立输入源及 Manager 关闭确认，但这些声明不替代 native 检查。授权期限由调用者指定、最长 5 分钟，任务所有者另持 control；显式撤销、control 释放或期限届满均失效，不可序列化、不可自动续权。专用 `MacOsCancellationQuiescenceAuthority` 在 native 调用前后复验授权，外层程序 authority 在其两侧继续验证真实 source/target/root。

本批只完成上述可独立验证的提供者，不开放 UI 或 dispatch。核对旧 source validation host 后确认，其既有 candidate/PostSwitch 合同无法证明无新 data receipt 的正常 gate、再学习和重启；独立资格必须由专用程序副本验证产生，不能把现有 host 退出码包装成合格证据。该资格提供者及证据生成/读取/失效校验仍是下一顺位，最终 marker 继续要求真实资格。native 合同在新合成目录验证，任务/reader 负向测试不代表旧二进制或真实用户取消验收。

## 2026-10-05 后续：准备/取消只读展示

`inspect_maintenance` 复用严格记录及物理材料检查，识别准备、请求、源库收尾、封存、等待资格和已释放的历史取消；Executor 将其与当前严格 outer 绑定，Bridge/AppKit 显示对应状态。完整证明或索引单独存在不构成完成，最后请求 marker 仍活动时显示资格阻断。缺失/损坏/孤立证据与未知状态失败关闭；历史已释放后允许正常学习改变运行库，不以旧物理摘要封死后续读取。

只读链不创建文件、不取得/清理 guard、不补同步、不打开 SQLite、不执行维护；观察期间身份/材料变化阻断。六项状态均只提供刷新，state/进度不套用旧 v1，普通 v1 mutation 在 outer guard 内再次拒绝维护状态。ABI v1 POD 与 symbol 不变，新 phase 对旧 reader 仍失败关闭；映射与具体语义见 [Installer 边界](../macos-installer-app-boundary.md#准备与取消的只读维护投影)。本步不生成独立旧程序资格，不开放取消 action，不启动真实程序；测试仅用合成数据与显式合成资格。

## 2026-10-05 后续：取消 Executor 执行接线

Executor 已提供独立的 preservation 授权/执行入口，连接已有准备、取消请求、源库收尾、封存及证明/索引发布；连续持有 outer → inner 双锁，成功仍保留最后 marker。任务绑定完整 preparation 与两侧程序，最长 5 分钟、可撤销、不可从持久请求续权。请求前及源库每个检查点交叉验证 sealed outer 原件与当前合法回执；真实程序观察及专用 native 静止/容量响应在回调前后重新核验。guard 以既有根身份元组匹配，允许创建历史目录带来的正常目录链接数变化，目录和 socket 替换仍失败关闭。

最终释放另用完整 proof 的当次授权及显式独立资格提供者；缺失、错误绑定或资格返回后授权失效均保留阻断。已绑定中断位置支持同 operation 续跑，未绑定临时文件不能被接纳。合成回归覆盖所有可取消准备阶段、新 outer 有无、各阶段续跑及真实子进程退出；这不提供实际旧程序资格。新准备入口和 Bridge/action 仍待接线，UI 继续仅刷新，实际取消按钮不开启。具体入口和失败语义见 [Installer 边界](../macos-installer-app-boundary.md#取消-executor-任务入口)。

## 2026-10-08：新准备产品任务承接

Executor 已在旧 outer 活动槽未改变前独占保存 canonical 字节，完成同步/回读后绑定 `previous_install_evidence`，再持久化 reservation 和新 outer。该可选证据固定原件文件与目录身份，禁止持久替换中追加/移除/改认；取消封存对带证据的新准备交叉检查，旧无字段准备的编码和读取保持。连续取消的新准备只可经完整 lifecycle 核验复用同一个旧 outer 原件；取消后的合法学习不受旧 DB 物理摘要限制。

新准备任务贯穿双 guard 并连接源库准备、旧槽保留与 v1 handoff。成功仍是 `prepared` outer / `preflighted` data；Bridge/action、交接后产品接续及独立旧程序资格未开放，取消最后 marker 的独立资格要求不变。具体入口见 [Installer 边界](../macos-installer-app-boundary.md#新准备-executor-任务入口)，验证见 [W41](../devlogs/2026-W41.md)。

同日收尾补充：handoff 后的查询与严格重绑、初始 `prepared/preflighted` 接续准入也已实现，均不开放取消或升级按钮；持锁准入不能代替后续程序/data/终态执行。action `10` 仅固定了待开放合同，当前仍按未知值拒绝；详细状态以 [Installer 合同](../macos-installer-app-boundary.md#专用接续准入与待开放动作合同)和 [current](../status/current.md) 为准。

## 取消入口与数据保持

仅在本次准备存在、真实双程序仍为已绑定 source，且没有持久化 `handoff_intent` 时提供取消。`reserved`、`snapshot_ready`、`maintenance_intent`、`source_prepared`、`previous_archived` 均需按其实际对象关系核验，阶段名称本身不能授权。

取消意图落盘后只能恢复同一取消动作，不再交接新 v1，也不自动重试升级。已有 handoff 意图、新 v1 回执、程序 staging/保留/切换动作或未知对象均不走本入口；保留现有精确恢复路径及其阻断结果。真实 Executor 接线时必须保证准备期间新 outer 仍为无程序 artifact 的 `prepared`。

| 请求时点 | 释放前的源库证明 | 不允许的捷径 |
| --- | --- | --- |
| 维护意图前 | 本次 fresh DB/已有 WAL 仍匹配封存基线；只读操作引起的受限辅助文件变化按原合同核验 | 为了取消而新增 checkpoint/DELETE 维护，或声称所有 sidecar 零变化 |
| 维护意图已写 | 先恢复同一受控准备并证明 standalone、源 schema、全量持久内容/删除语义与保护快照等价、连接已关闭 | 恢复旧物理长度/hash，复制快照覆盖业务库，忽略 hot journal 或 busy |
| 准备成功、旧槽已部分或全部封存 | 重新核验 prepared source、保护快照及每项位置证明 | 重跑旧槽移动、认领无绑定目录，或虚构新 data 终态 |

维护前未产生保护快照的合法路径显式绑定“无快照”；快照创建中断、未绑定临时文件等不确定状态先保留阻断，不把它们解释为从未发生。维护后快照必须存在且保持。旧 data receipt/artifact 按 inventory 原 inode、字节和权限保留；业务 DB/settings/Rime 绝不移入私有历史槽。已释放的旧 data 历史只核验，不再次搬动。

取消前后程序文件均未移动。必须存在一个已封存、合法终态且 installed product 精确匹配当前 source 的前一 outer；没有这一前驱就不具备本方案的取消释放资格，不以“无安装状态”绕过程序身份核验。前一 data 可为空，两种前驱不得混淆；首次安装不属于此 WAL 升级补充范围。

## 证明、索引与两条前驱链

新增 `radishlex-preparation-cancellation-v1` 严格记录，拟用活动固定槽 `preparation-cancellation.json`，最终在本次 operation 历史目录封存。与准备记录相同：canonical UTF-8 JSON 加换行、256 KiB 上限、未知字段/版本/状态拒绝、目录 0700、文件 0600 单链接、同文件系统受控移动；所有身份只追加不改认。

取消证明至少绑定：

- 本次取消 operation、用户意图、原准备阶段、前一 lifecycle/outer/data 引用，及明确不存在的可选对象。
- data root、两侧状态目录、历史目录身份，原准备证明、保护快照、旧私有 inventory 的摘要和位置。
- source/target 产品身份，未切换的双程序身份，以及本次源 family 基线或 prepared source 等价证明。
- 前一 outer 的原 canonical 字节摘要/文件身份，新 outer 的原 canonical 字节摘要/文件身份（尚未写入时明确为空）。
- 每个封存/兼容恢复槽的预期缺失、意图、实物身份及进度，兼容回执与完整 `cancel_ready` 的对应关系。

复用历史根的 `latest-release.json` 作为唯一定位索引，增加显式区分真实终态释放与准备取消的 v2 格式。新 reader 必须继续严格读取既有 B6/B7 v1 索引/证明；新的取消索引绑定取消证明、legacy outer 和可空 data 引用。索引不是终态真相源，必须核对完整证明、实物、前驱与 active outer；不另建第二份“最新”索引。

首次发布 v2 必须绑定当前合法 v1 索引或有证明的空值，之后只能从精确前驱推进。新格式的正常终态封存证明也必须能绑定取消前驱；仅扩展这一外围生命周期表示，三类真实数据终态的既有核验与写入顺序保持。已封存的 v1 证明不升级、不改写；旧准备/封存工具对未知 v2 失败关闭，不能宣称这些工具前向兼容。冻结 source 的兼容目标是其原 v1 活动回执与 startup gate。

每次索引更新都在本次证明中保存前驱 canonical 值与文件身份，重载只接受记录中的旧值或精确新值，不扫描猜测最近 operation。必须保存完整 v1/v2 前驱链及各版本的严格解析测试；未知版本、错误 proof 类型、循环引用、缺失或身份冲突保持阻断。

取消后下一次新准备分别绑定：最近 lifecycle 是取消 operation；legacy outer 前驱是恢复的旧 outer；data 前驱仍是最后真实数据 operation（可空）。新 outer 的 v1 `previous_operation_id` 继续跟随实际 active outer，以满足原 `can_replace`；取消 operation 留在新的生命周期链中，不能被伪装为 v1 数据前驱。重复取消也必须形成完整链，不覆盖之前取消材料。

若取消时第一次封存了旧活动 data 槽，尚不存在该 data operation 的 B6 release 证明，则其 inventory/位置真相由取消证明绑定。新的前驱解析入口必须显式处理这一类型以及空 data 引用，不能要求 `load_latest_release` 猜造终态释放或伪造同 ID 的新数据事务。

既有 B6/B7 v1 索引继续按原精确证明读取；合法首次路径仍要求有证明的空历史。有新取消历史却缺少索引、或只出现新索引而无证明，都不能回退为旧路径。新 Installer 的查询/恢复/新建入口必须共同解析生命周期链与 v1 事务链，避免 UI 与 Executor 对最近结果的理解不一致。

## 持久化顺序与恢复

始终按 outer install guard → inner upgrade guard 取得双锁，每次动作 fresh 核验 source 产品、静止、私有对象及授权；固定状态目录不移动，guard 不更换。以下专用协议的核心持久化顺序、产品组合、可撤销授权和取消 Executor 已接入仓库；独立旧程序资格提供者及 Bridge/action 仍待接线。这不是人工文件搬移步骤。

1. 保存不可改认的取消意图，绑定准备记录与前驱，阻止继续 handoff。活动准备 marker 与新增取消 marker 均保持；旧 reader 对未知对象失败关闭。
2. 按请求时点完成源库证明。必要时仅恢复原维护意图，旧 data 私有材料依原 inventory 封存；此前尚未具备 `source_prepared` 的取消归档须由此专用证明授权，不能放宽 B4 原状态转换。
3. 封存本次准备材料、完整旧 inventory 和新 outer 原字节。新 outer 如已活动，先绑定其历史目标缺失，再原 inode 移入本次历史固定槽、同步两侧目录；尚未创建的分支保留明确缺失证明。此时可能暂时没有 active outer，但 data marker 与双 guard 必须仍阻断业务初始化。
4. 在受控临时槽从已封存的前一 outer canonical 字节创建兼容回执，固定新文件身份并同步；其内容、operation、产品、终态不得改写。专用入口才可原子发布到 active outer 槽。若新 outer 从未写入且旧 outer 一直活动，仅核验原件，不重复写入。原历史回执本身保持，不能消费掉唯一证据。
5. 所有材料和兼容回执实物核验通过后持久化 `cancel_ready`，固定最终证明字节并发布生命周期索引。再次核验 active outer 与 source、旧 data 历史、运行数据和全部私有槽，数据活动目录只剩最后取消 marker。
6. 取消 marker 最后原 inode 移为本次历史 `preparation-cancellation.json`，同步两侧目录并回读，才报告已取消并允许旧 source 的正常双 gate 评估。活动 outer 是旧版本兼容事实；最近动作已取消的权威事实是独立取消证明，两者都要保留。

恢复不能调用普通 outer `persist` 强行覆盖：它本来就拒绝逆向替换。专用入口必须同时持有两 guard、匹配完整取消意图、原新 outer/缺失状态和旧 canonical 证明；缺少任何项即失败关闭。恢复的回执是兼容投影，不是把被取消的新 operation 改成旧 operation 或重新打开旧终态。

每次 rename 均要求恰好一个合法位置；两处都有、两处都无、owner/mode/link/hash/inode 漂移、未知临时对象或无意图目录全部保留阻断。文件/目录 fsync、记录写入、索引发布、outer 暂缺及 marker 最后移走等边界均要真实子进程退出矩阵。已经释放后只读查询历史，不以旧运行库 hash 阻止后续正常学习/WAL；中断后若无法证明原静止条件，不能继续执行会改状态的恢复动作。

## 旧程序资格与退出条件

当前 source validation host 的 `PostSwitch` 路径面向已有 v1 事务，不能直接用于无新 data receipt 的准备取消，也不能先制造伪回执再调用 host。取消释放资格必须单独覆盖以下条件：

1. 使用精确绑定的旧 source 程序副本与隔离合成 home，验证原 outer 终态 + 空活动 data 槽的双 gate，以及新旧 Installer 对中间 marker/不完整证明的拒绝。覆盖前一 outer completed/aborted/rolled_back、outer/data 不同 ID、无 data 前驱和重复取消。
2. 对受支持源 schema，以合成 WAL 学习、删除/tombstone、配置和同步数据验证维护前取消与维护后等价 source 的旧 runtime 正常打开、再学习、再启动。源 schema 未变及核心全量等价不能被表述为旧程序资格已完成。
3. 在取消协调器中绑定上述资格覆盖的 source release/双程序身份，并每次 fresh 复核实际安装对象、schema、静止及源内容关系。没有对应 source 资格或无法验证当前对象就不移走最后 marker。程序副本资格不等于对真实用户库执行试开。
4. 合成取消后再次完成准备→新 v1→真实数据终态释放，并复验前面所有取消证明、旧 receipt、保护快照 inode/字节不变；包括 v1→v2 索引接续、连续取消/释放以及版本、前驱和 proof 类型错误绑定。

界面须明确提示保存后的阻断状态，不能显示取消已经完成。WAL/pager 内部断电、实际前驱资格与最终释放仍须分别取证。B 段仍未退出，REV-01 / REV-02 和冻结现场停止线保持。

### 实际前驱资格矩阵

本节用于审查旧程序是否能在取消后的受管环境中正常运行。前驱取自本次原装配与安装回执，不得沿用 build 39 的结论。先按[原件留存要求](macos-restart-identity.md#每版要能找回哪份原件)固定完整身份，逐项通过 Q2 数据与会话隔离审查，另行授权后才可评估 Q3。缺少隔离机制时停止。

必须在运行任何精确 source 副本之前同时证明：

- 文件写入、偏好和所有业务路径仅落在私有合成根；不触及真实用户数据、冻结 bundle/receipt/staging，也不以链接或临时替换真实固定路径实现。
- 原始 bundle ID、连接名、签名与程序内容保持；输入服务注册、LaunchServices、IMK 连接和客户端选择不会进入或改变当前工作会话。
- Manager 与 InputMethod 能走正常 UI/客户端路径，实际完成打开、再学习和进程退出后重开；不能仅观察 PID、窗口、退出码或调用外置 FFI。
- 失败后能停止本次实验自己的程序并保留材料，无需停止用户进程、切换登录、退出 Codex 或改动冻结现场。

| 场景/维度 | 正向或负向要求 | 必需证据 |
| --- | --- | --- |
| 维护前取消与维护后完成等价收尾 | 无新 data receipt；原 outer 合法终态，已释放时活动 data 槽为空 | 两个原始程序的正常 gate、实际 runtime 打开、再学习和重新启动；维护前后逻辑内容对照 |
| outer 三类旧终态 | `completed`、`aborted_preserved`、`rolled_back` 分别验证 | 受审合成 receipt，合法程序身份/root 绑定；不能伪造失败原因 |
| 前驱组合 | 无 data 前驱、outer/data ID 不同、旧 v1/v2 历史、重复取消 | 新 reader 精确识别 lifecycle 与 legacy/data 前驱；原件与索引保持 |
| 中间状态 | 准备 marker、取消 marker、部分封存、未知临时对象 | 原 source 按其旧合同拒绝不允许的活动状态，且拒绝前没有业务 DB 写入 |
| 证明/索引错误 | 缺失、错 hash/inode、错 source/schema、错 proof/root、祖先漂移 | 新 Installer/issuer 拒绝；不要求旧 source 理解它从未支持的取消 proof 格式 |
| 旧 runtime 数据语义 | 合成选词/WAL、新词学习、删除/tombstone、配置、同步投影 | 旧 runtime 正常读取/学习前后与重启后的语义断言；同步仅合成离线数据，不连接服务 |
| 后续升级链 | 取消后再准备→新 v1→真实数据终态释放 | 先前取消证明、旧 receipt、保护快照与历史原件不被覆盖；不重用冻结 operation |

先建立隔离的兼容性后置状态样本，验证精确旧程序能正常运行；此样本属于资格试验输入，**不是取消事务成功证据**。不能为了启动旧程序，先给真实取消协调器塞入合成合格 issuer 并释放 marker，再用启动成功反证 issuer 有效。随后才设计可信 issuer 将兼容性覆盖与本次完整 proof/family 关系关联，并在独立合成事务中验证最终释放。这两个阶段都不能代替真实用户操作的授权。

#### 资格证据与失效条件

每次运行应有独立 run ID 和不可覆盖的清单，至少含：

- 仓库工具提交、source release/manifest、两个 bundle 与 dylib/资源树摘要、签名标识、CPU 架构、macOS build 和实际测试环境身份。
- 实验根与程序/数据/历史槽的物理身份、owner/mode/link 校验；合成数据生成规则与 schema 的独立实测来源，不能从 target schema 猜 source schema。
- 每行完整命令、实际启动路径/PID/阶段、前后 gate 结果、正常客户端操作证据、正常退出及新进程重开证据、有限且无真实用户内容的输出。
- DB 学习前后逻辑摘要、tombstone 与配置/同步投影断言；原历史私有材料的 inode/hash 保留检查。合法学习改变 DB 字节，不用旧 DB 物理 hash 封死后续运行。
- 当前 proof、source family/schema 与资格覆盖行的匹配规则、证据存放与信任来源。人工文本 `passed`、目录中的自报 JSON 或类型构造成功不能作为信任根。

source/签名/架构/schema/OS 覆盖条件变化、缺行、证据被替换或不可验证均视为 unavailable。生产 issuer 的存储格式、可信生成/读取方式和有效期尚未批准，不在本批实现；逐检查点仍须 fresh 核验当前 proof、真实产品、静止、root 和最多 300 秒的内存任务授权。不能把长资格矩阵塞进这 300 秒任务内，也不能自动续权。

## 2026-10-05 资格前置审计与当前会话约束

<a id="已查明的执行约束"></a>
<a id="当前会话约束与可继续范围"></a>

[原审计与会话限制](../archive/macos-source39-qualification-2026.md#2026-10-05-资格前置审计与当前会话约束)仅作追溯。原件已退役，保持当前账户和会话的决定仍适用。不得用临时 HOME、外置探针、改签或替换真实固定路径取得资格。

## 2026-10-17：准备与取消保存产品动作

本批在现有 Executor 上增加新准备 `11`、准备续跑 `12` 和取消保存 `13`，具体投影、确认文字和任务合同见 [Installer 边界](../macos-installer-app-boundary.md#新准备与取消保存动作合同2026-10-17)。action `10` 保持只处理已交接的升级接续；准备完成返回 `prepared/preflighted`，继续升级需要新的确认。

新准备只读准入复用严格终态前驱、私有材料与生命周期链，不取得 guard、不打开 SQLite、不创建记录。准备记录显式提供交接意图是否已开始；即使 phase 仍为 `previous_archived`，交接意图已持久化也不再允许请求取消。取消只读观察返回已由核心核验的 outer 封存关系，使合法的 active outer 暂缺可续跑取消保存，缺失证据或未知位置仍失败关闭。上述扩展不改变回执编码、生命周期版本或双锁顺序。

取消保存只完成请求、必要的源库收尾和材料封存；成功仍为等待独立资格，最后 marker 保留。界面明确提示保存材料不等于取消完成、暂不能启动旧版本，未新增最终取消释放动作或资格提供者。已有 Executor 在保存完成检查点中断后的授权重放合同保留；界面等待资格阶段继续只刷新。取消完成的历史视图也不自动开始下一次准备。

本批不提供 source 39 正常双程序资格，不操作冻结现场。当前账户与 Agent 会话连续的限制、WAL/pager 内部断电缺口和 B 段退出条件保持；实现与验证记录见 [W42](../devlogs/2026-W42.md)。

## 2026-10-17：独立 source 39 资格方案复核

[原评审与单次路径实验](../archive/macos-source39-qualification-2026.md#2026-10-17独立-source-39-资格方案复核)得到负向结果，授权已消费。当前复核按[实际前驱资格矩阵](#实际前驱资格矩阵)处理。

## 备选方案与取舍

| 方案 | 取舍 |
| --- | --- |
| 本文独立取消证明 + 原 outer 兼容回执 | 已批准；保留旧 v1 和旧 source，增加受控外层封存/恢复及生命周期前驱协议，按上述范围分步实现 |
| 双层 v1 都新增 `user_cancelled` | 旧 source 严格 reader 拒绝；必须升级旧程序或另建兼容路径，超出当前保留冻结 source 的目标 |
| 只允许维护开始前取消 | 可缩小功能，但无法满足已批准的维护后安全取消目标，且外层已创建时仍有双层表示问题 |
| 继续使用既有失败码或留非终态但显示取消 | 不采用；结果与真实原因不符，或仍被 startup gate 阻断 |
