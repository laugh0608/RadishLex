# RadishLex 文档入口

供维护者、实现者和验收者按任务查找依据。阶段和停止线只看[当前状态](status/current.md)。

## 项目定位

[项目说明](../README.md) · [许可证](../LICENSE) · [贡献指南](../CONTRIBUTING.md) · [安全策略](../SECURITY.md)

## 先读什么

| 任务 | 入口 |
| --- | --- |
| 确认顺位、阻塞和禁止操作 | [当前状态](status/current.md) · [执行专题](topics.md#当前执行专题) |
| 判断交付与验收范围 | [总体路线图](roadmap.md) → [六个能力专题与子专题](topics.md) → [专题依赖](topics.md#依赖设计与待决策事项) |
| 查模块、上下游和证据 | [离线架构与进度图](architecture/architecture-map.html) · [技术方案](technical-plan.md) · [仓库结构](repository-layout.md) |
| 跟进系统操作与验证 | [根协作约定](../AGENTS.md) · [执行规则](agent-collaboration.md) · [门禁手册](runbooks/repository-validation.md) |

## 按职责查找

| 能力 | 设计与验收入口 |
| --- | --- |
| 本地输入与引擎 | [Engine](engine-boundary.md) · [Rime adapter](engine-rime-adapter.md) · [原生验证](runbooks/rime-native-smoke.md) · [CLI](cli.md) |
| 个人化、隐私与本地数据 | [学习](personalization-learning.md) · [隐私分级](privacy-sync.md) · [学习取证](cli-learning-evidence.md) · [Rime 隐私对照](runbooks/rime-privacy-probe.md) |
| 平台输入与管理体验 | [FFI](ffi-boundary.md) · [macOS](runbooks/macos-inputmethodkit-development.md) · [Linux](linux-fcitx5-boundary.md) · [Manager](manager-ui-boundary.md) |
| 加密同步与服务连接 | [密钥管理](sync-key-management.md) · [API 与存储](sync-server-api-storage.md) · [连接规划](client-server-connection-plan.md) · [本地 HTTPS](runbooks/sync-server-local-smoke.md) · [部署](runbooks/sync-server-production-deployment.md) |
| 安装、升级与产品载体 | [macOS 资产保留、退役与首装](runbooks/macos-build41-retirement.md) · [macOS 装配](runbooks/macos-product-assembly.md) · [用户域验收](runbooks/macos-installer-user-domain-acceptance.md) · [Linux 安装维护](linux-installation-maintenance-boundary.md) · [M5 证据](topics.md#发布准备期的-m5-阅读链) |
| 质量、供应链与发布 | [证据规则](roadmap.md#里程碑证据规则) · [RimeData 来源](../packaging/rime/README.md) · [CI 分层](runbooks/repository-validation.md#ci-触发与聚合) · [统一发布评审](roadmap.md#统一发布评审) |

## 维护规则

- [文档规范与同步要求](STANDARDS.md) · [职责分工](repository-layout.md#文档目录) · [架构图维护](agent-collaboration.md#架构与进度图同步)
- [长期决策](adr/) · [可复用手册](runbooks/) · [周志](devlogs/README.md) · [外部参考](reference/) · [历史档案](archive/README.md)
