---
maintenance: living
---

# macOS 社区 ad-hoc DMG Runbook

本文指导发布维护者构建、复验和分发 `community-adhoc-v1` macOS DMG，读者是没有加入 Apple Developer Program 的项目维护者与安装用户。本文不宣称 Apple 开发者身份、notarization、Gatekeeper 自动放行或恶意软件扫描，也不授权上传 Release、修改系统输入源或清理历史安装事务材料。

## 发布口径

- 产品版本由仓库根 `version.json` 唯一确定，标准 tag 格式为 `v<product_version>-release`。候选与开放范围以 [current](../status/current.md#停止线) 为准。build 39 当时只有本地 Installer，未制作 DMG。39/40 及独立恢复安装器均已[退役](macos-rev01-rev02-acceptance.md#2026-12-13-当前账户整体归档)，41 按[退役计划](macos-build41-retirement.md)处理，均不得作为本机升级输入。
- `ProductManifest.json` format v3 固定 `distribution_identity=community-adhoc-v1`。
- Installer、Manager 与 InputMethod 使用严格 ad-hoc code signature。该签名用于检测包内意外变化和绑定事务 identity，不提供 Apple 认可的发布者认证。
- DMG 不签名、不提交公证、不含 ticket。`notarize-macos-release-dmg.sh` 在当前模式必须稳定失败关闭。
- 对外必须同时发布 DMG 与 `CommunityReleaseEvidence.json`；后者精确绑定版本、文件名、大小、DMG SHA-256 和 sealed release identity SHA-256。

### M4 build 38 历史验收

以下为当时的载体与验收记录，不覆盖 build 39 的隐私/SQLite 修复，也不是本次对远端状态的重新查询：

- `26.7.1 (35)` 把 quarantine 传播到最终程序，`26.7.1 (36)` 又无法清除只读 dylib 的 quarantine；二者均失效，不得作为首发 assembly。build 37 已完成真实安装证据，但因 Installer 生命周期代码变化不再作为最终发布载体。
- `RadishLex-26.7.1-38.dmg` 大小为 `32196093` bytes，SHA-256 为 `f171e74bdc0a429655a84b30429481bce3926b17076d09298feed77d9ce4ce4e`；当时远端 draft 仅含匹配的 DMG、checksum 和 evidence，未发布且没有正式 Git tag。Chrome 独立下载副本已同时匹配大小与 SHA-256，逐字节比较一致，并带有真实 quarantine 和 GitHub Release 来源元数据；该副本的标准 Application 菜单、`⌘Q`、关闭最后窗口终止进程、`prepared` 重启续跑、首次安装、固定路径 Manager 启动、公开合成输入、repair 与默认程序 remove 已通过人工复验。双 bundle 在安装与 repair 后均精确匹配 manifest/release identity 且无 quarantine，repair 保持 Application Support、Rime 与 userdb inode；默认 remove 后双 bundle/TIS/进程清零且数据对象继续保留。此单版本候选证据链已闭合；正式发布、tag 与 Release 仍需独立授权。

## 构建

同机首装先确认[开发版退役](macos-build41-retirement.md#分项处置与退役出口)，再按[分时构建与交接](macos-installer-user-domain-acceptance.md#候选-a-的环境与交接)准备开发装配和同一提交的门禁。下列命令按阶段分别授权，已经完成的产品装配不得覆盖重建。第三条包含实际挂载与卸载。

```bash
./scripts/run-low-impact.sh ./scripts/build-macos-product.sh
./scripts/run-low-impact.sh ./scripts/build-macos-release-installer.sh
./scripts/run-low-impact.sh ./scripts/build-macos-release-dmg.sh
```

输出目录由版本元数据确定。以下 `<version>` 和 `<build>` 须替换为本次实际版本，只有执行 DMG 构建后才存在对应 DMG/evidence：

```text
target/macos-release/<version>-<build>/
├── RadishLex Installer.app
├── RadishLex-<version>-<build>.dmg
├── CommunityReleaseEvidence.json
├── InstallPayload/
└── Product/
```

构建脚本不读取 `RADISHLEX_DEVELOPER_ID_APPLICATION`，不访问 Keychain、timestamp 或 notary 服务。[Installer 构建](../../scripts/build-macos-release-installer.sh)在开始时拒绝已存在的目标目录。它先复制开发产物，重新签署双程序，再生成 `ProductManifest.json`。下一版的 `--upgrade-source-product-root` 应指向上次最终签名的 `Product/`。开发构建目录和按同一版本重新生成的清单不能替代该来源。

保留同一候选的原 Installer、`Product/`、清单与 `InstallPayload/`。[生成 DMG](../../scripts/build-macos-release-dmg.sh)后同时保留载体及对应 evidence。重装需要原装配的 Installer，打包升级需要精确前驱。v1 回执不保存整份 Installer 或 DMG 的摘要。仅外层包装改变时，即使产品核验通过也必须停止。复用 DMG 前按独立留存的 [CommunityReleaseEvidence](../../scripts/macos-product/community_release.py) 核对 `carrier_sha256` 及 `release_identity_sha256`，并核对原发布来源。不同构建使用不同 build number。构建输出在 `target/` 下，已有目录检查不能保证长期留存，也不能证明中断后产物齐全。

## 发布前复验

以下 `verify` 只适用于仓库当前版本和构建号。它按当前元数据核对文件名及摘要，不挂载载体，也不证明指定的发布身份来自该载体。复用历史版本前按[原件与前驱](../remediation/macos-restart-identity.md#每版要能找回哪份原件)独立核对整批材料。载体与 evidence 发布之间中断、缺少独立依据或无法确认内外一致时，保留现场并停止。不要改版本、改文件名或重生成 evidence 来通过检查。

```bash
./scripts/check-macos-release-carrier.sh

python3 scripts/macos-product/community_release.py verify \
  --carrier "$PWD/target/macos-release/<version>-<build>/RadishLex-<version>-<build>.dmg" \
  --identity "$PWD/target/macos-release/<version>-<build>/RadishLex Installer.app/Contents/Resources/ReleaseIdentity.json" \
  --evidence "$PWD/target/macos-release/<version>-<build>/CommunityReleaseEvidence.json"
```

发布页必须明确写明“未使用 Apple Developer ID、未公证，需要用户手动批准”，并直接列出 DMG SHA-256。不能使用“已签名”“Apple 已验证”“通过 Gatekeeper”或等价表述。

### 候选原件保管和取回

只在首次确认装配时登记，批次与完整源码提交由维护者独立确认。以下相对路径以 `target/macos-release/<version>-<build>/` 为根。保管副本放在构建输出之外，不提交到 Git。

开发阶段[按用途保留](macos-build41-retirement.md#按用途保留)。通常保留当前版和上一受管版的以下原件，按各自 `UpgradeSources` 补足独立前驱。仍需支持的发行、修复、保留数据重装、回滚或未决操作按各自依赖延长。此规则不裁剪产品事务历史。

| 分组 | 首次留存 | 取回时核对 |
| --- | --- | --- |
| 外部三件 | 原 DMG、原 `CommunityReleaseEvidence.json`、从最终签名的 `RadishLex Installer.app/Contents/Resources/ReleaseIdentity.json` 逐字节另存的身份文件 | 按下节原文件名及[独立记录](#历史载体离线复验)比对。构建脚本没有自动导出第三件，禁止重新编码 |
| 装配原件 | 完整原 Installer、同批 `InstallPayload/` 和最终签名 `Product/`。保留布局、清单、许可、权限、内部链接和签名。归档后保管未展开副本 | 在本机构建阶段取回独立副本，核对内外两套对象。首装 A 使用独立空前驱目录。后续构建 B 从 A 取最终签名 Product，不能用开发副本 |
| 独立台账 | 批次、提交、版本与构建号、记录原始字节摘要、Installer 树摘要、载荷清单和各 Product 清单摘要。另存输入法完整文件清单及摘要、本机架构和 CDHash | 独立读回并核对摘要和批次，供[原装配维护](#普通修复与移除的原安装器)与[社区进程核验](macos-inputmethodkit-development.md#社区装配的实际进程核验)使用。扩展信息不得写入固定八字段记录 |

按先外部、后内部的顺序复验。授权执行一次真实取回并核对与原件一致后，才可记录保管成功。合成回读只能验证比对逻辑。缺件、取回中断或来源不明时保留证据，禁止从待验物反算原记录。

### DMG 构建失败处理

[构建脚本](../../scripts/build-macos-release-dmg.sh)发现既有载体、证据、重定向目录或 `.release-dmg.*` 时停止。创建并校验临时镜像后，[镜像检查](../../scripts/macos-product/release_image.py)在暂存树外只读挂载。核对唯一卷、设备、安装器文件树与权限、严格签名及发布身份。只有能再次确认本次挂载时才尝试卸载一次，卸载后还要核对镜像和挂载点均已脱离。

- 挂载中断、来源变化、卸载失败或结果不明确时停止。保留暂存、镜像和未确认的挂载点，不重试卸载、不强制卸载、不递归清理。先另行授权只读盘点。
- 确认卸载后才移出 DMG，随后生成并复验证据。证据写入中断时可能已有最终文件，不能据此判定完成。失败保留现有文件及暂存，禁止覆盖重跑。成功后仅清理本次构建的源副本和空暂存目录。
- 本次构建内的原件比对不证明独立保管。另按[内部复验](#历史载体内部复验)核对历史原件、逐版前驱及完整装配。

### 历史载体离线复验

仓库升级至 B 后，用[历史入口](../../scripts/macos-product/historical_community_release.py)核对已独立留存的 A。只处理获准核对的未挂载文件。当前版本的发布检查仍按上节执行，失败后禁止自动改用历史入口。

首次确认 A 的原装配时，按[保管要求](../remediation/macos-restart-identity.md#每版要能找回哪份原件)另存本地记录，将记录原始字节的 SHA-256 与批次、提交和版本对应，分开保管。复验前由维护者从独立台账选定 A 的摘要。缺原记录或缺独立摘要即停，禁止用待验文件现算、改写或补造依据。该记录仅供本地复核，不写入发布 evidence、安装回执或产品包。

记录为 UTF-8 JSON 对象，仅含下列八个字段，每个恰好一次。记录和原 v1 evidence 各不超过 16 KiB。

| 字段 | 留存要求 |
| --- | --- |
| `batch_id` | 1–128 个 ASCII 字符，以字母或数字开头，其余允许字母、数字、点、下划线和连字符 |
| `source_commit` | 完整源码提交号，40 位小写十六进制，不能全零。批次和提交由留存者确认，v1 evidence 无这两项 |
| `product_version`、`build_number` | 字符串。版本为两位年、月份 1–12 和正整数发布序号，以点分隔。构建号为正整数字符串。月、序号及构建号无前导零 |
| `carrier_size` | DMG 原始字节数，正整数 |
| `carrier_sha256`、`release_identity_sha256`、`evidence_sha256` | 依次对应原 DMG、原发布身份和原证据文件，均为 64 位小写十六进制 SHA-256 |

在仓库根执行下列命令。四个文件均须为非空、单硬链接的普通文件，使用物理绝对路径，路径中不得有 `..` 或符号链接。`A_RECORD_SHA256` 来自独立台账，格式同表中摘要。`A_DMG` 的文件名必须为 `RadishLex-<product_version>-<build_number>.dmg`。

```bash
python3 -B scripts/macos-product/historical_community_release.py \
  --record "$A_RECORD" --record-sha256 "$A_RECORD_SHA256" \
  --evidence "$A_FILES/CommunityReleaseEvidence.json" \
  --carrier "$A_DMG" --identity "$A_FILES/ReleaseIdentity.json"
```

退出码 0 仅表示外部三件原始字节与独立记录匹配。脚本不挂载 DMG、不解析发布身份内容、不验证签名或授予安装资格。仍须另行核对[载体内部与原装配](#历史载体内部复验)。非零退出或中断时按失败阶段保留现场，不补件、不重签。合成用例见[定向测试](../../scripts/macos-product/test_historical_community_release.py)。

### 历史载体内部复验

首次确认新装配时，从已确认的最终签名 Installer 取得文件树摘要，与批次、源码提交及[外部记录](#历史载体离线复验)摘要一起独立留存。摘要沿用原生安装适配器的 `radishlex-bundle-tree-v1` 编码，含文件相对路径、大小、内容摘要和链接目标。与旧公证工具的 JSON 清单摘要不可互换。以下计算仅用于首次留存。复验或维护时不得从待验件计算预期值。

```bash
python3 -I -B -c 'import sys
from pathlib import Path
sys.path.insert(0, "scripts/macos-product")
from historical_installer import tree_sha256
print(tree_sha256(Path(sys.argv[1])))' "$ORIGINAL_INSTALLER"
```

[内部入口](../../scripts/macos-product/historical_installer.py)需要另行授权使用 `hdiutil` 只读挂载、严格验签和卸载。先确认未展开原件的保管方式和登记隔离，避免同标识的 Installer 或输入法被系统发现。只使用当次获准的独立副本。不得使用已退役或冻结的原件。 本机须在[结束构建](macos-build41-retirement.md#同一账号如何从构建切回验收)前完成取回复验，逐项核对挂载、展开副本与登记去向。安装阶段只引入本批验收载体。

- `A_ORIGINAL` 含同一批次的 `RadishLex Installer.app`、`InstallPayload/` 和最终签名的 `Product/`。用完整物理路径，拒绝与挂载目录、前驱目录相互包含。
- `A_SOURCES` 的每个直属目录为独立留存的 `<product_version>-<build_number>/`，内部直接放原签名 Product 的清单、许可与双组件。无前驱时提供独立空目录，不从本次载荷回拷材料。
- `A_INSTALLER_SHA256` 和 `A_RECORD_SHA256` 来自独立台账。脚本不接受调用者指定的挂载点。

```bash
python3 -B scripts/macos-product/historical_installer.py \
  --record "$A_RECORD" --record-sha256 "$A_RECORD_SHA256" \
  --evidence "$A_FILES/CommunityReleaseEvidence.json" \
  --carrier "$A_DMG" --identity "$A_FILES/ReleaseIdentity.json" \
  --original "$A_ORIGINAL" --sources "$A_SOURCES" \
  --installer-sha256 "$A_INSTALLER_SHA256" --mount-readonly
```

内部复验以外部复验成功为前提。挂载后核对唯一卷、设备、只读属性和唯一 Installer，逐项核对外壳、安装器类型与最低系统版本、内外两份布局、身份原文、载荷 v2、规范编码的产品清单 v3、许可、签名和每版成对组件。要求与当前支持的布局及组件标识兼容，历史目标版本取自独立记录。只卸载本次确认的挂载，再核对原件。失败或中断时保留现场，挂载关系不明先只读盘点，不强制卸载或递归清理。成功仅表示本批材料匹配。

### 普通修复与移除的原安装器

先核对本批原件、安装回执及当前程序位置。经单独授权，使用已核验并获准启动的原 Installer，在完全退出的前提下以唯一参数 `--maintenance-installer-sha256=<独立留存的64位小写摘要>` 启动。缺少摘要、已有会话未接收参数、提供其他版本或仅同版重签，均不能继续。不得从正在运行的 Installer 反推原件依据。

```bash
"$ORIGINAL_INSTALLER/Contents/MacOS/RadishLex Installer" \
  "--maintenance-installer-sha256=$A_INSTALLER_SHA256"
```

首装和升级保留原入口。完成后显示「修复与移除暂不可用」时，核实已持久化的终态，再按上述步骤单独核对后续维护资格。重新启动、重试或接续维护时仍要提供原摘要。输入源切换、双端静止及保留数据确认仍按[实机手册](macos-installer-user-domain-acceptance.md#停止线)执行。中断时保留回执、原位、暂存和备份，不手工挪动。

## 用户安装

用户应先对下载文件执行：

```bash
shasum -a 256 "$HOME/Downloads/RadishLex-<version>-<build>.dmg"
```

结果必须与发布页及 `CommunityReleaseEvidence.json` 的 `carrier_sha256` 完全一致。随后打开 DMG 并尝试启动 `RadishLex Installer.app`。macOS 阻止启动时，首选系统支持的人工路径：

1. 打开“系统设置 → 隐私与安全性”；
2. 在安全性区域确认刚才被阻止的是 `RadishLex Installer.app`；
3. 选择“仍要打开”，再次确认。

只有在 SHA-256 已核对、且用户理解该构建没有 Apple 发布者认证时，才使用终端 fallback。先把 Installer 从只读 DMG 复制到当前用户目录，再只移除这一个精确 bundle 的 quarantine：

```bash
mkdir -p "$HOME/Applications"
ditto "/Volumes/RadishLex Installer/RadishLex Installer.app" \
  "$HOME/Applications/RadishLex Installer.app"
xattr -drs com.apple.quarantine \
  "$HOME/Applications/RadishLex Installer.app"
open "$HOME/Applications/RadishLex Installer.app"
```

该用户域路径不需要 `sudo`。不得对 `/Applications`、`$HOME/Applications`、下载目录或磁盘根执行宽泛递归 `xattr`；不得把移除 quarantine 描述为签名或公证替代品。

用户人工放行只针对已核对摘要的 Installer。Installer 使用 `ditto --noqtn` 排除下载 quarantine，同时保留其他 xattr；固定 staging bundle 还必须通过 manifest、完整 tree、strict ad-hoc identity 和逐节点无 quarantine 审计。它不会修改文件权限或全局 Gatekeeper 设置。安装完成后若系统仍要求单独放行 Manager/InputMethod，或日志显示程序从 App Translocation 启动，应立即停止该候选，不要通过逐个“仍要打开”或宽泛 `xattr` 绕过。

## Installer 操作与故障处理

Installer 只管理以下当前用户对象，不写 `/Applications` 或系统级目录：

```text
~/Applications/RadishLex Manager.app
~/Library/Input Methods/RadishLexInputMethod.app
~/Library/Application Support/RadishLex
```

- 本节仅适用于受管产品。开发签名 41 没有可核实的完整受管前驱证明，按[同机退役清单](macos-build41-retirement.md#先划定对象)单独处理。
- 全新首装须先确认数据根、两个固定程序目标及两处程序事务均不存在。创建数据根后先持久化 `prepared`，提示用户手动切换到中立输入源并关闭 Manager。用户再次确认后才执行双 bundle 切换。安装完成后，用户仍需在系统设置中手动添加并选择 RadishLex 输入源。
- repair 要求原产品与目标完整身份相同，重新核验并替换程序，保留 Application Support。修复、移除或接续前须另核[原 Installer 与操作绑定](../remediation/macos-restart-identity.md#恢复前逐项判断)。仅凭同版本或可用按钮不能确认装配相同。
- upgrade 须由目标 Installer 显式携带与当前回执的[完整产品身份](../macos-installation-transaction.md#macos-manifest-bound-adapter)一致的前驱。用原目标 Installer 恢复中断的升级，不能换用前驱 Installer。
- **保存取消请求与材料后，本次升级无法继续，本版也不能完成取消。** 看到“取消请求已归档，结果待核实”时保留现场，暂勿启动旧版本。普通升级验收不要选择保存取消请求。
- [移除程序](macos-installer-user-domain-acceptance.md#f-程序移除与回退)前由用户手动移除输入源并关闭双端。首次确认停在 `prepared`，再次确认后重做静止预检。中断时逐端核对原位与备份。完成后保留 userdb、settings、Rime、回执、备份和历史事务材料。
- 保留数据重装只接受移除前的原装配。须核对移除回执、两份原程序备份和两个空目标。同版本重打包、跨版本和降级均阻断。需要更新时先用原装配重装，再按正常路径升级。
- Installer 被关闭或异常退出后，应重新打开同一冻结 artifact，按显示的“继续”或“重试”从已持久化状态恢复。若已有根缺安装回执，即使目录为空也停止普通首装并保留现场。不要手工删除 receipt、`.radishlex-install-*`、staging、backup 或 Application Support 来绕过门禁。

`product_identity_unavailable` 可能来自载体、装配或新准备所需的双版本宿主核验失败。旧普通升级入口查不到匹配的历史装配时返回 `driver_unavailable`。两者都须重新核对原件及发布来源，不能改走其他升级入口。有效非终态按 snapshot 提供继续或恢复动作；active guard、损坏 receipt、未知对象或身份漂移会失败关闭。具体条件见[首装与保留数据重装](../macos-installation-transaction.md#首装与保留数据重装)和[Installer 边界](../macos-installer-app-boundary.md)。日志只输出稳定 `phase/action/error/state`，不会提供可安全复制执行的底层路径修复命令。

## 升级与失败关闭

`ReleaseIdentity.json` format v2 记录 target 与全部显式历史 source 的 Manager/InputMethod ad-hoc designated requirement 集合。集合必须有界、排序、无重复，且两端不能重叠；运行时仍逐项复验 manifest、完整 tree、bundle ID、strict ad-hoc identity 和 release 顺序。

首发 `UpgradeSources` 为空。跨正式发布升级必须显式提供真实上一发布 assembly。[本机开发连续升级](macos-installer-user-domain-acceptance.md#本机开发连续升级)按受管版本的精确前驱取证。两者均不得用当前二进制改版本号伪造历史 source。identity、manifest、载体 evidence、receipt 或 startup gate 任一漂移都失败关闭，且不自动清理 staging、backup 或历史 operation。

## 未来 Developer ID 路径

仓库保留 Developer ID 解析和 notarization 证据模块作为未来可选能力，但它们不是当前 `community-adhoc-v1` 发布路径。未来若加入 Apple Developer Program，必须以新的 distribution identity/manifest 版本重新评审，不得静默把社区包升级为 Developer ID 包。

Apple 对未通过 App Store 分发的软件建议使用 Developer ID 与 notarization；对被阻止 App 的人工放行说明见：

- [Safely open apps on your Mac](https://support.apple.com/guide/mac-help/mh40616/mac)
- [Distributing software on macOS](https://developer.apple.com/documentation/xcode/distributing-your-app-for-beta-testing-and-releases)
