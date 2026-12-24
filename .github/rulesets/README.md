# GitHub Rulesets

本目录存放 RadishLex 的仓库规则模板。当前维护默认分支 `master` / `main` 的保护规则模板，`dev` 作为常态开发分支，不启用强制保护。

## 建议流程

1. 日常开发提交到 `dev` 或功能分支。
2. 串行普通开发直接在 `dev` 推进；只有外部贡献、并行写入、风险隔离或明确评审需求才通过主题分支合入 `dev`。
3. 直接 push 到 `dev` 不触发 GitHub Actions。以 `dev` 为目标的 PR 触发 `Dev Checks`，以 `master` 为目标的 PR 触发完整 `PR Checks`。
4. 两类 PR 都按 base/head 先检查[资产和文件体量](../../docs/runbooks/repository-validation.md#文件体量与资产检查)。`dev` 当前未保护，检查结果用于协作反馈。
5. 阶段性稳定后，从 `dev` 发起到 `master` 的 Pull Request；聚合 `Candidate Quality` 和已解决会话共同构成合并门禁。
6. PR 合并后，立即按 [ADR 0001](../../docs/adr/0001-branch-and-pr-governance.md#阶段性-pr-闭环) 将最新 `master` 快进回流至 `dev`，获授权后推送并核对两端。该回流 push 不触发 Actions。
7. 只有创建 `v*-dev`、`v*-test` 或 `v*-release` tag 时才触发 `Release Checks`。
8. 管理员如需绕过规则，也只能通过 Pull Request，不开放直接 push。

## 默认分支规则说明

- 禁止直接推送到受保护的默认分支（`master` / `main`）。
- 禁止 force push。
- 禁止删除分支。
- 仅允许通过 Pull Request 合并。
- 单人维护阶段不要求额外审批，但仍要求已解决会话。
- 仅绑定聚合检查 `Candidate Quality`，并启用 strict/up-to-date policy。[聚合步骤](../workflows/pr-check.yml)要求 `Validation Impact` 和[共享质量工作流](../workflows/quality.yml)都成功，且影响判定输出 `reliability=true` 或 `false`。
- `Repo Hygiene` 覆盖文本、文档、治理、相对链接、自检及 PR diff 空白。Ubuntu 执行合同、常规 Rust、Go 和 Manager 检查，macOS runner 装配产品与 Installer payload。五项工作流组件出现缺失、失败、取消或跳过均阻断。恢复专项是否适用由 PR 摘要报告，结果在同一候选的本机记录中另验。
- 允许 `merge` 与 `rebase` 两种合并方式，禁用 `squash`。
- 管理员仅可通过 Pull Request 方式绕过规则，不开放直接 push。

## dev 策略说明

- `dev` 是当前常态开发分支。
- 当前阶段不启用 branch protection。
- 以 `dev` 为目标的 Pull Request 触发单作业 `Dev Checks`，使用 `./scripts/check-repo.sh --component dev` 提供日常反馈。
- 因 `dev` 当前未保护，这些检查不会强制阻止合并；提交者仍须记录风险匹配的本地验证。
- Agent 不因默认流程自动创建 `codex/*` 主题分支或额外 worktree。
- 每次 `dev -> master` PR 合并后，立即用 `--ff-only` 回流。模板虽允许 rebase merge，常规晋级须保留开发提交的祖先关系。不能快进时保留双方历史，停止并另行评审。
- `dev` 是共享分支，回同步不使用 rebase 或 force push；完成后应确认 `git merge-base --is-ancestor origin/master dev` 返回成功。
- 如后续进入多人并行开发，再评估是否对 `dev` 追加保护。

## 检查入口

- Windows：`pwsh ./scripts/check-text-files.ps1`
- Windows：`pwsh ./scripts/check-docs.ps1`
- Windows：`pwsh ./scripts/check-repo.ps1`
- Linux / macOS / Git Bash：`./scripts/check-text-files.sh`
- Linux / macOS / Git Bash：`./scripts/check-docs.sh`
- Linux / macOS / Git Bash：`./scripts/check-repo.sh`
- 提交前本地仍执行：`git diff --check`

`Dev Checks` 和 `PR Checks` 分别监听 `dev` 和 `master` 的 Pull Request，两者都在 PR base/head 范围检查差异空白。普通分支 push 和手动 dispatch 不触发 PR 工作流。

发布 tag 触发 `Release Checks`，复用共享质量工作流。macOS 原生检查及发布晋级前的恢复专项在本机单独留证。授权与复跑见[门禁手册](../../docs/runbooks/repository-validation.md#正式分层与授权)。

## 应用方式

如果仓库还没有对应 ruleset，可以使用 GitHub CLI 或 REST API 导入：

```bash
gh api repos/<owner>/<repo>/rulesets --method POST --input .github/rulesets/master-protection.json
```

如果仓库中已存在旧 ruleset，建议改用 `PUT /repos/{owner}/{repo}/rulesets/{ruleset_id}` 更新。

远端 ruleset 只绑定稳定的 `Candidate Quality` context，并启用 strict/up-to-date policy；组件、触发及 fail-closed 聚合由仓库自检验证。更新本目录模板不会自动修改 GitHub 远端设置，远端变更仍须独立授权并复核。

本目录模板还包含 Conventional Commits 的远端校验规则。若现有远端 ruleset 尚未启用该规则，而本次只授权调整 Actions 触发策略或 required checks，应基于远端当前配置构造精确 PUT payload，不要直接用完整模板扩大远端治理范围。

`master-protection.json` 中的 `actor_id: 5` 按“RepositoryRole = Admin”模板生成，表示管理员只能通过 PR 绕过规则。

## 配套仓库设置

- 仓库 Merge options 中启用 `Rebase merging`。
- 仓库 Merge options 中启用 `Merge commits`。
- 关闭 `Squash merging`。
- 如后续增加 `CODEOWNERS`，再决定是否开启 code owner review。
- 如果后续形成稳定的多人评审安排，再提高 `required_approving_review_count`；单人阶段不应把管理员 bypass 当作每次合并的常规路径。
