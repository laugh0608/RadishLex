---
maintenance: frozen
---

# Linux M5 历史基线与证据摘录

本页为退出评审者保留原状态入口中的版本、提交、摘要和适用性记录。下文“固定包对”指 40-2 → 40-3，不能继承到 40-4。旧命令、资产与授权禁止复用。原入口见[对应专题](../status/current.md)。当前顺位和授权边界以[当前状态](../status/current.md)为准。

## 冻结基线与固定边界

- P04 已完成 Debian 13 ARM64 Wayland/X11、多应用输入、隐私、同库学习、Manager、导入导出与重启验收；11-14 所有者批准退役 P04 专机，历史验收结论仍只适用于当时版本。P05 不复用其历史数据。
- P05 首个载体固定为 Debian 13 ARM64 系统级本地单 package `.deb`，identity `debian-local-deb-v1`；不是公开 repository 或通用 Linux 包。layout 绑定 Manager、双 FFI、addon、RimeData/source/license、desktop/icon 与 product manifest，字体依赖发行版 `fonts-noto-cjk`/`fonts-dejavu-core`。
- 五类 operation 默认对用户 XDG 零写入并保留数据；首批升降级只接受 ABI/schema/XDG/settings/privacy/Rime contract 相同的 artifact。v1 package 不含 RadishLex maintainer scripts，外部 scripts/triggers 不能代表产品 transaction completed。
- `.deb` 实物、依赖、dpkg 状态、事务材料、固定执行器、静止和只读启动门禁的完整合同见[安装维护边界](../linux-installation-maintenance-boundary.md)。

## 当前证据摘要

- 固定包对在同一候选完成六步维护。S2 冷启动后的五步均在同一离线 boot 完成，七节点 XDG 指纹一致。移除与重装分别返回双端 `RemovedProgram`、`AllowedProduct`。13 项归档清单 `bd7c8d3a…df5d` 已复验。[六步实测](../devlogs/2026-W47.md#2026-11-22-连续-l6-六步实测)
- 一次正常关机和一次冷启动后，离线 boot `0b73f8fd…2105d` 保持 `40-3 / completed / install / chain=6`。28 项文件、双端 `AllowedProduct`、20 项依赖、两种发行版字体和七节点 XDG 通过。归档 `58b41cae…dde2`。[冷启动对照](../devlogs/2026-W47.md#2026-11-22-连续-l6-冷启动对照与留存)
- 独立 S2 副本在离线 boot `af171935…5296` 完成 `upgrade_quiesced / chain=2` 和单次生产 resume。仅一次 dpkg 升级，终态 `40-3 / completed / upgrade / chain=2`、28 项文件、双端 `AllowedProduct` 与 XDG 均通过。恢复归档 `9a7dc6e4…f530`，正常停机归档 `6a8280fc…19e4`。[恢复与停机](../devlogs/2026-W47.md#2026-11-22-upgrade_quiesced-恢复与停机)
- `install_prepared` 的历史终态 `679b7e04…c544` 和 `install_artifacts_staged` 的历史终态 `7fcef38e…0e3d` 经审阅可引用于 `Prepared` 与 `ArtifactsStaged` 的共同安装恢复合同。实测来自旧 `38-1 → 38-2` 包对，新 `40-2 → 40-3` 的两项 install crash 未重放，旧原始归档本轮未逐件复算。[适用性审阅](../devlogs/2026-W47.md#2026-11-22-两个历史-crash-的适用性)
- 前五批已退休 17 个 raw bundle。11 月 8 日另退休 4 份旧载体及 S2/S3 磁盘，保留快照配置、EFI、handoff、清单和失败证据。
- 原入口中的精确证据流水已原样移入[本周周志的入口归档](../devlogs/2026-W36.md#2026-09-05入口历史证据归档)。这是文档迁移，不是现场复验；操作前仍需按 runbook 重新满足资格与授权。

## 修复候选的原始准入记录

11-28 `40-3 → 40-4` 真实输入准入通过。S `fa3b2c5`、R `1ac7e84`、T `1773cae`。精确 T 的可靠性专项 22/22 通过。[T 准入](../devlogs/2026-W48.md#2026-11-28-40-4-目标提交与包对准入) · [可靠性专项记录](../devlogs/2026-W48.md#2026-11-28-日终回顾与目标提交验证)

12-02 PR #14 门禁通过，两分支同步至 `2400e17`。12-03 精确 T 在 macOS 宿主复用已核验的产品和 Installer payload，`./scripts/check-repo.sh` 五个常规组件全部通过。[W49 常规复验记录](../devlogs/2026-W49.md#2026-12-03-精确-t-常规门禁通过)

12-03 核验 ARM64 包对，通用 Debian 单次升级并复核 `40-4 / completed / upgrade / chain=3`。[实物核验](../devlogs/2026-W49.md#2026-12-03-40-4-arm64-离线装配与实物核验) · [终态补证](../devlogs/2026-W49.md#2026-12-03-40-4-安装终态只读补证)

旧包对的 40-2 seed 见[T 记录](../devlogs/2026-W46.md#2026-11-14-t40-3-日终回顾与批次结果)。[合同](../remediation/linux-m5-source-first-contract.md)与[前门](../runbooks/linux-source-first-assembly.md#v3-seed-只读前门)继续适用。

旧 T `fa3b2c5` 的[验证记录](../devlogs/2026-W46.md#2026-11-14-t40-3-日终回顾与批次结果)仅覆盖 `40-3`。
