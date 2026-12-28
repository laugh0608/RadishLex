---
maintenance: living
status: blocked
statusNote: 只读 reader 已实现，缺少受信当前策略来源和生产签发方。
---

# macOS 取消资格证据 reader 合同

本文定义准备取消所需独立程序资格证据的只读 reader，供 Installer、验证与安全边界维护者审查。状态：**2026-11-01 路线复审及 F0 来源核查完成，可信当前策略来源未选定；只读 reader 已实现，生产审阅目录为空，未接生产 issuer，最终取消门禁保持关闭。** 本文不授权采集证据、运行 source、操作冻结资产或释放 marker。

当前资格绑定[实际前驱](macos-preparation-cancellation-compatibility.md#旧程序资格与验证出口)。[旧版本隔离评审](macos-source39-qualification-plan.md)仅用于追溯限制和覆盖要求。A1 已证明本次仅设置 `CFFIXED_USER_HOME` 的样本未达到路径隔离要求；Q2 仍阻塞。设计 reader 不能消除这个缺口。

## 目标与职责

reader 回答三个问题：证据是否来自明确批准的来源、内容是否完整且未变、覆盖是否与指定 source/schema/环境及取消场景相匹配。它不回答“此刻可以移走 marker”，不产生可保存后重放的资格令牌。

| 层 | 负责 | 不得代替的条件 |
| --- | --- | --- |
| 证据采集与人工操作记录 | 在获准隔离环境中记录精确旧程序的实际行为、合成数据语义和失败样本 | 命令退出、PID 或截图单独不能证明完整主路径 |
| 审阅与可信目录 | 审查原始证据、采集器和覆盖，批准精确证据包摘要及适用域 | hash 只能检验内容，不能自行证明实验真实发生 |
| 只读 reader | 严格解析、核验信任引用和文件实物，计算缺失覆盖及请求匹配 | 不能创建 `CancellationSourceQualification`，不能打开真实业务 DB |
| 未来 issuer | 在当前有效策略下，将匹配证据与本次完整 proof、源 family/schema 及新鲜观察绑定 | 不能把 reader 的完整报告、人工通过文字或结构构造成功直接当作资格 |
| 既有协调器与产品观察 | 持续双 guard、任务授权、真实程序/root/静止、源等价与 marker 事务 | reader 不取代任一现场检查，不持久化或修改旧 v1 回执 |

现有 [qualification 类型与 authority](../../platforms/macos-product/install-coordinator-adapter/src/cancellation_release.rs)只校验结构和精确对象相等；`from_verified_source` 不是验证器。[核心 release](../../crates/ime-product-upgrade/src/cancellation_release.rs)和[marker 持久化检查点](../../crates/ime-product-upgrade/src/cancellation_release_persistence.rs)的既有边界保持。

## 证据来源与信任起点

### 选定的首版设计：随受信产品固定的审阅目录

不新增远程证据服务、运行时公钥下载或自建签名基础设施。首版采用经代码审查和项目所有者批准、随受验证 Installer 产品固定的只读目录；它把精确 pack manifest 摘要与适用 source、覆盖策略及审阅记录关联。这里的“目录”是可信策略记录，不是任意文件夹。

- 产品边界先验证当前 Installer/target 及其封装身份，再向 reader 提供固定的策略对象。未来实现的生产构造入口不能让调用者直接塞入任意目录或把普通 JSON 反序列化为可信策略。
- 目录条目包含 `policy_revision`、`entry_id`、证据 manifest SHA-256、精确 source/环境键、覆盖 profile、采集器版本、审阅记录摘要和显式撤销集合。全部是精确匹配，不支持版本范围、任意 schema 或通配 OS。
- 证据包可存放在明确选择的本地私有根；这个路径只是未信任的查找位置，owner/mode 正确也不使它可信。只有与受信目录中批准的 manifest 完全匹配，才能进入覆盖核验。
- 不从环境变量、用户设置、CLI 的 `trusted=true`、同目录签名/公钥、旁路 sidecar 或网络响应加载信任根。包内自报的批准人、签名和 `passed` 文字均无授权效力。
- 测试目录和合成 provider 只存在于隔离测试配置；生产审阅目录当前为空。测试成功不得生成或提交生产条目。

审阅目录的可信度来自受信产品及实际证据审阅，不来自 SHA-256 的“自认证”。攻击者若能替换整个受信 Installer 或控制当前进程，已超出 reader 的文件完整性防护范围；不能宣称本设计防御了该情形。

### 证据进入目录的条件

一次审阅必须同时看到：独立运行环境与数据/会话隔离准入、精确原 source 身份、采集器代码与命令、每个覆盖行的原始材料及结构化断言、失败/重试记录和清楚的适用范围。审阅记录须可追溯到明确批准，且绑定最终 pack manifest 摘要；不会因为某次矩阵自报全绿就自动加入目录。审阅记录在 pack 外独立保存，由受信目录同时固定它和 manifest 的摘要；manifest 不反向包含该审阅记录文件或摘要，避免循环绑定。

原始记录只使用合成身份和数据。脱敏发生在归档审阅前，脱敏规则与对应原始证据的受控核对过程进入审阅记录；不能在 reader 验证后临时删改证据。缺乏可审查原始依据时不准入。

reader 在 manifest 内验证结构化事件、预期/实际断言及样本链，附件按闭合清单验证字节摘要和实物身份；它不把任意日志、视频或附件脚本自动解释成行为事实。结构化记录与原始附件之间的真实性核对属于独立审阅，随后由固定 manifest/附件摘要保全；测试目录不能替代这次审阅。

| 材料 | 可支持的结论 | 能否单独进入完整资格来源 |
| --- | --- | --- |
| 精确 source 的正常 Manager/InputMethod 实际运行材料 | 指定环境下的双 gate、真实 runtime、客户端学习与重启 | 仍须完整矩阵、原件关联和审阅 |
| 严格实物/hash/codesign 记录 | 程序身份和完整性 | 否，不证明运行行为 |
| 合成协调器测试与故障矩阵 | 事务和拒绝规则 | 否，不证明旧程序正常运行 |
| validation host、FFI smoke、路径探针 | 各自定义的局部行为；A1 是负向可行性结果 | 否，不提升为正常双程序资格 |
| 人工文字、截图、PID、退出码 | 补充上下文或特定人工步骤 | 否，缺少独立语义及完整链时拒绝 |
| 历史已冻结现场的分散记录 | 对应历史事实 | 不拼接为本次独立连续实验，不重新读取或复跑它们来补齐本设计 |

## 输入、输出与只读边界

以下为协调层 Rust 内部合同，不是新 FFI ABI 或产品命令。实现入口为 [`qualification_reader::review_evidence`](../../platforms/macos-product/install-coordinator-adapter/src/qualification_reader.rs)，请求由 `CancellationEvidenceRequest::new` 从严格核心 proof 派生。

输入分为四组：受信策略及产品绑定、明确指定的证据根、待匹配的精确 source/运行环境、从既有严格核心 reader 得到的本次 proof 描述。缺少 proof 时可以只做证据审计，但不能输出“本次场景匹配”。

reader 返回 `EvidenceReview`：安全读取完成后包含策略/条目/pack 摘要、文件身份观察、source/schema/环境键、逐行覆盖及请求绑定；覆盖缺失保留逐行结果，其余错误在最先失败处返回固定原因，不暴露不可信内容。报告状态只有 `rejected`、`reviewed_unbound`、`reviewed_matching_request`；后两者均不叫 `qualified`。实现不提供报告序列化、可信目录的公开构造或资格转换入口，旧报告不能进入后续授权判断。

reader 不创建目录、guard、日志或修复文件，不执行包内命令，不打开 SQLite、不装载 dylib、不启动 source，不修改偏好、输入源、receipt、index、marker 或任务期限。输入包不存在时报告缺失，不扫描其他路径寻找“最近一次通过”，也不联网补齐。必要日志由上层输出固定原因码和非敏感计数，不输出真实路径、proof 内容、DB 内容或凭据。

## 证据包的逻辑格式

首版 reader 接受 `radishlex-cancellation-qualification-evidence-v1`，仅在测试中构造合成包；没有生产 writer 或已准入真实证据。采用严格 UTF-8 JSON manifest 与精确列出的普通文件，拒绝 BOM、重复键、未知字段、错误类型、超界整数及非整数数值。摘要针对原始文件字节，不采用会吞掉未知字段或重复键的“规范化后等价”。manifest 摘要存放在受信目录，避免自摘要循环。

| 字段组 | 必须绑定的内容 |
| --- | --- |
| 包与采集 | 格式、唯一 run ID、采集器 source commit/可执行摘要、协议版本、命令清单摘要、采集环境准入记录；时间仅作记录 |
| 精确程序 | source release、完整 product manifest 摘要、Manager/InputMethod 完整 tree、可执行文件、dylib/资源及各架构签名标识；不只记录版本号或 Team ID |
| 环境 | OS build、CPU 架构及原生/转译运行方式、文件系统类型/大小写语义、隔离方法及获准环境证据；不记录真实用户名 |
| schema | 从该精确 source 与合成源库独立测得的 schema、测量方法和输出引用；target schema 不充当 source schema |
| 样本 | 合成数据配方与摘要、初始状态、预期变化、实际逻辑断言、单次运行链和前后文件身份；不包含真实用户库 |
| 覆盖行 | 唯一 case ID、明确维度、前置条件、预期允许/拒绝、实际结果、原始文件引用与独立断言引用、结束状态 |
| 文件清单 | 受限相对路径、类型、字节数、SHA-256、内容角色；包括审阅所需日志/结构化观察/合成数据材料，缺一不可 |

实验文件 inode/root 只用于证明同一次采集的连续性，不要求部署后的用户 root 与实验 inode 相等。程序内容身份必须相等，部署实物的物理身份由当前产品观察独立验证。禁止将实验 receipt 的 operation/root/inode 复制到真实 proof。

程序内容及启动事件的结构化路径相对于各自 component 的 bundle，例如 `Contents/MacOS/radishlex_manager`；bundle 名和用户目录不进入此相对路径。实际固定路径启动及其来源仍须由原始材料、双 gate 与环境准入审阅证明。reader 只校验这些记录和附件，不沿记录的程序路径访问实物。

首版解析上限固定为：manifest 1 MiB、覆盖行和附件各最多 4096 项、相对路径最多 180 字节、JSON 深度 16、单附件 16 MiB、含 manifest 总计 256 MiB。流式散列、单线程读取，不把全部附件载入内存。超过上限报 `resource_limit`，不静默截断、跳过或自动拆包；如果真实采集材料需要更大预算，先修改和审查合同。大视频等外部引用不算已读取证据，不能以 URL 代替必需文件。

## 覆盖与匹配规则

覆盖 profile 来自受信策略，不能由证据包自选较弱 profile。首版要求[资格矩阵](macos-preparation-cancellation-compatibility.md#实际前驱资格矩阵)的全部适用行，并按下表明确维度。不是把若干“包含过某个标签”的行当作完整笛卡尔积：profile 必须列出每个适用组合的固定 case ID、前置与断言；尚未枚举清楚的组合视为缺失，不能留 `other` 或 `not_applicable` 通配。

| 覆盖组 | 必需维度与断言 |
| --- | --- |
| 兼容后置状态 | 维护前取消与维护后等价收尾；无新 data receipt；旧 outer 的 `completed` / `aborted_preserved` / `rolled_back` 各合法终态 |
| 历史组合 | 无 data 前驱、outer/data ID 不同、旧 v1/新 v2 生命周期前驱、重复取消；声明不适用须由 profile 固定原因，不能由运行时结果决定 |
| 正常双程序 | 原始 Manager 与 InputMethod 各自正常启动、两道 gate、实际 runtime 打开；正常客户端合成输入/选择/学习，正常退出、新进程重开及重开后的语义断言 |
| 数据语义 | 合成 WAL、新词学习、删除/tombstone、settings、离线同步投影；维护前后等价与随后合法学习分别断言，不要求学习后 DB 字节仍相同 |
| 阻断状态 | 准备/取消 marker、中间封存、未知临时对象；旧 gate 的预期拒绝必须发生在业务写入之前，不能只看错误文本或进程退出 |
| 新 reader/issuer 拒绝 | 缺失/错 hash/inode、source/schema/proof/root/祖先错配、索引错误、混入未审包；旧 source 不被要求理解新增证明格式 |
| 后续链与恢复 | 取消后再准备→新 v1→数据终态释放；保留先前 proof、receipt、保护快照；marker 移动边界中断后重新授权及逐检查点资格复验 |

正常运行材料至少关联启动路径、验证后的可执行身份、进程实例/启动顺序、gate 观察、客户端步骤、前后逻辑状态与退出/重启。PID 可以复用，不能只用 PID 证明新进程；采集器版本、进程启动标识和事件次序须一致。录像或文字描述不替代存储语义断言。

同一 case 的全过程必须来自同一个已绑定样本链；不能将 A 样本 gate、B 样本学习和 C 样本重启拼成通过。多个 case 仅可在同一受审 pack 中按相同 source/schema/环境/profile 汇总，reader 不自动合并多个零散包。保留失败尝试和重试关系，不用最后一次绿色覆盖前面的失败；预期拒绝行实际拒绝可以通过，实际允许则失败。

## 独立资格与本次 proof 的连接

长期兼容性证据证明的是“精确程序在明确场景类别中具备某种行为”，不会预先知道未来用户的 operation/root。reader 只能从已严格解码的本次 `CancellationReleaseReceipt` 派生场景：source、target、维护前后、旧 outer 终态、data 前驱有无及关系、生命周期版本与 source family，随后与 profile 的精确行匹配。

- reader 不接受调用者提供的 `covered=true`、旧版本号字符串或任意 case ID 作为场景判断；取值必须来自验证过的 proof 和产品/环境上下文。声明 source tree 与 manifest 不一致即拒绝。
- 当前 proof 的 canonical bytes/摘要、完整 typed source、data root、旧 outer/data、family 和索引关系留在请求绑定中；不能只按 operation ID 匹配。实验的 operation 不与真实 operation 作相等匹配。
- 有 snapshot schema 时须与证据支持的 source schema 严格相等。维护前无 snapshot 时，不从 target schema 猜测，也不把缺失 schema 当通配；必须有来自当前 exact source family 的受信 schema 观察。[源 schema 观察合同](macos-source-schema-observation-contract.md)的生产生命周期与 reader 绑定已于 2026-10-27 获批并实施为库入口：源侧仅字节读取，私有副本完成 WAL/SQLite/layout 验证、处置与完整 proof/任务复核后，内部能力一次性补齐请求 schema。外层编排先初审受信包；当前空 catalog 会在创建副本前拒绝。普通 reader 仍不写副本，缺少 snapshot 且没有受信观察时继续返回 `SchemaObservationUnavailable`；`90e7717` 已通过完整常规及适用可靠性门禁，真实用户源观察仍未授权或执行。
- 源内容等价、当前程序及静止来自既有核心和产品观察，reader 不重新实现源库验证。合法学习后的历史查询不被旧 DB hash 封死；尚待释放的当次 family 则仍受现有 proof 规则约束。
- 为避免循环证明，独立兼容性实验先验证隔离的后置状态样本；不得先用假 issuer 释放真实 marker，再用启动成功为该 issuer 背书。

未来 issuer 即使获得 `reviewed_matching_request`，仍须在 `QualifiedSource` 的每个实际回调重新核验证据、当前策略与当次任务绑定。包括 `Begin`、`SourceVerified`、marker 移动/同步各检查点及 `Released`；恢复路径同样不得复用前次报告。保持外层→内层连续 guard、最多 300 秒且可撤销任务以及 provider 前后的产品/静止复核。资格矩阵在任务外预先采集，不能在这 300 秒内现场运行，也不能自动续权。

## 文件实物与读取一致性

reader 通过目录句柄逐级读取明确根，拒绝根/祖先或条目的符号链接、`..`、绝对路径、路径别名、大小写/Unicode 归一化冲突、包内跨文件系统挂载和特殊文件。根及包内目录必须为当前用户所有、`0700`；普通文件为当前用户所有、`0600` 且 link count 为 1，合成二进制材料作为不可执行附件保存。根外系统祖先按受信系统目录/带 sticky 位的临时父目录规则分别验证，不把 `/private/tmp` 错当作用户 `0700` 目录；附加 ACL 若扩大访问或无法严格判定则拒绝。证据打包器必须在审阅前满足此形状，reader 不改权限或搬动文件。

文件清单严格闭合：未知文件、临时对象、重复路径、缺失附件均拒绝；不读取包内自带的脚本或链接来“补全”结果。每个已打开文件核对 descriptor 对应的 device/inode/owner/mode/type/size，与清单字节数及 SHA-256 对照，读取后再次核对；根和祖先在调用结束重新检查。相同字节的 inode 替换仍是本次读取漂移，失败关闭，不重试到恰好成功。完整性依赖摘要与受信 manifest，metadata 不是内容验证的替代。

上述规则针对新证据包，不授权整理旧实验根。A1 根没有这种生产 pack，也不会被修改成这种形状。writer/采集器输出到 reader 格式的流程与真实实验均需后续另行批准。

## 拒绝分类及映射

reader 的内部原因应比现有四类 qualification 错误更具体，供诊断与测试；未来 issuer 才负责映射。任何 reader 拒绝都不产生资格对象，不自动修复或寻找替代来源。

| 内部原因 | 判据举例 | 未来 authority 映射 |
| --- | --- | --- |
| `untrusted_source` / `missing_evidence` | 无受信目录条目、只有自报通过、没有必需原始记录 | `Unavailable` |
| `coverage_missing` / `environment_unsupported` | 缺行、skip、未证明隔离、OS/架构/profile 不匹配 | `Unavailable` |
| `policy_unavailable` / `revoked` | 当前策略身份不明、明确撤销或新鲜度前提无法满足 | `Unavailable` |
| `schema_unsupported` | 源 schema 无证据、缺独立测量或超出受审集合 | `UnsupportedSchema`；仅待采集的当前 schema 观察缺失可为 `Unavailable` |
| `identity_mismatch` / `evidence_changed` | source/proof/family 错绑、hash/inode/权限/祖先漂移 | `EvidenceChanged` |
| `malformed` / `resource_limit` / `io_failure` | 非法格式、未知/重复键、越界、读取失败 | `VerificationFailed`，保留细分原因 |
| `assertion_failed` / `contradictory_run` | 结果与原始断言矛盾、链不连续、正负预期不符 | `VerificationFailed` |

同一调用出现多个问题时，未建立信任/完整性前不将内容解释为可信覆盖结果；完成安全读取后可以报告全部缺失覆盖。I/O 失败、超限或 deadline 到期不能伪装成“没有证据”后走默认允许。恢复任务无证据时保留当时实物位置；若 marker 已移动后新鲜核验失败，报告已有核心错误及实际状态，不承诺无条件搬回或对用户显示取消成功。

## 新鲜度、撤销与明确未解决项

每次 reader 调用重新核验固定策略身份、撤销集合、包实物和请求，不保存允许布尔值。source、schema、OS build、CPU 执行方式、采集协议、覆盖 profile 任一变化都需要新条目。时间戳仅用于审计；本版不设置一个任意天数 TTL 来冒充安全有效期。

离线固定目录只能执行它已知道的撤销，无法保证旧 Installer 得知后来撤销；本地墙钟或文件 mtime 也不能证明策略是最新。这是生产 issuer 的开放阻塞，不能用目录版本自报值或普通用户文件中的最低版本解除。未来 A5 必须单独批准策略更新/防降级或每次运行的新鲜批准来源；在该机制成立前，reader 最多给出只读报告，不能支撑生产最终取消开放。

当前尚缺三个独立条件：本次实际前驱双程序的独立正常运行证据、无 snapshot 时对当前源 family 的生产 schema 观察及验证、生产策略新鲜度/撤销合同。本批生产观察库与 reader 绑定已实现，但只有合成验证；库实现不授权真实敏感副本或生产读取，也不能消除上述阻塞。

### 2026-10-27 新鲜度方案复核（待决策，未实施）

本轮确认不能把既有最多 300 秒的操作授权解释成“资格策略最新”：前者表达用户允许本次动作，后者需要独立可信来源说明此 source/profile/证据包现在仍获准。四项确认、近期文件时间、可写的最低版本文件或“已下载最新版”文字均不能补足这一来源。

| 路线 | 能证明什么 | 当前决定 |
| --- | --- | --- |
| 随 Installer 固定目录，完全离线 | 此受信构建内固定的条目及已知撤销 | 保持只读报告；不能独立证明未来没有新撤销，不开放 issuer |
| 每次维护任务取得独立的新鲜批准 | 若可信来源和传递机制成立，可绑定精确 Installer、策略、pack/source/环境与本次 proof/任务，限定该次维护 | 作为受控维护的优先讨论方向；批准者身份、来源可达性、不可伪造绑定、撤销、重放与离线失败语义仍须先定合同，不能先写一个默认批准 provider |
| 引入在线策略/撤销服务或受保护防降级状态 | 可为后续公开产品提供不同的新鲜度机制 | 涉及服务信任、网络/密钥/平台持久状态与支持成本，超出本批；不悄悄接入同步服务器、Keychain 或自建签名基础设施 |

受控人工审阅记录可作为采集与审批材料，不能直接从用户可编辑 JSON、按钮或调用参数转换为运行时可信批准。若暂无可验证传递方式，第二条仍为不可用；人工授权也不能补缺失的 Q2 实验、源 schema 或覆盖行。此结论不更改首版“不新增远程证据服务或签名基础设施”的选择。

新鲜来源选定后，实施前须固定四类可观察行为：错产品/pack/proof/任务绑定拒绝；撤销或来源失联按明确合同拒绝；重启/恢复不能复用前次允许值；provider 前后及每个既有 `QualifiedSource` 检查点复验，不跨 marker 写入窗口缓存。新鲜来源若不能在任务期限内完成，报告不可用并保留真实中间状态，不自动续权。当前仍不提供 issuer、writer、产品目录条目或最终按钮。

### 2026-11-01 可行路径与验证计划（待批准）

本轮按 [Q2 复审](macos-source39-qualification-plan.md#2026-11-01-路线裁决与分步验证计划)之后的顺序，只读核对当前 reader、qualification authority、核心检查点及任务授权。生产 `review_evidence` 内构造空目录；`CancellationSourceQualificationAuthority` 仍只有接口与合成实现。现有授权使用进程内单调期限和撤销开关，未提供独立策略来源、挑战响应或跨进程防重放能力。以下是下一步设计建议，不是已选定协议或实施授权。

**保留现有“无新增服务/签名基础设施”边界时，可交付的是只读报告，无法闭合生产新鲜度。** 若要推进受控维护的生产 issuer，建议先审一种独立、可认证、每个检查点可重新取得当前策略判定的来源。人工可参与审批，但运行时必须验证其来源与当次绑定；不能把本聊天批准或普通本地文件转成资格。该方向需要明确改变信任/网络或受保护交付边界，须另行批准，不默认为同步服务器的新职责。

| 候选机制 | 能力限制 | 采用条件与裁决 |
| --- | --- | --- |
| 离线固定目录、墙钟 TTL、用户可写版本文件 | 不能发现发布后撤销；重读同一旧文件不增加新鲜度 | 继续只读；当前生产 issuer 不可用 |
| 一次性人工签字文件或短时签名票据 | 签名最多证明来源与签发内容；即使绑定任务，也不知道签发后的撤销；仅凭本地时间还有回拨/重放问题 | 不作为现合同的充分解。若接受“期限内不可即时撤销”的授权租约，需明确改变撤销语义、时钟/重启模型并重新评审，本轮不采用 |
| 受保护的单调策略版本 | 可拒绝已知旧版本，不能发现从未送达的新撤销；保护状态的安装、恢复、迁移和损坏也需要合同 | 只可能作为防降级组成部分，不独立解除新鲜度阻塞；不暗中写 Keychain/系统状态 |
| 独立当前策略 authority 的逐检查点认证响应 | 在该 authority 的信任及可达性假设下，能对当前请求重新判定；不能承诺响应后零时间窗口内全球即时撤销 | 受控维护的条件可行方向；先确定批准者、权威状态、认证/密钥分发撤销、传输及故障合同。没有这些要件时仍不可用，不先搭服务或实现默认允许 provider |

选择第四条前必须回答下列问题，并形成独立实施批准；不以“后续补安全”带过：

1. **谁是权威、何时算当前**：由哪一实体维护 source/profile/pack 的批准与撤销，如何原子地得到同一策略修订的判定；明确检查与实际文件操作之间允许的间隔和撤销生效点。既有本地双 guard 只能防本地事务竞争，不能使远端撤销与本地 marker rename 原子化。若要求零间隔即时撤销，此候选不能满足，需另审合同。
2. **运行时怎样认证**：预置且独立受信的来源身份、认证渠道或验证材料及轮换/撤销方式；可编辑 pack/响应不能自带信任根。认证协议、端点、密钥保管和依赖均未选定，未批准下载、联网或新基础设施；当前 threat model 对整个受信 Installer/进程被控制的排除不扩大。
3. **判定绑定什么**：精确 Installer/target、策略修订、entry/pack manifest/审阅记录、精确 source 与环境/覆盖 profile、schema 及来源、完整 proof/root/family、本次不可重放的任务实例和当前检查点。operation ID、`passed` 或 proof 摘要单项都不够；若用摘要绑定须先定义无歧义编码和域分离，覆盖完整对象，不另造弱化副本协议。
4. **怎样拒绝重放/迟到**：每个检查点使用新挑战，认证响应绑定挑战及预期阶段并仅供该次调用消费；挑战生成、唯一性与失败规则先审。重启/恢复重新授权并产生新实例；同 operation 不继承旧批准。接收前后都检查原任务期限/撤销与本地 proof/product，不因网络等待延长最多 300 秒任务。
5. **失败保留什么**：来源失联、未知修订、无法认证、撤销或超时均失败关闭；不回退到离线固定目录、不自动重试。marker 已移动后的失败保存真实位置与已有 proof/index/错误，不伪装成功或无条件搬回。传出字段逐项做隐私评审；不发送输入、DB/WAL、密钥、用户路径或可还原真实使用的证据，最小化元数据也需明确授权。

最终释放当前有八个 `QualifiedSource` 调用点：`Begin`、`SourceVerified`、`BeforeMarkerMove`、`MarkerFileSynced`、`MarkerMoved`、`MarkerTargetSynced`、`MarkerSourceSynced`、`Released`。准备/封存阶段的 `Preserve` 不能升级为已获资格。未来 provider 每次重新核验 reader、当前策略和请求；产品观察仍在 provider 前后执行，恢复同样处理。不把一次认证的允许值缓存到后续检查点。

| 顺位 | 验证计划与通过证据 | 范围、预算与停止线 |
| --- | --- | --- |
| F0：先定合同 | 选定实际权威及交付方式，固定以上五项、精确消息/错误与撤销窗口、隐私字段和八点映射；同时说明生产目录如何随受信产品装配 | 本轮只完成候选审阅；未定信任起点即不进入 issuer 实现。不新增远端服务、公钥下载或本地持久许可 |
| F1：有界定向验证 | 合同获准后，使用合成 authority/时钟/全新私有 fixture 覆盖认证失败、旧/迟到/错阶段响应、不同任务/同 operation 不同 root/proof/family、撤销/失联/期限及恢复重放；至少一个完整有效合成链 | 实现时先列出精确测试名和命令，建议单批最多 5 分钟、串行一次、失败保留不重跑；只测协议与绑定，不为生产目录添加条目，也不启动服务或接触真实源 |
| F2：组合层与耗时准入 | 在八点逐点注入策略撤销、响应漂移、任务失效及产品/root 漂移，分别覆盖 marker 移动前后与恢复；核对未执行的后续动作、实际实物位置、proof/index/历史材料和错误。统计实际 reader/观察/认证调用次数及全链耗时 | 包核验、必要源观察和通信都计入同一任务期限；证明最坏受支持输入可留出收尾时间，不能靠缓存允许值或删 hash 达标。容量/完整专项与全仓门禁分别给精确命令和预算申请，不在本轮启动 |
| F3：真实生产组合 | Q2/Q3 原始材料审阅、精确目录条目、当前源 schema/profile、本轮策略来源及产品/任务全部独立成立后，才审 issuer 接线及真实维护操作 | 合成通过不填生产目录、不生成最终按钮；真实源观察、实机释放各自另行授权。任一要件不成立继续 unavailable |

因此本批可收口的结论是：**Q2 先选实际隔离环境；策略随后先选可认证的新鲜来源与撤销语义；两者都不能在现有限制内靠追加合成测试自动变成可用。** 若项目所有者保持当前边界，两项生产路径保留阻塞，可转回 `current` 已列出的其他仓库工作；不把扩建新信任基础设施变成推进 M5 的隐含前提。

### F0 信任来源核查与准入清单

2026-11-01 后续推进先落实[Q2-E0 保持现状决定](macos-source39-qualification-plan.md#q2-e0-决策保持当前账户与会话边界)，再核对可复用设施。以下结论来自仓库源码/既有合同，不读取 Keychain、凭据、真实库或运行服务；**尚无已选定、可认证的当前策略来源，F0 未退出**。本轮“继续推进”不批准新增该来源或改变撤销语义。

| 既有设施与核对入口 | 实际能力 | 不足及裁决 |
| --- | --- | --- |
| [社区载体身份](../macos-product-package-boundary.md#社区身份与发布供应链) | strict ad-hoc 签名、完整树与固定 release 身份复验 | 不提供发布者认证或后续撤销信息；不把 cdhash、Team ID 空值或产品自报版本当作新鲜权威 |
| [生产 reader](../../platforms/macos-product/install-coordinator-adapter/src/qualification_reader.rs) | 私有构造的固定 catalog；生产条目为空，测试目录不进入生产 | 反序列化审批文件或把测试条目放入生产均不能建立信任；没有待接入的真实来源 |
| [任务授权](../../platforms/macos-product/installer-executor/src/cancellation_authorization.rs) | 内存内完整 proof/source 绑定、单调期限、可撤销任务 | 用户动作意图不包含独立策略判断；期限、按钮和当前聊天授权均不转成资格 |
| [crypto 导出](../../crates/ime-crypto/src/lib.rs)、[同步路由](../../server/sync-server/internal/api/handler.go)及[存储接口](../../server/sync-server/internal/storage/store.go) | 设备、同步对象与恢复记录的签名/撤销和密文存储合同 | 没有 Installer 资格策略 authority 合同；算法可用不代表某设备密钥有资格审批权。不复用设备密钥/恢复码，不增加同步端点或把服务端变为输入/安装权威 |

将来来源候选须一次提交下表的具体答案；任一未定，不实现生产 provider，也不先写“永远允许”的联调入口。此表定义审阅产物，不新增消息格式、ABI、依赖或远端协议。

| 准入项 | 必须可审阅的具体内容 | 拒绝条件 |
| --- | --- | --- |
| 权威与受信交付 | 实际负责维护批准/撤销的主体、受信产品中来源身份的交付与验证方式、来源本身失陷/轮换的处理 | 本地可编辑身份、自带公钥、自签 pack 或没有维护责任方 |
| 当前性与撤销 | 同一策略修订的原子判定、可接受的响应至文件操作间隔及撤销生效点；明确是否接受有限租约 | 要求零窗口却仅能提供远端响应；擅自把签名票据改为可离线宽限 |
| 完整绑定与最小传输 | 完整 proof/root/family、精确产品/pack/审阅/环境/schema/profile、任务实例/检查点/挑战的本地核对及无歧义编码；明确远端实际需要哪些脱敏字段 | 只绑定 operation ID；上传用户路径、DB/WAL、输入或设备秘密；未经审查把所有 proof 字段上送 |
| 失效与恢复 | 一次消费、错序/迟到拒绝、任务撤销/期限、重启新实例、八点重新判定及 marker 移动后的真实位置报告 | 缓存允许值、自动续权/重试、离线 fallback，或把 marker 已移动后的失败报告为取消成功 |
| 可验证性 | 对应 F1/F2 的精确命令、独立失败材料、最坏支持输入耗时与同一300秒期限内的收尾余量 | 用合成认证通过替代真实权威；用删核验、变更产品期限或完整门禁之外的口径冒充准入 |

在 Q2 暂停且该来源未选定期间，保留本清单即可，不继续堆叠无真实来源的 provider、writer 或挑战协议。可先做既有 WAL 维护测试的失败保留与内部 I/O 验证边界审计；这些结果只缩小可靠性缺口，不开放生产资格。

## 实施边界与验收设计

本批已获准实现 macOS 产品协调层的独立只读 reader；生产 provider、目录装配与最终按钮仍留在独立批准批次。通用核心只新增既有前驱分类的只读 getter，不读取产品资格包；AppKit 不直接解析证据。action `10–13`、FFI、v1/v2 回执格式与双 gate 不变。

协调层经单独批准直接引用锁文件中已有的 `serde 1.0.228`、`serde_json 1.0.150`、`sha2 0.10.9` 与 `libc 0.2.186`，没有下载或升级依赖。reader 内部只有私有文件读取模块允许 POSIX `unsafe`：逐级目录句柄、`openat` / `fstatat` / `O_NOFOLLOW`、descriptor ACL 和每段读取后的身份复核。协调层根级 `deny(unsafe_code)` 保持；另行批准的生产 observer 的 POSIX/Foundation 内部模块及合成宿主例外由其[观察合同](macos-source-schema-observation-contract.md#实施接口与依赖边界)约束，不扩大 reader 权限。macOS 实际执行验证；Linux 分支尚未在本批环境执行，其他平台不编译此 reader。

实现采用以下保守约束：包内路径只接受安全 ASCII，拒绝大小写冲突及非 ASCII，避免未实现的 Unicode 归一化猜测；包内与祖先存在任何 ACL 均拒绝，Darwin 无 ACL 的 `ENOENT` 仅在 descriptor 身份复核后接受，其余未知失败关闭。目录扫描最多 8192 个节点、4096 附件加一个 manifest；附件以 64 KiB 块流式 hash，不保留全文。`ReadControl` 使用单调时钟、最多 300 秒并支持撤销，每次扫描/读块前后检查；这不是系统调用超时或 CPU/RSS 硬配额。

签名记录明确区分 `ad_hoc` 与 `developer_id`：前者 Team ID 必须为空，后者必须为合法非空值；不会为 source 39 的 ad-hoc 身份伪造 Team ID。后置数据保持断言必须指向 `Postcondition` 后的最终存储观察，初始绿色状态或中间绿色观察不能掩盖后续漂移；双组件的学习/重开状态按各自进程链核对。真实后置实验、审阅批准和可信目录仍不能由合成 pack 替代。

最小验收必须包含以下可观察行为，不能仅测试字段枚举或构造器：

1. 可信测试目录+完整合成 pack 得到只读匹配报告，树及所有原文件身份不变；该报告无法经过生产路径生成资格或移动 marker。
2. 无目录/伪造目录、自签包、未知条目、改写 manifest、同字节 inode 替换、symlink/hardlink/祖先漂移、重复键与路径别名均拒绝，读取不逃出指定根。
3. 逐项删除必需覆盖、把失败改成通过、替换 source/schema/OS、拼接不同 case 阶段、混包和无依据的 skip 均拒绝；预期拒绝样本可按固定断言通过。
4. 相同 release 但不同 manifest/tree/signature 拒绝；无 snapshot 不能借 target schema 通过；不同 proof/root/family 或仅相同 operation ID 不能复用报告。
5. 文件读取中、provider 前后以及各 marker 检查点模拟漂移/撤销/期限失效；只读 reader 测试不执行 marker 事务，组合层另用既有合成目录验证重新授权与失败保留。
6. 上限边界及超界、短读/权限错误、取消/deadline、诊断脱敏与重复调用均覆盖；测量最坏包的时间/内存，不能靠缓存允许值或削减 hash 检查满足任务期限。

检查继续使用降载入口、单任务串行；reader 首版实现只跑匹配风险的定向测试，进入 issuer/协调器接线时再扩大到完整必要门禁。合成测试只验证合同，不能生成 source 39 的真实证据或自动更改生产目录。
