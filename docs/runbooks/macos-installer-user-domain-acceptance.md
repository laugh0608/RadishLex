---
maintenance: living
---

# macOS Installer 真实用户域验收 Runbook

本文供维护者验收独立 Installer 的用户域安装、人工输入源交互、进程静止、升级与回退。开发期间从[本机开发连续升级](#本机开发连续升级)进入，M4-P03 社区发布从[验收分层](#验收分层)进入。两条路径共用固定对象和停止线。本文不授权系统操作、DMG 上传、自动选择输入源、真实用户同步、数据删除或历史事务材料清理。

## 本机开发连续升级

本节定义[三个不同开发成果](../roadmap.md#macos-本机连续升级)在同一受管环境的验收范围。使用本地冻结的社区 ad-hoc 装配，无需已有公开版本或发布页独立下载记录。不能把本机结果计为跨正式发布升级证据。缺少 sealed 身份的普通开发 Installer 只适用 B 节负向测试。

**原账号尚未准入。** 按[同机退役手册](macos-build41-retirement.md)处理 41 和影响正式登记的旧副本，再按[现场停止线](../status/current.md#停止线)分别确认构建与首装资格。39/40、41 和独立恢复工具均不得充当 A、B、C。本机链始终使用当前 Mac 与同一账号，禁止换现场拼接结果。

本轮每版按[原件留存要求](../remediation/macos-restart-identity.md#每版要能找回哪份原件)独立固定源码提交、构建号、原 DMG、证据摘要、Installer、发布身份、内嵌 payload 和最终签名 Product。留存范围按[后续用途](macos-build41-retirement.md#按用途保留)复核。核实完整性、严格签名和内外一致性。仓库升版后先按[历史载体离线复验](macos-release-carrier.md#历史载体离线复验)比对外部文件，再经授权执行[内部复验](macos-release-carrier.md#历史载体内部复验)。外部匹配不能证明镜像内部、原 Installer 或实际进程的来源。缺件、换壳、改号重打、混批或无法确认来源时保留并停止。

| 受管阶段 | 本次输入与前提 | 必须单独留存的结果 |
| --- | --- | --- |
| 首装 A | 按 A 节核实空基线、固定路径、静止和本地载体。先只执行 D.1–4，由原 Installer 独占建根和安装，暂不启动双端 | 回执与双程序的实际身份、两层启动门禁和实际进程。确认数据根归属后另行建立合成库，按[受管版本输入准入](macos-inputmethodkit-development.md#受管版本输入准入)复验，留存设置、词库、学习与删除状态基线 |
| A → B | B 显式携带 A 的最终签名 Product，完整身份匹配 A 终态回执 | B 终态、A 历史接续、双端重开与实际来源。逐项核对 A 的设置、词库、学习与删除语义，记录差异 |
| B → C | B 验收后另行新增合成学习并记录增量。C 显式携带精确 B，匹配 B 终态回执 | C 终态、双端重开与实际来源。复核前轮历史、原有数据和本轮增量，删除项不得复活 |

两轮分别确认中立输入源、双端静止、程序和数据前驱及双锁。按[准备与接续](../macos-installer-app-boundary.md#新准备-executor-任务入口)分别核对动作 11 或 12 的资格、同号交接与动作 10 的独立授权。`prepared` / `preflighted` 只代表准备交接，须复核两层终态、两层启动门禁与实际进程后才能进入下一轮。不同现场的结果、单版本修复及同源码改号均不计入连续链。

重启、中断、取消和回滚分别授权与取证。按[恢复判据](../remediation/macos-restart-identity.md#恢复前逐项判断)保留原目标 Installer、前驱及同一操作的现场。普通升级不得选择动作 13。保存请求与材料后停止，不能继续本次升级、启动旧版或宣告取消完成。[旧程序资格和最终释放](../remediation/macos-preparation-cancellation-compatibility.md#旧程序资格与验证出口)仍需独立证明。

### 同机安装和升级判据

以下是对生产代码的审阅。产品更新由目标版本的独立 Installer 执行。每次以实际目录、回执与签名装配共同判断能否继续，不能仅比较版本号。

| 所见状态 | 正确入口与退出条件 |
| --- | --- |
| 只有旧开发包，或根已存在却没有安装状态 | [Bridge](../../platforms/macos-product/installer-bridge/src/lib.rs) 对已有根无状态、首次目标被占用的普通路径要求人工恢复。不得创建空状态目录、补回执或调用普通移除。41 先走一次性退役 |
| 根、双目标及事务位置均缺失 | [首装准入](../remediation/macos-restart-identity.md#本批-v1-首装准入)再次核实父目录和空位，Installer 独占建根。首次确认到 `prepared`，人工复核后再次确认，最终核实 `completed`。首份回执发布前中断留下的目录一律保留待查 |
| 已装 A 或 B，准备真实新版本 | [完整身份选源](../../platforms/macos-product/install-adapter/src/manifest.rs)匹配产品、版本、构建号、清单、双端程序树和签名。新操作用终态已安装产品，升级中断用原操作的来源。普通升级缺匹配来源会报 `driver_unavailable`，[新准备检查](../../platforms/macos-product/installer-bridge/src/preparation.rs)还要能加载前驱和目标的验证程序 |
| 程序已安装，源主库缺失或留有孤立附属文件 | [数据准备](../../crates/ime-product-upgrade/src/preparation_files.rs)区分有记录的主库缺失与无法证明从未建库，两者均停止。不能从刚完成 D.4 的空数据状态直接跳到下一轮，也不补建空库绕过检查 |
| 同版维护、移除后重装 | [修复与移除](macos-release-carrier.md#普通修复与移除的原安装器)须核实原 Installer 摘要和实际槽位。移除默认保留数据，重装还需精确原装配和双备份。不得借此跨版更新或消除未完事务 |

**B 和 C 的装配。** 装配与复验期间保留匹配的纯源码与核验缓存。新版本取得前一版最终签名的 `Product/`，按独立台账复验后，将 `--upgrade-source-product-root` 明确传给目标 [release Installer 构建脚本](../../scripts/build-macos-release-installer.sh)。只在开发 payload 传参不会自动带入发行包，[DMG 脚本](../../scripts/build-macos-release-dmg.sh)不接收该参数。核对目标内外载荷各含本轮唯一前驱及对应验证程序。禁止从安装目录拼装、用本轮重打包替换前驱或用旧版 Installer 发起新版升级。

**正常升级。** 先保留来源数据和可比较的合成起点。中立输入源不能证明 IMK 已退出。另核双端进程、文件占用、空间和两层事务，核对当前装配与前驱回执，再按界面当次授权。动作号仅用于解释[界面合同](../macos-installer-app-boundary.md#新准备-executor-任务入口)，不得直接调用底层写入口。

1. 新准备为 11。已有同号准备且允许继续才使用 12。核对受保护快照、源库族、历史回执与同号交接。外层 `prepared`、内层 `preflighted` 只表示交接就绪。
2. 独立确认 10 才能继续升级。执行器按外层再内层持锁，重验身份与静止，推进程序切换、候选数据迁移与两层终态。若中断，保留原目标 Installer、原前驱及所有事务材料，仅按重新读取的阶段与可用动作同号接续。不得用后一版接手。
3. 两层 `completed` 后核对历史、程序实物、两层启动门禁与双端实际来源。设置、词库、学习增量和删除结果分别回读，B 新增学习后再验 C。未完成一轮不进入下一轮。
4. 13 只保存取消请求与材料，登记请求后不能继续该轮。旧版启动资格及最终释放仍关闭，仅限专门的取消场景。不得把 13 当作返回或回滚。真实中断、维护和恢复另行取证，不在唯一连续链上故意制造故障。

### 候选 A 的环境与交接

本机按[退役出口和构建后复核](macos-build41-retirement.md#同一账号如何从构建切回验收)串行执行。每步记录批次、完整源码提交、版本与构建号、阶段、核对时间、实际结果和停止原因。缺证据按待验处理。不要把路径、账号、原始查询、签名正文或用户数据写入仓库。

| 阶段 | 允许交接的材料 | 必须排除的混用 |
| --- | --- | --- |
| 退役 | 核实[退出判据](macos-build41-retirement.md#分项处置与退役出口)，确认旧程序、数据去向和保留项，核对登记与固定路径。无关归档可留待以后 | 未完成时不构建产品、不跑完整门禁、不首装 |
| 构建与仓库验证 | 含完整历史的干净检出、锁定工具与独立输出，本轮装配与签名记录 | 私有目录无法保证登记隔离，禁止覆盖 Manager build、IMK native、Installer 或历史 target |
| 原件保管与取回 | 按[保管清单](macos-release-carrier.md#候选原件保管和取回)保留未挂载镜像、未展开归档及独立摘要。构建阶段用另取副本复验后核对卸载与输出去向 | 不以构建目录或待验安装副本为唯一依据。未知挂载、缺件或摘要漂移都停止 |
| 受管验收 | 重新确认控制台账号和空基线后，只引入同批已核验载体、对照材料及匹配版本的核验工具 | 验收阶段不构建产品，不使用开发 Installer、已展开的 Product 或其他批次，不更改 HOME |

验收工具使用与候选同版的纯源码副本。TIS 检查会编译 Clang 工具。[社区核验](../../scripts/macos-imk/verify_origin.py)按源码版本读取独立清单，并通过 SDK、Clang 和离线锁定的 Cargo 缓存编译检查程序，在这份副本下为清单和工具预留可写的 `target/`。静态候选核对在构建阶段完成。不能把上一版安装副本和下一版源码配对取证。

<a id="新环境登记样本与现场核对"></a>

### 同账号退役后的空登记核对

仅在旧现场退役并复查构建输出后、引入首装载体前使用。沿用[双查询方法](macos-inputmethodkit-development.md#单路径登记与回退判断)与阳性对照，先核对进程，再核对登记。正式输入法、Manager 各自的有序 URL 列表须为空，单项查询须未解析。合同包单列，不能计为产品。未知路径、查询失败和没有结果必须区分。不要打开归档或候选包去验证登记。

[离线检查](../../scripts/macos-imk/registration_isolation.py)的 `check_fresh_registration` 要求独立指定预期 UID、至少两次连续编号的同账号样本、阳性对照成功、三组查询完整稳定、随样本提交的程序清单为空。未列出的副本也须从独立盘点排除。原账号的 `baseline` 仍要求已知登记及冻结清单，不能用新入口绕过。见[合成测试](../../scripts/macos-imk/test_registration_isolation.py)。

该函数不采集系统状态，不证明登记全量、Installer 来源、TIS、双端静止或数据根缺失。现场另按[只读基线](#a-只读基线与产物冻结)确认。引入载体后重新核对登记和进程，不能再沿用引入前的空样本。异常时停止，不注销、不补登、不改权限。

### 同一候选的门禁和装配顺序

下列命令用于核对后续授权范围，每行独立执行。任何一步失败先保留现场。完整门禁、产品构建、签名、挂载及实机操作均须按[授权规则](repository-validation.md#正式分层与授权)另行确认。

1. 在构建阶段核实完整 Git 历史、干净提交及[工具链和缓存](macos-product-assembly.md#环境前提)。逐项排除旧输出或链接，特别是 `apps/radishlex-manager/build/macos` 和 `target/` 下的 `macos-imk`、`macos-product`、`macos-install-payload`、`macos-release`。发现冲突即换用新检出，保留原目录。检查前后对照源码，不能沿用含其他修改的结果。
2. 先核对源码、版本镜像与 Rime 锁，再准备开发装配和空前驱载荷。常规门禁中的 [Installer 检查](../../platforms/macos-product/InstallerApp/check.sh)会重建开发 Installer 并执行非法参数检查。该程序不含发布身份，不能用来首装。

   ```bash
   ./scripts/run-low-impact.sh ./scripts/build-macos-product.sh
   ./scripts/run-low-impact.sh ./scripts/build-macos-install-payload.sh
   ```

3. 用完整提交范围核对[门禁影响](../../scripts/validation_impact.py)。涉及维护执行器的候选需要常规质量和可靠性专项。完整 Installer 专项见 A 节。IMK 合同和原生专项分别按[适用范围](repository-validation.md#入口和唯一归属)记录。原生检查会构建正式标识的包，使用独立输出，不能覆盖候选。按同一源码提交逐项记录实际结果，`--plan` 只展示计划。

   ```bash
   ./scripts/run-low-impact.sh ./scripts/check-repo.sh
   ./scripts/run-low-impact.sh ./scripts/check-repo.sh --component reliability
   ```

4. 在构建阶段核对原装配未变后，按[社区构建入口](macos-release-carrier.md#构建)单独生成 Installer 和 DMG。A 不传 `--upgrade-source-product-root`。核实最终 `InstallPayload/UpgradeSources/` 及内嵌同名目录均为空，两个载荷清单的 `upgrade_sources` 均为 `[]`。DMG 构建本身就会挂载。完成原件留存、独立取回及内外复验后再交接。
5. 确认构建副本退出后，在引入载体前执行 A 节的现场核对。引入后再次核实登记、静止和程序归属，尤其检查 Installer 内嵌程序有无造成冲突。需要人工放行时单独处理。确认准入后另行授权 D.1–4，停在双程序启动之前。

## 验收分层

社区发布验收必须绑定同一冻结产物，并按以下层次推进：

1. 普通开发构建只证明当前用户域解析、嵌入 payload 和 sealed release identity 缺失时失败关闭；
2. `community-adhoc-v1` 冻结产物必须先通过 ProductManifest、InstallPayload、ReleaseIdentity、DMG 和 SHA-256 evidence 自动门禁；
3. 同一 DMG 的独立下载副本完成 SHA-256 核对和用户人工放行后，才允许证明首次安装、修复、程序移除与启动门禁；真实跨发布升级还必须另有上一正式版本 assembly。

缺少 `ReleaseIdentity.json`、identity/payload 漂移或非 `community-adhoc-v1` 的 Installer 必须显示：

```text
phase=blocked action=refresh error=product_identity_unavailable state=none
```

此结果是成功的负向验收，不得通过临时 Team ID、`HOME`、`CFFIXED_USER_HOME`、调用方路径或放宽 strict ad-hoc requirement 继续安装。

## 固定对象

验收只允许以下用户域对象：

```text
~/Applications/RadishLex Manager.app
~/Library/Input Methods/RadishLexInputMethod.app
~/Library/Application Support/RadishLex
~/Library/Application Support/RadishLex/.radishlex-install-v1
```

Installer 自身只从当前 executable 反推 `Contents/Resources/InstallPayload`，从有效用户数据库 API 取得 effective uid 对应 home。UI、settings、shell `HOME`、`~`、命令行和测试 fixed-home 都不能覆盖这些值。

## 停止线

出现以下任一情况立即停止并保留现场：

- DMG SHA-256 与发布 evidence/发布说明不一致，或 Installer、payload、sealed identity 不是同一冻结产物；
- 固定路径或任一父目录是 symlink、owner 异常，或 Application Support 已存在但不是可归属的私有目录；
- TIS、bundle、进程、receipt、staging、backup 或 userdb 现场无法归属。
- 修复、移除或中断恢复前，无法核对[原 Installer 与本次操作所需装配](../remediation/macos-restart-identity.md#恢复前逐项判断)。同一版本号或界面出现动作均不足以继续。
- 全新首装时数据根已经存在、任一固定目标被占用或程序父目录有事务残留。已有根缺回执时保留原状，即使目录为空也不能自行删除或补建回执。
- Manager/InputMethod 仍运行，或开发者尚未手动切换到中立输入源；
- 安装后的 Manager/InputMethod 仍带 `com.apple.quarantine`，系统要求逐个放行，或任一程序从 App Translocation 启动；
- Installer snapshot 不是已知 ABI/枚举，或日志出现路径、PID、operation ID、签名正文和底层命令输出；
- 任一步要求程序化选择/注册/停用输入源、编辑 TIS 私有数据库、删除历史 operation 材料或查看用户数据正文。

## A. 只读基线与产物冻结

**构建阶段**完成下列三项，确认本批输出不再影响现场后才切入验收。

1. 确认 `dev` 工作区干净，记录 HEAD。
2. 完整 Installer 专项须取得当次授权，经 `./scripts/run-low-impact.sh ./scripts/check-macos-installer.sh` 运行。先排除输出覆盖冻结材料的风险。核对开发 Installer 内的 `InstallLayout.json`、`InstallPayload/InstallPayloadManifest.json` 和完整 `InstallPayload/Product/`。
3. 记录最终 DMG、evidence、原 Installer、Manager、InputMethod 的摘要、版本和签名状态。社区装配三端均为 strict ad-hoc，双产品 requirement 命中 sealed 有界集合。缺发布身份的开发 Installer 仅供 B 节使用。

**验收阶段**另行授权后由现场人员核对。每次出现不符合预期的结果立即停止，不能用较晚一次成功覆盖先前异常。

4. 先按精确进程名核实 Manager 和 InputMethod 均停止，确认控制台账号与[登记基线](macos-inputmethodkit-development.md#同账号首装前的登记基线)。无法读取进程表时停止，不能把 `unavailable` 当作 `stopped`。
5. 再单独核准 `./scripts/cleanup-macos-imk.sh --status`，记录 TIS、安装副本、运行数据、userdb family 和输入法进程的脱敏状态。首装前预期 matches/enabled/selected 均为 0。查询可能触发异步启动，查询后及实际操作前都须重新核实双端静止。
6. 对四个固定对象及父目录执行只读身份核对。全新首装要求两个目标与数据根均缺失，不能预建状态目录、chmod、删除对象或打开数据库。
7. 另核实 `~/Applications` 和 `~/Library/Input Methods` 的 `.radishlex-install-` 保留前缀无占用。只报告匹配情况，不记录无关目录项或查看其他程序内容。检查范围和实际安装分别授权。

## B. 开发 bootstrap 负向验收

本节只适用于单独授权的开发 Installer 负向测试。需要验证时，在[构建交接](#同一候选的门禁和装配顺序)前另批核实基线与启动范围。禁止执行安装写入。退出并复查后才能交接，受管验收期间不得再引入开发 Installer。

1. 确认普通开发 Installer 为 `Signature=adhoc`、`TeamIdentifier=not set`，且资源中不存在 `ReleaseIdentity.json`。
2. 启动 Installer；稳定诊断必须为 `product_identity_unavailable`，唯一可用 action 是 `refresh`。
3. 刷新后结果必须不变。退出 Installer。
4. 按 A 节的观察方法对照本次测试前后的固定路径、TIS 与进程。查询后再次确认双端静止，双程序、外层状态、userdb、设置和 Rime 不得因启动或刷新而出现或改变。

若出现 `driver_unavailable`，说明当前用户域/发布身份 bootstrap 尚未进入预期路径；若出现 ready 或 mutation action，说明缺少 sealed identity 的开发构建被错误接受，必须阻断发布。

## C. 社区发布正向验收前置

只有同一冻结产物同时满足下列条件，才进入正向验收：

- Installer、payload 内嵌套 executable、Manager 与 InputMethod 均通过 strict ad-hoc 验证，`TeamIdentifier=not set`、`Signature=adhoc`、CodeDirectory ad-hoc flag 与 primary CDHash 一致；
- `ReleaseIdentity.json` format v2 为 Installer sealed resource，双 component target/历史 source requirement 集合与冻结产物逐字节一致；bridge 先验证 Installer 自身 strict ad-hoc 结构，再读取该资源；
- bridge 复验嵌入 payload manifest、完整 bundle tree 和 exact code identity 后才产生 ready snapshot；
- `CommunityReleaseEvidence.json` 精确绑定版本、DMG 文件名、大小、DMG SHA-256 与 release identity SHA-256；
- 公开发布验收核对独立下载副本的 SHA-256 与发布说明及 evidence，记录用户人工放行。本机开发链按[环境与交接](#候选-a-的环境与交接)核对同批本地载体及人工放行情况，不代替下载验收。
- 真实 preflight 通过公开 API 证明 Manager/InputMethod 不运行、固定 data handle 未打开；
- 当前输入源由开发者手动切换，Installer 只读确认，不调用 TIS mutation API。

以下两条命令对应[构建顺序第 4 步](#同一候选的门禁和装配顺序)，只在构建阶段分别授权执行一次。交接后验收使用同批载体，不重新构建。已有输出或未完暂存时停止并保留现场。示例用于无前驱首装，升级按[前驱要求](#同机安装和升级判据)向第一条命令传入最终签名的来源装配。

```bash
./scripts/run-low-impact.sh ./scripts/build-macos-release-installer.sh
./scripts/run-low-impact.sh ./scripts/build-macos-release-dmg.sh
```

不得把普通开发构建、Apple Development、Developer ID、临时 Team ID 或手工编写的 `ReleaseIdentity.json` 作为当前 community identity 的替代；完整载体复验与人工放行步骤见 [macOS 社区 ad-hoc DMG Runbook](macos-release-carrier.md)。

## D. 首次安装、人工添加与启动

本机连续升级的首装 A 先停在第 4 步。按终态回执核实根与装配归属，另行审阅并授权在受管根内建立新合成库，禁止沿用要求根缺失的开发版建库工具。确认起点后才按第 5–6 步和[受管版本输入准入](macos-inputmethodkit-development.md#受管版本输入准入)核验双端。首组只观察 `lanlvzhou` 分段与取消，保留第 7 步的进程复核与第 8 步的停止检查。第 7 步通用输入 smoke 仅适用于独立的发布验收。

1. 开发者手动切换到中立输入源并关闭 Manager；AI 只读复验。
2. 仅在空基线核实后显式确认首次安装。Installer 独占创建数据根和外层状态目录，先持久化 `prepared`，再等待人工步骤。若新建根后预检失败或在首份回执发布前中断，保留已创建的目录和任何临时项，停止重试。已有非终态首装只用同一目标按[原号与实际位置](../macos-installation-transaction.md#首装与保留数据重装)复核，不能改用下一版 Installer 接续。
3. 再次确认后，Installer 重新执行平台 preflight，按 receipt 完成双 bundle staging、逐端 commit、两段终态并到达 `completed`。
4. 在打开双端前，只读确认两个固定 bundle 均无 `com.apple.quarantine`，完整 tree/code identity 与 receipt target 不变；用户不应再单独放行 Manager/InputMethod。
5. 启动前先按[实际进程要求](../remediation/macos-restart-identity.md#正常启动与实际进程)确认能够独立核验 Manager 的来源和两层门禁。社区 IMK 工具不覆盖 Manager 运行进程。缺少核实方法则保持双端未启动。具备条件后从固定用户域路径启动 Manager，排除 App Translocation，确认安装和数据两层门禁均允许、Flutter 主窗口可用。开窗或无报错不能代替来源和门禁证据。门禁拒绝时不得进入业务初始化。
6. 开发者在系统设置中手动添加并选择 RadishLex；AI 不点击、不模拟按键、不调用 TIS 注册或选择 API。
7. 输入前确认社区包的实际进程、精确输入源和前台应用。使用[社区签名模式](macos-inputmethodkit-development.md#社区装配的实际进程核验)，核验缺失或不一致时停止。另获授权后，由开发者用公开合成文本完成最小输入 smoke。输入后复核同一实例，再切回中立输入源。
8. 关闭 Manager/InputMethod 后复验双端 startup gate；日志只保留稳定 decision/error/state。

### 同装配修复与中断复查

经另行授权，按[维护入口](macos-release-carrier.md#普通修复与移除的原安装器)从原装配启动。记录双组件与回执基线。修复须停在 `prepared` 等待再次确认。重开后重新核实装配、双端静止及操作号。完成后重新核实双程序与终态证据，确认保留数据。按[各阶段位置](../macos-installation-transaction.md#普通维护的写入与接续)复核另获授权的中断，错位时停止并保存材料。

## E. 升级、故障恢复与回滚

**常规升级验收不要选择“保存取消请求与材料”。**一旦记录请求，本次升级不能继续，本版安装器也无法完成取消。若已保存或看到“取消请求已归档，结果待核实”，保留全部材料并停止，不启动旧版本。单独的取消验收须先解决[旧程序资格与最终释放](../remediation/macos-preparation-cancellation-compatibility.md#本机连续升级的取消边界)。

本节按跨正式发布的范围取证。本机 A → B → C 的前驱资格和证据见[本机开发连续升级](#本机开发连续升级)。

跨正式发布升级必须使用真实上一发布产物作为 source，不得用同代码改版本冒充跨发布证据：

1. 按[原件与前驱](../remediation/macos-restart-identity.md#每版要能找回哪份原件)冻结两版原载体、Installer、最终签名的 Product、InstallPayload、双程序签名要求与基线数据身份。
   发布构建必须显式传入真实历史 assembly：

   ```bash
   ./scripts/run-low-impact.sh ./scripts/build-macos-release-installer.sh \
     --upgrade-source-product-root "/absolute/path/to/frozen-source-product"
   ```

   构建须分别核验两版双程序的 strict ad-hoc 身份。签名要求集合只按组件分类，仍须用 payload v2 的来源清单和两份程序身份匹配当前回执中的完整前驱。
2. 人工切回中立输入源并关闭双端。按[源库准备入口](../macos-installer-app-boundary.md#新准备-executor-任务入口)开始或续跑准备，确认交接后外层为 `prepared`、数据层为 `preflighted`，再单独确认动作 10。
3. 分别在 Manager 已提交、双程序已提交、data switch 后、`final_verified` 后执行另行授权的受控异常退出。重开原目标 Installer，按[恢复条件](../remediation/macos-restart-identity.md#恢复前逐项判断)核对精确前驱、目标和操作号，重新确认后才可接续。
4. candidate 或 post-switch 失败时，按 receipt 核对来源双程序和原数据 inode 的恢复。来源版本验证是必要条件，仍须确认回滚终态、两层启动门禁和实际运行来源。不能以验证助手的成功代替准备取消所需的独立资格。
5. staging、backup、数据备份和历史 operation 材料全部保留，清理由后续身份绑定切面单独授权。

## F. 程序移除与回退

本节仅适用于已有受管回执的产品。开发签名的 41 按[同机退役清单](macos-build41-retirement.md#先划定对象)另行处理。

1. 开发者手动切换到中立输入源，并在系统设置中手动移除 RadishLex 输入源。
2. 关闭双端，按[维护入口](macos-release-carrier.md#普通修复与移除的原安装器)提供原 Installer 的独立文件树摘要，核实装配、双程序和当前回执。
   - 首次确认“移除两个程序”后，应停在 `remove_programs/prepared`，两份程序仍在原位。复核同一操作和双端静止，再确认“已完成手动操作，继续”。Installer 重新执行预检，进入 `quiesced` 后才可开始备份。
   - 若中断，重开原 Installer，依照[各阶段位置](../macos-installation-transaction.md#普通维护的写入与接续)逐端比对原位、备份及证据。核实同一操作号、回执与实际阶段，按界面允许的动作重新确认。已改名但尚未记证时由安装器复核并补证。错位、缺件或无法确认时保留现场，禁止手动搬回或另开移除。
3. 仅在 `remove_programs/completed` 后确认移除完成。两个 bundle 必须不存在，Application Support、userdb、settings、Rime、两份备份和历史回执均保留。
4. 若验收基线原先已有受 receipt 证明的 bundle，只能通过对应 source backup/receipt 恢复；不得从构建目录任意复制冒充回滚。
5. 如需保留数据重装，另行授权后使用原装配的 Installer。确认移除回执、两份 `source-backup.app`、两个空目标和空暂存位置。产品版本、构建号、清单、双程序树或签名身份不一致时停止，缺原装配或备份时保留全部材料。同版本重打包、跨版本和降级均不能借重装绕过升级。原装配重装成功后，按对应的本机或跨正式发布升级条件更新。输入源操作仍单独授权。
6. 数据删除不属于本 runbook。需要恢复空基线时，另行取得固定白名单与 receipt 绑定的删除授权。

<a id="当前实机证据2026-07-26"></a>

## 历史实机证据（2026-07-26）

- 普通开发构建已证明缺少 sealed identity 时稳定投影 `product_identity_unavailable`，且没有改变 TIS、双 bundle、Application Support 数据或进程基线。
- `26.7.1 (35)` community DMG 已上传到 GitHub draft Release，并由 Chrome 形成独立下载副本；下载文件与本地冻结 artifact、发布页 evidence 的大小和 SHA-256 `1137b14f284275723a5d019447c70cd926638937944b73e749cce81c8975b4ec` 逐字节一致，且保留真实下载 quarantine。
- 用户通过“隐私与安全性 → 仍要打开”放行 Installer，首次安装事务到达 `completed`，双 bundle 版本、build、strict ad-hoc code identity、receipt 和 TIS 自动发现均符合预期。
- 失败证据：安装事务保留了 payload 的 quarantine，导致固定目标双 bundle 继续带 `com.apple.quarantine`；Manager 被系统从 App Translocation 启动后，由固定用户域 startup gate 正确拒绝并退出，没有 crash report。`26.7.1 (35)` 因此失效，不能作为首发或未来 upgrade source。
- `26.7.1 (36)` DMG 大小为 `32181986` bytes，SHA-256 为 `2fa479fe261bc20666c058807d01eebc28631a641e3c2210c253f89f6acea255`，已完成 draft asset 替换、Chrome 独立下载、摘要核对和 Installer 人工放行。
- build 36 首次安装在 `quiesced` 可恢复边界失败关闭：Manager staging 已清除 quarantine 并记录 evidence；InputMethod 的 8 个 `0444` 第三方 dylib 仍保留 quarantine，故 adapter 未记录 InputMethod evidence，双程序均未提交。用户没有点击续跑。
- 根因是 `xattr -drs` 对只读文件返回权限错误且会留下部分修改。后续实现不得临时 chmod 或逐项修改 staging；改为 `ditto --noqtn` 从复制源头排除传播，并对每个节点只读审计无 quarantine，随后重复 tree/code identity 复验。
- `26.7.1 (37)` 冻结候选已通过完整仓库与载体门禁；本地 DMG 大小为 `32194418` bytes，SHA-256 为 `c3977796b717f58a191d68755048b316c771a283bb2bfece6d0172db48d20a41`。draft Release 已只保留 build 37 的 DMG、checksum 与 evidence，仍未发布且没有 Git tag。
- Chrome 独立下载文件名无后缀，大小、SHA-256 与本地冻结产物完全一致，`cmp` 证明逐字节相同；xattr 记录 GitHub Release asset 来源、Chrome provenance 与真实 quarantine，`hdiutil verify` 通过。安装前 TIS、正式双 bundle、Application Support、runtime data、userdb 与进程均为空/停止；保留的 build 35 operation 目录已由 completed remove receipt 精确归属。
- 用户人工放行 build 37 Installer 后，first install 先稳定停在 `prepared`，再次确认才到达 `completed`。安装后 Manager 53 个节点、InputMethod 48 个节点均无 quarantine；ProductManifest、sealed release identity、strict ad-hoc identity 与版本 `26.7.1 (37)` 复验通过。
- Manager 从固定 `~/Applications` 路径启动且不在 App Translocation；InputMethod 从固定 `~/Library/Input Methods` 路径启动。双端 startup gate 均允许，TIS 人工选择成立，公开合成输入 `zhongwen` 正常出现候选并提交“中文”，切回中立输入源后无稳定 failure/rejection 日志。
- repair 同样先停在 `prepared`，完成后双 bundle 使用新 inode 且 quarantine 为零；Application Support、Rime、userdb、WAL 与 SHM inode 全部保持不变。repair 终态 Manager 再次从固定路径启动，并读取保留的本地数据。
- 用户在系统设置中手动移除输入源后执行默认程序 remove。终态为 `remove_programs/completed`，双 bundle 不存在，TIS `matches/enabled/selected=0/0/0`，Manager/InputMethod 进程停止；Application Support、Rime、userdb、sidecar、receipt 和两侧各 5 个 operation 目录全部保留。
- bundle 仍存在时，TIS 只读刷新可能异步拉起 InputMethod；mutation 前必须在 TIS 查询之后再通过真实进程表复验，不能仅沿用状态脚本内部的瞬时 `process=stopped`。Installer 本轮 `⌘Q` 未生效，但关闭窗口后进程确实退出；该现象是 build 38 生命周期修复与重新验收的来源。

build 37 已完成本 runbook D 与 F.3 的历史真实用户域证据，但因 Installer 生命周期缺口不再作为最终载体。不得沿用 build 35/36/37 的 SHA-256、draft asset 或最终载体断言。

- `26.7.1 (38)` 已补标准 Application 菜单和 `⌘Q` Quit action；DMG 大小为 `32196093` bytes，SHA-256 为 `f171e74bdc0a429655a84b30429481bce3926b17076d09298feed77d9ce4ce4e`。远端 draft 三项资产匹配且未发布、无 Git tag；Chrome 独立下载副本大小、摘要、字节与真实 quarantine 通过。
- 下载副本的标准菜单、`⌘Q`、关闭最后窗口与 `prepared` 退出重开续跑通过。首次安装为 `first_install/completed`；双 bundle manifest/release identity/无 quarantine、固定路径 Manager、`local_only`、公开合成 `zhongwen` 候选及“中文”提交通过。
- repair 为 `repair/completed`；source/target 均为 build 38，Application Support、Rime、userdb inode 始终为 `18234715`、`18250146`、`18237317`，双 bundle 身份与无 quarantine 再次通过。
- 用户手动移除输入源后，默认 remove 达到 `remove_programs/completed`。终态双 bundle 不存在，TIS `matches/enabled/selected=0/0/0`，双端进程停止；Application Support、Rime、userdb、sidecar 与 receipt 保留。

build 38 的用户域实测覆盖当时的 C、D 与 F.3。该批结束时已移除程序并保留数据，随后经历[9 月整理](macos-rev01-rev02-acceptance.md#本机保留式整理2026-09-08)及后续安装。不得沿用当时的路径、回执或授权推断当前现场。现状见[首轮元数据盘点](macos-build41-retirement.md#第一批只做元数据盘点)。
