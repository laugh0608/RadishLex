---
maintenance: living
---

# RadishLex 仓库结构

本文档说明 RadishLex 当前已提交的目录、模块职责和规划但尚未落地的边界，读者是维护者和实现者。本文不记录逐文件实现进度、测试流水、未来审批过程或平台安装步骤；当前批次见 `docs/status/current.md`，实现事实见源码和 devlog，平台操作见 runbook。

## 当前结构

```text
RadishLex/
  README.md
  LICENSE
  AGENTS.md
  CLAUDE.md
  Cargo.toml
  Cargo.lock
  .cargo/
    config.toml
  .githooks/
  .radish-assets/
  .radish-layout/
  .radish-size/
  .github/
    workflows/
  crates/
    ime-core/
    ime-engine-rime/
    ime-runtime/
    ime-ranker/
    ime-userdb/
    ime-exclusive-rename/
      README.md
    ime-product-upgrade/
      README.md
    ime-product-install/
      README.md
    ime-sync/
      README.md
    ime-sync-runtime/
      README.md
    ime-crypto/
    ime-ffi/
    ime-cli/
  server/
    sync-server/
      README.md
      cmd/
      internal/
      migrations/
      Dockerfile
  deploy/
    sync-server/
      README.md
      docker-compose.local.yaml
      docker-compose.yaml
      nginx.prod.conf
  apps/
    radishlex-manager/
      linux/
  platforms/
    linux-fcitx5/
      CMakeLists.txt
      include/
      src/
      config/
      tests/
      README.md
    linux-product/
      Cargo.toml
      README.md
      src/
    macos-imk/
      Sources/
      Resources/
      Tests/
      Tools/
        ReferenceProbe/
        ValidationHost/
        cleanup-test-userdb.sh
        cleanup-manager-test-data.sh
      build-bundle.sh
      cleanup-user-install.sh
      privacy-mode.sh
    macos-product/
      README.md
      InstallerApp/
      installer-driver/
      installer-bridge/
      installer-executor/
      install-adapter/
      install-coordinator-adapter/
      UpgradePreflightHost/
      UpgradeValidationHosts/
        Sources/
      upgrade-coordinator-adapter/
    android-ime/
      keystore-bridge/
  packaging/
    linux/
      assets/
      debian/
      product.json
      install-layout.json
    macos/
      product.json
      install-layout.json
    rime/
      data/
      licenses/
      product-rime-data.json
  docs/
    README.md
    topics.md
    roadmap.md
    architecture/
    archive/
    reference/
    status/
    remediation/
    adr/
    runbooks/
    devlogs/
  scripts/
    macos-imk/
    linux-product/
    macos-product/
    rime-product/
  tools/
    linux-acceptance/
      Cargo.toml
      README.md
      src/
  tests/
    fixtures/
```

这个树只列出已提交的主要入口。构建产物、IDE 配置、本地日志、临时目录、真实密钥和部署数据不属于仓库结构。

## 顶层职责

