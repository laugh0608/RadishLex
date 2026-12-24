---
maintenance: living
---

# Linux L6 收敛与本地资产生命周期

本页供 Linux L6 验收者核对环境、证据保留与退出条件。原五台本机 UTM 和六份恢复磁盘[已经退役](../devlogs/2026-W50.md#2026-12-10-本机-utm-与-l6-恢复磁盘退役)。本页不授权操作、恢复或清理任何载体。

## 1. 收敛判断

P05B 不再把八个 crash checkpoint 全部执行为真实系统阻塞项。八个场景仍由 committed matrix、compile-isolated acceptance controller、checkpoint/resume 合同、fake runner 和 canonical evidence schema 完整覆盖；真实系统只保留三个具有不同恢复边界的代表场景：

1. `install_prepared`：旧 `38-1 → 38-2` 已闭合，覆盖首次安装 prepared、完整 process group crash、合法 guard 与 exact resume。
2. `install_artifacts_staged`：旧 `38-1 → 38-2` 已闭合，覆盖 target-only staging、fresh boot、延迟结果消歧、`completed` 与正常停止。
3. `upgrade_quiesced`：覆盖已有 source、运行程序静止、upgrade quiesced 与 exact resume。`40-2 → 40-3`已从独立 S2 副本取得实机恢复和正常停机证据。[恢复记录](../devlogs/2026-W47.md#2026-11-22-upgrade_quiesced-恢复与停机)

`upgrade_before_dpkg`、`upgrade_after_dpkg`、`upgrade_rollback_required`、`upgrade_before_source_restore` 和 `upgrade_after_source_restore` 的真实系统执行转为后续 hardening，不再阻塞 P05B 或 M5 退出。它们不得从 matrix、测试、validator 或文档合同中删除，也不能把未执行的真实系统结果写成通过。

11-22，`40-2 → 40-3`已完成连续六步及冷启动对照，原连续 L6 专机冻结终态后已退役。旧 `install_prepared` 和 `install_artifacts_staged` 按共同恢复合同引用。11-28 已封存 `upgrade_quiesced` 验收机的终态配置、EFI 和磁盘，并核实登记及原载体均已移除。后续独立 P05C 已在通用 Debian 完成 `40-4` 桌面与冷启动验收。修复包对的维护链和代表恢复仍须按[九项审计](../remediation/linux-m5-delivery-baseline-audit.md#六步维护与三个代表恢复边界)补证。[退役记录](../devlogs/2026-W48.md#2026-11-28-恢复专机退役) · [当前停止线](../status/current.md#linux-m5-系统操作停止线) · [适用性审阅](../devlogs/2026-W47.md#2026-11-22-两个历史-crash-的适用性)

<a id="5-保留的证据资产"></a>

## 2. 保留的证据资产

下列资产默认保留，不进入空间清理优先级：

- committed matrix、controller、bindings、测试和文档；
- canonical pair/handoff、refresh handoff、package/evidence archive；
- host/guest manifest、terminal、request、binding、command/result 摘要和清理 manifest；
- operation ID hash-only、脱敏 receipt/dpkg/startup/XDG/network/process 摘要；
- registration shell complete/evidence、S2/S3 manifest 与未来收敛清理证据。

保留证据仍须满足 privacy redline：不得为补齐归档重新拉取 raw operation ID、完整 receipt、完整 dpkg log、真实用户数据或冻结现场中不存在的材料。raw VM 删除前只验证既存材料，不补写或“修复”历史 evidence。

## 新环境的准入和停止条件

- 从 [M5 审计](../remediation/linux-m5-delivery-baseline-audit.md#下一轮最小实测范围)核对设备、初态、独立存储预算和回读渠道。连续 L6、代表中断与独立 P05C 分别绑定环境和包对，实际系统动作分步授权。
- 只处理本轮明确获准的测试对象。登记目标、权限、所有者、链接、实际大小及可恢复边界。出现未知占用、身份或版本漂移、证据不完整、操作中断时保持现场，禁止自动重试、补造或清理。
- 清理前单独说明精确对象、保留基线、命令、资源收益和不可逆影响。只读核对、系统变更和最终清理不继承授权。历史 Move、adopt、物化、隔离和删除步骤不可用于新环境。

<a id="2-审计基线与计量口径"></a>
<a id="3-vm-bundle-账本"></a>
<a id="4-snapshot-账本"></a>
<a id="6-安全清理控制器设计"></a>
<a id="61-静态-allowlist"></a>
<a id="62-只读-prepare"></a>
<a id="63-vm-mutation"></a>
<a id="64-snapshot-quarantine-与-purge"></a>
<a id="65-失败关闭与授权边界"></a>

<a id="7-推荐执行顺序"></a>

## 历史材料

[退役与冻结账本](../archive/retired-utm-ledger.md)记录禁用对象。[原资产账本与控制器设计](../archive/linux-utm-lifecycle.md)保留历史清单、失败条件与旧方案，不能作为现行配额或操作清单。
