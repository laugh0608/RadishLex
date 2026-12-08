# Linux P05C 独立实机验收方案

本方案在 Debian 13 ARM64 的独立 guest 验收本地 `.deb` 的输入、隐私、个人化和持久化。原 A/B 批把通用 Debian 升至 `40-3`，C 批在普通用户启动时遇到权限错误。后继 `40-4` 完成实物核验与升级，并在同一通用 Debian 上完成 C/D 批。连续 L6 与代表 crash 的维护证据另行留存。[冷启动与最终停机实测](../devlogs/2026-W49.md#d-批冷启动与最终停机) · [B5/B6](../remediation/linux-m5-delivery-baseline-audit.md) · [Fcitx5 平台边界](../linux-fcitx5-boundary.md) · [Manager 同库验收](../linux-manager-local-acceptance.md)

## 载体与固定输入

- 首选通用 `Debian13-ARM64`，UUID `755199B1-1C18-4441-8A1E-D423C8DE0022`，实际载体 `/Users/luobo/VirtualMachines/utms/Debian13-ARM64.utm`。原 A 批前检确认当时五台 VM 全停，候选 `Network=[]`、无共享目录且共享剪贴板关闭，配置、EFI、qcow2 均为独立文件且零句柄。其 qcow2 无 backing file，与当时恢复专机磁盘的文件身份不同。A 批前的系统包为 `40-2`，B 批升级到 `40-3`。[通用 Debian 原始 seed 停机记录](../devlogs/2026-W46.md#2026-11-14-t40-3-日终回顾与批次结果)
- 两轮首装专机只提供 source seed。首轮 `435CE261…8DFE` 已封存退役，第二轮 `2FA2135A…3093` 已正常停机，12 类材料全部通过独立审阅。两轮旧版启动门均由 root 调用。普通用户的桌面复验使用保留 B 批升级链的通用 Debian。[首轮审阅](../devlogs/2026-W48.md#2026-11-28-40-3-首装-seed-独立审阅) · [第二轮审阅](../devlogs/2026-W48.md#2026-11-28-第二轮首装-seed-独立审阅)
- 原 A/B 批使用 S `c038602`、R `65a4147` 和 T `fa3b2c5`。固定 pair SHA-256 `671c9633848a1a27176f978bbf28d8ecccb4ed5b8b5bdd44a85794509482507c`，生产维护执行器 `5d6c220ee7e9e0a174bd5a038c42c5bd39ce6aa0fdba002983646bf519b6ae82`。宿主已复算 pair、执行器、双侧 `.deb` 和 evidence。下列 A/B 命令保留原批次参数。接续升级须以新包对实物及配套执行器重新核对来源、实际字节与 mode/link，并单独报批。S2 合成词库和既有账号的 XDG 不作为本轮测试输入。[原批次输入归档](/Users/luobo/VirtualMachines/datas/RadishLex/source-first/target-02-d-rebuild-01/readback/pair.evidence.json)

## 分批审批与命令

### A　只启动通用 Debian 并复核资格

预计 8–12 分钟。宿主先复核全部登记 VM 停机、UUID/路径、无共享、磁盘独立和文件零句柄。只有此批获准且前门通过，才执行下列唯一启动。启动会写入该机正常的 OS 日志、EFI 或磁盘状态；其余 VM 保持停机。

```bash
utmctl list
utmctl start 755199B1-1C18-4441-8A1E-D423C8DE0022
utmctl list
```

启动后只读前门用 guest agent 观察并核对以下命令的结果。启动当前 `40-2` 的 Manager 或选中 Fcitx 输入法不属于此批。agent 回读必须有可验证的有效载荷和同一 boot。若使用既有文件回读模式，临时报告仅写入本轮新建、root 私有的 `/run` 路径，双读比对后在宿主保存脱敏结果。旧回读根不复用，空回读或超时立即停下。

```bash
sha256sum /proc/sys/kernel/random/boot_id
dpkg --print-architecture
ip -brief link
ip -4 route show table main
ip -6 route show table main
dpkg-query -W -f='${Package}\t${Version}\t${Status}\n' radishlex
dpkg --audit
dpkg --verify radishlex
getent passwd radishlex-p05c
getent group radishlex-p05c
test ! -e /home/radishlex-p05c && test ! -L /home/radishlex-p05c
```

另核对 Debian 13、固定 source receipt 与 28 项文件、双端只读门禁、包管理静止、20 项依赖和发行版字体。只用已知路径和软件包清单核对显示管理器、Wayland/X11 会话、Fcitx5 前端和本地测试应用。合成账号、同名组及 home 必须均不存在。若已有开机启动的产品进程、运行属于其他用户的会话会影响升级资格、缺测试前端，或 trace 无法在合成账号内隔离，记录缺口并另行确定方案。缺失离线依赖单独报批，当前计划不启用网卡或下载软件。

### B　固定目标包升级

预计 15–25 分钟。先独立确认 A 的 boot、仅 loopback、R 的封存材料、actual pair、source completed receipt、staging 和进程静止。用经逐字节回读的私有输入，为这一批生成一个 guest 内 operation ID，执行一次下列命令。实际 guest 绝对路径、输入文件 mode/owner、执行器和证据摘要在本批审批时锁定。

```bash
"$verified_maintenance" start --authorized-system-mutation --preserve-user-data \
  --operation-id "$operation_id" --kind upgrade \
  --source-deb "$source_deb" --source-evidence "$source_evidence" \
  --target-deb "$target_deb" --target-evidence "$target_evidence"
```

影响为通用 Debian 的系统包与维护 receipt/staging 由已核验的 `40-2` 前态推进至 `40-3`。核对单次 dpkg 升级、`completed / upgrade`、原链加一、28 项安装文件、双端 `AllowedProduct`、断网和合成账号 XDG 仍为空。以已批准产品检查方法核对两份实际安装 FFI 的 SQLite 3.51.3 source ID 与 T 归档，并检查已安装 Rime schema 的 `enable_user_dict: false`。版本检查基于具体载荷，SQLite 系统 CLI 版本另无资格意义。本批出现状态、哈希、进程或回读差异即停，保持证据，不追加修复或再次升级。

### C　真实桌面与合成账号

在通用 Debian 上接续 C 批前，核对已核验的 `40-4` 制品与实际安装、同链终态 receipt 及其绑定的启动核验记录。沿用原合成账号，先以该普通用户在 Wayland 的 Qt 普通字段输入 `nihao`，观察预编辑和中文候选，按 Esc 后两者消失且字段为空。再独立启动 Manager 并确认进入产品模式。两项均通过后继续下表。[启动修复的实机验收条件](../remediation/linux-p05c-unprivileged-startup.md#实施与回归的验收条件)

预计 60–90 分钟，含人工输入。原 C 批已建好合成账号 `radishlex-p05c` 并准备 Fcitx profile。接续时复核账号、home 与 profile 身份，桌面登录及实测动作按本批审批。仅在这个账号打开 product Manager、输入法和离线夹具，保留正常桌面进程启动和实际 FFI 映射的证据。经本批批准才允许该账号的 Fcitx profile、设置和 XDG 发生测试写入，记录预期写入及 owner/mode。用本地空文档、合成词与离线 HTML 表单，由操作者实际输入。应用缺失或身份不符时标记对应测试阻塞。

在 GNOME Wayland 上，先核对 `org.freedesktop.IBus` 的实际持有者。此前的 `fcitx5 --disable ibusfrontend` 用于保留发行版 IBus，覆盖了通过 Fcitx 模块直连的窗口。原生 `text-input-v3` 窗口则经 GNOME 的 IBus 接口输入。若需切换接口归属，先记录原服务、地址文件和分组，按本轮授权安排恢复。本次会话使用临时用户服务运行 `fcitx5 --enable ibusfrontend`。接管后核对 `org.fcitx.Fcitx5` 和 `org.freedesktop.IBus` 归属同一 Fcitx 进程、实载 `libibusfrontend.so` 以及普通字段的焦点；在原生窗口和一个直连窗口分别人工切换、选词并核对上屏。[窗口差异实测](../devlogs/2026-W49.md#不同窗口的输入法切换差异) · [接管及恢复输入的实测](../devlogs/2026-W49.md#gnome-会话输入接入修复)

| 验收项 | 操作与通过条件 |
| --- | --- |
| Wayland 主路径与 X11 对照 | 确认真实会话类型、前端与 Fcitx input panel。覆盖 GTK、Qt、Electron、Firefox ESR 及终端的适用路径。复验 composition、方向键和翻页、数字/空格/鼠标选词、commit、取消、reset、未消费按键透传和输入法切换。至少在两个应用之间带候选往返，验证独立 session 与焦点/生命周期 |
| REV-01 隐私与普通恢复 | 普通字段建立已知学习基线，切入 password、可验证 `Sensitive`、terminal/unknown 和显式隐私模式。password/sensitive 与 unknown 采用各自现行策略，确认受保护路径无个人化读写，隐私模式零学习写入。中途切换时确认未提交选择无泄漏，切回普通字段只对新的显式选择产生一次预期学习。GTK4 `PRIVATE` 仅记录实测 capability 和 unknown 策略，不推定 `Sensitive`。合成 Rime 用户目录无自有学习库 |
| 本地学习与 Manager 同库 | 普通场景选择合成词，核对候选变化、rank explain 与 Manager 刷新后的聚合。用两个实际进程核对同一合成库 identity、WAL/schema 和无异常错误。删除后旧、新输入 session 与普通再导入均不能复活；验证 dry run 零变化、显式恢复、恢复后仅一次新学习。显式导出的合成 P2 词条与同库 active / suppressed 词条逐字段一致 |
| REV-02 持久化 | 在原 schema 上验证两个产品进程交错读取合成词库、Manager/Fcitx 与桌面会话受控重启后仍读取同一库。独立检查聚合、删除和恢复状态及 `integrity_check=ok`。运行态观察以逻辑值为准，维护批次的 XDG 文件指纹单独记录 |

REV-02 在注销前、双端退出后、新桌面登录后分别记录主库身份及六张业务表的内容摘要，用于跨会话对照。人工输入分开取候选与上屏读数。产品重开时可在启动 Manager 前校准对合成主库的单文件打开通知，记录新进程的打开事件，与 Fcitx 持有的主库设备号和 inode 比对。[40-4 实测](../devlogs/2026-W49.md#rev-02-双进程正常重开)

终端选词前后核对实际聚焦前端与能力位。对 GTK 直连窗口，记录终端服务与 Wayland compositor 的连接、前台程序的 PTY 和 GTK 输入模块。可仅观察合成账号总线的 `SetCapability` 调用，核对发送方和接收方 PID；再在候选出现时及上屏后读取 Fcitx 聚焦上下文的程序标识、前端、上下文身份摘要与掩码。Fcitx 5.1.12 的 `CapabilityFlag::Terminal` 位于第 32 位（从 0 起算）。`Terminal=1` 才覆盖显式终端分支。如果三个保护标志均为 0，且应用未命中学习名单，则按 unknown 记录选词前后的同库差值。恢复对照在已知可学习的普通字段单次选词，单独计数。[终端与未知上下文对照](../devlogs/2026-W49.md#终端与未知上下文的学习对照) · [发送与接收掩码实测](../devlogs/2026-W49.md#wayland-终端实际发送的能力位)

通用 Debian 的 GTK3 直连已测得 `Terminal=0`。可在另行获准的私有嵌套 Wayland 会话中复用已安装的 GNOME Terminal，指定 GTK3 原生 Wayland 输入模块。先核实合成账号、compositor socket、终端进程和 PTY。把原 Fcitx 连到该 socket，读取实际聚焦的 `wayland_v2` 前端及 Terminal 位，再比较候选快照、排序读取和选词后的学习聚合。嵌套桌面正常退出后再核对外层焦点。[原生终端实测](../devlogs/2026-W49.md#密码未知应用与原生终端的读取对照)

受保护输入的读取按候选重排路径计数。对实际映射的随包 FFI 核对 build ID、设备号和 inode，再由 ELF 的可执行段计算 `UserDb::ranking_signals` 的文件偏移。该入口读取用户词、排序权重和删除记录。主库打开通知能关联进程与文件，选择事件能反映写入，两者都无法单独判定是否读取了这些信号。[候选快照](../../crates/ime-runtime/src/session.rs) · [排序信号查询](../../crates/ime-userdb/src/store/ranking.rs)

在单独授权的产品观察批次，仅对合成账号的 Fcitx 使用函数入口计数。覆盖处理候选的线程，分段核对线程与库身份、计数器启用和实际运行时间。前后各在可学习的 Firefox 普通字段用公开短码调出候选，确认读取计数均有增加，可用 Esc 取消。中间核对目标字段的焦点、能力位和当前输入法，并独立计数。Qt 明文敏感框在 `Sensitive=1`、萝卜词核确实处理候选且读取增量为 0 时，才覆盖产品保护路径。Firefox 密码框若切到 `keyboard-us`，单列为平台旁路。如果正对照不增、观测中断或焦点无法确定，该段保留待验。只采集调用次数和时间，不采集参数、SQL、输入内容或调用栈。显式隐私模式沿用零学习写入的验收口径。[40-4 敏感框实测](../devlogs/2026-W49.md#x11-明文敏感框的个性化读取) · [策略优先级](../../crates/ime-runtime/src/context.rs) · [Linux 函数计数接口](https://man7.org/linux/man-pages/man2/perf_event_open.2.html)

显式隐私模式使用产品 Manager 设置页的「保存草案」。保存后比对平台隐私文件和 Manager 草案的布尔值，在同一已知可学习的普通字段各选词一次，分别核对开启期间零增量、关闭后仅新增一次学习。记录合成 Rime 用户目录中自有学习库的标记数，以及结束时的实际设置值。[开关实测](../devlogs/2026-W49.md#firefox-普通字段的显式隐私模式)

同库选词对照在隐私模式关闭的 Firefox 普通框进行。用公开合成拼音调出候选，记下目标词和它在当前页的位置，选一次。重新输入同一拼音，核对同一个词的位置，再按 Esc。分别记录选词与取消后的浏览器选择次数和该词词频，以便发现重复学习。切到产品 Manager，点「刷新管理数据」，对照「学习摘要」中的 `selection events` 和 `user terms`，再查看该词在 `browser` 上下文的 `rank explain`。候选名次取自实际输入面板，解释中的 `freq`、`context` 等值是得分贡献。核对 Fcitx 与 Manager 实际打开的 SQLite 主库设备号和 inode，同时记录 schema 与 WAL 状态。Manager 使用短连接，可在操作者刷新时采样文件描述符，或对合成主库监听只读打开通知。后者先用同一文件校准，再比对刷新事件的进程与文件身份。[同库实测](../devlogs/2026-W49.md#firefox-候选重排与-manager-同库)

删除前固定同一合成词的 `input_code`、`text` 和 `reading`，记录原输入上下文及该词的学习基线。用 Manager 删除后，从原会话及删除后新建的独立会话各按实际显示位置选择同一词一次。核对两次上屏各增加一笔普通选择事件，原会话沿用删除前的身份，新会话使用不同身份。每次均检查该词的删除记录及版本、活跃状态和排序权重。随后用相同三字段的单条 active 记录做 dry run，再关闭 dry run 执行普通导入。预期检查阶段无批次增量，正式批次显示新增 0、更新 0、因已删除而跳过 1。保留删除状态供后续显式恢复验收。[删除实测](../devlogs/2026-W49.md#删除时后的会话与再导入)

显式恢复分两次读数。若跨日重开机，先在本轮离线 boot 核对包与回执、合成库、删除版本和上轮结束时的选择计数。登录合成账号，在 Manager「词库」页的 `deleted tombstone` 区点目标词，核对三字段与 `deleted` 状态，再点「确认恢复」。在 Firefox 选词前回读同库：目标词应为 active，恢复版本晚于删除版本，删除记录已清除；选择事件数与恢复前相同，目标词尚无排序权重记录。然后只在 Firefox 普通框选择该词一次，按实际候选位置操作。核对仅上屏目标词，浏览器选择事件加 1、该词的浏览器词频从 0 到 1，恢复版本与导入批次数保持原值。

显式导出从产品 Manager 的「词库」页发起。先在合成账号的私有目录选一个尚不存在的 TSV 路径，记录本库可导出的词条和学习计数。操作者在「导出词库」中提交该路径后，对照文件版本、六列表头以及每行的输入码、文本、读音、来源、权重和状态，再由随包 FFI 只读检查格式、记录数与 P2 分类。P2 是词条数据的同步分类，本地显式导出生成明文 TSV。记录聚合与文件摘要，保留原文件在合成账号内。合同允许 active 和 suppressed；实测库若只有 active，须说明该样本范围。删除记录、原始选择事件、负反馈明细和排序摘要均不属于导出字段。[词库 FFI 合同](../ffi-dictionary-reference.md) · [个人化与导出格式](../personalization-learning.md#用户词库导入导出格式)

诊断只留身份摘要、聚合、布尔结果、版本、阶段和错误码。合成测试输出与证据各用独立私有位置。同步保持关闭，真实用户账号的库、输入、剪贴板或日志正文不进入验收。

### D　正常关机、冷启动和终态

预计 15–25 分钟。先复核 C 批验收的目标包版本、同一运行 boot、终态 receipt 和合成数据的语义摘要。正常关机与稍后冷启动按获准批次分别各执行一次。关机后复核全部登记 VM 停机及目标文件零句柄。启动前重新复核停机与身份。

```bash
utmctl stop 755199B1-1C18-4441-8A1E-D423C8DE0022 --request
utmctl list
utmctl start 755199B1-1C18-4441-8A1E-D423C8DE0022
utmctl list
```

宿主发出正常关机请求后，以来宾停机和磁盘句柄释放为准。若 GNOME 仍在运行，先查关机任务和会话阻止请求。发现测试编辑器有未保存草稿时，由操作者决定保存位置和关闭方式。正常关闭后，核对阻止请求已解除，再按授权从来宾执行 `systemctl poweroff`。

新离线 boot 按同一目标的实物清单逐件核验安装文件，复核 receipt 和启动核验记录，再验双端实际产品启动、合成设置/隐私位、候选排序、tombstone、导入导出聚合与 SQLite 完整性，并记录会话差异。最终停机与证据清理仍各按授权处理。所有批次遇到身份、网络、产品状态或数据差异及回读超时均保留现场、停止推进，VM 和产品动作无自动重试。

## 归档与退出判定

独立记录 guest/boot、固定输入、维护零写入、桌面行为矩阵、持久化和终态。未覆盖的应用、前端或输入路径注明原因和剩余影响。验收结论提交给 M5 退出评审，核对 T 的八个 crash 自动合同、连续 L6 与三个代表恢复边界、适用门禁和仍开放的严重缺陷。需要重跑完整可靠性或全仓门禁时，单独报命令、耗时与资源影响。[当前状态](../status/current.md#下一阶段linux-m5-交付收口)
