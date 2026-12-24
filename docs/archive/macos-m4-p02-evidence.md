---
maintenance: frozen
---

# M4-P02 数据升级协调器实施与隔离产品验证记录

本页供维护者追溯[协调器边界](../macos-data-upgrade-coordinator.md)在 M4-P02 的原实施次序、资格场景和阶段退出依据。保留当时表述，后续实机手册已另立。资格样本使用同源程序，不能代替实际前驱、真实用户域运行或连续升级证据。原始结果见[2026-07-25 周志](../devlogs/2026-W30.md#2026-07-25m4-p02-隔离真实产品协调资格与退出)。

## 实现顺序

1. 固定本文、状态机、receipt schema、错误枚举和负向解析测试；
2. 在 `ime-userdb` 增加只读 inspection 与显式 migration/validation summary；
3. 实现临时目录内的 receipt 原子持久化和跨进程 guard；
4. 实现 settings 原样保留副本、SQLite 一致快照、空间预算、身份校验与故障注入文件系统端口；
5. 从固定 snapshot 创建隔离 migration candidate，固化 standalone SQLite 与 receipt evidence；
6. 已接入固定 macOS available-space、点时静止探针、双端 startup gate 和 Manager/InputMethod 候选 validation host；
7. 已把双端验证结果以 `candidate_verified` 或端点 failure 原子持久化，并完成固定 backup、同文件系统双 rename、目录持久化与逐边界重启恢复；
8. 已在最终固定路径完成双端验证、`post_switch_verified` / `completed` 和精确 rollback；
9. 已补齐 settings/snapshot/candidate evidence-only 恢复，并实现同一 guard 下逐 checkpoint 复验静止的核心协调驱动；
10. 已实现 macOS 固定 host adapter、source/target manifest 绑定、target Manager preflight 装配和 adapter contract；
11. 已在隔离合成 Application Support 中以真实产品 helper 完成成功、双端失败、静止丢失、回滚和重启恢复协调资格；
12. M4-P03 已选定安装载体并建立未安装 payload 装配说明；真实安装升级 runbook 要在外层程序事务、Installer 和授权实机入口完成后编写。

## 验证与适用范围

### 隔离产品协调资格

产品协调资格 harness 只在 Cargo `qualification-harness` feature 下编译，不进入普通产品构建或安装载体。它仍执行与产品相同且受 manifest 绑定的 preflight/validation executable，唯一测试差异是为子进程设置固定 `CFFIXED_USER_HOME`，使 Foundation 用户域解析到合成 home。production runner 必须主动移除调用环境中的 `CFFIXED_USER_HOME`，不能继承或开放这项覆盖。

合成 home 必须同时满足：

- 位于当前系统 canonical temp root 之下，且 home 本身是非 symlink、当前进程可访问的 `0700` 目录；
- 同级资格根存在内容精确为 `radishlex-upgrade-qualification-v1` 的固定 marker；
- `Library/Application Support/RadishLex` 由 harness 以 `0700` 创建，所有数据库/settings 只使用合成内容；
- 产品根、合成 home 和场景名只从仓库固定资格脚本传入测试进程，不形成产品 CLI、UI 参数或 receipt 字段；
- 场景结束删除整个短生命周期资格根，不扫描或修改其他 temp 内容。

资格脚本从同一次构建输出形成 target `26.7.1 (35)` 与 source qualification `26.6.1 (34)` 两份完整装配。source qualification 只改写两端 bundle 的版本/build 元数据并重新 ad-hoc 签名，再以固定测试 metadata 生成独立 manifest；其 helper/native code 与当前受测源码一致，userdb schema 仍为 9。它证明 source/target manifest 路由、真实双端打开、切换和原 inode 回滚，不冒充历史 schema 8 产品二进制。旧 schema migration 正确性继续由 `ime-userdb` 与协调核心的逐版本合成测试证明；未来真实跨发布升级还必须保留并验证实际 source release 装配。

故障场景先让真实 helper 完成对应调用，再在 `UpgradeCoordinatorPort` 结果边界注入稳定 Manager/InputMethod failure、指定 checkpoint 静止丢失或一次 source evidence 不可得。这样既保留真实产品打开证据，也能确定性验证 `aborted_preserved`、最后已证明状态、`rollback_required` 和重启续跑；故障注入不能修改产品 helper、数据库正文或 receipt。

## M4-P02 退出记录

截至 2026-07-25，上述条件已由核心 61 项测试、manifest-bound adapter contract 与真实双产品协调资格覆盖，M4-P02 对首个发布候选退出。资格 source 使用独立 `26.6.1 (34)` metadata、重新 ad-hoc 签名与 manifest，但因尚不存在上一版正式发布包，native code/schema 与 target 同源；这一限制不影响首发数据协调器退出，也不得被描述成历史二进制兼容证据。M4-P03 保留 source/target 程序版本回滚边界；从首个发布包形成后，后续版本必须用实际 source release 装配重跑跨发布资格。
