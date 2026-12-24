# RadishLex

RadishLex（萝卜词核）是一款本地优先的源代码可见中文输入系统。Rust 核心负责离线输入和个人化，原生薄壳接入系统输入法，Flutter Manager 管理词库、学习和隐私设置。

Go 后端提供自部署密文同步能力。[同一客户端连接官方或自部署服务](docs/client-server-connection-plan.md)是后续目标。首个正式版本保持真实用户同步关闭，服务离线不影响本地按键和候选。

许可条款以仓库根 [LICENSE](LICENSE) 为准，当前采用 RadishLex Source-Available License。

## 设计原则

- **本地优先**：候选生成、候选重排、学习和常用输入路径必须离线可用。
- **服务端不可信**：后端只保存密文对象和必要 metadata，不进入每次按键热路径。
- **可解释学习**：用户能查看、删除、导出、暂停或限制输入法学到的内容。
- **引擎可替换**：v1 接入成熟底层引擎，Rust core 不依赖其私有实现。
- **平台薄壳**：系统输入法端只处理生命周期、按键、候选展示、文本提交和 FFI。
- **删除优先**：tombstone 防止旧事件、旧设备和旧备份复活用户已删除内容。

## 技术栈

- **Rust**：输入会话、engine adapter、候选重排、用户词库、学习、同步客户端、加密和 FFI。
- **Go**：单用户自部署同步服务、设备、密文对象、版本、备份恢复和审计。
- **Flutter**：本地词库、学习、隐私、同步、设备和诊断管理界面。
- **平台原生薄壳**：macOS InputMethodKit、Linux Fcitx5。Android IME、Windows TSF 与 iOS Keyboard Extension 按路线图串行规划。

当前工程成熟度、停止线和下一步只在 [当前状态](docs/status/current.md) 维护；完整文档导航见 [文档入口](docs/README.md)。参与项目请阅读[贡献指南](CONTRIBUTING.md)与[社区行为准则](CODE_OF_CONDUCT.md)，安全问题按[安全策略](SECURITY.md)私下报告。

## 稳定入口

| 想了解什么 | 阅读入口 |
| --- | --- |
| 先做什么、怎样算完成 | [当前状态](docs/status/current.md) · [交付路线图](docs/roadmap.md) · [能力与子专题](docs/topics.md) |
| 模块如何协作 | [离线架构与进度图](docs/architecture/architecture-map.html) · [技术方案](docs/technical-plan.md) · [仓库结构](docs/repository-layout.md) |
| 用户数据如何处理 | [隐私与同步](docs/privacy-sync.md) · [个人化学习](docs/personalization-learning.md) · [RimeData 来源](packaging/rime/README.md) |
| 平台与管理工具 | [macOS 输入](platforms/macos-imk/README.md) · [安装升级](platforms/macos-product/README.md) · [Linux Fcitx5](platforms/linux-fcitx5/README.md) · [Manager](apps/radishlex-manager/README.md) |
| 如何开发同步能力 | [Rust 客户端](crates/ime-sync/README.md) · [Manager 组合层](crates/ime-sync-runtime/README.md) · [服务端](server/sync-server/README.md) · [部署](deploy/sync-server/README.md) |

## macOS 社区包说明

以下说明适用于未来正式分发的社区包。实际可用范围与停止条件见[当前状态](docs/status/current.md)。

macOS 首发采用 `community-adhoc-v1`：Installer、Manager 与 InputMethod 使用 strict ad-hoc code identity，DMG 不使用 Apple Developer ID、不公证，也不会自动通过 Gatekeeper。ad-hoc identity 用于约束发布包内部一致性和安装事务，不能证明 Apple 已验证发布者或软件内容。

发布页提供 DMG 后，用户必须先核对同时公布的 SHA-256，再通过“系统设置 → 隐私与安全性 → 仍要打开”明确放行 `RadishLex Installer.app`。终端 fallback 只允许对复制到 `$HOME/Applications` 的精确 Installer bundle 移除 quarantine，不使用 `sudo`，也不能对 `/Applications`、下载目录或整个用户 Applications 目录递归执行 `xattr`。

用户不应再逐个放行已安装的 Manager 或 InputMethod。Installer 使用 `ditto --noqtn` 阻止下载 quarantine 传播到固定 staging，并在 payload manifest、完整 tree 和 strict ad-hoc identity 复验后逐节点审计无 quarantine，才允许提交；若最终程序仍被隔离或从 App Translocation 启动，应停止使用该候选并报告发布缺陷。

Installer 只写当前用户域：

```text
~/Applications/RadishLex Manager.app
~/Library/Input Methods/RadishLexInputMethod.app
~/Library/Application Support/RadishLex
```

首次安装、修复、升级和“只移除程序并保留数据”均由独立 Installer 驱动；系统输入源的添加、切换与移除仍由用户在系统设置中手动完成。完整安装步骤、操作含义和失败处理见 [macOS 社区包安装与发布](docs/runbooks/macos-release-carrier.md)。

## 开发验证入口

从一个离线示例开始。

```bash
cargo run -p radishlex-ime-cli -- demo luobo
```

- [CLI](docs/cli.md)和[学习取证](docs/cli-learning-evidence.md)说明如何用隔离库检查词库、学习与排序。
- [Rime Native Smoke](docs/runbooks/rime-native-smoke.md)需要本机 `librime`、按来源锁装配的 RimeData 与独立用户目录。产品 schema 关闭 Rime 自有学习，学习由 RadishLex userdb 管理。
- [仓库门禁手册](docs/runbooks/repository-validation.md)说明定向测试、常规质量与恢复专项。完整验证按[授权范围](docs/agent-collaboration.md#授权范围)确认，经 `./scripts/run-low-impact.sh` 启动。
- [macOS 输入验证](docs/runbooks/macos-inputmethodkit-development.md)区分开发签名测试与受管安装。[本地 HTTPS](docs/runbooks/sync-server-local-smoke.md)只用于受控验证。真实密钥、系统输入法、完整专项、容器长流程与部署按对应手册另行授权。

## 交付梯度

[路线图](docs/roadmap.md)从 macOS 离线输入和本地个人化（M1/M2）起步，分别验收加密同步（M3）、产品安装与升级（M4）及 Linux Fcitx5（M5）。M3 历史记录限受控客户端、本地 HTTPS 与合成数据。M4 的单版本安装和跨版本连续升级分别取证。

v1 不重写完整中文输入引擎。拼音切分、基础候选和长句转换可由成熟底层引擎提供，RadishLex 聚焦稳定 Rust 输入核心与 engine adapter、用户词库、候选重排、个人化学习、端到端加密同步和可日常使用的真实平台输入法。

第一真实平台是 macOS InputMethodKit，第二平台已固定为 Linux Fcitx5；其后按 Android、Windows、iOS 串行推进。各平台分别验收，当前对外正式发布延期到计划内平台均达到各自退出标准之后再统一评审。

## 非目标

- 不做云端实时输入法 API。
- 不默认上传原始输入流、P1 原始事件或明文用户词库。
- 不用 Flutter 或 egui 强行统一系统候选窗。
- 不在 v1 阶段重写完整拼音引擎。
- 不复制外部项目源码结构、实现细节或受限词库。
- 不同时展开全部桌面和移动平台。

## 一句话

RadishLex 是一个把个人输入习惯留在自己手里的源代码可见中文输入系统。
