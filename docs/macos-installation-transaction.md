---
maintenance: normative
---

# macOS 程序安装事务

本文定义 RadishLex M4-P03 双 bundle 安装、升级、修复和默认程序移除的外层事务核心，读者是 `ime-product-install`、Installer、Manager/InputMethod startup gate 与 macOS 平台适配层维护者。本文不展开 Installer UI、真实用户目录操作、Apple 凭据、签名实现、数据 migration SQL 或历史验证流水；UI/驱动见 [macOS Installer App 边界](macos-installer-app-boundary.md)，分发载体见 [ADR 0008](adr/0008-macos-installation-carrier.md)，数据升级仍见 [macOS 数据升级协调器](macos-data-upgrade-coordinator.md)。

## 职责分层

```text
RadishLex Installer.app
  ├─ 展示 operation、目标、进度和稳定错误
  └─ 要求用户手动切换输入源、关闭 Manager
                         │
                         ▼
macOS installation adapters
  ├─ InstallAdapter 固定路径、签名/manifest 与 staging bundle
  └─ InstallCoordinatorAdapter 绑定外层/data receipt、双 guard 与恢复顺序
                         │
             ┌───────────┴───────────┐
             ▼                       ▼
ime-product-install         ime-product-upgrade
  ├─ 外层 receipt/guard       ├─ data receipt/guard
  ├─ 双程序切换/恢复           └─ snapshot/migration/rollback
  └─ startup decision
```

`ime-product-install` 不读取 bundle 内容、不计算 code signature、不停止进程、不接受自定义 bundle 名或最终路径，也不解释数据 receipt；它只接受平台已解析并验证的固定目标父目录，拥有私有事务槽位及 rename/fsync/recovery。`ime-product-upgrade` 不知道程序 staging、backup 或双 bundle 切换状态。Installer 与平台 adapter 不能自己发明状态、跳过 receipt 或根据缺失文件猜测 operation。

## 固定状态位置与权限

外层状态固定在 current-user data root：

```text
Library/Application Support/RadishLex/.radishlex-install-v1/
  receipt.json
  receipt.json.tmp
```

data root 与状态目录必须是 canonical、非 symlink、目标 uid 所有的 `0700` 目录；receipt 必须是单 link、目标 uid 所有的 `0600` 普通文件。当前格式只接受上述两个文件名。未知对象、symlink、hardlink、权限/owner/identity 漂移和中断临时 receipt 均失败关闭并保留现场。

平台选定固定路径。全新首装使用 `InstallReceiptStore::create_for_first_install` 独占创建数据根和状态目录。生产查询和已有事务只用 `open_existing` 打开既有状态。通用 `open` 可在已验证的根内创建状态子目录，无权发布首次 `first_install` 回执。禁止递归创建父链、chmod 既有对象或清理未知现场。

