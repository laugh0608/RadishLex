# RadishLex 当前状态

规划见[专题地图](../topics.md)。

## 当前判断

先在 macOS 完善离线输入、个人化和 Manager。Linux M5 在发布准备期接续。

Windows / Linux 原生兼容验收等目标设备具备后安排。移动模拟器仅清理本轮的测试应用和数据，冻结证据按下文保留。 使用容器或模拟器前核对可用空间，结束或中止仅清理本轮测试数据、临时卷和实例，保留共享资源与宿主原件。

- 11-14 固定 `40-2` seed（R `65a4147`）。`40-3`（T `fa3b2c5`）通过全仓验证、ARM64 实物核验和宿主回读。常态分支 `dev`，主线 `master`。
- `40-2 → 40-3` 已完成连续 L6 与 `upgrade_quiesced` 恢复。`40-3` 普通用户启动遇 `PermissionDenied`。`40-4` 已完成 P05C 桌面与冷启动实测，退出评审的证据已核对，剩余实机项目留待发布准备期。
- 已退出 M0-M3、M4 macOS build 38 单版本产品验收、M5-P01-P05A。Linux P05B 已有确定性 `.deb`、实际载体流式关系校验、恢复型事务核心、固定系统 observer/executor、concrete mutable port、受控维护 CLI 与 Manager/Fcitx 共用只读 startup gate。
- 精确 T `1773cae` 的常规日志覆盖八个自动中断合同。三个代表恢复边界仍须核对修复版本的实机证据。

## 能力与开放状态

里程碑退出记录只表示当时范围；实现、自动验证、实机验证、用户开放与公开发布分别判断。下表中的历史验收不覆盖新发现的验证缺口。

