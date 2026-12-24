---
maintenance: frozen
---

# macOS REV-01 / REV-02 候选与验收

本文供维护者与实机验收者追溯 build 39/40 的隐私和 SQLite 修复候选、仓库验证及当时的实机矩阵。文中“当前”“待执行”和已获授权均限于所记历史批次。未完成的用例按[产品审阅](../remediation/product-review-2026-09.md)跟踪，不得据此重开原现场。新受管产品从[本机开发连续升级](macos-installer-user-domain-acceptance.md#本机开发连续升级)进入。

**2026-12-13 更新。** 原 39/40 产品、发布载体和独立恢复安装器已按授权[退役](../devlogs/2026-W50.md#2026-12-13-macos-旧构建退役)。下文的构建路径、签名和校验值仅供追溯。原账号的[七项归档](#2026-12-13-当前账户整体归档)保持封存，不从中提取程序或数据补回旧构建。

## 候选身份：2026-09-08

- 产品 `26.7.1 (39)`，产品源码提交 `5e9b0a8`，包含隐私修复 `40cd1bd` 与 SQLite 升级 `a03c69b`。包内 smoke 提交为 `1ec8859`；该测试和后续文档不进入本次产品二进制。
- 装配：`target/macos-product/26.7.1-39/`；最终本地载体：`target/macos-release/26.7.1-39/`，含 `Product/`、`InstallPayload/` 与 `RadishLex Installer.app`。
- 本机 native FFI 为 `arm64`，最低系统声明 macOS 13.0；不据 Manager 外壳的其他架构切片宣称 Intel 产品已验收。
- 构建工具：Rust 1.96.0、Xcode 26.6 / 17F113、Flutter 3.44.0 / Dart 3.12.0；librime 1.17.0。使用既有离线依赖，Cargo/pub 锁未变化；根 Rust 1.80 声明仍未验证，见 REV-06。
- `community-adhoc-v1`，未公证、未制作新 DMG、未发布。Installer 及双组件签名、双份 payload、ProductManifest、ReleaseIdentity、RimeData 与 native library manifest 均通过验证。
- `UpgradeSources` 为空，没有把历史 build 38 声明为升级源。此载体准备首次安装验收；不能用于直接证明或执行 build 38 → 39 升级。

以下 SHA-256 对应最终载体；完整 manifest 同时绑定其余资源、依赖与 helpers：

| 文件 | SHA-256 |
| --- | --- |
| `Product/ProductManifest.json` | `de1bf1ea937f742242975ad05a1d639e1d3899454e9acfb41eb28e089fe8362f` |
| Installer 内 `ReleaseIdentity.json` | `dfe8855fcaf4c7f15e27672bc01abfe982d173dd3c1e191febc3f503da2d3dde` |
| InputMethod FFI | `8a815ac6382c97d3f5f056fc8a3d19c8de967dc1f1af2a7cd7787cfd44f7b3cd` |
| Manager FFI | `791a76b345d4d9bd24201a138e7b5c535e1c0c25adca3601ccaf42ec8edd3d1f` |
| RimeData `SourceManifest.json` | `3a224aabcf0f7ca1e4c03042fd163a76b25a944bab88b652e412708be9c25583` |
| `radishlex_pinyin.schema.yaml` | `1b94cc5bd763b34dc86e782bdcfb46b9b14b1f8a9973af9e7864bd4754335bf1` |

双 FFI 均内嵌 SQLite 3.51.3 source id `2026-03-13 10:38:09 737ae4a34738ffa0c3ff7f9bb18df914dd1cad163f28fd6b6e114a344fe6d618`，未发现旧 3.46.0 source id，Mach-O 未链接系统 SQLite。这里是包内二进制静态身份核对；实际 SQLite 版本查询、WAL 和旧库回归见 [REV-02](../remediation/product-review-2026-09.md#rev-02sqlite-wal-reset-修复版本)，不把静态扫描表述为应用内 SQL 查询。

## 已完成的候选检查

| 检查 | 结果与边界 |
| --- | --- |
| 完整仓库门禁、macOS/Linux 版本元数据与冻结 L6 合同 | 通过；当前 build 39 被旧 L6 target 资格正确拒绝 |
| 双组件与 Installer 构建、签名、资源/依赖/载荷身份 | 通过；只构建和读回文件，未启动 app |
| 包内 InputMethod FFI：普通、隐私、unknown、secure、sensitive、隐私→普通、普通→隐私→普通 | 7 个独立合成进程通过；普通场景 1 条事件/词条，其余 0；commit 保留、候选页 5 项、无 Rime 自有 userdb、SQLite 完整性通过 |
| 包内 Manager FFI smoke | 合成临时库 smoke 通过；装配与最终载体的 FFI hash 相同，未调用真实 Keychain |
| Manager analyze / test | `--no-pub`：无问题、99 项测试通过 |
| 旧 build 38 与冻结输入 | 104 项文件树 mode/hash/link 一致；Cargo.lock、pubspec.lock、L6 pair 文件及旧 manifest hash 不变 |

本轮 C probe 直接链接最终 `Product/Components/RadishLexInputMethod.app` 中的 dylib，使用同包 RimeData。上下文由测试显式注入，只验证 FFI/runtime 行为；不证明 macOS secure input、应用识别或控制器路由已复验。分段、重启、旧 Rime 合成库及删除恢复的较宽 native 覆盖来自上一修复批，也不替代本候选实机矩阵。

可重复的包内隐私检查（只创建新的私有临时目录，失败也保留证据）：

```bash
python3 scripts/macos-imk/check_bundled_privacy.py \
  --product-root target/macos-release/26.7.1-39/Product
```

入口先校验 ProductManifest，编译 [C probe](../../platforms/macos-imk/Tests/bundled_privacy_smoke.c)，分别运行七个场景，再只读核对刚生成的合成 SQLite。它不重建产品，不接受真实 userdb 作为输入，也不操作系统输入源。结果目录中的 `result.json` 绑定产品 manifest、FFI 与 probe 源码 hash。

## 实机前置条件与停止条件

项目所有者已于 2026-09-09 授权并完成首次安装及 Manager 启动，结果见下方实机记录；原当日计划保留在[周志](../devlogs/2026-W37.md#2026-09-09明日事项)。下面的前置检查应在对应操作前重新满足，不能把历史空路径与静止观察当作当前仍成立。

1. 先重新只读盘点本机现有 `luobo` 账户：固定双 bundle 路径、现有 build、外层 receipt/guard、相关进程与输入源状态；不读取真实 P1 明文记录，也不从旧授权推断可停进程或覆盖安装。
2. 以[产品包边界](../macos-product-package-boundary.md)和[Installer 边界](../macos-installer-app-boundary.md)为准，确认安装资格。后续复验适用[当前重装条件](../macos-installation-transaction.md#首装与保留数据重装)。有效 completed remove 仅可在原装配、两份备份和空目标核验通过后重装。已有根缺回执时保留并阻断，不能靠删记录或忽略检查伪装为空基线。需要升级则另行准备经过资格验证的历史 source 载体。
3. 确定合格的验收账户与合成数据范围后，单独批准 Installer GUI、实际安装及双组件启动。固定目标为该用户的 `Applications/RadishLex Manager.app`、`Library/Input Methods/RadishLexInputMethod.app` 和 `Library/Application Support/RadishLex`；默认保留数据，禁止绕过 Installer 手工复制 app。
4. 系统设置、输入源切换、按键输入、退出/重启各按明确动作授权；任何自动点击或合成按键同样在此范围内。真实密码、联系人、证件等不得用作测试材料。
5. 安装后重新交叉核验 receipt 终态、双组件身份、固定路径与实际运行程序，再开始输入矩阵。发现身份漂移、事务未知、越界学习、commit 丢失或异常持久化，立即停止当前场景并保留现场，不自动 repair、retry 或 cleanup。

## 当前账户只读盘点：2026-09-08

- 当前 console 与进程用户均为 `luobo` / uid 501。固定双 bundle 不存在；沙盒外 TIS 状态为 `matches=0 enabled=0 selected=0`，精确产品进程查询无 InputMethod、Manager 或 Installer。
- Application Support 仍为当前用户 `0700` 目录，保留 Rime、SQLite、WAL/SHM 与 `.radishlex-install-v1/receipt.json`。仅读取路径元数据和安装 receipt，未打开数据库或读取 P1 正文。
- receipt 为 build 38 的 `remove_programs/completed`，operation `262d275f187ed2b46abd547527398ec1`，无记录的 failure 或 manual recovery 标记。receipt SHA-256 为 `d463175c3cf1ad0cbed0b7eb83d0724a28d5c65531b8c94b5ee67b0bbf6b97de`；这些字段不表示其当前身份校验已通过。
- receipt 的 data-root device id 为 `16777230`，实际目录为 `16777234`，已在沙盒外交叉确认；inode `18234715`、uid 501 与 `0700` 一致。安装核心要求完整 root identity 相等，当前差异不能静默忽略；本轮未启动 Installer 取得 driver snapshot，也未确定设备号变化原因。
- 本次盘点未把该保留数据现场作为新候选可写目标，未改写 receipt、删除旧库或执行安装。当时建议独立测试账户；项目所有者随后选择继续使用本机现有账户，当前方向以下节为准。
- 新证据根为 `/private/tmp/radishlex-build39-host-inventory-lgqvz4r8/`。`inventory.json` 保留初始沙盒观察；其中 TIS XPC 错误和 `process=unavailable` 不作为通过依据，沙盒外确认结果另存 `confirmed-observations.json`。冻结历史材料未补写。

## 本机保留式整理：2026-09-08

项目所有者明确倾向本机测试，并允许清理或整理之前的记录。本批据此准备把旧现场整体归档，保留原始数据库与证据，不创建宿主账户或虚拟机，也不调整生产安装器的身份比较规则。独立账户不是安装器的必要条件，之前的建议不再作为当前前置要求。

- 精确范围：当前用户 `Library/Application Support/RadishLex` 一项，以及 `Applications`、`Library/Input Methods` 下各八项 `.radishlex-install-<operation>`，共 17 个目录根、305857438 bytes 文件内容；目录只含已盘点的原数据、空事务目录或 build 35/37/38 的 `source-backup.app`。
- 八个 operation 为 `1f7d24f7f47e4aec432efe77d625251e`、`262d275f187ed2b46abd547527398ec1`、`412ec3c9c986e62e27d03ba4f2b1682d`、`63f3fb75783962623c0fe98c7d1173b8`、`7dcbddb367633069b365ef6662dd16c1`、`819d8d7f2f14b30fe4777271c216b8de`、`99696cf4e293c18313f10aa83bde0485`、`f88e9b979b32845bfdd9712e88157619`。命名或版本归属不替代完整历史事务资格；本批只保管原对象，不将其声明为新升级源。
- 目标为当前用户 `Library/Application Support/RadishLex-Archives/20260908-before-build39/original-home/`，保留各对象的原 home-relative 路径结构；归档父目录私有 `0700`。采用同文件系统 rename，保留文件内容、inode、mode 与内部相对 symlink，不永久删除、不重写 receipt、不单独移动 SQLite 主文件而遗漏 WAL/SHM。
- 准备材料为 `/private/tmp/radishlex-macos-history-archive-20260908/` 的 `archive.py`、`plan.json`、`prepare.log`；计划 SHA-256 为 `1b1bd39276f4a17fac662041bf2760aa1b3eb145cc89d060aea011cdfbb13c6a`。只读 prepare 绑定精确父目录身份、每个节点元数据/hash/link、已观察 receipt 与脚本 hash。
- 执行前再次核验全部树、输入源归零、产品进程停止、无打开句柄和 guard。目标碰撞、跨设备、未知条目、源漂移或检查不可用均停止；每个 rename 前后核验并持久记录 journal，中断保留部分归档，禁止自动重试或回滚。
- 执行状态：按上述计划取得精确系统写入授权后，17 项已全部归档，未执行安装。合成测试覆盖同设备 rename 保持内容/inode/mode/link、目标存在与源漂移时零 mutation、外部 symlink 拒绝；真实执行逐项记录于归档根的 `moves.jsonl`，`completed.json` 为 `archived`，永久删除数为 0。
- 独立读回确认原 17 项路径全部 absent，归档内 545 个节点的 device/inode/owner/group/mode/mtime、文件大小/hash 与内部链接一致；receipt 原 hash 保留。执行前后产品进程与打开句柄均为零，TIS 为 `0/0/0`；最后独立 `--status` 确认正式 data root、Rime、userdb/sidecars 和 InputMethod bundle 均 absent、进程 stopped。build 39 最终 ProductManifest 再次验证通过。

09-08 归档完成时形成了新的空安装路径；09-09 的 build 39 安装和 Manager 启动已创建新的测试数据根与空 userdb，未导入旧学习库。归档属于此前明确整理范围，build 38 候选制品、历史验收文档及 Linux 冻结资产不在移动范围。设备号变化的触发原因仍未证实，生产长期身份与重新挂载兼容问题另行评估。归档不是安装事务恢复或生产身份修复；不要把旧资料直接覆盖回新的运行目录，恢复/再利用必须另行确定范围并检查目标状态。

## 本机首次安装与 Manager 启动：2026-09-09

- 安装前在现有 `luobo` / uid 501 账户重新核验：ProductManifest、Installer 内外 payload 和 strict ad-hoc release identity 全部通过，候选摘要与上方冻结身份相同，历史升级源为空；正式双程序、数据/事务根和残留 operation 目录均 absent。输入源为 `0/0/0`，三个产品进程均未运行。沙盒内 TIS XPC 错误及进程查询不可用单独保留，使用沙盒外获准的只读查询确认，不将沙盒失败当作通过。
- 项目所有者明确授权启动本地 build 39 Installer、通过界面首次安装及静止确认、核验终态并启动 Manager。Installer 先显示 `begin_first_install`；首次确认后持久化 `prepared`，此时复核输入源为零、仅 Installer 运行，再确认推进。operation `514bd2af74b57ee131b66104b1333962` 到达 `first_install/completed`，无 failure 或 manual recovery；UI 随后投影为已安装后的 `begin_repair`，本轮未点击 repair/remove。
- 已安装 Manager 53 个节点、InputMethod 48 个节点均完成递归 xattr 只读检查，无 quarantine；双程序 ProductManifest/tree、ReleaseIdentity/strict ad-hoc 及版本 `26.7.1 (39)` 验证通过。新 data root 为 uid 501 / `0700`，device `16777234`、inode `32912651` 与 receipt 完全一致；外层 state 仅有 receipt，无残留 guard。安装完成、Manager 启动前无 userdb/settings/Rime。
- Manager 经固定 `Applications/RadishLex Manager.app` 启动，真实进程路径不在 App Translocation；界面进入空词库，显示 `local_only`、无可显示词条、无 deleted tombstone、导入历史零批次。结合普通启动路径在 Flutter 前强制执行两层 gate，此结果证明 Manager 启动门禁允许；没有采集或编造成功 gate 数值。启动后创建 uid 501 / `0600` 的 `userdb.sqlite3`，receipt 字节保持不变，未读取库正文或导入旧资料。
- 本批结束时 Installer 和 Manager 继续运行；InputMethod 进程未运行，尚未手动添加/选择输入源，也未执行输入、隐私、删除恢复、重启或旧合成库矩阵。本次不复验 DMG 下载/Gatekeeper，不关闭 REV-01/REV-02，不操作 Linux、旧归档、repair/retry/remove 或发布。
- 下一步由项目所有者手动在系统设置添加并选择 RadishLex，再以公开合成文本开始普通输入验收；AI 不程序化注册或切换输入源，按实际结果推进后续矩阵。

## 待执行实机矩阵

下表记录 2026-09-09 当时的覆盖与缺口。归档后不得在旧构建上补测或使用原授权。

首次安装与双端固定路径启动、普通 `shi → 时` 学习、全程隐私零学习及关闭隐私后目标词恢复学习已验证。恢复区间经项目所有者确认含其他输入，不作为单次全库精确增量用例；其余覆盖仍待执行。仅对本轮新建验收库记录必要计数/摘要；截图不得含真实输入历史。

| 场景 | 需要的实机证据 |
| --- | --- |
| 首次安装和固定路径启动 | 09-09：首次安装 completed、双 bundle 身份/无 quarantine、固定路径 Manager 和 InputMethod 正常启动；Manager UI 与真实输入路径分别证明前置 gate 允许，未采集成功 gate 数值 |
| 普通拼音、选候选、翻页与中英切换 | 09-09：TextEdit `shi → 时` 数字 2 选择、再次候选 1 空格提交及同库学习增量通过；翻页、产品内中英切换与重开仍待执行 |
| 隐私模式与 composition 中双向切换 | 09-09：全程隐私零学习通过；未提交 composition 隐私→普通观察到正确提交且零学习，但其普通对照被记入 `code` 上下文，整组暂停；普通→隐私及三段往返未执行 |
| secure input / 敏感应用 / unknown 路由 | 记录系统实际是否把事件交给 IME；系统绕过与控制器收到受限上下文分别判定，不用 C 注入结果填充实机通过 |
| 分段候选和自动 commit | 完整文本、分段归属与最严格隐私状态跨段保持，无隐私尾段补学习 |
| Manager 与输入法共享状态 | 同一合成库的条目、删除、显式恢复及候选变化一致；删除后重启/迟到选择不复活 |
| 正常退出与重启 | 新普通学习保留；隐私输入无新增事件或 Rime 学习库；不使用 kill 模拟正常退出 |
| 旧合成库打开、备份恢复 | 3.46/schema 9 合成 fixture 在独立目标继续学习、保留删除语义，恢复后完整性通过；禁止覆盖真实库或冻结证据 |
| 输入质量对照 | 固定合成词集记录候选与排序变化；未有独立新词召回的行为如实记录，不宣称 Rime 自有学习收益仍然存在 |

本候选准备不关闭 REV-01/REV-02，也不改变 Linux M5 系统操作顺位；Linux 新 pair 与新制品、真实平台回归、输入质量和 MSRV 仍需各自闭合。原 build 38、P04、M4 历史数据与 L6 冻结资产不得用作本批可写测试目标。

## 普通输入与同会话学习：2026-09-09

- 项目所有者手动添加并选择输入源后，只读状态为 `org.radishlex.inputmethod.macos.Pinyin` selected=1，TIS `matches/enabled/selected=2/2/1`；InputMethod 为固定安装路径 `running_verified`，运行数据与 sidecars 已存在。首次安装 receipt 仍为相同 operation 的 `completed`，data root 与 userdb 身份保持一致。
- 固定用例 `build39-textedit-shi-time-v1`：在 TextEdit 空白文稿输入 `shi`，第一次按实际候选数字 `2` 选择“时”；第二次“时”位于候选 `1`，按空格选择。两次候选编号、实际提交“时”和未感到卡顿均来自项目所有者人工反馈，不是自动抓取的候选/commit 或延迟测量。两轮反馈后只读 TIS 均为 selected=0；只证明检查时已切离 RadishLex，没有连续输入源监视证据。
- 第一轮前全库 user_terms/selection_events/ranker_weights 均为 `2`，不是空库；仅读取计数，不追溯两条既有记录正文。精确 `shi → 时` 身份当时无 term/ranker/tombstone。第一次之后三项总数均为 `3`，精确身份出现 `engine_selection/active` 词条和 `editor` frequency=1 的排序摘要。第二次之后总数为 `3/4/3`，精确 frequency=2，未产生重复词条/排序行。
- 三次只读快照均为 schema 9，deleted_terms、negative_feedback、import_batches 为零；Rime `*.userdb*` 条目计数为零。查询仅用 SQLite `mode=ro`、`query_only=ON` 和同一读事务读取聚合与固定合成身份，未调用可能维护权限/迁移的 CLI，也未读取 P1 行。
- 本组验证真实普通选词、学习持久化及同会话候选变化；没有 fresh-engine 独立排序对照、重启、压力延迟或广泛输入质量结论。本组结束时隐私键为 absent，后续设置与隐私用例见下节，不能据本组关闭 REV-01/REV-02。

## 隐私模式与恢复普通学习：2026-09-09

- 项目所有者先在 Manager 打开隐私开关，首轮只读前置检查仍为 `privacy_mode=absent`，设置文件不存在；未进行测试输入。CUA 观察到编辑草案的开关为开，保存按钮在下方，滚动后由项目所有者点击“保存草案”并反馈保存成功。此后沙盒外平台 API 和 `manager-settings.json` 均为 true。草案状态不代替系统生效；没有将最初的“已开启”解释为已验证成功，原前置观察与后续消歧分别保留。
- 完整 composition 隐私用例 `build39-textedit-private-shi-time-v1`：开启保存后，从新的 TextEdit `shi` composition 选择“时”一次，项目所有者反馈候选 1、提交“时”、未感到卡顿。前后平台隐私状态均为 true；term/selection/ranker 总数保持 `3/4/3`，全部六类聚合零增量，精确 `shi → 时` 的 term、频次 2、last-used/updated 时间戳及其余采集字段逐项不变，Rime `*.userdb*` 仍为零。此用例的正常提交与零学习通过。
- 项目所有者按步骤关闭隐私开关并保存，再开始新的 `shi → 时`；反馈候选 1、提交正确、未感到卡顿。事后平台与 Manager 持久设置均为 false，精确 `editor` frequency 从 2 增至 3；固定合成身份 selection 总数为 3，证明该身份恢复学习。
- 恢复区间的全库 term/selection/ranker 从 `3/4/3` 变为 `5/7/5`，即事件增 3 而非单次输入预期的 1。项目所有者随后确认关闭隐私后另有 RadishLex 输入，因此该区间包含其他输入；没有索取、读取或逐条映射其内容。保留目标词频次 2→3 的恢复学习结论，全库增量不作为单次精确用例，不再将该差异列作原因不明的阻塞，也不据此推断隐私阶段泄漏。
- 两次提交后只读 TIS 均为 `2/2/0`，InputMethod 固定路径继续运行，数据根、userdb 与 completed receipt 身份不变。仅查询聚合和固定合成身份，无 P1 行。隐私键从本轮最初 absent 经用户 GUI 保存变为 true，再变为显式 false；当前不是键 absent，也没有执行脚本式原值恢复。
- 本组尚不覆盖未提交 composition 中途切换策略、secure/sensitive/unknown、分段/自动 commit、重启或删除恢复。不能通过切到 Manager 后输入新 composition 冒充同一 composition 的策略往返；平台 deactivate 会取消未提交 composition，后续用例需要保持被测输入上下文。

## 未提交 composition 切换：2026-09-09 部分执行后暂停

切换应用可能触发 IMK deactivate 并取消 composition，因此本组需在同一 TextEdit 测试文稿保持焦点，通过后台隐私控制工具改变系统设置，并让下一次真实按键观察到新策略。仅点击 Manager 后重新输入不能替代此组。

| 场景 | 操作顺序 | 预期 |
| --- | --- | --- |
| 隐私 → 普通 | 隐私开启时键入 `shi` 保持未提交，后台恢复普通后选“时” | 正常提交，原 composition 零学习 |
| 普通 → 隐私 | 普通模式键入 `shi` 保持未提交，后台启用隐私后选“时” | 正常提交，原 composition 零学习 |
| 普通 → 隐私 → 普通 | 普通键入 `s`，启用隐私后键入 `h` 使 IME 观察限制，恢复普通后键入 `i` 并选“时” | 同一 composition 保留最严格策略，正常提交且零学习 |
| 新普通 composition | 各受限场景结束、隐私恢复为原 false 后，新输入 `shi` 并选“时” | 新选择可学习，事件及目标频次各增 1 |

项目所有者已批准的范围：只在新的空白 TextEdit 测试文稿用 CUA 发送上述合成按键并观察候选/commit；使用既有 `./scripts/manage-macos-imk-privacy-mode.sh` 的 `--capture-baseline`、`--authorized-enable`、`--authorized-restore`，各场景创建自己的临时基线，工具按身份恢复本组初值并消费本组基线记录；持久证据单独保留。输入源仍由项目所有者手动选择。每段读取实际设置、数据身份和聚合；出现焦点/输入源变化、composition 被取消、身份或设置漂移、额外输入、commit 不符或越界学习即暂停，不自动重试、清库或停止进程。正常结束恢复本组开始时的 false；异常只在恢复前提仍可验证时执行已批准恢复，否则保留状态并报告。

本次结果：

- 使用新建 TextEdit 文稿“未命名2”，项目所有者手动选择 RadishLex，执行前 TIS 为 `2/2/1`、固定路径 InputMethod 为 `running_verified`。先捕获显式 false 基线，再后台启用隐私。CUA 发送 `s h i` 后，TextEdit 可访问性和截图显示 marked `shi`，已安装输入法候选窗口显示首候选“时”。后台恢复 false 并消费基线后，marked text 与候选仍在，按空格得到“时”。
- 受限提交前后 term/selection/ranker 保持 `5/7/5`，六类聚合全部零变化；固定 `shi → 时` 的词条、`editor` frequency=3、时间戳及选择计数 3 完全不变，Rime `*.userdb*` 为零。保留该 composition 正常提交且零学习的窄观察；没有连续采样最前台应用，不能据此宣称 TextEdit 上下文路由全程正确。
- 接着新输入 `shi`，实际候选 1 仍为“时”，空格后文稿为“时时”。全库变为 `5/8/6`：只新增一条选择事件、没有新增词条，但固定合成身份新增 `code` frequency=1 的 ranker 行，原 `editor` frequency=3 不变，目标选择计数到 4。因此“普通新输入恢复一次学习”成立，预设的同一 `editor` 上下文对照不成立；原 `expected_aggregate_delta_matches=false` 证据保留，不调整预期来冒充通过。
- 发现上下文差异后立即停止后两组按键与设置操作。普通→隐私、普通→隐私→普通及各自普通对照均未开始。事后平台隐私键为 false，临时 `privacy-mode-baseline` 不存在，TIS 为 `2/2/1`、InputMethod 仍为 `running_verified`；数据根、数据库身份和 completed receipt 保持一致。测试文稿保留两次合成提交，未清库、重试或停止进程。

当时只读诊断发现，build 39 的 `updateLearningContextForClient:` 显式忽略 `sender`，使用 `NSWorkspace.frontmostApplication.bundleIdentifier`；[分类器](../../platforms/macos-imk/Sources/RadishLexLearningContext.m)中只有 `com.openai.codex` 映射到 `code`。这与自动输入送达 TextEdit、持久摘要却为 `code` 的差异一致；尚未确定前台变化时点、自动化激活机制或真实敏感应用的影响。不能把 AX 中的文本焦点等同于控制器读取到的最前台身份。

当时提出先修复输入客户端身份来源，项目所有者随后批准仓库修复与对应验证，结果见下节。新候选构建、安装或重新执行实机用例仍需明确后续动作，不原位修改 build 39。

## 客户端身份来源修复：2026-09-09

- 修复提交 `6a55782`：[控制器](../../platforms/macos-imk/Sources/RadishLexInputController.m)改为读取当前 `IMKTextInput.bundleIdentifier`，不依赖最前台应用。缺失接口、nil/空值、非字符串、未知身份或查询异常保持 unknown 禁读禁学；查询异常只记录固定错误类别。现有应用允许表、系统 secure input、隐私开关、Rust composition 最严格策略、FFI ABI 与数据库 schema 不变。
- [上下文合同](../../platforms/macos-imk/Tests/input_context_contract.m)通过九类身份，包括客户端/前台不一致的两组对照、敏感与 unknown、nil/空/非字符串、缺失接口和查询异常。五条提交入口为空格、数字键、候选按钮、accessibility press、`commitComposition`；均先刷新策略和 snapshot。另覆盖独立 privacy/secure 信号、composition 中策略收紧与返回普通，以及桥接策略更新失败时不提交且不提前缓存成功。
- 合同使用合成客户端、demo engine 和记录调用的 bridge；仅在短生命周期测试进程替换前台查询，没有激活应用或发送系统按键。测试验证控制器路由，不冒充 Rust 真实持久化或真实 IMK 客户端复验。注入入口与属性只编译进 contract build，生产分支通过 Clang `-Wall -Wextra -Werror` 语法检查。
- `./scripts/check-macos-imk.sh` 全部通过。既有 native 存储回归在新根运行 12 场景 / 48 进程：普通学习各一条，受限和往返场景零条，未创建新的 Rime 自有 userdb，旧合成词典字节不变。完整 `./scripts/check-repo.sh` 在沙盒 Unix socket guard 受限后获准提权通过；保留初始失败日志。
- 这里只修复与验证仓库代码。build 39 候选、已安装双组件、验收数据、系统输入源/设置/进程和暂停文稿没有被本修复批替换或操作。新版本候选与实际安装后的 TextEdit/client 分类、剩余隐私往返和其余矩阵仍待执行，REV-01/REV-02 不关闭。

## build 40 双组件准备与升级衔接：2026-09-09

项目所有者要求继续推进后，从 clean `978d1af` 开始准备新候选；版本提交 `1636acf` 把产品统一推进至 `26.7.1 (40)`，包含客户端身份修复 `6a55782`。Linux 仅同步版本投影 `26.7.1+40-2`，没有生成新 `.deb` 或改变冻结 L6 pair。此前 Installer/Manager 已按单独授权正常退出并核对进程，InputMethod 保持运行；本准备批不再操作系统 GUI、输入源或进程。

- 双组件已装配至 `target/macos-product/26.7.1-40/`，Manager 使用 `--no-pub`，Cargo 显式离线；未下载依赖。ABI/schema 仍为 9，Rime 来源与单一学习配置不变。初次 Flutter 构建受 SDK 缓存写权限限制，最小范围提权后完成，保留受限日志。
- 装配 ProductManifest SHA-256 为 `f612ebaaac6fe9a5d827d00d3144b72fd783c42c65bc7951d35849a478b59c90`，InputMethod executable 为 `f32fbc9ca4c321f07d6f3517d8e7d3795c5946094517fa893db86aa2b67b2d07`。双 FFI hash 与上方 build 39 相同，均含 SQLite 3.51.3 source id；本修复只改变 Objective-C 控制器。输入法二进制包含固定客户端身份诊断，已无 `frontmostApplication` selector 和 contract 初始化/策略注入入口。文件树、版本及 strict signature 核验通过；这些是装配身份，后续 Installer 封装/签名身份须独立读回。
- 直接链接装配内 InputMethod FFI 的七个合成场景通过；包内 Manager FFI 在全新临时目录通过，`platformControl` 未注入，不写真实平台隐私键。Manager smoke 初次受沙盒本地资格初始化限制，另建目录提权后通过；原失败文件保留。包内 smoke 不执行真实 IMK 客户端路由。
- 重新只读核对原始 `target/macos-release/26.7.1-39/Product`：既有历史 source verifier 通过，manifest 仍为 `de1bf1ea…8362f`。已安装双组件的完整 manifest 文件记录与该源相同，strict ad-hoc requirement 一致；安装 receipt 仍是 `514bd2af…3962/completed`，data-root identity 一致，state 仅有 receipt。未查询数据库正文或执行真实升级 helper。
- 对 build 39 release 树与 Cargo/pub 锁、冻结 L6 JSON 共 336 项记录进行前后核对，文件字节、mode 和 symlink target 均不变。未创建 `target/macos-release/26.7.1-40/`，尚无 build 40 Installer 或 DMG，未执行安装或发布。
- macOS/Linux 元数据和冻结 L6 release-pair 合同通过；完整仓库门禁因沙盒合成 Unix socket guard 受限，获准提权后为 `Repository baseline passed`。最终文档、文本与差异检查通过，保留两个既有长文档预算警告。当前 build 40 仍不满足旧 Linux L6 target 资格。

**随后已确认并完成的范围**：项目所有者明确批准把上述已核验且确实安装过的 build 39 原始产品，作为本次 **仅本机 build 39 → 40** 的唯一受控升级源，并用既有命令封装 Installer：

```bash
./scripts/build-macos-release-installer.sh \
  --upgrade-source-product-root \
  /Users/luobo/Code/RadishLex/target/macos-release/26.7.1-39/Product
```

这是针对本地验收候选的单批明确范围，不把 build 39 追认为公开或已全面验收的版本。[产品包边界](../macos-product-package-boundary.md#installpayload-与历史升级源)当前规定首发没有历史正式发布时 `UpgradeSources` 保持空；本批按项目所有者明确批准使用本地候选例外，不改变后续发布默认合同。源只在新的 payload 中复制并绑定原始身份，不改原包、不用当前代码伪造旧版本。

## build 40 Installer 封装完成：2026-09-09

- 从 clean `90f2d81` 执行上述命令，生成 `target/macos-release/26.7.1-40/RadishLex Installer.app`，包含独立 `Product/` 与 `InstallPayload/`。构建在沙盒内完成，未启动 GUI、执行安装、停止进程或修改输入源；没有制作 DMG 或发布。
- 最终 ProductManifest SHA-256 为 `feab640e75a852e611d93b00c7d4f33931b880ddf16359f7f129e681221b624a`；InstallPayloadManifest 为 `e7adf08d69429bb5d4db85c4e5026242dc63091fe50cb8e12bda354cdb1952c8`；Installer 内 ReleaseIdentity 为 `abeed29fd3e4b7949211a16680caabc7f0eccb0b1ba9220ec88af1f245667387`。这些是封装后的身份，不沿用前节装配 manifest。
- 既有 product/payload/identity verifier 全部通过；内外两份 payload 的完整文件、mode 与 symlink target 一致。唯一 source 为 `UpgradeSources/26.7.1-39`，与原 build 39 Product 完整树一致；sealed requirements 对 Manager/InputMethod 各精确包含 source 和 target 两个身份。Installer、source、target strict signatures 均验证通过。
- 已安装双组件文件记录及 strict identity 仍与原 build 39 相同；原 release 树、Cargo/pub 锁与冻结 L6 JSON 共 336 项前后不变。初次辅助核验误用 executable 文件名而中断只读检查，随后改为读取实际 `CFBundleExecutable` 完成核验，没有重建或改写载体。
- 最终 InputMethod executable 仍为 `f32fbc9c…2d07`，包含客户端身份修复诊断，没有 `frontmostApplication` 或 contract 注入入口。双 FFI 与已通过 Manager/输入法 smoke 的 build 40 装配字节相同。再次直接链接最终 Product 运行七个隐私场景，普通学习 1 条、其余 0，SQLite 完整性及无 Rime 自有 userdb 均通过；这仍不证明真实 IMK 路由。
- 本次只新增封装产物与文档；源码版本已在双组件准备批通过完整仓库门禁，本封装批执行最终载荷/签名核验、最终包内七场景及文档/文本/差异检查，不把前批全仓结果写成本批重跑。

### 本组已授权范围：真实正常升级与定向复验

1. 用户先手动切回中立输入源；重新只读确认 TIS、已安装 source 身份、receipt/guard、数据根身份与进程。Manager/旧 Installer 如重新运行则正常退出；只对精确验证的已安装 InputMethod 使用 `./scripts/stop-macos-imk-process.sh --authorized-stop-process`，再次确认静止。不得自动选择或移除输入源。
2. 启动上述固定 build 40 Installer，通过原生 UI 执行正常 39→40 upgrade，逐步读回 `prepared` 与其后的合法状态，并完成安装器要求的静止确认和继续动作。默认保留用户数据，事务可能生成 staging、backup 和切换后的数据目录；全部材料保留。本组不做故障注入、独立 rollback、repair、retry 或清理。
3. 成功后交叉核验 completed receipt、source/target、实际双 bundle、数据关系、无 quarantine 和固定路径启动门禁；启动 Manager，由用户手动选择 RadishLex 使新 InputMethod 启动。未满足这些前提不得开始输入复验。
4. 在新的空白 TextEdit 文稿自动输入固定合成 `shi → 时`：先一组普通对照验证实际 `editor` 学习、既有 `code` 摘要不增；再执行本入口前述隐私→普通、普通→隐私、普通→隐私→普通三组，每组后跟全新普通对照。只发送必要字母和已观察到的候选选择键；待提交 composition 期间不切换前台。
5. 隐私控制继续使用既有 `--capture-baseline`、`--authorized-enable`、`--authorized-restore`，在后台切换；开始前核实当前为普通且无遗留基线，结束时恢复原值。持久化核验限只读聚合、固定合成身份与目录身份，不读取 P1 正文。任何前置不符、身份/焦点漂移、未知事务、commit 异常或学习增量异常均暂停并保留；只有满足既有恢复前置时才恢复隐私键，不自动补跑。

项目所有者随后明确确认上述范围；执行在异常停止条件触发后暂停，结果如下。剩余启动和输入动作不越过此次冻结现场的恢复前置。其余 secure/sensitive、分段、重启、删除恢复与完整矩阵仍开放。

## build 39→40 实机升级暂停：2026-09-09

- 从 clean `874c772` / `dev` ahead 10 开始；只读确认 RadishLex `selected=0`、Manager/旧 Installer 已退出、privacy false、无临时隐私基线。原双程序、completed receipt `514bd2af…3962` 与 data-root 身份一致；聚合为 5 词条 / 8 选择事件 / 6 ranker 记录，固定合成 `shi → 时` 为 `editor` frequency 3、`code` frequency 1。
- 按授权通过既有精确进程脚本停止 InputMethod，复核 `process=stopped` 后启动固定 build 40 Installer。UI 正确提供 `begin_upgrade`；确认后外层新 operation `aad9cf8ac2dae71b2b659e96a91ea706` 为 `upgrade/prepared`，source 39、target 40，关联原 first-install operation。重新检查输入源未选中及 InputMethod 停止，再确认静止。
- 静止确认后外层为 `data_coordinating/resume_operation/error=none`；执行一次继续后读到数据 `candidate_verified`。随后一次继续仍保持相同的外层和数据 receipt，UI 仍为 `error=none`，因此停止后续点击。不能把此前看到的普通进度投影当作协调调用成功，也不能把这几次操作表述为正常分段全部通过。
- 当前固定路径双程序完整文件记录、strict code identity、receipt filesystem identity 均为 build 40；Manager 53 个节点、InputMethod 48 个节点无 quarantine。两个 `.radishlex-install-aad9cf8ac2dae71b2b659e96a91ea706/source-backup.app` 分别位于用户 Applications 与 Library/Input Methods，其 inode 仍为 32912800 / 32912854，完整树及签名与原 build 39 一致。
- data root inode 32912651、原 `userdb.sqlite3` inode 32913103 未变。原 WAL 为 177192 bytes、SHM 为 32768 bytes；数据 receipt 的 snapshot inode 33021377、candidate inode 33021470 均存在，`source-backup.sqlite3` 尚不存在，原库尚未切换。settings/Rime 根保持原身份，settings backup 已存在。外层和数据 receipt 均未记录 failure code，但都没有 completed。
- 只读源码检查确认：[switch.rs](../../crates/ime-product-upgrade/src/switch.rs) 在 `prepare_switch` 中要求 active/candidate/backup 均无 sidecar，存在任一 WAL/SHM/journal 即返回 `InterruptedSwitch`，且尚未记录 backup 或进入 `switch_prepared`；现场满足该拒绝条件。[InstallerBridge](../../platforms/macos-product/InstallerBridge/src/lib.rs) 的 `production_perform` 在 dispatch 失败后，只要刷新得到非零 receipt state 就返回旧投影，可把错误显示为无错误的进行中。这里确定了一个足以阻断的现场条件和错误投影缺陷；未拿到生产调用的原始错误枚举，不能宣称其为唯一失败点或推断 WAL 全生命周期根因已证实。
- 运行既有 `sidecars_and_unproven_backup_fail_before_any_path_change` 合同，1 项通过：有 sidecar 时保持 `candidate_verified`、原路径和候选，backup 不产生。该用例只写合成 sidecar，不代表真实合法 WAL 在停止、快照、切换、恢复全路径已回归。暂停后不再打开真实 SQLite connection 或执行产品 helper，只记录已知文件 metadata、receipt 及程序身份。
- 最后状态：RadishLex 未选中，InputMethod 停止，privacy false；Manager 未启动，Installer 保持非终态页面。TextEdit 普通对照与三组隐私切换一项也未执行。没有追加 retry、repair、rollback、手动 checkpoint、sidecar 删除、清理或复写候选。

**冻结与下一范围**：保存上述 operation 的全部 receipt、原库/WAL/SHM、snapshot/candidate、settings backup、程序备份与原始 build 39/40，禁止用手动删除 sidecar 或改 receipt 绕过门禁。项目所有者随后批准仓库错误呈现修复、WAL 升级/恢复方案与隔离验证，结果见下节；该授权不包含冻结库试验或实际恢复。

## WAL 仓库诊断与恢复方案：2026-09-09

- bridge 执行失败现已保留实际 receipt 进度，同时显式 `blocked + refresh`；没有更具体稳定错误时显示既有 `unknown_driver_result`。UI 不再把当前失败显示成无错误的普通进度。本修复没有替换正在运行的旧 Installer 或改真实 receipt。
- 新增五项合法 SQLite WAL 场景：未 checkpoint 的提交可进入快照/候选但在切换前被拒；正常关闭的 WAL 模式源库也因后续只读快照重建零长 WAL/SHM 而被拒。切换前中止后保留原 DB/WAL、恢复 source 程序的隔离路径通过，恢复静止/程序验证失败和 inode 漂移均拒绝推进。平台与程序 port 为合成对象，不将结果写成真实 macOS 恢复通过。
- Installer、macOS install coordinator 和完整仓库门禁通过；恢复生产入口尚未实现。详细前置、合法中止/恢复状态、重放合同、验证缺口及日志统一进入 [WAL 升级与恢复方案](../remediation/macos-wal-upgrade-recovery-2026-09.md)。
- 下一范围为批准实现显式切换前中止/源程序恢复入口，完成隔离资格并准备独立恢复载体；载体与动作可审阅后，再请求当前 operation 的真实恢复授权。当前不继续点击旧 Installer、不打开真实 SQLite、不 checkpoint/删除 sidecar，不启动双组件或补跑输入。

## 显式恢复入口实施：2026-09-09

项目所有者已批准实现切换前中止入口和准备独立恢复 Installer。生产 action、双 guard/receipt/source/target/root 绑定、不可改写数据保留证据和逐端恢复检查点已实现；八项恢复父测试、Rust/Objective-C 原生 Installer 门禁、真实 39/40 payload 副本资格与完整仓库门禁通过。旧诊断批“入口尚未实现”的记录仅描述当时状态，当前实现与证据统一见 [WAL 升级与恢复方案](../remediation/macos-wal-upgrade-recovery-2026-09.md#恢复入口实施批验证与证据)。

独立载体已从 clean `b7513ab` 构建：`target/macos-recovery/26.7.1-40-pre-switch-20260909-v1/RadishLex Installer.app`。Installer executable SHA-256 为 `78fe5c6649e81f5cb99acaa0976101dad67a93cf83da31da8df018888d6b43f7`；签名、sealed identity、内嵌 payload 与原件一致性及原输入身份不变性均通过，GUI 未启动。完整摘要和验证记录只在 [WAL 专题](../remediation/macos-wal-upgrade-recovery-2026-09.md#独立恢复-installer准备批身份记录)维护。

实际动作针对冻结 operation `aad9cf8ac2dae71b2b659e96a91ea706`；以下范围提出后已获项目所有者单独确认并执行，结果见下一节：

1. 正常退出旧 Installer；重新核对新载体 sealed identity、原 source/target 程序材料、固定根/双 receipt 与冻结 metadata，以及中立输入源、Manager/InputMethod 停止。任一漂移或不可证即停止。
2. 启动新独立 Installer，确认“中止本次升级并恢复源程序”；在既有固定目标通过产品事务恢复 source 39 双程序。入口只读 hash 原 DB/WAL/SHM，追加保留证据并合法推进双 receipt，不打开 SQLite、checkpoint 或删除 sidecar。
3. 核验外层 `rolled_back`、内层 `aborted_preserved`、原 DB/WAL 字节/inode 与保留证据一致、源程序完整树/签名及原 inode、source 双端 startup gate 允许且 target 拒绝。保留全部候选、snapshot、settings backup、恢复证据与 displaced target，不自动清理。

本步骤不包含恢复后启动双组件、输入复验、重新升级 40 或永久 WAL 方案；源 39 的 IMK 上下文缺陷仍在。长时间完整程序验证不视为完成；错误或未知状态停止并保留现场，不反复点“继续”。以上系统动作的实际结果见下一节，不把授权扩展为后续重新升级或组件启动。

## 切换前中止与 source 39 实机恢复完成：2026-09-09

- clean `4e36c3e` / `dev` ahead 17 起，按本轮明确授权通过旧 Installer 正常退出菜单快捷键退出；只读核验无旧 Installer/Manager/InputMethod 进程。冻结双 receipt 与全部已记录数据 metadata 一致，源备份和目标程序完整树、strict identity 与 inode 匹配，新 Installer executable/ReleaseIdentity/payload及原输入不变性再次通过。
- RadishLex TIS `selected=0`、InputMethod stopped、Manager 不在运行、privacy false。一次沙盒查询产生 XPC 错误及 process unavailable，不作为证据；按最小范围提权只读复核真实状态后继续。未选择输入源、停止双组件或修改设置。
- 从确切独立路径启动新 Installer，UI 提供“中止升级并恢复源程序”；选择后确认一次，返回 `phase=recovery_available action=retry_operation error=none state=rolled_back`。没有点击普通继续、重新执行或移除。
- 同一 `aad9cf8a…a706` 外层 `rolled_back`，failure `data_coordination_failed`；数据 `aborted_preserved`，failure `switch_failed`、after `candidate_verified`；两者 manual false。Manager/InputMethod 原 source 39 inode 32912800 / 32912854 恢复固定路径；旧 target 40 inode 33021254 / 33021311 保留在各自事务 `staged.app`。完整树和 strict signature 分别与原 source/target 一致。
- 原 DB inode 32913103、WAL inode 32916811、SHM inode 32916812 及 snapshot/candidate/settings backup 的 inode、metadata、SHA-256 与本次恢复前一致；固定 18 槽证据独立复核通过，Rime 根保持原 metadata。source-backup.sqlite3 仍不存在。原库未开 SQLite connection，未 checkpoint/删除 sidecar，不查询学习正文；早先只有 metadata 的冻结记录不被补称已有 hash。
- 独立临时观察器调用现有 Rust 只读 startup API，真实 receipt 下 source 两端允许、target 两端因 ProgramIdentityChanged 拒绝，data gate 允许。程序身份另由完整 tree/signature/inode 核验；不是启动真实组件。初版临时观察器编译误用不存在的 enum 方法，改为枚举比较后才构建执行，未影响生产代码或现场。
- 后置 TIS `selected=0`、InputMethod stopped、privacy false；精确进程查询仅见新恢复 Installer（观察 PID 44506）。Manager/InputMethod 未启动，无输入复验、retry 40、cleanup 或发布。旧证据、原载体、恢复载体与新 evidence/staging 全部保留；本次恢复授权已经完成。

## 2026-12-13 当前账户整体归档

项目所有者选择在本机原账户继续后续输入复验，分别批准只读盘点、通过系统设置复核输入源、按当日清单整体归档及回验。以下是当日保管记录。9 月的升级与中止恢复仍按各自执行时的证据判断。

### 归档前的差异

- operation `aad9cf8ac2dae71b2b659e96a91ea706` 的两份 receipt 仍为 `rolled_back` 和 `aborted_preserved`，与 `.radishlex-pre-switch-recovery-v1` 下保留的恢复前记录相比，只有状态及两个失败字段变化。实际设备号与 receipt 不同，原数据根 inode 相同。
- 逐项对照[恢复时固定的 18 个文件槽](../../platforms/macos-product/InstallAdapter/src/recovery_evidence.rs)。主库仍在原 inode，长度不变，SHA-256 已变化。WAL、SHM 以及下节 09-09 升级、中止恢复的两个临时证据目录在本轮盘点时已不在原路径。快照、迁移候选、设置及设置备份的文件摘要仍匹配。原因未定，未用 SQLite 打开原库、执行 checkpoint、补建 sidecar 或改写 receipt。
- 两个已装 39 程序和两个暂存 40 程序的 inode、完整文件树及签名身份分别与原制品清单和 receipt 匹配。恢复 Installer 的主程序摘要与严格签名通过。观察时三个产品进程均未运行。
- 系统设置摘要和现有列表在完整退出重开前后均只有简体拼音和美国，没有执行添加、移除或切换。TIS 父项禁用，拼音模式可发现，两者均未选中。按[现有移除规则](macos-inputmethodkit-development.md#回滚)和本轮补充确认执行归档。

### 清单和读回

归档根为 `~/Library/Application Support/RadishLex-Archives/20261213-before-rev03-rev04/`，权限 `0700`。`original-home/` 保留以下 7 项的原相对路径。

| 原位置 | 归档内容 |
| --- | --- |
| `Library/Application Support/RadishLex` | 整个数据根，含当日主库、Rime、设置、双层 receipt、恢复记录与候选材料 |
| `Applications` 和 `Library/Input Methods` | `RadishLex Manager.app` 与 `RadishLexInputMethod.app` |
| 上述两个程序目录各两项 | `.radishlex-install-514bd2af74b57ee131b66104b1333962` 及 `.radishlex-install-aad9cf8ac2dae71b2b659e96a91ea706`，后者各含一个 `staged.app` |

执行前及逐项移动时复查静止状态、守卫、身份和目标。使用同盘排他改名，逐项持久记录。独立回读确认原 7 条路径均已腾空，228 个节点的身份、权限、时间、内容摘要与链接匹配当日清单，4 份程序签名复验通过。共 137 个普通文件、123896626 字节、12 个内部链接，永久删除数为 0。旧归档、原始发布与恢复载体未移动。

| 归档内证据 | SHA-256 |
| --- | --- |
| `inventory.json` | `aa6d5dea214807ebc0a36e3f6b7ea663b8c94a0e1427c017547fd1b7d322b9c8` |
| `moves.jsonl` | `b8add6a98a306a6ef9345c0f54d380fbf4cde14c3d4651fa3ef7a839d6221ab9` |
| `completed.json` | `0a794c43bef7381d5bbf25866423135c387ec5a5d1bc92b0db5da00b47cf5129` |

重新打开设置，现有列表与简体中文可添加目录均无 RadishLex。退出设置后连续两次 TIS 查询为 `matches=0 enabled=0 selected=0`，隐私模式仍为 false，无产品进程、可见打开句柄或对应守卫。归档只证明当日所见材料保管完整，无法据此证明数据库逻辑完整或还原 9 月状态。归档封存，禁止直接覆盖新目录、启动归档程序或作为新升级源使用。

## 证据位置

- 09-09 实机中止恢复曾在 `/private/tmp/radishlex-real-pre-switch-recovery-20260909-uar7b722/` 保存前后文件摘要/metadata、双 receipt、程序身份、保留证据、startup gate 正反例、TIS/进程/隐私观察和 `recovery-completed.json`。该临时路径与下一项均为历史记录，12-13 盘点结果见上节。

- 09-09 build 39→40 升级：`/private/tmp/radishlex-build40-upgrade-20260909-a7j14g5b/`，保存 preflight、原/准备/协调/暂停 receipt、`paused-filesystem.json`、`paused-installed-programs.json`、`paused-program-backups.json` 与 `observations-and-pause.json`。UI 操作顺序、直接观察与代码推断分别标明；本目录及真实现场保留，不用于补跑或覆盖。
- 09-09 build 40 Installer：构建日志 `/private/tmp/radishlex-build40-installer-20260909.log`；最终身份与不变性记录 `/private/tmp/radishlex-build40-installer-20260909-wduesl7i/verification.json`、`preserved-after.json`。最终七场景日志 `/private/tmp/radishlex-build40-bundled-privacy-final-20260909.log`，系统临时新根 `radishlex-bundled-privacy-l99upr6_`。
- 09-09 build 40：`/private/tmp/radishlex-build40-prepare-20260909-ivm777oq/` 保存 `preserved-before.json`、`preserved-after.json`、`assembly-identity.json`、`build39-readonly-qualification.json` 及独立 Manager smoke 目录。构建日志为 `/private/tmp/radishlex-build40-assembly-escalated-20260909.log`，包内 FFI 日志为 `/private/tmp/radishlex-build40-bundled-privacy-20260909.log`、`/private/tmp/radishlex-build40-manager-smoke-escalated-20260909.log`；去掉 `escalated` 的相应日志保留沙盒失败。七场景新根为系统临时目录下 `radishlex-bundled-privacy-67ec_vtc`。
- build 40 完整仓库日志：`/private/tmp/radishlex-build40-check-repo-escalated-20260909.log` 为通过结果，`/private/tmp/radishlex-build40-check-repo-20260909.log` 保留初始沙盒 guard 失败。
- 09-09 客户端修复：`/private/tmp/radishlex-imk-client-context-final-20260909.log` 为最终 macOS 合同，`/private/tmp/radishlex-imk-client-native-privacy-20260909.log` 为 native 回归，`/private/tmp/radishlex-imk-client-check-repo-escalated-20260909.log` 为完整仓库通过结果；同前缀不含 `escalated` 的全仓日志保留沙盒 guard 失败。native 合成根为系统临时目录下 `radishlex-rime-privacy-2978-1788956612652471000`，不复用先前现场。
- 09-09 composition 组：`/private/tmp/radishlex-build39-composition-20260909-2a52kqy6/`，含只读采集器 `snapshot.py`、`a-before.json`、`a-after-private.json`、`a-after-normal.json` 和 `a-observations-and-pause.json`。最后一项记录真实 UI/脚本操作、上下文差异、停止位置与尚未证实的机制；SQL 仍只读聚合及固定合成身份，不读取 P1 行。
- 09-09 普通输入：`/private/tmp/radishlex-build39-input-20260909-_drd2sd7/`，含 `before-shi-time.json`、`after-first-shi-time.json`、`after-second-shi-time.json`；人工反馈与只读聚合分别注明来源。
- 同目录隐私记录：`before-private-shi-time.json`、`privacy-enable-precheck-not-qualified.json` 保留未生效的初次前置与消歧；有效基线为 `before-private-shi-time-saved.json`，后续为 `after-private-shi-time.json`、`after-restored-normal-shi-time.json` 和 `privacy-roundtrip-status-and-discrepancy.json`。`normal-return-additional-input-confirmed.json` 追加用户确认，保留原先待核对快照，不改写原证据。

- 09-09 安装前：`/private/tmp/radishlex-build39-preinstall-20260909-oyfvjeis/`，含 `inventory.json` 与沙盒外 `confirmed-observations.json`；初始沙盒失败日志保留。
- 09-09 首次安装：`/private/tmp/radishlex-build39-first-install-20260909-y8ikrpku/`，含 `prepared-receipt.json`、`installed-receipt.json`、`postinstall.json` 与 `manager-startup.json`；UI 观察与真实进程查询分别注明来源。
- 身份与冻结输入核对：`/private/tmp/radishlex-build39-preflight/candidate-identity.json`；前置快照在同目录。
- 装配、Installer、完整门禁与 artifact verify：`/private/tmp/radishlex-build39-{assembly-escalated,installer,check-repo-escalated,artifact-verify}.log`。
- 最终七场景：系统临时目录下 `radishlex-bundled-privacy-jw_2a6y3/result.json`，入口输出保存于 `/private/tmp/radishlex-build39-bundled-privacy-final.log`。
- Manager 包内 smoke：`/private/tmp/radishlex-build39-candidate-fe6xq27f/manager-smoke-escalated.log`；Flutter 日志为 `/private/tmp/radishlex-build39-flutter-{analyze,test}-escalated.log`。
- 沙盒失败日志一并保留：Flutter 缓存权限、仓库 Unix socket guard 和 Manager 本地同步资格初始化均按最小范围提权后通过；没有跳过检查或下载依赖。
