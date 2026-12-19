# FFI 平台调用契约 Runbook

本文档说明平台绑定层调用 `radishlex-ime-ffi` 时必须遵守的生命周期、线程、错误和字符串规则，读者是后续实现 Swift / Kotlin / C++ / Flutter bridge 的开发者。本文不包含系统输入法注册、候选窗绘制、平台权限申请、`librime` 数据目录准备或 Flutter 页面设计。

## 当前适用范围

当前 runbook 适用于已落地的 C ABI host smoke：

- `radishlex_ffi_contract`
- macOS install/upgrade startup gate、Linux product startup gate、Manager/InputMethod candidate validation
- legacy/Rime/personalized Rime session 创建、版本化学习上下文和释放
- 版本化 key result、snapshot、commit、学习处置和个人化状态
- structured snapshot / candidate view 的 display/engine index 映射
- userdb learning status
- userdb sync preflight
- userdb add / explicit restore / delete / list
- rank explain
- dictionary inspect / export / import
- import batches 查询
- Manager status-only 产品摘要与隔离资格 run
- platform binding style view copy / release smoke
- error object 读取和释放

Rust host smoke 只能证明 ABI 契约；每个平台绑定层仍须按本 runbook 提供本语言的 wrapper 测试，真实产品还要另行证明平台生命周期、隐私信号来源和用户可见行为。

输入侧 C 声明以 `crates/ime-ffi/include/radishlex_input.h` 为准，并由 C11 / Objective-C 编译测试约束。当前仍没有恢复码、设备授权或设备撤销的 native command symbol；这些能力不属于本输入调用契约。

## 调用顺序

### 0a. macOS 产品业务初始化前依次执行两层门禁

macOS Manager 与 InputMethod 的正常产品启动必须先调用：

```text
radishlex_product_install_startup_gate(request_v1, result_v1, error_out)
radishlex_product_upgrade_startup_gate(request_v1, result_v1, error_out)
```

