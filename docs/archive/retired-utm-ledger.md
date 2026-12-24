---
maintenance: frozen
---

# 已退役 UTM VM 与历史冻结证据账本

用途：归档自 [当前状态](../status/current.md) 迁出的已退役 Windows / Linux UTM 虚拟机墓碑 UUID、manifest 摘要与五批历史冻结证据停止线，以便追溯冻结边界而不膨胀日常状态入口。

读者：维护者、审阅者与需要核对历史 Linux M5 / P04–P05 实机退役证据的协作者。

不包含：当前活跃开发顺位、新环境准入授权或任何恢复/复用/清理指令。

后续退役见 [12 月 10 日 UTM 与恢复磁盘](../devlogs/2026-W50.md#2026-12-10-本机-utm-与-l6-恢复磁盘退役)及 [12 月 13 日 macOS 39/40](../devlogs/2026-W50.md#2026-12-13-macos-旧构建退役)。两批均不能作为新验收起点。

## 冻结与退役记录（禁止复跑、恢复、重建、注册、覆盖或复用）

- 五批均闭合 `deleted`，第五批 manifest 为 `a65abab2…1b106`；授权均已消费，不得复跑。
- 第五批证据、projection 与 S2 的留存证据冻结，三台 bundle 已 absent；不得恢复、重建、注册或复用。
- 第三台 rollback `EFD15599…BBDD`、remove `5EA2BAA2…27A2` 与 reinstall `E671DB9C…D465` 的 bundle 均已删除；终态与退休证据冻结，不得恢复、重建、注册或复用。
- 旧 pair 与新 pair 失败现场只保留持久证据；已删除的 `FD24ADFF…17C056`、`B0B826F6…87B3`、`5B19AEF1…7DAB` 及 `BE3579E0…37F8` 不得恢复 package、重新注册、重建或复用。
- 新 `d75818f` handoff 仅作为冻结输入；第三台 clone bundle 已删除，不得恢复、重建、注册、复用或与旧 pair 混搭。
- v2 clone 失败证据 `65160b12…c1859` 须原样保留；不得沿用本批授权重试 clone、重启 UTM 或把 exit 0 记为成功。
- 七次 host 诊断证据 `158fe177…77c` / `8ccdbb9f…dc7` / `f952953a…e5ddf` / `34ae0563…743e` / `9da78f78…08ae` / `44043282…4ae8` / `206aa335…7b56c` 均须冻结，不覆盖、补写或复用。v7 只定位 host UTM/AppKit 失败机制，不授权原 target retry、`--hide` 试跑、GUI 动作或把更深根因写成已证实。
- v4 launch 至 exact resume 证据与 UUID `50B75F88…8038` 须冻结；bundle 已删除，不得恢复、重建、注册或复跑。transaction 权威仍是 `7fcef38e…0e3d` 的 `completed`，删除前 VM 终态权威是 `096fe01f…e133` 的 `stopped-verified`。
- 旧 boot、恢复、fresh 两阶段及结果消歧根全部冻结，不复跑、覆盖、补拉或清理。`recovery-qualified` 只证明只读恢复前门，不授权 resume；无新授权不得 query/start、resume、retry/stop/quit。
- fresh-boot resume attempt `d75818f-v4-install-artifacts-staged-fresh-boot-resume-20260827-v1` 与 host/guest 根已消费并冻结；不得补拉、复跑、重建 secret、retry/cleanup、再次 resume/postflight 或据 `state-indeterminate` 修补现场。调用后不得无授权追加 query/start/stop/quit。
- transaction-state v1/v2、deferred-result 及 terminal-stop 根冻结。21 项结果只证明该 boot 的 transaction 为 `completed`，28 项 stop 结果只证明同一授权调用内目标已正常停止并完成 host 交叉检查；不得补拉、复跑 probe、query/start/stop、resume/dpkg/retry/repair/cleanup 或改写现场。
- registration shell v1-v3 control 根与 manifest `3e21aa02…e3c34` / `3c9c7ee8…3f604` / `ae3fb81b…4a511` 冻结；不得覆盖、复用或解释为已创建。
- clone v1/v2 根与 `Evidence-v5` 冻结。曾位于默认 Documents 的 partial 已退役，不得重建或冒充 S2。
- P04 载体已退役，不恢复或复跑旧现场。不自动清理当前 operation、receipt、失败材料或 staging。

## macOS IMK 临时目录与历史退役留存证据

下列 macOS 留存描述仅指当时结果。自 2026-12-24 起，内部试验资产按[现行清单](../runbooks/macos-build41-retirement.md#先划定对象)逐项判断。Linux 与 UTM 的冻结范围不变。

- `target/imk-verify.LSMIT0/src/` 已清理，保留父目录记录及撤出证据。
- 当时保留 `target/` 下 `imk-identity.bxm2u_nx/`、`imk-visibility.coc0snq_/`、`imk-retire.z90eso9w/`；当批授权已结束，禁止复用。
- [R 记录](../devlogs/2026-W46.md#2026-11-13-source-seed-所有者审阅与-r-锚点)固定 S `c038602`。原连续 L6 和 `upgrade_quiesced` 专机均已退役，旧终态及 S0/S1/S2 磁盘已清理，包对和取证记录保留。
- macOS `aad9cf8ac2dae71b2b659e96a91ea706` 外层 `rolled_back`，数据 `aborted_preserved`。12-13 归档前主库摘要及设备号已变，WAL/SHM 已不在原路径。归档 7 项后原路径空，TIS 归零，进程停止，privacy false。39/40 构建和恢复安装器已退役。归档禁用作测试或升级源，不回填或重试；新系统动作另行授权。
