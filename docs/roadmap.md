---
maintenance: living
---

# RadishLex 产品交付路线图

本文档定义 RadishLex 的长期产品里程碑、交付物和退出标准，读者是维护者、实现者和发布审阅者。本文不记录当前批次、逐日流水、提交清单或命令输出；当前状态见 `docs/status/current.md`，临时整改执行见当前状态引用的整改专题，验证流水进入 `docs/devlogs/`。

跨阶段能力与子专题归属见[能力地图](topics.md)；M0–M5 是整合交付里程碑，原批次和退出标准保持不变。

## 路线原则

- 里程碑以用户可见纵向链为单位，不以 crate、服务或页面目录存在作为完成证据。
- 首个可用版本先证明真实离线输入，再补本地个人化、同步和产品发布供应链。
- 自部署同步保留为 v1 重要能力，但不阻塞首个 macOS 离线 Alpha。
- 同一官方客户端产品包必须在运行时支持官方端点与用户自部署后端，无需重新编译；官方服务纳入交付目标，连接与域隔离见[客户端连接规划](client-server-connection-plan.md)。
- Manager 的本地管理能力与同步管理能力分开验收；本地词库、学习和隐私管理可以先于真实同步 UI 产品化。
- 第一平台达到可重复日常输入前，不启动第二平台实现。
- 各平台独立取得输入、个人化、隐私、数据和安装维护证据；对外公开发布可以延期，但不能用统一发布评审替代平台退出标准。
- 合成 fixture、CLI 输出、设计草案和 local smoke 只能证明对应边界，不替代真实平台、真实 bundle、真实客户端或目标部署证据。
- 个人开发阶段按平台类型维护一条真实主路径证据，不要求为同一平台凑齐所有硬件、虚拟化或 CI 负向矩阵；暂不可得的环境证据必须标记为延期补测，不能伪造，但不得无限冻结后续里程碑开发。

里程碑退出、实现存在、自动验证、实机验证、用户开放和公开发布是不同维度，当前能力矩阵在 [current](status/current.md)。退出后发现的缺口保留原始验收记录，并在 current 激活的审阅专题中单独跟踪，不能仅以旧阶段已退出证明新发现已解决。

