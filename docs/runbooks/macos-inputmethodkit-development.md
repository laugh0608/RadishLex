---
maintenance: living
---

# macOS InputMethodKit 开发构建与人工 smoke

本文供维护者构建 macOS 开发包、按授权安装、验证真实应用输入和执行回滚。Installer 安装的产品从[受管版本输入准入](#受管版本输入准入)进入，只复用输入用例。开发签名包的复制、建根和清理流程不适用于受管版本。R01B 固定用例、状态增减量和双授权清理见[本地个人化验收](macos-r01b-personalization-acceptance.md)。发布签名、公证、普通用户分发、Rime schema 下载、真实词库迁移和远端同步不在本手册范围内。稳定合同见[平台边界](../macos-inputmethodkit-boundary.md)。

## 不安装输入法的合同验证

单独核对合同身份可运行 `python3 -I -B scripts/macos-imk/test_contract_metadata.py`。完整专项须逐轮说明范围、命令、耗时和资源影响并获准，合同构建不接受具名签名身份。

```bash
./scripts/run-low-impact.sh ./scripts/check-macos-imk.sh
```

该命令只在 `target/` 下构建 contract bundle、smoke executable、只读 TIS 状态工具、隐私/清理合同和 unknown/P0 双验证 host，不写用户级或系统级 `Input Methods` 目录，不注册输入源，也不启动两个 host 或输入法服务。contract bundle 使用合成 demo engine，只证明 wrapper、bundle 和 FFI 调用链，不证明真实 Rime 或 InputMethodKit 可用。

合同产物固定为 `target/macos-imk/contract/RadishLexIMKContract.app`，只用 ad-hoc 签名。核对 `org.radishlex.contract.imk`、独立连接名和 `.Pinyin` 模式、双语标签及 `contract.demo`。主程序和升级验证助手均链接生产代码，实际入口直接返回 `EX_UNAVAILABLE`。只做静态核验，不启动、安装或注册合同包。遇到输出路径符号链接或无法识别的已有包时停止，保留旧 `RadishLexInputMethod.app` 和 `RadishLex.app`。

[旧合同包](../devlogs/2026-W50.md#2026-12-13-输入法来源只读验收工具)曾与产品共用 ID，在私有副本中构建也改变了 LaunchServices 可见列表。遇到重复登记时，单独取得前后只读核对授权，使用全新私有副本，按以下步骤复核。

1. 构建前核对当前控制台账号和系统应用查询阳性对照。用[两种公开查询](#单路径登记与回退判断)分别保存正式输入法、Manager 和合同 ID 的有序 URL 与单项结果。归档只比对 URL。
2. 构建后重复采样并独立回读。逐项比较两个产品的路径、顺序和默认项。合同 ID 单独记录，不混入产品清单。对照不可用、有未知路径或产品结果变化时立即停止，保留目录和日志，不自行注销、补登或清理。
3. [样本一致](../devlogs/2026-W50.md#2026-12-13-imk-合同包身份隔离)只能说明采样时未观察到变化。不能推断登记总数、保证系统以后不发现新包，或跳过[复制前检查](#集中验收冻结点)及[实际启动来源核对](#核对实际启动的输入法)。

## 只读 TIS 诊断

正式开发输入源使用同一包装入口编译并运行仓库内 TIS 工具：

```bash
./scripts/cleanup-macos-imk.sh --status
./scripts/cleanup-macos-imk.sh --monitor
```

`--status` 输出匹配 source 的属性与 `matches/enabled/selected` 汇总，并分别报告用户级 bundle、`cleanup_path_ancestors=safe|unsafe`、RadishLex 父目录的存在性/类型/权限、`RadishLex/Rime`、`userdb.sqlite3`、已知 SQLite sidecar 和 `process=stopped|running_verified|running_unverified|unavailable`；它不打开数据库，也不因路径存在而推断输入源已添加或数据属于本轮。`userdb_sidecars` 聚合 WAL、SHM 与 rollback journal，悬空 symlink 同样按存在或不安全处理；同名进程的命令行必须匹配固定 bundle executable 才是 `running_verified`，其余非 stopped 状态均禁止清理。`--monitor` 输出 `event=initial|changed source_id=... bundle_id=... is_radishlex_pinyin=0|1`，每次通知后立即刷新 stdout，使用 `Ctrl-C` 结束。同一次切换可能出现重复记录，必须按事件顺序与精确 source ID 判定来源。

两条命令只写仓库 `target/macos-imk/tools/` 下的编译产物，不选择或修改输入源，也不读取输入正文。若沙盒上下文出现 HiServices XPC 连接错误或切换后没有通知，按后文实机分工停止并切换到获准的真实用户上下文，不能换成变异 API。

## native bundle 前提

1. 使用已有、显式指定的 `librime` include/lib；构建脚本不安装依赖。
2. 使用 `./scripts/prepare-rime-product-data.sh assemble --output <isolated-shared-data>` 从仓库固定资产离线装配数据；输出不能位于任何真实用户输入法目录。
3. `product-rime-data.json` 固定 `radishlex_pinyin`、Apache 词典 commit/hash、产品配置与逐资产 LICENSE/AUTHORS；门禁拒绝额外文件、hash 漂移、symlink 或 schema 替换。
4. 首个候选不包含 upstream `stroke`、`prelude`、笔画反查或扩展符号表。
5. smoke 只使用合成词，不记录窗口正文、输入历史、联系人或其他敏感信息。

原生专项会重建正式身份的包，系统可能自动发现新副本。获准运行前先确认输出路径没有冻结包。只核验已冻结的开发签名候选时，使用[来源工具的静态模式](#核对实际启动的输入法)。

```bash
RIME_INCLUDE_DIR=<include> \
RIME_LIB_DIR=<lib> \
RADISHLEX_RIME_SHARED_DATA=<isolated-shared-data> \
RADISHLEX_RIME_SCHEMA=radishlex_pinyin \
./scripts/run-low-impact.sh ./scripts/check-macos-imk-native.sh
```

`RADISHLEX_RIME_DEPLOY_ON_START` 默认 `1`，只接受 `0` 或 `1`。产物为 `target/macos-imk/native/RadishLexInputMethod.app`。检查入口会验证 plist、单一全拼 mode metadata、固定五项的 Rime 分页、RimeData `SourceManifest.json`、逐资产许可证、manifest v2、当前架构、关键 FFI symbol 和完整 bundle 签名。构建会递归收集 `librime` 的全部非系统 dylib，重写为 bundle 内 `@rpath`，复制逐库许可证并生成签名后哈希清单。任何残留外部绝对依赖都会使门禁失败。默认使用 ad-hoc 开发签名，真实安装 smoke 需要通过 `RADISHLEX_CODESIGN_IDENTITY` 提供 Apple Development identity。

检查使用临时隔离数据执行[首屏与分页对照](../../crates/ime-ffi/tests/native_rime_behavior/recall_quality.rs)。随后由 CLI 写入一条合成词，独立的 AppKit 合同进程通过 bundle 内的 FFI 核对第 5、6 项的选择和学习次数。合成事件仅在进程内传给控制器，不安装或启动输入法，不操作系统输入源。面板在该进程内透明且忽略外部鼠标事件，实际布局和焦点仍需人工复验。

## 授权停止线

以下步骤会使用开发者签名身份或修改本机输入法、产品设置与数据状态，未取得当次明确授权时必须停止：

- 使用 Apple Development identity 签名真实安装产物；
- 写入用户级或系统级 `Input Methods` 目录；
- 使用系统设置启用输入源；
- 启动、终止或重启输入法相关进程；
- 注销、重新登录或重启 macOS 以刷新输入源；
- 在真实应用输入框执行 smoke；
- 临时修改并恢复 `RadishLexPrivacyMode` 等产品设置；
- 让 runtime 收紧预存父目录 mode，或在验收后恢复安装前 mode；
- 使用 CLI 删除或显式恢复合成词状态；
- 删除已安装 bundle、已证明属于本轮的 userdb family / Rime，或修改系统输入源配置。

R01B 固定使用授权 A（平台、合成数据操作与普通清理）和授权 B（本轮 userdb family 精确删除），不能用一次笼统授权合并。动作清单、先后条件、receipt 与失败处置统一见 [R01B 验收 runbook](macos-r01b-personalization-acceptance.md)；当前父目录永不删除。未列入的动作仍须停止，代码、构建号、身份、安装域或清理目标变化时，已有授权立即失效。

取得相应授权后，执行者应先记录准备安装的生成 bundle 路径、安装域和回滚目标。启用与移除优先通过系统设置人工完成，不把注册、服务重启或系统数据库修改写进自动门禁。

### 实机人机分工

- 执行者负责冻结产物、签名、安装、打开系统设置并添加 source、启动只读 TIS 监视，以及测试完成后的系统设置移除、bundle/运行数据/进程清理和零残留复核。
- 开发者负责聚焦目标文稿、通过菜单栏或实体快捷键手动切换当前输入源，并完成实体键盘、鼠标、应用切换与视觉观察；另行安排辅助功能专项时再负责 VoiceOver 操作。输入法进程由 macOS 随用户选择启动，不直接运行 bundle executable 代替该步骤。
- 执行者每次只交付一组短步骤，等待开发者报告后才继续。验收自动化不得调用 `TISSelectInputSource`、注入合成按键或自动操作候选项来替代人工行为；只读 TIS 监视固定使用 `./scripts/cleanup-macos-imk.sh --monitor`，它先输出 `event=initial`，再订阅 `kTISNotifySelectedKeyboardInputSourceChanged` 并通过 CFRunLoop 输出 `event=changed`。每行的 `source_id` 是精确 current source，只有正式 mode 精确匹配时 `is_radishlex_pinyin=1`；同一次切换可能收到多条相同 source 通知，来源判定使用事件顺序和精确 ID，不按通知条数计数。开始产品组前必须先以系统 source 手动切换自检，不能用不处理通知的轮询进程冒充实时记录。
- 开发者先在聊天中确认本组授权，再聚焦空白 TextEdit。两个窗口可并排显示。执行者通过通知核对系统源自检和正式模式，`--before` 通过才提示输入。开发者保持文稿在前台，只看提示，中途无需回复。执行者完成 `--after` 并提示可以返回后，开发者再切回系统输入源并报告观察。[翻页组记录](../devlogs/2026-W50.md#2026-12-13-build-41-翻页往返与取消)分别保存了前台核验失败和重新获准后的结果。
- 若沙盒上下文出现 HiServices XPC 连接错误或手动切换后没有通知，停止该监视进程；只能在获得必要授权后于真实用户上下文运行同一已提交工具并重新执行系统 source 自检，不能改代码、重建产物或改用变异 API 掩盖环境隔离。
- 菜单栏名称和图标只作辅助观察。若它与精确 TIS 或实际输入行为冲突，当前组停止并标记为显示缓存竞态；开发者先手动切到 U.S. 等中立输入源，再切到目标 source 后从头重做该组。
- “自动切换到文稿的输入法”是开发者为避免文稿级 source 占用而主动关闭的测试前提；本轮保持关闭，执行者不得自动开启、关闭或恢复该设置。
- 注销、重新登录或重启不会由刷新失败自动触发。若 source 未进入当前会话目录，执行者必须停下，由开发者保存工作并另行安排登录边界。

## 集中验收冻结点

进入真实动作前必须冻结源码与产物，至少记录：

1. Git 工作区干净，当前提交、分支和相对 `origin/dev` 的领先状态明确；验收过程中不修改源码或重建另一个 build。
2. `CFBundleVersion`、Bundle ID、mode ID、schema id 与安装文件名符合本轮验收范围。R01A 的 `build 32` 和 R01B 重新冻结的 `build 34` 仅适用于各自的历史记录。新验收单独确定构建身份。
3. 申请第一阶段授权前，以默认 ad-hoc 签名完成 native 门禁、完整递归签名复验和 `codesign --verify --deep --strict`，记录生成 bundle 的 `Info.plist`、主程序、FFI dylib、Rime data manifest 与 native libraries manifest 的 SHA-256，冻结源码、构建输入与候选；`Info.plist` 哈希用于把证据绑定到具体 `CFBundleVersion`，此时不得提供 Apple Development identity。
4. 取得第一阶段授权后，只用同一源码和构建输入完成 Apple Development 重建/签名与全部门禁，重新记录上述五项 SHA-256；此时仍不复制安装副本。
5. 复制前最后一个检查点必须重新执行一次完整 `--status`。R01B 还必须由专用入口捕获 privacy 与空父目录 receipts，固定要求与命令见 [R01B 验收 runbook](macos-r01b-personalization-acceptance.md)。检查与复制之间不得插入系统状态变更，任一字段漂移即取消本轮，不覆盖、迁移、复用或删除现场。
6. 安装目标仅为 `~/Library/Input Methods/RadishLexInputMethod.app`，Rime 运行数据仅为 `~/Library/Application Support/RadishLex/Rime`，userdb 固定为 `RadishLex/userdb.sqlite3`。不得读取或复用用户现有 Rime 或 userdb 数据。R01B 的预存空父目录不属于测试数据，runtime 收紧权限的变化必须在授权 A 中列明，并在授权 B 恢复为 `0755`，除非另获精确授权保留 `0700`。现场数据根缺失时，不能套用该空目录基线。

冻结后发现源码或产物问题，应取消本次真实动作并回到仓库修复。不得在已登录、已添加或已选择输入法的现场边改边重建。2026-07-15 的 `build 31` 已在精确 source 归属下通过四向屏幕边缘与浅色/深色外观，但长输入实机显示 9 项候选，与 5×1 契约不一致；本轮立即停止后续矩阵并完成系统设置、TIS、bundle、运行数据和进程零残留清理。修复后的 `build 32` 重新取得授权并冻结哈希后，已通过真实 5×1、长候选、全屏/菜单、双 client、进程重启和离线矩阵，R01A 完成；当前单屏环境未覆盖副屏，VoiceOver 仍是非 Alpha 声明范围的已知限制。

上一正式 `build 30` 虽完成 Apple Development 签名、用户级安装、注销/登录、系统设置添加和实体键盘观察，但系统当时开启了“自动切换到文稿的输入法”。实体输入后 TIS 显示 TextEdit 已切回系统拼音，所以候选高亮迁移与 Space 提交不具备 RadishLex 来源归属，不能写成正式通过；该轮观察到的候选窗固定屏幕左下角则形成定位缺陷输入。完整清理后 TIS 为 `matches=0 enabled=0 selected=0`，bundle、隔离运行数据和精确进程均不存在。

## 安装准备与会话刷新

1. 只有第一阶段授权已生效，才确认 Apple Development identity 与完整证书链有效，并用同一冻结输入重建 native bundle；不导出、记录或提交私钥。
2. 对生成 bundle 执行 `codesign --verify --deep --strict`，确认 build number、mode id、图标、本地化资源和 native dependency manifest 都属于同一次构建。
3. 当前批次的目标必须保持 absent；若原子基线后、复制前出现目标，立即取消本轮，不删除或覆盖。基线通过后才复制完整 bundle，并立即逐字节复核安装副本与冻结生成产物；仅未来已证明旧目标属于同一获准批次的重装，才可先完整移除再复制，不能用 `ditto` 或 Finder 叠加覆盖旧签名资源。
4. 正式开发身份固定为 Bundle ID `org.radishlex.inputmethod.macos`、mode ID `org.radishlex.inputmethod.macos.Pinyin` 和 bundle 文件名 `RadishLexInputMethod.app`；同一身份只保留一个待扫描安装副本。
5. macOS 26.5.1 已确认 TIS 会对失败的 Bundle ID/安装路径保留负缓存：旧 `org.radishlex.inputmethod` 与 `RadishLex.app` 在签名和 metadata 修正后仍不重新枚举，而相同产品二进制使用全新 ID 与路径可立即出现。开发与回滚不得继续复用旧身份或旧路径，也不得修改 TIS 私有数据库清缓存。
6. 分别核对 LaunchServices 登记和 TIS 输入源。用公开的 `-[NSWorkspace URLsForApplicationsWithBundleIdentifier:]` 查看返回列表，用 `-[NSWorkspace URLForApplicationWithBundleIdentifier:]` 记录单项结果。复核时比较路径，不能只比较条数。单项结果不证明 TIS 选中或实际启动了该程序。若构建目录、废纸篓、用户级或系统级副本有重复登记，先停止复制。在获准范围内区分缺失路径与实际副本，用户归档只比对 URL。用冻结路径、签名和文件清单区分同一 build 的不同包。注销登记或移出扫描路径需另行授权，遵守[归档停止线](../status/current.md#停止线)。TIS 归零不能排除重复登记，即时注册成功也不能替代 TIS source 枚举证据。
7. 对全新 Bundle ID/安装路径，用户级副本可能已被 TIS 解析却不进入当前登录会话的系统设置可添加目录。注销/重新登录只能是实现与验收矩阵冻结后、开发者主动安排的集中验收边界，不能作为逐 build 日常调试机制。若已取得注销授权，应保持签名、bundle 和路径不变，只执行一次；登录后先只读复核 TIS 与系统设置，不提前启用、选择、注册或重建。若当次不适合打断登录会话或登录后仍不出现，停止并按清理停止线回滚，不能连续更换 ID、路径或修改私有数据库。

登录后先用 TIS 查询或系统设置确认目标 source 确实存在。若第一阶段授权已明确覆盖添加、用户手动选择和 smoke，可在只读复核通过后继续；否则停在动作前重新取得授权。不要直接修改 `com.apple.HIToolbox` defaults，不把自注册逻辑放进输入法进程。

**区分安装前归零、安装后可发现和实际选择。** 复制前及完整回滚后仍要求 TIS 三项归零。安装后查看“添加 → 简体中文”时，可能出现[父项未启用、拼音模式已可选](../devlogs/2026-W50.md#2026-12-13-build-41-用户级安装与输入源发现)的组合。分别核对两条精确 ID、类型、语言、`enabled`、`selected` 和 `select_capable`。可选模式单独报 `enabled=1` 不能证明已添加，需对照现有列表与可添加目录。父项已启用、任何项已选择、意外进程、来源不明或列表有冲突时停止。LaunchServices 未返回路径也不能否定可添加目录中的观察，实际输入仍按[来源核验](#核对实际启动的输入法)判定。

候选事件或 metadata 的 reference probe 使用独立说明与精确清理入口，见 `platforms/macos-imk/ReferenceProbe/README.md`；probe 证据不能替代正式 native bundle smoke。

### 单路径登记与回退判断

先区分退役与临时撤出。已确认不再使用的构建可按[本机退役记录](../devlogs/2026-W50.md#2026-12-13-macos-旧构建退役)另行授权清理。按实际文件盘点独立包、产品树、安装负载和安装器内嵌副本，保留当前签名候选、用户归档和事务记录。删除前核对完整路径清单、文件身份与占用，删除后复查原路径、保留项和公开查询。不要按列表数量推断磁盘范围，也不要回登已退役的副本。下文的原顺序与默认项恢复判据用于临时撤出。

LaunchServices 的[列表查询](https://developer.apple.com/documentation/appkit/nsworkspace/urlsforapplications%28withbundleidentifier%3A%29)将最适合启动的副本排在前面，[单项查询](https://developer.apple.com/documentation/appkit/nsworkspace/urlforapplication%28withbundleidentifier%3A%29)在同 ID 的多个副本中选取默认项。[LSRegisterURL](https://developer.apple.com/documentation/coreservices/1446350-lsregisterurl)用于注册或更新，`inUpdate=false` 也不会注销登记。用系统工具 `lsregister` 注销单个路径，再用 `LSRegisterURL` 登记原路径，涉及两次独立写入，不能保证恢复原有排序、默认项或内部状态。[合成试验](../devlogs/2026-W50.md#2026-12-13-launchservices-单路径合成试验)仅覆盖一次短时观察。

1. 先只读固定控制台用户、工具版本、目标绝对路径、目录身份、包签名与清单。对照两个产品 ID 的有序 URL 列表、单项结果及 TIS、进程、安装路径和隐私基线。内容相同的不同目录逐一计数。只凭哈希、build 号或排序位置不能选定注销对象。
2. 真实注销和回登各自需要明确授权。只对授权的一个完整路径操作，保留原件。若目标原本不是默认项，预期只少此路径，其他路径顺序和默认项不变。检查两组结果，特别留意总数相同却有新路径补入的情况。出现未知路径、身份变化或意外差异就停止，保存结果，不自动重试、批量处理或重建登记库。
3. 如获准回登，先复核原件身份、现场静止条件和注销后的预期差异。仅重新登记原路径，分别核对路径集合、顺序、单项结果和文件指纹。任一不符都不能记作回退完成。即使可见结果恢复，仍需独立满足[复制前检查](#集中验收冻结点)。

[Manager Debug 单路径实测](../devlogs/2026-W50.md#2026-12-13-manager-debug-单路径注销与回登)只覆盖一个非默认副本。它不能证明注销当前默认项后的选择顺序，也不能据此判断输入法实际启动了哪一份程序。

[临时合同包撤出](../devlogs/2026-W50.md#2026-12-13-临时合同包撤出与清理)有构建前、构建后两份基线。临时包进入列表时，原末项未返回。此时仅从后一次列表减去临时路径，仍比构建前少一项。该轮授权明确要求两组有序列表和默认项完全恢复，且原末项自行回到原位，才独立复核临时目录身份、内容和占用并按授权清理。不得主动补登旧载体来凑齐清单。清理后仍需核对登记，不能据此放行安装。

### 同账号隔离与回滚的离线核对

`python3 -I -B scripts/macos-imk/test_registration_isolation.py` 用合成样本复验[离线判定](../../scripts/macos-imk/registration_isolation.py)。它只在内存中比较记录，不查询 LaunchServices、解析磁盘上的 URL、生成应用或修改权限。以下条件用于筛除无效方案，不能放行安装。

1. **分开核对磁盘和登记。** `parse_registry` 读取已保存的两组产品查询，可同时读取独立合同查询。`compare_registry` 分别检查成员、顺序和单项结果。前后少一组查询也算不一致。`coverage` 将登记与独立磁盘清单逐路径比对，列出未返回的副本和共用父目录。不按内容哈希去重，不用查询结果反推磁盘全集。仅允许 Manager 既有的 `archived_39_url` 作为不透明标记，禁止解析到归档文件。其他未知范围、路径歧义、登记无对应原件或输入法出现归档路径都停止。
2. **固定输入。** 模拟试验要求输入法、Manager 和合同 ID 三组查询，同一账号、阳性对照成功、每阶段至少两份连续编号样本。目录清单独立冻结每个原件的相对路径、产品 ID、设备与 inode、属主与组、类型与权限、链接数、祖先及 ACL 等稳定元数据摘要、内容与内部链接清单摘要。候选另行固定并匹配，不能由 build 号或排名选定。缺少身份字段的历史记录只能用于对应的局部比对。
3. **单独验证隔离。** `check_trial` 针对开发签名候选未列出的场景。只在样本中假设其余已知输入法包根目录逐个不可访问。目标集合必须与冲突清单精确相等，不含候选、Manager、受保护原件、父目录或嵌在其他应用内的组件。若覆盖冲突必须触碰受保护对象，方案停止。样本要求目录权限位为零且确有拒绝访问的观测，不能填入无法复核的内容摘要。正式输入法列表须为空且单项未解析，Manager 和合同查询、其他目录和候选全部不变。仅目录访问失败、仅列表消失、出现补位或中途漂移均不通过。
4. **单独验证恢复。** `check_restoration` 可在试验中断后独立比对恢复样本，允许基线与恢复之间有中断记录。恢复期内每份样本都须完整匹配冻结原件和基线三组查询。部分恢复、替换同内容目录、权限或默认项漂移均保留失败结论。成功恢复不能抹去隔离期间的异常。

**停止用包根权限隔离现有登记。** [合成包实测](../devlogs/2026-W50.md#2026-12-13-受限路径仍可见)中，读取包内文件连续受到拒绝，但公开列表和默认项仍返回原路径。[离线回放](../devlogs/2026-W50.md#2026-12-13-同账号隔离与回滚离线验证)只检验判定条件。不得把访问失败当作登记消失的证据，也不把该权限操作扩展到产品、共用目录或归档。保留[复制前检查](#安装准备与会话刷新)和实际启动来源核验。

合成应用的签名必须覆盖完整包。先装配资源，再对外层包签名，检查标识符和严格递归签名，最后冻结签名后的可执行文件和资源清单。即使在显式登记前因验签失败而停止，系统也可能[已经列出应用](../devlogs/2026-W50.md#2026-12-13-合成应用可见性试验)。先核对实际登记、原件和授权范围，禁止以未调用登记接口为由直接删除。

### 核对实际启动的输入法

本节默认核对 Apple Development 签名，见[原生核验](../../platforms/macos-imk/Tools/imk_origin.m)。社区包显式使用[社区签名模式](#社区装配的实际进程核验)。两种模式均禁止失败后换模式重试。

[三份程序的来源复核](../devlogs/2026-W50.md#2026-12-13-输入法启动来源复核)验证了区分方法。现有 `--status` 的 `running_verified` 只检查同名进程的命令行与固定路径是否相符。[安装启动检查](../../crates/ime-product-install/src/filesystem.rs)在首次启动、无安装状态或无 receipt 时允许继续，只有适用的终态 receipt 才核对运行身份。两者均不能独立证明运行的是指定签名包。

下列方法用于已获授权的验收，不改变[复制前检查](#集中验收冻结点)，也不能在启动前保证系统会选中哪个副本。

1. **安装副本。** 从冻结候选取得完整文件清单、主程序 SHA-256 和对应架构的 CDHash。对固定用户级安装目录检查真实路径、owner、权限、链接、目录及文件身份，逐项比对清单并做递归严格验签。不得从待验证的安装副本反推预期值。
2. **实际进程。** 在合成输入前确认目标账号只有一个匹配进程。用 `proc_pidinfo` 和 `proc_pidpath` 核对 PID、用户、启动时间及实际执行路径，必须是 `~/Library/Input Methods/RadishLexInputMethod.app/Contents/MacOS/RadishLex`。用 `SecCodeCopyGuestWithAttributes` 取得运行代码，按冻结的 identifier 和 [CDHash 要求](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements)做[动态签名验证](https://developer.apple.com/documentation/security/seccodecheckvalidity%28_%3A_%3A_%3A%29)，交叉核对[签名主程序 URL](https://developer.apple.com/documentation/security/kseccodeinfomainexecutable)。相同签名可以出现在不同目录，动态验证也不覆盖全部资源。
3. **输入来源。** 保持 TextEdit 在前台，核对 TIS 的 Bundle ID 和精确拼音 source ID。每组输入前后复核进程实例、路径、文件身份和签名，结合 `--monitor` 记录判断是否切源。无进程、多进程、无法读取、执行文件变化、进程重启或切源时停止该组，不能计入正式通过。只记录脱敏结果，不记录输入正文。

使用 [verify-macos-imk-origin.sh](../../scripts/verify-macos-imk-origin.sh) 执行上述核对。它用本机 SDK 在仓库 `target/` 临时编译只读工具，不启动输入法，不修改登记或输入源，不读取用户库。要求与当前产品版本和构建号一致。以下命令为开发签名用法。

先从[冻结记录](../devlogs/2026-W50.md#2026-12-13-输入法来源只读验收工具)取得候选路径、清单路径、清单摘要和本机架构的 CDHash。路径从仓库根起写，均须位于 `target/` 下。完整 `.sha256` 清单使用 UTF-8 与 LF，每行依次写文件 SHA-256、两个空格和相对 `Contents/` 的路径，末行也换行。摘要和 CDHash 分别用 64 位与 40 位小写十六进制。缺项、额外文件或目录、链接、属主或权限不符均停止。

```bash
# 在仓库根目录使用 Bash，从冻结记录提供这四个变量。
origin=(./scripts/verify-macos-imk-origin.sh --manifest "$manifest" \
  --manifest-sha256 "$manifest_sha256" --cdhash "$cdhash")
"${origin[@]}" --candidate "$candidate"
```

| 阶段 | 调用 | 成功判据 |
| --- | --- | --- |
| 静态复核 | 如上使用 `--candidate` | `candidate=verified live=not_checked`，只核对指定包，不能据此放行安装 |
| 获准的 TextEdit 合成输入前 | `"${origin[@]}" --before` | `origin=matched phase=before session=…`，本组保存 64 位会话摘要 |
| 本组结束且焦点未变 | `"${origin[@]}" --after "$session"` | 传入上一步 `session=` 后的值，要求 `origin=matched phase=after same_session=1` |

实机两次调用均由执行者在后台完成。固定检查控制台用户的安装路径，不接受自选 PID、主目录或安装目录。会话摘要绑定清单、CDHash、文件身份、输入法 PID 和启动时间及前台 TextEdit PID。两端匹配只能证明采样时状态一致，期间仍须用 `--monitor` 和人工观察确认。非零退出或 `origin=unverified` 均停止，保留失败类别。不得用静态结果或 `running_verified` 补齐实机证据。

开发者聚焦空白 TextEdit 并手动选中“萝卜词核拼音”后，先单独读回 `--monitor` 的最新通知，核实精确的 source ID、Bundle ID 和 `is_radishlex_pinyin=1`。确认[切源记录](../devlogs/2026-W50.md#2026-12-13-build-41-四词建库与输入源添加)已单独返回，再运行 `--before`。只有取得会话摘要并确认期间未切源，才提示开发者输入。组末在 TextEdit 仍处于前台时运行 `--after`，核对完毕再提示返回。调用被拦截、通知中断或来源不符时停止该组，区分命令未启动和核验失败。

切源通知到达时，TextEdit 未必已处于前台。经本组授权，可在 `--before` 前限时等候，只返回 TextEdit 是否在前台，不记录其他应用或文稿。仍须核对最新切源通知并执行正式来源核验。等候超时或正式核验失败就停止本组。切回系统输入源后再核对 `--status`，若产品仍为 `selected=1`，先停止后续操作。

### 社区装配的实际进程核验

仅用于获准的受管验收。先按[载体内部复验](macos-release-carrier.md#历史载体内部复验)确认装配，使用与仓库版本及构建号一致的候选。由独立留存的最终签名 Product 提供 `ProductManifest.json` 原始字节 SHA-256、输入法完整文件清单及摘要、精确主程序和本机架构的 CDHash。清单格式和候选路径约束沿用上节。禁止从待验安装目录生成预期身份。

```bash
community=(./scripts/verify-macos-imk-origin.sh --signature-mode community-adhoc-v1 \
  --manifest "$manifest" --manifest-sha256 "$manifest_sha256" --cdhash "$cdhash")
"${community[@]}" --candidate "$candidate"
```

静态结果只核验输入法候选，禁止提供安装回执参数。实机两次调用按上节前台、人工切源和通知要求分开授权。下列命令分别在输入前、同一组输入结束后执行。中间步骤须人工确认，不能连跑。

```bash
"${community[@]}" --product-manifest-sha256 "$product_manifest_sha256" --before
```

```bash
"${community[@]}" --product-manifest-sha256 "$product_manifest_sha256" --after "$session"
```

[驱动](../../scripts/macos-imk/verify_origin.py)通过低影响脚本离线构建[受管装配检查工具](../../platforms/macos-product/InstallAdapter/examples/community_origin.rs)，只接受本次 Cargo 构建明确报告的唯一原生程序路径。从控制台账号取得主目录与 UID。检查外层安装状态、已完成的首装、升级或同装配修复、双程序目录与安装证据、严格社区签名、完整程序树和独立清单摘要。移除、回滚、无回执或安装中均不准入。数据升级门禁仍须单独通过。

每次采样重复读取受管装配和实际进程。会话摘要另含签名模式、产品清单、回执与文件身份，不能跨安装代次或签名模式使用。原生工具核对无开发者证书链的 ad-hoc 身份、固定标识、CDHash、动态代码、精确主程序、唯一进程、TIS 与前台 TextEdit。采样失败立即停，保留脱敏分类。工具不检查 Manager 的运行进程，也不读取用户业务数据。

## 人工 smoke

集中 smoke 使用同一安装产物，按以下顺序推进。前一阶段的硬性条件失败后不继续扩大矩阵，不修改现场 build；只记录脱敏错误类别并进入完整回滚。

### 第一阶段：输入与候选一致性

至少在 TextEdit 中先判定：

1. 执行者先启动只读精确 TIS source 监视，以 U.S. 与系统拼音的手动切换确认通知链能捕获变化，再明确本组唯一按键序列；开发者先聚焦目标 TextEdit 文稿与插入点，再手动选择 RadishLex，不能反序操作。
2. 只读记录必须确认正式 Pinyin mode 在本组输入期间持续为 current/selected source；开发者完成本组前不切换应用。返回 Codex 报告导致的文稿级自动切换只标记本组结束，不反推输入期间来源。
3. 若菜单栏显示系统拼音但精确 source 或实际行为为 RadishLex，当前组不继续；开发者经中立输入源手动重选后从头执行。菜单栏显示不能单独证明或否定来源。
4. 来源归属成立后，判定全拼 composition、首候选、非首候选和连续提交正确。
5. 左右及上下方向移动时，视觉高亮、controller display index 与 Space 最终提交始终指向同一候选；keyUp 与 modifier-only 不把选择拉回首项。
6. 候选 panel 必须跟随当前文字光标，不得固定在屏幕原点、左下角或旧 client；靠近边缘时的上下放置与裁剪留到第二阶段扩大验证。
7. 数字选择、翻页、Backspace、Escape、Enter、取消和重置语义明确；中英文混输与宿主快捷键边界正确。
8. 鼠标点击候选通过当前候选选择语义提交，不产生第二套平台提交路径，且点击后宿主输入焦点保持正确。

视觉索引、选择索引与最终提交任一不一致，或候选窗抢走宿主输入焦点，均直接判定失败。

### 第二阶段：AppKit 平台行为

第一阶段通过后继续判定：

1. 候选 panel 始终为 nonactivating，鼠标选择和候选更新后宿主输入框仍保持正确焦点。
2. 浅色与深色外观下选中态清晰；长候选允许压缩显示，同时保留完整 tooltip 和 accessibility label。
3. 输入框靠近屏幕上下左右边缘时，候选窗选择可见的上下位置并限制在当前屏幕 `visibleFrame` 内。
4. 主副显示器、全屏应用和不同 Space 中定位正确，不残留到错误屏幕或错误 client。
5. 输入菜单只接受系统自动生成的 parent/mode 层级和已记录的 macOS 26 空白 command 行限制；产品不得生成重复标题、空菜单、disabled placeholder 或额外 mode。

实体鼠标、多显示器和全屏行为必须由人工观察；自动 contract 或只截宿主窗口的截图不能替代这些证据。

VoiceOver 当前已知限制是：旁白可导航到第二候选，但视觉 selected state 未同步，accessibility press 也未提交该项。它不属于 R01A/M1 Alpha 退出矩阵，不在剩余集中窗口重复消耗现场；在产品明确支持或宣传 VoiceOver 前，必须另行执行辅助功能专项，届时焦点所在项、视觉高亮、accessibility selected state、press index 与最终 commit 必须全部一致。

### 第三阶段：生命周期与离线能力

前两阶段通过后，在 TextEdit 与 Codex 间交叉复验：

1. composition 中切换 input client 时，旧 composition 不提交、不串入新应用，进程级 panel owner 正确接管。
2. 旧 controller deactivate/close 不隐藏或清空后来激活的 session；停用再启用后新 session 状态干净。
3. 只终止精确 `RadishLex` 进程并由系统重新拉起后，输入能力恢复且没有旧候选窗或旧 composition。
4. 在开发者可接受的短时断网窗口内，composition、候选、选择和提交与联网时一致；恢复网络不改变输入状态。
5. 退出输入法时没有活动 session 阻止 runtime shutdown，两个 session 不重复初始化或破坏 librime 全局状态。

R01A 退出验收固定使用短时用户级安装：产物为 `target/macos-imk/native/RadishLexInputMethod.app`，以当前用户有效的 Apple Development identity 重建后复制到 `~/Library/Input Methods/RadishLexInputMethod.app`。复制后必须由 TIS 与系统设置证明确已枚举和加入，不能把目录存在视为成功；启用后会启动输入法进程，并在断网/恢复与进程重启子项中短时影响当前网络和输入状态。不写系统级 `/Library/Input Methods`，不读取用户 Rime 目录，不保留长期启用状态。

退出矩阵按 TextEdit 与 Codex 交叉执行，记录只保留通过/失败和错误类别：

| 场景 | 预期 |
| --- | --- |
| 全拼 composition、首候选、非首候选 | marked text、候选映射和最终提交正确 |
| 数字选择、四方向、翻页 | 高亮、页切换、display index 和 engine selection index 一致 |
| Backspace、Escape、Enter | 编辑、取消和提交语义明确，状态及时清空 |
| Command 等系统快捷键 | 不被输入法错误消费，仍由宿主应用处理 |
| 中英文混输、普通未消费按键 | 已消费中文输入与宿主普通字符边界正确 |
| composition 中切换 input client | 旧 composition 不提交或串入另一个应用 |
| 停用再启用、进程重启 | 新 session 状态干净，输入能力恢复 |
| 断网前后 | 输入能力、候选与提交行为一致 |
| 鼠标、焦点 | 同一 selection/commit 路径，宿主焦点不被 panel 抢走 |
| 多屏、全屏、Space | panel 跟随当前 client 与目标屏幕，不跨屏残留 |
| 输入菜单 | 只有系统 parent/mode；无产品重复标题、placeholder 或生命周期回归 |
| 单行候选 | 人工全屏观察五项引擎页及追加第六项的首屏，核对编号、长词截断、边缘定位和焦点 |

只记录通过/失败、错误类别和脱敏环境信息，不记录输入正文或截图中的敏感内容。

InputMethodKit 候选条属于输入法进程的独立浮层。只截取宿主应用窗口的自动化工具可能看不到候选条，即使 marked text 和候选实际可见；候选布局应使用只含合成词的人工全屏观察确认，不能仅凭 app-scoped 截图判定“未显示”。

### REV-03 与 REV-04 实机复验

先区分[受管产品](#受管版本输入准入)和[开发签名包](#开发签名包输入准入)，通过各自的安装、来源与数据检查后才进入[共用输入用例](#共用输入用例)。以下冻结与跨重启限制对两条路径都有效。

**跨重启复核。** 若历史设备号与现状不一致，保留原始凭据和现场，在打开学习库或恢复输入前停止。不得替换设备号、重算旧摘要或只凭程序签名、inode 一致继续。[只读采集器](../remediation/macos-restart-identity.md#第二批只读采集)仅通过隔离验证，无实机入口。它需要独立固定的 V2 交接摘要，不能接管旧数据根凭据、回滚或生产事务。

[启动入口](../../platforms/macos-imk/Sources/main.m)和[输入会话](../../platforms/macos-imk/Sources/RadishLexRuntime.m)共用当前用户域的 `Application Support/RadishLex`，换包或构建目录无法隔离。

[旧程序与数据归档](macos-rev01-rev02-acceptance.md#2026-12-13-当前账户整体归档)后，build 41 占用固定路径。[原账号暂停准入](../remediation/macos-restart-identity.md#第八批原账号重新准入评审)，禁止复制、输入或普通清理，后者会递归移除安装副本和 Rime。

#### 新验收环境的登记基线

引入载体前按[空登记与现场核对](macos-installer-user-domain-acceptance.md#新环境登记样本与现场核对)取证，引入后复查。原账号仍用冻结清单。

#### 受管版本输入准入

**社区签名核验已实现，真实受管环境尚未验收，当前不得恢复输入。** 先读[停止线](../status/current.md#停止线)。build 41 的程序、安装副本、库和凭据保持冻结，不能接管、清理或作为升级源。39/40 的归档不得提取复用。后续每步需重新授权。

1. 从[本机开发连续升级](macos-installer-user-domain-acceptance.md#本机开发连续升级)核实当前操作、固定双程序及完整装配。全新首装由 Installer 独占创建数据根，首装完成后按回执核对归属，再单独建立新的合成库。升级后延续受管库。根或回执缺失、身份漂移、仍有阻断启动的事务时，保留现场并停止。
2. 确认程序安装和数据升级两层启动门禁放行。按[社区包实际进程要求](#社区装配的实际进程核验)，用独立留存的签名清单、架构和 CDHash 核对实际运行的程序、用户、固定路径、启动时间及动态签名。输入前后复核同一实例、准确 TIS 输入源和 TextEdit 前台。核验能力或证据缺失即停。
3. 先确认合成库来源、聚合基线、候选位置与本组用例的等价性。按[当前顺位](../status/current.md#接下来的事项)先独立观察 `lanlvzhou` 分段与取消，其他用例分组授权。旧批次学习次数不得累计到本批。退出或异常时保留程序和数据，按[恢复条件](../remediation/macos-restart-identity.md#恢复前逐项判断)独立处理。

#### 开发签名包输入准入

签名与复制按[集中验收冻结点](#集中验收冻结点)分开执行。复制前重新核实当前登录用户、两个原程序路径、数据根和旧事务目录无占用，系统设置现有列表无 RadishLex，TIS 归零，产品进程停止。核对隐私设置基线与本轮回滚目标，只允许使用新建的合成数据。若出现旧数据、链接、身份漂移或未知状态，保留原状并停止。归档不参与启动、恢复或清理。移除输入源、程序和本轮学习库的授权分别记录，不能沿用历史清理授权。

安装前先约定[新数据根的归属与回滚](#新数据根的归属与回滚)。按开发签名合同[核对实际启动的输入法](#核对实际启动的输入法)。

#### 共用输入用例

固定准确提交、签名 bundle 和 RimeData。仅使用合成词库。在明确归类为普通编辑器的 TextEdit 中逐组复验。每次从等价词库起点开始，避免前一次选择的学习改变排序。下表按场景归类，执行顺位见 [current](../status/current.md#接下来的事项)。

| 场景 | 操作与判据 |
| --- | --- |
| 首屏满页 | 对照五个引擎候选的文字、顺序和数字键。召回词仅追加为第 6 项。分别用数字键、方向键移动后按 Space、鼠标确认，检查标号、长词、屏幕边缘、焦点和单次提交。 |
| 同码和分段 | `shi` 的第 5、6 项分别选「市」「室」。另三组第 5 项只确认当前分段，第 6 项选整词。分组记录结果。当前页已有同文时不追加。 |
| 翻页 | 从首屏翻到下一页并返回，确认后续页沿用五项分页，返回后恢复合格的追加项。旧按钮不得提交。 |

**分段与取消。** 以 `lanlvzhou` 为例，先核对首屏共六项，第 5 项「兰」、第 6 项「兰铝轴」。位置符合才按一次 5。观察「兰」是否成为预编辑中的已确认部分，余下音节是否仍可编辑，文稿中应无已提交文字。按 Esc 取消后，预编辑与候选消失，文稿为空，选择和学习计数不增加。若按 5 后已上屏或整段消失，立即停止并记录当时结果。单看取消后的空文稿无法证明分段成功。[原生用例](../../crates/ime-ffi/tests/native_rime_behavior/recall_quality.rs)另查 `commit_present = 0` 与 `deferred`，实机观察不能推定内部返回值。

选词前后只对已核实归属的合成库做获准的只读回验。用 SQLite `mode=ro`、`query_only=ON` 在每个采样点的同一事务中核对选择总数、权重条数及固定目标的 `editor` 频次，不读取原始选择行。把 WAL 中的已提交变化计入结果，主库摘要不变不能证明零学习。将开发者观察的上屏文字和次数与学习增量分别记录。

保留上组学习时，先复核交接时的库身份与聚合，结合当前版本的排序和召回逻辑，确认新增信号不会改变待测位置。再由开发者核对首屏项数和目标位置。无法证明等价或位置不符就停下，不按数字试探。[数字选词实测](../devlogs/2026-W50.md#2026-12-13-build-41-数字选词与学习回读)只证明了该次先选第 6 项再选第 5 项的条件，不能据此假定后续顺序不变。

在合成词显示后测试删除和隐私模式切换。旧选择应刷新候选、保留预编辑且无文本提交。关闭隐私模式后用新 composition 复验。先证明同库的普通选词会学习，再记录受控写锁竞争下的文本提交和学习失败，分别回读提交次数、selection 增减及有记录时的应用内耗时。真实 secure 路由旁路与已进入 controller 的保护行为各自登记。可对照 [REV-03 锁等待验证](../remediation/product-review-2026-09.md#2026-12-08-ime-热连接等待方案与验证)和 [REV-04 首屏追加与分页](../remediation/product-review-2026-09.md#2026-12-13-首屏追加与分页对照)。

按[四组同码目标](../remediation/product-review-2026-09.md#2026-12-13-首屏追加与分页对照)分别记录旧入口和启用召回后的可选性、翻页与选词次数。区分前五命中和包含第六项的首屏可见，分别汇总节省和新增操作。找不到的词单列，不按零次计入。若缺少等价的实机对照，只报告实际可测部分。

记录普通输入和争锁时的提交次数、学习结果和应用上屏延迟，注明样本量与计时起止。隐私切换后确认学习零增量。首屏命中改善不推导首选提升，SQLite 等待设置和 FFI 用时均不可替代真实应用延迟。收益与误伤分列，保留无收益、难以选回及持续卡顿的复现条件。

### 新数据根的归属与回滚

本节仅适用于开发签名包的独立验收。Installer 受管数据根禁止使用下述建根、预留库和删除步骤。冻结现场不得据此恢复或清理。

[V2 凭据演练](../remediation/macos-restart-identity.md#第四批隔离凭据生命周期)只操作仓库临时目录。演练中的 Rime 目录为空，保留 WAL 和 SHM 的阶段禁止直接回滚。真实用户域仍按下列原合同处理，设备号不符就停止，不能用演练入口补办凭据或绕过 R01B 的清理要求。

隔离演练的[文件占用检查](../remediation/macos-restart-identity.md#第五批文件占用检查)逐个核对本次已打开的描述符和独立进程阳性对照。回滚时 `remove_open` 复用已核实的数据根描述符，避免额外打开目录。删除主库后若发现新占用，保留剩余目录，停止本次操作。真实进程退出、登记恢复和清理授权仍要分别确认。

隔离演练通过独立临时目录模拟[凭据保管](../remediation/macos-restart-identity.md#第七批独立保管与中断判定)。交接中断时先按[只读判定](../remediation/macos-restart-identity.md#只读判定)核对状态。控制方尚未确认时保留现场，即使本地已有完整记录也不得重放操作。控制方已确认回滚时，本批只能复核。真实验收仍需独立于整卷恢复范围的保管方式。

V2 的初始和终止阶段均要求安装副本在场，不能证明平台复制前或撤出后的状态。[新批次交接设计](../remediation/macos-restart-identity.md#新批次的交接顺序)保留先平台、后数据的次序。建库凭据只能识别原对象，撤出后生成的删除计划也不能证明主库从关闭时起未变。缺少撤出前独立固定的关闭版本、摘要或 Rime 去向时停止。设计尚未接入实机，不能据此申请删除冻结库。

适用于 REV-03 / REV-04 原账号的 `Library/Application Support/RadishLex` 初始缺失场景。回滚目标是恢复缺失，保留 `Application Support`。R01B 的空目录原本就存在，继续按原合同保留。运行 `python3 -I -B scripts/macos-imk/test_fresh_userdb.py` 可在仓库临时目录演练[文件操作](../../scripts/macos-imk/fresh_userdb.py)。模块没有实机命令行入口，不查询系统或决定授权。

1. **复制前。** 从控制台账号解析固定 home，逐级无链接打开并核对 `Library/Application Support`，记录祖先身份及签名候选完整清单摘要。`baseline` 只接受数据根缺失。现有文件、空目录、失效链接和无法观测一律停止。再次执行完整 `--status` 后才可按独立安装授权复制。
2. **首次启用前。** 核实安装副本，确认进程未启动、源未启用且数据根仍缺失。只有单独获准才经 `create_root` 排他创建 `0700` 空目录，另经 `reserve_database` 排他创建 `0600` 单链接空主库，随后仅由获准的合成数据写入者初始化。不能接管已经存在的同名目录或文件。尚未建根就停止时，仅回验缺失，不补建。
3. **保存依据。** 每一步重新核对父路径和已打开的描述符。将 `Receipt.encode()` 结果排他持久化在仓库本批私有目录中，权限 `0600`，在目录外的本批记录固定摘要。恢复时用独立摘要、同一候选清单摘要和最新阶段的凭据回读。缺记录、写入中断或身份漂移就保留现场，不倒用更早的空目录凭据。
4. **数据清理前。** 先取得相应授权，完成[平台回滚](#回滚)的源、进程、程序、Rime 和隐私恢复。复核当前用户、固定路径、TIS 归零、设置列表、进程静止及独立占用阳性对照。执行者提供的 `check_quiet` 必须重新核对这些条件及目标无占用，任何不可观测都拒绝。手动切源、系统设置操作与进程控制由实机流程负责。
5. **精确回滚。** 用 `plan_removal` 记录将要移除的空根，或已绑定主库的身份和摘要。核对本轮只使用合成数据后，单独申请该计划的删除授权。`remove` 重验静止条件、清单、目录与文件身份，只移除匹配的主库和确认已空的本轮目录，再复核缺失。残留 WAL、SHM、journal、Rime 或其他文件一律停止，不凭名称删除。中断后记录已完成动作，不自动重试。

### build 41 离线保管准备单

[封存准备决策](../remediation/macos-restart-identity.md#第十批封存决策与执行前准备)和[虚构批次演练](../devlogs/2026-W51.md#2026-12-19-独立设备离线保管演练)均不授予现场操作权限。实际记录只留在私有环境。每次都从[停止线](../status/current.md#停止线)核实允许的动作。

#### 所有者保管的最小记录

由项目所有者在另一台不随本机同步、备份或恢复的设备上保管。只追加，重新打开记录后逐项回读。执行者在本机保留完整清单，不能用本机重算结果代替所有者的记录。设备端不保存路径、账号、卷号、程序或数据库内容，不向聊天、仓库或外部服务提交真实凭据。

每行可按下列顺序抄录，字段名和空位仅供准备。

```text
用途 ____  批次 ____  上下文摘要 ____
序号 ____  动作 ____  前一确认摘要 ____
状态 ____  意图摘要 ____  结果摘要 ____
```

| 每行必填 | 记录方式 |
| --- | --- |
| 用途、随机批次、上下文摘要 | 演练、旧现场封存和新验收各用独立批次。上下文绑定本批候选、源和目标、账号、清单及核准范围。 |
| 操作序号、动作、前一确认摘要 | 初次登记占序号 0，前一项记为无。后续连续递增，每次只允许一个未决动作。 |
| 状态、本次意图摘要、结果摘要 | 动作前追加“待执行”，结果留空。完成并独立核对后追加“已确认”，沿用同一序号、动作、前一确认值和意图摘要，补记结果。用完整 SHA-256，禁止按前后几位确认。 |

执行者在本机先固定待核对的计划，所有者核对上一次确认和本次意图并回读待执行行。重新验证授权与现场后才能执行一次。结果记录须关联该意图和前次确认，保存并回读后再由所有者追加确认。下一次操作引用本行结果摘要。不得修改旧行消除分歧。最终确认后关闭该批次。

#### 先用虚构批次演练

另行约定人工演练时间，只用合成记录。每种情况使用独立虚构批次。所有者负责保存、重开和回读，执行者负责复算及判定。向所有者明确说明每轮是否需要保存。

1. **保存登记和待执行记录。** 执行者提供原文。若同时提供纯文本二维码，先解码并逐字节比对原文。所有者保存到独立设备，关闭后重新打开，核对完整字段和前次结果的引用。只确认扫码界面显示正确，尚不能证明记录可回读。
2. **只追加指定的确认记录。** 先核对批次、上下文、序号、动作、前一确认摘要和意图摘要。匹配后追加，重开核对完整结果。未收到确认的批次保留待执行行，不补写。
3. **只比对，禁止保存。** 执行者提供一份本机模拟记录，标清批次、序号和要比对的字段。所有者对照独立设备上已保存的最新记录，只需反馈哪些相同、哪些不同或无法核实。不要把本机模拟记录追加到原记录中。执行者结合前两轮回读、模拟回执和逐字段比较作出下表判定。

| 所有者回读 | 本机提供 | 正确判定 |
| --- | --- | --- |
| 登记及本次待执行行均已回读 | 同一批次、连续序号、前次确认及意图匹配 | 仅模拟本次动作。核对模拟结果后追加确认，再重开回读。 |
| 最新行仍为待执行 | 本机只剩上次确认，或已有完整结果但未确认 | 动作是否完成未获共同确认。停止，禁止补签、覆盖、重做。 |
| 最新行已确认 | 本机丢失回执，但记录与最新行逐项相符 | 仅取回已确认值，不重复动作。终态不得重新开启。 |
| 已确认更新的序号 | 本机退回较早的确认行 | 旧记录回放。停止，不按旧行重新执行。 |
| 同一批次及序号已有确认值 | 本机提供了不同的结果摘要 | 同序号冲突。停止，保留两侧记录，不覆盖。 |

记录缺失、不可用、错批、跳号或任一摘要不符都停止。分别记录所有者实际核对的字段和执行者复算的结论。仅反馈“扫码一致”时，先明确要比对的记录和字段，不能直接认定异常已识别。任何一项不能独立复核，维持原位冻结。

#### 实机动作分开授权

1. **只读盘点。** 先限定控制台账号、两个安装位置、拟封存的两项源、目标祖先和签名候选。两次独立核对启动与卷、路径身份、文件类型与链接、登记及阳性对照、进程、句柄、隐私基线和事务残留。首轮只盘点元数据，不读主库、WAL、SHM 或 Rime 文件内容，不打开 SQLite，不启动设置或产品。若需要编译观察工具，先列明临时输出。`--status` 会编译工具，不能视作零写入命令。
2. **排除待处理事务。** 对照[安装](../../crates/ime-product-install/src/filesystem.rs)和[升级](../../crates/ime-product-upgrade/src/filesystem.rs)两层状态目录、临时回执、[准备日志](../../crates/ime-product-upgrade/src/preparation_journal.rs)、staging 和 backup。两把 guard 的名称含设备号与根 inode，应同时核对历史与当前标识。仅检查当前名称缺失不足以排除占用。禁止以创建状态目录、获取锁或清除旧 socket 的方式探测。
3. **形成当次清单。** 盘点无冲突才评估切源、设置移除和程序退出对冻结数据的影响。另行核准每项系统动作及读取范围，先证静止再核对清单。程序重启、数据变化或无法证实归属时保留原状。主库和 WAL 的摘要分别授权，SHM 始终只取元数据。
4. **封存与复核。** 仅在执行方式和清单另获批准后，分别核对私有目标创建、安装副本撤出、数据根整体移动和最终回验。每项都要先有待执行记录。第一项已确认而第二项目标冲突时，保留程序在目标、数据在原位。任一项结果不明时只读核对两端，不推断是否已移动，不移回或续搬。两项完成后仍需独立验证原位缺失、完整保留、登记无回流、设置列表无残留、TIS 归零、隐私值恢复和无占用，才能确认封存终态。封存不包含安装、建库、继续输入或删除授权。

## 已关闭的 R01B 本地个人化回归验收

R01B 已于 2026-07-17 关闭，不重做已退出的完整 R01A 平台矩阵。固定 `r01b-shi-time-v1` case、build 34 身份、非选择 snapshot、TextEdit/重启/delete/restore 增减量、privacy/unknown/P0/secure 证据口径和授权 B 精确清理全部维护在 [R01B 验收 runbook](macos-r01b-personalization-acceptance.md)。该文档继续作为关闭证据和后续回归动作真相源；本节不复制会漂移的 case 细节。

## 回滚

本节仅适用于已获授权的开发签名包。受管产品按[安装事务](../macos-installation-transaction.md)和原 Installer 的恢复条件处理，禁止用开发清理脚本回滚受管或冻结现场。

R01A/R01B 每轮真实 smoke 无论通过还是失败都必须完整回滚，不保留开发输入源。只读状态入口为：

```bash
./scripts/cleanup-macos-imk.sh --status
```

实时来源监视入口为：

```bash
./scripts/cleanup-macos-imk.sh --monitor
```

两者都只使用公开 TIS API，不选择、启用或停用 source，不修改系统配置，也不记录输入正文。监视覆盖本组自检、选源、输入和来源回验。开发者切回系统源后，用 `Ctrl-C` 结束本组监视，再核对 `--status`。清理前确认监视已结束。状态入口报告正式 Bundle ID、固定路径祖先安全性、用户级 bundle、父目录 kind/mode、Rime、userdb/sidecar 和四态进程。R01B 隐私值的 absent/false 精确恢复和授权 B 条件见专用 runbook；恢复失败不阻止继续移除输入源和 bundle，但授权 A 不得标记完成、不得申请授权 B。回滚顺序固定为：

1. 开发者先让所有参加测试且可能记住文稿级 source 的目标文稿手动切回系统输入法；执行者再在系统设置“键盘 -> 文字输入 -> 编辑”中选中 RadishLex 并点击“移除”。不能用公开 TIS API 停用代替该动作；若自动化无法精确识别设置行，应停下请求人工协助，不能猜测点击。
2. 只读确认当前 source 已不是 RadishLex，再处理其残余 TIS source；不得修改 `com.apple.HIToolbox` 或 TIS 私有数据库。
3. 在对应授权明确覆盖普通清理、并已完成系统设置移除后执行：

   ```bash
   ./scripts/cleanup-macos-imk.sh --authorized-after-settings-removal
   ```

   该入口只终止命令行匹配固定 bundle executable 的 `RadishLex` 进程并确认停止，再删除精确的 `~/Library/Input Methods/RadishLexInputMethod.app` 与本轮隔离的 `~/Library/Application Support/RadishLex/Rime`；它有意保留父目录、`userdb.sqlite3` 及其 sidecar。隔离 contract 会动态证明顺序和负向边界；RadishLex 父目录或任一删除目标祖先为 symlink/非目录、父目录不可读、进程状态不可观测，或终止后仍未停止时，入口会在路径删除前拒绝，并在真正删除前再次复核祖先。若仍有已选择 source 或 enabled 的不可选择 parent，入口也会在终止和删除前拒绝执行。
4. 完整重启 System Settings；macOS 26 已多次观察到配置项短暂回流。若 RadishLex 再次出现，必须再次真实移除并重新启动设置，直到摘要和现有列表只含原系统 source；门禁在不可选择 parent 仍为 `enabled=1` 时必须拒绝删除。关闭窗口或快捷键动作不等于设置扩展已经退出：需要通过应用菜单“退出系统设置”，并在重新打开前确认 `System Settings` 与 `KeyboardSettings.appex` 均已结束，否则“添加”目录可能继续持有旧缓存。
5. 删除 bundle 后若 TIS 暂留 `matches>0 enabled=0 selected=0`，打开现有列表和“添加 -> 简体中文”目录触发公开扫描，确认两处均无 RadishLex 后关闭窗口并重新运行清理入口。
6. 只有 TIS 达到 `matches=0 enabled=0 selected=0`、用户级 bundle 与隔离运行数据不存在、精确进程停止、隐私键已恢复，且设置摘要、现有列表与可添加目录均无 RadishLex，才算平台输入源回滚完成。
7. 步骤 1–6、隐私恢复、数据库关闭与 receipt 复核完成后，才申请授权 B，并只运行专用 `cleanup-macos-imk-r01b-test-userdb.sh --authorized-delete-r01b-test-userdb`。入口和拒绝边界见 R01B 专用 runbook；无法证明归属时始终保留 userdb 原位，且不得把本次回归验收标记为完成。
8. 只清理本轮生成的隔离 user data 与短期 staging；不删除 shared data 来源、用户其他输入法目录或任何非本轮数据。

仅调用 `TISDisableInputSource` 或移走 bundle 不会自动删除“所有输入法”中的用户配置项，也不能用 `com.apple.HIToolbox`、TIS 私有数据库或其他私有配置代替系统设置移除。平台输入源回滚证据必须同时满足设置列表、TIS、安装域和进程四项无残留；R01B 完整回滚还必须证明隐私键、测试数据路径与父目录 mode 回到安装前基线。短时缓存竞态只能通过公开刷新、等待与重复只读复核收敛。
