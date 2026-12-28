---
maintenance: frozen
---

# source 39 独立双程序资格执行方案

> **历史记录，禁止据此执行。** 供安装与验收维护者追溯原始判断、编号和证据。下文的“当前”、操作建议、路径与授权仅指各批次当时的情况。39/40 与独立恢复安装器均已[退役](../runbooks/macos-rev01-rev02-acceptance.md#2026-12-13-当前账户整体归档)，39–41 不得复用、恢复或重跑。保留范围见[现行清单](../runbooks/macos-build41-retirement.md#先划定对象)。新版本按[实际前驱资格矩阵](../remediation/macos-preparation-cancellation-compatibility.md#实际前驱资格矩阵)复核。

本文用于审查准备取消的旧程序资格前置条件、证据与逐步授权，不是当前机器上的启动或释放指令。读者为项目所有者、Installer 与 macOS 验证维护者。状态：**2026-11-01 路线复审后已决定保持当前账户/会话；A1/Q1 原负向结果冻结，Q2 暂停，尚无完整运行资格。**

## 当前结论与范围

项目所有者确认没有备用 Mac 或独立 macOS 测试环境，要求保持当前账户与 Agent 会话、不动冻结现场。不得把新增用户、切换登录、VM 或远端设备当作已经存在或默认接受的前提。

在这些约束下，**尚未找到可证明安全、且能覆盖原始 source 39 正常双程序运行的本机隔离路径**。这不是证明 macOS 上绝无实现方式，而是现有证据不足以开放运行。仓库审计和单次短命路径实验已完成；本次仅设置 `CFFIXED_USER_HOME` 未改变任何观测路径，该方案不能作为本机数据隔离前提。只有数据与会话隔离两项都被独立证明后，才可申请精确程序副本的运行授权。

本方案不改变最终 marker 门禁，不新增生产资格提供者、不开放最终取消动作，也不启动 GUI、复制冻结程序、访问真实用户 SQLite 或调整输入源。冻结资产停止线以 [current](../status/current.md) 为准。

## 已知事实与证据边界

| 事实 | 依据 | 对执行的约束 |
| --- | --- | --- |
| 精确 source 是 release 装配 26.7.1-39 | [W41 只读资产审计](../devlogs/2026-W41.md#2026-10-05-后续旧程序资格资产与会话边界审计) | 候选输入为 `target/macos-release/26.7.1-39/Product`，历史 manifest SHA-256 为 `de1bf1ea937f742242975ad05a1d639e1d3899454e9acfb41eb28e089fe8362f`；同版本普通装配摘要不同，不能互换。本轮未重新核验载体或签名 |
| outer gate 绑定真正运行的程序 | [FFI gate](../../crates/ime-ffi/src/product_install.rs) 的 `running_program_identity` | 从 `current_exe` 和数据根推导同一 home 下的固定双 bundle，再验证程序身份。外置 probe、注入、修改 bundle ID 或重新签名不能代表原 source |
| 正常程序先过双 gate，再进入业务路径 | [Manager](../../apps/radishlex-manager/macos/Runner/AppDelegate.swift)、[InputMethod](../../platforms/macos-imk/Sources/main.m) | Manager 的正常路径与 smoke 分支不同；InputMethod 随后创建 `IMKServer` 并进入 AppKit 事件循环，启动进程不等于已打开 runtime 或完成输入学习 |
| 数据目录由 Foundation 用户域解析 | [Manager 路径](../../apps/radishlex-manager/macos/Runner/MainFlutterWindow.swift)、[InputMethod runtime](../../platforms/macos-imk/Sources/RadishLexRuntime.m) | 本次 Q1 中 `CFFIXED_USER_HOME` 未改变观测路径，`HOME` 保持不变。即使其他样本数据路径重定向正确，也不证明偏好、注册、Keychain、输入源与会话连接隔离 |
| 现有 host 只覆盖指定验证子项 | [host runner](../../platforms/macos-product/upgrade-coordinator-adapter/src/runner.rs)、[InputMethod validation host](../../platforms/macos-product/UpgradeValidationHosts/Sources/input_method_main.m) | qualification harness 的固定 home 只用于既有 host；不得扩展解释成正常双程序支持的隔离模式 |
| 资格对象不是证据本身 | [取消释放组合层](../../platforms/macos-product/install-coordinator-adapter/src/cancellation_release.rs) | `from_verified_source` 仅检查结构；生产 issuer 必须独立核验 source/schema/覆盖范围，并逐检查点绑定本次 proof、复验程序与静止 |

上述源码为当前仓库定位，结合 W41 对旧程序的审计使用；不能用当前 HEAD 重新构建的二进制冒充精确 source 39。本轮没有反汇编、执行或重新散列冻结载体。

Apple 对 [IMKServer](https://developer.apple.com/documentation/inputmethodkit/imkserver/init%28name%3Abundleidentifier%3A%29?language=objc) 的说明指出连接名称用于建立输入客户端通信；[登录会话说明](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPMultipleUsers/Concepts/SystemContexts.html)说明用户服务与登录上下文的关系。因此“目录隔离不能单独推出会话隔离”是本方案的审计判断。旧系统说明不证明当前系统任何具体私有 bootstrap 操作安全，不据此执行 `launchctl` 会话改造。

## 本机路线与停止判据

### Q0：固定输入与矩阵——本轮已完成

- 固定以上历史 source 身份，区分当前源码、历史只读证据和未来精确副本运行证据。
- 固定下文资格矩阵、证据项、授权包和资源边界。
- 将“完整资格已具备”与“方案/局部验证完成”分开记录；最终取消仍阻断。

### Q1：路径解析的短命可行性实验——已执行，重定向被拒绝

目标仅为回答 Foundation 是否在当前系统按指定临时 home 返回同一组路径；实验不加载 RadishLex dylib、不调用 gate、不建立 IMKServer，也不证明正常启动。

仓库探针准备与静态验证完成后，项目所有者单独批准 A1，按以下固定范围执行了一次实验：

1. 在新建 `0700` 的临时实验目录内编译一个最小 Foundation 命令行程序，只使用现有系统工具链。程序只打印合成目录下的解析结果和布尔校验；不读真实文件、偏好、SQLite 或账户凭据。
2. 串行检查默认环境和仅设置 `CFFIXED_USER_HOME` 的子进程环境；保留 `HOME`、`CODEX_HOME` 和父进程环境，不覆盖系统保留变量。已有 `CFFIXED_USER_HOME` 时拒绝实验，不隐式清除。默认值仅作为字符串对照，输出只保留路径分类，不输出真实 home；本批不覆盖 `HOME` 单独重定向或两变量组合。
3. 核对 Application Support、Rime/userdb/settings 的推导是否都位于同一合成根，及外层 gate 期望的双 bundle 路径形状。所有样本串行，单个子进程必须短命；不通过复制 source 来试探。
4. 重定向样本不一致、解析落回真实用户域或未知结果即记录拒绝并停止。默认对照在合成根之外是预期结果。结果一致只能记为“路径字符串实验通过”，未打开这些业务路径，不能据此声称排除了其文件系统链接或证明实际写入隔离；Q2 仍关闭。

编译与执行均由 `./scripts/run-low-impact.sh <具体命令>` 启动，命令、实验根和所生成文件清单在执行申请中固定。工具缺失时停止，不下载 SDK 或安装依赖。源文件、二进制与输出原样保留，删除另授权。工具为 [Foundation 探针](../../scripts/macos-product/source39-path-probe.m)及[串行 runner](../../scripts/probe-macos-source39-paths.py)；没有 `--execute` 时不编译或运行。它不含 GUI、正常旧程序资格、会话操作或自动 kill/清理。

本次已执行的精确命令（仓库根执行；该目录现已存在并保留，命令不得复跑）：

```bash
./scripts/run-low-impact.sh python3 scripts/probe-macos-source39-paths.py \
  --execute --run-root /private/tmp/radishlex-source39-paths-20261017-q1-a1
```

该命令仅使用现有 Python/Clang/Foundation；在新 `0700` 根内保留 `source39-path-probe.m`、`source39-path-probe`、`module-cache/`、`compiler-tmp/`、`synthetic-home/`，以及 `compile` / `baseline` / `cffixed` 三阶段的 `.pid`、`.stdout.log`、`.stderr.log`，通过校验的 `baseline.json` 和汇总 `result.json`。`cffixed` 未通过校验，只有原始脱敏输出，没有生成 `cffixed.json`。编译子进程的 `TMPDIR` 指向 `compiler-tmp/`，两次探针的环境仅相差 `CFFIXED_USER_HOME`。本次无重试、kill 或清理，后续包无自动授权。

本次结果：runner 退出码 `1`，`status=rejected`、`reason=path_resolution_rejected`，`completed=[compile, baseline]`。编译与两个短命探针均正常返回，三个 stderr 均为空；`cffixed` 的 8 项路径与默认对照完全相同，全部为 `real_user_domain`，`in_synthetic_home=false`。合成 home 为空。路径返回不符合隔离前提，拒绝属于实验的有效负向结果，不改宽校验或重跑寻找通过。

已只读交叉核对源副本与仓库源一致、SHA-256 与结果记录一致，四个私有目录为当前用户所有且 `0700`，输出、PID 与拒绝结果齐全。源 SHA-256 为 `a182e62558a9af0cfd01135c125825be7ab65a9752e87354ae46a08fa7e9d696`，`result.json` SHA-256 为 `9a010da5c6aefd7ddd762c452932e2ea679d4c4d1b1da625fff181dd6bed4828`。这只描述本次最小 Foundation 样本，不推广为所有 macOS 环境或精确 source 二进制的行为。

下一步判断：停止该变量方案的本机运行路线，不进入 A2 复制或 A4 双程序启动。项目所有者随后批准[资格证据 reader 合同](../remediation/macos-cancellation-qualification-reader-contract.md)及其只读实现/负向测试；生产目录为空，未接 issuer。reader 不能补出缺失的真实运行证据或解除最后 marker。

### Q2：会话隔离准入——当前阻塞

必须在运行任何精确 source 副本之前同时证明：

- 文件写入、偏好和所有业务路径仅落在私有合成根；不触及真实用户数据、冻结 bundle/receipt/staging，也不以链接或临时替换真实固定路径实现。
- 原始 bundle ID、连接名、签名与程序内容保持；输入服务注册、LaunchServices、IMK 连接和客户端选择不会进入或改变当前工作会话。
- Manager 与 InputMethod 能走正常 UI/客户端路径，实际完成打开、再学习和进程退出后重开；不能仅观察 PID、窗口、退出码或调用外置 FFI。
- 失败后能停止本次实验自己的程序并保留材料，无需停止用户进程、切换登录、退出 Codex 或改动冻结现场。

当前没有符合以上要求的已验证机制。因此不提供 `open`、`launchctl bootstrap/asuser/bsexec`、输入源注册/选择或运行旧程序的命令，也不把临时 home、后台调度或自造 Mach namespace 当作隔离证明。Q1 成功不能自动进入 Q3。

**在当前约束未变且 Q2 未被证明前，完整资格执行到此停止。** 后续可以继续仓库证据 reader 的设计与拒绝路径测试；不能靠增加测试次数、默认合格 issuer 或伪造 proof 消除这个阻塞。若未来发现可用机制，应先提交其数据/会话边界证据与具体操作，再申请范围变更；本方案没有要求用户现在新增设备、账户或环境。

### 2026-10-27 方案复核：保持阻塞，限定重新进入条件

本次只读复核与方案整理没有发现可准入的同账户正常双程序隔离路线，也没有执行新系统实验。Q2 仍是缺少证据，不宣称技术上绝无可能。按当前约束停止无新增证据的变量试探；只有以下条件之一明确改变，才重新讨论本机运行方案：

1. 出现可审查的机制，能同时满足上述数据、原始程序身份、正常 GUI/IMK 会话与失败收尾四项要求，并能先用独立合成探针验证；说明具体版本、接口、限制和试验范围后，再申请该次试验。
2. 项目所有者主动改变环境边界，允许评估独立的正常 macOS 登录环境。届时先确认环境实际存在、OS/CPU 与资格适用域、账户及会话操作、数据和失败材料位置，再另行讨论创建或启动；不默认新增账户、切换登录、VM 或外部设备，也不把另一个环境的结果自动适用于本机。

| 候选解释 | 本次判断 | 重新进入所需证据 |
| --- | --- | --- |
| 临时目录、`HOME`/`CFFIXED_USER_HOME`、普通子进程或 `setsid` | 不足以证明正常业务路径与 GUI/IMK 会话隔离；A1 原结果保持冻结 | 全路径观察及真正登录/服务命名空间的独立证据，不能仅有进程组或路径字符串 |
| 给原 bundle 添加 App Sandbox、改 bundle ID、注入或重签名 | 会改变待证明对象，不能给精确 source 39 发资格 | 若用于未来可测试产品，必须另立产品身份与范围；不替代本资格 |
| validation host、FFI smoke、合成 issuer | 继续只证明其局部合同 | 精确双程序正常启动、客户端学习与退出后重开的完整原始证据 |
| 独立正常登录环境 | 可作为边界改变后的候选，尚未选择或验证 | 获准环境及其数据/会话隔离、完整矩阵、适用域审阅；不是自动通过 Q2 |

Apple 的[登录会话说明](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPMultipleUsers/Concepts/SystemContexts.html)明确区分安全登录 session 与 `setsid` session；[entitlement 说明](https://help.apple.com/xcode/mac/current/en.lproj/dev298d7b2cb.html)说明 App Sandbox entitlement 应用于签名。因此不能由新进程组推导 Q2，也不能把重新配置沙盒的程序当作原签名 source。本段为文档与合同推论，不是当前系统隔离机制的实测证明。

今天可收口的是方案判断：生产 schema 副本生命周期与策略新鲜度分别在各自合同中形成待审条件；Q2、真实运行采集、生产 issuer 和最终取消保持关闭。没有新机制或边界改变时，不以继续扩写 reader/合成矩阵代替解除 Q2，也不把它扩张为所有仓库开发一律停止。

### 2026-11-01 路线裁决与分步验证计划

本次在自动门禁收口后，先审 Q2、再审[策略新鲜度](../remediation/macos-cancellation-qualification-reader-contract.md#2026-11-01-可行路径与验证计划待批准)，没有执行新的环境探针。**保持现有全部约束时，没有可直接进入 Q3 的方案；条件可行路径是获准的独立正常 macOS 图形登录环境，先证明隔离，再运行精确 source。** 这是一条待准入的验证路径，不是已通过的隔离实现，也不要求现在购置设备或创建环境。

| 路径 | 可行性与边界 | 本轮决定 |
| --- | --- | --- |
| 当前账户/会话内继续改变量、进程组或私有 bootstrap | 无新机制证据；Q1 负向不能靠组合更多变量消除。现有 reader 环境模型也只接受 `DedicatedGuest` / `DedicatedAccount` | 停止试探；若提出新的隔离方法，先审机制及模型适用域，不先跑旧程序 |
| 同一 Mac 上独立账户的正常图形登录 | 候选 `DedicatedAccount`；可能分开用户域和登录命名空间，但仍共享 OS、系统服务、磁盘及设备；不能由“另一个 UID”推导不影响当前会话 | 必须先接受账户/登录范围变化，并证明无需退出当前 Agent、无跨账户写入和输入服务干扰；不满足即拒绝，不以 SSH shell 代替图形登录 |
| 独立 macOS 系统中的专用图形登录 | 可评估专用 guest 或独立设备中的专用账户，减少与冻结主机的共享面；实际环境目前不存在或未确认 | 若环境边界获准，优先评估这一隔离方向；创建、下载、启动、共享目录/剪贴板/输入桥接和载体传输均须另列范围，不默认 VM 或远端已可用 |

Apple 的[登录会话文档](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPMultipleUsers/Concepts/SystemContexts.html)区分图形与远程 shell 上下文，也列出跨会话共享文件等通信方式。因此以上账户路线只提供待审边界；其在当前 OS 上的实际隔离必须实测。这是依据平台文档和项目 gate 的设计推论，不是当前机器的新实验结果。

候选环境必须先给出实际 OS build、host/process 架构与执行方式、文件系统及大小写语义、账户/登录/服务域、业务路径和共享资源清单。与生产请求不匹配的环境不能生成通配资格；VM 通过不自动覆盖裸机，另一个 OS build 也不自动覆盖本机。若现有精确环境键不能表达必要差别，先审合同/模型变更，不合并为已有条目。

| 顺位 | 验证内容与产物 | 有界方式与停止线 |
| --- | --- | --- |
| Q2-E0：环境书面准入 | 固定实际候选、待执行命令/工具版本、数据与服务域、共享面、资源预算、失败保留位置及仅实验进程的收尾方案；明确哪位操作者完成图形步骤 | 仓库审查可先做；环境尚未存在或参数未定时到此停止，不先建账户/guest 或传输冻结载体 |
| Q2-E1：隔离验证 | 获准后用独立合成探针核对 Foundation 的实际读写位置、偏好域、服务连接与客户端归属；核对两侧输入源/注册状态、进程会话及明确列出的跨域写入面。需观察图形客户端路由，单纯路径字符串不足 | 一份脚本清单一次、串行；单探针建议不超过 60 秒、该批最多 10 分钟，资源上限/超时收尾在命令确定后单独批准。禁止加载 source/其 dylib、真实 DB 或改冻结路径；未知/越界立即停止、保留，不重跑 |
| Q2-E2：精确程序前置核验 | 复验并经单独批准复制历史精确载体，按候选环境固定路径建立全新合成 home/receipt；核对签名/完整树、owner/mode/link、双 gate 预期和完整矩阵输入。所有 fixture 生成能力先评审 | 只处理新实验对象；副本与历史身份不符、需要注入/重签名或借用真实 receipt/inode 即停止；不为适配环境修改 source |
| Q3：完整资格矩阵 | E0/E1 隔离证据审阅通过且 E2 身份成立后，单独批准下文 A4；正常 UI/客户端、学习、删除、退出重开及前后状态链逐行取证 | 先做一个兼容性后置状态样本；失败先诊断，不继续启动后续行。首行成功仅证明该行，剩余矩阵另给精确命令、人工步骤与预算；不得用拆行绕过完整专项授权 |

E1 的探针只能证明所列隔离行为，不能证明 source 正常运行；E2 的 gate 核对也不是 Q3 资格。隔离准入需独立于待证明的旧程序运行成立，避免“先运行再看是否伤到现场”的循环。失败收尾不能依赖停止用户会话或恢复冻结资产；无法限定收尾对象时不启动。

本次的下一决策点是**是否允许评估一个实际独立图形登录环境，以及具体是哪一个**；在环境未选定前不申请笼统 A3/A4，也不新增占位 harness。即使 Q3 将来通过，仍需独立审阅原始证据、建立可信目录、闭合策略新鲜度与本次源 schema/proof 绑定；不会由环境或矩阵通过直接开放最后 marker。

### Q2-E0 决策：保持当前账户与会话边界

2026-11-01 项目所有者在候选方向询问中明确选择“继续保持当前账户与会话边界”。此前的“继续推进”据此只覆盖仓库审阅与方案工作，不解释为创建账户、启动独立系统或切换登录的授权。环境选择已收口为保持现状，**E0 未达到可执行准入，E1/E2/Q3 暂不推进**；不再将选新环境作为本轮待答事项。

当前源码仍从 Foundation 用户域推导业务数据，outer gate 从该数据根反推同一 home 的固定双 bundle。该约束与已冻结 Q1 负向结果没有改变；不能在同一账户临时替换固定路径、修改原程序或借用旧 receipt 构造隔离。本轮未扫描账户、输入源或冻结载体，未执行新的路径/服务探针；不提供含未定账户、home 或服务域占位参数的“待执行命令”。

只有项目所有者之后改变环境边界，或出现同时满足四项 Q2 要求的新机制证据，才重新进入环境审查。此前表格保留为条件路线而非当前执行队列；源正常运行资格和最终取消继续关闭。后续可独立推进的仓库项见[源库准备设计的内部故障验证准备](../remediation/macos-wal-source-preparation-design.md#保持当前会话边界后的仓库工作顺位)，其结果不补 Q2。

### Q3：精确副本资格矩阵——仅在 Q2 成立并单独授权后执行

1. 只读复验历史 source manifest、完整文件树和双程序签名；固定本次 source manifest/双 tree/可执行文件及架构签名标识，不仅检查版本号。漂移即停止，不重新签名或修复原件。
2. 另行获准后复制该精确载体到唯一新实验根，复制前后验证内容与签名；保持相对 bundle 布局，记录副本的新物理身份。禁止使用硬链接、克隆真实用户库或将旧 receipt 中的真实 inode/root 原样移植到实验。
3. 由仓库事务原语和受审 fixture 生成器在合成根生成新 operation/root 绑定的场景；不改活动真实状态。生成器及命令尚需实现评审，不能假称现有脚本已支持全部场景。
4. 逐场景先核对两层 gate 的预期，再正常启动两个精确旧程序；在单独授权的人工输入客户端中完成合成输入、选择与学习，正常退出后重启两个程序。不默认自动点击、合成按键或强制 kill。
5. 每行均须得到下表证据。失败行及未知结果保留，不复跑覆盖；后续场景只能在已证明双端静止且 fresh 授权仍有效时开始。

## 最小完整资格矩阵

以下是覆盖要求，不代表现有工具已能运行。每个维度都必须在覆盖清单中点名，不把单一 happy path 泛化到全部状态。

| 场景/维度 | 正向或负向要求 | 必需证据 |
| --- | --- | --- |
| 维护前取消与维护后完成等价收尾 | 无新 data receipt；原 outer 合法终态，已释放时活动 data 槽为空 | 两个原始程序的正常 gate、实际 runtime 打开、再学习和重新启动；维护前后逻辑内容对照 |
| outer 三类旧终态 | `completed`、`aborted_preserved`、`rolled_back` 分别验证 | 受审合成 receipt，合法程序身份/root 绑定；不能伪造失败原因 |
| 前驱组合 | 无 data 前驱、outer/data ID 不同、旧 v1/v2 历史、重复取消 | 新 reader 精确识别 lifecycle 与 legacy/data 前驱；原件与索引保持 |
| 中间状态 | 准备 marker、取消 marker、部分封存、未知临时对象 | 原 source 按其旧合同拒绝不允许的活动状态，且拒绝前没有业务 DB 写入 |
| 证明/索引错误 | 缺失、错 hash/inode、错 source/schema、错 proof/root、祖先漂移 | 新 Installer/issuer 拒绝；不要求旧 source 理解它从未支持的取消 proof 格式 |
| 旧 runtime 数据语义 | 合成选词/WAL、新词学习、删除/tombstone、配置、同步投影 | 旧 runtime 正常读取/学习前后与重启后的语义断言；同步仅合成离线数据，不连接服务 |
| 后续升级链 | 取消后再准备→新 v1→真实数据终态释放 | 先前取消证明、旧 receipt、保护快照与历史原件不被覆盖；不重用冻结 operation |

先建立隔离的兼容性后置状态样本，验证精确旧程序能正常运行；此样本属于资格试验输入，**不是取消事务成功证据**。不能为了启动旧程序，先给真实取消协调器塞入合成合格 issuer 并释放 marker，再用启动成功反证 issuer 有效。随后才设计可信 issuer 将兼容性覆盖与本次完整 proof/family 关系关联，并在独立合成事务中验证最终释放。这两个阶段都不能代替真实用户操作的授权。

## 证据与失效条件

每次运行应有独立 run ID 和不可覆盖的清单，至少含：

- 仓库工具提交、source release/manifest、两个 bundle 与 dylib/资源树摘要、签名标识、CPU 架构、macOS build 和实际测试环境身份。
- 实验根与程序/数据/历史槽的物理身份、owner/mode/link 校验；合成数据生成规则与 schema 的独立实测来源，不能从 target schema 猜 source schema。
- 每行完整命令、实际启动路径/PID/阶段、前后 gate 结果、正常客户端操作证据、正常退出及新进程重开证据、有限且无真实用户内容的输出。
- DB 学习前后逻辑摘要、tombstone 与配置/同步投影断言；原历史私有材料的 inode/hash 保留检查。合法学习改变 DB 字节，不用旧 DB 物理 hash 封死后续运行。
- 当前 proof、source family/schema 与资格覆盖行的匹配规则、证据存放与信任来源。人工文本 `passed`、目录中的自报 JSON 或类型构造成功不能作为信任根。

source/签名/架构/schema/OS 覆盖条件变化、缺行、证据被替换或不可验证均视为 unavailable。生产 issuer 的存储格式、可信生成/读取方式和有效期尚未批准，不在本批实现；逐检查点仍须 fresh 核验当前 proof、真实产品、静止、root 和最多 300 秒的内存任务授权。不能把长资格矩阵塞进这 300 秒任务内，也不能自动续权。

## 授权清单

授权逐包生效，不将“同意方案”解释成全部运行授权。每包执行前必须写出精确路径、命令、环境、影响、停止条件和保留方式；参数未定的阶段不得执行。

| 包 | 操作与影响 | 当前状态/授权需求 |
| --- | --- | --- |
| A0 | 仓库代码/文档只读审计、方案文档、降载文档检查 | 本轮已授权并完成；不产生程序资格 |
| A1 | Q1 最小 Foundation 命令行探针的编译与短命执行，仅新实验根与子进程环境 | 已单独批准并执行一次，重定向拒绝，授权已消费、材料保留；不含任何旧程序/库、GUI、输入注册、Keychain 或会话操作，不复跑 |
| A2 | 只读复验精确 release 源的 metadata/hash/codesign；独立复制整份载体 | 只读核验本身不构成系统 mutation；复制冻结载体必须单独授权。源与目的地、保留项、容量和核验命令须先固定；本轮两者均未执行 |
| A3 | Q2 可能需要的会话/服务/输入命名空间操作 | **未有可批准的具体方案，不执行。** 不请求笼统授权，不新增用户/切换登录，不以 VM 为默认后备 |
| A4 | Q3 正常 Manager/InputMethod 启动、选择输入源、人工输入、正常退出与重启 | Q2 通过后才可单独申请；只限实验自己的进程与合成数据。自动输入、强制终止、超时清理须另列明确操作，不能隐含在 harness 中 |
| A5 | 证据生成器、可信 issuer/reader 与最终取消产品入口的仓库实现 | 只读 reader 与合成负向测试已获准并实现；生产目录为空。writer、issuer、策略新鲜度及最终入口仍须单独批准，禁止默认合格实现；实机最终 marker 释放仍需独立操作授权 |
| A6 | 实验副本、合成 DB、日志或服务的清理 | 默认原样保留；删除/停止只能针对登记的实验对象逐项授权，绝不清理冻结材料 |

## 降载与本轮验证

编译、测试和检查均使用 `./scripts/run-low-impact.sh`；Cargo/libtest/Go 预算为 1，macOS 后台调度，不并行运行重型任务。该入口不提供 CPU/RSS 硬配额。Q1 只允许短命程序；完整资格矩阵开始前须另给资源预算、每批规模与停止方案，不能让降载后超时被当作通过或自动放宽现有任务期限。

工具静态检查与 runner 拒绝路径完成后，本批已在单独授权下串行完成 A1，并只读复核结果，实际记录见[本周记录](../devlogs/2026-W42.md)。没有启动 source 或取得程序资格。A1 排除了本次变量方案，A3/Q2 仍是完整资格的阻塞，A2/A4 未放行；A5 只批准上述仓库 reader 范围，不扩张到生产接线或真实操作。

## 取消兼容专题的历史评审摘录

下列内容保留[取消兼容专题](../remediation/macos-preparation-cancellation-compatibility.md)当时的实施判断与会话限制，日期以各原批次为准。

截至 2026-10-12，取消核心/产品组合、静止与任务授权、只读 UI、取消 Executor，以及新准备/交接、同锁程序/data/终态接续与进展态恢复均已接线；完整 handoff/封存可通过接续 action `10` 重新授权。新准备/取消 dispatch、独立旧程序资格与 WAL/pager 内部断电仍开放，最终取消 marker 仍受资格约束，B 段未退出。各日期记录保留当时事实；继续保持现有账户与 Agent 会话，当前顺位见 [current](../status/current.md)，本批记录见 [W42](../devlogs/2026-W42.md)。

需先完成核心纯记录/实物证明与故障矩阵，再接真实 outer/Executor 和只读 UI，最后做独立程序副本资格。UI 在维护后提示“完成安全准备后取消”，中断/busy/不兼容均显示仍需恢复，不显示取消成功。新增 UI action 的映射依已批准合同另行固定，不能提前暴露未获资格的按钮。

B 段仍未退出；本补充获确认也不等于产品已支持取消。真实源码/旧二进制若不能满足任一前置条件，应保留阻断并回报设计差异，不削弱 v1 gate。WAL/pager 内部真实断电资格、C–D 产品接线、REV-01/REV-02 和所有冻结现场停止线保持。

## 2026-10-05 资格前置审计与当前会话约束

本轮只读盘点发现本地保留 build 35–40 的历史 release 装配。既有 `verify_historical_product_root` 对六份 release 的完整文件记录、版本、许可证和运行资源关系均通过；这不是旧程序运行资格。当前绑定的 source 39 原始 release 仍可定位，完整摘要与签名核对结果保存在 [W41](../devlogs/2026-W41.md)。35–38 的存在不能代替 source 39；同为 39 的普通装配与 release manifest 不同，也不得混用。原始 39/40 仍冻结，本轮没有复制或运行它们。

### 已查明的执行约束

- [旧 FFI 的外层 gate](../../crates/ime-ffi/src/product_install.rs) 从 `current_exe` 推导运行身份，要求进程位于固定用户域双 bundle 的 `Contents/MacOS`，再核验完整 tree 与签名。外置 probe 即使链接精确旧 dylib，也不能取得相同的正向运行身份；把 probe 插入 bundle 或重新签名会改变被验证对象。
- [Manager 正常启动](../../apps/radishlex-manager/macos/Runner/AppDelegate.swift)和 [InputMethod 正常启动](../../platforms/macos-imk/Sources/main.m)均先执行 outer/data 两道 gate。InputMethod 随后创建 `IMKServer` 并进入 `NSApplication` 会话；仅重定向 Foundation home 不能证明 GUI/InputMethodKit 命名空间已隔离。
- 既有 validation host 只验证指定 v1 candidate/PostSwitch 数据；包内 FFI smoke 可以补充存储与学习证据，二者都不替代原始双程序的正常 gate、打开、再学习和重启。只读校验或退出码不能直接生成 `CancellationSourceQualification`。

### 当前会话约束与可继续范围

项目所有者已明确拒绝新增 macOS 用户或切换登录账户：操作成本过高，且会打断当前 Agent 会话。原独立账户建议撤回，不再作为下一步或资格工作的必要环境条件；本轮没有创建账户、切换会话或制作程序副本。后续工作须保持当前账户和 Agent 会话连续。

1. 仓库内继续推进合成数据的协调器回归、失败关闭检查及产品接线准备。真实旧程序资格尚缺时，最终 marker 与取消按钮继续阻断；这个运行资格缺口不阻止不依赖它的仓库工作。
2. 在当前会话可执行的 headless 验证中，既有 validation host 与 FFI smoke 只能证明各自的数据验证/存储/学习范围；使用精确冻结程序或 dylib 的副本仍须单独明确范围。不得将临时 HOME、外置 probe、注入/补丁或重新签名当作原始双程序正常启动的等价证据。
3. 原始双程序的正常 gate、打开、再学习、重启资格保留未完成。当前尚无经验证的无干扰执行方案，不自动在工作会话启动旧 InputMethod，也不将其他账户、虚拟机或新环境作为默认替代要求。后续若确需实机动作，应先形成保持当前 Agent 会话的具体方案，再明确目标、影响和授权。
4. 原有资格矩阵、精确 source/schema/proof 绑定与证据失效条件保持。静态资产检查、合成结果和 headless 子项不得升级为完整生产资格；不能为了继续开发而增加默认合格提供者或减弱 gate。

本轮落实的是资产定位与执行边界审计，以及按项目所有者要求撤回不合适的环境建议。没有新生产资格、dispatch/UI 或 B 段退出结论；冻结原件、真实数据和既有现场停止线保持，仓库实现授权继续有效。

## 2026-10-17：独立 source 39 资格方案复核

项目所有者确认没有备用 Mac 或独立 macOS 环境，继续保持当前账户、Agent 会话和冻结现场。新增[资格执行方案与逐包授权清单](../remediation/macos-source39-qualification-plan.md)，固定精确历史 source 身份、矩阵、证据与失效规则。单独授权的 A1 短命 Foundation 实验已经执行：仅设置 `CFFIXED_USER_HOME` 后 8 项路径仍位于真实用户域，按合同拒绝并保留材料，不复跑。当前变量方案不能提供数据隔离，也未证明正常 IMK/GUI 会话隔离；不进入复制/启动 source。随后按批准的[证据 reader 合同](../remediation/macos-cancellation-qualification-reader-contract.md)实现只读核验及合成负向测试；生产目录为空，报告不生成资格对象。writer、生产 issuer 与最终入口仍须独立批准，最终 marker 保持阻断。
