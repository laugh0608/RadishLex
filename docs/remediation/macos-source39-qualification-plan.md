---
maintenance: living
status: blocked
statusNote: 原载体已退役。实际前驱另需独立证明数据及会话隔离和正常运行资格。
---

# source 39 历史资格与受管前驱入口

<a id="source-39-独立双程序资格执行方案"></a>

本文供项目所有者、Installer 与 macOS 验证维护者追溯准备取消的旧程序资格前置条件、证据与隔离约束，不授权启动或释放。**39/40 产品及独立恢复安装器均已[退役](../runbooks/macos-rev01-rev02-acceptance.md#2026-12-13-当前账户整体归档)。** 原方案中的旧路径、拟执行步骤与授权清单只供历史审阅，不得从归档提取、重建或复跑。退役范围见[现行清单](../runbooks/macos-build41-retirement.md#先划定对象)。2026-11-01 复审要求保持当前账户与会话，A1/Q1 原负向结果冻结，Q2 暂停。

新受管版本依据[旧程序资格与验证出口](macos-preparation-cancellation-compatibility.md#旧程序资格与验证出口)另行固定实际前驱，复用[最小完整资格矩阵](#最小完整资格矩阵)的覆盖要求。source 39 和开发签名的 build 41 均不提供资格。缺少可证明的数据与会话隔离时继续阻断，不能启动旧程序或最终释放。

## 最小完整资格矩阵

[实际前驱资格矩阵](macos-preparation-cancellation-compatibility.md#实际前驱资格矩阵)统一维护 Q2 的四项隔离要求及 Q3 的七组场景。先绑定精确程序和源数据版本，再分别核对前驱组合、终态、中间状态、错误绑定、正常运行与后继事务。未取得独立资格时，最后的取消请求标记保持阻断。

## 证据与失效条件

见[实际前驱证据要求](macos-preparation-cancellation-compatibility.md#资格证据与失效条件)与[资格 reader](macos-cancellation-qualification-reader-contract.md)。Q1 的单次路径实验只证明本次设置 `CFFIXED_USER_HOME` 未达到隔离要求，不复跑。已验证材料不能跨程序、架构、schema 或环境外推。

## 当前结论与范围

### 2026-11-01 路线裁决与分步验证计划

[当时比较的候选路径及分步验证计划](../archive/macos-source39-qualification-2026.md#2026-11-01-路线裁决与分步验证计划)只保留决策理由。没有可执行的 Q3 环境，不新建账户或切换登录，不假定已有独立设备。

### Q2-E0 决策：保持当前账户与会话边界

[Q2-E0 决定](../archive/macos-source39-qualification-2026.md#q2-e0-决策保持当前账户与会话边界)继续适用。只有环境边界另获变更或出现同时覆盖数据和会话的新机制证据，才重新审查隔离。原方案不授权任何后续操作。

<a id="已知事实与证据边界"></a>
<a id="本机路线与停止判据"></a>
<a id="q0固定输入与矩阵本轮已完成"></a>
<a id="q1路径解析的短命可行性实验已执行重定向被拒绝"></a>
<a id="q2会话隔离准入当前阻塞"></a>
<a id="2026-10-27-方案复核保持阻塞限定重新进入条件"></a>
<a id="q3精确副本资格矩阵仅在-q2-成立并单独授权后执行"></a>
<a id="授权清单"></a>
<a id="降载与本轮验证"></a>

[旧方案全文、Q0–Q3 与 A0–A6 历史清单](../archive/macos-source39-qualification-2026.md)只供核对，不作为新候选任务。
