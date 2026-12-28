# macOS InputMethodKit 薄壳

本目录实现 M1 第一平台的 InputMethodKit 薄壳、R01B 本地个人化 runtime 接线、开发 bundle build、共享 macOS 本地数据回滚 helper 与不安装系统输入法的 contract smoke。它不包含 manager 产品 UI、同步、发布签名、公证或跨平台候选 UI，也不提供任何自动安装、注册或输入法服务重启动作。

## 结构

- `Sources/RadishLexBridge.*`：复制 Rust-owned key result、snapshot 与 candidate view，固定 owner-thread 和错误边界。
- `Sources/RadishLexInputController.*`：映射 `NSEvent`，更新 marked text，以唯一 display index 驱动候选视觉和 Rust selection。
- `Sources/RadishLexLearningContext.*`：按固定 Bundle ID 生成 sensitive/context-known/context-kind，不接触正文或 userdb。
- `Sources/RadishLexCandidatePanel.*`：进程级非激活 AppKit 候选面板，负责 owner 生命周期、焦点隔离、全局定位、多屏限制、鼠标/辅助功能 index 回调和原生视觉；不承载 engine 或候选排序。
- `Sources/RadishLexRuntime.*`：创建独立 Rime session；进程退出时先释放全部 session，再调用 `radishlex_rime_runtime_shutdown`。
- `Sources/main.m`：在创建 `IMKServer`、`NSApplication` 和 Rime runtime 前依次执行外层 install 与数据 upgrade startup gate；任一失败时不进入输入法事件循环。
- `../../packaging/rime/`：产品自有 `default.yaml`、`radishlex_pinyin` schema、固定 Apache 词典、来源锁与逐资产许可证；不读取或继承用户 Rime 配置。
- `../macos-product/UpgradeValidationHosts/`：嵌入 bundle 的升级验证助手，复用本 bundle 的 native Rime/RimeData，分别核对迁移候选与切换后的最终数据库。
- `build-bundle.sh`：构建 contract 或显式 native-rime 开发 bundle，不安装 bundle。
- `Tests/contract_smoke.m`：使用合成 demo engine 复验当前 ABI v9、完整按键映射、display/engine index、个人化/学习状态、Unicode cursor、候选选择结果和生命周期，不读取 Rime 目录。
- `Tests/candidate_panel_contract.m`：创建真实 AppKit panel/control，复验视觉与 accessibility selection、appearance、anchor fallback、owner 接管和完整隐藏。
- `Tests/input_controller_contract.m`：使用正式 controller、panel 和 Rust demo session，贯通方向 keyDown/keyUp、Space、鼠标、accessibility press、Enter、Escape、宿主快捷键和双 client 生命周期。
- `Tests/cleanup_user_install_contract.sh`：在隔离仓库、`HOME` 和工作目录中，以参数级命令 stub、双槽假 TIS 与假进程状态动态复验路径状态、清理前后 TIS 迁移和数据保留边界，不查询真实 TIS、不终止真实进程。
- `Tests/privacy_mode_contract.sh`、`Tests/r01b_test_userdb_cleanup_*_contract.sh` 与 `Tests/m2_manager_test_data_cleanup_*_contract.sh`：复验 privacy absent/false 精确恢复，以及 R01B/M2 两个固定数据 profile 的 receipt、文件白名单、关闭证明和失败恢复边界。
- `Tools/tis_source_status.m`：使用公开 TIS API 按精确 Bundle ID 查询 parent/mode 状态，或以通知和 CFRunLoop 实时输出精确 current source；不启用、停用或选择输入源。
- `Tools/imk_origin.m` 与 `Tools/imk_origin_main.m` 在独立进程核对签名、运行路径、进程实例、前台 TextEdit 和精确拼音模式，不链接进输入法。[来源工具](../../docs/runbooks/macos-inputmethodkit-development.md#核对实际启动的输入法)默认核对 Apple Development，受管验收显式选择[社区签名模式](../../docs/runbooks/macos-inputmethodkit-development.md#社区装配的实际进程核验)。两种模式失败后均不可自动切换。
- `Tools/ValidationHost/`：构建固定 unknown/P0 两个普通/secure 文本宿主；默认门禁只构建和检查，不启动 GUI。
- `cleanup-user-install.sh`：在系统设置已人工移除且取得授权后，清理正式开发 bundle、`Rime` 运行目录和精确进程，并要求 TIS 零残留；默认保留 `userdb.sqlite3`。
- `privacy-mode.sh`、`Tools/cleanup-test-userdb.sh` 与 `Tools/cleanup-manager-test-data.sh`：前者保存/恢复产品布尔键；后两者按 receipt 清理批次白名单数据（兼容入口见 `scripts/`），禁通用删除。
- `Tools/ReferenceProbe/`：隔离验证候选事件路由与单 mode metadata，不链接 Rime/FFI，不替代产品薄壳。

## 产品启动与升级验证

输入法 executable 在任何 `IMKServer`、`NSApplication`、Rime runtime、userdb 或业务对象创建之前先调用 ABI v9 `radishlex_product_install_startup_gate`，再调用数据 `radishlex_product_upgrade_startup_gate`。平台层只从用户域解析固定 `Application Support/RadishLex` 和 effective uid；外层运行身份由 FFI 从当前 executable 的固定 bundle 形成。

data root 不存在、两层状态目录/receipt 不存在，或两层 receipt 均处于允许启动的终态时才可继续。active guard、非终态或损坏 receipt、中断 artifact、未知对象、unsafe root/state、identity drift、completed remove、FFI 失败和未知 result 均返回非零，不能进入事件循环。门禁不创建目录、不 chmod、不删除 receipt/sidecar，也不打开 userdb；首次启动所需目录只能在两层门禁允许后由正常 runtime 创建。

bundle 内 `Contents/Helpers/RadishLexUpgradeValidationHost` 只供升级协调器执行。[参数解析](../macos-product/UpgradeValidationHosts/Sources/RLXUpgradeValidationSupport.m)只接受两种形式。无参数时读取 `.radishlex-upgrade-v1/migration-candidate.sqlite3`，`--post-switch` 读取最终路径的 `userdb.sqlite3`，不接受外部路径。两种模式均从自身只读 `Resources/RimeData` 和 schema 创建短生命周期隔离 Rime user data；锁定 YAML 的部署产物只写入该临时目录，不写回 bundle 或 Application Support。helper 随后以 privacy mode personalized runtime 读取固定合成候选信号，不选择、不提交、不学习；必须删除临时 Rime data，并证明受检数据库全字节不变且没有 WAL/SHM/journal，才能返回成功。

startup gate 是产品普通启动边界，validation helper 是协调器的候选验证边界，两者不能互相替代。完整平台宿主说明见 [macOS 产品升级宿主](../macos-product/README.md)，跨语言调用规则见 [FFI 平台调用契约](../../docs/runbooks/ffi-platform-call-contract.md)。

## 候选窗定位与选择

Rust snapshot 的 cursor 是允许落在 composition 末尾的插入位置，但 `attributesForCharacterIndex:lineHeightRectangle:` 接收 inline session 内的现存字符索引。正式 panel 因此先读取 client marked range：存在 marked text 时使用 `min(cursor, length - 1)`，没有 inline session 时使用 `0`。若该行矩形不可用，才以 marked range 的文档绝对末尾位置调用 `firstRectForCharacterRange:actualRange:`；两种 range 不能混用。

最终 panel frame 使用目标 `NSScreen.visibleFrame` 在锚点下方或上方放置并限制在屏幕内；contract 环境没有有效 screen frame 时围绕有效行矩形构造计算区域，不回退到 `(0,0)`。controller 使用同一 display index 表示高亮和选择。Space、数字键、鼠标和 accessibility selection 都将所见快照的代号及 display index 传回 Rust，由 Rust 执行引擎选择或本地召回词确认。

native 产品 session 通过当前 ABI v9 中兼容保留的 personalized Rime 构造入口持有独立 userdb connection；该入口最初由 ABI v5 引入，数据库固定为 `~/Library/Application Support/RadishLex/userdb.sqlite3`。Objective-C 只创建并收紧 `RadishLex` 父目录到 `0700`，SQLite migration、WAL、busy timeout、文件权限、排序、selection 事务和失败回退都由 Rust 负责。每个事件前平台只传 secure input、隐私模式、上下文可信度与粗粒度类别；当前 Alpha 只把 TextEdit 和 Codex 识别为允许学习的普通上下文，其他未知应用默认 engine-only，敏感应用与 secure input 同样不读取、不写入个人化数据。

当前分类把 TextEdit 映射为 `editor`、Codex 映射为 `code`；Passwords、Keychain Access、1Password 8/7 与固定 P0 验证宿主标记为敏感，其余应用（包括固定 unknown 验证宿主）映射为未知 `other`。身份取自每次事件/提交对应的 `IMKTextInput.bundleIdentifier`，不取最前台应用；接口缺失、nil/空值、非字符串或查询异常保持 unknown 禁读禁学，异常日志不含客户端身份或异常正文。隐私模式由输入法 `NSUserDefaults` 中的 `RadishLexPrivacyMode` 布尔值控制，缺省关闭；开启后仍可使用既有本地排序摘要，但不会记录当前 selection 或更新 user term/ranker weight。设置或客户端分类/secure 状态变化时，controller 刷新 Rust learning context 和候选 snapshot，仍将已发起的选择按原快照交给 Rust 核验。

`Tests/input_context_contract.m` 在隔离测试进程中替换前台查询，注入合成 IMK client 和记录调用的 demo bridge，覆盖客户端与前台不一致、缺失/无效/失败身份、五条提交路径、策略往返和更新失败。测试不读取真实前台身份、不发送系统按键或打开用户数据库；Rust 的禁学持久化与 composition 最严格策略另由 runtime/native 回归验证。该合同纳入 `./scripts/check-macos-imk.sh`，测试初始化和注入属性仅存在于 contract build。

`userdb.sqlite3` 不是临时 Rime 数据，卸载或普通开发清理不得删除。`--status` 分别报告 bundle、固定删除路径祖先安全性、RadishLex 父目录的存在性/类型/权限、Rime 目录、userdb、已知 SQLite sidecar 和进程；悬空 symlink 也视为存在或不安全，但这些 metadata 不自动证明数据归属。R01B 在复制前必须捕获 privacy 与空父目录 receipts；授权 A 完成普通清理和隐私恢复后，授权 B 才能通过专用 helper 精确删除本轮四个 SQLite 文件并恢复预存父目录 `0755`。当前父目录不得删除，完整 case、增减量和停止线见 `docs/runbooks/macos-r01b-personalization-acceptance.md`。

## R01B 辅助工具状态机

两个入口只接受固定动作，不接受调用方路径或额外参数，也不提供通用偏好设置或数据库清理能力：

```bash
./platforms/macos-imk/privacy-mode.sh --status
./platforms/macos-imk/privacy-mode.sh --capture-baseline
./platforms/macos-imk/privacy-mode.sh --authorized-enable
./platforms/macos-imk/privacy-mode.sh --authorized-restore

./platforms/macos-imk/Tools/cleanup-test-userdb.sh --capture-baseline
./platforms/macos-imk/Tools/cleanup-test-userdb.sh --authorized-delete-r01b-test-userdb
```

隐私工具固定操作输入法 domain `org.radishlex.inputmethod.macos` 的 CurrentUser/AnyHost `RadishLexPrivacyMode` 布尔键：

1. `--capture-baseline` 只接受键 absent 或显式 false，排他保存二者之一；true、非布尔值或既有不安全 receipt 均拒绝。
2. `--authorized-enable` 要求当前状态仍与 baseline 一致，写入 true 后立即读回；receipt 在偏好修改前已通过文件与目录 `fsync` 持久化。
3. `--authorized-restore` 只从 true 恢复原始 absent/false，读回确认后才持久删除 receipt；任何中途失败保留可复核状态和 receipt，下一次仍使用同一 restore 动作，不手工改 receipt。

test userdb 工具固定绑定 `~/Library/Application Support/RadishLex` 和 `userdb.sqlite3`、`-wal`、`-shm`、`-journal`：

1. `--capture-baseline` 要求完整清理状态、父目录已存在且 empty/`0755`，并记录父目录与 receipt 的设备号/inode/owner/mode；它不创建或删除数据库。
2. `--authorized-delete-r01b-test-userdb` 只能在授权 A 已完成、完整状态复核通过且 `lsof` 证明现有固定文件均未打开后执行。helper 只删除这四个精确名字，未知条目、symlink、sidecar-only、所有者/权限/身份漂移都失败关闭。
3. 删除中断时，receipt 允许在同一父目录身份下识别“主库及 sidecar”“已删空但仍为 `0700`”“已恢复空 `0755`”三类可重试状态；成功终态必须是空父目录 `0755` 且 receipt 已持久移除。不要以 `rm` 或手工改权限绕过状态机。

receipt 固定写入仓库 `target/macos-imk/r01b`，属于本机授权流程状态，不提交版本库。隐私临时变更属于授权 A；test userdb 精确删除属于单独授权 B。完整人工顺序见 [macOS R01B 个人化验收](../../docs/runbooks/macos-r01b-personalization-acceptance.md)。

## M2 manager 测试数据状态机

M2 入口同样不接受调用方路径或额外参数：

```bash
./scripts/cleanup-macos-m2-manager-test-data.sh --capture-baseline
./scripts/cleanup-macos-m2-manager-test-data.sh --authorized-delete-m2-manager-test-data
```

该 profile 固定绑定同一 Application Support 父目录，只允许 `userdb.sqlite3`、三个已知 sidecar、`manager-settings.json` 与 `manager-settings.json.tmp`；manager 进程启动即设置 `0077` umask，确保 settings 与临时文件从创建时就是私有文件。capture 要求 TIS、测试 bundle/Rime、输入法进程、manager 进程和目录均处于零基线；receipt 固定为 `target/macos-manager/m2/m2-manager-test-data-baseline.receipt`。delete 要求系统侧先回到零基线、manager 已停止、现有固定文件均由 `lsof` 证明关闭；helper 再复核 receipt/父目录身份、当前用户、`0600` 普通文件和精确白名单，成功后恢复父目录 empty/`0755`。长期 receipt 允许 macOS 跨登录后 parent 与 receipt 的 `st_dev` 成对变化，但只在旧记录中二者同设备、当前现场也同设备，且各自 inode、owner、mode、link、固定路径和白名单全部精确匹配时成立；任何单侧 device drift 继续失败关闭。最终删除属于独立授权，完整顺序见 [macOS M2 manager 产品验收](../../docs/runbooks/macos-m2-manager-product-acceptance.md)。

## 不安装验证

下列定向测试从仓库根运行，使用合成样本，不构建或启动输入法包。

| 验证目标 | 定向命令 |
| --- | --- |
| 合同身份、双语资源与已有输出保护 | `python3 -I -B scripts/macos-imk/test_contract_metadata.py` |
| 冻结清单、程序来源与会话核对 | `python3 -I -B scripts/macos-imk/test_verify_origin.py` |
| 登记顺序、磁盘覆盖与恢复样本的离线比较 | `python3 -I -B scripts/macos-imk/test_registration_isolation.py` |
| 临时目录中新数据根的独占创建、归属和回滚 | `python3 -I -B scripts/macos-imk/test_fresh_userdb.py` |

完整专项还按[验证手册](../../docs/runbooks/repository-validation.md)选取 `test_restart_*` 的跨重启身份、采集、隔离凭据、静止与保管用例。部分生命周期用例会操作临时合成 SQLite 库。真实卷探测、原生句柄查询、跨进程保管与产品建库测试均有各自边界，不随上表定向命令执行。

完整专项包含上述测试，须逐轮授权。涉及登记冲突时按[手册](../../docs/runbooks/macos-inputmethodkit-development.md#不安装输入法的合同验证)核对前后结果。

```bash
./scripts/run-low-impact.sh ./scripts/check-macos-imk.sh
```

该入口构建 `target/macos-imk/contract/RadishLexIMKContract.app`、包内升级验证助手和 unknown/P0 双验证 host。合同包只接受 ad-hoc 签名，使用独立 ID `org.radishlex.contract.imk` 与 `contract.demo`。主程序和助手均链接对应产品代码，实际入口直接返回 `EX_UNAVAILABLE`（69）。构建保留旧路径的产物。禁止安装合同包或用它证明真实输入。

专项运行 Objective-C wrapper、AppKit candidate panel、controller-to-commit、分类、privacy 与安全清理合同，检查独立身份、入口符号、动态库路径、签名和关键 FFI 符号。它不启动输入法或升级验证助手。contract-only initializer/inspection API 不进入 native 产品。

候选事件与单 mode metadata 的隔离 probe 使用独立入口：

```bash
./scripts/check-macos-imk-reference-probe.sh
```

该入口只构建并静态验证 `target/macos-imk/reference-probe-mode/RadishLexIMKModeReferenceProbe.app`，不会安装、注册、选择或启动输入法；完整停止线与清理顺序见 `Tools/ReferenceProbe/README.md`。

## native-rime 开发 bundle

native build 不查找用户已有输入法目录，也不下载 schema。仓库的 `packaging/rime/product-rime-data.json` 固定 Apache-2.0 词典来源 commit、hash、产品 schema、`default.yaml` 与逐资产许可证；`./scripts/prepare-rime-product-data.sh assemble` 只从这些 committed 输入离线装配。native 入口只接受与该锁完全一致的隔离 RimeData，确保 schema、许可证与 Rime 五项分页配置一致。

```bash
RIME_INCLUDE_DIR=<include> \
RIME_LIB_DIR=<lib> \
RADISHLEX_RIME_SHARED_DATA=<isolated-shared-data> \
RADISHLEX_RIME_SCHEMA=radishlex_pinyin \
./scripts/run-low-impact.sh ./scripts/check-macos-imk-native.sh
```

`RADISHLEX_RIME_DEPLOY_ON_START` 可显式设为 `0` 或 `1`，默认 `1`。构建产物位于 `target/macos-imk/native/RadishLexInputMethod.app`；bundle 保存 locked data、`SourceManifest.json`、`Licenses/` 与 RimeData manifest v2，并拒绝额外文件、hash 漂移和 symlink。native 门禁用隔离数据核对五项引擎页，再用 bundle 内 FFI 与合成 client 验证满页首屏的显式用户词追加为第六项。原五项的数字键与分页保持不变。native build 从显式 `RIME_LIB_DIR` 解析依赖，但运行产物会递归复制全部非系统 dylib 到 `Contents/Frameworks`、重写为 bundle 内 `@rpath`，并保存逐库许可证和签名后哈希清单；门禁拒绝残留外部绝对依赖。脚本对每个 dylib、主程序和完整 bundle 依次签名与严格复验，可通过 `RADISHLEX_CODESIGN_IDENTITY` 显式提供 Apple Development identity。

native bundle 固定正式 Bundle ID `org.radishlex.inputmethod.macos` 与单一 `org.radishlex.inputmethod.macos.Pinyin` 模式，包含简体中文 script/repertoire、图标、本地化标签和 `LSUIElement`。正式 bundle 文件名固定为 `RadishLexInputMethod.app`；开发期不再复用已被 macOS 26 TIS 负缓存的旧 ID 或 `RadishLex.app` 路径。两类门禁各自核对 mode ID，不能把带下划线的 `radishlex_pinyin` schema ID 用作 TIS mode ID。native 门禁还核对正式连接名，并拒绝两个程序含有合同包专用的 `RLXContractLinkedMain` 符号。开发构建脚本不启动或安装 bundle；普通用户分发由 M4 社区 ad-hoc Installer/DMG 承担，未来 Developer ID/公证必须使用新的 distribution identity 独立治理。

双 bundle 离线产品装配与 manifest 复验见 [macOS 产品装配 Runbook](../../docs/runbooks/macos-product-assembly.md)。安装、启用、真实应用输入和移除会修改本机状态，必须另行取得授权后按独立 runbook 执行。

## 只读状态、实时来源与清理

用 [verify-macos-imk-origin.sh](../../scripts/verify-macos-imk-origin.sh) 的 `--candidate` 核对冻结清单和开发签名包。实机获准后配合 `--monitor`，用 `--before` 和 `--after` 对照同一组合成输入两端的运行来源。参数和失败处理见[核对实际启动的输入法](../../docs/runbooks/macos-inputmethodkit-development.md#核对实际启动的输入法)。

正式开发输入源的入口为：

```bash
./scripts/cleanup-macos-imk.sh --status
./scripts/cleanup-macos-imk.sh --monitor
./scripts/stop-macos-imk-process.sh --authorized-stop-process
./scripts/cleanup-macos-imk.sh --authorized-after-settings-removal
```

`--status` 输出正式 bundle family 的 TIS source 属性与 `matches/enabled/selected` 汇总，并报告 `installed_bundle`、`cleanup_path_ancestors=safe|unsafe`、`application_support_parent`、父目录 kind/mode、`runtime_data`、`userdb`、`userdb_sidecars` 和 `process=stopped|running_verified|running_unverified|unavailable`。sidecar 聚合覆盖 WAL、SHM 与 rollback journal；输出只观察固定路径 metadata，不打开数据库、不记录目录条目名，也不推断测试所有权。授权清理在 RadishLex 父目录或从 `HOME` 到两个删除目标之间的祖先为 symlink/非目录、父目录不可读、同名进程不匹配固定 bundle executable，或进程状态不可观测时直接拒绝；只有 `running_verified` 才会先终止并确认停止，再次复核祖先安全后删除 bundle/Rime。`--monitor` 先输出 `event=initial`，随后在公开 selected-source 通知到达时输出 `event=changed` 与最新 current source；一次切换可能出现多条相同 source 记录，`is_radishlex_pinyin=1` 只表示精确匹配正式 Pinyin mode。两者不记录输入正文，监视以 `Ctrl-C` 结束。

进程停止入口只处理命令行精确匹配固定安装 executable 的进程，不查询 TIS 或删除路径；普通清理命令只能在系统设置已移除 RadishLex、当前输入源已切回系统输入法且本次授权明确覆盖时执行。这些入口不选择、启用或停用 source，不修改 `com.apple.HIToolbox` 或 TIS 私有数据库；通用构建/回滚见 `docs/runbooks/macos-inputmethodkit-development.md`，R01B 动作见专用验收 runbook。
