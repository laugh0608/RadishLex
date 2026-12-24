---
maintenance: frozen
---

# 同步服务实施记录

本页为维护者留存 Go 存储、客户端与服务端对接的 33 项实施记录。字段和接口以现行合同为准，历史进度不决定用户开放。原入口见[对应专题](../sync-server-api-storage.md)。当前顺位和授权边界以[当前状态](../status/current.md)为准。

## 实施顺序建议

1. 已补 Go module、配置默认值、API request / error DTO、SQLite migration 文本、storage interface、storage conformance tests、内存 metadata store 和 local object storage staged transaction，字段按本文档命名。
2. 已补 SQLite-backed metadata repository，并把 metadata transaction 与 local object storage transaction 接起来，覆盖 blob 写入、metadata 提交、失败清理、读取 hash 复验和 conformance tests。
3. 已补 Go storage 签名验证抽象与测试，覆盖 object manifest、device authorization、device revocation 和 recovery record 的验签失败路径。
4. 已补 device wrapping wrapped key bytes 的承载方式和读取接口，继续走密文 bytes + hash / length 校验。
5. 已补 recovery wrapped material 的读取接口，继续走密文 bytes + hash / length 校验。
6. 已补 recovery latest metadata API handler，覆盖统一错误响应、恢复读取限速和内部 `blob_ref` 不外泄。
7. 已补 domain / device / join request metadata API，覆盖 domain 创建 / 读取、device 读取、pending join request 创建 / 列表和非法 JSON 错误响应。
8. 已补 API 层 request id、panic recovery 和非持久审计 hook，覆盖 request id header、结构化 panic error、审计事件不包含请求体字段。
9. 已补 authorization handler，把 signed authorization、wrapping metadata 和 encrypted wrapped key bytes 映射到 storage upload；storage conformance 覆盖授权后 pending join request 不再列出、设备激活和 wrapped key bytes 读取。
10. 已补 SQLite `audit_events` 写入，handler 会把非敏感审计事件映射到 storage audit model；测试覆盖 SQLite 行写入和 handler 自动调用持久审计 recorder。
11. 已补 encrypted object 上传下载和版本冲突 HTTP 语义，覆盖 metadata / payload 读取、Rust envelope hash / length mismatch、stale latest metadata、幂等重试、同版本不同 hash 冲突、设备状态门禁、plaintext 字段拒绝和 audit / error 脱敏。
12. 已补 runtime 装配和启动入口，覆盖 config env override、SQLite migration 嵌入与重复启动、专用非 symlink metadata/blob leaf、`0700/0600` 私有权限、local blob store、HTTP timeout、对象大小门禁和脱敏 audit logger；部署预演使用短生命周期容器，不保留长期运行服务。
13. 已补 `docs/runbooks/sync-server-local-smoke.md` 和短生命周期 HTTP smoke 测试，覆盖 domain 创建、第二设备 join / authorization、active 状态复验、跨设备 encrypted object 上传、metadata 读取、payload 下载、stale base version 冲突、v2 payload 读取和 runtime 日志脱敏。
14. 已补 Rust `ime-sync` remote client DTO / transport trait，客户端上传入口以 `AssembledSyncObject` 和 `SignedSyncObjectManifest` 为输入，生成 JSON metadata + base64 encrypted payload 请求，不接受 plaintext payload；测试覆盖 metadata / binary payload 读取、stale conflict latest metadata、server error code 映射、payload length mismatch 和请求 / 错误 debug 脱敏。
15. 已补 Rust `ime-sync` `http://` / rustls `https://` `HttpSyncRemoteTransport`，复用 `SyncRemoteRequest` / `SyncRemoteResponse` 边界传递 JSON request 与 binary payload response；短生命周期 TCP/TLS 测试覆盖 upload request、metadata 读取、payload 下载、chunked response、stale conflict / unauthenticated 错误映射、base path 拼接、可选 bearer access token header、可信本地 CA、非可信证书、错误主机名和 transport 错误脱敏。生产 HTTPS 使用 Mozilla root 集，附加本地 DER root 只保留在 transport 内存中，不提供 insecure bypass。
16. 已补 Rust 侧两客户端 userdb 同步边界测试，覆盖设备 A 生成 P2 payload 并加密上传、设备 B 下载密文后解密 / 解码 / 合并写回 SQLite、本机 tombstone 阻断旧远端词条、stale base version 409 latest metadata 映射，以及 B 基于最新 base version 重新组装并上传 v2。
17. 已补 Rust `HttpSyncRemoteTransport` 直连 Go sync server 的短生命周期跨语言测试，覆盖 domain 初始化、Rust signed encrypted object 通过 Go HTTP API 上传、metadata / binary payload 读取、Go 服务端按 Rust envelope hash 复验，以及 stale conflict latest metadata 映射。
18. 已补 Docker Compose 本地 / 部署态入口、sync server Dockerfile、Docker build context ignore、本地 Caddy HTTPS 入口、部署态 HTTP 上游、Nginx 生产反代示例和 `docs/runbooks/sync-server-compose.md`；本地默认 `https://localhost:7319`，部署态默认同机 HTTP 上游 `http://127.0.0.1:7319`，两者使用同一个对外端口，并明确生产认证 / 备份 / 平台私钥 backend 未补齐前不得开放给真实用户。
19. 已补 Docker Compose 容器实际启动 smoke 证据；本地模式现由独立自动化门禁通过 Caddy internal TLS 到达 sync-server，验证 bearer `401` / authorized backend response、loopback-only、容器 hardening、日志脱敏和唯一 project 的 container/volume 清理。部署态 HTTP upstream 预演另覆盖私有权限、冷备份与隔离恢复；两种模式均不保留运行容器或真实数据。
20. 已补 Rust userdb 两客户端真实 Go HTTP 同步测试，覆盖设备 B join / signed authorization、`dictionary.user_terms` / `ranker.weights` / `dictionary.deleted_terms` 三类 P2 对象真实 HTTP 上传下载、客户端解密 / 解码 / SQLite 写回、stale conflict latest metadata、按 `base_version = 1` 上传 v2 和 runtime 日志脱敏。
21. 已补 `docs/runbooks/sync-server-production-deployment.md`，固定部署拓扑、外部 TLS、认证 / 访问控制、数据目录权限、冷备份、恢复、升级回滚、验证证据和真实用户开放停止线。
22. 已补单用户自部署 bearer access token 门禁，覆盖 Go handler 认证失败不进入业务 storage、runtime 配置透传、日志脱敏、Rust transport 可选 `Authorization: Bearer` header 和 `unauthenticated` 错误映射；发布级目标部署运行证据按首版后计划保留，macOS 平台私钥 backend 主路径已通过，但产品入口 gate 仍是用户可用同步停止线。
23. 已补 runtime 备份恢复 smoke，覆盖短生命周期 Go server 写入 domain、第二设备授权、三类 P2 encrypted object、recovery record 和审计事件，停止后复制 SQLite metadata 与 encrypted blob dir 到备份目录，再恢复到隔离目录并重启验证 domain / device / recovery latest / object payload / stale conflict 与日志脱敏。
24. 已补 runtime 外部 TLS 反代 smoke，覆盖 HTTPS client、TLS 1.2+、TLS reverse proxy 到 HTTP upstream、`Authorization` header 透传、`X-Forwarded-Proto=https`、Go bearer token 门禁、encrypted object 上传下载、Go 对象大小门禁和日志脱敏。
25. 已补 runtime 升级回滚 smoke，覆盖升级前数据写入、关闭后冷备份、同一数据目录重启触发 idempotent migration、升级后 v2 写入、恢复升级前备份到隔离目录、确认 v2 不可见、v1 payload / stale conflict 仍按 latest metadata 返回，以及日志不泄漏 payload、signature、wrapped material 或恢复敏感字段。
26. 已补 ADR 0006 对应的算法分派、设备/join `signing_algorithm` API/SQLite metadata、历史 Ed25519 migration、稳定 `error_detail` 和 Rust/Go 共享正负向 vectors；新请求缺少算法或传入未知算法时失败关闭。
27. 已按 `docs/sync-orchestration.md` 增加 domain 内 change sequence、opaque cursor discovery storage/API、Rust remote DTO 和分页/幂等/非法 cursor 测试；对象增量同步不能用时间戳过滤替代。
28. 已补独立 lifecycle sequence、snapshot / events API、设备 revocation API、Rust trust-anchor signed chain verifier、`profile-sha256-v1` 公钥绑定 challenge 和 userdb schema v6 public cache；两个文件 userdb 已在短生命周期 Go HTTP 中完成授权、同步、撤销、缓存和重启恢复。
29. Rust userdb schema 已升至 v7，结构化缓存签名链绑定的 key-agreement key id/public key，并只保存版本化 wrapped epoch ciphertext；`ProductWrappedEpochMaterialStore` 与 Apple signing/key-agreement adapter 已落地。
30. Go metadata schema v5 已结构化保存 wrapping record 的 recipient key-agreement key id；精确 wrapped epoch GET handler、transport device identity、active-before-blob storage 门禁、64 KiB 上限、Rust remote source与 userdb 幂等/fork cache 已接入双文件 Go HTTP 授权/轮换/撤销/重启证据。
31. Go metadata schema v6 已追加 wrapping signature source/profile，独立 signed epoch distribution endpoint 与 storage transaction 已覆盖完整 active cohort、64 条/64 KiB/4 MiB 上限、坏签名无部分可读、精确重放幂等和 locator 分叉冲突；Rust remote client 在上传前验证 trusted lifecycle，在下载后复验 distributor signature。A/B/C Go HTTP 证据覆盖 B 撤销后 A/C 取得 epoch 2、历史 epoch 与 userdb/provider 重启恢复。
32. Go metadata schema v8 与 userdb schema v8 已落地 recovered-device activation transaction、`recovery_record_rotated` / `device_recovered` 公开 lifecycle、完整 active cohort 当前 epoch 分发和重启恢复。
33. Go metadata schema v9 与 userdb schema v9 已落地 signed recovery record revocation、`recovery_record_revoked` 公开 lifecycle、exact replay/分叉、activation/rotation 线性化、revoked 历史状态保持和 Rust/Go HTTP/userdb 重启证据。

