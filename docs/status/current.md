---
maintenance: living
projectLifecycle: active
---

# RadishLex 当前状态

本页给维护者和验收者确定当前顺位、阻塞和停止线。交付范围见[路线图](../roadmap.md)，模块与子专题见[能力地图](../topics.md)。本页不授权系统操作。

## 当前判断

主线是 [macOS 本机连续升级](../roadmap.md#macos-本机连续升级)。采用方案 A，在当前 Mac、当前账号一次性退役开发版 41，分时构建和首装 `26.7.1 (42)`，后续原位升级。已审阅退役与安装路径，完成候选仓库准备、部分合成验证及[首轮元数据盘点](../runbooks/macos-build41-retirement.md#第一批只做元数据盘点)。旧程序登记仍冲突。尚未清理、退役、构建或首装。受管版核实来源后恢复 REV-03 / REV-04，再完善 Manager。Linux M5 留到发布准备期。

M0–M3、M4 的 build 38 单版本验收、M5-P01–P04 和 P05A 已按当时范围退出。常态分支 `dev`，主线 `master`。

<a id="当前证据摘要"></a>

## 能力与开放状态

里程碑退出和历史验收仅覆盖当时范围，不能关闭新发现的缺口。

| 能力 | 实现与自动验证 | 实机证据 | 产品开放与发布 |
| --- | --- | --- | --- |
| macOS 离线输入与本地管理 | REV-03 缩短锁等待，REV-04 保留五项并追加用户词。[分批验证范围](../devlogs/2026-W50.md#2026-12-13-日终回顾) | build 38 历史验收，39 已验普通选词和学习。41 翻回首屏恢复六项，用数字键选「室」「市」各上屏、学习一次。延迟待测 | 已验范围限受控本地使用，尚未公开发布 |
| macOS 安装维护 | 双层事务、原装配重装和 [Manager 启动](../devlogs/2026-W51.md#2026-12-19-macos-载体复验与-manager-启动)已分批定向验证。[内部复验](../runbooks/macos-release-carrier.md#历史载体内部复验)使用模拟挂载和签名，[维护接续](../remediation/macos-restart-identity.md#普通维护整改结果)使用合成目录 | 38 单版本，39→40 中止恢复 | 本机连续升级待验 |
| Linux 输入与本地管理 | Fcitx5 addon、共享 XDG/FFI、Manager | `40-4` Wayland/X11、同库与冷启动实测 | 受控本地验收；尚未公开发布 |
| Linux 安装维护 | `.deb`、事务、startup gate、八个 crash 自动合同 | `40-2 → 40-3` 的连续六步、依赖、字体、冷启动和 `upgrade_quiesced` 恢复。两个历史 crash 按共同合同引用 | P05C 实测已归档，待 M5 退出评审 |
| 加密同步 | 协议、服务、客户端及受控合成资格链 | macOS key backend 与本地 HTTPS 资格记录 | 真实用户同步关闭；目标生产部署未验收 |
| Android / Windows / iOS | Android 仅有 Keystore 能力桥；其他平台壳未落地 | 不构成完整 IME 验收 | 后续串行计划 |

首个正式版本仍关闭真实用户同步。[同包选择官方或自部署](../client-server-connection-plan.md)属于后续交付，目标环境与用户开放分别评审。

<a id="综合审阅跟踪"></a>

## 当前执行专题

- [载体、运行来源与恢复](../remediation/macos-restart-identity.md#签名载体留存运行来源与恢复准入)先解决[旧现场退出](../runbooks/macos-build41-retirement.md)，再核实同账号首装。[WAL 与升级恢复](../remediation/macos-wal-upgrade-recovery-2026-09.md)承接事务缺口。动作 10–13 只有仓库与合成证据，保存取消材料不授予最终释放资格。
- [综合产品审阅](../remediation/product-review-2026-09.md)继续跟踪 REV-01–10。隐私与 SQLite 修复仅覆盖已验证版本。输入质量、工具链和 Manager 改进按原关闭条件分别判断。[日常体验对照](../remediation/product-review-2026-09.md#日常输入与管理体验的后续计划)随对应任务接续，不增加前置条件。

## 接下来的事项

1. **下一步只读复核，交付清单后停。** 在当前 Mac、当前账号另行授权[核对 41 和两条归档登记](../runbooks/macos-build41-retirement.md#先核对清单)。区分残留登记与实际程序，核实数据归属、占用和恢复依赖。按精确对象列出拟删、迁出、保留、待查及预计逻辑字节，注明保留例外。9 个升级守卫名称单列，不连接或删除。本批不查 TIS、不改系统、不清理。
2. 按[处置顺序](../runbooks/macos-build41-retirement.md#先划定对象)分别核准输入源退出、冲突程序处置、固定数据根腾位和复查。无关旧归档、试验输出和日志可后置。未通过[退役出口](../runbooks/macos-build41-retirement.md#分项处置与退役出口)不得构建产品、跑完整门禁或首装。
3. 退出后分步授权，固定含 build 42 的干净提交，按[装配顺序](../runbooks/macos-installer-user-domain-acceptance.md#同一候选的门禁和装配顺序)验证空前驱、门禁、签名、真实镜像及[原件取回](../runbooks/macos-release-carrier.md#候选原件保管和取回)。[退出构建后重新取证](../runbooks/macos-build41-retirement.md#同一账号如何从构建切回验收)，引入载体前后复核登记和静止。首装只到 [D.4](../runbooks/macos-installer-user-domain-acceptance.md#d-首次安装人工添加与启动)，停在双程序启动前。破坏性[维护中断](../macos-installation-transaction.md#普通维护的写入与接续)另批验，不打断连续链。跨设备号、旧程序资格和取消最终释放仍关闭。
4. 按[社区签名模式](../runbooks/macos-inputmethodkit-development.md#社区装配的实际进程核验)核实受管程序来源、新合成库与等价起点后，先在 TextEdit [实测 `lanlvzhou` 分段与取消](../runbooks/macos-inputmethodkit-development.md#受管版本输入准入)。旧批两次学习不跨批累计。
5. 按[本机 A → B → C](../runbooks/macos-installer-user-domain-acceptance.md#本机开发连续升级)实测两次连续升级、其余选词、隐私切换及普通与争锁上屏延迟。各组及回滚另授权。晋级前按同一提交复核常规质量与适用 macOS 恢复专项。完整验证授权覆盖同一修复闭环的首跑、修复与复跑，目标变化另行授权。
6. 过期选择被拒、有效提交不重复、隐私切换不学习且无持续卡顿时，记录收益与误伤，转 REV-09 的 Manager 导入、预览与错误提示。仅凭压力样本不启动排序器重写。

## 冻结基线与固定边界

macOS 内部资产[按用途保留](../runbooks/macos-build41-retirement.md#按用途保留)。受管开发版通常保留当前和上一版原件，另保留仍被复验、升级和恢复引用的材料。39–41 均非受管前驱。Linux P04 专机已退役，P05 不复用其历史数据。当前 Rime 锁不能配给冻结 Linux 旧包对。[历史证据摘要](../archive/linux-m5-evidence-notes.md)只按原版本和环境引用。

## 停止线

- [列明的 macOS 旧资产](../runbooks/macos-build41-retirement.md#先划定对象)解除整批冻结，不再要求保留所有原件。未授权清理、移动或变更系统。不得复跑、补凭据、回填或用作升级源。真实或归属不明的数据、未决事务、在用材料及唯一故障证据继续保护。
- [历史账本](../archive/retired-utm-ledger.md)保留各批结论。已退役 UTM、Linux 冻结证据及其禁用边界不变。
- 未获后续单步授权不得在真实 guest 再运行产品 `dpkg`、写 `/usr`/`/var` 或用户 XDG、修改 Fcitx profile/autostart/systemd、启停 Manager/Fcitx/桌面会话，或执行 upgrade/repair/remove/rollback/reinstall。
- 本机已停用 Windows / Linux UTM，原生兼容验收等目标设备就绪。容器或模拟器使用前核对空间，退出或中止仅清理本轮获准的测试对象，保留共享资源、冻结证据与宿主原件。
- 不发布 macOS build 38–41 或 Linux package，不推送、创建 tag/Release、修改远端设置，不并行推进 Android、Windows 或 iOS。
- 输入热路径保持本地；P0 永不学习/同步，P1 原始事件只本地，P2 只允许端到端加密对象。

<a id="下一阶段linux-m5-交付收口"></a>

## 发布准备期的 Linux M5 交付收口

macOS 输入与 Manager 达标，新 Debian 13 ARM64 环境和候选包对就绪后，按 [M5 基线审计](../remediation/linux-m5-delivery-baseline-audit.md#40-4-退出评审材料)恢复验收。先复核 [source-first 合同](../remediation/linux-m5-source-first-contract.md)和[载体初态](../remediation/linux-m5-delivery-baseline-audit.md#下一轮最小实测范围)。

1. `40-3 → 40-4` 的精确 T `1773cae` 已覆盖八个自动中断合同，独立 P05C 已实测。按[九项表](../remediation/linux-m5-delivery-baseline-audit.md#六步维护与三个代表恢复边界)补连续 L6、冷启动与修复版本三个代表恢复边界的适用证据。旧包对、单次升级及仓库 `42-1` 元数据不能补缺。
2. [退出评审](../remediation/linux-m5-delivery-baseline-audit.md#p05c-与退出判定)核对独立 P05C 适用性和首次跨窗 13→16 触发未定、分步单选 16→17 的差异，排除严重缺陷后按[原出口](../roadmap.md#m5-收口范围)转入 Android。

其余五个真实中断、VM 管理框架及没有新热点的 CI / 性能优化均后置。不扩大 Linux 发行范围，不附加 macOS 遗留清零或公开发布条件。

## Linux M5 系统操作停止线

12-10 已退役本机五台 Windows / Linux UTM，包括第二轮首装专机。六份 L6 历史恢复磁盘已删除，配置、清单、日志及包对留存供核对。[最终退役记录](../devlogs/2026-W50.md#2026-12-10-本机-utm-与-l6-恢复磁盘退役)

1. 留存的旧证据只用于历史审阅。迁移映射见 `datas/_organization/2026-11-01/`。旧 Move、adopt 和物化控制仅用于审阅历史，后续实机前门按新 source/pair 和实际载体重新建立。
2. 新 Linux 机器到位后重新建立测试初态、确认载体身份及存储预算。
3. 连续 L6 与独立 P05C 按序验收，实机操作和完整门禁按轮授权。

<a id="阅读索引"></a>

## 验证入口

- [PR #16](../devlogs/2026-W51.md) 的 CI 与宿主恢复专项通过，仅覆盖 `ac0f1f68`。[验证手册](../runbooks/repository-validation.md#ci-触发与聚合)
- 文档、静态检查和受影响模块定向测试可直接执行。跨语言 `--component dev`、全仓及完整专项验证须当次授权，经 `./scripts/run-low-impact.sh` 启动。授权覆盖同一目标的首跑、修复与复跑，目标改变重新确认。
- 发布准备期另按 [L6 矩阵](../runbooks/linux-l6-package-matrix.md)与 [P05C 手册](../runbooks/linux-p05c-acceptance.md)逐步核验。详细进展见[本周周志](../devlogs/2026-W52.md)。
