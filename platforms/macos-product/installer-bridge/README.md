# RadishLex macOS Installer Bridge

本文说明 AppKit Installer 与 Rust `InstallerDriver` / `InstallerExecutor` 之间的版本化原生边界，面向安装器、平台适配和产品门禁维护者。本文不包含程序停止、系统输入源修改、发布签名、公证或 DMG。

[普通维护确认](src/maintenance.rs)把原 Installer 摘要和展示时的回执绑定保留在 AppKit 所在线程，确认时只能消费一次。原件缺失时拒绝维护，单独隐藏不可用的次要移除动作不影响升级。启动要求见[原安装器手册](../../../docs/runbooks/macos-release-carrier.md#普通修复与移除的原安装器)。

`include/radishlex_installer_bridge.h` 固定 ABI v1 的整数枚举、POD snapshot 和三个已绑定 symbol。Objective-C 只把已知整数映射为 `InstallerDriver` v1 字段；未知版本、枚举、进度或 action 一律失败关闭。

`RADISHLEX_INSTALLER_ACTION_ABORT_PRE_SWITCH_UPGRADE = 9` 是 ABI v1 的可加 action；POD、symbol 与 contract version 保持不变。旧 reader 对未知 action 失败关闭，当前 Rust/Objective-C 双向映射和四项 authorization bits 由合同测试覆盖。恢复状态经 Executor 双 receipt 只读检查投影；生产入口不把普通 resume 当作中止恢复。

维护 phase `7–12` 对应准备、取消请求、源库收尾、材料保留、等待资格和请求已归档。阶段 `12` 保留原 ABI 名称 `RADISHLEX_INSTALLER_PHASE_CANCELLATION_COMPLETED`，仅表明读到了归档位置。最后请求改名后仍可能中断。阶段 `11/12` 只可刷新。ABI v1 的 POD、symbol 和 version 保持，未知组合失败关闭。查询不调用写入口。完整交接或终态封存可提供 `ContinuePreparedUpgrade` / `10`，固定为 preparing_source、upgrade、实际 outer state/progress 和手动静止提示。详见[维护投影](../../../docs/macos-installer-app-boundary.md#准备与取消的只读维护投影)。

Rust `dispatch_installer_action` 接受本次调用已授权的 intent，拒绝 UI 自报 operation、路径、receipt state 或产品身份。已有首装、重试和重装会重新授权并核对原回执绑定。全新首装从根缺失时的授权接续到本次创建的 store，创建后不能再凭无回执状态取得授权。Rust 内部身份不进入 C ABI。生产 bootstrap 使用 `geteuid/getpwuid_r` 取得 authoritative current-user home，只从当前 executable 固定反推 `RadishLex Installer.app/Contents/Resources`，并严格读取 sealed `ReleaseIdentity.json` 和内嵌 InstallPayload。路径、owner、resource、Installer strict ad-hoc identity、双 component exact requirement 集合或 payload identity 任一不可得时稳定返回 `blocked + product_identity_unavailable`。

ad-hoc 开发构建不携带 `ReleaseIdentity.json`，也没有 production fallback。身份、payload 和用户域均通过后，bridge 会从 fresh snapshot 解码已知 authorization bits，装配 macOS install adapter、target preflight、receipt store 和系统随机 operation ID。first install、repair、默认程序移除及其 resume 使用现有真实 mutation port；全新首装只在显式 action 后创建固定目录，绝不 chmod 既有对象。保留数据重装须通过[原装配与双备份核验](../../../docs/macos-installation-transaction.md#首装与保留数据重装)。旧普通升级入口按外层回执的[完整产品身份](../../../docs/macos-installation-transaction.md#macos-manifest-bound-adapter)查找历史来源，未命中时返回 `driver_unavailable`。

[新准备与续跑](src/preparation.rs)经动作 11、12 核验来源和目标宿主。宿主核验失败时投影 `product_identity_unavailable`，仅原本符合保存条件的记录仍可单独提供动作 13。该动作仍核对已装来源、目标和数据根，只保存取消请求及材料。

已完成交接的 action `10` 独立重读完整 outer/preparation/data 或 release 关系，核验只读程序材料，按原 source 选择历史 coordinator，再创建当次任务。初始接续保留准入取得的双锁，进展态重新授权并持锁恢复至 marker 释放；普通 upgrade bootstrap 仍不接纳维护前驱。失败保留实际进度并投影 blocked/refresh，不把历史进度当作当前调用成功。

执行失败不能被有效 receipt 或 completed 进度遮蔽：生产 bridge 保留 fresh receipt 的 operation/state/progress，同时返回 `blocked + refresh`；已有稳定错误保留，否则使用 ABI v1 已有的 `unknown_driver_result`，仅记录固定授权/执行错误类别。错误投影不改 receipt，成功 refresh 仍重新读取持久化状态，不代表先前失败已解决。

隔离测试使用合成 `0700` data root，证明 fresh snapshot 重新授权、`prepared` 持久化、重启投影、stale action、active guard 阻断及执行错误呈现；失败分支覆盖非终态、completed 和已有诊断，保留实际持久化阶段。upgrade 的完整执行和 receipt bootstrap 由 `InstallerExecutor` 测试继续覆盖。