日常输入改进沿用[产品审阅的后续计划](remediation/product-review-2026-09.md#日常输入与管理体验的后续计划)。REV-04 扩充长句、错拼、混拼和候选可达性对照，REV-09 先完善导入与失败恢复，再评估单词添加和输入偏好。[WowType 对标](reference/wowtype-input-experience.md)提供研究依据，不另设里程碑或调整退出标准。

## M0：方向与工程基础

目标：

- 固定项目定位、许可边界、隐私立场和 v1 范围。
- 建立 Rust core、engine adapter、userdb、ranker、crypto/sync、Go server、FFI 和 manager 的工程原型。
- 明确各模块职责、clean-room 原则和验证分层。

交付：

- README、LICENSE、协作入口和正式架构文档。
- Rust workspace、Go sync server 和 Flutter manager 原型。
- 默认仓库验证、开发期 native/FFI smoke 与合成集成测试。

退出标准：

- 架构、隐私、许可、平台策略和模块职责没有互相冲突的稳定口径。
- 工程原型能够支持首个真实平台纵向链开发。
- 文档和测试不把原型能力误称为可安装产品。

M0 只证明方向与工程基础可继续演进，不证明任何产品里程碑已经完成。

## M1：macOS 离线输入 Alpha

第一真实平台固定为 macOS InputMethodKit。本里程碑只要求开发版真实输入链，不要求真实用户同步或完整 manager 产品包。

目标：

- 在真实 macOS 应用输入框中离线完成中文输入。
- 建立平台可消费的 input runtime、版本化 FFI 结果和进程级 librime 生命周期。
- 证明平台薄壳、Rust core 和成熟底层引擎的职责分离成立。

交付：

- 版本化 KeyOutcome ABI，至少返回 `consumed`、可选 `commit` 和最新 snapshot。
- 可供 Swift / Objective-C 使用并受测试约束的 C header 或等价模块边界。
- 进程级 librime setup / initialize / finalize 与多 session 管理。
- `platforms/macos-imk/` 开发版薄壳。
- 安装、启用、移除和非敏感人工 smoke runbook。

退出标准：

- 开发者可以按 runbook 安装并启用开发版输入法。
- 全拼输入、候选导航、数字键或空格选择、提交、取消、重置和未消费按键透传正确。
- 两个 session 不重复初始化或破坏 librime 全局状态。
- 断网时完整输入链可用，输入热路径不进入 manager 或网络。
- 自动契约测试覆盖 KeyOutcome 到平台提交；人工 smoke 在真实应用完成且不含敏感输入。

不阻塞 M1 的事项：

- 真实用户同步、恢复码、设备授权和撤销。
- 完整 manager 产品化。
- 面向普通用户的 librime/schema 最终分发方案、签名和发布安装包；这些属于 M4 交付，必须在 M4 退出前完成。
- VoiceOver 候选导航与 accessibility press 的完整可用性；M1 Alpha 必须如实记录已知限制，不得声明或宣传 VoiceOver 支持。该能力进入受支持范围前必须完成修复和真实辅助功能验收。

## M2：本地个人化 MVP

目标：

- 让真实输入选择安全进入本地学习，并稳定影响后续候选。
- 让用户能够查看、删除、导出、暂停或限制本地学习结果。
- 修正 userdb、ranker、删除和并发访问的正确性基础。

交付：

- engine、ranker、userdb、privacy policy 组合的本地 input runtime。
- 事务化 selection、negative feedback、delete 和 explicit restore。
- SQLite WAL、busy timeout、并发访问、文件权限、迁移和损坏恢复策略。
- 有效 recency 衰减、有界 frequency、明确 suppress/delete/restore 优先级。
- 固定合成排序评测集和输入热路径性能基线。
- 覆盖本地词库、学习、隐私和诊断主要路径的 manager 产品模式。

退出标准：

- 真实候选经 ranker 重排后仍能稳定映射回 engine commit。
- 用户意图要么完整提交、要么完整回滚；并发 manager/IME 访问不频繁产生 `SQLITE_BUSY`。
- secure text entry、P0 App 和隐私模式不会写入学习记录。
- 删除不会被旧事件、旧导入或旧本地状态复活，显式恢复具有新的稳定版本。
- 用户无需 shell 环境变量即可在产品模式管理真实本地数据；fixture 只能通过显式 demo mode 启用。
- 重启后词库、学习设置和排序效果保持，explain 与评测结果一致。

M2 是首个本地个人化 MVP。它不要求远端同步已经开放。

## M3：端到端加密同步 Beta

目标：

- 在不改变本地输入热路径的前提下，让两个真实客户端安全同步 P2 数据。
- 完成确定合并、设备加入、恢复、撤销、key epoch，以及本地 Compose + HTTPS 编排；真实域名、正式证书和目标生产环境演练后移到首个正式版本发布后。
- 保持服务端默认不可信，P1 原始事件继续只在本地。

交付：

- 确定性 merge 与统一冲突表。
- 签名绑定、KDF/解析资源上限、secret 生命周期和跨语言协议 test vector。
- 兼容 `ed25519-v1` / `ecdsa-p256-sha256-v1` 的显式设备签名 profile，以及至少一个创建不可导出私钥并分别通过编译、运行时、产品进程 gated smoke 与资格评审的生产 backend；普通 DPK 软件 key 即使生命周期通过，也不能替代不可导出条件。这些状态不得与用户同步总 gate 混用。
- Apple Secure Enclave P-256 必须使用独立 backend/key identity；repository compiled、runtime、不可导出、hardware-backed、产品资格和用户同步总 gate 分别取证，不得从 token 配置或普通 DPK 证据推导。
- 对象发现、下载、验签、解密、合并、上传、冲突重试和本地 cursor orchestration。
- 设备加入、恢复、撤销和 key epoch 轮换 API。
- Go server 的认证、请求上限、限速、审计、备份恢复和升级回滚闭环。
- 通过真实 Rust bridge 执行的 manager 同步 UI。

退出标准：

- 任意记录顺序得到相同结果，合并满足交换律、结合律和幂等性。
- 两个真实客户端从空状态完成授权、上传、发现、下载、验签、解密、合并和受控重试。评审须列明客户端实现、实例隔离方式、数据来源、服务环境和实际走过的路径。
- 旧设备不能复活删除数据，被撤销设备不能获得新 epoch 数据。
- HTTPS、认证、请求/响应上限、慢连接、错误 TLS、限速绕过和日志脱敏通过负向测试。
- manager 不持久化 recovery code、token、wrapped material、signature bytes 或 payload bytes。
- Manager 通过真实 Rust bridge 完成本地 HTTPS 合成 P2 资格执行，覆盖单次运行所有权、并发拒绝、取消、超时、错误脱敏和进程重启；资格入口与普通用户同步入口必须有明确产品区隔。
- 至少一个受支持 macOS 设备上的真实产品 bundle 已完成 signing 与 key-agreement 的独立生命周期、锁定失败关闭、清理和日志脱敏评审；无 Secure Enclave 环境的 `unsupported` 属于发布兼容性补测，不再作为个人开发阶段退出前置条件。

[历史退出记录](devlogs/2026-W30.md#批次结论与后续风险)覆盖受控双客户端链路、真实 Manager bridge、本地 HTTPS 与隔离合成 P2。设备资格和平台私钥另有独立证据。不能将不同批次拼成两个独立生产安装之间的真实用户同步，后续产品验收仍须补实际目标证据。

M3 的部署子阶段以短生命周期本地 Compose、Caddy internal TLS、bearer 认证负向响应、权限、备份恢复和日志脱敏通过为退出证据。首个正式版本保持真实用户同步关闭；真实域名、公开 CA 证书、目标生产备份恢复与升级回滚在该版本发布后、准备启用生产同步前单独验收，不能用本地证据冒充。

M3 开发期间，真实用户同步在退出标准全部满足前保持关闭。合成数据、loopback、短生命周期服务和受控集成测试可以实现并验证成功路径，但不能自行解锁产品入口；M3 退出后是否开放仍由后续产品阶段和生产部署证据决定。

## 后续同步开放：官方端点与自部署连接

2026-10-12 新增[客户端连接规划](client-server-connection-plan.md)。该目标承接 M3 的密文同步基础，由后续同步产品批次交付 Manager 运行时服务器选择、兼容发现、实例 / 同步域隔离、旧草案迁移与同一产品包双目标验收；官方托管所需用户隔离及运营另行确认。历史 M3 退出不代表这些新增要求已经完成。

首版保持关闭。后续按[连接验收标准](client-server-connection-plan.md#验收标准)分别评估自部署与官方服务，只有两侧均取得独立目标证据，才能认定同包双目标交付完成。

## M4：产品发布候选

目标：

- 把 macOS 输入法、manager、Rust native library、librime 和合法 schema/data 形成可安装、可升级、可移除的产品包。
- 统一版本、兼容性诊断、distribution identity、权限和发布门禁。

交付：

- 输入法与 manager 的可重复构建和 bundle presence 检查。
- librime 动态/静态链接、schema/data 来源、许可证、完整性和更新策略。
- App Group、App Support、sandbox entitlement、文件选择和数据库所有权边界。
- 安装、升级、回滚、移除、数据迁移和故障恢复 runbook。
- 外层程序 receipt 与数据 receipt 分层，产品终态分步持久化；Manager/InputMethod 在业务初始化前依次执行外层 install 与数据 upgrade gate。
- InstallPayload 显式绑定可支持的历史 source assembly；production upgrade 按外层 receipt 的完整产品身份（版本、清单及双程序身份）选择旧版本 validation/rollback host，缺失或身份漂移在事务写入前失败关闭。
- 产品 metadata 与 ProductManifest 固定版本化 distribution identity；首发 `community-adhoc-v1` 的 strict ad-hoc bundle、未公证 UDIF、SHA-256 evidence、人工放行提示与隔离下载复验绑定同一冻结产物。
- Rust fmt/check/test/clippy/MSRV、Go test/race/vet、Flutter format/analyze/test、native-rime 和 macOS bundle CI。
- 依赖安全、许可证和必要供应链检查。

退出标准：

- 新环境无需手工配置 Homebrew 路径或 shell 环境变量即可安装和使用。
- 输入法与 manager 加载匹配版本的 Rust/native 依赖，升级后用户数据保持。
- FFI、数据库、权限、schema、版本和 bundle 缺失均有明确错误，不静默回退 fixture。
- active/nonterminal/损坏事务、运行 bundle 身份漂移和 completed remove 均在 Flutter/IMK、settings、userdb、Rime 初始化前失败关闭。
- distribution identity、双 bundle/Installer identity、DMG SHA-256 evidence 和用户安装提示精确绑定同一发布候选；社区模式不得宣称 Developer ID、公证或 Gatekeeper 自动通过。
- 发布候选通过自动门禁、安装 smoke 和非敏感日常输入复验。

升级后数据保持仍是验收要求。build 38 的实机结论只覆盖单版本，升级相关的仓库合同与合成结果不能代替成功升级。下述本机连续链与[跨正式发布升级](runbooks/macos-installer-user-domain-acceptance.md)分别取证。

### macOS 本机连续升级

M4 的[单版本产品验收](runbooks/macos-release-carrier.md)限 build 38 的当次范围。开发期在当前 Mac 与当前账号原生验收，构建、原件复验和安装分时进行。开发签名旧版仅退役一次。首装建立受管身份后，日常更新使用目标 Installer、双层事务和本地签名载体，保留用户数据。进度与授权边界见 [current](status/current.md#接下来的事项)。

| 子任务 | 准入与交付 | 验收依据 |
| --- | --- | --- |
| 开发版退出 | 41 缺受管前驱证明。核清仓库、安装与归档来源，退出旧登记和占用，保护用户数据并腾空固定路径。通过后才能构建候选 | [同机退役与交接](runbooks/macos-build41-retirement.md) |
| 留存与跨版本复验 | 按支持和复验范围独立留存最终签名 Product、清单、Installer 和载体证据。仓库升至 B 后仍能核验 A，拒绝缺件、换壳和混用 | [外部材料](runbooks/macos-release-carrier.md#历史载体离线复验)、[内部复验](runbooks/macos-release-carrier.md#历史载体内部复验)与[反例](remediation/macos-restart-identity.md#历史载体跨版本复验的设计任务) |
| 修复与移除 | 首次写入前绑定原 Installer、实际程序与对应装配，异常时保留现场 | [操作与恢复判据](remediation/macos-restart-identity.md#恢复前逐项判断)和[写入与接续条件](macos-installation-transaction.md#普通维护的写入与接续) |
| 社区签名运行来源 | 受管版本输入前，另核社区签名、实际进程、输入源与回滚范围，不套用开发证书 | [来源边界](remediation/macos-restart-identity.md#正常启动与实际进程)和[社区签名模式](runbooks/macos-inputmethodkit-development.md#社区装配的实际进程核验) |
| 首装 A | 42 无前驱。独立取回原件，撤出本轮构建副本后重新证明空基线，Installer 独占建根，按回执核实归属后另建合成库。已有根缺回执即停。完成双端启动和首组输入观察 | [环境与交接](runbooks/macos-installer-user-domain-acceptance.md#候选-a-的环境与交接) · [首装及原装配重装](macos-installation-transaction.md#首装与保留数据重装) · [受管输入准入](runbooks/macos-inputmethodkit-development.md#受管版本输入准入) |
| A → B → C | 三个不同开发成果。A 全新首装无前驱，B 携带精确 A，C 携带精确 B。首轮核对设置、词库、学习、删除与双端启动，第二轮新增合成学习后复核历史和增量 | [同一环境连续两轮](runbooks/macos-installer-user-domain-acceptance.md#本机开发连续升级) |
| 中断、取消与回滚 | 重启、程序切换、WAL 故障及中断按操作独立取证。取消请求保存与最终释放分开验收，缺实际前驱资格时保持阻断 | [源库准备](remediation/macos-wal-source-preparation-design.md#本机连续升级的准备与恢复) · [取消合同](remediation/macos-preparation-cancellation-compatibility.md#本机连续升级的取消边界) |

每版按[安装和升级判据](runbooks/macos-installer-user-domain-acceptance.md#同机安装和升级判据)交接，[按用途保留](runbooks/macos-build41-retirement.md#按用途保留)当前与上一受管版及仍依赖的前驱和恢复材料。逐版撤出多余副本，不积累可被发现的同标识程序。单版本修复、同源码改号、合成旧版与分散现场均不能替代连续升级。保留数据重装只用原装配和精确双备份。在线检查、下载及公开分发后置。[跨正式发布升级](runbooks/macos-installer-user-domain-acceptance.md#e-升级故障恢复与回滚)仍要求真实上一发布产物及正式载体证据。Installer 交互须如实表达可执行动作、阻断和材料保留。

## M5：Linux Fcitx5 离线输入与个人化产品

发布准备从[Linux M5 剩余验收](status/current.md#发布准备期的-linux-m5-交付收口)开始。M5 退出后才按[后续平台顺序](#后续平台与统一发布评审)推进，五端达到各自出口后再统一评审公开发布。各平台原交付范围与退出标准保持不变。

第二平台选择已通过 [ADR 0009](adr/0009-second-platform-linux-fcitx5.md) 固定为 Linux Fcitx5。macOS `26.7.1 (38)` 作为冻结参考产品保留；公开发布、Git tag 和正式发布版之间的升级证据延期。本机开发版本之间的连续升级独立推进，不增加 M5 退出条件。

目标：

- 在真实 Linux 桌面和普通应用中完成稳定、离线的中文输入。
- 证明 Rust input runtime、FFI、userdb、ranker、privacy 和 Manager 没有依赖 macOS 私有生命周期。
- 使用 Fcitx5 原生 addon 与 input panel，保持平台薄壳。
- 形成 Linux XDG 数据、并发访问、安装、升级、修复、移除和数据保留边界。

批次：

1. `M5-P01`：固定第二平台决策、Fcitx5 平台边界、XDG 数据语义、验证分层和停止线。
2. `M5-P02`：实现 C++/CMake addon、Rust FFI 接线、确定性开发构建和自动 contract。
3. `M5-P03`：完成真实 Wayland 主路径、X11 兼容、常见应用输入、生命周期和隐私验收。
4. `M5-P04`：完成 Linux Flutter Manager、同库并发、本地学习、删除/恢复、导入导出和 explain 验收。
5. `M5-P05`：完成安装、升级、修复、默认移除、rollback、数据保留和发行载体。P05A 负责 metadata/rootfs 与真实载荷，P05B 负责确定性 `.deb`、实际载体关系、恢复事务、只读 startup gate 和 L6，P05C 进入独立 guest 的授权实机验收。首个载体为 Debian 13 ARM64 系统级本地 `.deb`，不携带 RadishLex 自有 maintainer scripts。精确进度、失败现场与下一授权只读 [current](status/current.md)、[L6 runbook](runbooks/linux-l6-package-matrix.md)和[资产生命周期](runbooks/linux-l6-asset-lifecycle.md)。

交付：

- `platforms/linux-fcitx5/` 原生 addon，只处理 Fcitx 生命周期、按键、候选面板、commit 和 Rust FFI。
- 复用 ABI contract、personalized Rime session、owned KeyResult、display-index selection 和 LearningContext。
- addon、Manager、诊断和安装协调共用的 XDG resolver。
- Wayland 与 X11 的真实应用输入证据。
- Linux Manager 与 addon 共用 userdb 的并发、重启和个人化证据。
- native dependency、RimeData、版本/schema、许可证和产品 metadata 一致性门禁。
- Linux system package 绑定 Manager、两份同版 FFI、Fcitx addon、完整 RimeData、desktop entry、icon、字体/系统依赖与版本化 product manifest。
- Linux install、upgrade、repair、remove、rollback 事务、startup gate 与默认保留用户 XDG 数据语义。
- production adapter 在每次 mutation/retry 前重验实际 staged package relationship并消费静止许可；typed `dpkg` 命令合同不能在 executor 落地前被称为可安装入口。
- committed L6 matrix、acceptance-only checkpoint controller 与 canonical evidence envelope；controller 不得由 production 环境变量开启，也不得替换 fixed `/usr/bin/dpkg`。
- committed release-pair contract 精确冻结 prior-terminal source package/evidence，只从 clean descendant 构建相邻 target revision；production/acceptance AArch64 ELF 分别记录 build profile、loader、size 与 SHA-256，pair envelope 不保存构建路径、operation ID、PID、proc/dpkg 原文或用户数据。

退出标准：

- Fcitx5 addon 在真实 Wayland 与 X11 主路径稳定完成 composition、候选导航、选择、commit、cancel、reset 和输入法切换。
- 候选使用 Fcitx5 input panel；C++ addon 不复制 engine、ranker、userdb、privacy 或同步实现。
- 多 input context 使用独立 session，Rime runtime owner-thread、reset、释放和 shutdown 顺序可复验。
- addon 与 Manager 使用同一 XDG 产品数据和同一 userdb；并发访问、重启与 migration 不损坏数据。
- 真实选择可以影响后续候选，用户能查看、导出、删除和恢复，删除不会被旧本地状态复活。
- password、secure、sensitive 和无法可靠判断的上下文不读取或写入个人化数据。
- 断网输入、Fcitx 重启、桌面会话重启和常见 GTK/Qt/Electron/浏览器/终端输入通过。
- Debian 13 ARM64 的安装、同数据 contract 升级、修复、rollback、默认程序移除和 reinstall 具有自动门禁与独立实机证据。
- 默认 remove/purge 不遍历 home、不删除用户 XDG 数据；package 不自动改 Fcitx profile、autostart、输入源或桌面会话。
- Manager 与 Fcitx panel 的中文、Latin 和数字字体依赖可复验；首个 Debian profile 使用发行版硬依赖，不把系统字体偶然 fallback 写成产品证据。
- L6 必须在一台新 guest 的同一连续会话复验[六步主序列](runbooks/linux-l6-package-matrix.md)（[五类 operation](../platforms/linux-product/src/model.rs)，首装与重装均为 `install`）、已连接的startup dependency、发行版字体family/glyph/owner、真实process/package-manager lifecycle、XDG保留、断网与reboot；八个crash checkpoint均须通过自动合同，真实crash证据至少覆盖`install_prepared`、`install_artifacts_staged`和`upgrade_quiesced`三个不同恢复边界。其余五个真实crash属于后续hardening，不阻塞M5退出。
- macOS 冻结参考基线与仓库门禁继续通过，真实用户同步继续关闭。

完整运行边界见 [Linux Fcitx5 平台边界](linux-fcitx5-boundary.md)，安装维护边界见 [Linux 安装维护边界](linux-installation-maintenance-boundary.md)。

### M5 收口范围

2026-11-10 所有者确认沿已批准 source-first 路线完成上述出口，范围固定为 Debian13 ARM64 系统级本地 `.deb`；不追加“全部 Linux 平台”“macOS 遗留清零”或公开发布为 M5 前置。当前候选的隐私、输入与个人化必须有适用证据，不能从旧 P04 或旧 pair 直接推定。

连续 L6 的“新 guest”表示满足本轮初态和身份条件的验收环境，不要求为名称再新建 VM；P05C 仍须另一独立 guest，按配额串行安排。旧现场退役后不得重建以补历史结果；代表 crash 在新 pair 取得或经明确适用性审阅引用，具体顺位与冻结对象只见[current](status/current.md)。其余五个真实 crash 后置不免除八个自动合同，严重隐私、数据或安装缺陷仍阻塞退出。

## 后续平台与统一发布评审

M5 退出后依次推进 Android `InputMethodService`、Windows TSF 和 iOS Keyboard Extension；不得并行展开多条真实平台主线。每个平台都必须复用 Rust core、userdb、ranker、sync、privacy 和稳定 FFI，平台壳不得复制业务真相源。

### 平台进入与退出

每一端在上一端退出后，先明确目标系统、真实设备、支持范围、交付载体与回退边界，再安排实现。共同出口沿用 [ADR 0009](adr/0009-second-platform-linux-fcitx5.md#平台推进顺序)，覆盖断网输入、候选与提交、个人化、隐私、删除防复活、数据并发和重启、安装维护与共享回归。各端保留一条真实主路径，列明未覆盖设备和限制。

下表是[平台技术方向](technical-plan.md#android)的验收规划。启动前再确认各端具体矩阵，不新增当前实施任务或改变既有退出标准。

| 平台及进入条件 | 平台特有交付 | 需要单列的证据 |
| --- | --- | --- |
| Android，M5 退出后 | Kotlin InputMethodService、原生软键盘与 Rust NDK | 真机编辑器、敏感字段、输入连接切换与进程重建、升级保留数据。Keystore 桥和 AVD 结果单列 |
| Windows，Android 退出后 | TSF 薄壳、系统候选交互和安装维护 | 真实应用的焦点、组合文本与候选生命周期，权限变化、重启、升级及移除后数据 |
| iOS，Windows 退出后 | UIKit Keyboard Extension、Rust XCFramework 与 App Group 边界 | 无完整访问时的离线使用，受限字段、扩展内存与重建、共享数据访问和真机审核限制 |

### 统一发布评审

当前对外正式发布延期到计划内 macOS、Linux Fcitx5、Android、Windows 与 iOS 均达到各自退出标准之后。届时单独评审平台兼容矩阵、签名/商店/发行身份、跨版本升级、隐私披露和真实用户同步开关；达到平台退出标准不会自动触发公开发布。

评审逐端登记精确候选、已验环境、延期兼容项与回滚依据，复核许可及分发范围、已知问题与反馈渠道。首个正式版本保持真实用户同步关闭。记录允许发布的范围和未通过的原因，发布动作另行授权。

小范围试用或提前用户研究属于可讨论的反馈方案，尚未改变上述统一发布决策。正式采纳前需说明目标用户、支持平台、许可范围、数据边界与反馈方式；讨论本身不授权分发、联系用户或开放同步。审阅建议只由 [current](status/current.md) 激活的专题跟踪。

## Future Topic：候选词双语释义与输入中学习辅助

这是未排期的产品构想：未来可探索在中文候选词旁按需展示简短外语释义，让用户在正常输入过程中顺带识别和积累词汇。它不属于当前或任何既定里程碑，不改变现有平台顺序、批次、退出标准、资源投入或发布时间；进入条件未满足前不设计实现、不建立当前任务，也不阻塞既有交付。

截图中基于 macOS 本地翻译能力的实现只作为需求灵感，不构成 RadishLex 的技术选型、平台承诺或 UI 规格。未来若评估该能力，至少先满足：

- 有明确的用户场景和可用性验证，证明附加释义不会显著挤压候选面板、干扰候选编号、选择、commit、辅助功能或快速输入。
- 候选生成、排序、展示和提交不依赖翻译成功；释义只能作为可选增强，超时、缺失或不支持时不得阻塞按键热路径、改变候选顺序或伪造结果。
- 默认使用本机可用的离线能力，候选文本和上下文不因该功能离开设备；若未来评估联网提供方，必须另行完成明确授权、数据分级、隐私披露、日志脱敏和关闭路径设计，P0 仍不得上传。
- 分别评估各平台的本地模型/API 可用性、语言覆盖、质量、延迟、内存、能耗、许可证和发布限制；Apple Translation 只能是 macOS 候选方案之一，不能反向进入跨平台 core 或成为其他平台的隐式依赖。
- 先定义可测试的异步结果身份、session/composition 失效处理与缓存边界，确保旧释义不会附着到新候选，学习辅助数据也不会自动写入 userdb、排序或同步真相源。

进入正式规划时，应重新确定支持语言、开关与默认值、离线资源分发、平台降级、无障碍展示、性能预算和真实产品验收矩阵；在此之前不新增依赖、模型、权限、网络请求、ABI 或候选面板行为。

## Future Topic：自研 Rust Engine

只有至少一个真实平台、本地个人化、产品评测和同步边界稳定，并且已有明确替换收益时，才进入自研 engine。

进入条件：

- 已有公开行为规格、输入质量和延迟评测集。
- 成熟底层引擎成为可量化瓶颈，而不是主观偏好。
- 替换不破坏 engine trait、userdb、ranker、FFI、同步和平台壳。
- 实现遵守 clean-room 原则，不复制外部源码、私有结构或受限词库。

## Future Topic：Sync Server Admin Console

这是部署者可选运维界面，不属于 M3 或 M4 的必要交付。进入实现前必须固定管理员认证、scope、脱敏 API 和公网暴露策略。

它只能展示服务健康、migration、存储、备份恢复、升级回滚、认证模式和脱敏 audit 摘要；不得展示明文用户词库、输入历史、候选偏好、token、恢复码、私钥、wrapped material、signature bytes 或 encrypted payload bytes。详细边界见 [Sync Server Admin Console](sync-server-admin-console.md)。

## 里程碑证据规则

- 设计文档证明边界，不能证明产品能力已经实现。
- 单元测试证明局部语义，不能替代跨模块和真实平台证据。
- CLI、fixture 和 local smoke 不得替代系统输入法、真实 bundle 或两个真实客户端。
- 每个里程碑只维护必要退出证据；详细命令和流水写入 devlog 或 runbook。
- 当前里程碑、阻塞项和下一步只在 `docs/status/current.md` 维护。
