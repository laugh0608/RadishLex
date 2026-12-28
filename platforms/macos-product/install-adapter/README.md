# macOS 产品安装适配器

本文说明 `radishlex-macos-product-install` 的固定输入、manifest/code-signature 验证、staging 填充和核心组合边界，面向 Installer 与 M4-P03 维护者。本文不包含 Installer UI、真实用户安装、输入源操作、Developer ID 凭据、公证或数据升级编排；完整状态机见 [macOS 程序安装事务](../../../docs/macos-installation-transaction.md)。

[普通维护](src/maintenance.rs)按阶段核对双程序及备份，[安装器身份](src/maintenance_installer.rs)另核独立保管的原件摘要。[社区签名验收工具](examples/community_origin.rs)供[来源核验脚本](../../../docs/runbooks/macos-inputmethodkit-development.md#社区装配的实际进程核验)调用，只检查受管回执和磁盘程序。动态 IMK 进程与前台由原生工具核对。

## 职责

adapter 在 `ime-product-install` 的路径无关事务核心与 macOS 产品之间完成以下映射：

- 要求 authoritative current-user home、两个目标父目录和 Application Support data root 为 canonical、非 symlink、目标 uid 所有的稳定目录；
- 内嵌 committed `install-layout.json`，严格复验 InstallPayloadManifest、ProductManifest、双 component 映射和许可证记录；
- 对 bundle 内全部普通文件与内部相对 symlink 形成 `radishlex-bundle-tree-v1`；
- [签名核验](src/codesign.rs)先执行 `codesign --verify --deep --strict`，再解析签名，核对组件标识、签名类型和密封集合中的 designated requirement。回执只保存规定字段的 SHA-256。
- [历史来源查找](src/manifest.rs)按回执中的完整 `ProductArtifactIdentity` 比较产品标识、版本、构建号、清单摘要、两端程序树及签名身份。仅版本相同不能选作前驱。
- 使用 `ditto` 保留 macOS metadata 地填充核心固定 `staged.app`，同步完整 tree 后才记录 staged evidence；
- 在 source、installed target 和 restored source 阶段重新验证 tree/code identity。
- 实现 `InstallProgramValidationPort`，供独立协调组合层在每个数据 checkpoint 和程序恢复后复验双 bundle。
- 为 bridge 提供 Installer 自身 strict ad-hoc inspection、已安装产品与 receipt identity 交叉复验，以及显式 first-install action 后的固定目录 provisioning。
- `verify_data_root` 只读复核既有固定用户域与协调器持有的 root identity；不打开 receipt store、不创建状态目录，不因 root 缺失或换 inode 自动恢复。取消程序观察据此防止跨 home/root 使用有效 bundle 结果。

production 构造必须提供两个 component 的精确 ad-hoc designated requirement 集合；集合有界、排序、无重复且两端不重叠。strict ad-hoc 只证明包内 identity，不提供 Apple 发布者认证；单元测试通过注入的合成 verifier/copy port 覆盖平台编排，不产生发布证据。

[首装检查](src/first_install.rs)先验证 authoritative home、既有 `Library` 和 `Library/Application Support`、空目标及两个程序父目录的 `.radishlex-install-` 残留。明确授权后才可创建缺失的程序父目录，并由核心独占创建数据根和外层状态目录。`open_install_store` 只交付一次新建的 store，已有根只能打开既有状态。任一对象身份漂移时停止，不修改既有权限。

查询与持锁执行共用 `verify_first_install_material`。移除后必须核对双目标为空、两份原备份、完整原装配和新操作号位置。已有首装只接受回执所绑定的目标与[阶段允许的位置](../../../docs/macos-installation-transaction.md#首装与保留数据重装)。

## 失败语义

- payload/layout/product 字段、hash、tree、bundle ID 或发布身份漂移均失败关闭；
- fixed target、operation ID、guard 或 receipt product 不匹配时，不复制程序；
- `staged.app` 已完整复制但 receipt 尚未落盘时，重新复验并补记 evidence，不重复复制；
- 部分复制、签名失败或被替换的 staging 保持现场，不覆盖、不递归清理；
- adapter 的 tree/code evidence 与核心的 inode evidence 必须同时成立，任何一方不能替代另一方。

## 验证

```bash
./scripts/check-macos-install-adapter.sh
```

测试只使用私有合成 home、payload、bundle 和 Application Support，不访问真实 `~/Applications`、`~/Library/Input Methods`、系统设置、Keychain、签名身份或网络。
