---
maintenance: living
status: partial
statusNote: 准备和接续已有合成证据，WAL 内部故障及真实连续升级仍待验证。
---

# macOS WAL 源库准备与新事务接续设计

本文是面向 `ime-userdb`、数据升级核心和 macOS Installer 维护者的已批准设计，定义新 operation 的源库准备、旧事务保留、持久化恢复与验证范围。完整设计不代表整链已实现，新工作见[本机准备与恢复](#本机连续升级的准备与恢复)，文内各日期的批准与验证只覆盖原批次；它不改变现行 v1 合同，也不授权真实数据库、冻结载体或现场操作。问题及历史证据见 [WAL 整改专题](macos-wal-upgrade-recovery-2026-09.md)，执行顺位见 [current](../status/current.md)。

## 设计结论与批准范围

建议采用“版本化准备记录 + 既有 v1 数据事务”：先保护一致快照，再由 SQLite 把源库准备成 standalone 文件，最后以准备后的身份创建新的 v1 data receipt。正常 runtime 继续使用 WAL，migration 仍只作用于隔离 candidate。

2026-09-15 项目所有者已确认本方案并要求提交文档、继续推进。授权覆盖以下 A–D 仓库实现与独立合成/程序副本资格边界：

1. 增加源库维护 API、内容等价验证、准备记录、恢复判断和隔离故障矩阵。
2. 增加已终结数据事务向新 operation 的保留式接续，以及事务完成后释放活动数据槽的保留式封存；保留固定状态目录 inode 与同一个 data-root guard。
3. 调整 Installer 开始升级的顺序、准备/终态封存的只读投影和明确中止入口；v1 receipt 序列化、原正常数据状态转换和 ABI POD 布局不变，外围生命周期合同扩展。新增 UI action 若需整数映射，先在双方合同中固定并验证未知值拒绝。
4. 修改稳定专题、模块说明和相关门禁；本批不更新依赖、schema、正常输入的 WAL/NORMAL 策略或学习/同步协议。

批准仅覆盖仓库实现和资格验证，不包含真实维护。实际维护会改变源主库内容、长度和 WAL/SHM 状态；准备后的失败保留是“相同用户数据和删除语义”，不能再描述为“准备前主库与 sidecar 逐字节不变”。真实执行还会涉及历史材料的位置变化，必须另行确认精确现场范围。

## 源码约束与新增缺口

| 现有路径 | 已核对的事实 | 对设计的约束 |
| --- | --- | --- |
| [bootstrap](../../platforms/macos-product/installer-executor/src/bootstrap.rs) | 在 `inspect_file` 前记录 source identity；只接受同一 operation，且要求 `previous_operation_id` 为空 | 不可先建原 v1 receipt 再原地准备源库；新 operation 接续须显式实现 |
| [receipt](../../crates/ime-product-upgrade/src/lib.rs) | `can_replace` 固定 operation、schema 和已有 artifact；终态不能重开 | 不放宽同一 operation 的 source identity，也不覆盖旧终态 |
| [store](../../crates/ime-product-upgrade/src/filesystem.rs) | 状态目录对象白名单严格；guard 绑定 data root、状态目录 inode 和 socket | 不整体 rename 状态目录后沿用旧 store/guard；未知准备格式必须阻断旧 reader |
| [switch](../../crates/ime-product-upgrade/src/switch.rs) | active/candidate/backup 均无 sidecar 后才记录 backup identity | 保留该门禁；准备成功不能仅凭 WAL 长度为零 |
| [终态加载](../../crates/ime-product-upgrade/src/switch.rs) / [rollback](../../crates/ime-product-upgrade/src/rollback.rs) | `Completed` 和 `RolledBack` 仍验证零 sidecar 与活动库历史长度 | 源码显示正常 WAL 写入后可能阻止再次启动；须覆盖终态释放，不能仅修好首次升级；尚未运行该缺口的复现测试 |
| [Executor 普通 v1 路径](../../platforms/macos-product/installer-executor/src/lib.rs) | 旧实现曾在 bootstrap 两侧释放锁，现已按[互斥设计](macos-restart-identity.md#生产身份与互斥设计)在同次调用连续持有双锁 | 专用新准备与接续仍独立绑定操作、实物和历史，不能复用普通 bootstrap |
| [snapshot](../../crates/ime-userdb/src/store/snapshot.rs) | backup 读取 WAL 一致视图；A 段已将 estimate/backup 成功路径改为显式检查连接关闭 | 继续保留显式关闭条件；snapshot 成功不等于原库可切换 |

后续升级还必须接受正常使用后发生的合法学习。旧终态中的源 identity/hash 是历史事实，不得用它要求今天的 active DB 仍与上次升级时逐字节一致；本次源身份由 fresh 静止观察建立，历史 snapshot/candidate/backup 则继续按原记录保护。

## 备选方案

| 方案 | 判断 |
| --- | --- |
| 仅要求正常退出，或仅 truncate WAL | 不采用；不能证明持久日志模式已改变或后续连接不会重建 sidecar |
| 在旧 v1 operation 的 `candidate_verified` 直接准备并改写 source identity | 不采用；破坏追加式身份和冻结证据关系 |
| 数据 receipt 全面升级 v2，直接新增准备状态 | 暂不采用；旧 source validation host 与回滚后 startup reader 也会拒绝 v2，需另做全套兼容投影 |
| 独立准备记录，完成后交给现有 v1 数据状态机 | 推荐；准备过程有明确持久证明，旧 source/target 的 v1 读取仍可在交接后使用 |

WAL 模式跨连接保留，WAL 包含可能尚未进入主文件的已提交数据，不能任意分离。此处沿用 SQLite 的数据库 family 语义。[SQLite WAL](https://sqlite.org/wal.html)

## 固定对象与准备记录

保留 `.radishlex-upgrade-v1/` 目录本身，建议新增以下固定槽位；产品入口只接受权威 home 和已有 product identity，不接受下列路径的调用方覆盖。

```text
<data-root>/.radishlex-upgrade-v1/
  source-preparation.json
  source-preparation.json.tmp
  preparation-snapshot.sqlite3
  preparation-snapshot.sqlite3.tmp
  terminal-release.json
  terminal-release.json.tmp
  ...既有 v1 固定槽位...
<data-root>/.radishlex-upgrade-history-v1/<operation-id>/
  inventory.json
  receipt.json                      # 仅新 v1 handoff 写入并封存身份后移入活动槽
  preparation.json
  preparation-snapshot.sqlite3
  previous-install-receipt.json
  terminal-release.json
  data/
    ...该旧 operation 原有的 v1 receipt 与固定 artifact...
<data-root>/.radishlex-upgrade-history-v1/
  latest-release.json
  latest-release.json.tmp
```

历史目录的每个槽均有明确用途：旧 operation 的 `data/` 保留其数据事务；新 operation 的 `preparation.json` 与准备快照保存本次前置证明；`previous-install-receipt.json` 保存创建新 outer 前的原 canonical 字节。可选槽缺失必须显式记录，不允许扫描后任意认领。不同 operation 不共享写入目标，已有目标不得覆盖。

`latest-release.json` 是版本化、私有、原子更新的定位索引，仅保存最近封存动作的 outer operation、其 data operation（可空）、release、data-root identity 与封存证明摘要，不承担终态真相源。它只能在对应 `release_ready` 全部验证后更新，并保留前驱值在本次记录中；中断时只接受已记录的旧值或新值。启动须继续交叉检查真正的 release 记录与 outer，不能仅凭索引允许。新升级在无 active receipt 时从该索引定位旧 data operation；中间的 repair 不改变 data 前驱，缺失/冲突索引不通过扫描猜测。既无 active receipt 又无历史目录才属于首次路径；首次准备被明确中止且未创建 data receipt 时，以有证明的空 data 引用记录，不伪造数据终态。

目录为目标用户所有的 canonical `0700`，文件为 `0600` 单链接普通文件；所有目标在同一文件系统。记录格式拟定 `radishlex-source-preparation-v1`，canonical UTF-8 JSON 加末尾换行、上限 256 KiB、严格未知字段/重复字段/版本/阶段拒绝。

准备记录至少包含：

- 新 outer operation、上一个 outer operation、上一个 data operation（允许不存在，不能假定两者总相等）、source/target product identity 与 schema 约束。
- data root 与固定状态目录身份；旧 receipt canonical 摘要及固定 artifact 清单；受控目标的缺失记录。
- 初次观察的 active DB/WAL/SHM/journal 身份，以及快照封存后的源 family 基线。身份包括 device/inode/owner/mode/link/length/SHA-256，目录按稳定字段比较。
- 准备 snapshot 身份、源 schema、每次维护的持久意图和阶段、准备后源身份、交接 receipt 摘要、归档移动进度及中止结果。

初始身份只追加不改写；`prepared_source` 是另一个字段，不能覆盖 `initial_source`。hash 只进入本机私有维护证据，不进入 v1 receipt、普通日志、同步或 telemetry。表内容、SQL、绝对 home、helper 输出和真实输入不进入记录。

记录持久化使用独占创建临时文件、文件 fsync、受控身份复验、原子 rename、目录 fsync、canonical 回读。更新须绑定前一 canonical 记录和单步合法转换；临时文件冲突、记录缺失或无法证明来源的最终对象保持阻断，不自动重建记录。

## 锁、入口与旧版本阻断

锁顺序固定为 outer install guard → inner upgrade guard；所有观察、记录、维护和交接均在本次取得的双 guard 下执行。阶段间可结束调用，但下次必须重新取得两锁、加载记录并做 fresh 产品身份和静止检查，旧观察不能充当许可。

新入口在写 active DB 之前依次完成：

1. 检查前一 outer/data 已终结、当前真实双程序与 source identity 一致、sealed target/source payload 有资格；存在非终态、未知材料或关系漂移则拒绝开始。
2. 预留唯一新 operation ID，保存前一 outer canonical receipt 和旧 data 清单；在固定状态目录落盘准备意图。此时只允许创建本次私有元数据，不打开 SQLite 写连接。
3. 创建相同 ID 的新 outer `prepared`。若中断发生在第 2、3 步之间，新 Executor 只可依据记录和仍匹配的前一 outer 完成这一写入，或明确中止；不能生成另一个 ID。
4. 在 outer 非终态和 preparation 阻断均可回读后，再进入快照和维护阶段；双程序切换必须晚于准备交接完成。

旧数据 reader 不认识 `source-preparation.json` / `terminal-release.json`，根据现有白名单拒绝打开；新 reader 严格识别阶段，准备未交接或终态未封存时同样阻止产品业务初始化。outer 非终态也是独立阻断条件。不能仅把准备记录放在旧 reader 忽略的新目录里，然后声称旧版本已被阻断。

新增 reader 使用专用准备/接续入口核对完整记录与槽位关系。普通 `load_guarded`、snapshot、switch 不得通过忽略未知对象或跳过旧 receipt 验证来“兼容”中间状态。历史 receipt 与活动源身份的不同语义必须由明确阶段解释。

准备记录封存和所有新增 active 槽移出后，活动目录重新满足原 v1 白名单，且新的 v1 data receipt 必须已经存在。源版本 rollback helper 此后才可按固定 v1 路径读取。旧 Installer 不作为新准备流程的恢复执行器；须验证它无法绕过准备记录驱动数据切换。

## 状态与唯一后继动作

下列为准备记录的拟定 typed 状态；阶段成功只能在对应对象 fsync、身份复验及记录持久化后声明。

| 阶段 | 必须已有的持久事实 | 下一动作 |
| --- | --- | --- |
| `reserved` | 新 ID、前一 outer 字节、旧 data inventory、初始文件 family | 精确创建/核验新 outer `prepared` |
| `snapshot_ready` | 新 outer 匹配、准备 snapshot 完整封存、源 schema 与快照一致 | 再验静止与 family，记录维护意图 |
| `maintenance_intent` | 完整快照、维护前 identity、允许的固定 DB family | 仅通过专用 SQLite 维护连接准备或重新验证 |
| `source_prepared` | 源库关闭、DELETE、无 sidecar、内容等价、准备后 identity | 封存旧 data 材料并为新 v1 receipt 腾出固定槽 |
| `previous_archived` | 旧 receipt/artifact 每项都在唯一历史槽，state directory inode 不变 | 写入新的 v1 `preflighted`，source identity 取准备后值 |
| `handoff_ready` | 新 v1 canonical receipt 与准备身份精确相符，历史证据封存 | 移出准备槽并交给既有协调链 |
| `handed_off`（派生结果） | 活动目录仅有合法新 v1 对象、封存的 `handoff_ready` 匹配、双 guard 下回读通过 | 正常推进原 v1 snapshot/candidate/switch/rollback；不回写封存记录 |

无原 data state 的首个升级走同一路径，旧 inventory 显式为空，不创建伪造的旧 receipt。现有无 userdb 的路径保持原能力边界，本批不为“升级”创建空业务库。

`reserved` 到 `snapshot_ready` 之间的文件创建也须先持久化固定槽计划，文件有已记录 identity 后才允许根据它恢复。rename 已发生但没有足够持久 identity 的孤立对象保留并阻断；这种结果不计为自动恢复成功。

## SQLite 源库准备

### 快照先于写连接

使用 `ime-userdb` 的只读一致 snapshot 能力，在新私有槽生成未迁移、同源 schema 的 standalone 快照，验证完整性并显式结束 backup/read transaction、关闭所有连接，再 fsync 和封存身份。只读访问可能产生 SHM 或零长 sidecar，必须记录前后观察；不能把这种访问宣称为全 family 零写入。

此阶段不得改变源主库与已存在 WAL 的内容；如观察到并发数据变化或无法解释的身份变化，拒绝封存快照。正常 SQLite 创建/更新 SHM 的受限变化与源数据修改分开判断，权限、链接和所有权仍严格检查。保护快照失败、close 失败、空间不足时，不进入维护写路径。[SQLite backup](https://sqlite.org/backup.html)

### 专用维护 API

`ime-userdb` 增加不 create、不 chmod、不 migration、不调用普通 `UserDb::open` 的维护入口，由协调层先证明路径和隔离条件：

1. 持久化 `maintenance_intent` 后，才以 READ_WRITE（不含 CREATE）打开固定已有 DB；禁止 attach、自动 schema 修复和任意 SQL 输入。SQLite 打开时的恢复也属于本次受控写入范围。
2. 核对受支持的源 schema、完整性、日志模式；只支持已验证的 WAL/DELETE 输入，其他模式和准备前的未知 journal 失败关闭。维护连接设置有界等待，沿用现有 5 秒上限，不新增无限重试。
3. WAL 输入通过 `PRAGMA main.wal_checkpoint(TRUNCATE)` 取得完整结果，要求 busy=0 且成功 truncate 的两项 frame count 都为 0；错误、busy、部分结果不能推进。DELETE 输入单独识别，不把非 WAL 的 -1 结果冒充完成。
4. 不持有读事务或未释放 statement 时请求 `PRAGMA main.journal_mode=DELETE`，精确检查返回值；不设置 OFF/MEMORY，不由文件 API 删除 sidecar。
5. 检查源 schema 未变化及完整性，释放所有 statement/backup/blob/transaction，显式 `Connection::close` 并检查结果。close 失败保留未完成状态；不能以析构或 `close_v2` 的延迟释放代替已关闭证据。
6. 重新证明静止，验证相同源 inode、安全 metadata 和无 WAL/SHM/journal；fsync 主文件及 data root。只读重开验证 DELETE、结构、与保护快照内容等价，显式关闭，再复验零 sidecar与最终 identity，才记录 `source_prepared`。

checkpoint 结果和关闭语义依据 [SQLite checkpoint API](https://sqlite.org/c3ref/wal_checkpoint_v2.html)、[SQLite close API](https://sqlite.org/c3ref/close.html)。成功 checkpoint 和成功 close 各自只是步骤条件，均不单独代表准备成功。

维护意图下遇到已验证形态的单库 hot journal 时，先按[数据升级边界的受限恢复合同](../macos-data-upgrade-coordinator.md#维护中断的受限-journal-恢复)只读核验，追加并持久化不可改认的 journal 身份，再交 SQLite 恢复。此追加不推进阶段；恢复与最终准备验证全部完成后才能写 `source_prepared`。准备前的 journal、WAL/SHM 混存、多库标记与未知格式保持失败关闭。当前实现仅取得明确列出的合成资格，不将所有维护中断推断为可恢复。

### 内容等价与物理身份

维护后的主文件字节可合法变化，因此源主文件 SHA-256 不与准备前强求相等。由 `ime-userdb` 提供受支持 schema 的流式内容等价检查：比较 schema 对象、全部持久表/列/记录及 multiplicity，按确定性键与 SQLite storage class 比较值，覆盖内部 sequence、学习、tombstone、配置与同步相关数据；不得只比较行数、活跃词或测试样例。未知 schema 对象/未支持的比较规则拒绝准备，不能忽略它们。

比较只返回固定结果和 schema 分类，不把逐行内容送入 Installer、receipt 或日志；比较失败不得自动恢复 snapshot 覆盖源库。实现前须把支持 schema 的键、rowid/sequence 语义及比较清单变成 `ime-userdb` 合同测试，不能在协调层自造通用 SQL 比较器。

`maintenance_intent` 是唯一允许源主库 length/hash 和已存在 WAL 内容合法变化的窗口；快照阶段仅允许上一节定义的 SQLite 辅助文件变化。维护时源 device/inode/owner/mode/link 仍须匹配，逻辑内容仍须与已封存快照等价；窗口外的源主库或已有 WAL hash 漂移拒绝。重启发现同 inode 的不同业务内容，不能以“SQLite 可能改过”为理由认领。

## 旧事务接续与历史材料

现有 `persist/can_replace` 继续只允许同一 operation。增加独立的接续原语，仅接受准备记录和已证明的终态 inventory，不通过放宽 `can_replace` 来支持跨 operation 覆盖。

逐个把旧 v1 receipt/artifact rename 到 `.radishlex-upgrade-history-v1/<old-data-operation>/data/` 的固定同名槽。保留每个文件 inode、字节及权限；每次 rename 后按目标目录、源目录顺序 fsync，并更新位置证明。原 `.radishlex-upgrade-v1/` 目录始终不移动，guard 身份不变。每个文件只允许“原槽存在/历史槽缺失”或“原槽缺失/历史槽存在且身份匹配”；两处都存在、都缺失、未知对象或目标被占用均阻断，不覆盖或删除。

历史 `SourceDatabase` 等指向运行数据的字段只作历史记录，不能要求把 active DB 也移入历史目录。移动清单只包含该旧事务私有 artifact；旧 receipt、恢复证据与 inventory 一起解释历史关系，不调用旧 API 在新路径上假装原 operation 仍活动。

新 v1 receipt 的 operation 等于新 outer；`previous_operation_id` 等于旧 data operation（首次为 null）。新准备记录另绑定前一 outer；中间发生 repair 等操作时，两条前驱链不得混淆。已支持的 source release/schema 必须由 fresh source 与 sealed payload 证明，不能从前一 receipt 的 target 字段猜测。

handoff 的新目录和回执先独占创建、同步并回读，在 `previous_archived` 追加一次 `handoff_intent`，封存历史根/新 operation 目录身份、canonical 新 v1 回执及文件身份和可选 settings 身份；意图一旦落盘不可改认。当前 settings/Rime 与准备后 DB 均从实物核验；普通 v1 receipt 不增加摘要。新回执从历史固定 `receipt.json` 原 inode 移入活动槽，按目标/源目录 fsync 后回读，再写 `handoff_ready`。保护快照移入历史后，marker 最后原 inode 移为 `preparation.json`；成功返回保持原 guard 的普通 v1 store。无意图绑定的目录/文件即使字节看似正确也不认领，保留阻断。

准备快照移到新 operation 的私有历史槽继续保留，随后既有 v1 链从准备后的 source 创建自己的 snapshot/candidate。两份快照用途不同：前者保护准备写入，后者服务数据 migration；先保持现有核心的路径和 artifact 合同，不在首批合并二者。

空间预算在既有三份 logical snapshot + 64 MiB 基础上，增加一份准备 snapshot、源主库可能增长的上界、settings 副本和维护 journal 余量；使用 checked arithmetic，每个昂贵写入前 fresh 检查。历史已有文件的 rename 不按重新复制计费；不通过删除旧材料腾空间。

## 中断、明确中止与交接恢复

| 中断位置 | 合法恢复或停止结果 |
| --- | --- |
| 准备意图已写、新 outer 未写 | 匹配前一 outer 后创建相同 ID，或在源未维护时明确中止；不生成新 ID |
| snapshot 创建中、无完整封存身份 | 保留临时对象和原 family，阻断；不得认领为可用保护快照 |
| snapshot 封存后、维护意图前 | 重新核验快照和源 family，可进入维护；此时明确中止无需准备写入 |
| checkpoint 部分完成、模式转换中或关闭结果未落盘 | 保持 `maintenance_intent`；新调用重新取锁和静止证明，仅在安全 family、源 inode 和快照关系成立时经 SQLite 恢复/完成准备，并重新比较全量逻辑内容 |
| 源已准备、完成记录未写 | 按维护意图复核完整后置条件再追加准备后身份，不按“能打开”猜测成功 |
| 旧 artifact 部分移入历史目录 | 按预先持久 inventory 与两个固定槽继续唯一剩余 rename；未知组合保持阻断 |
| 新 v1 receipt 已写、准备 marker 仍在 | 只复验同一 receipt 和 prepared identity，封存准备记录并移出新增槽，不重复维护 |
| 准备 marker 已移出、返回前 crash | 新 v1 receipt 与历史 `handoff_ready` 记录交叉核验，幂等认定交接；不能重新开新 operation |
| 已交接后的 candidate/switch/rollback 失败 | 使用原 v1 状态机；准备记录只提供历史身份关系，不修改原 v1 source 字段 |

原批准方案中的明确中止分两种：维护意图前可在证明源业务数据未修改后封存准备记录、保持旧活动槽并结清新 outer；维护意图后必须先证明 prepared source 仍等价、standalone、旧版本兼容，再创建/结清新 v1 `aborted_preserved` 并结清 outer，不能直接回写旧 receipt。准备完成前程序未切换，outer 拟复用 `InstallReceipt::abort_preserved` 的合法终态，不伪造 `programs_restored`。下述兼容复核表明这条主动取消路径不能按原描述直接实施；当前采用后述独立取消证明；guard-bound 组合与取消 Executor 已实现，最终旧程序资格及 UI action 仍未交付。

实施复核发现，现有 v1 的 `aborted_preserved` 必须携带既有 `UpgradeFailureCode`，其中没有主动取消原因；2026-09-25 进一步确认外层 `InstallFailureCode` 也有相同缺口，双层回归测试均拒绝未知取消码及 null 失败码。不能把用户取消伪装成 snapshot/switch/安装失败，也不能在保持旧 reader 兼容的承诺下直接新增未知枚举值。三类真实数据终态共用的封存基础已实现，但不能用于无新 data receipt 的取消。

[准备中止兼容补充设计](macos-preparation-cancellation-compatibility.md)已于 2026-09-25 获项目所有者确认：独立取消证明、完整封存新 outer、受控恢复原 outer 兼容回执及生命周期前驱。它替代本节原定主动取消结清方式，不修改本设计其他已批准部分，也不允许直接人工回写旧 receipt。已实现只表示 `requested` 的取消意图持久化、普通入口阻断及专用源库维护收尾；后者以独立 `source_ready` 证明源保持/等价，原准备与请求记录不改写。2026-09-29 已继续实现取消材料与 outer 兼容封存/恢复，`preserved` 保持活动 marker；10-05 已继续接入取消完整证明、v2 索引、受资格约束的释放组合、专用静止/任务授权、只读 UI 与取消 Executor。B 段未退出，新准备入口、Bridge/action 和独立旧程序资格仍开放。

维护后无法证明内容等价、关闭完成或源安全时，不提供“已中止且可启动”终态。保留原 family、保护快照和记录；从快照替换真实原库属于另行设计的恢复动作，不包含在本方案的自动 fallback 内。此停止结果须向用户明确呈现，不能伪装为普通 retry 可以解决。

交接步骤先写新 v1 receipt，再封存完整准备记录及快照，最后移走阻断 marker；最后一步前后都必须验证不存在“outer 允许 + data 无记录 + 准备未完成”的可启动窗口。出现任何 fsync 错误都不报告成功。

## 终态封存与后续正常 WAL 使用

仅完成准备和新 v1 bootstrap 仍不足以交付：现有 v1 terminal reader 会继续按升级切换现场检查活动库，而正常 runtime 会重新启用 WAL。推荐在新流程内增加明确的终态封存阶段，使旧 source reader 也能在回滚后继续使用；不修改冻结旧二进制，也不要求正常运行放弃 WAL。

该阶段使用独立 `radishlex-terminal-release-v1` 记录，仍采用 256 KiB canonical/严格解析和相同权限规则，固定在活动目录的 `terminal-release.json`，最终保留于本 operation 历史目录。记录绑定 outer/data operation、真实安装版本、数据终态、活动库最终身份、完整 artifact inventory、每项移动身份以及授权释放的结果。它不能用于任何非终态数据 receipt。

顺序固定为：

1. 在双 guard 和静止证明下，以现有精确规则完成 data `completed` / `rolled_back` / `aborted_preserved`，并完成相应外层最终程序验证；outer 仍保持可恢复的非终态。
2. 写入终态封存意图和完整 data inventory，把本 operation 的 data receipt、snapshot/candidate/backup/settings 私有材料逐项移动到其历史 `data/`，保持 inode/字节/权限。活动 `userdb.sqlite3`、settings 与 Rime 不移动。
3. 第 1 步的两端 source/target 兼容验证必须在对应数据 receipt 仍处于固定 v1 槽时完成。封存完成后仅以受控历史验证 API 检查终态证明；不把历史路径传给只接受固定活动路径的旧 host。
4. 历史 inventory 与全部对象持久化后写 `release_ready` 并更新索引。外层 finalization 新增读取该精确证明的分支，仍要求真实双程序 identity 与应安装 release 相符，才持久化 outer `completed` / `rolled_back` / `aborted_preserved`。
5. outer 终态回读匹配后，将 active marker 原 inode 移入历史固定槽并 fsync 两目录。移走 marker 前旧 reader 仍拒绝启动；之后活动目录不含 v1 receipt/artifact，旧 data gate 返回现有 `AllowedNoUpgradeState`，旧 outer gate仍校验源/目标程序身份。界面只有在第 5 步验证后才报告可启动。

`release_ready` 是封存记录的最终字节，是否已释放由 active/history 两个唯一槽和匹配的 outer 终态共同推导，不为补写“成功”修改封存证据。准备中止且未创建新 data receipt 时，记录明确绑定仍有效的旧数据状态或既有历史终态，不伪造本次数据升级已完成。

新 startup/Installer 入口必须识别释放记录并与 outer 及活动目录交叉核对：外层已终结但 marker 还在时只允许完成精确封存，不提供另开事务；active receipt 已不在但无匹配持久历史证明时拒绝。已经授权释放后，活动库长度、内容和合法 WAL 可随正常使用变化，历史快照/receipt 仍严格验证。每个新 operation 重新取得当前源 family，不复用旧内容基线。

这是新增的产品级保留式生命周期，已获仓库实施批准；不能在现有用户现场手动搬走 receipt 解除门禁。必须用冻结 source 39 的真实程序副本验证回滚后启动门禁、正常学习后重启，以及下一次新升级；若旧 source 其他入口仍有固定状态依赖，此方案不具备产品资格，停止扩大实机范围。

## 实施分段与验收矩阵

2026-09-25：A 段已实现。B 段已实现准备记录持久化、至 `source_prepared` 的 SQLite 编排、受限单库 journal 恢复，以及旧终态 inventory 的实物封存和至 `previous_archived` 的逐槽保留接续。准备记录新增可选 `previous_inventory_identity` 和只追加的 `archived_slots`；未使用新字段的原编码保持，旧严格准备 reader 拒绝新字段，原 v1 data receipt 不变。准备及归档 checkpoint 均核验历史实物；旧 data receipt 和实际私有材料按终态位置解释，不用运行库的历史长度否定正常学习。

旧槽归档接续仍位于活动 v1 槽的旧终态；已释放前驱另走只读证明接续，前一 outer canonical 保存和真实双 guard 留待产品接线。缺少活动 receipt 但存在历史目录时仍拒绝猜测首次路径。初始化的未知私有 operation 或临时记录保留阻断；归档中只允许有序前缀和一个尚未记录进度的精确移动，补同步后再追加证明。达到 `previous_archived` 时 marker 和准备快照不移出，普通 reader 继续拒绝。

2026-09-25 后续批次实现新 v1 handoff：新增可选只追加的 `handoff_intent`，封存新回执与目录身份后精确移动，复验后记录 `handoff_ready`，保留保护快照并最后移出 marker。支持新回执已活动、marker 尚在以及 marker 已移出后的 fresh guard 重载；原 v1 编码/`can_replace`/普通 reader 不变，交接后仍由非终态回执阻止启动。首次和三种旧终态、文件/目录同步边界、授权失效、子进程退出、身份漂移和冲突以隔离合成目录验证，不能解释为实机或旧程序资格。

2026-09-25 后续批次实现同一 outer/data ID 的三种合法数据终态的保留封存。`prepare_terminal_release` 在外层非终态时固定实物 inventory，逐槽移入历史 `data/` 并记录 `release_ready`，再发布绑定最终证明的 `radishlex-latest-release-v1` 索引；前驱索引值/身份保留，不以索引单独判定释放。完整 inventory 内嵌于 release 证明，无需再写一份重复清单。若已有 handoff 证明则保留并复验其目录和保护快照身份。

`finish_terminal_release` 在 fresh 外层终态、安装产品及同一完整证明确认后才最后移走 marker；原 v1/store/startup 白名单不变。`load_latest_release` 只读交叉核验已经封存的证明和材料，允许后续正常 WAL/学习/删除改变运行数据。资格仅为真实 SQLite/私有文件和合成产品 port，覆盖文件/目录/记录/索引边界的中断；没有执行真实 outer finalization 或旧程序副本。

2026-09-25 新准备入口已接通已释放前驱：显式 data ID 与最新索引交叉核验，复用 release 中的 inventory，首次 reservation 以 `bind_released_predecessor` 固定证明与索引身份。新增可选 `previous_release_index_identity` 不可改认；无字段编码及原 v1 合同保持，旧严格准备 reader 拒绝新字段。当前源 release/product 与已释放结果一致，重新观察合法 WAL family 并生成保护快照；已释放槽不再移动，`archived_slots` 保持空。准备、归档确认与 handoff 均复验历史，三种初始终态之后的完整准备/升级/释放，以及第三次新 v1 接续使用真实 SQLite/文件和合成产品 port 验证。

明确中止的核心证明与接续已由 10-05 批次承接，C–D 产品接线/独立程序副本资格仍待完成；WAL→DELETE/pager 内部真实断电资格仍开放，B 段尚未退出。09-15 各批结果保留在[前周周志](../devlogs/2026-W38.md)，09-25 各批验证和环境限制见[本周周志](../devlogs/2026-W39.md)。

按以下顺序串行实施，每段完成匹配检查后再进入下一段；支持 schema、历史接续和旧 reader 兼容属于必要工作，不能只交付一个 checkpoint helper。

| 分段 | 实现范围 | 退出条件 |
| --- | --- | --- |
| A：合同与 SQLite | 严格准备记录类型、维护 API、内容等价、显式关闭 | WAL/DELETE、全部受支持源 schema、busy/部分 checkpoint/关闭错误、真实子进程 crash 与数据等价测试 |
| B：持久协调 | guard-bound 准备、inventory、旧槽保留、新 v1 bootstrap、明确中止、终态封存 | 每个文件/目录 fsync、记录和 rename 边界的断点矩阵；新进程重载后精确继续或明确保留阻断 |
| C：产品接线 | Executor、只读投影、startup gate、准备中止、旧 helper 路由、外层终态封存接线 | 新旧 reader 正负对照；双组件在未交接/未封存时拒绝，旧 source 回滚后写 WAL、重启仍允许 |
| D：资格与交接 | 独立合成根、真实 source/target 程序副本、文档和完整门禁 | 同一新 operation 成功链、各失败链、终态后再用新 operation 升级；原输入载体与真实用户目录不变 |

必要矩阵包含：

- 未 checkpoint 的学习、删除/tombstone 与多类持久数据；正常关闭后重开，零长 WAL/SHM，已是 DELETE 的对照。
- 活动 reader/writer、旧进程重新启动、busy/locked、部分 checkpoint、模式转换失败、close 失败、磁盘不足/IO/fsync 失败。
- source、family、snapshot、记录、目录和历史槽的 inode/owner/mode/link/hash 漂移，以及相同字节不同 inode、相同行数不同内容。
- 维护中 SQLite 合法物理变化与非法业务内容变化的正负对照；源逻辑比较覆盖空值、BLOB、文本、数值和重复记录语义。
- 首次升级、前一 `completed`、`aborted_preserved`、`rolled_back`；不同 outer/data 前驱、错误 source/target、重复 ID、旧非终态、部分历史接续。
- 未知新记录版本/字段/阶段、临时残留、丢失 marker/历史证明、旧 reader/旧 Installer、双 guard 冲突、错误 home/root。
- candidate 双端失败、两次 DB rename 中断、post-switch 失败、源版本验证失败再重放；成功和可恢复失败均重开核验学习及 tombstone。
- 新终态后正常学习再次写 WAL，再发起另一个新 operation；不能因先前 hash 已变化而错误拒绝，也不能复用先前 snapshot 冒充本次快照。
- 终态封存各边界的中断，包括 outer 已终态但 marker 未移出、receipt 已移走但 inventory 不全、历史 target 冲突；数据 gate 与 outer gate 任一未满足均不能报告产品可启动。

拟执行检查：相关 Rust fmt/check/test/clippy、`check-macos-upgrade-coordinator.sh`、`check-macos-install-coordinator.sh`、`check-macos-installer.sh`、真实程序副本资格，以及完整 `check-repo.sh`。文档另执行 `check-docs.sh`、`check-text-files.sh` 和 `git diff --check`。资格对所有冻结输入作前后身份比较，合成检查不得表述为真实升级完成。

### 2026-10-08：新准备产品任务入口

Executor 已接 `authorize_source_preparation` / `authorize_preparation_resume` / `prepare_upgrade_source`：先封存旧 outer canonical 字节，绑定不可改认的 `previous_install_evidence` 后持久化 reservation，再创建新 outer；连续双锁连接源库准备、旧槽保留与新 v1 handoff。新证据只扩展外围准备记录，无字段的旧编码以及原 v1 安装/数据回执和 FFI ABI 保持。严格 reader 对未知字段继续拒绝。

已释放取消前驱只可通过完整 lifecycle 证明复用精确旧 outer 原件，不能凭相同字节或残留目录认领。新任务/重开任务需要 fresh 确认、可撤销期限与实际程序/静止观察；未知临时材料保持阻断。成功仅交接非终态数据回执，不复用普通 bootstrap 的首次 data 假设。实现边界见 [Executor](../../platforms/macos-product/installer-executor/README.md#新源库准备任务)，验证见 [W41](../devlogs/2026-W41.md)。独立旧程序资格、WAL/pager 内部断电与 B 段退出仍开放，冻结现场不变。

同日后续接入 handoff 中间位置和完成位置的只读查询，以及 `rebind_prepared_upgrade` 严格数据重绑。固定旧历史/保护快照与可推进的 v1 receipt 分别核验，保留两个前驱 ID、产品、schema、原 artifact 和目录/文件身份；v1 switch 中断沿真实槽位解释。查询和重绑不打开 SQLite 或补同步，不能确认最后一次 rename 的持久化，也不授予执行权限。UI 仍为只读维护投影；下一步固定专用 continuation、fresh 授权和首个 v1 mutation 前的 handoff 持久化重验，再接 Driver/Bridge/action，详细合同见 [Installer 边界](../macos-installer-app-boundary.md#handoff-后的只读检查与严格重绑)。

同日接续准入实现：新增精确 `prepared/preflighted` 任务授权与持有双锁的 `PreparedContinuationTask`，重验 actual 产品/静止和 sealed 历史，补同步 outer 与全部 handoff 移动材料。回归定位并修正 `HandoffReady` 重放未再次同步 data receipt 的遗漏；outer/proof 相同字节 inode 替换阻断。Driver/Bridge action `10` 的完整开放合同已固定，当前仍未知值拒绝；程序、data 与终态执行必须在同一任务内逐检查点复验后再接入，不能把准入结果作为解锁后的执行凭证。详细范围见 [Installer 合同](../macos-installer-app-boundary.md#专用接续准入与待开放动作合同)，验证记录见 W41。

### 2026-10-12：同锁接续执行与进展态恢复

接续任务已连接程序 staging/preserve/逐端 commit、v1 数据协调及成功/失败恢复；数据终态先封存，再持久化匹配 outer 终态，最后释放 marker。进展态和终态封存使用各自严格 reader，重新绑定完整 preparation/outer/data 或 release 并取得 fresh 任务授权；合法回滚状态可接续，未绑定临时材料保留阻断。Core 原 v1 编码、失败码与普通 bootstrap 的空前驱限制保持。

Driver/Bridge/AppKit 已接 `ContinuePreparedUpgrade` / `10`，仅完整交接/封存可提供动作。生产 Bridge 在 authoritative root 与 sealed payload 下重读关系并核验实际程序槽位，再执行同一双锁任务；普通 UI action 不替代任务授权。新准备/取消 dispatch、独立 source 39 正常双程序资格及 WAL/pager 内部断电仍开放，不构成 B 段退出或真实升级完成。实现与验证记录见 [W42](../devlogs/2026-W42.md)。

## 保持当前会话边界后的仓库工作顺位

2026-11-01：完整自动验收已在 `90e7717` 收口，随后完成 Q2 与策略路线复审。项目所有者明确保持当前账户/会话边界，[Q2-E0](macos-source39-qualification-plan.md#q2-e0-决策保持当前账户与会话边界)不进入实验；[F0 来源核查](macos-cancellation-qualification-reader-contract.md#f0-信任来源核查与准入清单)也未找到已选定的可信当前策略来源。生产资格暂不推进，M5 系统操作顺位不变；可继续准备本方案已列出的 WAL/pager 内部故障验证，但不据此关闭 B 段。

本轮只读审计得到三个具体事实：

- [维护实现](../../crates/ime-userdb/src/store/maintenance.rs)的 `MaintenancePoint` 位于 `wal_checkpoint(TRUNCATE)`、`journal_mode=DELETE` 调用前后及 close 周围；这些回调不在 SQLite 内部 I/O 发生时触发。[现有子进程测试](../../crates/ime-userdb/src/store/maintenance_tests.rs)在这些边界 `exit`，不能当作 pager 写入中断或硬件断电证据。
- 维护与 [journal recovery 测试](../../crates/ime-userdb/src/store/maintenance_recovery_tests.rs)的 fixture `Drop` 仍无条件删除根；恢复 fixture 在完成数据库初始化前也没有持有可保留根的完整对象。下一批故障注入前应先修正创建登记、部分构造失败、panic/子进程失败和成功 teardown 的生命周期，避免再次缺失失败现场。
- `ime-userdb` 根为 `forbid(unsafe_code)`，维护连接未指定自定义 VFS；本次检查的维护模块没有现成内部 I/O 注入入口。不能把 observer 的测试钩子当作维护 VFS，也不能为测试移除该安全边界、改生产默认 VFS 或自动新增依赖。

[SQLite 测试说明](https://sqlite.org/testing.html#crash_testing)区分注入 I/O 错误与模拟崩溃后的未同步写入；[VFS 说明](https://sqlite.org/vfs.html#vfs_shims)支持在既有实现上叠加 shim。由此提出以下候选顺序，尚未运行或实施：

| 批次 | 具体交付与验证 | 边界及停止条件 |
| --- | --- | --- |
| W0：故障现场先保留 | 仅修改两组维护测试 fixture：创建即登记合成根，私有权限，部分初始化与失败保留；成功清理先核对本次根身份。新增确定性 panic/构造失败/子进程失败用例，核对 source/snapshot/journal 身份与字节；只拆除预先登记的本次回归对象 | 小型测试可靠性补漏，不改生产 API/SQLite 路径；旧失败根不扫描、清理或重建。精确用例清单及单批最多5分钟、串行一次的命令在实施时固定；失败先诊断，不自动重跑 |
| W1：内部 I/O 测试宿主设计 | 明确怎样在独立测试子进程使用与产品相同锁定 SQLite，观察 `xWrite/xSync/xTruncate/xDelete` 和必要的 WAL shared-memory/锁调用；逐项证明原 VFS 委托、文件角色、数据根限制、事件顺序及触发位置 | 先审 unsafe/FFI、构建与依赖复用的具体边界，未批准不实现。不能让进程级注册影响其他测试/产品；不改变生产维护 API、默认 VFS 或 `forbid(unsafe_code)`，不下载 SQLite 测试工具 |
| W2：先做有界定向故障 | 先以一个小型合成 WAL 源和单一已观察到的内部 I/O 点做无故障对照、一次 I/O 错误、内部进程中断；每个样本独立新根，恢复走真实维护/协调器合同，完整比较合成内容、tombstone、保护快照及身份，保留失败材料 | 触发计数必须非零且证明发生在目标调用内部；未知/未触发不得跳过记通过。I/O 错误不等于崩溃，进程退出不等于丢失系统缓存；该批不宣称断电资格闭合 |
| W3：持久化模型与完整矩阵 | 另审同步边界、未同步写入丢弃/重排/部分写及目录操作的确定性故障模型，再覆盖 WAL→DELETE 与恢复路径，证明可精确继续或保持可诊断阻断；核对全部持久数据而非仅行数 | 完整专项、容量与整仓门禁须逐轮给命令、预算并单独授权。模型测试不等于真实介质断电，也不补 source39 正常运行、策略新鲜度或最终取消资格 |

上述 W0–W3 只表示内部故障验证的依赖顺序。W0 仅限已有工具链、独立合成根与定向检查，W1 的测试宿主边界尚未批准。真实 39/40、用户 Caches/DB、输入源和既有证据保持原状。各项均不作为 [Linux M5 退出](linux-m5-delivery-baseline-audit.md)的前置，实际排期只见 [current](../status/current.md#接下来的事项)。

## 本机连续升级的准备与恢复

2026-12-19 的设计限于本机安装器。目标是在首次准备记录落盘前不占用前驱的正式槽位，落盘后按同一操作接续。保持旧回执格式、双 guard 顺序、启动门禁及数据保留语义。以下规则优先于上文旧写入顺序。

### 缺库的证据

仅本次首装独占创建、核实为空且身份未变的数据根，能在该创建窗口证明尚未建库。其他安装即使只有首装回执也可能已经启动和学习。已验证的数据前驱记录过主库而现在缺失，按原库缺失处理。没有这样的证据则为来源未明。孤立 sidecar、链接、权限异常另作完整性错误。后三者均停止，不创建空库、不迁移、不调用旧版 absent 路径。正常首装仍由产品首次使用时建库，未启动过的安装暂不允许无库升级。

### 写入与中断

| 检查点 | 新任务 | 中断后 |
| --- | --- | --- |
| 取得安装和升级 guard | 重验授权、静止、历史 Product、根、前驱、源库族与空间，分配新操作号 | 旧终态不变，重新准入 |
| 准备私有材料 | 按新操作号暂存旧安装回执副本、需要新建的数据清单与首次准备记录。正式历史槽必须空，已释放或取消的前驱只走原证明链 | 未发布的材料不具备事务权威，原样保留。禁止扫描认领、覆盖、删除或用同号重试。另行确认的新操作可用新号重做，正式槽冲突或旧版固定临时文件仍阻断 |
| 发布 `reserved` | 复核源库族、旧回执、清单与暂存身份，独占改名发布首次准备记录，先同步目标目录再同步来源目录 | 它是接续的唯一依据。重新授权 action 12，核对相同操作号、双产品及全部原件。禁止重新分配操作号 |
| 发布历史目录 | 先确认准备记录耐久，再按其物理身份把暂存目录独占移到旧操作号的正式槽。逐项复核，补做目录同步 | 只在 `reserved` 且旧终态仍在时承认已绑定的暂存位置。每项只能在唯一位置，双有、双无、原件替换、额外成员或任一漂移均停止。历史未就绪前不进入取消保存、SQLite 或程序切换 |
| 交接 | 全部正式材料回读后才写同号新 outer，沿用既有准备、取消和交接 | 完成发布后的旧记录照常读取，未知历史槽不能由本次设计追认 |

暂存路径固定相对数据根。安装回执位于 `.radishlex-install-history-v1/.preparing-<新操作号>/receipt.json`，未释放数据前驱的新清单位于 `.radishlex-inventory-<新操作号>/inventory.json`，首次记录先写 `.radishlex-reserve-<新操作号>.tmp`。三类未绑定暂存材料可能占用空间，保留待另行核验。旧版固定临时文件继续按原规则阻断。已有活动数据终态时允许上次创建的安全空历史根，不据此接受任何历史子项。

准备记录持久化后先发布数据清单，再发布安装回执。反序、占用、重复或身份不符时保留材料。数据清单发布跨父目录，需要同步历史目录和数据根。安装回执目录在同一历史根下改名，重试仍须同步该根。旧版 reader 对尚未完成的发布不能确认前驱时继续阻断。

### 独占改名与验证

程序备份、提交、退回暂存和恢复均使用以已打开父目录为基准的原子独占改名。macOS 使用 `renameatx_np` 与 `RENAME_EXCL`，冲突或不支持即停止。两侧目录身份和文件身份仍须复验，系统调用不能防止同账号在其他时点替换源对象。两个核心保留安全 Rust 边界，平台调用集中在本地小包。常规回执更新仍按原前驱替换合同执行。

隔离验证使用合成字节和目录，在首次发布前后、目录移交间和改名竞争处中断，核对回执、原件和授权。正向用例在进入 SQLite 前停止。本设计不授权真实账户操作、跨启动身份迁移或放行最终取消。

## 进入实机前必须另行确定

仓库实现和独立产品资格通过后，再确定新候选版本/构建身份、唯一 source、当前数据库与旧事务归档清单、准备写入与停止条件，并请求一次新的实机授权。9 月 9 日恢复授权已消费，本方案不授权复跑恢复、直接重试 target 40、手工 checkpoint、删除 sidecar 或搬移冻结材料。

客户端身份与 composition 隐私实测仍等待新升级真正完成。Linux pair、UTM 操作、M5 顺位、后续平台和公开发布保持当前边界。

2026-09-29：取消材料封存、专用外层兼容投影及真实双 guard 的类型绑定桥已实现仓库路径；产品观察仍为合成，未接 Executor/UI，B 段未退出。详细合同见取消兼容补充设计，交付与验证记录见[2026-W40](../devlogs/2026-W40.md)。

2026-09-29 后续：真实终态外围证明与唯一定位索引已增加严格 v2，旧 v1 原格式重放不改写，连续准备支持 v1→v2→v2 并核验完整绑定祖先。首次 v2 的空索引须有对应空历史或精确未释放 inventory 证明，既有历史丢失索引时拒绝。取消类型仍失败关闭，完整取消证明、接续和最终 marker 协调留待下一步；详见取消补充设计的实施状态。


2026-10-05：取消的完整不可变证明、v2 取消索引、类型化历史解析、连续取消及取消后新准备/新 v1/真实终态释放已接入。独立核心释放步骤要求 `QualifiedSource`，原 archive 与请求分别原 inode 保留，请求 marker 最后移走；当前仅有合成 port，尚无真实产品取消释放实现。B 段仍未退出，后续为真实双 guard/产品观察/Executor 接线与旧 source 程序副本资格；WAL/pager 内部断电与全部冻结现场停止线保持。验证见[2026-W41](../devlogs/2026-W41.md)。

2026-10-05 后续：已实现取消释放组合层的真实双 guard、活动旧终态、source 完整身份/schema/取消证明资格绑定，以及资格回调后的产品/静止复验。Executor 提供复用现有安装适配器的程序实物观察；生产静止/任务授权、独立旧程序资格证据提供者及 dispatch/UI 仍待接线，结构化资格对象与隔离合成回归不等于产品资格。下一步及停止线见 [current](../status/current.md)，B 段保持开放。

2026-10-05 收尾：专用 native 静止/容量观察、可撤销任务授权、六类只读 UI 与取消 Executor 双锁执行均已接入。取消任务分为材料保留与最终释放，后者另需完整 proof 授权和显式独立资格；当前没有生产旧程序资格提供者。新准备/handoff 的产品入口与 Bridge/action 仍待完成，保持现有账户和 Agent 会话，不新增用户或切换登录；精确顺位见 [current](../status/current.md)，今日验证及明日事项见 [W41](../devlogs/2026-W41.md#2026-10-06明日事项)。
