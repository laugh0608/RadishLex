---
maintenance: frozen
---

# Linux P05C 原载体与审批记录

本页供维护者追溯旧批次的 A–D 系统参数。虚拟机和磁盘已退役，旧授权已消费。不得启动、克隆、补跑或重建，实际验收按新环境重新确定。原入口见[对应专题](../runbooks/linux-p05c-acceptance.md)。当前顺位和授权边界以[当前状态](../status/current.md)为准。

## 载体与固定输入

- 历史 A–D 批使用通用 `Debian13-ARM64`，UUID `755199B1-1C18-4441-8A1E-D423C8DE0022`，实际载体 `/Users/luobo/VirtualMachines/utms/Debian13-ARM64.utm`。原 A 批前检确认当时五台 VM 全停，候选 `Network=[]`、无共享目录且共享剪贴板关闭，配置、EFI、qcow2 均为独立文件且零句柄。其 qcow2 无 backing file，与当时恢复专机磁盘的文件身份不同。A 批前的系统包为 `40-2`，B 批升级到 `40-3`。[通用 Debian 原始 seed 停机记录](../devlogs/2026-W46.md#2026-11-14-t40-3-日终回顾与批次结果)
- 两轮首装专机只提供 source seed。首轮 `435CE261…8DFE` 已封存退役，第二轮 `2FA2135A…3093` 当时已正常停机，现已退役，12 类材料全部通过独立审阅。两轮旧版启动门均由 root 调用。普通用户的桌面复验使用保留 B 批升级链的通用 Debian。[首轮审阅](../devlogs/2026-W48.md#2026-11-28-40-3-首装-seed-独立审阅) · [第二轮审阅](../devlogs/2026-W48.md#2026-11-28-第二轮首装-seed-独立审阅)
- 原 A/B 批使用 S `c038602`、R `65a4147` 和 T `fa3b2c5`。固定 pair SHA-256 `671c9633848a1a27176f978bbf28d8ecccb4ed5b8b5bdd44a85794509482507c`，生产维护执行器 `5d6c220ee7e9e0a174bd5a038c42c5bd39ce6aa0fdba002983646bf519b6ae82`。宿主已复算 pair、执行器、双侧 `.deb` 和 evidence。下列 A/B 命令保留原批次参数。接续升级须以新包对实物及配套执行器重新核对来源、实际字节与 mode/link，并单独报批。S2 合成词库和既有账号的 XDG 不作为本轮测试输入。[原批次输入归档](/Users/luobo/VirtualMachines/datas/RadishLex/source-first/target-02-d-rebuild-01/readback/pair.evidence.json)

## 分批审批与命令

### A　只启动通用 Debian 并复核资格

**历史批次，禁止执行下列旧机命令。** 预计 8–12 分钟。宿主先复核全部登记 VM 停机、UUID/路径、无共享、磁盘独立和文件零句柄。只有此批获准且前门通过，才执行下列唯一启动。启动会写入该机正常的 OS 日志、EFI 或磁盘状态；其余 VM 保持停机。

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

**历史批次，禁止按旧参数重放。** 预计 15–25 分钟。先独立确认 A 的 boot、仅 loopback、R 的封存材料、actual pair、source completed receipt、staging 和进程静止。用经逐字节回读的私有输入，为这一批生成一个 guest 内 operation ID，执行一次下列命令。实际 guest 绝对路径、输入文件 mode/owner、执行器和证据摘要在本批审批时锁定。

```bash
"$verified_maintenance" start --authorized-system-mutation --preserve-user-data \
  --operation-id "$operation_id" --kind upgrade \
  --source-deb "$source_deb" --source-evidence "$source_evidence" \
  --target-deb "$target_deb" --target-evidence "$target_evidence"
```

影响为通用 Debian 的系统包与维护 receipt/staging 由已核验的 `40-2` 前态推进至 `40-3`。核对单次 dpkg 升级、`completed / upgrade`、原链加一、28 项安装文件、双端 `AllowedProduct`、断网和合成账号 XDG 仍为空。以已批准产品检查方法核对两份实际安装 FFI 的 SQLite 3.51.3 source ID 与 T 归档，并检查已安装 Rime schema 的 `enable_user_dict: false`。版本检查基于具体载荷，SQLite 系统 CLI 版本另无资格意义。本批出现状态、哈希、进程或回读差异即停，保持证据，不追加修复或再次升级。

### C　真实桌面与合成账号

以下为原 C 批记录。可参考交互用例，禁止在旧系统或原账号续验。

在通用 Debian 上接续 C 批前，核对已核验的 `40-4` 制品与实际安装、同链终态 receipt 及其绑定的启动核验记录。沿用原合成账号，先以该普通用户在 Wayland 的 Qt 普通字段输入 `nihao`，观察预编辑和中文候选，按 Esc 后两者消失且字段为空。再独立启动 Manager 并确认进入产品模式。两项均通过后继续下表。[启动修复的实机验收条件](../remediation/linux-p05c-unprivileged-startup.md#实施与回归的验收条件)

预计 60–90 分钟，含人工输入。原 C 批已建好合成账号 `radishlex-p05c` 并准备 Fcitx profile。接续时复核账号、home 与 profile 身份，桌面登录及实测动作按本批审批。仅在这个账号打开 product Manager、输入法和离线夹具，保留正常桌面进程启动和实际 FFI 映射的证据。经本批批准才允许该账号的 Fcitx profile、设置和 XDG 发生测试写入，记录预期写入及 owner/mode。用本地空文档、合成词与离线 HTML 表单，由操作者实际输入。应用缺失或身份不符时标记对应测试阻塞。

在 GNOME Wayland 上，先核对 `org.freedesktop.IBus` 的实际持有者。此前的 `fcitx5 --disable ibusfrontend` 用于保留发行版 IBus，覆盖了通过 Fcitx 模块直连的窗口。原生 `text-input-v3` 窗口则经 GNOME 的 IBus 接口输入。若需切换接口归属，先记录原服务、地址文件和分组，按本轮授权安排恢复。本次会话使用临时用户服务运行 `fcitx5 --enable ibusfrontend`。接管后核对 `org.fcitx.Fcitx5` 和 `org.freedesktop.IBus` 归属同一 Fcitx 进程、实载 `libibusfrontend.so` 以及普通字段的焦点；在原生窗口和一个直连窗口分别人工切换、选词并核对上屏。[窗口差异实测](../devlogs/2026-W49.md#不同窗口的输入法切换差异) · [接管及恢复输入的实测](../devlogs/2026-W49.md#gnome-会话输入接入修复)

### D　正常关机、冷启动和终态

**历史批次，禁止执行下列旧机命令。** 预计 15–25 分钟。先复核 C 批验收的目标包版本、同一运行 boot、终态 receipt 和合成数据的语义摘要。正常关机与稍后冷启动按获准批次分别各执行一次。关机后复核全部登记 VM 停机及目标文件零句柄。启动前重新复核停机与身份。

```bash
utmctl stop 755199B1-1C18-4441-8A1E-D423C8DE0022 --request
utmctl list
utmctl start 755199B1-1C18-4441-8A1E-D423C8DE0022
utmctl list
```
