# RadishLex Installer App

本文说明 M4-P03 独立原生 Installer App 的展示壳、原生 bridge 和构建门禁，面向 Installer、产品装配与发布维护者。本文不包含进程停止、系统输入源修改、公证、DMG 或凭据管理。

当前 AppKit 壳通过静态链接的 `InstallerBridge` ABI v1 消费 `InstallerDriver` snapshot，展示：

- 标准 Application 菜单、`⌘Q` 退出和关闭最后窗口后退出；
- 固定 Manager/InputMethod 目标和默认保留的 Application Support；
- receipt 派生的 operation phase、0–10 进度与重启继续动作；
- 手动切换到中立输入源、关闭 Manager 的提示；
- 只含 `phase/action/error/state` 的稳定诊断摘要；
- 首次安装、升级、修复、继续、重试和程序移除的显式确认文案。

[普通修复和移除](../../../docs/runbooks/macos-release-carrier.md#普通修复与移除的原安装器)须以独立留存的原安装器文件树摘要启动。缺少原件依据不得执行维护，首装、升级仍使用原入口。

未知字段、未知 contract 版本和未知 action 失败关闭，只允许刷新。UI 不读取 receipt、不解析 `HOME`、不接受路径参数、不调用 TIS 修改 API，也不把用户勾选当作平台静止证明。

完整 handoff 或终态封存关系可显示“继续升级或恢复”（动作 `10`）和实际 outer 进度。新准备、准备续跑和保存取消请求与材料（动作 `11–13`）经专用准入后显示，隐藏旧回执进度。每次执行都要重新确认保留数据、切换其他输入源及关闭 Manager，Rust 再读取并授权同一事务。原生 reader 拒绝矛盾的 phase/action/state/prompt 组合。

第一次保存和继续保存前都提示，记录取消请求后无法继续本次升级，本版安装器也无法完成取消。确认框提供“确认保存”和“返回”。等待资格与请求已归档时只可刷新。历史阶段 `12` 显示“取消请求已归档，结果待核实”，提醒暂勿启动旧版本。见[安装器边界](../../../docs/macos-installer-app-boundary.md#准备与取消的只读维护投影)。

正常退出只终止 Installer UI 进程，不代表取消或完成事务，也不清理 receipt、guard、staging、backup 或历史 operation。重新打开后由 Rust bridge 重新读取持久化状态并形成 fresh snapshot。

ABI 使用固定整数 enum、POD snapshot 与三个已绑定 symbol。Objective-C 只做已知值映射；未知版本、action、error、state、prompt 或进度失败关闭。Rust 隔离 dispatch 已把 fresh snapshot 授权接入 restartable executor，UI controller 不含文件操作。

App 嵌入完整 `InstallPayload` format v2。Rust bridge 从当前 executable 和系统用户数据库固定形成 current-user bootstrap，不读取 `HOME`；普通开发构建不含 `ReleaseIdentity.json`，因此稳定返回 `product_identity_unavailable`。社区构建先核验 Installer 的 ad-hoc 签名、密封资源和 payload。升级从内嵌 `UpgradeSources` 中查找与外层回执[完整产品身份](../../../docs/macos-installation-transaction.md#macos-manifest-bound-adapter)相符的前驱。普通旧入口和[新准备任务](../../../docs/macos-installer-app-boundary.md#新准备-executor-任务入口)各有准入与错误投影。来源缺失或身份漂移时不能继续升级。

社区发布候选构建入口为 `./scripts/build-macos-release-installer.sh`。它负责嵌套 strict ad-hoc 签名、manifest 重冻结、release identity 生成与最终封存；不读取 Developer ID、Keychain、timestamp 或 notary 凭据。

真实用户域负向验收、人工输入源步骤和回退边界见 [Installer 真实用户域验收 Runbook](../../../docs/runbooks/macos-installer-user-domain-acceptance.md)。

```bash
./scripts/check-macos-installer.sh
```