| 能力 | 实现与自动验证 | 实机证据 | 产品开放与发布 |
| --- | --- | --- | --- |
| macOS 离线输入与本地管理 | REV-03 缩短锁等待，REV-04 保留五项并追加用户词。[分批验证范围](../devlogs/2026-W50.md#2026-12-13-日终回顾) | build 38 历史验收，39 已验普通选词和学习。41 翻回首屏恢复六项，用数字键选「室」「市」各上屏、学习一次。延迟待测 | 已验范围限受控本地使用，尚未公开发布 |
| Linux 输入与本地管理 | Fcitx5 addon、共享 XDG/FFI、Manager | `40-4` Wayland/X11、同库与冷启动实测 | 受控本地验收；尚未公开发布 |
| Linux 安装维护 | `.deb`、事务、startup gate、八个 crash 自动合同 | `40-2 → 40-3` 的连续六步、依赖、字体、冷启动和 `upgrade_quiesced` 恢复。两个历史 crash 按共同合同引用 | P05C 实测已归档，待 M5 退出评审 |
| 加密同步 | 协议、服务、客户端及受控合成资格链 | macOS key backend 与本地 HTTPS 资格记录 | 真实用户同步关闭；目标生产部署未验收 |
| Android / Windows / iOS | Android 仅有 Keystore 能力桥；其他平台壳未落地 | 不构成完整 IME 验收 | 后续串行计划 |

2026-10-12 已确认[客户端连接规划](../client-server-connection-plan.md)：同包选官方 / 自部署，无需重编译；同步仍关闭。

## 综合审阅跟踪

- [2026-09 产品审阅](../remediation/product-review-2026-09.md)继续开放。REV-01 独占学习/隐私修复与 REV-02 SQLite 升级已有源码和限定产物证据，Linux `40-4` 已实测受保护输入、双端重开与冷启动持久化；输入质量、工具链及其余未覆盖项不由历史通过自动关闭。
- macOS 39→40 中止后恢复源程序，旧程序和数据已[整体归档](../runbooks/macos-rev01-rev02-acceptance.md#2026-12-13-当前账户整体归档)。[WAL 方案](../remediation/macos-wal-upgrade-recovery-2026-09.md)仍开放。
- macOS action `10–13`、WAL 准备/恢复编排已有合成证据，最终取消、source 正常资格及内部故障仍开放；这些支线不作为 Linux M5 前置。当前 Rime 锁不能配给冻结 Linux 旧 pair，新候选按 source-first 合同验收。
- 按原审阅跟踪输入质量、Manager 易用性和早期反馈。出现新热点再优化性能。

[历史摘要](../devlogs/2026-W46.md#整理前综合审阅跟踪)不恢复当时授权或顺位。

## 接下来的事项

1. macOS REV-03 / REV-04 原账号固定路径仍被占用。[整体封存与平台交接设计](../remediation/macos-restart-identity.md#第九批原账号整体封存与平台交接设计)已有隔离用例。先决定是否允许整套封存及如何在整卷恢复范围外保管最新凭据。真实 Rime 归属和撤出交接未验证，实机暂停。
2. 重新准入并核实来源与等价起点后，在 TextEdit [实测 `lanlvzhou` 分段与取消](../runbooks/macos-inputmethodkit-development.md#rev-03-与-rev-04-实机复验)。保留旧批次两次学习，不跨批累计。
3. 再验其余选词、隐私切换及普通与争锁时的上屏延迟。各组及回滚另授权。晋级前对同一候选补常规质量与适用的 macOS 恢复专项，每轮独立授权。
4. 过期选择被拒、有效提交不重复、隐私切换不学习且无持续卡顿时，记录收益与误伤，转 REV-09 的 Manager 导入、预览与错误提示。仅凭压力样本不启动排序器重写。

## 冻结基线与固定边界

- P04 已完成 Debian 13 ARM64 Wayland/X11、多应用输入、隐私、同库学习、Manager、导入导出与重启验收；11-14 所有者批准退役 P04 专机，历史验收结论仍只适用于当时版本。P05 不复用其历史数据。
- P05 首个载体固定为 Debian 13 ARM64 系统级本地单 package `.deb`，identity `debian-local-deb-v1`；不是公开 repository 或通用 Linux 包。layout 绑定 Manager、双 FFI、addon、RimeData/source/license、desktop/icon 与 product manifest，字体依赖发行版 `fonts-noto-cjk`/`fonts-dejavu-core`。
- 五类 operation 默认对用户 XDG 零写入并保留数据；首批升降级只接受 ABI/schema/XDG/settings/privacy/Rime contract 相同的 artifact。v1 package 不含 RadishLex maintainer scripts，外部 scripts/triggers 不能代表产品 transaction completed。
- actual `.deb`、依赖/版本/dpkg status、receipt/staging/guard、固定 `/usr/bin/dpkg` executor、`/proc/*/maps` 静止与只读 startup gate 的完整合同见 Linux 安装维护边界；current 不重复设计细节。

## 当前证据摘要

- 固定包对在同一候选完成六步维护。S2 冷启动后的五步均在同一离线 boot 完成，七节点 XDG 指纹一致。移除与重装分别返回双端 `RemovedProgram`、`AllowedProduct`。13 项归档清单 `bd7c8d3a…df5d` 已复验。[六步实测](../devlogs/2026-W47.md#2026-11-22-连续-l6-六步实测)
- 一次正常关机和一次冷启动后，离线 boot `0b73f8fd…2105d` 保持 `40-3 / completed / install / chain=6`。28 项文件、双端 `AllowedProduct`、20 项依赖、两种发行版字体和七节点 XDG 通过。归档 `58b41cae…dde2`。[冷启动对照](../devlogs/2026-W47.md#2026-11-22-连续-l6-冷启动对照与留存)
- 独立 S2 副本在离线 boot `af171935…5296` 完成 `upgrade_quiesced / chain=2` 和单次生产 resume。仅一次 dpkg 升级，终态 `40-3 / completed / upgrade / chain=2`、28 项文件、双端 `AllowedProduct` 与 XDG 均通过。恢复归档 `9a7dc6e4…f530`，正常停机归档 `6a8280fc…19e4`。[恢复与停机](../devlogs/2026-W47.md#2026-11-22-upgrade_quiesced-恢复与停机)
- `install_prepared` 的历史终态 `679b7e04…c544` 和 `install_artifacts_staged` 的历史终态 `7fcef38e…0e3d` 经审阅可引用于 `Prepared` 与 `ArtifactsStaged` 的共同安装恢复合同。实测来自旧 `38-1 → 38-2` 包对，新 `40-2 → 40-3` 的两项 install crash 未重放，旧原始归档本轮未逐件复算。[适用性审阅](../devlogs/2026-W47.md#2026-11-22-两个历史-crash-的适用性)
- 前五批已退休 17 个 raw bundle。11 月 8 日另退休 4 份旧载体及 S2/S3 磁盘，保留快照配置、EFI、handoff、清单和失败证据。
- 原入口中的精确证据流水已原样移入[本周周志的入口归档](../devlogs/2026-W36.md#2026-09-05入口历史证据归档)。这是文档迁移，不是现场复验；操作前仍需按 runbook 重新满足资格与授权。

## 停止线

- build 41 设备号变化，旧凭据缺历史卷身份。冻结候选、安装副本、合成库、附属文件及凭据，禁止回填、继续输入或清理。
- `target/imk-verify.LSMIT0/src/` 已清理，保留父目录记录及撤出证据。
- 保留 `target/` 下 `imk-identity.bxm2u_nx/`、`imk-visibility.coc0snq_/`、`imk-retire.z90eso9w/`。清理授权已用完。
- [R 记录](../devlogs/2026-W46.md#2026-11-13-source-seed-所有者审阅与-r-锚点)固定 S `c038602`。原连续 L6 和 `upgrade_quiesced` 专机均已退役，旧终态及 S0/S1/S2 磁盘已清理，包对和取证记录保留。
- macOS `aad9cf8ac2dae71b2b659e96a91ea706` 外层 `rolled_back`，数据 `aborted_preserved`。12-13 归档前主库摘要及设备号已变，WAL/SHM 已不在原路径。归档 7 项后原路径空，TIS 归零，进程停止，privacy false。39/40 构建和恢复安装器已退役。归档禁用作测试或升级源，不回填、清理或重试。新系统动作另行授权。
- 五批均闭合`deleted`，第五批manifest为`a65abab2…1b106`；授权均已消费，不得复跑。
- 第五批证据、projection 与 S2 的留存证据冻结，三台 bundle 已 absent；不得恢复、重建、注册或复用。
- 未获后续单步授权不得在真实 guest 再运行产品 `dpkg`、写 `/usr`/`/var` 或用户 XDG、修改 Fcitx profile/autostart/systemd、启停 Manager/Fcitx/桌面会话，或执行 upgrade/repair/remove/rollback/reinstall。
- 本机已停用 Windows / Linux UTM。
- 第三台rollback `EFD15599…BBDD`、remove `5EA2BAA2…27A2`与reinstall `E671DB9C…D465`的bundle均已删除；终态与退休证据冻结，不得恢复、重建、注册或复用。
- 旧pair与新pair失败现场只保留持久证据；已删除的`FD24ADFF…17C056`、`B0B826F6…87B3`、`5B19AEF1…7DAB`及`BE3579E0…37F8`不得恢复package、重新注册、重建或复用。
- 新`d75818f` handoff仅作为冻结输入；第三台clone bundle已删除，不得恢复、重建、注册、复用或与旧pair混搭。
- v2 clone失败证据`65160b12…c1859`须原样保留；不得沿用本批授权重试clone、重启UTM或把exit 0记为成功。
- 七次host诊断证据`158fe177…77c`/`8ccdbb9f…dc7`/`f952953a…e5ddf`/`34ae0563…743e`/`9da78f78…08ae`/`44043282…4ae8`/`206aa335…7b56c`均须冻结，不覆盖、补写或复用。v7只定位host UTM/AppKit失败机制，不授权原target retry、`--hide`试跑、GUI动作或把更深根因写成已证实。
- v4 launch至exact resume证据与UUID `50B75F88…8038`须冻结；bundle已删除，不得恢复、重建、注册或复跑。transaction权威仍是`7fcef38e…0e3d`的`completed`，删除前VM终态权威是`096fe01f…e133`的`stopped-verified`。
- 旧boot、恢复、fresh两阶段及结果消歧根全部冻结，不复跑、覆盖、补拉或清理。`recovery-qualified`只证明只读恢复前门，不授权resume；无新授权不得query/start、resume、retry/stop/quit。
- fresh-boot resume attempt `d75818f-v4-install-artifacts-staged-fresh-boot-resume-20260827-v1`与host/guest根已消费并冻结；不得补拉、复跑、重建secret、retry/cleanup、再次resume/postflight或据`state-indeterminate`修补现场。调用后不得无授权追加query/start/stop/quit。
- transaction-state v1/v2、deferred-result及terminal-stop根冻结。21项结果只证明该boot的transaction为`completed`，28项stop结果只证明同一授权调用内目标已正常停止并完成host交叉检查；不得补拉、复跑probe、query/start/stop、resume/dpkg/retry/repair/cleanup或改写现场。
- registration shell v1-v3 control根与manifest `3e21aa02…e3c34`/`3c9c7ee8…3f604`/`ae3fb81b…4a511`冻结；不得覆盖、复用或解释为已创建。
- clone v1/v2 根与 `Evidence-v5` 冻结。曾位于默认 Documents 的 partial 已退役，不得重建或冒充 S2。
- P04 载体已退役，不恢复或复跑旧现场。不自动清理当前 operation、receipt、失败材料或 staging。
- 不发布 macOS build 38–41 或 Linux package，不推送、创建 tag/Release、修改远端设置，不并行推进 Android、Windows 或 iOS。
- 输入热路径保持本地；P0 永不学习/同步，P1 原始事件只本地，P2 只允许端到端加密对象。

<a id="下一阶段linux-m5-交付收口"></a>

## 发布准备期的 Linux M5 交付收口

本轮 macOS 输入与 Manager 达标，新 Debian 13 ARM64 环境与候选包对就绪后，按下表复验。遵守下文系统操作停止线，无需等[后续平台](../roadmap.md#后续平台与统一发布评审)完成。

11-28 `40-3 → 40-4` 真实输入准入通过。S `fa3b2c5`、R `1ac7e84`、T `1773cae`。精确 T 的可靠性专项 22/22 通过。[T 准入](../devlogs/2026-W48.md#2026-11-28-40-4-目标提交与包对准入) · [可靠性专项记录](../devlogs/2026-W48.md#2026-11-28-日终回顾与目标提交验证)

12-02 PR #14 门禁通过，两分支同步至 `2400e17`。12-03 精确 T 在 macOS 宿主复用已核验的产品和 Installer payload，`./scripts/check-repo.sh` 五个常规组件全部通过。[W49 常规复验记录](../devlogs/2026-W49.md#2026-12-03-精确-t-常规门禁通过)

12-03 核验 ARM64 包对，通用 Debian 单次升级并复核 `40-4 / completed / upgrade / chain=3`。[实物核验](../devlogs/2026-W49.md#2026-12-03-40-4-arm64-离线装配与实物核验) · [终态补证](../devlogs/2026-W49.md#2026-12-03-40-4-安装终态只读补证)

| 专题内顺位 | 发布准备期事项 | 完成条件 |
| --- | --- | --- |
| 1 | 补齐 `40-3 → 40-4` 维护实机证据 | 九项证据已核对。专题恢复时复核候选身份与宿主载体，再按批验证连续 L6 与代表恢复。[证据与下一批范围](../remediation/linux-m5-delivery-baseline-audit.md#40-4-退出评审材料) |
| 2 | 形成 M5 退出结论 | 汇总维护证据、精确 T 门禁和独立 P05C。登记首次跨窗 13→16 触发点未定、分步单选 16→17，判定是否仍有严重缺陷。通过后按路线图转入 Android。[P05C 终态](../devlogs/2026-W49.md#d-批冷启动与最终停机) |

旧包对的 40-2 seed 见[T 记录](../devlogs/2026-W46.md#2026-11-14-t40-3-日终回顾与批次结果)。[合同](../remediation/linux-m5-source-first-contract.md)与[前门](../runbooks/linux-source-first-assembly.md#v3-seed-只读前门)继续适用。

出口沿[路线图](../roadmap.md#m5linux-fcitx5-离线输入与个人化产品)：固定 Debian13 ARM64 本地 `.deb`，当前输入/个人化/隐私/持久化通过，连续 L6、八个 crash 自动合同、三个代表实际恢复边界和独立 P05C 闭合。不增加全部 Linux 平台、macOS 遗留清零或公开发布为 M5 条件。

后置：macOS WAL 新升级及 Q2/F0/W0/最终取消、其余五个真实 crash hardening、新 VM 管理/clone/迁移框架、Android/Windows/iOS、真实用户同步，以及无新热点的性能/CI 极限优化。macOS action `10–13` 与已有自动证据保留，冻结现场不重试真实 40；完整发布顺序不变。

## Linux M5 系统操作停止线

12-10 已退役本机五台 Windows / Linux UTM，包括第二轮首装专机。六份 L6 历史恢复磁盘已删除，配置、清单、日志及包对留存供核对。[首装记录](../devlogs/2026-W48.md#2026-11-28-40-3-第二轮离线首装取证)

1. 留存的旧证据只用于历史审阅。迁移映射见 `datas/_organization/2026-11-01/`。旧 Move、adopt 和物化控制仅用于审阅历史，后续实机前门按新 source/pair 和实际载体重新建立。
2. 新 Linux 机器到位后重新建立测试初态、确认载体身份及存储预算。
3. 连续 L6 与独立 P05C 按序验收，实机操作和完整门禁按轮授权。

## 验证入口

- [PR #16](../devlogs/2026-W51.md) 的 CI 与宿主恢复专项通过，仅覆盖 `ac0f1f68`。[验证手册](../runbooks/repository-validation.md#ci-触发与聚合)

旧 T `fa3b2c5` 的[验证记录](../devlogs/2026-W46.md#2026-11-14-t40-3-日终回顾与批次结果)仅覆盖 `40-3`。

本机日常入口为 `./scripts/check-repo.sh --component dev`，按改动选择定向测试。发布准备期再按[仓库验证手册](../runbooks/repository-validation.md)与 [L6 验收矩阵](../runbooks/linux-l6-package-matrix.md)复核 Linux 包、启动和恢复专项。

## 阅读索引

- [Linux M5 交付基线审计](../remediation/linux-m5-delivery-baseline-audit.md)
- [路线图](../roadmap.md)
- [Linux 安装维护边界](../linux-installation-maintenance-boundary.md)
- [Linux Fcitx5 平台边界](../linux-fcitx5-boundary.md)
- [Linux Manager 本地验收边界](../linux-manager-local-acceptance.md)
- [Linux L6 Debian package matrix runbook](../runbooks/linux-l6-package-matrix.md)
- [Linux L6 收敛与本地资产生命周期](../runbooks/linux-l6-asset-lifecycle.md)
- [Linux P05C 独立实机验收方案](../runbooks/linux-p05c-acceptance.md)
- [本周周志](../devlogs/2026-W51.md)
