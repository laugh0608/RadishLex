# macOS 跨重启文件身份与验收凭据

本文供 IMK 验收、安装和升级维护者评审跨启动的对象连续性。离线判定、只读采集和 V2 分阶段凭据已在仓库隔离环境验证。真实用户域没有签发、接管或回滚入口。实机准入与生产迁移仍需单独评审。

## 问题与边界

旧验收凭据把 `st_dev` 写入 [Application Support、数据根及主库身份](../../scripts/macos-imk/fresh_userdb.py)。[程序清单](../../scripts/macos-imk/verify_origin.py)的节点指纹也包含设备号。用同一指纹检查一次观察期间的变化有效，跨挂载复用会把设备号变化和对象替换合并成同一种错误。[现场诊断](../devlogs/2026-W51.md#2026-12-19-跨重启身份诊断)记录了这两种用途的差异。

目标是只在可证明的范围内区分磁盘编号变化、对象替换及数据状态变化。只读比较不能证明真实输入来源或业务内容，不能授予写入、删除、修复、回滚或升级资格。相同路径、相同字节、相同 inode 或成对设备号变化均不足以证明连续性。M2 / R01B 的[限定清理合同](../runbooks/macos-m2-manager-product-acceptance.md)继续独立。

## 身份与采集

| 层次 | 采集与验证责任 |
| --- | --- |
| 卷 | 先限本机已识别的内部 APFS Data 卷。通过已打开的目录描述符读取卷 UUID、能力有效位及支持位，独立核对挂载关系。缺失、全零、多个候选卷、快照、克隆或恢复来源不明均停止。 |
| 对象 | 按固定路径角色从受信根逐级无链接打开。核对返回属性掩码、64 位对象 ID、创建时间、类型、uid/gid、权限、flags 和链接关系。必须验证卷支持持久对象 ID。不能将普通 inode 直接持久化为通用身份。 |
| 观察窗口 | 两端分别核对系统启动实例、控制台账号、当前设备号、路径与描述符、目录成员及打开前后身份。保留现有 `st_dev`、inode、时间、长度及文件内容检查。窗口内任何漂移均作废，不复用上一次检查结果。 |
| 证据 | 每份凭据明确版本、用途、冻结候选和采样阶段。规范编码、独立摘要、独占写入和读回验证沿用[新数据根合同](../runbooks/macos-inputmethodkit-development.md#新数据根的归属与回滚)。需另外绑定最新一份交接记录，拒绝回放旧阶段、跨批拼接、重复字段及未知格式。 |

[Darwin 读取器](../../scripts/macos-imk/restart_darwin.py)通过 `fgetattrlist` 分两次查询卷属性和对象 ID。卷属性请求 `ATTR_VOL_UUID`、`ATTR_VOL_CAPABILITIES` 和 `ATTR_VOL_INFO`，对象请求 `ATTR_CMN_CRTIME` 与 `ATTR_CMN_FILEID`。分别检查返回长度和 `ATTR_CMN_RETURNED_ATTRS`。同一描述符在两次查询之间必须稳定。参考 Apple 的 [卷 UUID](https://developer.apple.com/documentation/foundation/urlresourcevalues/volumeuuidstring)、[持久 ID 能力](https://developer.apple.com/documentation/foundation/urlresourcevalues/volumesupportspersistentids)、[文件 ID 限制](https://developer.apple.com/documentation/foundation/urlresourcevalues/fileidentifier)和 [属性查询](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/getattrlist.2.html)。

卷 UUID 和对象 ID 不能排除整卷复制、回放或同权限攻击者伪造全部本地材料。已知复制或定位不唯一时拒绝。无法建立独立信任来源时保留未知状态，不从现场重新推导历史预期。卷标识、启动实例、路径和凭据只在私有验收记录中按需保留，不写入产品日志、同步对象或版本库样本。

## 第一批判据

只覆盖同一用户、同一内部卷、同一签名候选、已建库且保留 Rime 目录、主库、WAL、SHM 的静止交接。输入是已独立固定的历史样本和当前窗口前后两次观察。模型检验结构与比较关系，不接受文件路径，也没有系统查询和凭据写入口。采集器和验收执行者分别负责核实外部事实。

1. 每份样本都必须完整。每个角色恰有一个对象，同卷同设备，角色之间不能共用对象 ID。首批仅支持 `ATTR_CMN_FILEID` 与同一描述符的 `st_ino` 完整一致的情况。所有权、类型及访问限制先独立校验，不能因为两端同样错误而接受。
2. 当前窗口内两次观察精确相等，包含时间、设备号及启动实例。发生中断事务、未确认静止、额外成员、链接或证据不完整时停止。启动实例来自系统，不能用应用 PID、登录时间或文件时间推断。
3. 跨窗口要求卷、固定角色、持久对象身份、候选清单、签名及程序树身份一致。仅在不同系统启动实例间接受整组设备号一致变化的解释。同一启动内重新挂载留待独立审查。设备号未变也要核实卷和对象。home、Applications、Library、Input Methods、Application Support 的 `nlink`、`size`、`mtime`、`ctime` 会受无关成员影响，跨窗口不要求这四项相等。仍核实每级目录的身份、权限、目标路径关系与相关成员。安装包、数据根与 Rime 目录保留完整版本检查。
4. 主库和 WAL 均要求交接时的文件身份、长度、时间和字节摘要一致。允许学习或 checkpoint 的操作不适用静止交接。SHM 是协调和索引文件，跨窗口只容许时间变化，仍核对类型、身份、权限、链接和长度。任一文件消失、重建或出现 journal 时另行复核。参见 [SQLite WAL 文件格式](https://www.sqlite.org/walformat.html)。
5. 比较结果只说明身份连续性。来源核对、只读 SQLite 聚合、等价排序起点与人工观察仍须按原顺序逐项取得。旧版只有主库摘要和 WAL 元数据的记录不能补写历史 WAL 摘要。

## 离线核验

运行 `python3 -I -B scripts/macos-imk/test_restart_identity.py`。这些[用例](../../scripts/macos-imk/test_restart_identity.py)只在内存构造样本，另由 IMK 合同专项调用。[比较函数](../../scripts/macos-imk/restart_identity.py)接收历史、当前开始、当前结束三份 `Observation`。成功只返回 `SAME_DEVICE` 或 `RENUMBERED`，失败以 `Rejected` 给出固定类别。两个程序树摘要分别与各自的历史值比较，安装副本与冻结原件有各自的对象身份。

本批不定义磁盘编码。调用方负责独立固定本批最新交接，比较函数无法自行识别整份历史记录被回放。卷唯一性、目录清单完整、登记和签名核实、静止及无中断事务都要求明确的肯定结果。合成用例能验证任一结果缺失时的拒绝，无法证明外部采集可信。程序树、主库及 WAL 的摘要均由用例提供。

## 第二批只读采集

[采集入口](../../scripts/macos-imk/restart_capture.py)为 `verify_handoff(previous, latest_pin, inspection)`，无实机命令行。验收执行者独立提供最新交接摘要、授权批次、控制台 home、候选路径、清单字节、对应构建的产品元数据和已核实的原生来源助手。不能从待检凭据指定要执行的程序。按以下顺序核验，任一步缺失或不符就停止。

1. **历史记录。** `handoff_digest` 把固定用途、阶段、批次 UUID、两个路径及完整历史观察绑定到同一摘要。第二批的 WAL、SHM 保留阶段沿用原编码。必须与外部固定的最新值一致。拒绝旧版、错批、路径替换和记录拼接。函数不能自行确认外部记录是否最新，禁止将现场重算的摘要作为期望值。
2. **启动与卷。** 通过 `kern.bootsessionuuid` 取系统启动实例，独立核对 `diskutil info -plist /System/Volumes/Data` 的内部 APFS、挂载点、可写和非快照属性。每个描述符采得的卷 UUID、当前设备号必须与 Data 卷相符。每次采样结束前重新核对启动与挂载。仅查询这一处挂载不能排除复制卷或恢复历史。
3. **文件归属。** [文件检查](../../scripts/macos-imk/restart_files.py)从控制台 home 和候选根无链接打开，逐级核对目录成员、名称、描述符和对象属性。数据根成员必须与凭据阶段精确匹配。采集器只核对 Rime 目录自身。对该阶段存在的数据文件先用 `O_EVTONLY` 取元数据。与历史记录核实归属后，再分别检查原件、安装副本的整棵树、清单、Info.plist 和静态签名。两次采样保留同一组比较规则。
4. **独立现场条件。** `Inspection.observe` 每次必须重新确认卷来源唯一、登记与本批预期一致、程序与文件静止、无待处理事务。首次观察、每次读取前及采样结束均须明确通过。它由验收执行者提供，当前没有接入真实登记、占用与事务检查。静态签名复用[来源工具](../../scripts/macos-imk/verify_origin.py)，不能代替输入时的动态来源核验。
5. **读取范围。** 每次读主库或 WAL 都要求 `authorize_read` 对当前批次和文件角色明确允许，重新检查现场与全部已打开对象。只读重开后匹配原描述符才按长度计算摘要，读取后复查。SHM 不读取内容。任一不符立即停止并关闭描述符。两份完整采样必须精确一致。全程不打开 SQLite，不写回凭据，不触发重试、恢复或删除。

### 隔离验证

| 定向命令 | 证据范围 |
| --- | --- |
| `python3 -I -B scripts/macos-imk/test_restart_capture.py DarwinTests CaptureTests` | 真实临时文件、描述符和属性查询。模拟启动实例与独立挂载信息，覆盖响应缺项、能力位、旧凭据、替换、链接、摘要、读取授权与窗口内竞争。接入 IMK 合同专项。 |
| `python3 -I -B scripts/macos-imk/test_restart_capture.py HostVolumeTests` | 单独运行。读取当前启动实例和 Data 卷属性，仅比较本次临时文件。受限环境若拒绝查询即停止，不补默认值。 |

两条命令都使用仓库 `target/` 下独占的临时目录和无 `.app` 后缀的普通文件树，结束只清理本次样本。控制台路径、原生签名结果、登记、卷来源唯一性、静止、事务与授权均由测试提供。主库与附属文件是合成字节。设备号变化为模拟历史，未跨真实重启。结果见[第二批记录](../devlogs/2026-W51.md#2026-12-19-跨重启身份只读采集)。

## 新起点评审

build 41 旧证据没有历史卷身份和可独立验证的 WAL 摘要，采集器无法追溯补齐。继续保留原件和两次历史学习。原账号的固定数据路径已占用，单独复制程序仍会共用学习库。不得接管旧库、清空路径或为取得通过结果重建证据。新一批必须能独立证明初始缺失、候选来源、环境隔离、证据保管和回滚范围。

[原四词建库记录](../devlogs/2026-W50.md#2026-12-13-build-41-四词建库与输入源添加)显示，首次手动切源前只有主库，之后才出现 Rime 与附属文件。SQLite 正常关闭也可能移除 WAL 和 SHM。仅凭下一次观察的文件清单无法判断中间发生了正常关闭还是意外丢失。每次允许改变清单的操作都要记录起点、操作目标和终态。

## 第四批隔离凭据生命周期

[验收执行逻辑](../../scripts/macos-imk/restart_lifecycle.py)仅接受仓库 `target/imk-restart-test.*/` 中私有的合成 home 和同批候选。初次签发必须证明数据根缺失，已有空目录也拒绝。每次操作明确批准批次、最新凭据和目标阶段，操作前重验上一份记录与两份当前观察。操作中保持同一启动实例和挂载，核对存续对象的身份。写入后核对写入方见证的主库版本和保留的附属文件身份，再独立采集两次，全部通过才交接。

| 阶段 | 数据根和精确成员 | 允许的下一步 |
| --- | --- | --- |
| `ABSENT` | 数据根缺失，已核对 Application Support | 排他创建 `EMPTY_ROOT` |
| `EMPTY_ROOT` | 私有空目录 | 排他预留 `RESERVED` 或回滚 |
| `RESERVED` | 零字节单链接主库 | 原位写入至 `SEEDED` 或回滚 |
| `SEEDED` | 仅非空主库 | 首次运行演练至 `CLOSED`、`RETAINED` 或回滚 |
| `CLOSED` | 主库和空 Rime 目录 | 再次受控运行至 `CLOSED`、`RETAINED` 或回滚 |
| `RETAINED` | 主库、空 Rime 目录、WAL 和 SHM | 受控重开并由 SQLite 正常关闭至 `CLOSED` |
| `ROLLED_BACK` | 数据根再次缺失，保留 Application Support | 终态，只能复核 |

静止复核 `resume` 不能改变阶段。即使 WAL 为零字节，也要核对其对象和空内容摘要。保留阶段缺少任一附属文件时停止，不能改按关闭阶段重试。回滚只允许移除已经核实的空 Rime 目录、原主库及空数据根。复用[原文件操作](../../scripts/macos-imk/fresh_userdb.py)前从本次观察提取当次身份，重新核对主库版本和摘要，不读取或改写旧凭据。没有递归删除、直接删除附属文件或清理真实 Rime 内容的路径。

### 记录、中断与回放

[记录模块](../../scripts/macos-imk/restart_records.py)使用合成 home 外两个独立的 `0700` 目录。文件均为单链接、`0600`、排他创建，写后同步文件和目录并回读。

1. 先在 `anchors/` 写入序号对应的 `.intent`，绑定批次、上份摘要和目标阶段。写入失败不执行操作。
2. 完成后在 `records/` 写入规范 JSON，包含序号、上份摘要与完整交接内容。再在 `anchors/` 写入对应的 `.pin`。核对整条记录后返回最新 `Head`，其中包含序号和记录摘要。
3. 重新进入时，调用方必须独立提供最新 `Head`。逐项核对精确文件名、权限、链接、编码、摘要、阶段顺序和批次。多余意图、缺项、旧摘要或中断都要求保留现场，禁止自动重试、重新签发或重放删除。

两个目录属于同一账号。测试由调用方在目录外持有最新值，能发现单侧篡改或旧阶段回放。若整套记录和外部最新值同时被替换，本机制无法证明新旧。真实验收仍需解决最新值的独立持久保管与中断处置。

### 定向验证与后续

| [定向测试](../../scripts/macos-imk/test_restart_lifecycle.py) | 证据范围 |
| --- | --- |
| `python3 -I -B scripts/macos-imk/test_restart_lifecycle.py LifecycleTests RecordTests` | 真实临时文件和 SQLite 合成表。仅测试连接用 `Connection.setconfig` 的 `SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE` 构造保留现场，需 Python 3.12 及以上并具备该 SQLite 选项。覆盖重开、正常关闭、替换、授权、记录回放、模拟设备号变化和中断。 |
| `python3 -I -B scripts/macos-imk/test_restart_lifecycle.py ProductSeedTests` | 独立运行。用仓库低优先级入口和临时构建目录离线执行 `cargo build --offline --locked -p radishlex-ime-cli`，验证四词写入、聚合和逐词回读、静止复核及回滚。 |

两组测试都只清理本次临时样本，程序来源和现场条件沿用第二批的模拟。首次运行只演练目录与 SQLite 行为，未启动 IMK 或 Rime。结果见[第四批记录](../devlogs/2026-W51.md#2026-12-19-验收凭据生命周期)。

下一步先在隔离样本验证静止检查。只排除采集器已登记且身份吻合的描述符，同进程额外句柄、其他进程占用、查询权限不足或中途新增占用都应阻止继续。再评审登记、未决事务、最新值保管、真实 Rime 归属和受控回滚。实机读取、启动与重启另行授权，同批保留前后记录，不与旧两笔学习拼接。

## 兼容与后续

- **旧验收凭据**继续按原实现严格核对。缺卷或启动身份时不能进入 V2 比较，原路径失败后也不能调用新判据降级通过。禁止替换旧摘要、改写设备号或将新记录追认为历史连续性证明。
- **新版验收凭据**只供 IMK 验收使用。采集器需验证整个程序树、签名、祖先链、目录清单和路径与描述符的一致性。候选清单绑定文件内容，跨启动的树摘要按固定相对路径排序，覆盖所有节点的持久属性，不包含挂载编号。原有程序指纹仍用于当次前后比较。重新登录、重启或切源后原输入会话证据失效。
- **生产事务**另行设计与批准。外层 [安装回执](../../crates/ime-product-install/src/filesystem.rs)、内层 [升级回执](../../crates/ime-product-upgrade/src/filesystem.rs)、[准备日志](../../crates/ime-product-upgrade/src/preparation_journal.rs)及 [macOS 适配层](../../platforms/macos-product/InstallAdapter/src/lib.rs)均有设备号绑定。平台负责采集，核心负责类型、校验和状态转换。保留既有 v1 解码和拒绝语义，不修改全局相等比较，也不把验收回执当生产证据。
- **迁移前提**包括既有版本共存、安装和升级两把 guard 的顺序与命名、旧进程互斥、临时回执、staging / backup 固定槽位、取消和恢复历史。迁移只可从可验证终态经单独事务产生，逐步验证崩溃恢复和回退。未知或中断状态不得重绑。未解决旧程序无法理解新格式、不同锁名可能各自取得互斥权等问题前，不发出新版生产回执。

后续实机资格需覆盖同卷重启前后、不同卷复制、替换与竞争、旧版恢复和异常路径。跨启动验证不进入按键热路径，不改变 FFI、同步边界、Linux 或其他平台的身份规则。
