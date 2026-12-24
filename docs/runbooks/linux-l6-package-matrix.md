---
maintenance: living
---

# Linux L6 Debian Package Matrix Runbook

本文定义 M5-P05B 的隔离 Debian 13 ARM64 L6 执行顺序、输入冻结、崩溃恢复、只读探针、证据格式和逐步授权边界。读者是准备或执行 Linux package transaction 验证的维护者。本文不授权创建或修改虚拟机、不提供公开 installer、不允许复用 P04 guest，也不授权运行 `apt`、`dpkg`、维护 CLI、启停 Fcitx/Manager、修改用户 XDG 或清理失败现场。

机器真相源是 [`packaging/linux/l6-matrix.json`](../../packaging/linux/l6-matrix.json)，仓库门禁是：

```bash
./scripts/check-linux-l6-contract.sh
./scripts/check-linux-l6-controller.sh
./scripts/check-linux-l6-release-pair.sh
./scripts/check-linux-l6-maintenance-refresh.sh
```

四个入口分别验证 matrix format、compile-isolated controller、release-pair 与 package-preserving maintenance-refresh 构建/证据合同；入口自身都不连接 guest、不读取真实 `/proc`、不执行 package mutation，也不能单独证明下述真实 pair、refresh handoff 或 L6 已通过。

## 当前执行状态

