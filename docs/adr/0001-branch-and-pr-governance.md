---
maintenance: normative
---

# ADR 0001: `dev` / `master` 分支拓扑与 PR 闭环

本文档用于固定 RadishLex 的长期分支职责、阶段性 PR 方向和合并后的回同步要求，读者是维护者、审阅者与自动化协作者。本文不规定具体功能批次、发布版本号、GitHub 权限账号或临时冲突处理流水；当前产品阶段见 `docs/status/current.md`，远端保护模板见 `.github/rulesets/`。

## 状态

Accepted

## 背景

RadishLex 使用 `dev` 承载常态开发，使用 `master` 承载阶段性稳定主线。若只反复执行 `dev -> master` PR，而不把合并后的 `master` 回同步到 `dev`，Git 历史会长期保留 master 独有的 merge commit 或 rebase 后提交：

- `master` 不再是 `dev` 的祖先，分支图持续分叉。
- 下一次 PR 的提交计数、merge-base 和拓扑判断容易混入历史噪音。
- master 上通过 PR 进入的治理、热修复或合并结果可能没有进入下一轮开发基线。
- 冲突会被推迟到下一次阶段性 PR，增加收口成本。

因此，`dev -> master` 不是单向完成动作；每次阶段性合并都必须以 `master -> dev` 回同步完成拓扑闭环。

## 决策

### 分支职责

- `dev` 是常态开发与日常集成分支。
- `master` 是受保护的稳定主线，不承载常规直接开发。
- 串行推进的功能、修复、文档和治理改动默认直接进入 `dev`，不为了流程形式自动创建主题分支、Pull Request 或额外 worktree。
- 项目所有者明确要求、外部贡献、并行写入、风险隔离或明确评审需求时使用主题分支，并先合入 `dev`；Agent 不自动创建 `codex/*` 等临时分支。
- 阶段性稳定、发布准备或明确收口时，从 `dev` 发起到 `master` 的 Pull Request。
- `master` 上的紧急修复仍应通过 Pull Request 进入，不以直接 push 绕过保护。

### 阶段性 PR 闭环

合并前核对候选提交、两端分支位置和回流路径。常规晋级使用保留 `dev` 原提交的 merge commit，禁用 squash。远端模板允许的方法不保证都能快进回流。

1. PR 合并后立即刷新两端引用，核对本地工作区、`dev`、`origin/dev` 及实际合并结果。未经授权不执行远端写入。
2. 确认两端开发分支没有未纳入主线的提交后，在 `dev` 上用 `git merge --ff-only origin/master` 快进。出现分叉、合并结果不符或并行提交时停下，保留两侧历史并单独评审。
3. 在授权范围内推送 `dev`，刷新后核对回流时两端指向同一提交。若远端又有变动，重新核对，禁止强推。

推荐的拓扑验证是：

```bash
git merge-base --is-ancestor origin/master dev
git rev-list --left-right --count origin/master...dev
```

第一条命令应返回成功；第二条的左侧计数应为 `0`。右侧可以大于 `0`，表示回同步后 `dev` 已继续产生新提交。

### 回同步方式

- 保留长期 `dev`，不夹带功能修改，不在回流时自行制造合并提交、rebase 共享历史或 force push。
- 若采用了会改写提交身份的合并方式、紧急修复导致分叉或保护规则改变，先记录两侧独有提交和阻塞原因。另行确认处理方案、验证及授权后才能继续。

### 自动化触发策略

- 直接 push 到 `dev` 不触发 GitHub Actions；日常直接推进继续依赖风险匹配的本地验证。
- 以 `dev` 为目标的 Pull Request 触发 `Dev Checks`，使用与本地共用的日常入口提供协作反馈。以 `master` 为目标的 Pull Request 触发完整 `PR Checks`，由 ruleset 配置 strict required checks。
- `master` 禁止直接 push，只能通过聚合 `Candidate Quality` 和会话解决门禁的 Pull Request 进入；单人维护阶段不要求额外审批，合并后的 `master` push 不重复触发 `PR Checks`。
- `Release Checks` 只监听 `v*-dev`、`v*-test` 与 `v*-release` tag。普通分支 push、非发布 tag 和 PR 不触发发布工作流。
- 准备阶段性 `dev -> master` PR 时，本地先执行与风险匹配的静态检查、定向测试和可执行的平台补充，记录精确 revision 与未执行项。晋级前同时核对远端聚合与同一候选适用的本机专项记录。PR 摘要仅标记本机恢复专项是否适用，远端绿灯不证明本机专项通过。完整本地门禁或专项按[授权范围](../agent-collaboration.md#授权范围)执行。远端合成检查不替代真实资格，详见[门禁手册](../runbooks/repository-validation.md)。

### 紧急修复与冲突

- 紧急修复通过专用分支向 `master` 提交 PR 后，同样必须立即回同步到 `dev`。
- 回同步出现冲突时，按上述分叉流程停下并核对，不覆盖或丢弃一侧历史。
- 未完成回同步时，不把下一次 `dev -> master` PR 视为已准备完成；应先恢复 `master` 是 `dev` 祖先的拓扑。

## 后果

收益：

- `master` 的每次稳定合并都会成为下一轮开发的明确祖先。
- PR merge-base、提交范围和冲突时点保持可预测。
- master 上的治理与紧急修复不会遗漏在 dev 之外。
- 无需通过破坏性 rebase 维持共享开发分支。
- 日常 `dev` 连续提交不会重复消耗远端 Actions；其他开发者的 `dev` PR 与稳定主线 PR 仍有可追踪的远端验证记录。

代价：

- 每次阶段性 PR 合并后会多一个明确的回同步动作，主线保留 PR 合并记录，正常快进不产生额外提交。
- 合并完成不能视为本轮 Git 收尾；必须继续完成 dev 推送和祖先关系复核。
- 如果未来启用 dev 保护，回同步需要额外的同步 PR 与 required checks。
- `dev` 直接 push 不获得远端检查反馈，因此直接提交者必须承担本地验证责任；如希望强制所有开发者通过检查，需要另行启用 `dev` 保护。

## 二进制资产门禁

本仓采用 [Radish 系列资产规则 v1](https://github.com/RadishIntelligence/.github/tree/main/asset-policy/v1)。单个二进制超过 5 MiB 时须登记例外，新增二进制合计超过 10 MiB 时提示复核。本仓的输出路径和例外以 [policy.tsv](../../.radish-assets/policy.tsv) 为准。

新克隆在仓库根目录运行 `git config --local core.hooksPath .githooks` 启用本地钩子。资产和文件体量分别检查，任一失败都会阻断对应的本地操作或 PR 检查。

## 文件体量门禁

[体量策略](../../.radish-size/policy.tsv)约束单文件行数、字节数、最长行和非空行平均字节数。提交前检查暂存区，推送及两类 PR 逐提交检查适用范围。合并前应核对完整范围，后续缩小文件无法消除前一提交的违规。详见[本地预检与 CI](../runbooks/repository-validation.md#文件体量与资产检查)。