| 路径 | 职责 | 边界 |
| --- | --- | --- |
| `crates/` | Rust 输入核心、学习、加密、同步和 FFI | 跨平台业务真相源 |
| `server/` | Go 自部署同步服务 | 只处理密文对象和必要 metadata |
| `deploy/` | Compose、反向代理和部署示例 | 不保存真实 secret 或运行数据 |
| `apps/` | Flutter manager | 不进入输入热路径 |
| `platforms/` | 系统输入法与平台能力薄壳 | 不承载排序、同步或隐私真相源 |
| `packaging/` | 产品版本、兼容性和装配元数据 | 不保存签名凭据或构建产物 |
| `docs/` | 正式文档、临时整改、ADR、runbook 和周志 | 按文档职责分离当前状态与稳定边界 |
| `scripts/` | 仓库检查、构建和 smoke 入口 | 根目录只保留稳定高频入口 |
| `tools/` | 独立编译的验收与诊断工具 crate | 不进入产品运行热路径或平台输入壳 |
| `tests/` | 跨模块共享 fixture | 不存真实用户或敏感数据 |
| `.githooks/`、`.radish-assets/`、`.radish-layout/`、`.radish-size/` | 提交与推送钩子、资产、目录结构及单文件体量策略 | 本地与 PR 复用[检查脚本](runbooks/repository-validation.md#文件体量与资产检查) |
| `.github/` | PR、Release 和仓库治理 workflow | 门禁应覆盖真实交付链 |

## 能力状态路由

目录存在仅说明实现归属。各平台能力、自动/实机证据、用户开放、公开发布和当前缺口统一查阅 [current](status/current.md)；本页不复制批次、构建号、现场流水或整改状态。以下模块说明解释职责，不能单独作为产品退出证据。

## Rust crates

### ime-core

平台无关输入领域模型：

- input session
- key event 与 KeyOutcome
- composition、candidate、commit
- engine trait 与 schema/status
- 核心错误类型

不得依赖 SQLite、Rime 私有类型、网络或平台框架。

### ime-engine-rime

`librime` adapter：

- native binding 与构建探测
- 进程级 Rime runtime
- Rime session 生命周期
- key/composition/candidate/commit/status 转换
- adapter 错误和 native smoke

Rime 私有概念不得越过该 crate。

### ime-runtime

产品输入 session 的本地组合层：

- 组合 `ime-core` engine session、`ime-ranker`、`ime-userdb` 与隐私策略
- 取得稳定 input code，并批量读取当前候选的个人化信号
- 保存 display index 到引擎页内索引或本地召回词条的映射，使用快照代号复核召回会话的选择
- 决定 selection 的即时或分段学习时机，并返回显式学习结果
- 在 userdb/ranker 故障时保留 engine 输入与 commit，同时暴露退化状态

每个 runtime session 持有独立 SQLite connection；平台壳、manager 和 engine adapter 不复制学习、删除或排序语义。该 crate 不依赖具体平台框架、远端同步或具体 engine 实现。

### ime-ranker

纯候选重排与 explain：

- engine 顺序因子
- user term、frequency、recency、context
- negative、suppressed、deleted
- deterministic ordering 与评测 helper

不得直接访问 SQLite、网络或平台 API。

### ime-userdb

SQLite 用户数据层：

- user terms 与 tombstone
- selection 和 negative feedback
- ranker summary
- import/export 与 batches
- schema migration、事务和同步 payload adapter

本地原始事件和 P2 同步摘要必须有明确转换边界。若 `ime-userdb` 依赖同步协议类型，应通过窄 adapter 或中立领域模型控制依赖方向。

产品升级使用独立的只读 inspection、SQLite backup snapshot 和候选 migration/validation 接口。snapshot 在一个只读事务中纳入 WAL 可见内容，输出 standalone `DELETE` journal 文件，成功返回前显式检查连接关闭；migration/validation 的修改型入口只接受隔离候选，不能用运行时打开原地升级真实 Application Support 数据。

`store/maintenance.rs` 承担独立的受控源库维护：调用方先持久化准备意图、证明静止并绑定保护快照，随后由 SQLite checkpoint/转换日志模式；`maintenance_compare.rs` 逐表校验 schema、rowid、storage class 与内容等价，`maintenance_recovery.rs` 只处理取得持久恢复身份的受限单库 journal。维护不执行 migration、不替代协调授权，失败可能已经改变物理文件。具体成功条件与恢复限制见[数据升级边界](macos-data-upgrade-coordinator.md#新升级的源库维护原语)。

### ime-exclusive-rename

[本地文件操作](../crates/ime-exclusive-rename/README.md)封装状态目录锁、旧版 socket 身份检查及基于父目录描述符的独占改名。程序切换、准备记录和前驱目录发布共用这一能力，调用方负责检查身份、同步目录及推进事务。

### ime-product-upgrade

[ime-product-upgrade](../crates/ime-product-upgrade/README.md) 在固定布局内协调数据升级。它持久化版本化回执和阶段证据，用 guard 与目录锁串行处理 SQLite 快照、隔离迁移、双端验证、切换和失败回滚。只读 startup gate 按终态与恢复状态决定是否允许启动。完整状态机见[数据升级协调器边界](macos-data-upgrade-coordinator.md)。

进程停用、产品 host 定位与启动、安装载体及程序事务由外层负责。以下按职责列出准备、接续和取消的源码入口。

`preparation_inventory.rs` 与 `preparation_history.rs` 管理旧终态清单与私有槽位置，[preparation_publication.rs](../crates/ime-product-upgrade/src/preparation_publication.rs) 核对已预留的清单并独占发布。`preparation_handoff*` 负责新 v1 回执交接和准备证明封存；`terminal_release*` 负责真实数据终态保留、外层结果确认及绑定祖先核验，`lifecycle_index.rs` 负责唯一释放索引的严格 v1/v2 编码，`lifecycle_release.rs` 区分真实终态与准备取消的生命周期结果，`preparation_released_predecessor.rs` 只读消费已释放前驱。业务 DB/settings/Rime 不移入历史槽，真实 outer/程序授权仍由产品组合层提供。

`maintenance_inspection.rs` 提供准备与取消的只读状态。在 macOS 上持有状态目录共享锁，前后复核 socket 与材料身份，不取得写锁、不创建文件、不打开 SQLite。Executor 交叉核验实际外层回执后投影到 Driver、Bridge 和 AppKit。普通 v1 写入口拒绝维护状态。

`preparation_cancellation*` 保存独立不可撤回请求，`cancellation_source*` 分担源库收尾、严格记录、持久化与受限 journal 恢复，`cancellation_archive*` 保留取消材料并受控恢复 outer 兼容投影，`cancellation_release*` 负责完整不可变证明、实物解析、索引发布与受资格约束的最后 marker 协调；不回用普通准备入口，不修改双层 v1 失败码，也不以 `source_ready` 或 `preserved` 解除启动门禁。完整合同见组件说明和当前激活设计。

### ime-product-install

产品程序安装事务 contract：

- `first_install`、`upgrade`、`repair`、`remove_programs` 的显式 source/target 关系；
- ProductManifest、bundle tree 与 canonical code identity evidence 组成的无路径产品身份；
- staged/backup/installed evidence 只追加状态机，以及程序提交后的显式 rollback；
- `.radishlex-install-v1` 私有回执、根身份、Unix socket 与 macOS 状态目录锁。
- 全新首装只允许本次独占创建空根的调用方发布[首份回执](../crates/ime-product-install/src/filesystem/first_install.rs)。重装与首装重试须绑定原装配。
- 终态 operation chain 与当前运行 Manager/InputMethod 身份 startup decision。

该 crate 不依赖 `ime-product-upgrade`，不读取 bundle、验证签名、停止进程、复制/删除程序或接受安装路径。当前已形成外层事务状态、双目标 staging/rename/fsync、精确恢复、只读 current/binding 校验和 startup decision；M4-P02 结果映射由平台组合 crate 承担。API 与验证入口见 [ime-product-install 组件说明](../crates/ime-product-install/README.md)，完整边界见 [macOS 程序安装事务](macos-installation-transaction.md)。

### ime-crypto

客户端密码边界：

- key material 与 role
- AEAD envelope、AAD、nonce、hash
- device wrapping 与 recovery KDF
- signing、verification 和 platform key backend
- secret redaction/zeroization

不得包含 HTTP、Go server DTO 或 Flutter 状态。

### ime-sync

客户端同步协议和 orchestration：

- P2 object 与版本
- device/recovery/revocation lifecycle
- deterministic merge
- signed/encrypted remote DTO
- discovery、download、upload、retry 和 transport

不得提供 plaintext 远端上传入口。

模块、产品密码端口、cycle 数据流和开发验证入口见 [ime-sync 组件说明](../crates/ime-sync/README.md)。

### ime-sync-runtime

Manager 同步产品组合层：

- 组合 `ime-sync` orchestration/HTTPS、`ime-userdb` repository 与 `ime-crypto` provider
- 管理 Rust-owned qualification run、worker、取消、超时与临时目录
- 生成隔离合成双客户端身份和固定 P2 数据
- 输出固定脱敏 phase/result/error/count/cleanup 摘要

不得承载 C ABI、Flutter 状态、真实用户入口 gate 或输入热路径。资格运行不得触碰真实 userdb、Keychain/Secure Enclave，也不得把 test backend 冒充生产 backend。

请求约束、状态机、错误、取消和清理契约见 [ime-sync-runtime 组件说明](../crates/ime-sync-runtime/README.md)。

### ime-ffi

C ABI 与 host contract：

- version/capability
- session、runtime 和 manager handles
- Rust-owned key result、同事件 snapshot 与受编译测试约束的输入 header
- string/buffer/view ownership
- structured errors 与 panic boundary
- thread policy 与 release functions
- additive request/result v1 Linux product startup ABI；输入 session/key ABI contract 仍为 v9
- Apple 普通 DPK / Secure Enclave 独立产品 validation status/smoke（仅原生 gated host，不进入 Dart）

生产源码只保存真实 ABI 和必要兼容层。审批流程、未来 symbol 列表和“尚未导出”证明应放文档或历史材料，不应长期存在于 `src/`。

### ime-cli

开发和领域验证入口：

- real/demo engine 输入
- dictionary 与 learning
- R01B `case-status` 精确状态检查与 fresh isolated Rime user-data 非选择 snapshot
- rank explain
- sync preflight 和受控 smoke

CLI 不作为平台壳或 manager 的运行时依赖。

## Go sync server

```text
server/sync-server/
  README.md                     component boundary and development entry
  cmd/radishlex-sync-server/   executable assembly
  internal/api/                HTTP routing and DTO mapping
  internal/config/             environment configuration
  internal/runtime/            server lifecycle and wiring
  internal/storage/            metadata and blob repositories
  migrations/                  embedded SQLite migrations
```

边界要求：

- `api` 不绕过 storage interface 直接访问 SQLite 或 blob path。
- `storage` 负责 metadata/blob 一致性、签名验证前置和持久化错误语义。
- `runtime` 负责 timeout、shutdown、audit 和依赖装配。
- `cmd` 保持薄，只处理启动、配置和退出码。
- 默认单用户 SQLite，自部署优先，不提前拆微服务或多租户。

服务配置、schema、日志脱敏和测试入口见 [Go 同步服务说明](../server/sync-server/README.md)；API 与 storage 的规范性字段参考仍以 [Sync Server API/Storage](sync-server-api-storage.md) 为准。部署目录的两种拓扑和 secret 边界见 [同步服务部署说明](../deploy/sync-server/README.md)。

## Flutter manager

```text
apps/radishlex-manager/
  lib/src/bridge/       Dart FFI and ManagerBridge
  lib/src/models/       UI-facing immutable models
  lib/src/screens/      manager, dictionary, learning, sync, settings
  lib/src/data/         explicit fixture/demo data
  test/                 unit, mapper and widget tests
  macos/                Flutter macOS host
```

边界要求：

- `bridge` 复制 native borrowed data 后再释放 handle。
- macOS 的 `MainFlutterWindow` 在界面加载时设置权限掩码。[AppDelegate](../apps/radishlex-manager/macos/Runner/AppDelegate.swift) 在安装和数据门禁通过后才创建 Flutter 并注册插件与运行通道。
- macOS method channel 只解析固定产品路径、收紧本地文件权限和读写 InputMethodKit 隐私偏好；不承载 userdb、排序、同步或密钥真相源。
- `models` 不重新实现 Rust 排序、合并或隐私规则。
- `screens` 只编排用户交互和展示结构化状态。
- fixture 必须通过显式开发模式启用，不可成为产品默认成功路径。
- 产品构建需要打包匹配版本的 Rust native library。
- macOS 产品 host 使用非 App Sandbox profile 与 InputMethodKit 共享用户 Application Support userdb；M4 首个候选继续使用 `application-support-v1`，未来 App Group 变化必须由独立 ADR 与迁移复验驱动。

后续若支持更多 Flutter host，应复用 manager bridge 和模型，但不把 Flutter 引入系统输入候选窗。

## 产品打包目录

仓库根 `version.json` 是产品版本与 Flutter build number 的唯一人工真相源。`packaging/macos/product.json` format v3 是其 macOS 镜像，并固定最低系统、bundle ID、FFI ABI、userdb schema、manifest 版本、数据布局与 `community-adhoc-v1`；`packaging/macos/install-layout.json` 固定 DMG + 独立用户域 Installer、两个 component-to-target 映射、Application Support、安装事务状态和移除语义。`packaging/rime/product-rime-data.json` 绑定产品 schema、Apache 词典来源 commit/hash、运行时路径和逐资产许可证；`scripts/rime-product/product_data.py` 负责离线校验与装配。

`scripts/macos-product/product_manifest.py` 校验版本镜像与源码声明，生成/复验无绝对路径的 ProductManifest v3；`install_layout.py` 以 committed layout、target 与显式历史 source assembly 生成 InstallPayloadManifest v2；`release_identity.py` 固定双 component strict ad-hoc requirement 集合；`community_release.py` 依赖当前版本元数据生成和复验 DMG 摘要。四层证据都不保存签名凭据、公证上传或用户数据。

`historical_community_release.py` 依据独立留存记录[离线复验历史载体的外部文件](runbooks/macos-release-carrier.md#历史载体离线复验)，不挂载镜像。`historical_installer.py` 在独立授权下[挂载并核对内部装配](runbooks/macos-release-carrier.md#历史载体内部复验)。[release_image.py](../scripts/macos-product/release_image.py)在新 DMG 构建时复用只读挂载核对，卸载未确认就保留暂存。上述步骤都不替代[当前版本发布检查](runbooks/macos-release-carrier.md#发布前复验)。具体产品构建见 [macOS 产品装配 Runbook](runbooks/macos-product-assembly.md)，用户安装与发布载体见 [macOS 社区 ad-hoc DMG Runbook](runbooks/macos-release-carrier.md)。

`packaging/linux/` 保存 format v1 Linux product mirror、`debian-system-v1` component layout、Debian control/artifact contract、desktop/icon source 和 `debian-local-deb-v1` identity；不保存生成的 `.deb`、rootfs 构建物、apt repository metadata、签名凭据或用户数据。`scripts/linux-product/product_metadata.py` 负责格式与派生值，`source_contract.py` 交叉验证 version/build、ABI/schema、RimeData lock、dependency/font profile 与源码身份，`rootfs.py` 从显式 Manager/addon 输入离线装配临时 `DESTDIR` 并生成 canonical product manifest；`deb_artifact.py` 生成和重验 canonical ar/USTAR、control、md5sums 与 SHA-256 evidence，`shlibdeps_diagnostics.py` 精确核验私有未版本库和 Debian 13 ARM64 libc6 usrmerge 诊断。Rust/Cargo 与 C++ 产品构建路径映射为稳定 identity，强门禁扫描全部 ELF 的 repo/home/staging 泄漏；真实 Debian 13.6 ARM64 载荷与重复 `.deb` 构建已通过。以上入口不写真实 `/usr`、`/var`、dpkg database 或 XDG，也不把载体生成称为安装完成。完整边界见 [Linux 安装维护边界](linux-installation-maintenance-boundary.md)。

Linux source-first入口独立于旧pair/refresh：`source_first_contract.py`定义candidate/seed/baseline/pair严格格式，`source_first.py`只做准入；`source_first_build.py`组合既有离线source/target构建，`source_first_capture.py`归集已授权的私有seed材料，`source_first_process.py`管理有界构建子进程，I/O与stage模块负责身份核验、精确拷贝和持久发布。candidate保存在`packaging/linux/source-first-candidate.json`；真实材料审阅后才提交baseline，不将raw receipt、私有现场或生成artifact入库。Rust seed投影归属`platforms/linux-product/src/model/source_seed.rs`并由只读artifact verifier调用，不属于系统observer。入口及失败保留见[装配runbook](runbooks/linux-source-first-assembly.md)。

## 平台目录

- [macOS 包布局](../packaging/macos/README.md) · [输入法对照工具](../platforms/macos-imk/Tools/ReferenceProbe/README.md)
- [Installer App](../platforms/macos-product/InstallerApp/README.md) → [Bridge](../platforms/macos-product/installer-bridge/README.md) → [Driver](../platforms/macos-product/installer-driver/README.md) · [程序适配](../platforms/macos-product/install-adapter/README.md) · [升级适配](../platforms/macos-product/upgrade-coordinator-adapter/README.md)

`platforms/macos-product/` 下的 6 个 Rust crate 目录统一使用 kebab-case；3 个 Objective-C / AppKit 原生宿主目录（`InstallerApp/`、`UpgradePreflightHost/`、`UpgradeValidationHosts/`）保留 Apple PascalCase 命名约定。

M5-P02 已以真实实现和 contract 建立 `platforms/linux-fcitx5/`：

```text
platforms/linux-fcitx5/
  CMakeLists.txt
  src/                 Fcitx5 addon、input context/session、FFI、privacy 与 XDG 实现
  include/             Linux addon/Manager 共用 XDG 与投影 header；公共 ABI 仍来自 ime-ffi
  config/              addon/inputmethod metadata 的 committed source
  dev/                 固定 digest 的 Debian 13 ARM64 开发镜像
  tests/               key、candidate、lifecycle、privacy、classifier、XDG contract 与离线夹具 `fixtures/`
  tools/               staged addon runtime layout 与 native loader 诊断
  README.md            开发构建、非安装 smoke 和边界索引
```

该目录不包含 userdb schema、ranker、Rime 私有候选逻辑、同步状态机或自绘候选 UI。`include/radishlex/linux/xdg_paths.h` 与 `src/xdg_paths.cpp` 是 addon、Flutter Linux host 和诊断的单一 XDG resolver；test injection 只在测试编译态可见。`ffi_projection` 复制 ABI v9 owned result 并守住 owner thread，`fcitx_addon` 只使用 framework input panel、commit 和 lifecycle。应用身份 evidence 仅用于默认关闭的固定候选桌面评审，不能进入默认产品日志或替代生产 allowlist 复核。CMake 默认 `staged` profile 继续服务 P02/P04，`system` profile 则把 Rime shared data 固定到 `/usr/share/radishlex/rime` 并使用产品版本渲染 metadata；两类 profile 均不构成安装成功。

`platforms/linux-product/` 是 M5-P05B 的 Debian package 事务、关系校验与只读 startup decision 层。Rust crate 固定 canonical receipt、operation chain、source/target 私有 staging、root/state identity、regular-file advisory guard、五类 operation 与恢复状态机；每次 mutation/retry 重验 staged relationship，并以 move-only permit 绑定静止证明。state store 处理 receipt/stage 临时文件崩溃窗口、current required-slot 精确集合、原子 mode 与直接父目录 `fsync`；v1 历史 operation 只验证 structure/pair metadata，不作为当前恢复材料。新 operation 只有在 source artifact 精确等于 current terminal receipt 的 installed artifact 时才能追加；相同 package version/data contract 的重建字节不能替代该 chain anchor。

production-only `VerifiedArtifactRelationship::verify_package` 从 actual `.deb` 同一有界流计算 size/SHA-256，严格解析三成员 ar、canonical uncompressed USTAR、仅 `control`/`md5sums` 的 control 和 actual payload inventory，并把唯一 product manifest 与 evidence、control、canonical md5 inventory 和 actual `Installed-Size` 逐项交叉；同域 relationship 另行校验依赖、Debian version 与 dpkg status。`src/bin/radishlex-linux-artifact-verifier.rs` 让 release-pair builder 用 target production parser 只读验证 source/target 两侧，`src/bin/radishlex-linux-maintenance.rs` 只消费 opaque authorized command；`src/system/` 固定 `/usr/bin/dpkg`、私有 staging、清空环境、超时、root identity、`/proc/*/maps` 与产品结果。v1 package 无 RadishLex maintainer scripts。

startup observer 只读 `/var/lib/dpkg/status`、guard/tmp/receipt、terminal actual package/dependency relationship 与 component identity；Manager/Fcitx 在业务初始化前通过 additive request/result v1 取得 decision，C++ binding 以 `dladdr`/canonical path 拒绝错误 sibling symbol。production system 已在彼此隔离的 L6 guest 形成source/target terminal、自动source restore、repair/rollback/remove/reinstall、`/proc`静止、startup与XDG零漂移证据；这些分散证据不冒充同一连续session。fake command/crash matrix仍只使用actual合成artifact、fake executor/observer与临时目录，不写`/usr`、`/var`、XDG或既有guest。

`tools/linux-acceptance/` 是独立 workspace crate 和二进制 compile identity。它只通过 production crate 默认关闭的 `l6-acceptance-checkpoints` feature 取得八个 hook；production maintenance main 不链接调用入口、不识别参数，也没有环境/路径开关。worker 通过继承 pipe 在确定位置暂停，controller 杀独立完整 process group、等待 `SIGKILL` 并复验 `/proc/*/stat` 中 group member 为零且无 `dpkg` child，之后才形成 canonical `radishlex-linux-l6-checkpoint-evidence-v1`。envelope 只保存 operation ID hash 与稳定分类，不保存 PID、原始路径、proc/dpkg 原文或用户数据。

`packaging/linux/l6-matrix.json` 与 `scripts/linux-product/l6_contract.py` 固定独立 Debian 13 ARM64 guest、相邻 revision、六步主序列和八个 crash checkpoint；`l6_guest_case_contract.py`固定guest input/readback与状态预期，`l6_utm_start_once.py`把host start限制为绑定clean head/失败manifest/全停VM的单次调用，逐次持久化有界诊断、status和terminal list。对称的`l6_utm_clone_once.py`绑定clean head/前序manifest/canonical全停清单/registered source与目标package absent，只调用一次clone并联合命令、terminal注册清单和精确package判定结果；两者都不自动补救或进入guest。第三个`upgrade_quiesced` case先由`l6_upgrade_quiesced_registration_shell.py`及bindings/committed AppleScript绑定clean HEAD、不可变S2、UTM create API、`Network=[]`与单成员壳体证据，再由`l6_upgrade_quiesced_clone_front_door.py`及bindings递归绑定第五批delete manifest、5台managed inventory、零clone前驱与全停foreign overlay；clone后只允许新增唯一target并要求overlay不变，再以EFI/qcow2的APFS clonefile物化，任何部分结果均不自动删除、重试、回滚或启动。若UTM把partial clone放入默认Documents，`l6_upgrade_quiesced_clone_partial_recovery.py`及bindings只允许固定的只读move-prepare、外部原生UI Move、只读move-adopt和独立授权的双文件物化，逐阶段递归绑定且不继承授权。`l6_utm_launch_diagnostics.py`只允许list/status、紧凑host process和有界UTM/utmctl/QEMU unified log读取，`l6_utm_launch_transport_v2.py`及bindings把新transport限定为committed AppleScript的单次`activate`+UUID start，并绑定前序manifest、authoritative package路径、两次descriptor磁盘身份与进程零门。canonical input由`l6_v4_canonical_input_bundle.py`从冻结证据确定性生成host USTAR，`l6_utm_canonical_input_transfer.py`与guest installer负责精确source三元组、双重回读、私有staging和no-replace switch；`l6_utm_canonical_input_resolution.py`在未知态下只读消歧，`l6_utm_canonical_input_preflight.py`固定不生成operation ID的负向现场，`l6_utm_install_artifacts_staged_checkpoint.py`与guest driver才允许一次checkpoint并只向host导出operation ID hash。所有host控制均以独立bindings/evidence模块固定identity、create-new输出和失败关闭，repository-only builder/测试不调用真实UTM或进入guest。当前实机进度、manifest与停止线只读`docs/status/current.md`和L6 runbook。

当前 macOS 机器不直接安装 Linux 工具链；`./scripts/build-linux-fcitx5-container.sh` 在 Docker Desktop 的 Linux VM 中以 Debian 13 ARM64、Fcitx5 Core 5.1.12 和 librime 1.13.1 编译 native-rime FFI 与 `radishlex.so`，仓库只读挂载，Cargo cache/target 使用独立 named volume。该入口还执行 staged addon-relative 装配、ELF `$ORIGIN`/依赖/构建路径门禁和 headless native loader probe；这些结果不是 Wayland/X11、Fcitx daemon 或真实应用输入证据。开发入口与停止线见 [Fcitx5 addon README](../platforms/linux-fcitx5/README.md)。

当前 `platforms/macos-imk/` 已包含 Objective-C InputMethodKit 薄壳、bundle build、不安装系统输入法的 wrapper contract、公开 TIS 只读状态/监视工具、生产 `LearningContext`、privacy CFPreferences receipt、精确进程 stop、R01B userdb 与 M2 manager 固定测试数据 receipt 清理入口，以及合成 reference probe 和 unknown/P0 `ValidationHost`。两个数据 profile 复用同一 hardened helper：R01B 只允许四个 SQLite 名称，M2 另允许 manager settings 与原子写临时文件；二者都不接受调用方路径。分类 contract 直接编译 controller 使用的生产源码，并以两个 host 的固定 Bundle ID 覆盖 unknown/P0；host 本体只构建不启动，也不读取或保存输入框内容。正式薄壳已在 Apple Development build 32 完成 R01A；R01B 以同一 Apple Development build 34 完成真实重排、重启、删除/恢复、隐私/unknown/P0/secure 系统路由与零残留退出。曾冻结的 build 33 只保留历史意义。

IMK 构建与验收工具按职责分开，均在产品按键路径之外。

| 入口 | 职责与边界 |
| --- | --- |
| [合同包元数据](../scripts/macos-imk/contract_metadata.py) · [合同入口](../platforms/macos-imk/Tests/contract_entry.c) | 仅供 `build-bundle.sh contract` 构建独立身份的 ad-hoc 包。主程序与助手保留产品入口的链接检查，实际入口直接退出。 |
| [来源核验](../scripts/verify-macos-imk-origin.sh) | [verify_origin.py](../scripts/macos-imk/verify_origin.py) 核对冻结清单与文件身份，调用 `Tools/imk_origin.m` 和 `imk_origin_main.m` 核验签名。[实机模式](runbooks/macos-inputmethodkit-development.md#核对实际启动的输入法)另查运行进程、输入源和前台客户端。 |
| [登记隔离回放](../scripts/macos-imk/registration_isolation.py) | 仅在内存中比较给定清单、登记顺序和恢复样本，不查询系统或打开 URL 指向的文件。 |
| [新数据根归属](../scripts/macos-imk/fresh_userdb.py) | 仅处理[初始缺失的合成库](runbooks/macos-inputmethodkit-development.md#新数据根的归属与回滚)。通过目录描述符和分阶段凭据创建与复核，删除前重验静止条件和清单。无独立实机命令行入口。 |
| [跨重启文件身份](../scripts/macos-imk/restart_identity.py) | 对相同阶段的静止交接做[离线比较](remediation/macos-restart-identity.md)。只接收内存样本，不采集现场、迁移凭据或授予恢复资格。 |
| [跨重启只读采集](../scripts/macos-imk/restart_capture.py) | 组合 [Darwin 属性](../scripts/macos-imk/restart_darwin.py)与[文件清单](../scripts/macos-imk/restart_files.py)，按独立交接摘要、现场检查及逐项读取授权比较两份采样。仅用于验收，无实机命令行或凭据写入口。 |
| [验收凭据生命周期](../scripts/macos-imk/restart_lifecycle.py) | 仅在[隔离样本](remediation/macos-restart-identity.md#第四批隔离凭据生命周期)中演练初始缺失、排他预留、建库、运行、静止交接与回滚。[记录模块](../scripts/macos-imk/restart_records.py)分别保存操作意图、阶段记录和摘要，检查本地链一致性。 |
| [验收凭据保管](../scripts/macos-imk/restart_custody.py) | 在独立临时目录[模拟验收控制方](remediation/macos-restart-identity.md#第七批独立保管与中断判定)，串行核对批次、登记待执行操作、确认最新交接。中断后只读判定，不自动重试或补签。 |
| [验收文件占用](../scripts/macos-imk/restart_handles.py) | 对[隔离样本](remediation/macos-restart-identity.md#第五批文件占用检查)逐项匹配登记的描述符和父子进程阳性对照。采集、写入与回滚分别复核，不检查真实程序退出状态或提供独占锁。 |

`platforms/macos-product/UpgradePreflightHost/` 是 M4-P02 双 bundle 之外的只读升级平台端口。生产 executable 只接受无参数普通模式或唯一 `--cancellation-release` 模式，不接受路径，只解析用户域固定 `Application Support/RadishLex`；Manager/InputMethod bundle ID 从 `packaging/macos/product.json` 编译进入二进制。host 验证私有数据根和受控普通文件，查询卷级可用容量，并以 `NSRunningApplication` 与固定 `lsof` 检查双端进程和 SQLite/settings 打开句柄；只输出固定 JSON 状态，不创建目录、不停止进程、不修改文件。contract 使用合成目录验证容量、打开/关闭句柄、symlink 拒绝、两种严格响应及非法参数边界，生产 host 不在仓库门禁中对真实数据根执行。

`platforms/macos-product/UpgradeValidationHosts/` 保存双端共用的数据库字节/sidecar 复验与两个受控 main。Manager helper 链接 Manager bundle 自带 native library；InputMethod helper 链接 native Rime 产品库并从自身 bundle 固定读取 `RimeData`。生产入口只接受无参数 candidate 模式或 `--post-switch` 最终路径模式，路径均由 Application Support v1 布局推导，不接受调用方路径或其他 validation input；共享参数与路径 contract 由独立 Objective-C 门禁覆盖。

`platforms/macos-product/upgrade-coordinator-adapter/` 是实现 `UpgradeCoordinatorPort` 的 Rust 平台组合层。它只从 source/target 产品根的严格 `ProductManifest.json` 解析固定双 bundle 与 helper，逐次复验 helper 长度和 SHA-256；所有 checkpoint 使用 target Manager preflight，candidate/final 使用 target 双端 validation，回滚恢复使用 source 双端 validation。仅测试 feature 可把这些真实 helper 重定向到 canonical temp 根下的私有合成 user home，并覆盖成功、端点失败、静止丢失、回滚和重启恢复；生产 runner 清除该覆盖。该 crate 不解释 SQLite 内容、不接收数据路径、不进入输入热路径，也不替代 M4-P03 的 code signature 与安装来源验证。

`platforms/macos-product/install-adapter/` 内嵌安装布局，校验 payload v2、目标与各历史 ProductManifest。逐件核对程序树、内部链接、签名和所属组件的密封要求，按[外层回执的完整产品身份](macos-installation-transaction.md#macos-manifest-bound-adapter)查找升级前驱。适配器从系统确认的用户主目录定位双目标，用 `ditto` 保留元数据填充暂存目录，递归同步后记录证据，并在来源、安装和恢复阶段重验。普通门禁使用合成验证与复制端口，不访问真实用户目录或签名凭据。

`platforms/macos-product/install-coordinator-adapter/` 是 M4-P03 的跨核心组合层。它不接管两个 receipt 的字段或文件操作，只在同时持有 install/upgrade guard 时验证同一 operation ID、data-root identity、source/target release 和双 `ProgramSwitchStore` binding。M4-P02 每个 quiescence checkpoint 同时消费 `InstallAdapter` 提供的 target 双 bundle 身份结果；数据失败只有在 data terminal、source 双程序精确恢复并重复复验后才把外层推进到 `rolled_back`。9 项合成测试覆盖成功、两类数据失败、静止/身份暂不可得、重启续跑、未持久化双 receipt 状态和绑定拒绝。

`install-coordinator-adapter/src/cancellation_release.rs` 在持有外层锁时核对旧终态、两代产品和独立资格。`installer-executor/src/cancellation_observation.rs` 与 `cancellation_authorization.rs` 复核同一根、程序、静止条件和授权。`cancellation_execution.rs` 在双锁内保存请求、收尾源库、封存材料并发布证明。最终释放需要独立旧程序资格和对应授权，产品尚未开放。

`installer-executor/src/preparation_execution.rs` 编排新准备和原号恢复，`preparation_outer.rs` 区分旧安装回执的暂存与正式发布。首次准备记录发布后，先发布本次新建的数据清单，再发布旧安装回执目录。`preparation_authority.rs` 复核授权、程序与静止条件。`preparation_rebinding.rs`、`preparation_continuation.rs` 复验交接与双锁准入，`prepared_execution.rs`、`prepared_authority.rs` 负责交接后程序、数据和终态执行。

Bridge 的 [preparation.rs](../platforms/macos-product/installer-bridge/src/preparation.rs) 已接入开始准备、继续准备和保存取消请求（动作 11、12、13）。准备交接后须另行确认，才由 [prepared.rs](../platforms/macos-product/installer-bridge/src/prepared.rs) 接续升级（动作 10）。[动作 13](macos-installer-app-boundary.md#取消-executor-任务入口)只保存请求与材料，归档位置不能证明取消已完成。

`platforms/macos-product/installer-driver/` 只读投影安装状态、动作和错误，按当前快照检查确认。`installer-executor/` 持锁后再核对程序和回执。[首装执行器](../platforms/macos-product/installer-executor/src/first_install.rs)区分本次新根、保留数据重装和已有事务。普通 v1 升级恢复从同一外层锁接续到数据锁，不能替代源库准备。

`installer-bridge/` 固定 AppKit 使用的整数 enum、POD snapshot 和版本化 native ABI。从系统用户数据库、当前 executable、密封的社区签名要求和内嵌 InstallPayload 确定运行环境。普通开发构建缺少发布身份时返回 `product_identity_unavailable`。`InstallerApp/` 只展示快照、固定目标与脱敏摘要，不在 UI 中实现文件操作或控制输入源。

R01B 实机与回滚遵循 [专用 runbook](runbooks/macos-r01b-personalization-acceptance.md) 的授权 A/B：授权 A 才允许签名、安装、系统设置、人工交互和保留 userdb 的普通清理；授权 B 只在 receipt 归属、设置恢复和数据库关闭条件满足后删除本轮四个固定 SQLite 文件并把预存空父目录恢复为 `0755`，不得删除父目录。该 runbook 现在作为关闭证据与回归边界保留。副屏和 VoiceOver 仍按平台边界文档的已知限制处理，自动 contract 不能替代对应实机证据。`platforms/android-ime/keystore-bridge/` 只是 Android Keystore 算法与 JNI 能力验证工程，不是完整 Android IME。

[Linux Fcitx5](../platforms/linux-fcitx5/README.md) 提供输入与 C++ 启动检查。[Linux 产品事务](../platforms/linux-product/README.md)处理实际包依赖、维护、恢复和启动决策。[L6 验收工具](../tools/linux-acceptance/README.md)独立编译，负责中断点、进程组与证据采集。包对、载体和矩阵归 [packaging/linux](../packaging/linux/README.md)，构建和宿主控制脚本归 `scripts/linux-product/`。

[后续平台](roadmap.md#平台进入与退出)按设计与退出范围建立实际目录。[Android 现有桥](../platforms/android-ime/README.md)只验证密钥能力。Windows TSF 和 iOS Keyboard Extension 暂无平台壳目录。第二平台选择见 [ADR 0009](adr/0009-second-platform-linux-fcitx5.md)。

## 文档目录

- `docs/README.md`：文档职责、默认阅读顺序和按任务导航，不保存阶段快照。
- `docs/status/current.md`：唯一当前阶段短入口。
- [路线图](roadmap.md)定义交付与退出。[能力地图](topics.md)按主责连接子专题。[交互图](architecture/architecture-map.html)显示上下游和证据。
- `docs/remediation/` 保存整改、依赖设计和推迟验收的条件。只有 [current 点名的入口](status/current.md#当前执行专题)参与当前执行，关闭后保留旧链接。
- `docs/reference/` 仅供调研参考。
- `docs/archive/`：已关闭且退出默认阅读链的历史专题与 review-only 材料。
- `docs/adr/`：已决策且需要长期追溯的架构选择。
- `docs/runbooks/`：可重复操作步骤、环境前提和停止线。
- `docs/devlogs/`：周内事实、命令、提交和历史流水。
- `docs/*.md`：稳定架构、边界、协议、guide 或 reference。

新增或大改文档必须在开头说明用途、读者和不包含内容。状态事实不得复制到多个稳定专题；详细实现流水不得进入 roadmap 或协作入口。`AGENTS.md` / `CLAUDE.md` 只在长期协作约束变化时同步修改，不随阶段、证据或顺位推进更新。

## 规划但尚未落地

以下内容不是当前仓库事实，只有出现真实需要时才创建：

- `go.work`：只有出现第二个 Go module 时再评估。
- `melos.yaml`：只有出现多个需要统一编排的 Dart/Flutter package 时再评估。
- `examples/`：只有形成可维护的公开 schema、词库或配置样例后创建。
- 顶层 `tests/integration/`：只有跨语言测试无法合理归属现有 crate/server 时创建。
- `apps/desktop-tools/`：不为一次性调试工具提前建目录。
- 未进入当前顺位的平台壳目录。

规划名称不构成承诺。新增目录前应先确认职责不能由现有模块清晰承担。

## 结构治理规则

- 单个源码文件接近 1000 行时优先拆分职责，原则上不超过 1500 行。
- `src/` 使用浅层职责分组，避免全部平铺或过深目录树。
- `scripts/` 根目录保留稳定入口，较长实现放浅层分类目录。
- committed 相对路径默认不超过 180 个字符。
- 生成物、SDK、native build cache、IDE 私有状态、真实部署数据和 secret 不提交。
- 测试 fixture 只能使用合成或公开数据，不包含真实输入历史和联系人。
- 目录变化影响职责或平台策略时，同步更新本文；逐文件进度变化不更新本文。
