---
maintenance: living
status: partial
statusNote: 40-4 的独立 P05C 已有记录，连续 L6 和三个代表恢复边界待发布准备期复核。
---

# Linux M5 交付基线与剩余门槛审计

本文面向 Linux 产品、构建与验收维护者，记录候选、源码约束与 B1–B6 的关闭依据。11 月 1 日的审计起点及只读结果按历史保留，历史清单记录 11 月 22 日的取证。修复候选见下文的 40-4 退出评审材料。执行优先级由[当前状态](../status/current.md)维护，长期退出标准见[路线图](../roadmap.md#m5linux-fcitx5-离线输入与个人化产品)。本文不授权修改冻结 pair、扩大 VM 预算、启动或移动 guest、安装、发布或下载依赖。

**发布准备期复核入口**　先读 [40-4 退出评审材料](#40-4-退出评审材料)与[新环境准入](#下一轮最小实测范围)。下表区分四种身份，旧记录不得转作新候选的通过结论。

| 版本 | 可以引用的范围 | 仍缺的证据 |
| --- | --- | --- |
| `38-1 → 38-2` | 两个 install 中断的共同恢复合同 | 不证明后续版本出具或撤销启动记录 |
| `40-2 → 40-3` | 连续六步、冷启动与 `upgrade_quiesced` 恢复 | `40-3` 普通用户启动遇 `PermissionDenied`，旧 root 探测不覆盖桌面进程 |
| `40-3 → 40-4` | T 的八项自动合同、实物包对、独立 P05C 单次升级、Wayland/X11 与冷启动 | 同一环境的连续 L6、修复版本的三个代表恢复边界及残余问题判定 |
| 仓库 [product.json](../../packaging/linux/product.json) | `26.7.1+41-1` 仅为本次整理时的仓库元数据 | 不属于上述实测包对，按 [source-first](linux-m5-source-first-contract.md) 单独准入 |

## 审计结论

11 月 1 日，项目所有者同意回归 Linux M5，先审交付基线与剩余门槛。起点为干净 `dev / 55325bafcbb06a10b7ae6c5f7b4967c9b0ad1c9a`，领先本地 `origin/dev` 11 个提交，未 fetch。以下四项保留该审计起点的判断。

1. M5-P01–P04、P05A 的历史结果保留；P05B 已有包/事务/startup gate 和自动合同，但第三个代表 crash、连续 L6 与独立 P05C 未闭合。
2. 当时产品元数据为 `26.7.1+40-2`；冻结 L6 是 `38-1 → 38-2`。不能用新代码直接接旧 pair，也不能把旧 pair 的历史结果当作 REV-01/REV-02 新候选资格。
3. 审计起点尚无新 pair 生成入口（后续实现见执行顺序）：旧 builder 固定 source commit、包与 evidence 字节；maintenance refresh 只更新维护程序，禁止产品元数据变化。新基线需要先设计 source 首次建立与终态锚定，再形成同合同相邻 revision pair。[生产 maintenance CLI](../../platforms/linux-product/src/system/host.rs)的 `install` 接受 target-only `.deb`/evidence，不依赖 pair record；可用此既有事务建立 source，避免“必须先有完整pair才能取得source锚点”的循环。这里只确认源码入口存在，未执行安装。
4. macOS Q2、F0、最终取消、WAL 内部故障宿主及 W0 不作为 Linux M5 的默认前置；保留其未关闭状态、guard/gate 和冻结现场。共享隐私与 SQLite 修复则必须由新的 Linux 实际载体复验。

## 候选与兼容边界

| 对象 | 可核实的仓库身份 | 11 月审计时的用途与缺口 |
| --- | --- | --- |
| 历史 L6 source | `55351f2`，`26.7.1+38-1`；包 `09ed1228…69bec`、evidence `fe3d6297…fcf94`，完整值在[冻结声明](../../packaging/linux/l6-release-pair.json) | S2 prior-terminal 的精确已安装源；只支持原历史链。本轮未访问原包、磁盘或外部 evidence |
| 历史 L6 target/case | 声明 target 为 `26.7.1+38-2`，[第三 crash case](../../packaging/linux/l6-upgrade-quiesced-case.json)绑定 `d75818f` 历史 handoff | partial/S2 及相关载体已退役，保留历史未完成记录。新包对的恢复结果见 B3 |
| 首个 source-first 包对 | S `c038602` 为 `26.7.1+40-2`。T `fa3b2c5` 的 [product.json](../../packaging/linux/product.json)为 `26.7.1+40-3`，两者均为 Debian13 ARM64、ABI9、schema9、XDG v1、settings/privacy v1 | S 的通用机源安装已封存，T 实物已用于连续 L6 与独立恢复验收 |
| 首个同合同 pair | R `65a4147` 固定受审 baseline 与正式 seed，D 绑定 S/R/T 及精确 source 字节 | 当时前门使用同一批[已回读材料](../devlogs/2026-W46.md#2026-11-14-t40-3-日终回顾与批次结果)。合同实质变化时重新审阅适用域 |

新 pair 选相邻 Debian revision，目的是复验当前受支持的同合同安装维护主路径，不新增 `38 → 40` 跨合同迁移支持。生产 [artifact relationship](../../platforms/linux-product/src/debian/relationship/version.rs)及[事务身份](../../platforms/linux-product/src/model.rs)均要求相同 data contract；其中包含 Rime 锁。即使 schema9、ABI9 相同，Rime 锁改变也不能豁免。

本次比较旧 pair 的全部 `shared_contract` 字段，仅发现以下两项不同；这不等于已证明二进制或运行行为兼容：

| 字段 | 冻结 pair | 11 月审计的 build 40 product |
| --- | --- | --- |
| `build_number` | `38` | `40` |
| `rime_data_lock_sha256` | `5d5a2959f7d40256ae8b530e9bcaada57cc40d5c2608c49104b2c4a804f6759d` | `5722b2f31769758d392db395e0c367f2a30e189f25e7cc23bf05a3e3385698a1` |

当时 Rime 锁实物 SHA-256 与同期 metadata 相等；schema 的 `enable_user_dict: false`、runtime 隐私修复及锁定 SQLite 升级的仓库结果见 [REV-01/REV-02](product-review-2026-09.md)。当前 Linux 包仍须实测配置、双 FFI 实际链接 SQLite 身份和隐私路由，不从 macOS 产物或 Cargo.lock 推导 Linux 产物通过。

## 11 月 1 日有界只读核验

以下每项执行一次，不是完整 L6 或全仓门禁；均未构建、开 SQLite、创建 evidence 根或访问 VM。Python 禁止写入 bytecode 缓存。

| 入口 | 结果 | 解释 |
| --- | --- | --- |
| `env PYTHONDONTWRITEBYTECODE=1 python3 scripts/linux-product/product_metadata.py validate-source` | exit0 | 当前产品源码/元数据合同通过；不是载体资格 |
| `env PYTHONDONTWRITEBYTECODE=1 python3 scripts/linux-product/l6_release_pair.py validate-frozen-contract` | exit0 | 旧声明仍自洽；不确认外部包或 target 当前合格 |
| `env PYTHONDONTWRITEBYTECODE=1 python3 scripts/linux-product/l6_release_pair.py validate-contract` | exit1，`source/target product contract drifted at build_number` | 对当前 build40 的预期拒绝。独立字段比较另确认 Rime 锁也不同；没有放宽或重跑 |
| `env PYTHONDONTWRITEBYTECODE=1 python3 scripts/linux-product/l6_maintenance_refresh.py validate-contract` | exit0 | refresh 声明有效，不代表当前 root 可构建 refresh |
| 以 `PYTHONDONTWRITEBYTECODE=1` 导入 refresh，调用 `verify_refresh_root(Path.cwd(), require_absent_build_outputs=False)` | exit1，`maintenance refresh must not change target product metadata` | 只读核对 clean repository、修复祖先及 base/current metadata 后拒绝；关闭的只是输出目录 absent 检查，没有禁用产品兼容核验 |

源码核对：[pair](../../scripts/linux-product/l6_release_pair.py)固定 `SOURCE_COMMIT`、`SOURCE_CHAIN_ANCHOR`、source/target版本与完整 shared contract；[refresh](../../scripts/linux-product/l6_maintenance_refresh.py)固定 `80e49ce` base，并要求当前 metadata 与 base 完全相等。因此不能通过只改旧 JSON 的 build/hash 来准入新候选，也不能通过 refresh 携带新 FFI/Rime 包。

## 阻塞清单与关闭证据

下表记录 11 月 22 日对 `40-2 → 40-3` 的审计。此后，B5/B6 在通用 Debian 升至 `40-3` 后发现普通用户启动受阻。修复版本的实物、L6 和桌面验收范围见[普通用户启动整改](linux-p05c-unprivileged-startup.md#旧安装与候选过渡)，接续顺序见[当前状态](../status/current.md#下一阶段linux-m5-交付收口)。

| 编号 | 11 月 22 日证据 | 后续要求 |
| --- | --- | --- |
| B1 新交付链 | 受审 S/R 与后继 T 已固定，`40-2` 安装终态为 `completed`/chain1 | 保持精确 source、receipt、seed、review 与 Git 关系，实机前门重新核对 |
| B2 实际载体与后继构建 | D 的两份 ARM64 `.deb`、两端 FFI、实际 SQLite、执行器及交接清单已核验 | 后续 case 绑定 D 的闭合清单与实物，同一 T 无需为该前门重建 |
| B3 guest 资源与第三 crash | `40-2 → 40-3`的独立 S2 副本已闭合 `upgrade_quiesced`、单次生产 resume 和正常停机。前两个历史 crash 的适用性限于共同安装恢复合同。[恢复记录](../devlogs/2026-W47.md#2026-11-22-upgrade_quiesced-恢复与停机) · [适用性审阅](../devlogs/2026-W47.md#2026-11-22-两个历史-crash-的适用性) | 保留恢复终态的配置、EFI、磁盘和实测证据，独立 P05C 优先复用通用 Debian。更换专机须符合配额并逐项授权 |
| B4 连续 L6 | 同一候选与`40-2 → 40-3`完成 install→upgrade→repair→rollback→remove→reinstall，包含实际 dpkg、双端门禁、依赖和字体、断网、XDG 与重装后冷启动。[六步实测](../devlogs/2026-W47.md#2026-11-22-连续-l6-六步实测) · [冷启动](../devlogs/2026-W47.md#2026-11-22-连续-l6-冷启动对照与留存) | 保留终态与资料，向 M5 出口评审提交同一连续证据链 |
| B5 当前 Linux 产品行为 | P04历史实测早于REV修复，当时目标版本真实隐私/学习/质量复验不足 | 对实际新产品覆盖Wayland主路径、X11适用回归、跨上下文隐私与普通恢复、多session、候选/commit、本地学习/删除/tombstone、Manager同库/重启；只用合成数据，不把安装维护的XDG零写入场景混作学习场景 |
| B6 P05C与退出 | 11 月 22 日尚待独立实机。后续结果见 [P05C 与退出判定](#p05c-与退出判定)。[P05C 方案](../runbooks/linux-p05c-acceptance.md) | 独立 guest 授权验收、适用的常规与专项验证、残余限制与 M5 退出审阅 |

REV-06 的根 Rust 1.80 声明与近期依赖 MSRV 不一致仍开放。新 builder 应固定实际可用工具链及复现条件，不能自报1.80通过；若需要工具链/依赖变更再单独确定范围。当前只确认源码约束，没有测旧工具链或修改支持声明。

## 40-4 退出评审材料

12 月 8 日只读核对 `40-3 → 40-4`，固定 S `fa3b2c5`、R `1ac7e84`、T `1773cae`。实物包对摘要为 `9cc9e24fa89848ddd6546fea2c8bd448ce220ef5d7ac1e369e5508ef08deb12a`。归档中的两份 `.deb`、随附证据、执行器和清单均已复算。精确 T 的常规门禁覆盖八个自动中断合同，可靠性专项通过 22 项。[装配与实物核验](../devlogs/2026-W49.md#2026-12-03-40-4-arm64-离线装配与实物核验) · [常规门禁](../devlogs/2026-W49.md#2026-12-03-精确-t-常规门禁通过) · [可靠性专项](../devlogs/2026-W48.md#2026-11-28-日终回顾与目标提交验证) · [本轮归档核对](../devlogs/2026-W50.md#2026-12-08-40-4-维护证据核对)

### 六步维护与三个代表恢复边界

同一 guest 完成的六步维护和重装后冷启动来自 `40-2 → 40-3`。下表的后续判据用于原始 `40-3` 源包与精确 T 的 `40-4`，连续链须绑定同一 guest、实际 dpkg 与逐步追加的终态回执。各步记录双端启动判定、依赖、字体及合成 XDG 的前后指纹和写入计数。返回旧源时，保留旧版普通用户启动门禁的实际结果。[旧包对六步与冷启动](../devlogs/2026-W47.md#2026-11-22-连续-l6-六步实测) · [启动记录合同](linux-p05c-unprivileged-startup.md#维护端何时撤销和出具记录)

| 核对项 | 现有实机证据及适用范围 | 修复候选需取得的证据 |
| --- | --- | --- |
| 首装 `40-3` | 第二轮 source seed 为 `completed / install / chain=1`，28 项文件、20 项依赖、字体与六处 XDG 缺失前后相符；双端由 root 探测。[首装取证](../devlogs/2026-W48.md#2026-11-28-40-3-第二轮离线首装取证) | 为连续 L6 确认同一合格 guest 的严格未安装起点、原包和首装回执的关系，并记录旧源双端判定。现有 seed 证明 source 身份与首装终态。 |
| 升级 `40-3 → 40-4` | 独立 P05C guest 有单次实际升级、`completed / upgrade / chain=3`、绑定 20 项依赖的启动记录、28 项文件及普通用户双端 `AllowedProduct`。六处 XDG 指纹前后相等，升级期间写入计数为 `null`。[终态补证](../devlogs/2026-W49.md#2026-12-03-40-4-安装终态只读补证) | 在连续 L6 链内取得同等终态，确认旧记录撤销、终态新记录与回执绑定，补齐 XDG 写入计数。 |
| 修复 `40-4` | 旧包对有 `40-3 / completed / repair / same_release / chain=3`，归档索引未找到 `40-4` 的产品同版修复终态。 | 记录单次同版应用、`repair` 终态、载荷复验、新记录绑定本次回执和普通用户双端放行。 |
| 回滚至 `40-3` | 旧包对有 `40-2 / completed / rollback / target_older / chain=4`，归档索引未找到 `40-4 → 40-3` 回滚终态。 | 核对 `40-3` 实际安装及 `rollback` 终态，复核新维护端出具的记录与回执绑定，观察两端旧 gate 的普通用户判定。 |
| 移除 `40-3` | 旧包对移除 `40-2` 后程序缺失、双端 `RemovedProgram`、XDG 保留。归档索引未找到新连续链的移除终态。 | 核对 `remove` 回执、dpkg 与程序实际移除、启动记录撤销、双端门禁探针拒绝及 XDG 保留。 |
| 重装 `40-4` | 旧包对重装 `40-3` 后有双端放行及冷启动。独立 P05C 的 `40-4` 冷启动承接升级回执。[P05C 冷启动](../devlogs/2026-W49.md#d-批冷启动与最终停机) | 从同链移除终态重装 `40-4`，核对 `install` 回执、新记录与双端放行，断网冷启动后复查已安装实物、依赖、字体和 XDG。 |
| `install_prepared` | `38-1` 的历史终态 `679b7e04…c544` 支持 prepared 补齐、单次生产恢复和 XDG 零写入的共同合同。[历史审阅](../devlogs/2026-W47.md#2026-11-22-两个历史-crash-的适用性) | 需要精确 T 用 `40-3` 源包执行首次安装时的适用证据，核对 checkpoint 后包态和阻断、恢复同一 operation 的回执、终态记录和实际双端判定。 |
| `install_artifacts_staged` | 旧 38 系列的独立终态 `7fcef38e…0e3d` 支持暂存后恢复合同，即时回读仍为 `state-indeterminate`。[历史审阅](../devlogs/2026-W47.md#2026-11-22-两个历史-crash-的适用性) | 需要精确 T 用 `40-3` 源包执行首次安装时的适用证据，核对私有暂存、dpkg 未应用、双端阻断及同一 operation 恢复后的回执和启动记录。 |
| `upgrade_quiesced` | `40-2 → 40-3` 从独立 S2 副本取得一次 checkpoint、一次生产 `resume`、一次 dpkg 升级与双端放行，XDG 写入为 0。[旧包对恢复与停机](../devlogs/2026-W47.md#2026-11-22-upgrade_quiesced-恢复与停机) | 在 `40-3 → 40-4` 的独立合格起点补实测，核对 `quiesced` 时源仍在、私有暂存及 guard 成立、dpkg 未应用和双端阻断。获准后验证同一 operation 单次 `resume`、一次 dpkg 应用、终态记录和普通用户双端放行。 |

历史两个 install 中断沿用共同合同的引用。修复版本的现场判定还须覆盖启动记录的撤销、出具与旧版 gate 的实际行为。[矩阵角色与场景](../../packaging/linux/l6-matrix.json) · [新旧证据适用范围](linux-p05c-unprivileged-startup.md#旧安装与候选过渡)

### 下一轮最小实测范围

本机五台 UTM 与六份历史恢复磁盘已于 [12 月 10 日退役](../devlogs/2026-W50.md#2026-12-10-本机-utm-与-l6-恢复磁盘退役)，包含第二轮首装专机。旧 UUID、路径、配额和已有终态只供追溯。不得恢复、克隆、重建或清理旧现场，不续用历史操作授权。

新 Debian 13 ARM64 设备到位后，先确定精确包对与实际执行器，再按[系统操作停止线](../status/current.md#linux-m5-系统操作停止线)逐批申请核验。首批限于新载体的只读前检，记录可追溯初态、身份、资源预算、隔离、独立 P05C 环境与阻塞项。缺少合格环境就停止。[连续 L6 的起点要求](../roadmap.md#m5-收口范围)

载体通过后，再单独申请该 guest 一次离线启动及只读前检。核对 Debian 13 ARM64、仅 loopback、双默认路由为空、严格 `not-installed`、产品状态与 guard 缺失、进程静止、合成 XDG 初态及固定输入身份。产出通过或停止原因，身份、隔离、取证回读或初态异常时保留现场。若沿用本表包对，首个产品操作是一次原包首装 `40-3`，须另有单步授权；在同一 guest 继续余下五步。代表性恢复按各自起点、证据和授权独立执行。[只读前检依据](../runbooks/linux-source-first-assembly.md#v3-seed-只读前门) · [L6 完成条件](../runbooks/linux-l6-package-matrix.md)

### P05C 与退出判定

独立 P05C 的 Wayland/X11、受保护输入、同库个人化和冷启动已有记录。X11 首次跨窗 `13→16` 的触发动作仍未定位，分步复核得到 Qt 取消零增量、Firefox 单选 `16→17`，冷启动六张业务表与候选一致。现有读数不足以确认跨窗故障；退出评审仍需判断是否补一次逐动作取证的窄复核。若出现可重复的单次选择多记或取消后写入，再针对该路径定位。M5 退出仍待`40-3 → 40-4`的维护链和代表恢复证据闭合后评审。[分步对照](../devlogs/2026-W49.md#x11-登录同库持久化与选词差异) · [冷启动与停机](../devlogs/2026-W49.md#d-批冷启动与最终停机)

## 执行顺序

以下为既定证据依赖。source 构建、seed、R 和 target pair 的记录见[装配 runbook](../runbooks/linux-source-first-assembly.md)及[日终周志](../devlogs/2026-W46.md#2026-11-14-t40-3-日终回顾与批次结果)。各步已取得的证据见上表，实际接续顺位见[当前状态](../status/current.md#下一阶段linux-m5-交付收口)。

1. 固定新 pair、包和执行器的精确身份，准备只读实机前门。连续 L6 须从严格未安装起点开始，旧 P05C 升级链和 source seed 均不能代替。
2. 前门与新 case 的身份绑定可审阅后，另行申请实际 VM 与首项操作授权。
3. 按固定新 pair 审定三类代表 crash 的覆盖与旧证据适用域；旧 upgrade_quiesced 现场不可续跑，该边界在新 pair 实测。完成同一 guest 连续六步的 L6（五类操作，首装与重装均为 `install`），不以旧分散结果拼接。
4. 独立 P05C 已有 `40-4` 记录。按实际候选审阅范围，换候选或有缺口时在独立环境逐批授权复验，保留前轮证据。实测当前候选的 Wayland/X11 输入、多 session、隐私与普通恢复、学习/删除/tombstone、Manager 同库与重启。安装维护零写入与学习写入分别取证。无法取得独立环境时记录具体阻塞。
5. 汇总独立 P05C、适用门禁与残余限制，关闭阻塞退出的严重缺陷后评审 M5 退出。

当前交付范围止于固定 Debian13 ARM64 本地 `.deb`。macOS 遗留不作为 M5 退出条件。其余五个真实 crash、额外平台、同步开放、公开发布及无新热点的性能优化后置；不扩建 VM 或通用验收框架。只有新候选真实失败直接阻塞出口，才新增修复及相关回归，不重设计已通过合同。旧 evidence、pair、JSON 和失败材料不改写，本次规划维护没有重新执行以上任何步骤。

## 验证与停止线

11 月 1 日只读审计的范围限于上述检查及文档、文本和 diff 检查。`90e7717` 的完整自动通过作为仓库历史结果；旧 T `fa3b2c5` 的常规与可靠性专项见[11 月 14 日周志](../devlogs/2026-W46.md#2026-11-14-t40-3-日终回顾与批次结果)，实机结果见 B3/B4。

后续实施先执行与实际变更匹配的格式/静态/定向检查；新pair的actual包与ARM64 ELF需真实目标环境。完整门禁、L6 与 P05C 分别说明命令、预算和资源影响，按[授权范围](../agent-collaboration.md#授权范围)执行。完整验证授权覆盖同一修复闭环，实机步骤仍须逐项批准。保留所有既存失败和冻结材料，不触碰真实用户XDG/DB或macOS 39/40现场；不推送或发布。
