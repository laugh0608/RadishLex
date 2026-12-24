---
maintenance: frozen
---

# Linux 历次产品装配与中断恢复

本页供维护者追溯早期包对的操作结果、失败与修正。下文时态限当时现场，旧系统与载体禁止复用或重建。原入口见[对应专题](../technical-plan.md)。当前顺位和授权边界以[当前状态](../status/current.md)为准。

第三套pair完成source install/S1/S2，第四套暴露source chain不连续，第五套为`rolled_back`，第六套形成target `completed`与S3。healthy repair短路已修复为fresh repair必须消费permit并apply一次、只有proof-backed retry可零重复；当前Linux product默认119项、L6-feature 124项测试覆盖共享锁父目录与五类operation。maintenance-refresh锚定未改写target package/evidence和production-only ELF；独立clone已依次真实闭合repair、rollback、默认remove与reinstall，形成chain 3/4/5，完整payload或移除语义、startup、XDG零漂移、进程与断网postflight均通过。各clone和host evidence只承担各自真相源，精确receipt、dpkg delta与磁盘identity进入L6 runbook/devlog，不在架构计划重复流水。

首个`install_prepared`曾因startup遗漏Debian精确`01777`共享锁父目录合同而于resume/dpkg前失败关闭；共享策略修复后，clean clone已在同一断网boot闭合input、fresh-absent preflight、prepared checkpoint与exact resume。第二个`install_artifacts_staged`以typed guest合同、首次安装Rust回归和matrix交叉校验固定不同于前一case的receipt/staging/startup预期。host orchestration不能以CLI退出码单独判定成功：start/clone/launch/network/input/preflight/checkpoint控制均须绑定clean head、冻结manifest、精确target与create-new输出，并以terminal list/status/backend、descriptor文件身份或guest逐字回读等后置事实联合判定；未知状态失败关闭且不自动retry/cleanup/stop。canonical input使用确定性USTAR、私有guest staging、no-replace原子切换与state resolution；negative preflight在生成operation ID前固定package/state/dpkg/startup/XDG/process/network，checkpoint控制只在这些条件保持时生成一个guest-local ID、调用一次acceptance并向host导出hash。repository-only合成门禁不替代真实系统证据，精确实机进度、资产和下一授权只读`current`与L6 runbook。其余crash、连续完整L6和P05C仍未闭合；IBus仅在Fcitx5退出后有明确需求时评估。完整边界见 [Linux Fcitx5 平台边界](../linux-fcitx5-boundary.md)、[Linux Manager 本地验收边界](../linux-manager-local-acceptance.md)、[Linux 安装维护边界](../linux-installation-maintenance-boundary.md) 与 [L6 runbook](../runbooks/linux-l6-package-matrix.md)。