## 实施期联调记录

- Rust 侧两客户端 harness 已覆盖 encrypted userdb payload 的上传、下载、解密、合并写回和 stale conflict 重新上传；Go runtime smoke 已覆盖第二设备授权、跨设备 object 版本链、备份恢复链路、外部 TLS 反代链路和升级回滚链路；Rust transport 直连短生命周期 Go HTTP 及本地 Caddy HTTPS，已覆盖跨语言 DTO、handler、storage、严格证书/主机名验证、错误语义和日志脱敏边界；Rust userdb 两客户端真实 Go HTTP 测试已覆盖客户端解密合并写回和 v2 重新上传。当前部署子阶段以真实本地 Compose / HTTPS 和部署预演通过退出；macOS 平台私钥 backend 已按单支持设备主路径完成产品资格，目标部署证据按产品决策在首个正式版本发布后补齐。
- recovery latest handler 已复用 wrapped material bytes 读取语义，并补齐限速与内部 `blob_ref` 不外泄测试；object version handler 已复用 encrypted object blob 读写语义，并补齐冲突、设备状态和脱敏测试；API handler 已补 panic recovery、request id、非持久审计 hook、SQLite `audit_events` 写入和 bearer access token 门禁；runtime 已补配置装配、脱敏 audit logger、本机 smoke runbook、双设备 HTTP smoke、备份恢复 smoke、外部 TLS 反代 smoke、升级回滚 smoke、Docker Compose 本地 / 部署态入口、容器实际启动 smoke 证据和生产部署边界 runbook。Rust remote client 已补 DTO、HTTP/TLS transport、错误映射、bearer header、两客户端 userdb harness、直连 Go server 和本地 Caddy HTTPS 测试；macOS 平台私钥 backend 主路径已通过，进入真实用户部署前仍需产品入口退出评审，并按首版后计划补发布级目标部署运行证据。
