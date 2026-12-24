# Linux 产品元数据、rootfs 与 Debian 载体

本目录保存 M5-P05A/P05B 的 Debian 13 ARM64 产品镜像、系统布局、control/artifact contract、L6 matrix 和仓库自有桌面资产，读者是 Linux 产品装配与验证入口的维护者。这里不提交生成的 `.deb`、构建缓存、签名材料、用户数据、事务 receipt 或可直接修改系统的安装命令；安装维护事务见 [`docs/linux-installation-maintenance-boundary.md`](../../docs/linux-installation-maintenance-boundary.md)。

## 真相源关系

- 根 `version.json` 是产品版本与 build number 的唯一人工真相源，`product.json` 只能保持严格镜像。
- `install-layout.json` 固定 `debian-system-v1` 的 component-to-path、预期 owner/mode、链接关系与禁止目标。
- `scripts/linux-product/product_metadata.py` 负责 metadata/layout 格式和确定性渲染；`source_contract.py` 单独负责跨 Rust、Dart、CMake、RimeData 与构建入口的一致性审计。
- `debian/control.in` 形成可验证的 binary control 输入，`debian/artifact.json` 固定 canonical ar/USTAR、文件名、epoch、control inventory 与 dependency-analysis profile；两者都不表示安装成功。
- `l6-matrix.json` 固定 `debian13-arm64-ephemeral-v1` 的 guest、不同 commit release pair、六步主序列、八个 crash checkpoint、probe/evidence 与逐 mutation 授权；`l6-upgrade-quiesced-case.json`另行固定第三个case的不可变S2、专用registration shell创建/冻结控制、独立clone前门、checkpoint/resume语义与六段授权；二者都不是可执行安装脚本。
- `l6-asset-retirement-allowlist.json`只固定经过人工选择的精确VM批次、UUID、绝对storage path、磁盘身份与既存证据锚点；它不自动发现资产，也不授权prepare或删除。
- `source-first-40-4-candidate.json` 与 `source-first-40-4-baseline.json` 绑定修复包对候选及独立审阅的 source seed，历史包对检查和当前元数据验证分开执行。详见 [source-first 手册](../../docs/runbooks/linux-source-first-assembly.md#当前版本与历史包对的检查)。
- `l6-release-pair.json` 固定 S2 terminal source `55351f2` revision 1 的 package/evidence chain anchor、target clean descendant revision 2、共享 data contract 与 production/acceptance executable profile；它不包含生成物或运行授权。
- `l6-maintenance-refresh.json` 固定第六套 release-pair record、已安装 target package/evidence、旧 production ELF与repair fix祖先，只允许从metadata不变的clean descendant生成较新production maintenance ELF；它不重建package、不携带acceptance或运行授权。
- `assets/radishlex.svg` 是 Linux Manager 与 Fcitx 图标的共同源码，rootfs 中必须复制为两个独立普通文件。
- RimeData 继续由 `packaging/rime/product-rime-data.json` 和 `scripts/rime-product/product_data.py` 独占来源、hash、许可证与装配语义。

## 当前入口

```bash
./scripts/check-linux-product-metadata.sh
./scripts/check-linux-product-layout.sh
./scripts/check-linux-deb-artifact.sh
./scripts/check-linux-l6-contract.sh
./scripts/check-linux-l6-controller.sh
./scripts/check-linux-l6-release-pair.sh
./scripts/check-linux-l6-maintenance-refresh.sh
./scripts/check-linux-source-first.sh
```

第一个入口在所有受支持宿主验证 committed metadata 与负向测试。第二个入口默认运行平台无关 rootfs contract；只有显式提供真实 Linux Manager bundle 与 product-profile addon stage 时，才装配并复验临时 `DESTDIR`。第三个入口验证 canonical `.deb`、依赖输出、诊断分类、篡改拒绝和重复构建 contract；第四个入口验证 L6 matrix、guest-case、repository-only UTM start-once/clone-once、`upgrade_quiesced`专用registration shell创建/冻结控制与clone前门、VM资产退休prepare/delete控制、只读launch诊断、guest网络、canonical input transfer/state resolution/negative preflight及checkpoint一次性控制的正负边界，不调用真实UTM或读取真实system log；第五个入口编译隔离的 acceptance identity 并验证八点合成中断/恢复、进程组顺序与 evidence redaction；第六个入口以 synthetic AArch64 ELF/artifact evidence 验证 prior-terminal source anchor、target-only build、compile identity、canonical envelope 与发布后重哈希；第七个入口验证 frozen pair/target anchor、repair fix ancestry、production-only ELF、exclusive staging与原子发布。所有检查入口都不读取用户 XDG、不写 `/usr`、`/var` 或 dpkg database，也不启动 Fcitx、Manager 或桌面会话。

第八个入口分别检查当前产品元数据、历史源与目标声明及合成装配合同。新候选从 [source-first 准入](../../docs/runbooks/linux-source-first-assembly.md#当前版本与历史包对的检查)开始，不得对当前版本使用旧包对或维护程序构建命令。完整专项须按[协作规则](../../docs/agent-collaboration.md#授权范围)取得当次授权。

## 历史构建与维护记录

[旧包对构建入口](../../docs/archive/linux-l6-matrix-history.md#旧包对构建入口)和[旧维护程序构建入口](../../docs/archive/linux-l6-matrix-history.md#旧维护程序构建入口)仅供核对历史合同。以下材料限于旧 build 38，登记数量均为当时读数。后续包对见 [M5 审计](../../docs/remediation/linux-m5-delivery-baseline-audit.md#40-4-退出评审材料)。旧 UTM、快照和历史命令只供追溯，不得重建或复跑。

2026-08-06 已使用 committed `e1ce740` 的全新 Debian 13.6 ARM64 Manager/addon 输入通过真实载荷模式；随后 committed `ce74981` 对该产品 rootfs 连续生成两份逐字节相同的 `radishlex_26.7.1+38-1_arm64.deb` 与 evidence。包 SHA-256 为 `b56ba9494e715df847a778a59a09bea2ccef091ce023a596849c13c9f1db27cd`；只执行结构、解包与 package database 只读检查，未安装 package，也未生成 receipt。

2026-08-08 已在 Debian 13 ARM64 从 source `55351f2` revision 1 与 target `e5b6da1` revision 2 的独立 clean root 断网生成并复验真实 release pair。canonical record SHA-256 为 `a9bcf35762b460a23ad9bc062611f8d5edb57e7303861bbcb99e1efb40703dfd`，source/target package 分别为 `b41e32db76388ad18cdeb60e4b40fb8e28710556df87d53bfa5b275ff2ce028c`、`8209c0161609fde3b798628e5c3460e6237c8618f2d26f1452063540c7541295`。该 pair 仍是未安装的私有 L6 输入；没有运行 maintenance/acceptance CLI、`dpkg` 或产品进程。

随后第三套 pair 的 source `09ed1228…bec` 已真实安装并形成 terminal S1/S2。第四套证明同版本重建 source不能替代terminal artifact；builder因此精确冻结committed source并只构建clean target。第五套transaction为`rolled_back`，第六套upgrade形成target `completed`与S3；第三台repair及独立rollback、remove、reinstall均已真实闭合，六类operation各有证据且XDG零漂移。首个`install_prepared`已闭合prepared checkpoint、exact resume terminal与关机冻结；第二个`install_artifacts_staged`已闭合typed合同、checkpoint、fresh-boot只读transaction `completed`、正常停止及结果binding。第三个`upgrade_quiesced`已固定不可变S2、checkpoint/resume合同、独立clone前门和六段授权；专用registration shell经UTM原生Move与条件式typed update后以`frozen`闭合，真实target仍不存在。P05B随后固定5台注册锚点预算并启用精确资产退休控制；四批经独立授权把注册列表从22台降至8台，14个package均absent，四个delete manifest冻结。当时剩余 3 个候选已在[第五批](../../docs/archive/retired-utm-ledger.md)退役。精确现场、冻结证据、当前停止线与下一授权只读[`docs/status/current.md`](../../docs/status/current.md)、[L6 runbook](../../docs/runbooks/linux-l6-package-matrix.md)和[资产生命周期账本](../../docs/runbooks/linux-l6-asset-lifecycle.md)。

仓库中较早的 revision 1 P05A/P05B evidence 只保留为历史未安装载体，不能替代上述 source revision 1/target revision 2 的 L6 pair record，也不能作为 package transaction、startup 或系统安装证据。

## 字体边界

Manager 的中文、Latin 与数字文本继续使用系统 `fonts-noto-cjk` 和 `fonts-dejavu-core`。Flutter 因 `Icons.*` 生成的 `MaterialIcons-Regular.otf` 只承担图标字形，必须位于固定 `flutter_assets/fonts` 路径并由 `FontManifest.json` 与 `NOTICES.Z` 绑定；除此以外的 `.otf`、`.ttf` 或 `.ttc` 一律拒绝，产品也不携带 fontconfig 配置或调用 `fc-cache`。