外层 install gate 先检查程序事务，适用的终态才核对当前组件的[磁盘身份](../ffi-product-upgrade-reference.md#外层-install-startup-gate)。内层 upgrade gate 再检查数据事务。平台只提供固定用户域的 `Application Support/RadishLex` 和当前有效 uid，不能从命令行、环境变量、UI 或业务代码取得路径或签名依据。

Manager 在主窗口加载时设置私有权限掩码。正常分支通过两层门禁后才在[既有主窗口](../../apps/radishlex-manager/macos/Runner/MainFlutterWindow.swift)中创建 Flutter、注册插件和运行通道，再转发父类启动通知。IMK 在创建 `IMKServer` 前消费两层结果。settings、userdb 和 Rime 业务初始化都必须晚于两个允许结果。

外层 gate 只有下列 decision 可以继续到数据 gate：

```text
RADISHLEX_INSTALL_GATE_ALLOWED_FIRST_LAUNCH
RADISHLEX_INSTALL_GATE_ALLOWED_NO_INSTALL_STATE
RADISHLEX_INSTALL_GATE_ALLOWED_TERMINAL_RECEIPT
```

数据 gate 只有下列 decision 可以启动：

```text
RADISHLEX_STARTUP_GATE_ALLOWED_FIRST_LAUNCH
RADISHLEX_STARTUP_GATE_ALLOWED_NO_UPGRADE_STATE
RADISHLEX_STARTUP_GATE_ALLOWED_TERMINAL_RECEIPT
```

任一层出现 active guard、非终态 receipt、损坏 receipt、中断 artifact、未知对象、unsafe root/state 或 identity drift 都必须阻止启动；外层 `completed remove` 同样阻断。非 `Ok` status、result version 不是 v1、未知 decision/error/state 或 native symbol 缺失同样失败关闭。平台不能为了恢复启动而创建目录、chmod、删除 sidecar/receipt 或改用 fixture；现场处置只能交给对应协调器。

两层门禁都只读。即使旧兼容路径允许缺根或缺状态，也不能据此认定首次安装、证明实际运行来源或补写回执。[首装](../macos-installation-transaction.md#首装与保留数据重装)由 Installer 独立判定。平台只能在两层允许后按既有启动流程创建正常数据目录。

### 0b. Linux 产品业务初始化前执行共用门禁

Linux Manager 与 Fcitx addon 使用同一 additive C ABI：

```text
radishlex_linux_product_startup_gate(request_v1, result_v1, error_out)
```

request 的 build identity 必须由 native target 在编译期固定为 `development-staged` 或 `debian-system-product`，component 固定为 Manager 或 Fcitx addon；component path 只能由 host 从当前 loaded executable/shared object 取得 canonical 路径，不能由 Dart、UI、环境变量或命令行传入。调用 startup ABI 前，binding 必须以 `dladdr` 与 canonical path 验证 startup/error symbols 来自 component 的精确 sibling FFI；Fcitx 还必须验证全部输入热路径 FFI symbols 来自同一 sibling，拒绝 `LD_LIBRARY_PATH`、preload 或其他 loader interposition。该 symbol 与 request/result v1 是独立 Linux 产品启动控制面，不改变 `radishlex_ffi_contract.version = 9` 或 session/key ABI。

调用顺序必须为：

```text
Manager: umask(0077) -> Linux startup gate -> Flutter application/engine -> Dart/settings/userdb
Fcitx:   factory startup gate -> move-only permit -> Engine -> linked FFI/XDG/privacy/Rime
```

Rust gate 直接只读解析固定 `/var/lib/dpkg/status`、`/var/lib/radishlex/install-v1` 与产品 manifest/component；terminal receipt 的 source/target staging 必须重新打开 actual `.deb`/evidence，并按 receipt proof、installed control 与完整 hard dependency relationship 复验。Manager component scope 覆盖完整 bundle tree；Fcitx scope 覆盖 addon、FFI、RimeData 与两份 metadata，并验证 Manager/Fcitx 两份 FFI equivalence、ABI 与 data contract。该 scope 不运行 fontconfig family/glyph probe，也不冒充 L6 全系统证据。gate 不得执行 `dpkg`、创建/修改 state、删除 guard/tmp/receipt、解析 XDG 或打开 userdb/settings/privacy/Rime。development build 只有在 system state/receipt 均不存在且 package 严格 `NotInstalled` 时接受 `AllowedDevelopment + DevelopmentStateAbsent`；product build 只有 terminal installed artifact、Installed package/version/architecture、dependency 与上述 scope 全部一致时接受 `AllowedProduct + InstalledReceiptVerified`。

active/异常 guard、临时或非终态 receipt、Config-Files/半配置/未知 package state、completed remove、product receipt 缺失、development/system 身份交叉、任何 identity drift、未知 result/version/value 或非 `Ok` status 都阻止业务初始化。platform binding 不能自行恢复、降级到 staged profile、创建状态目录或清理现场；恢复只能由另行授权的 opaque privileged command 进入。真实 ARM64 release pair 已冻结 startup-enabled payload 身份；该调用顺序、精确 sibling origin 与只读副作用目前仍只由仓库合成状态和 C++ contract 证明，尚无 package-installed startup 动态证据。

### 1. 进程启动后读取 ABI contract

平台绑定层初始化时先调用：

```text
radishlex_ffi_contract(contract_out, error_out)
```

当前必须识别：

```text
version = 9
session_thread_policy = owner_thread
panic_boundary = catch_unwind
```

处理规则：

- `contract_out` 必须是有效输出指针。
- 返回非 `Ok` 时读取并释放 `error_out`。
- 不认识的 `version` 或 `session_thread_policy` 不能静默继续；绑定层应拒绝启用输入热路径，并给出可诊断错误。
- `panic_boundary = catch_unwind` 只说明 Rust 侧不会让 panic 穿过 C ABI；平台绑定层仍必须按返回码处理失败。

### 2. 在固定线程创建 session

当前 `RadishLexSession*` 绑定创建线程。平台绑定层必须选择一个固定调用线程：

- 桌面平台可使用输入法主线程或专门的 IME worker thread。
- Android 可使用明确串行化的 IME 调用线程。
- Flutter bridge 不应从任意 isolate / background callback 直接操作同一个 session。

创建入口：

```text
radishlex_session_new(error_out)
radishlex_session_new_with_options(options, error_out)
radishlex_session_new_rime(options, error_out)
radishlex_session_new_personalized_rime(options, error_out)
radishlex_session_new_personalized_rime_with_user_phrase_recall(options, error_out)
```

规则：

- session 创建成功后，后续 `reset`、`set_schema`、`handle_key_event`、`snapshot_new`、`select_candidate`、`select_candidate_from_snapshot` 和 `engine_kind` 都必须回到创建线程调用。
- 跨线程误用返回 `InvalidState`；无 `error_out` 的 session 读取入口返回空值，例如 `radishlex_session_engine_kind` 返回 `0`。
- 不要把 `RadishLexSession*` 放进全局并允许多个平台线程直接调用。
- 如果平台输入事件来自多个线程，先投递到 session owner thread，再调用 C ABI。
- `radishlex_session_free` 也必须投递到 session owner thread；非 owner thread 调用是 no-op，不能把它误判为已经释放。
- 首个 Rime session 同时固定进程 runtime owner thread；后续 Rime session 也必须在该固定线程创建和使用，不能只满足“各自回到自己的创建线程”。
- `radishlex_rime_runtime_shutdown` 不是 session 操作，只能在同一 runtime owner thread、进程 teardown、全部 Rime session 已释放且不再接收输入事件时调用。
- personalized Rime options 的 `userdb_path` 与 `session_id` 必须在创建调用期间保持有效；Rust 会复制必要值，不保存平台裸指针。`session_id` 只是本地事件关联键，不能复用设备 ID、账号 ID 或同步身份。
- personalized session 的数据库打开或 migration 失败会以 `storage_unavailable` 退化为 engine 输入，不会删除或重建数据库；平台必须读取 snapshot 状态，不能把 session 创建成功误判为个人化存储可用。

### 3. 每次调用都按 `error_out` 规范处理

带 `error_out` 的函数使用统一模式：

```text
RadishLexError* error = NULL;
status_or_handle = radishlex_xxx(..., &error);
```

规则：

- 调用前把 `error` 初始化为空指针。
- 返回 `Ok` 或非空 handle 时，`error` 应为空；若不为空也必须释放，避免绑定层泄漏。
- 返回非 `Ok` 或空 handle 时，先读取 `radishlex_error_code(error)` 和 `radishlex_error_message(error)`，再调用 `radishlex_error_free(error)`。
- 不能只按错误消息做分支；分支必须依赖 `RadishLexStatusCode`。
- 错误消息只用于诊断日志，不得展示或上传为包含用户输入上下文的遥测数据。

当前常见错误处理：

```text
InvalidArgument: 空指针、非法 UTF-8、非法 bool 标志、候选越界、格式不合法
InvalidState: 当前构建不支持 Rime、session 跨线程误用
EngineError: 底层 engine 或 native Rime 错误
UserDbError: SQLite、文件读写或 userdb 内部错误
InternalError: Rust panic 被 FFI 边界捕获，或内部不变量失败
```

### 4. 读取 string view 时立即复制

`RadishLexStringView` 是借用 view：

```text
data: *const u8
len: usize
```

规则：

- `data + len` 是 UTF-8 字节片段，不保证 NUL 结尾。
- 读取时按长度复制为平台字符串；不要调用需要 NUL 结尾的 C string API。
- `len = 0` 时 `data` 可以为空指针。
- view 只在所属 handle 存活期间有效。
- 读取 candidate、term 或 import batch view 后，如果需要跨调用、跨线程或异步展示，必须复制到平台自有内存。

所属关系：

```text
snapshot schema / preedit / candidate view -> RadishLexSnapshot*
key result commit / borrowed snapshot -> RadishLexKeyResult*
user term view -> RadishLexUserTermList*
deleted term view -> RadishLexDeletedTermList*
import batch view -> RadishLexImportBatchList*
error message -> RadishLexError*
buffer data -> RadishLexBuffer*
```

### 5. 按所有权释放 handle

每个 Rust 分配的 handle 都必须用对应释放函数释放：

```text
RadishLexSession*          -> radishlex_session_free
RadishLexKeyResult*        -> radishlex_key_result_free
RadishLexSnapshot*         -> radishlex_snapshot_free
RadishLexBuffer*           -> radishlex_buffer_free
RadishLexUserTermList*     -> radishlex_userdb_terms_free
RadishLexDeletedTermList*  -> radishlex_userdb_deleted_terms_free
RadishLexImportBatchList*  -> radishlex_userdb_import_batches_free
RadishLexRankExplain*      -> radishlex_userdb_rank_explain_free
RadishLexError*            -> radishlex_error_free
```

规则：

- `*_free(NULL)` 是允许的。
- 不要用平台 allocator 释放 Rust handle。
- 不要重复释放同一个 handle。
- 释放 handle 后，所有从该 handle 借出的 pointer / view 立即失效。
- 释放入口会捕获 panic，但这不是重复释放或 use-after-free 的兜底许可。

## 功能调用清单

### 输入热路径

按会话选择配对的创建和选词入口。两种产品会话都使用 `RadishLexPersonalizedRimeSessionOptions`。

| 平台 | 创建会话 | 选择当前候选 |
| --- | --- | --- |
| [macOS IMK](../../platforms/macos-imk/Sources/RadishLexBridge.m) | `radishlex_session_new_personalized_rime_with_user_phrase_recall` | `radishlex_session_select_candidate_from_snapshot(session, selection_id, index, result_out, error_out)` |
| [Linux Fcitx5](../../platforms/linux-fcitx5/src/linked_ffi_api.cpp) | `radishlex_session_new_personalized_rime` | `radishlex_session_select_candidate(session, index, result_out, error_out)` |

按键和选词各返回独立的 `RadishLexKeyResult`。以下为一次成功按键的读取顺序。选择时先更新学习上下文，按上表调用对应入口，再对新结果执行同一套读取、复制和释放步骤。

```text
radishlex_session_set_learning_context(session, context, error_out)
radishlex_session_handle_key_event(session, event, result_out, error_out)
radishlex_key_result_consumed(result)
radishlex_key_result_commit_present(result)
radishlex_key_result_commit(result)  // 仅在有提交时复制
radishlex_key_result_learning_disposition(result)
radishlex_key_result_snapshot(result)
radishlex_snapshot_personalization_status(borrowed_snapshot)
radishlex_snapshot_preedit(borrowed_snapshot)
radishlex_snapshot_cursor(borrowed_snapshot)
radishlex_snapshot_candidate_count(borrowed_snapshot)
radishlex_snapshot_selection_id(borrowed_snapshot)  // 召回会话保存所见代号
radishlex_snapshot_candidate(borrowed_snapshot, index, candidate_out, error_out)  // 逐项复制
radishlex_key_result_free(result)
```

按 `candidate_count` 展示全部候选，索引从零开始。macOS 满页时引擎提供五项，追加项的显示索引为 `5`，可用数字键 6 选择。数字键 5 仍选索引 `4`，它可能只确认一段并更新预编辑。切勿把页大小当作显示上限，或把数字键值、`engine_index` 当作显示索引。

规则：

- 真实平台壳必须使用 `radishlex_session_handle_key_event`；`push_key` 与 `push_key_event` 会丢弃 KeyOutcome，只保留为兼容和测试入口。
- 产品输入必须创建 personalized Rime session；普通 Rime session 的个人化状态为 `not_enabled`，对其调用 `set_learning_context` 返回 `InvalidState`。
- 平台在按键、候选选择或 composition commit 前，根据 secure input、敏感应用、隐私模式和上下文可信度更新版本化 learning context。context kind 只能使用受控枚举。上下文变化后刷新已有 composition 的 snapshot；显式启用召回时，刷新前发起的选择仍使用它原来显示的代号，由 Rust 拒绝过期选择。
- secure input、敏感应用或未知上下文必须得到 `policy_blocked` 的 engine-only snapshot；隐私模式可以读既有本地摘要，但 learning disposition 不能为 `recorded`。
- `consumed = 0` 时平台把按键交还宿主；`commit_present = 1` 时立即复制并提交 commit。
- key result 中的 snapshot 与 consumed / commit 来自同一次按键处理，不能用下一次独立 snapshot 调用拼接。
- `radishlex_key_result_snapshot` 返回借用指针，不得调用 `radishlex_snapshot_free`；释放 key result 后该 snapshot 与全部 view 一并失效。
- 候选选择返回 owned key result；分段候选可能 `commit_present = 0`，此时平台只应用同一结果中的 snapshot，不得把候选展示文本直接提交。
- 独立 `radishlex_session_snapshot_new` 用于主动取得当前状态，例如上下文变化后的刷新。复制后调用 `radishlex_snapshot_free`。已有 snapshot 不会跟随 session 后续输入自动更新。
- `RadishLexCandidateView.index` 是 display index，`engine_index` 用于诊断和映射复验，召回项的值为 `SIZE_MAX`。旧会话将 display index 传给 `radishlex_session_select_candidate`。通过 `radishlex_session_new_personalized_rime_with_user_phrase_recall` 创建的会话在复制 snapshot 时保存 `radishlex_snapshot_selection_id`，选择时将所见代号和 display index 传给 `radishlex_session_select_candidate_from_snapshot`。过期结果无 commit，平台应用返回的刷新快照。[快照选择合同](../ffi-boundary.md#key-result-与候选选择)
- `learning_disposition = failed` 不撤销 engine commit；平台仍须提交文本，只记录不含输入内容、候选和路径的受控状态码。
- `radishlex_session_free` 只销毁该 session。不要在应用或 client 切换时关闭进程 runtime。进程退出时释放全部会话，再调用 `radishlex_rime_runtime_shutdown(error_out)`。该调用可重复，仍有活动会话时须将 `InvalidState` 作为生命周期错误处理。

### Userdb 和 dictionary 管理

管理入口必须显式传入 SQLite 路径或文件路径：

```text
radishlex_userdb_learning_status(db_path, summary_out, error_out)
radishlex_userdb_sync_preflight(db_path, summary_out, error_out)
radishlex_userdb_add_term(db_path, input_code, text, reading, error_out)
radishlex_userdb_restore_term(db_path, input_code, text, reading, error_out)
radishlex_userdb_delete_term(db_path, input_code, text, reading, error_out)
radishlex_userdb_terms_new(db_path, error_out)
radishlex_userdb_deleted_terms_new(db_path, error_out)
radishlex_userdb_dictionary_inspect(file_path, summary_out, error_out)
radishlex_userdb_dictionary_export(db_path, file_path, summary_out, error_out)
radishlex_userdb_dictionary_import(db_path, file_path, source_name, dry_run, summary_out, error_out)
radishlex_userdb_import_batches_new(db_path, error_out)
```

规则：

- 这些入口不暴露 SQLite connection、statement 或 row 指针。
- `add_term` 只处理未删除词条，不能清除 tombstone 或 suppressed；只有用户明确触发的 `restore_term` 可以执行版本更新的显式恢复。绑定层不得在普通新增、导入或输入选择后自动调用 restore。
- `delete_term` 写入 tombstone 并阻断旧 selection、weight、导入和旧状态复活；调用成功不表示远端同步已经开放。
- active/suppressed term list 与 deleted term list 是两个独立 owned handle；两类 `get` 返回的字符串都只借用到对应 handle 释放前。绑定层必须先复制 deleted identity、删除时间和非敏感 reason，再释放 handle；不得把 view 指针缓存进 widget/model。
- deleted list 只用于展示 tombstone 和承接用户明确确认的 `restore_term`，不能读取 P1 原始事件，也不能在刷新、导入或普通选择后自动恢复。
- learning status 只返回聚合计数、latest timestamp 和 `plaintext_payload / p1_raw_details / context_stats = false` 标记；不得把 P1 原始选择事件、负反馈 reason 明细、上下文统计或用户词明文导出给管理 UI。
- dictionary import 的 `dry_run` 使用 `0 / 1`，其他值返回 `InvalidArgument`。
- dictionary export 只导出用户明确管理的 P2 词条，不导出 P1 原始选择事件、负反馈明细、上下文统计或 ranker 权重摘要。
- import batches 是本地审计信息，不作为云端同步 payload。

### 产品升级候选验证

下列接口只能由各自 bundle 内的 `Contents/Helpers/RadishLexUpgradeValidationHost` 调用。普通 Dart bridge、InputMethod controller、安装参数或通用 CLI 不得直接暴露这些接口。

```text
radishlex_manager_upgrade_validate_candidate(request_v1, summary_v1, error_out)
radishlex_input_method_upgrade_validate_candidate(request_v1, summary_v1, error_out)
```

规则：

- [原生 host](../../platforms/macos-product/UpgradeValidationHosts/Sources/RLXUpgradeValidationSupport.m)无参数时检查迁移候选，`--post-switch` 时检查最终路径的 `userdb.sqlite3`。Manager 在这两种模式下分别检查设置备份和产品设置，验证 current-schema 管理查询与 settings format v1 兼容。InputMethod 使用本 bundle 只读 RimeData/schema 与隔离临时 Rime user data。锁定 YAML 只允许部署到该临时目录，不能写入 bundle、Application Support 或受检数据库。
- 两个 FFI request 的路径字段仅由原生 host 解析固定产品位置后填写。拒绝外部路径及上述两种形式以外的所有参数。
- validation summary version 固定为 v1。Manager 只能设置 management/settings check，InputMethod 只能设置 personalized runtime/candidate signal check；schema 必须与 receipt 目标一致。
- 两种模式下受检数据库都须保持全字节不变，调用前后都不得存在 WAL/SHM/journal。不得产生选择、负反馈、导入、同步或 settings 写入。
- FFI summary 不是持久化授权。只有持有 upgrade guard 的协调核心[按阶段复验回执、数据库身份与 sidecar](../ffi-product-upgrade-reference.md#evidence-转换)后，才能记录 validation evidence 并推进状态。

## 平台绑定注意事项

### Swift / Objective-C

- 用 `Data(bytes:count:)` 或等价方式按 `RadishLexStringView.len` 复制 UTF-8，不要把 view 当作 NUL 结尾字符串。
- 用一个 owner queue 串行访问 `RadishLexSession*`。
- 用 `defer` 或 wrapper `deinit` 释放 key result 和其他 owned handle；从 key result 借用的 snapshot 不单独释放。
- 错误对象读取后立即释放；不要把 `RadishLexError*` 存进异步闭包。

### Kotlin / JNI

- JNI 层保存 native handle 时必须绑定到一个串行调度线程。
- 从 native 读取 string view 后立即复制成 `jstring` 或 byte array。
- `close()` / `finalize` 不能作为唯一释放路径；上层需要显式生命周期。
- JNI 异常只包装 FFI status，不应吞掉 `RadishLexStatusCode`。

### C / C++

- 用 RAII wrapper 管理 `RadishLexSession*`、`RadishLexKeyResult*`、独立 `RadishLexSnapshot*`、`RadishLexBuffer*` 和 `RadishLexError*`。
- wrapper 类型应禁止复制，允许 move。
- 所有 C ABI 调用都应封装在检查返回码的薄函数里，不要在业务代码里散落裸调用。
- string view 转 `std::string` 时必须使用 `(ptr, len)` 构造。

### Flutter bridge

- Dart FFI 层不要跨 isolate 直接复用同一个 session pointer。
- 如果 manager UI 只是管理 userdb，可不创建输入 session，只调用显式路径的 userdb / dictionary 入口。
- Bridge 返回给 Dart 的字符串必须已经复制到 Dart owned memory 或通过 Rust buffer 明确释放。
- 输入热路径不应经过 Flutter UI isolate；真实平台壳应直接调用 Rust FFI。

## Smoke 要求

每个平台绑定层进入真实平台壳前，至少补以下 smoke：

- contract 查询成功，能识别 `version = 9`、key result v2、按键/候选选择共用的 owned result 和 owner-thread policy。
- 外层 install gate 与数据 upgrade gate 分别覆盖 data root absent、状态目录 absent、终态允许、非终态阻止、active guard、损坏 receipt、中断 artifact 和 identity drift；外层另覆盖 `completed remove`，并检查两层门禁前后目录树与字节保持不变。
- Linux startup gate 覆盖 development/system 编译身份、receipt absent/terminal/nonterminal、guard/tmp、Config-Files/半配置、completed remove、staging proof、Manager bundle/Fcitx scope、双 FFI equivalence、sibling/input FFI symbol-origin 绑定源码合同、未知结果、Manager/Fcitx 顺序和 state/XDG 零写入；动态 preload/错误 sibling 正负测试随新的 Linux payload 补齐。
- Manager/InputMethod validation host 分别核对无参数和 `--post-switch` 的固定路径，拒绝其他参数。覆盖候选损坏、双端打开失败、字节保持不变和 sidecar 零残留。
- 创建 session 后在 owner thread 上 handle key，核对 consumed / commit / 同事件 snapshot，提交候选并释放所有 owned handle。
- personalized session smoke 覆盖受控 learning context、display/engine index 不同仍提交正确候选、selection 的 `recorded/deferred`、学习失败不丢 commit，以及 storage/read/rank 退化状态。
- secure、敏感或 unknown context 断言不读取不写入个人化数据；隐私模式断言可读既有排序但不新增 selection、term 或 weight。
- 从非 owner thread 调用 session mutation 返回 `InvalidState`。
- 非 UTF-8、空指针、非法 bool、候选越界能返回稳定错误码并释放 error。
- key result / snapshot / term list / import batch list 的 string view 能按长度复制，并在释放所属 handle 后继续使用已复制值。
- `*_free(NULL)` 不崩溃。
- 两个 Rime session 共享进程 runtime；释放其中一个后另一个仍可输入，全部释放后显式 runtime shutdown 成功，活动 session 存在时 shutdown 返回 `InvalidState`。
- userdb 管理入口使用显式临时 SQLite 路径，不读取真实用户输入法目录；learning status smoke 需要断言 P1 明细和上下文统计标记为 false，并覆盖 add 不能复活 tombstone、restore 只能由独立入口执行。
- 本仓库 Rust host smoke 已覆盖 key result / snapshot / user term / import batch / error 的复制后释放；平台 wrapper 仍需在本语言层复验同一规则。

推荐本仓库先用以下命令复验 Rust 侧基线：

```text
cargo test -p radishlex-ime-ffi
RIME_INCLUDE_DIR=/opt/homebrew/opt/librime/include RIME_LIB_DIR=/opt/homebrew/opt/librime/lib cargo test -p radishlex-ime-ffi --features native-rime
./scripts/check-repo.sh
```
