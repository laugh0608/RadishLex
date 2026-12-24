---
maintenance: normative
---

# FFI Dictionary Reference

本文面向 Rust FFI 和 Flutter Manager 的绑定与测试维护者，列出本地词条、导入审计、学习状态、同步前置检查和单候选排序解释的调用及字段。跨语言[所有权与生命周期](ffi-boundary.md#所有权与生命周期)、[错误语义](ffi-boundary.md#错误语义)和按键热路径由 FFI 边界定义。

## 调用清单

以下按参数顺序列出符号，类型与返回值见 [ABI 实现](../crates/ime-ffi/src/abi.rs)和[词条入口](../crates/ime-ffi/src/abi/user_terms.rs)。调用前核对 [ABI 版本与必需符号](ffi-boundary.md#ffi-contract)。`db_path` 是调用方显式指定的 UTF-8 SQLite 路径，管理接口不隐式读取系统输入法目录。`error_out` 非空时须可写，返回的错误对象由调用方按合同释放。

```text
radishlex_ffi_contract(contract_out, error_out)
radishlex_userdb_add_term(db_path, input_code, text, reading, error_out)
radishlex_userdb_restore_term(db_path, input_code, text, reading, error_out)
radishlex_userdb_delete_term(db_path, input_code, text, reading, error_out)
radishlex_userdb_terms_new(db_path, error_out)
radishlex_userdb_terms_count(terms)
radishlex_userdb_terms_get(terms, index, term_out, error_out)
radishlex_userdb_terms_free(terms)
radishlex_userdb_deleted_terms_new(db_path, error_out)
radishlex_userdb_deleted_terms_count(terms)
radishlex_userdb_deleted_terms_get(terms, index, term_out, error_out)
radishlex_userdb_deleted_terms_free(terms)
```

```text
radishlex_userdb_dictionary_inspect(file_path, summary_out, error_out)
radishlex_userdb_dictionary_export(db_path, file_path, summary_out, error_out)
radishlex_userdb_dictionary_import(db_path, file_path, source_name, dry_run, summary_out, error_out)
radishlex_userdb_import_batches_new(db_path, error_out)
radishlex_userdb_import_batches_count(batches)
radishlex_userdb_import_batches_get(batches, index, batch_out, error_out)
radishlex_userdb_import_batches_free(batches)
```

```text
radishlex_userdb_learning_status(db_path, summary_out, error_out)
radishlex_userdb_sync_preflight(db_path, summary_out, error_out)
radishlex_userdb_rank_explain_new(db_path, input_code, candidate_text, reading, context_kind, error_out)
radishlex_userdb_rank_explain_view(explain, view_out, error_out)
radishlex_userdb_rank_explain_free(explain)
```

## 数据边界

词库文件接口只处理用户明确管理的 P2 词条，使用[六字段 TSV 格式](personalization-learning.md#用户词库导入导出格式)。不记录或导出 P1 选择事件、负反馈明细和上下文统计，不导出 ranker 权重摘要或 `deleted` 词条。[三态导出回归](../crates/ime-userdb/src/store/tests.rs)对照同一库中的三种状态。

当前常量：

```text
RADISHLEX_DICTIONARY_FORMAT_USER_TERMS_V1 = 1
RADISHLEX_SYNC_CLASS_P2_ENCRYPTED_SYNC = 2
```

## 本地词条与 deleted tombstone view

`radishlex_userdb_terms_new/count/get/free` 返回 active / suppressed 用户词条。`RadishLexUserTermView.status` 取值见下方常量。ABI v5 在 view 末尾增加 `import_batch_id: i64` 与 `import_batch_id_present: u8`，用于关联最近一次实际写入该词条的本地导入批次。

`RadishLexUserTermView`：

```text
id: i64
input_code: RadishLexStringView
text: RadishLexStringView
reading: RadishLexStringView
reading_present: u8
source: u32
status: u32
weight: f64
created_at_ms: i64
updated_at_ms: i64
last_used_at_ms: i64
last_used_at_present: u8
import_batch_id: i64
import_batch_id_present: u8
```

稳定 source 常量：`engine_selection = 1`、`manual_import = 2`、`manual_add = 3`、`phrase_learning = 4`。稳定 status 常量：`active = 1`、`suppressed = 2`、`deleted = 3`；其中 deleted 只用于跨入口状态常量兼容，不会出现在 user term list。

`radishlex_userdb_deleted_terms_new/count/get/free` 返回独立的只读 tombstone handle。`RadishLexDeletedTermView`：

```text
input_code: RadishLexStringView
text: RadishLexStringView
reading: RadishLexStringView
reading_present: u8
deleted_at_ms: i64
reason: RadishLexStringView
```

规则：

- `radishlex_userdb_add_term` 使用 `manual_add` 来源。恢复须由用户明确发起，选择、导入、新增或刷新均不得隐式调用 `restore_term`。
- `radishlex_userdb_add_term`、`radishlex_userdb_delete_term` 和 `radishlex_userdb_restore_term` 必须显式传入 UTF-8 SQLite 路径、输入码、词条文本和可选 reading。
- `radishlex_userdb_add_term` 只新增或更新未删除词条，不能清除 tombstone 或隐式解除 suppress；`radishlex_userdb_restore_term` 是唯一显式恢复动作，必须沿用 userdb 的严格新版本与原子清除 tombstone 语义。
- 这些入口只表达用户明确管理的 P2 词条操作，不记录 P1 selection event、negative feedback 或上下文统计。
- `radishlex_userdb_delete_term` 必须沿用 userdb tombstone 语义，后续旧权重或普通导入不得立即复活该词条。
- `radishlex_userdb_terms_new` 返回只读 `RadishLexUserTermList*`，由 `radishlex_userdb_terms_free` 释放。
- `radishlex_userdb_terms_get` 返回的 string view 借用自 term list handle，平台端只能在 list 释放前读取，不得缓存指针。
- `radishlex_userdb_deleted_terms_new` 返回只读 `RadishLexDeletedTermList*`。`count` 提供条数，`get` 的 view 借用自该 handle，平台端必须复制 input code、text、reading、deleted timestamp 和 reason 后再调用 `radishlex_userdb_deleted_terms_free`。
- deleted list 只提供 explicit restore 所需的 P2 identity 与删除摘要，不提供 P1 原始 selection/negative event、上下文、SQL row ID 或内部 tombstone version；普通导入、学习和新增不得据此隐式调用 restore。
- `import_batch_id` 只用于本地审计，不进入 P2 导出或同步 payload；v3 升级遗留或从未被实际导入写入的词条必须返回 `import_batch_id_present = 0`，dry run 不创建或改写关联。后续非导入学习不会伪造新的 batch id，既有导入关联仍作为审计来源保留。
- user-term view 的结构布局已随该字段升级到 ABI v5；manager 产品绑定同时校验 ABI contract 与必需 symbol 集。

## Inspect 与 export

`RadishLexDictionaryInspectSummary`：

```text
format_version: u32
record_count: usize
sync_class: u32
```

`RadishLexDictionaryExportSummary`：

```text
format_version: u32
exported_terms: usize
sync_class: u32
```

规则：

- `radishlex_userdb_dictionary_inspect` 只读取导入文件并返回格式版本、记录数和同步分类，不打开 userdb。
- `radishlex_userdb_dictionary_export` 必须显式传入 SQLite 路径和输出文件路径，只导出 active / suppressed 用户词条字段。

## Import

`RadishLexDictionaryImportSummary`：

```text
import_batch_id: i64
import_batch_id_present: u8
total_records: usize
imported_terms: usize
inserted_terms: usize
updated_terms: usize
skipped_deleted_terms: usize
skipped_duplicate_terms: usize
dry_run: u8
```

规则：

- `radishlex_userdb_dictionary_import` 必须显式传入 SQLite 路径、输入文件路径、可选 source name 和 `dry_run` 的 `0 / 1` 值。
- `dry_run = 1` 时复用实际导入分类逻辑，但不写入词条或 import batch。
- `dry_run = 0` 时先在事务内记录 import batch，再把实际插入或更新的词条关联到该 batch id；任一步失败都整体回滚。导入仍遵守 deleted tombstone，不复活用户已删除词条。

## Import batch view

`RadishLexImportBatchView`：

```text
id: i64
source_name: RadishLexStringView
total_records: usize
imported_terms: usize
inserted_terms: usize
updated_terms: usize
skipped_deleted_terms: usize
skipped_duplicate_terms: usize
created_at_ms: i64
notes: RadishLexStringView
notes_present: u8
```

规则：

- `radishlex_userdb_import_batches_new` 返回只读 `RadishLexImportBatchList*`，由 `radishlex_userdb_import_batches_free` 释放。只通过该列表读取批次来源和统计，不暴露 SQLite handle、statement 或 row 指针。
- import batch view 中的 string view 借用自 batch list handle，平台端只能在 list 释放前读取，不得缓存裸指针。
- 所有布尔字段只接受 `0` 或 `1`；未知 format version 或 sync class 必须明确拒绝。
- 错误消息、诊断和测试输出不得包含导入文件正文、真实本机路径或 P1 原始事件。

## 学习状态与排序

以下只读摘要和解释不返回 SQLite 句柄。只读指结果的业务语义，打开数据库仍可能执行迁移和权限维护。

### Learning status summary

`RadishLexLearningStatusSummary`：

```text
schema_version: i64
plaintext_payload: u8
p1_raw_details: u8
context_stats: u8
active_user_terms: usize
suppressed_user_terms: usize
ranker_weights: usize
deleted_term_tombstones: usize
selection_events: usize
negative_feedback: usize
import_batches: usize
latest_user_term_updated_at_ms: i64
latest_user_term_updated_at_present: u8
latest_selection_event_at_ms: i64
latest_selection_event_at_present: u8
latest_negative_feedback_at_ms: i64
latest_negative_feedback_at_present: u8
latest_deleted_term_at_ms: i64
latest_deleted_term_at_present: u8
latest_import_batch_at_ms: i64
latest_import_batch_at_present: u8
latest_activity_at_ms: i64
latest_activity_at_present: u8
```

`plaintext_payload`、`p1_raw_details` 和 `context_stats` 当前固定为 `0`，表示该入口不生成明文同步 payload、不导出 P1 原始事件明细、不返回上下文分布统计。`*_present` 字段用于区分对应 latest timestamp 不存在和存在但值为 `0`。

- `radishlex_userdb_learning_status` 必须显式传入 UTF-8 SQLite 路径，函数只在调用期间打开数据库并运行 migration / learning status 聚合查询。
- learning status 返回结构只包含 schema version、用户词条状态计数、ranker weight 计数、deleted tombstone 计数、P1 本地事件计数、本地审计计数、latest timestamp 和 `plaintext_payload / p1_raw_details / context_stats = false`。
- learning status 不返回用户词明文、选择事件明细、负反馈 reason 明细、上下文统计、导入批次内容、同步 payload、SQLite connection、statement 或 row 指针。
- 单个 `repr(C)` 摘要不包含 string view。

### Sync preflight summary

`RadishLexSyncPreflightSummary`：

```text
schema_version: i64
plaintext_payload: u8
syncable_user_terms: usize
syncable_ranker_weights: usize
syncable_deleted_terms: usize
local_selection_events: usize
local_negative_feedback: usize
local_import_batches: usize
```

`plaintext_payload` 当前固定为 `0`，表示没有生成明文同步 payload，也没有连接远端服务。`syncable_*` 是后续可进入加密对象的 P2 计数，`local_*` 是不得直接同步的 P1 或本地审计计数。

Rust 内部的 `UserDb::p2_plaintext_payloads()`、`ime-sync::SyncEnvelopeAssembler`、`ime-crypto::EncryptedObjectEnvelope` 和 `ime-sync::EncryptedSyncObjectDraft` 当前只用于 crate 内测试与 Rust 内部组装边界。FFI 不导出这些对象，也不导出 payload bytes、密文、hash、签名、key id 或上传草案。

- `radishlex_userdb_sync_preflight` 必须显式传入 UTF-8 SQLite 路径，函数只在调用期间打开数据库并运行 migration / preflight 计数。
- 返回结构只包含 schema version、P2 可同步对象计数、P1 本地事件计数、本地审计计数和 `plaintext_payload = false`。
- 函数不返回用户词明文、选择事件明细、负反馈明细、导入批次内容、同步 payload、SQLite connection、statement 或 row 指针。
- 该入口不连接 Go server，不执行加密、hash、签名、上传下载或冲突合并，也不暴露 Rust 内部 P2 plaintext payload 迭代器或 envelope / draft 类型。

### Rank explain view

`RadishLexRankExplainView` 字段：`input_code`、`candidate_text`、`reading`、`reading_present`、`context_kind`、`original_index`、`final_score`、`engine_order_factor`、`user_term_boost`、`frequency_boost`、`recency_boost`、`context_boost`、`negative_feedback_penalty`、`suppressed_penalty`、`deleted_penalty`。
规则：

- `radishlex_userdb_rank_explain_new` 必须显式传入 UTF-8 SQLite 路径、输入码、候选文本、可选 reading 和可选 context kind。
- 输入码和候选文本不能为空；reading 为空或空白时按无 reading 处理，context kind 为空或空白时按 `general`。
- 该入口只对单个候选返回稳定贡献项摘要，用 userdb 中匹配的用户词条、ranker weight 和删除 tombstone 调用 `ime-ranker`；不返回选择事件明细、负反馈 reason 明细、上下文统计分布、SQLite connection、statement、row 指针或同步 payload。
- 返回的 `RadishLexRankExplain*` 由 `radishlex_userdb_rank_explain_free` 释放；`radishlex_userdb_rank_explain_view` 返回的 string view 借用自该 handle，平台端必须在释放前复制。
- `final_score` 是 `ime-ranker` 对该候选的当前解释分数；平台 UI 可以展示摘要，但不得把这些字段作为输入热路径之外的业务真相源。
- rank explain 摘要允许包含候选文本和 reading，因为它面向用户正在管理的本地词条；不得扩展为 P1 原始事件明细、上下文分布、同步 payload 或 ranker 内部可变对象导出。