历史 `40-2 → 40-3` 包对的执行记录见[连续 L6 与冷启动](../devlogs/2026-W47.md#2026-11-22-连续-l6-六步实测)、[`upgrade_quiesced` 恢复与停机](../devlogs/2026-W47.md#2026-11-22-upgrade_quiesced-恢复与停机)及[旧两项 crash 适用性审阅](../devlogs/2026-W47.md#2026-11-22-两个历史-crash-的适用性)。P05C 使用[独立验收方案](linux-p05c-acceptance.md)，授权与停止线见[当前状态](../status/current.md#linux-m5-系统操作停止线)。

`40-3 → 40-4` 的连续六步、冷启动对照与三个代表恢复边界仍按[九项证据表](../remediation/linux-m5-delivery-baseline-audit.md#六步维护与三个代表恢复边界)核验。独立 P05C 的升级与冷启动不能替代主序列。仓库元数据 `41-1` 与[历史包对](linux-source-first-assembly.md#当前版本与历史包对的检查)分别验证，不能冒充已测包对。

[本机 UTM 与历史恢复磁盘已退役](../devlogs/2026-W50.md#2026-12-10-本机-utm-与-l6-恢复磁盘退役)。下文旧资产、快照身份、工具命令、批次计划与故障现场均只供追溯，禁止复跑、恢复、清理或重建。发布准备期从[新环境准入](../remediation/linux-m5-delivery-baseline-audit.md#下一轮最小实测范围)开始。

旧包对的[逐次实测](../archive/linux-l6-matrix-history.md#旧包对逐次实测)、[安装维护记录](../archive/linux-installation-history.md)与[跨重启取证](../archive/linux-l6-boot-history.md)仅供核对证据来源。各次独立 clone 的结果不能拼接成同一 guest 的连续 L6。

<a id="当前本地资产登记非发布证据"></a>

### 历史本地资产登记（非发布证据）

旧 VM、磁盘、独立取证目录及 manifest 的对应关系见[退役载体登记表](../archive/linux-l6-utm-history.md#退役载体登记表)。登记表只反映当时的运维角色，不能证明资产仍在或具备本轮输入资格。退役记录见[资产生命周期账本](linux-l6-asset-lifecycle.md)。

## 1. 环境身份

L6 使用满足本次初态的独立可丢弃 guest，与 P05C 分离。P04 及其他退役载体均禁止复用、克隆或恢复。环境必须满足以下条件。

- Debian 13 `trixie`、ARM64、multiarch `aarch64-linux-gnu`；
- 专用用户固定为 `radishlex-l6`，home 固定为 `/home/radishlex-l6`；
- `radishlex` 初始 dpkg 状态为 `not-installed`，`/var/lib/radishlex/install-v1` 初始不存在；
- P04 staging、backup、userdb、导入导出文件和临时服务均不在该 guest；
- dependency 与取证工具安装完成后冻结 base snapshot，正式 matrix 阶段关闭网络；
- hypervisor、guest image digest、CPU/内存、磁盘、内核、`/etc/os-release`、dpkg status hash 和 snapshot ID 进入会话记录。

不能以容器中的成功结果替代 VM：容器可复验 package lifecycle，但不能覆盖真实 procfs、桌面 session、Fcitx daemon、system font cache、重启与用户域隔离。P05C 仍使用另一个独立 guest，不把 L6 故障现场提升为日常输入验收环境。

## 2. Snapshot 拓扑

至少保留以下不可混用的 snapshot：

| Snapshot | 现场 | 用途 |
| --- | --- | --- |
| `S0-clean` | dependency 已冻结；RadishLex package/state/XDG 均 absent | 首次安装、remove 后对照和 crash case 起点 |
| `S1-source-installed` | source terminal completed；未启动产品 | upgrade/crash 起点 |
| `S2-source-data` | source installed；专用用户已有合成 XDG fixture | 主序列数据保留起点 |
| `S3-target-installed` | target terminal completed；合成 XDG 未变 | repair、rollback 与 startup 负向 |

每个 crash scenario 必须从声明的 snapshot clone 开始，取证完成后按本轮授权处理该 clone。授权前保留现场，不动历史冻结材料。不得让 crash receipt、dpkg half-state、operation staging 或测试注入继续进入主序列。

上表只定义快照角色。新一轮须逐项记录实际身份、内容摘要、只读来源与可写副本的隔离关系。对照时不得直接打开原库引发 WAL 或 SHM 变化。历史事故见[退役快照与指纹](../archive/linux-l6-matrix-history.md#退役快照与指纹)。

## 3. Release pair 冻结

本轮包对须按 [source-first 合同](../remediation/linux-m5-source-first-contract.md)绑定实际 S/R/T，单独取得装配和准入证据。旧 `38-1 → 38-2` 命令及 maintenance refresh 仅说明历史构建合同，禁止重放。

source 和 target 必须来自两个不同 commit 的真实载体。禁止复制改名、手写 evidence 或用同版本重建物替代 terminal 前态。按[装配手册](linux-source-first-assembly.md)核对本轮输入。私有 handoff 只做构建、验证与原子交付，不安装包、不运行维护或验收 CLI、不连接 guest、不读写用户 XDG。准备构建环境、下载依赖和修改全局工具链须另行授权。

[旧包对构建入口](../archive/linux-l6-matrix-history.md#旧包对构建入口)只供查证。核验载体时逐项检查以下条件。

1. source 输入必须是 committed chain anchor 指定的 package/evidence：absolute canonical single-link `0644` regular file，文件名、size、SHA-256、canonical evidence 与 evidence 内 package identity精确；
2. helper 只向私有 absent staging directory 做 exclusive copy、固定 `0644` 与 file/directory `fsync`；任何同版本重建字节、evidence 漂移或额外文件都在 target 构建前失败；
3. target 使用 source commit 的 clean descendant与相邻 Debian revision `N+1`，并保持相同 product/build、ABI v9、userdb schema v9、XDG/settings/privacy/RimeData contract；
4. 只有 target 从干净源码构建 Manager、system-profile addon、rootfs、`.deb` 和 evidence并通过 L1-L5；source 不运行 Manager/addon/rootfs/package 构建；
5. target commit 同时构建 production maintenance、只读 artifact verifier 与 compile-isolated acceptance ELF；记录 compile identity、commit、size、SHA-256 与 AArch64 loader；
6. target production `radishlex-linux-artifact-verifier` 必须逐侧读取 staged source/target actual `.deb` 与 evidence；两侧都通过后才形成 record并重哈希完整 handoff inventory；
7. artifact pair 后续在新 guest 固定进入 `/var/tmp/radishlex-l6-inputs`，复制后改为 root ownership，再由 maintenance production verifier 重新打开和取证。

后续按[单 artifact 与 target](linux-source-first-assembly.md#单-artifact-与-target)核验 S 原件与 T 的 production、verifier、acceptance 三个角色。要求三者的摘要互异，AArch64、固定 loader、编译标记、权限和链接数逐项合格。逐侧核对实际包，重验输入、源码状态和清单，落盘同步后只允许 no-replace 发布。任何漂移都停止。只记录必要的版本、提交、摘要和角色信息，禁止导出绝对构建路径、进程详情或用户内容。

相同 build number 下，Debian revision、manifest、control、package 和 evidence 摘要必须分别区分两侧。此处只验证相同数据合同的本地安装维护，不证明跨 schema 升级或公开发行兼容。

旧 `radishlex-linux-l6-release-pair-evidence-v1` 对两个 executable 的规定见[旧包对封装格式](../archive/linux-l6-matrix-history.md#旧包对封装格式)。

旧版重建的字节差异与六轮包对的摘要见[六轮构建与差异](../archive/linux-l6-matrix-history.md#六轮构建与差异)。

### 3.1 Package 冻结后的 maintenance refresh

本节限于 [`debian13-arm64-maintenance-refresh-v1`](../../packaging/linux/l6-maintenance-refresh.json) 的历史合同，不适用于新 source-first 链。冻结后的 package 和 pair record 不得改写、重建或在失败现场热替换。核验时绑定 base record、target package、target evidence 及旧 production ELF 的登记摘要。refresh root 须为包含指定修复、与原 target 产品元数据逐字段一致的干净后继。固定输入及命令见[旧维护程序构建入口](../archive/linux-l6-matrix-history.md#旧维护程序构建入口)。

builder 先验证并exclusive-copy三份 `0644` single-link frozen input，再在Debian 13 ARM64、offline Cargo模式下只构建 `--no-default-features` production maintenance与临时actual-package verifier。旧target `.deb`由新production parser再次解析；handoff仅包含旧record、旧target package/evidence、build environment、新maintenance和canonical `radishlex-linux-l6-maintenance-refresh-evidence-v1`。新ELF必须是 `/lib/ld-linux-aarch64.so.1` 的AArch64 ELF、与旧ELF hash不同且不含acceptance markers。完整inventory通过后，Python verifier在同文件系统no-replace rename、同步父目录并发布后重验；不构建Manager/addon/rootfs/package，不产出acceptance executable，也不运行maintenance CLI、guest或dpkg。

历史[修复、回滚、移除与重装记录](../archive/linux-l6-matrix-history.md#修复回滚移除与重装)分别对应独立 clone 和 receipt。

## 4. 证据 envelope

八个 checkpoint 的完整 session 格式与 [M5 退出门槛](#10-l6-完成与后续)分开核对。后者要求八项自动合同与三个代表场景的真实证据。只登记实际取得的 envelope，未实测项保留缺口，禁止用自动结果代填。

每个 crash case 先由 controller 产生一个 `radishlex-linux-l6-checkpoint-evidence-v1` canonical JSON envelope；完整 L6 session 再把八份 checkpoint envelope 与主序列/probe 结果收敛进唯一 session envelope。session 至少绑定：

- matrix format/profile 与仓库 commit；
- guest/snapshot identity；
- source/target/maintenance executable 身份；
- 每步随机生成的小写 32 hex operation ID 的 hash，不记录原值；
- mutation 前后 dpkg package tuple、`dpkg --audit` 分类和 product inventory；
- receipt 的 format、operation kind、state、failure 与 terminal 分类，不复制 receipt 原文和 staging 路径；
- Manager/Fcitx startup decision/error/state；
- dependency/font family/glyph/owner 结果；
- XDG fingerprint、进程静止结果和系统重启边界；
- 执行者授权时间、命令退出分类和停止线事件。

证据不得包含 `.deb` 正文、receipt operation ID、绝对构建路径、PID、`/proc/*/maps` 正文、dpkg stdout/stderr、用户词、选择事件、导入导出内容或真实用户目录内容。

checkpoint envelope 只保存 matrix/build/scenario/checkpoint、repository/guest/snapshot identity、operation ID SHA-256、授权/fault/termination 分类、完整 process group 清空结论和 expected terminal。固定 writer 使用 deny-unknown-fields 的 canonical pretty JSON 与末尾换行；不接受调用方提供输出根。合成门禁验证该格式，但不会写固定 evidence root。

## 5. XDG 对照

package mutation 与用户态产品启动必须分开取证：

1. `S0-clean` 中五个固定 XDG 路径均不存在；首次 install terminal 后、任何产品进程启动前仍必须全部不存在。
2. 首次 install 零写入通过后，另行授权在专用用户域创建合成 fixture，形成 `S2-source-data`。fixture 只能包含公开合成词、合成 settings/privacy 和无敏感内容的数据库状态。
3. fingerprint 对每个固定节点记录相对路径、类型、uid/gid、mode、size 和 SHA-256，不导出文件正文；SQLite 同时纳入 `-wal`/`-shm` 是否存在及一致快照规则。
4. upgrade、repair、rollback、remove、reinstall 的前后 fingerprint 必须逐项相同；Fcitx profile 也必须不变。
5. startup smoke 导致的合法用户态写入只能发生在独立 clone，并与 package mutation 零写入证据分开。

固定范围为：

- `/home/radishlex-l6/.local/share/radishlex`；
- `/home/radishlex-l6/.config/radishlex`；
- `/home/radishlex-l6/.local/state/radishlex`；
- `/home/radishlex-l6/.cache/radishlex`；
- `/home/radishlex-l6/.config/fcitx5/profile`。

上述五条是矩阵固定检查范围。按[候选包对审计](../remediation/linux-m5-delivery-baseline-audit.md#六步维护与三个代表恢复边界)另核对本轮全部路径及写入计数。指纹一致只说明对照时状态相同，写入计数为 `null` 时不能判作零写入。

## 6. 主事务序列

[矩阵](../../packaging/linux/l6-matrix.json)的六个步骤对应五类操作。首装与重装均属于 `install`。下表的步骤 ID 用于识别场景。每次实际执行都使用新的 operation ID，并遵循“只读 preflight → 单步授权 → mutation → 只读 postflight → 记录结果”。不能一次授权整条序列。

| 顺序 | 步骤 ID | 前态 | Artifact | 终态 | 必须证明 |
| --- | --- | --- | --- | --- | --- |
| 1 | `install_source` | absent | target=source | source completed | dependency、完整 inventory、XDG absent、按[启动身份](#startup)记录双端判定 |
| 2 | `upgrade_target` | source | source→target | target completed | version 增序、无重复 mutation、XDG fingerprint 不变 |
| 3 | `repair_target` | target | target=target | target completed | 同版重新应用、程序身份恢复、XDG 不变 |
| 4 | `rollback_source` | target | target→source | source completed | version 降序、source 精确恢复、XDG 不变 |
| 5 | `remove_source` | source | source→absent | remove completed | package/product tree absent、startup failed closed、XDG 保留 |
| 6 | `reinstall_target` | absent | target=target | target completed | target 精确恢复、历史 receipt 追加、XDG 保留 |

每个 terminal 后必须确认 guard 未被持有、`receipt.json.tmp` 不存在、current operation slots 与 receipt 精确匹配。operation staging 和历史 receipt 全部保留；本 runbook 不定义清理成功现场。

## 7. Crash/retry matrix

format v1 固定八个自动合同。前三项为代表实机边界，证据适用范围见[九项表](../remediation/linux-m5-delivery-baseline-audit.md#六步维护与三个代表恢复边界)。

| 场景 ID | Checkpoint | 预期恢复 |
| --- | --- | --- |
| `install_prepared` | `prepared` | resume 后 completed |
| `install_artifacts_staged` | `artifacts_staged` | 重验 staging/quiescence 后 completed |
| `upgrade_quiesced` | `quiesced` | 重验 relationship 与静止后 completed |
| `upgrade_before_dpkg` | `package_mutating_before_dpkg` | 重取 snapshot 后单次 apply |
| `upgrade_after_dpkg` | `target_applied_before_proof` | 识别 target 已安装，不重复 apply |
| `upgrade_rollback_required` | `rollback_required` | source restore 后 rolled_back |
| `upgrade_before_source_restore` | `source_restoring_before_dpkg` | 重验 source/静止后 restore |
| `upgrade_after_source_restore` | `source_applied_before_proof` | 识别 source 已恢复，不重复 restore |

checkpoint controller 必须是显式 acceptance 构建身份，以不可由 production runtime 环境变量开启的编译边界实现。它在固定 checkpoint 持久化后通知外部 controller 并暂停；controller 只终止该测试的完整 process group，确认没有遗留 dpkg child 后再执行 resume。禁止：

- 轮询 receipt 并依赖竞态发送信号；
- 替换 `/usr/bin/dpkg`、修改 `PATH`、注入 shell/wrapper 或放宽 program identity；
- 使用 `--force-*`、手工改 dpkg status、手工改 receipt 或删除 staging 让恢复“通过”；
- 在同一 clone 连续执行多个 crash case。

实现位于独立 `platforms/linux-l6-acceptance/` crate。production crate 的 `l6-acceptance-checkpoints` feature 默认关闭，production main 只连接 disabled sink，不识别 acceptance 参数；acceptance worker 通过继承 pipe 发送 typed checkpoint 并暂停。controller 创建独立 process group，命中后用固定 `/usr/bin/kill` 发送 `SIGKILL`，等待 worker signal 终止，并连续复验 `/proc/*/stat` 中 group member 为零且没有 `dpkg` child，满足全部条件后才允许写 evidence。`crash` 命令还必须同时具备 `--authorized-l6-crash` 与 production mutation/data-preservation 授权；本节仍不构成运行授权。

### 实机输入与恢复判据

repository-only `l6_guest_case_contract.py`现把实机case共同输入固定为UTF-8 bytewise canonical inventory，环境文件只接受`build-environment.json`；guest-agent exit/stdout/stderr只保留为观察量，缺少非空canonical result/evidence文件回读一律失败关闭。startup预期按状态拆分：fresh absent固定`FailedClosed/ReceiptMissing/no receipt`，remove terminal固定`FailedClosed/RemovedProgram/completed`，合法stale guard固定`MaintenanceRequired/ActiveGuard/no receipt state`。第二个case固定target-only staged前态；第三个`upgrade_quiesced`固定chain 2、source/target双staging、source仍installed且双proof absent，恢复必须重新验证relationship与静止后仅apply target一次。对应Rust回归从source completed真实状态机进入quiesced并以fresh port闭合上述语义。合同进入默认L6/repository门禁，不替代每个clone的identity、hash、权限、断网与现场文件回读，也不构成系统动作授权。

核对旧证据时，分别查阅[首次安装中断](../archive/linux-l6-matrix-history.md#首次安装中断与启动控制)与[退役载体启动诊断](../archive/linux-l6-matrix-history.md#退役载体启动诊断)。只有单独取得本轮授权和新现场证据，才可判定对应恢复路径。

## 8. 系统、字体与 startup probe

### Package 与 process

- dpkg status 必须接受 `install|hold ok installed`，拒绝 reinstreq、deinstall、half-*、unpacked 与 trigger 中间态；
- installed control `Depends` 与 terminal actual evidence 精确相同，所有直接依赖满足版本/architecture；
- Manager、addon、双 FFI、RimeData、metadata、desktop/icon/doc 与 manifest 的 owner/mode/link/size/hash 精确；
- mutation 前 Manager/Fcitx 及映射固定产品 inode 的进程均不存在；procfs 不可读、畸形或竞态不确定即停止。

### 字体

- `fonts-dejavu-core` 必须由 dpkg 证明 installed，并由 fontconfig 解析 `DejaVu Sans`；
- `fonts-noto-cjk` 必须由 dpkg 证明 installed，并解析 `Noto Sans CJK SC`；
- font file owner 必须回到对应 Debian package；Latin/数字样例 `RadishLex ABI v9 12345` 与中文样例“萝卜词核中文输入”均具有 glyph coverage；
- payload 仍只能携带固定 Material Icons，不能因 probe 失败复制字体或调用私有 `fc-cache` 修补现场。

### Startup

每步分别绑定操作、安装版本、执行器、调用身份及双端实际结果。Manager 和 Fcitx addon 必须各自得到 `AllowedProduct` 后才可进入 Flutter/Engine/XDG/Rime。根用户探测无法证明普通账号可用。

| 已安装终态 | 验收身份与预期 |
| --- | --- |
| 首装 `40-3`、恢复到旧源 | 原 seed 只证明 root 探测。另记旧 gate 的实际普通用户判定，旧程序遇 `PermissionDenied` 时保留拒绝与未覆盖项 |
| 升级、修复、重装 `40-4` 及重装后冷启动 | 在普通账号核对双端 `AllowedProduct`，验证新启动记录绑定本次 receipt、实际组件和依赖 |
| 回滚到 `40-3` | 分别核对新维护端的记录和旧程序实际判定。旧 gate 不会因新记录自动获得普通用户放行资格 |

应放行而拒绝或无法确定身份时停止并保留现场，提交 [M5 审计](../remediation/linux-m5-delivery-baseline-audit.md#六步维护与三个代表恢复边界)判定。不得改用特权探测计作通过。其余状态按以下规则验证。

- nonterminal/crash：两端均为 `MaintenanceRequired` 且用户域零写入；
- completed remove：两端均失败关闭，不能回退 development staging；
- 错误 sibling 与 preload interposition：必须在业务初始化前失败关闭；
- startup 负向测试使用独立 snapshot，不污染主序列的 XDG 零写入证据。

## 9. 每步授权与停止线

下列动作必须分别取得当次授权：

- 创建/克隆 VM、安装 dependency/取证工具、创建专用用户或写入 artifact input root；
- 执行每一个 install、upgrade、repair、rollback、remove、reinstall；
- 启用 acceptance checkpoint、终止 process group、resume 或恢复 snapshot；
- 启动/停止 Manager、Fcitx、桌面 session，或修改 Fcitx profile；
- 重启、注销、网络切换和任何现场清理。

出现以下任一情况立即停止并保留 clone：guest identity、artifact hash、dpkg config/status、receipt/guard/tmp、operation ID、process quiescence、dependency/font、XDG fingerprint、startup decision 或 expected terminal 不匹配；命令超时、输出溢出、权限不足、未知 lifecycle 也不能自动重试或降级。

创建或启动新载体后复核宿主登记、实际文件与运行状态。传输返回码和空输出均不能证明成功。核对关键 package、receipt 和 dpkg 状态的原始字节，结构化检查须有独立可靠的退出判据。长命令结束时确认维护进程退出，再联合 canonical receipt、dpkg status/audit 和完整 package inventory 判定。缺少必要事实立即停止。

传入脚本和探针的 owner、mode 一律须重验。新 clone 先创建 root 所有的 `0700` 私有目录，受控复制为 `0600` 单链接普通文件，使用前独立复核 owner、mode、链接数、size 和 SHA-256。目录按真实目录和非符号链接核验，不套用文件的单链接条件。

正式只读preflight使用以下持久化控制合同：

1. 检查开始前以`O_EXCL`创建root-owned `0600` attempt marker，已存在即停止，不覆盖或重跑。
2. 在`pair`、`artifacts`、`package`、`dependency-font`、`receipt`、`startup`、`xdg`、`process`、`postflight`前写入固定phase；phase文件不得包含operation ID、用户路径正文或敏感数据。
3. 正常通过或任一失败退出都必须以临时文件、file `fsync`、原子rename和父目录`fsync`写terminal result，固定分类为`passed`、`predicate_failed`或`transport_inconclusive`，并保存最后phase；写证据失败仍按`transport_inconclusive`停止。
4. 宿主必须回拉并验证attempt、terminal result与实际执行脚本的size/hash；`utmctl exec`返回码、stdout/stderr只能作为诊断。terminal result缺失或不一致时不得推断具体predicate、自动修复或复用该clone。

该合同只修复取证可判定性，不放宽任何package、receipt、startup、XDG、进程或断网predicate，也不授权启动guest或执行transaction。

每次启动后、写入 artifact input 或生成 operation ID 前，须在 guest 内核实仅 loopback、目标接口 down、IPv4/IPv6 主路由表均为空。配置和事后断网都不能证明从启动起全程离线。状态不明立即停止。旧案例见[传输异常](../archive/linux-l6-utm-history.md#传输与网络异常)和[离线配置误判](../archive/linux-l6-utm-history.md#离线配置误判)。

### 跨重启恢复与结果缺失

按[跨重启恢复](../linux-installation-maintenance-boundary.md#跨重启恢复与状态判定)核对同一 operation 的 receipt、私有 staging、守卫、静止、XDG、断网及实际包管理状态。checkpoint 的 prior boot 和本次取证的 fresh boot 必须分别绑定。原始 operation ID 只留在 guest 内，宿主只接收摘要。独立授权的单次 resume 开始后，缺失终态即按不确定状态冻结。

只读探针缺少结果时，冻结原 attempt 和现场，禁止补拉、自动重跑、修复、清理或停机。独立获准的只读消歧只能依据稳定回读与原始证据判定，`completed` 和 `artifacts_staged` 须互斥且有完整依据。其余一律记为 `state-indeterminate`。正常停机仍须另行授权。旧案的[故障诊断与取证记录](../archive/linux-l6-boot-history.md)不提供新现场命令。

`upgrade_quiesced` 旧场景的[注册壳、迁移和处置过程](../archive/linux-l6-utm-history.md#第三个恢复场景与注册壳)仅说明历史约束。新载体须从本轮授权和实际身份重新核验。

## 10. L6 完成与后续

P05B 的 L6 退出同时要求以下证据。

1. 同一新 guest、同一包对和连续会话完成六步主序列。
2. 字体与依赖、启动放行与拒绝、XDG 零写入及保留、真实进程与包管理器生命周期、断网和重启对照通过。
3. 八项中断场景的矩阵、控制器、中断点和恢复自动合同全部通过。
4. 实机覆盖 `install_prepared`、`install_artifacts_staged` 和 `upgrade_quiesced` 三个代表恢复边界。其余五项实测留作后续加固，不阻塞 P05B 或 M5 退出，未测项不能标为实机通过。

验收完成后继续遵守以下限制。

- 不清理 operation staging、receipt、artifact input 或 evidence；
- 不复用 L6 guest 作为 P04/P05C 日常环境；
- 不推送、创建 tag/Release 或发布 apt repository；
- 不自动修改 Fcitx profile或代表用户完成输入交互；
- P05C 先核对已有证据的版本适用性。需要补验时使用独立 guest 并重新逐步授权。