跨进程 guard 保留绑定 data-root device/inode/uid 的固定 Unix socket，macOS 先持有安装状态目录非阻塞独占锁。启动观察持共享锁，程序身份回调后再次核对目录、socket、回执字节与文件身份。当前 v1 设备号漂移仍拒绝。见[生产身份与互斥设计](remediation/macos-restart-identity.md#生产身份与互斥设计)。

## Operation kind

operation 必须显式声明，不通过目标存在性推断：

| kind | source product | target product | 数据协调 |
| --- | --- | --- | --- |
| `first_install` | 不存在 | 必须存在 | 不需要 |
| `upgrade` | 必须存在 | 必须存在且 release 更高 | 程序提交后需要 |
| `repair` | 必须存在 | 必须存在且 release 相同 | 不需要 |
| `remove_programs` | 必须存在 | 不存在 | 不需要，默认保留全部数据 |

`remove_programs` 不等价于“移除程序并删除数据”。数据删除保持独立授权、独立 receipt 与固定白名单。

## 普通维护的写入与接续

v1 保留同版兼容的历史回执解码。[执行器](../platforms/macos-product/installer-executor/src/ordinary_maintenance.rs)对新建、重试、确认和接续要求更严格。修复的来源、目标和当前载荷完整身份须一致。移除只记录来源，当前载荷仍须与来源一致。旧同版不同装配的未终结修复可读，禁止推进。原 Installer 外壳按[独立摘要](runbooks/macos-release-carrier.md#普通修复与移除的原安装器)另行确认。

展示授权绑定回执文件、根、操作、阶段及当次字节变化标记。持锁重读，预检及取操作号等回调返回后复核完整回执值、原安装器、产品及双端位置。新操作写 `prepared` 前检查拟用事务目录未占用。再次确认后才能写 `quiesced` 并打开程序事务目录。[位置核验](../platforms/macos-product/install-adapter/src/maintenance.rs)同时检查证据和两件实物。

| 可接续阶段 | 位置与判据 |
| --- | --- |
| `prepared`、`quiesced` | 原程序与来源相符。修复可按证据重验暂存，移除不建暂存。目录按 Manager、输入法顺序建立 |
| 修复 `target_staged` 或移除 `quiesced` 开始备份 | 双份来源证据齐备后才允许移动。每件只在原位或精确备份位。先备份 Manager 并落证，再动输入法。已改名时复核文件身份，重做两处目录同步和补证 |
| `source_preserved`、`manager_committed` | 备份均须存在。修复依次提交 Manager 和输入法，当前组件在暂存或已提交位置，已记提交证据不得退回。移除保持目标为空 |
| 双程序提交及终态 | 按回执逐件核实已装或已移除状态和备份。原有最终检查和保留数据语义不变 |

证据不明或错位时停止。升级的准备、交接和撤销，以及移除后的保留数据重装，仍分别使用专用准入。

## 首装与保留数据重装

`first_install` 不执行数据升级。必须根据当前外层回执及双程序实物选择入口，不能从“两个程序均缺失”推断数据历史。

| 当前状态 | 准入及下一步 |
| --- | --- |
| 数据根缺失 | 核验用户域父链、两个固定目标为空且两个程序父目录均无 `.radishlex-install-` 前缀的残留。显式确认后独占创建私有根和状态目录，仅本次创建者可发布首份回执 |
| 已有根缺回执 | 即使目录为空也保留并阻断普通首装。准备、交接或取消过程中的暂缺只能由专用入口按既有证明解释 |
| `remove_programs/completed` | 双目标须为空。按移除操作号核实两个 `source-backup.app` 的原文件身份、内容和签名，两个暂存位置须为空。仅当当前完整目标等于移除回执的来源时允许用新操作号重装 |
| `first_install` 进行中 | 保留原号及原目标。按下述阶段复验，不重复首写。人工恢复标志、回滚未完成或材料矛盾时停止 |
| `first_install/aborted_preserved` 或 `rolled_back` | 核验空目标及已记录的暂存材料。回滚完成时两份程序均应回到原暂存位置。只按原目标用新号重试 |

v1 核对完整产品身份。即使版本号相同，重打包后清单、程序树或签名身份任一变化也会阻断。回执未记录 Installer 或 DMG 的完整摘要，若仅更换外层包装，须按[载体手册](runbooks/macos-release-carrier.md#构建)另核原件。先用原装配重装，再走正常升级。

保留历次程序目录，新的操作号不得占用旧目录。新回执记录前驱操作号，不能用它重建已被替换的完整移除回执。

Installer 在创建数据根前校验预检程序的装配。执行器取得外层锁，在平台预检前后复核当前回执、程序材料和目标，取得新操作号后再核验这些对象及新号位置。全新首装首次写入前，根内只允许本次创建的空状态目录。首份 `prepared` 通过独占改名发布，核对临时文件身份、同步并读回。实际预检需要已创建的数据根。若预检失败或发布前中断，保留目录和材料，重开无法取得首写权限。持久化后仍须单独确认静止。

申请重试或重装时，进程可能在新回执发布前退出。当前仍是首装中止、已回滚或移除完成的回执。读取时比对原状态投影的文件身份、操作号、前驱和阶段。确认套接字已失效且身份稳定时，仅保留它并继续核验。只有随后获授权的持锁操作可以回收。活动锁或无法确定的状态均阻断，普通程序启动继续拒绝残留套接字。

- `prepared` 要求目标及本次两个程序事务目录均缺失。`quiesced` 只接续顺序正确的私有目录及已完整验证的复制结果，允许复制完成后尚未记录该项证据的窗口。
- 在 `target_staged` 阶段，只有 Manager 可能刚完成改名。在 `manager_committed` 阶段，只有 InputMethod 可能刚完成改名。正在提交的程序须恰好位于原暂存位置或固定目标中的一处。已记录安装证据的程序必须在固定目标。`programs_committed` 和 `final_verified` 均要求双端就位。
- 全程拒绝本次首装的来源备份、重复位置及证据漂移。无前驱的首装还拒绝其他程序事务目录和根内新增业务材料。v1 不提供独立的最新代次证明，详见[信任与兼容评审](remediation/macos-restart-identity.md#受管首装的信任与兼容评审)。

## 产品与程序身份

外层 receipt 不保存绝对路径、Team ID 明文、签名输出、用户数据或 host stderr。逻辑产品身份固定包含：

- `product_id`、`product_version`、`build_number`；
- `ProductManifest.json` SHA-256；
- Manager 与 InputMethod 的固定 component、bundle ID；
- 每个 bundle 的 manifest-bound tree SHA-256；
- 每个 bundle 的 canonical code identity evidence SHA-256。

macOS adapter 负责从固定 bundle 和签名 API 形成 canonical evidence，再交给核心。核心只接受 64 位小写十六进制 SHA-256、稳定 bundle ID、正确 component 配对和同一 release。hash 不能替代发布者要求；平台每次 staging、切换、恢复和启动仍须重新验证 code signature、ProductManifest 与固定来源。

`ProductManifest.json` format v3 以公开元数据固定 `distribution_identity=community-adhoc-v1`。它明确声明当前包没有 Apple 发布者认证或公证，不包含证书、私钥、requirement 或凭据；未知 identity 不能通过产品门禁。

receipt 初始保存 source/target product identity。后续 artifact evidence 只能按 slot 追加：

```text
source_manager / source_input_method
staged_manager / staged_input_method
backup_manager / backup_input_method
installed_manager / installed_input_method
```

每条 evidence 同时保存逻辑 bundle identity 和程序目录根的 device/inode/owner/mode。source/backup 必须逻辑匹配 source，staged/installed 必须逻辑匹配 target；同一次移动前后的 source/backup 或 staged/installed 必须保持相同 device/inode。重复 slot、删除旧 evidence 或改写旧 identity 一律拒绝。

source evidence 必须在任何 rename 前持久化。这样中断恢复才能严格区分：

- source 仍在固定目标、backup 不存在：尚未移动；
- source 不在固定目标、相同 inode 已在 backup：rename 已完成但下一 receipt 尚未落盘；
- 两边同时存在、同时缺失或任一 identity 漂移：失败关闭，不按文件名猜测。

## 程序目标与同文件系统事务目录

跨平台 Unix 核心只接受平台已经解析的两个目标父目录，不接受 bundle 名称或调用方自定义目标。component 固定映射：

| component | 固定 bundle 名 |
| --- | --- |
| Manager | `RadishLex Manager.app` |
| InputMethod | `RadishLexInputMethod.app` |

父目录必须是 canonical、非 symlink、目标 uid 所有且不可由 group/other 写入的目录。每个 component 在自己的目标父目录建立当前 operation 独占的私有事务目录：

```text
<target-parent>/.radishlex-install-<operation-id>/
  staged.app
  source-backup.app
```

事务目录必须为 `0700`，只接受两个固定名称。staged、backup 与最终 bundle 必须是同一父文件系统上的非 symlink 目录；核心不跨设备复制或以 copy+delete 冒充原子切换。平台 adapter 负责使用保留 macOS bundle metadata 的方式把已验签 target 填入核心给出的 `staged.app`，核心随后复验目录身份并记录 staged evidence。

程序切换顺序固定为：

1. 双端静止后分别记录 source evidence；首次安装要求两个固定目标都不存在。
2. install/upgrade/repair 的两个 staged bundle 均验签并持久化 evidence 后推进 `target_staged`。
3. upgrade/repair/remove 将 source 原 inode rename 到各自 `source-backup.app`；每次 rename 后同步目标目录与原目录，再记录 backup evidence。
4. Manager 先把 staged 原 inode rename 到固定目标并记录 installed evidence，推进 `manager_committed`。
5. InputMethod 再执行同样动作，推进 `programs_committed`；remove 则以固定目标不存在作为对应 committed 证据。
6. 在回执和根身份仍可验证时，按 receipt evidence 与精确 inode 在 staged/backup/final 三个固定槽位中的位置续跑。中断后即使 rename 已可见，也要按目标目录、原目录的顺序重新同步，再推进回执。改名前、两次同步之间和最后同步后都复核目录与槽位。程序的四类改名使用[父目录描述符与独占改名](../crates/ime-exclusive-rename/README.md)。即使查缺后出现空目录也不得覆盖，不支持独占语义时停止。

rollback 对每个已经提交的 target 先把失败 target 原 inode 移回 `staged.app`，再把 source backup 原 inode恢复到固定目标；首次安装没有 source，恢复结果是固定目标不存在；remove 没有 target staging，恢复结果是 source backup 回到固定目标。若只提交了 Manager，旧 InputMethod 恢复后重试还须确认新 InputMethod 保留在原 staged 槽，旧程序已回固定目标且 backup 为空。只有两个 component 都达到各自 source 结果，外层 receipt 才能推进 `programs_restored`。

当前切面不递归清理 staged/backup 或历史 operation 目录。成功、回滚和诊断材料的身份绑定清理必须使用后续独立终态动作；不能为了开始下一次 operation 删除未知目录或未复验的 bundle。

## macOS manifest-bound adapter

macOS adapter 的输入只允许：

- 从系统 user-domain API 得到的 authoritative current-user home 与 uid；
- Installer 自身已验证资源中的 `InstallPayload/` 根；
- sealed release identity 固定的 Manager/InputMethod ad-hoc designated requirement 集合，以及 `ProductManifest.json` v3 绑定的 distribution identity；
- 已持有的外层 receipt store、guard 和对应 component 的 `ProgramSwitchStore`。

adapter 内嵌 committed `packaging/macos/install-layout.json` 字节。payload 内 `InstallLayout.json` 必须逐字节一致，`InstallPayloadManifest.json` format v2 必须严格绑定 layout、target `ProductManifest.json`、版本/build、两个 component-to-target 映射、保留数据语义和 `UpgradeSources` 集合。每个历史 source 绑定精确 version/build、规范化固定目录、自己的 ProductManifest、许可证、完整双 bundle tree 和同发布要求 code identity；build 必须唯一、严格递增并早于 target。payload/product/source 根、manifest、bundle 与路径链中的真实目录不得由 symlink 或 hardlink 替换；未知顶层对象、字段、component、文件记录、source 或目标映射均失败关闭。

历史 source 只提供旧版本 validation host 与回滚验证代码，不是 target staging 输入。production bridge 不接受 UI、参数或环境变量自报 source；新 upgrade 从 terminal receipt 的 installed product 选源，续跑则从非终态 upgrade receipt 的 source product 选源。选源比较产品 ID、version/build、清单摘要和 Manager、InputMethod 各自的 tree 与签名身份。同版本重建也须完全匹配。普通升级找不到匹配项时返回 `driver_unavailable`。准备与接续任务的[独立准入](macos-installer-app-boundary.md#新准备-executor-任务入口)仍适用。错误 manifest、重复 build、非历史 release、tree/signature 漂移在创建新 receipt 或执行程序 mutation 前阻断。

authoritative home 必须是 canonical、非 symlink、目标 uid 所有且不可由 group/other 写入的真实目录。adapter 只从 committed 相对路径形成：

```text
<home>/Applications
<home>/Library/Input Methods
<home>/Library/Application Support/RadishLex
```

它不读取 `HOME`、不展开 `~`、不接受自定义 bundle 名、父目录或删除目标。本切面要求两个程序目标父目录与 data root 已由受控 Installer bootstrap 安全创建；任一缺失、alias、owner/mode 或 inode 漂移都拒绝，不在身份验证过程中顺便创建或 chmod。

### Bundle tree 与 code identity

adapter 对 payload target、已安装 source、staged、installed 和 restored bundle 使用同一 bundle tree v1 算法：按 UTF-8 相对路径排序，对每个单 link 普通文件绑定 path、size、SHA-256，对每个内部相对 symlink 绑定 path 与 target，并拒绝其他对象、绝对/逃逸/broken symlink 和路径重复。目录本身不进入 tree hash；其内容和路径链安全性仍须复验。target tree 必须与 `ProductManifest.json` 的完整 component file records 一致。

[社区装配的签名核验](../platforms/macos-product/install-adapter/src/codesign.rs)分四步。

1. 执行 `/usr/bin/codesign --verify --deep --strict <bundle>`。
2. 独立读取 Identifier、TeamIdentifier、CDHash、Signature、CodeDirectory 与 designated requirement。
3. 核验固定 bundle ID、`TeamIdentifier=not set`、`Signature=adhoc`、CodeDirectory ad-hoc flag 和 primary CDHash。安装时另要求解析出的 designated requirement 精确命中对应组件的密封集合。
4. 按组件和上述固定字段编码为 `radishlex-macos-code-identity-v1`，只把 SHA-256 写入逻辑程序身份。

receipt 不保存 requirement、Team ID、Authority、CDHash 或 `codesign` 输出原文，只保存稳定 evidence hash。验证进程 stdout/stderr 不进入错误、日志或诊断。ad-hoc 只证明当前 artifact identity，不得表述为 Apple 发布者认证。

### Staging 填充与阶段复验

production copy 使用系统 `/usr/bin/ditto --extattr --noqtn`，保留 resource fork、quarantine 之外的 extended attributes、ACL 与 HFS compression，同时禁止下载祖先的 quarantine 传播到 staging，不叠加覆盖既有 `staged.app`。复制前必须复验 guard、operation/component/固定目标、payload manifest、target tree 与 target code identity；复制完成后先确认 staged tree/code identity 与 target 精确一致，再对固定 tree 的每个目录、普通文件和 symlink 逐项审计，任一节点仍有 `com.apple.quarantine` 都失败关闭。审计不修改权限或 xattr，不跟随 symlink，也不放宽 strict ad-hoc identity 或固定运行路径门禁。审计后必须再次复验完整 tree/code identity，递归同步普通文件与目录，最后才由核心记录 staged filesystem evidence。

重启时若 `staged.app` 已存在但 receipt 尚无 staged evidence，adapter 只接受完整 tree/code identity 与 target 精确匹配且完全不含 quarantine 的对象，重复审计、复验和同步后补记 evidence。复制、审计或复验任一步失败都不记录 staged evidence；残留 quarantine、部分复制、内容漂移、签名失败或未知对象保持现场并失败关闭。本切面不修改、递归删除或覆盖无 evidence 的失败 staging；恢复/清理必须在后续以固定 operation、精确对象身份和显式动作实现。

source evidence 记录前、target commit 后和 source restore 后都必须由 adapter 重新计算 tree hash 并复验 code signature，分别匹配 receipt source、target、source logical identity。核心的 inode evidence 证明“同一个目录对象被移动”，adapter 的 tree/code evidence 证明“该对象仍是预期程序”；两者不能互相替代。

## 状态机

通用状态按外部可持久化边界推进：

```text
prepared -> quiesced

first_install:
  quiesced -> target_staged -> manager_committed -> programs_committed
    -> final_verified -> completed

upgrade:
  quiesced -> target_staged -> source_preserved
    -> manager_committed -> programs_committed
    -> data_coordinating -> data_settled
    -> final_verified -> completed

repair:
  quiesced -> target_staged -> source_preserved
    -> manager_committed -> programs_committed
    -> final_verified -> completed

remove_programs:
  quiesced -> source_preserved
    -> manager_committed -> programs_committed
    -> final_verified -> completed
```

`manager_committed` 是首个不可只靠丢弃 staging 收敛的程序变更边界。在它之前失败进入 `aborted_preserved`；从它开始失败进入 `rollback_required`，平台恢复或移除已提交程序后推进 `programs_restored -> rolled_back`。`completed`、`aborted_preserved` 和 `rolled_back` 是终态，同一 operation 不能重开。

`manager_committed` 不表示 Manager 进程运行，只表示 Manager 固定目标的变更已完成并复验；`programs_committed` 表示两个固定目标均已完成该 operation 的目标动作。remove operation 的 committed 状态表示对应目标已确认不存在。

M4-P02 数据 receipt 只能在 `upgrade` 的 `data_coordinating` 阶段运行：

- 数据 `completed` 才能推进外层 `data_settled`；
- 数据 `aborted_preserved` 或 `rolled_back` 都要求外层进入 `rollback_required` 并恢复 source 程序；
- 数据 receipt 非终态、损坏或身份漂移时，外层保持非终态并继续阻止两端启动；
- 外层 `completed` 前必须复验两个已安装 target、数据终态和双端 startup identity。

`InstallCoordinatorAdapter` 已实现上述映射，但不合并两个核心：

- 外层/data receipt 必须使用同一 operation ID、同一 data-root device/inode/uid/mode，并精确匹配 source/target version 与 build；
- 外层与数据 guard 在整个组合调用期间同时存活；每个 M4-P02 quiescence checkpoint 都附带 installed target 双 bundle 逻辑身份复验；
- data `completed` 后再次复验 target，外层才持久化 `data_settled`；
- data `aborted_preserved` / `rolled_back` 后先持久化外层 `rollback_required`，再恢复 source 双程序；只有精确 inode 与 tree/code identity 都复验通过，才允许外层 `programs_restored -> rolled_back`；
- 静止、target/restored 身份或 source validation 暂不可得时保留两个 receipt 和全部恢复材料，外层继续阻止启动并允许按已持久化状态续跑。

外层终态使用四类 operation 共用的 `InstallFinalizationPort`，不复制各 operation 的临时完成逻辑。first install、repair、remove 从 `programs_committed` 进入终态，upgrade 从 `data_settled` 进入终态；每次分别在 `final_verified` 与 `completed` 前复验当前外层 receipt/guard、双 `ProgramSwitchStore` 和 operation 对应的最终程序结果。upgrade 组合层还在两次复验中绑定 data receipt/guard、data root、source/target release 与 data `completed`。第一段落盘后第二段中断时保留 `final_verified`，重启必须重新取得全部证据再完成。

外层 receipt/guard、artifact contract、程序切换恢复、macOS manifest/code-signature adapter、数据协调映射、两段终态与双端启动入口均已实现。隔离真实产品资格进一步证明 `final_verified` 中断续跑、candidate 失败恢复 source 双程序、Manager 单端已提交后的重启续跑，以及 active/non-terminal/terminal 双端启动决策；终态材料清理仍在后续独立切面。

显式切换前中止入口使用同一程序恢复实现，但在写入内层中止、逐端恢复和外层终态前附加 fresh 静止、全部程序材料与不可改写数据保留证据检查。外层/数据 receipt 格式均保持 v1；证据独立于旧状态目录。该入口只恢复未切换原库的升级，详细授权与可加 action 映射见 [Installer 边界](macos-installer-app-boundary.md#显式切换前中止恢复)，文件保留合同见[数据升级边界](macos-data-upgrade-coordinator.md#显式切换前中止的保留证据)。

## Startup decision

Manager 与 InputMethod 必须在 M4-P02 数据 gate、userdb、settings、Rime runtime 和 Flutter/IMK 业务初始化之前调用 ABI v9 外层只读 gate。FFI 不接受运行 identity 字段。macOS 实现从当前 executable 反向绑定固定用户域 bundle，再读取 Info.plist、计算完整 tree 并核验代码签名。运行身份检查器可识别社区 ad-hoc 和 Developer ID，仍须匹配回执中的组件证据。UI、settings、`HOME` 或调用方自报 bundle/release/hash 均不能成为身份输入。

下表的终态匹配只覆盖当前组件的发布版本、程序树和签名证据。FFI 检查可执行文件位于固定 bundle 的 `Contents/MacOS/` 直属层，适配器检查磁盘实物。缺根或缺状态时不经过这一步。受管实机验收仍须[另核两端实物及实际进程](remediation/macos-restart-identity.md#正常启动与实际进程)。

只读结果：

| 现场 | decision |
| --- | --- |
| data root 不存在 | `allowed_first_launch` |
| data root 存在，状态目录或 receipt 不存在 | `allowed_no_install_state` |
| `completed` 的 install/upgrade/repair 且 running identity 匹配 target | `allowed_terminal_receipt` |
| `aborted_preserved` / `rolled_back` 且 running identity 匹配 source | `allowed_terminal_receipt` |
| active guard 或任意非终态 receipt | `blocked_install_in_progress` |
| completed remove、终态无可运行 source/target、identity 不匹配 | `failed_closed` |
| 损坏 receipt、中断写、未知对象、unsafe root/state 或 identity 漂移 | `failed_closed` |

startup gate 不创建、删除、chmod、连接 socket 或清理对象。只有三个 `allowed_*` decision 可继续；未知 result version、decision 或 error code 必须由 FFI/平台层失败关闭。

## Receipt 持久化与替换

receipt format 固定为 `radishlex-product-install-receipt-v1`，最大 64 KiB，canonical UTF-8 JSON 只允许一个末尾换行。operation ID 是 32 位小写十六进制；root identity、operation kind、source/target product 与 previous operation ID 在同一 operation 内不可改写。

持久化必须持有匹配 guard，并按以下顺序执行：

1. 复验 data root、状态目录、guard 和已知对象；
2. 编码并验证下一 receipt 与当前 receipt 的单步替换关系；
3. `create_new` 写同目录 `receipt.json.tmp`；
4. 文件 `fsync`，复验 owner/mode/link/length；
5. 再次复验当前 receipt 未变化；
6. 原子 rename 为 `receipt.json`，状态目录 `fsync`；
7. 回读 canonical bytes 与结构化 receipt。

任何不确定状态保留现场，不删除 receipt 或临时对象来绕过 gate。

## 当前实现边界与后续条件

- 独立 crate 不依赖数据升级 crate，也不进入输入热路径；
- 四种 operation 的 source/target 组合与状态顺序具有拒绝测试；
- product/bundle/hash/artifact evidence 严格解析，receipt canonical 且只允许追加证据；
- guard 能拒绝并发 operation，receipt 写入绑定正确 root 与 guard；
- 两个 component 的固定目标、私有事务目录、同设备约束和 source/staged/backup/installed inode 连续性由核心执行；
- preserve、逐端 commit 和 rollback 的每个 rename、目标目录 fsync、源目录 fsync 边界均可注入故障并从精确 inode 现场重试；
- startup gate 对缺失、非终态、终态身份匹配/漂移、remove、损坏、未知对象和中断写均有稳定结果；
- 普通测试只使用合成 `0700` 临时目录；隔离产品资格只在带固定 marker 的系统临时根内使用真实构建 bundle、ad-hoc qualification identity 与合成 Application Support，不访问真实用户目录、程序目标、系统设置、Keychain 或发布签名凭据。
- macOS adapter、真实 bundle 内容/strict ad-hoc 复验、M4-P02 状态映射、两段终态、双端 startup 接线、隔离恢复资格、Installer status/授权/executor/bridge/AppKit 和社区 DMG evidence 已落地。生产 Bridge 核验 Installer 和双组件社区身份，升级还须依据[完整产品身份](#macos-manifest-bound-adapter)匹配 payload v2 的历史装配。首发来源集合为空，不能升级已有装配。不同入口的错误和取消保存例外见[新准备准入](macos-installer-app-boundary.md#新准备-executor-任务入口)。真实跨发布 source、正向安装、进程/输入源交互与身份绑定终态清理仍属于独立证据。
