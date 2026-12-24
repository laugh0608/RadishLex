---
maintenance: living
---

# Linux source-first 装配、seed 归集与 target 编排

本文供构建和验收维护者使用，说明仓库入口、输入、失败保留与验证。合同见[设计](../remediation/linux-m5-source-first-contract.md)，当前资格与授权以[current](../status/current.md)为准。本文件不授权执行真实构建、安装、VM/网络/工具链或完整门禁；下文的绝对路径仅用来说明历史输入结构。

[本机 UTM 已退役](../devlogs/2026-W50.md#2026-12-10-本机-utm-与-l6-恢复磁盘退役)。下文保留旧包对的装配、采集与验证参数供追溯。不得复用旧地址、主机清单或历史授权启动、恢复、清理或重建旧载体。新候选先核对[版本和证据范围](../remediation/linux-m5-delivery-baseline-audit.md#40-4-退出评审材料)，再按 [V3 只读前门](#v3-seed-只读前门)确定新环境的初态。

## 当前版本与历史包对的检查

仓库检查 `./scripts/check-linux-source-first.sh` 先核对当前产品元数据、版本和布局，再从完整 Git 历史核对冻结的 `40-3 → 40-4`。源提交 S 来自受摘要约束的声明，审阅提交 R 固定为 `1ac7e84`，目标提交 T 固定为 `1773cae`。[历史回归](../../scripts/linux-product/test_source_first_history.py)验证祖先关系、声明和基线字节、源构建输入及相邻版本关系。缺少历史会失败。随后仍执行原有合成准入和装配用例。

下面的 `validate-candidate` 检查当前检出是否匹配指定包对。现行 `42-1` 和保留的 `41-1` 反例都不能通过旧包对准入。历史回归只读取仓库材料，不授予当前检出构建资格。

## 从冻结的 40-3 建立 40-4 候选

本节所述历史包对固定为 `26.7.1+40-3 → 26.7.1+40-4`。源包取自旧 T `fa3b2c5` 的原始交接目录。以下两条命令只读，第二条输出源包身份 JSON，可供后续 seed 归集使用。`HANDOFF` 指 11 月 14 日 D 批封存且含 `inventory.json` 的 readback 根目录。[候选声明](../../packaging/linux/source-first-40-4-candidate.json) · [D 批交接清单（历史）](../archive/linux-source-first-history.md#旧宿主定位记录)

```bash
python3 -B scripts/linux-product/source_first.py --case 40-3-to-40-4 validate-candidate
python3 -B scripts/linux-product/source_first.py --case 40-3-to-40-4 inspect-frozen-source --handoff-root "$HANDOFF"
```

1. 入口核对原始包对及清单摘要、完整目录成员、权限、单链接、读取前后身份，交叉验证旧 S/R/T 提交关系、目标包及 evidence、20 项展开依赖、manifest、构建环境和执行器。源包身份来自原 T 的元数据、锁和配方，生产与验证执行器取原 T 的角色记录。输出规范字节 SHA-256 为 `7bc75c31dda4868f7f5375d4b0b076ca1c0736992392ce604404e91226cf3d69`。本步骤到源制品核验为止。
2. 单独批准实际载体和首次安装后，在符合离线、dpkg 严格未安装、状态根及指定合成 XDG 均为空等前提的 Debian 13 ARM64 环境，取得原包 `completed / install / chain=1`。用 `source_first_capture.py --case 40-3-to-40-4` 和下文既有 capture 参数归集，再用 `source_first.py --case 40-3-to-40-4 verify-seed --seed-root "$SEED"` 复核 12 类附件。对旧版启动结果记录调用身份，普通用户双端启动由新目标另验。独立 P05C 已从原 chain=2 完成[单次升级至 chain=3](../devlogs/2026-W49.md#2026-12-03-40-4-安装终态只读补证)，不作为连续 L6 的首装起点。
3. 原始材料独立审阅及所有者确认后，才能在 R 提交 `packaging/linux/source-first-40-4-baseline.json`。R 保持 `40-3` 产品元数据。T 须为 R 和修复 `d0fc8ac` 的后继，元数据及制品文件名升为 `40-4`。历史包对准入见 [source_first.py](../../scripts/linux-product/source_first.py)。参数顺序为 `--case 40-3-to-40-4 preflight-pair`，核对 `--review-commit`、`--seed-root`、`--review`、`--source-package` 与 `--source-artifact-evidence`。构建端另按 [target 入口](#单-artifact-与-target)传入对应的 R、seed、review 及原始 `40-3` 包和 evidence。准入通过且单独批准装配后，构建目标及配套执行器。旧 baseline 和旧 review 各自固定在原包对。

### 首装采集的三项复核

每轮首装使用单独授权的严格未安装现场，按 attempt 独立保留回执、载荷与停机证据。下列三项源自首轮审阅缺口，第二轮已逐项取得原始材料。准备 guest 观察器与宿主收证程序时，将复核结果与原件保存在本轮独占的私有目录。[首装准入合同](../remediation/linux-m5-source-first-contract.md#2-单包首次安装不依赖完整-pair) · [第二轮审阅](../devlogs/2026-W48.md#2026-11-28-第二轮首装-seed-独立审阅)

| 角色 | 现场采集与交叉核验 | 定向验证的失败情形 |
| --- | --- | --- |
| `dependencies` | 从矩阵的 `probes.font_roles` 读取字体包、family 和完整样例。安装前后分别保存实际匹配的 family、文件及 dpkg 归属，保留 fontconfig 字集或逐码点结果。以矩阵样例的每个码点核验覆盖。[矩阵](../../packaging/linux/l6-matrix.json) | 样例被缩短、任一码点缺失、family 或包归属不符。 |
| `host-readback` | 首装前用只读探针验证所选 guest-agent 接口能返回本次调用的非空结构化输出。实际安装时，宿主保留该次调用的独立结果及退出状态，再分别拉回固定终态文件和清单。交叉核对操作摘要、终态、清单摘要及成员数。历史 `40-2` 通过 UTM 的 `get result` 取得子进程输出，可据此准备新采集器。[历史收证实现（历史）](../archive/linux-source-first-history.md#旧宿主定位记录) | 返回为空、截断、摘要不符，或仅有同一文件的两份副本。若发生在安装之后，保留回执与现有材料，标记收证不完整。 |
| `input-stability` | 安装前后分别对固定输入根取 `lstat`，以 `O_DIRECTORY | O_NOFOLLOW` 打开并用 `fstat` 核对。保留目录类型、设备号、inode、UID/GID、mode 和链接数，核对两次均为同一 `root:root 0700` 真实目录。同时逐件复验四个输入的元数据与摘要。 | 后置目录记录缺失、路径被替换或变为链接、属主或权限漂移，即使四个文件的摘要都匹配。 |

## 单 artifact 与 target

入口为`scripts/linux-product/source_first_build.py`：

- `inspect-environment --output /ABS/environment.json`：只在预先配置好的Debian13 ARM64、loopback-only网络中探测现有工具/Flutter ARM64 release engine/pub配置，输出0600文件供审阅。每个工具版本探测最多15秒，总预算90秒，不配置网络、不下载依赖、不修改全局工具链。
- `source --work /ABS/absent-work --output /ABS/absent-handoff --environment-file /ABS/environment.json --budget-seconds N --allow-build-process-timeout-cleanup`：S必须干净、40-2，work/output必须absent、checkout之外、同卷、不互相嵌套；环境与冻结文件严格一致。预算为显式1–7200秒，旧20/45分钟授权不适用。该flag必须由本轮执行申请明确覆盖，仅可收尾该入口新建的构建进程组；不得据此结束已有会话/程序。
- `target` 使用相同的工作目录、环境与预算参数，另传 `--review-commit`、`--seed-root`、`--review`、`--source-package` 和 `--source-artifact-evidence`。包和 evidence 的实际文件名必须匹配所选 case。在旧包对的历史检出，源为 `40-2`，目标为 `40-3`。
- 含新候选声明的检出须显式使用 `source_first_build.py target --case 40-3-to-40-4`。源文件为冻结的 `radishlex_26.7.1+40-3_arm64.deb` 及其 `.evidence.json` 随附文件。入口在启动构建前核对 R、seed、review 和两件原物，然后复制源件并装配 `40-4`。该 case 拒绝重建 source，历史 case 在含新声明的检出也会拒绝构建。[装配入口](../../scripts/linux-product/source_first_build.py)

依次调用既有metadata、Manager system-product、addon stage、rootfs assemble/verify、真实payload layout、Debian artifact步骤，再构建production maintenance/verifier；target另构建编译隔离的acceptance。Rust locked/offline、Flutter no-pub、并发1、清除注入编译变量，预先准备的pub配置作为有界输入固定前后身份。`target`/Manager build/Flutter ephemeral仍须初始absent；`.dart_tool`不能当作旧产品构建输出整目录拒绝，也不自动生成或联网填充。

完整实际`.deb`关系由本次生产artifact verifier逐侧核验。ELF必须AArch64、固定loader，production/verifier不得含acceptance标记，三个角色摘要互异；source执行器身份继续属于S，T执行器独立记录。source原件、seed/review、pub配置、环境文件、HEAD/锁/配方在构建后重新读取，等字节inode替换也拒绝。

source handoff含artifacts、S production/verifier、build-environment.json、source.json和inventory.json；target handoff另含精确source拷贝、T production/verifier/acceptance和pair.evidence.json。闭合inventory覆盖包、evidence、执行器及record，inventory不把自己反向纳入清单。根0700、发行文件0644/ELF0755、结构化记录0600；Debian builder所需artifacts子目录暂用0755，受外层0700保护，发布前恢复0700。逐文件/目录fsync、重哈希、no-replace及父目录fsync成功才返回。

复制 Cargo 在 `target/release` 生成的执行器时，允许源文件有两个硬链接，条件是另一个目录项位于同一 release 目录的 `deps/` 下，符合 Cargo 的名称规则且与原件身份一致。读取前后复验原件和别名，独占写出单链接的 `0755` 执行器。包、证据、其他输入和发布后的 handoff 仍须满足各自的单链接要求。

work包含request、命令/日志、temporary及失败时failure.json；失败不清理、重跑或覆盖。三个既有shell入口新增仅供本调用使用的`RADISHLEX_PRESERVE_BUILD_FAILURES=1`，保留其失败临时根，默认行为不变。每条命令共享总deadline，单日志最多8MiB，超时/超限失败而非截断后冒充成功。父目录同步失败或发布期间超预算时，已发布目录也保留并返回失败；未知状态不得自动继续。

构建产出待独立核验的 artifact。ARM64 包、双 FFI 加载、SQLite 实际 source ID 及 Rime payload 以实物核验为准。正式 baseline 还需真实 seed 及独立审阅。

<a id="t40-3-仓库准备与后续执行分批2026-11-14"></a>

[T/40-3 的仓库准备与执行分批](../archive/linux-source-first-history.md#t40-3-仓库准备与后续执行分批2026-11-14)仅限旧包对。

## Seed 私有 capture 输入与归集

入口为`scripts/linux-product/source_first_capture.py`，固定参数为`--capture-root /ABS/private --source-package /ABS/package --source-artifact-evidence /ABS/evidence --verifier /ABS/S-verifier --work /ABS/absent-work --output /ABS/absent-seed --budget-seconds N`，预算1–300秒。它读取明确的guest/host授权采集结果，不启动、查询或安装guest；正常production首次安装及guest/host现场采集仍单独申请。collector不是系统observer，也不会把退出码或自填成功值当作实际观察。

private根和各子目录0700、文件0600。capture.json严格包含format/profile/source/binding/roles；format为`radishlex-linux-source-private-capture-v1`，source/binding沿用portable合同。roles精确12项，每项含report引用及materials映射；引用都是`{path,file:{filename,size,sha256}}`，安全相对路径不超过180字节、不允许链接/别名/未知文件，最多512文件、16MiB，结构化文件各最多1MiB。

每个report格式为`{format,role,binding,facts}`，format为`radishlex-linux-source-capture-report-v1`；facts从授权观察生成，必须满足portable同角色的非摘要事实，不允许预填下表派生摘要。归集器读取并散列实际文件，不自动补齐成功事实。

| 角色 | 必需materials与派生摘要 |
| --- | --- |
| receipt | `receipt_sha256`引用原始compact canonical receipt（最多64KiB），`root_staging_sha256`引用root/staging报告 |
| xdg | before_sha256、after_sha256分别引用实际fingerprint JSON，字节必须相同 |
| guest-result | result_sha256引用固定guest结果文件 |
| host-readback | result_sha256、guest_inventory_sha256、host_inventory_sha256分别引用回读文件；实际摘要须与guest及彼此匹配 |
| 其余8个角色 | materials为空；observation_sha256从该角色实际report字节派生 |

S verifier先按现有Rust actual relationship核验包，再用新增`--seed-receipt /ABS/raw --package /ABS/package --evidence /ABS/evidence`严格decode原receipt。只接受install/not_applicable/completed、chain1、严格not_installed（config_files不算fresh）、source/proof为空、完整target及installed proof匹配、无failure/manual recovery。输出只含facts和receipt/operation/root identity摘要，不导出原operation ID、路径或receipt。原4参数artifact核验入口保持原行为。

receipt report的非摘要facts必须与Rust结果完全相同；root/staging材料含`{binding,root_identity_sha256,staging_inventory_sha256}`，根identity必须绑定Rust receipt，staging inventory摘要非空。root identity摘要算法是对serde JSON Value的compact编码散列；该摘要本身不证明root/staging实物，仍由独立审阅核对原材料。其余report也只能来自获准的固定observer和host收证，任意自填报告即使格式合法也不构成真实资格。

collector核验S verifier实际文件/ELF和source在Git中的S metadata/锁/配方、读取窗口内全部私有材料、source包/evidence及执行器前后identity/hash，再生成12个脱敏附件和seed.evidence.json，复用closed-seed/guest-host一致性核验并独占发布。raw receipt及私有材料留原根，work另保留private inventory摘要与raw-material-review=required。错误、panic或发布后同步失败均保留已产生材料，没有R生产锚点自动生成。

## V3 seed 只读前门

`c038602` 的 `26.7.1+40-2` 曾在通用 `Debian13-ARM64` 离线构建并完成独立产物核验。[正式 handoff 记录](../devlogs/2026-W45.md#2026-11-07-v3-第六次真实-arm64-source-构建)只供追溯。按[系统操作停止线](../status/current.md#linux-m5-系统操作停止线)重新建立并授权新载体。先在宿主核对身份、资源预算与隔离配置，串行安排启动。获准后只读核对 Debian 13 ARM64、boot、仅 loopback 且双主路由为空，以及以下安装前状态。

- 查询实际 dpkg 状态和 audit，要求 `radishlex` 严格为 `not-installed`。核对安装状态根、receipt、staging、guard、目标程序路径及进程和映射，拒绝未知残留、半配置或非静止现场。
- 在选定的合成账号下确认指定 XDG 和 Fcitx profile 路径满足 fresh-absent。仅记录必要的路径状态与身份，不读取已有输入历史，不重置配置。
- 复核确切的 source 包、artifact evidence、生产执行器和离线依赖。符合前门后，固定同一 guest/boot 和输入，按正式 seed 合同单独安排一次生产安装及只读验收。若不符合，保留现有状态并先报告缺项。不得用已退役环境补齐初态。

## V3 源码预审与环境核验申请

每次固定 S 的精确提交、工作树状态、产品元数据、依赖锁、Rime 来源和配方清单。核对构建器架构、已有离线依赖、资源预算、隔离方式、环境清单和可验证的回读渠道。首次核验不含构建、安装、修改环境或续用历史授权。资格不足时保留差异，不能把宿主静态检查当作 ARM64 实物证据。

<a id="离线输入清单"></a>
<a id="一次-90-秒核验"></a>
<a id="首次仓库定向验证计划与执行记录"></a>
<a id="2026-11-01批准后的27项python定向复验"></a>
<a id="2026-11-01再次批准的27项复验通过"></a>
<a id="下一轮完整验收申请待批准尚未执行"></a>
<a id="2026-11-01完整常规失败可靠性未启动"></a>
<a id="2026-11-01监护修正与9项startup定向通过"></a>
<a id="为什么此前看起来反复验证"></a>
<a id="资格限制"></a>

<a id="2026-11-01完整常规与可靠性通过本批自动验收收口"></a>

[首次预审参数](../archive/linux-source-first-history.md#v3-源码预审与环境核验申请)和[11 月 1 日自动验收记录](../archive/linux-source-first-history.md#2026-11-01完整常规与可靠性通过本批自动验收收口)只供追溯。新的包对从[当次环境准入](../remediation/linux-m5-delivery-baseline-audit.md#下一轮最小实测范围)和[正式合同](../remediation/linux-m5-source-first-contract.md)进入。
