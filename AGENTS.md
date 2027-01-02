# RadishLex 协作约定

本文件与 [RadishIntelligence/.github `agent-policy/v1`](https://github.com/RadishIntelligence/.github/tree/main/agent-policy/v1) 对齐，且**单仓完全自包含**（单仓会话启动时无需跨仓读取外部文件）。仓库专属边界以本文及 `docs/` 为准。

## 称呼、语言与基本原则

- 对话开始或结束总结时称呼项目所有者为 `萝卜SAMA`。
- 默认使用简体中文说明、讨论与编写文档；代码、技术标识、配置键、命令、路径与引用名保留原文。
- 项目定位以 `README.md` 为准，许可条款以根 `LICENSE` 的 `RadishLex Source-Available License` 为准，文档导航以 `docs/README.md` 为准。
- 当前阶段、顺位、停止线与“当前不做”只读 `docs/status/current.md`；只读最少文档，历史事实按需查 `docs/devlogs/` 或 `docs/archive/`。
- 项目所有者当次明确要求优先于默认流程；触及架构、协议、隐私、许可证、依赖、平台或运行时边界时须先说明影响并确认范围。
- 严格区分设计、实现、静态、合成、repository-only、实机验证以及已提交/已推送/已发布状态；静态或合成证据不得表述为真实系统通过，严禁删断言或静默吞错。

## 任务文档路由

| 任务 | 优先读取 |
| --- | --- |
| 当前阶段、停止线、下一步 | [当前状态](docs/status/current.md)；不足时再读[路线图](docs/roadmap.md) |
| 项目定位、架构与目录 | [项目说明](README.md)、[技术方案](docs/technical-plan.md)、[仓库结构](docs/repository-layout.md) |
| Agent 协作、授权与验证分层 | [Agent 协作与执行规则](docs/agent-collaboration.md)、[仓库门禁手册](docs/runbooks/repository-validation.md)、[文档入口](docs/README.md) |
| 文档编写标准、元数据与 A/B/C 同步 | [docs/STANDARDS.md](docs/STANDARDS.md) |
| Engine、runtime、ranker、userdb | [Engine 边界](docs/engine-boundary.md)、[Rime adapter](docs/engine-rime-adapter.md) |
| 隐私、同步、加密与设备 | [隐私与同步](docs/privacy-sync.md)、[加密边界](docs/crypto-boundary.md) |
| FFI、Manager 与平台壳 | [FFI 边界](docs/ffi-boundary.md)、对应平台 Boundary |
| 安装、升级、实机与系统操作 | 对应平台安装 Boundary、`docs/runbooks/` 及 `current` 明确引用的现场入口 |
| 分支、贡献与发布流程 | [贡献指南](CONTRIBUTING.md)、[分支与 PR ADR](docs/adr/0001-branch-and-pr-governance.md) |

## 协作与推进规则

- **开工保护脏工作区**：先查 `git status` 并保护用户与并行修改；基线与用户所述不符先报告。
- **项目生命周期口径**：以 `docs/status/current.md` frontmatter 的 `projectLifecycle` 为准（`active` 持续迭代、`maintenance` 观察维护且不停止迭代、`paused` 外部阻塞暂缓、`frozen` 整仓只读）。**仅 `frozen` 锁定整仓只读**；`maintenance` / `paused` 期间仓库治理、文档维护、缺陷修复与所有者安排的新功能照常推进，且**不得因发布正式版或阶段收口自行切换生命周期**。
- **两级方案确认**：审阅或诊断保持只读；小型缺陷、文案、清理或验证补漏且不触及架构、公共协议、隐私、加密、许可证、平台接入、FFI ABI、安装事务、依赖或阶段边界时直接实施。
- **高风险先查证再确认**：存在实质歧义或触及上述高风险边界时，先完成独立只读查证，再一次性集中列出方案与待确认项。
- **带建议提问**：遇到无法确定、需要项目所有者决策的事项时，提出问题的同时须附带推荐方案或建议及简短理由。
- **原子工作流包与防 AI 噪音**：未要求提交时只交付本地差异与验证结果；用户可一次授权整条“精确提交 → 推 dev → PR → 合入 master → 快进回流 dev”原子流；默认不将 push、PR 或部署作为下一步建议或反复追问。

## 子代理调度

- 默认由主代理独立完成任务；仅当存在边界清晰、低耦合、可并行或适合独立验证的子问题时，才派发子代理。任务难度本身不是增派子代理的理由，难而耦合紧密的工作由主代理亲自推进。
- 每个子代理只承担一个明确的交付物，派发时说明目标、范围、输出格式和停止条件；需要写文件时，各子代理的写入范围不得重叠。
- 控制规模：简单任务不派；一般任务允许派 1～2 个；确有多个独立子问题时再并行派发 3～4 个，单轮任务最大并发不超过 5 个，如需更大并发可向用户申请增派；非用户明确要求不做多层嵌套。
- 子代理只回传结论、关键证据（文件路径与行号、命令或测试结果）、不确定性和未完成项；不回传原始日志、大段代码和探路过程。
- 主代理负责汇总、决策、写回和最终验收；子代理的结论须核对关键证据后方可采信。

## 操作与授权边界

### 可直接执行

- 任务范围内的代码、文档与配置读写、只读 Git。
- 格式化、静态检查、文档检查、定向测试与 repository-only smoke（沙盒受限导致关键验证失真时仅申请最小范围提权）。

### 须事前说明并取得当次授权

（以下操作须事前说明必要性、范围、命令、预计耗时与资源影响，历史授权不延续。）

- **完整验证**：全仓门禁 `./scripts/check-repo.sh` 或完整专项回归（不得拆分命令绕过）；单次授权覆盖同一修复闭环内的“首跑 → 修失败 → 复跑”红绿循环，目标变化须重确认。
- **低影响运行**：本机重型验证统一经 `./scripts/run-low-impact.sh` 启动，不自行覆盖并发与调度预算（见[Agent 协作规则](docs/agent-collaboration.md)）。
- 依赖、SDK、模型、数据、全局工具链或 lockfile 变更，以及启动长期服务或 GUI。
- 修改系统输入法、权限、Keychain、证书、`/usr`、`/var`、dpkg、systemd、Fcitx profile/autostart，或执行 kill、restart、合成按键、自动点击。
- 推送、PR、Release、tag、远端设置、发布或部署。

### P0 不可逾越红线

- 严禁未授权自动 `git commit`、破坏性 Git，或使用 `reset` / 覆盖 / 清理破坏脏工作区。
- 严禁学习或同步 P0 隐私数据（**P0 数据永不同步**，也永不学习），或将真实敏感信息写入日志、fixture、截图与 golden。
- 严禁复跑、覆盖、恢复、清理或混用被 `current`、archive 或 runbook 标记为冻结的 guest、staging、backup、userdb、证据与已退役载体。
- 严禁将静态、合成或 repository-only 证据表述为真实系统通过。
- 严禁静默吞掉 crypto、sync、ranker、userdb、FFI、平台或安装错误，删除断言，或以占位冒充完成。

## 本项目长期边界与领域红线

- **本地热路径**：输入、候选、学习与 commit 热路径必须本地可用；不要把 RadishLex 做成云端实时输入法 API，同步后端不得进入按键热路径或参与明文合并。
- **Engine 边界约束**：`ime-core` 管理 session、composition、candidate、commit 与 engine trait；具体引擎隔离在 adapter；runtime 组合 engine、ranker、userdb 与 privacy。
- **核心模块职责**：`ime-userdb` 是学习、删除与同步投影真相源；`ime-ranker` 负责确定性重排与 explain；`ime-sync` 与 `ime-crypto` 负责端到端协议、合并、设备与密钥。
- **端与壳边界**：`server/sync-server` 只存密文与必要元数据；Flutter Manager 负责设置与管理但不进入热路径；平台薄壳只处理系统生命周期、按键、候选、commit 与 FFI。
- **Linux 平台边界**：Linux 优先 Fcitx5 与 input panel（Wayland 不自造浮窗协议）；Linux product transaction 不接管输入业务或用户 XDG 数据。
- **隐私分级与删除防复活**：P1 原始选择与上下文默认只本地，P2 用户词/摘要/配置只作端到端加密对象，P3 才可公开下载；删除须保留 tombstone 防复活；新设备由已有设备或恢复码授权，撤销后轮换密钥或 key epoch。
- **FFI 清晰契约**：FFI 须明确 ABI、所有权、生命周期、线程、UTF-8、释放与错误语义。
- **实机安全与失败关闭**：安装、升级、修复、移除与回滚默认保留用户数据；从实际系统状态交叉验证载体、依赖、receipt 与运行进程，未知状态或身份/owner/mode/link/hash 漂移须失败关闭并保留现场。

## Git、验证与高频命令

- **常态开发与分支**：常态串行任务直接在 `dev` 推进（`dev` 无 branch protection，直接 push 不触发 CI），不自动建临时分支或 worktree；隔离、并行或外部贡献统一用 `agent/<topic>` 或对应主题分支，细则见[分支与 PR ADR](docs/adr/0001-branch-and-pr-governance.md)。
- **主线 PR 与回灌**：`master` 只通过 PR 合并（禁 squash），合并后须立即将最新主线快进回流至 `dev`。
- **机械兜底与门禁**：提交卫生（Conventional Commits）与 AI 署名由 `.githooks/commit-msg` 强制拦截；编码格式、路径长度、体量与链接由仓库检查脚本兜底，架构图同步见[协作规则](docs/agent-collaboration.md#架构与进度图同步)，分层门禁见[仓库门禁手册](docs/runbooks/repository-validation.md)。文档改动至少跑下方前三项检查。
- **单文件体量门禁**：单文件源码与文档体量由 `.radish-size/check.sh`（`.radish-size/policy.tsv`）在 Git 钩子与 CI 强制约束（行数、UTF-8 字节数、最长单行与非空行平均字节数四维硬上限；存量超标文件只许缩小或持平，禁止压成长行规避）。

```sh
./scripts/check-docs.sh
./scripts/check-text-files.sh
git diff --check
./scripts/run-low-impact.sh ./scripts/check-repo.sh  # 完整验证，启动前须获当次授权
```

## 入口文件维护

- 仅跨任务、跨阶段且必须启动即生效的长期约束写入 `AGENTS.md`；阶段状态、临时门禁与历史流水归 `docs/`。
- `CLAUDE.md` 保持精确 3 行 `@AGENTS.md` 指针模板，不复制正文。
- 入口文件硬上限为 `300 行 / 20 KB`（`scripts/check-docs.py` 篇幅告警 `7000` 字符、硬上限 `8000` 字符）。
