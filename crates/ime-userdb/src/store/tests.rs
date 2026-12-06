use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{sync::Arc, sync::Barrier, thread};

use rusqlite::params;

use super::identity::legacy_stable_hash_hex;
use super::UserDb;
use crate::{
    decode_dictionary_terms_tsv, decode_dictionary_terms_tsv_document, encode_dictionary_terms_tsv,
    DictionaryTermRecord, DictionaryTermsFormat, NegativeFeedbackDraft, NegativeFeedbackReason,
    PrivacyLevel, SelectionEventDraft, TermSource, TermStatus, UserDbSchemaCompatibility,
    UserDbSyncPayloadObjectType, LEARNING_CASE_INSPECTION_VERSION,
};

fn temp_db_path(test_name: &str) -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    let mut path = std::env::temp_dir();
    path.push(format!(
        "radishlex-userdb-{test_name}-{}-{timestamp}.sqlite",
        std::process::id()
    ));
    path.to_string_lossy().into_owned()
}

fn remove_temp_db(path: &str) {
    for candidate in [
        path.to_owned(),
        format!("{path}-wal"),
        format!("{path}-shm"),
    ] {
        let _ = std::fs::remove_file(candidate);
    }
}

#[test]
fn migration_initializes_empty_database() {
    let db = UserDb::open_in_memory().expect("userdb opens");

    assert_eq!(db.schema_version().expect("schema version"), 9);
    assert!(db.list_active_terms().expect("terms").is_empty());
    assert!(db.list_import_batches().expect("batches").is_empty());
}

#[test]
fn read_only_file_inspection_does_not_migrate_or_rewrite_database() {
    let path = temp_db_path("read-only-inspection");
    {
        let connection = rusqlite::Connection::open(&path).expect("sqlite opens");
        connection
            .execute_batch(
                "CREATE TABLE legacy_sentinel (value TEXT NOT NULL);
                 INSERT INTO legacy_sentinel VALUES ('synthetic-preserve');
                 PRAGMA user_version = 1;",
            )
            .expect("legacy fixture is created");
    }
    let before = std::fs::read(&path).expect("fixture bytes are read");

    let inspection = UserDb::inspect_file(&path).expect("file inspection succeeds");

    assert_eq!(inspection.schema_version, 1);
    assert_eq!(inspection.supported_schema_version, 9);
    assert_eq!(
        inspection.compatibility,
        UserDbSchemaCompatibility::MigrationRequired
    );
    assert_eq!(
        std::fs::read(&path).expect("fixture bytes are read again"),
        before
    );
    assert!(!std::path::Path::new(&format!("{path}-wal")).exists());
    assert!(!std::path::Path::new(&format!("{path}-shm")).exists());
    remove_temp_db(&path);
}

#[test]
fn file_inspection_reports_future_schema_without_changing_it() {
    let path = temp_db_path("future-inspection");
    {
        let connection = rusqlite::Connection::open(&path).expect("sqlite opens");
        connection
            .execute_batch(
                "CREATE TABLE future_sentinel (value TEXT NOT NULL);
                 INSERT INTO future_sentinel VALUES ('synthetic-preserve');
                 PRAGMA user_version = 99;",
            )
            .expect("future fixture is created");
    }

    let inspection = UserDb::inspect_file(&path).expect("future schema is inspectable");

    assert_eq!(inspection.schema_version, 99);
    assert_eq!(inspection.compatibility, UserDbSchemaCompatibility::Future);
    let connection = rusqlite::Connection::open(&path).expect("sqlite reopens");
    let sentinel: String = connection
        .query_row("SELECT value FROM future_sentinel", [], |row| row.get(0))
        .expect("sentinel remains");
    assert_eq!(sentinel, "synthetic-preserve");
    drop(connection);
    remove_temp_db(&path);
}

#[test]
fn file_inspection_rejects_malformed_current_schema_without_rewriting_it() {
    let path = temp_db_path("malformed-current-inspection");
    {
        let connection = rusqlite::Connection::open(&path).expect("sqlite opens");
        connection
            .execute_batch(
                "CREATE TABLE incomplete_current_schema (value TEXT NOT NULL);
                 INSERT INTO incomplete_current_schema VALUES ('synthetic-preserve');
                 PRAGMA user_version = 9;",
            )
            .expect("malformed current fixture is created");
    }
    let before = std::fs::read(&path).expect("fixture bytes are read");

    let error = UserDb::inspect_file(&path).expect_err("malformed current schema is rejected");

    assert!(error.to_string().contains("user_terms"));
    assert_eq!(
        std::fs::read(&path).expect("fixture bytes are read again"),
        before
    );
    remove_temp_db(&path);
}

#[test]
fn explicit_candidate_migration_reports_source_and_target_schema() {
    let path = temp_db_path("explicit-candidate-migration");
    {
        let connection = rusqlite::Connection::open(&path).expect("sqlite opens");
        connection
            .execute_batch("PRAGMA user_version = 0;")
            .expect("empty candidate is created");
    }

    let summary =
        UserDb::migrate_and_validate(&path).expect("isolated candidate migration succeeds");

    assert_eq!(summary.source_schema_version, 0);
    assert_eq!(summary.target_schema_version, 9);
    assert!(summary.migrated);
    for suffix in ["-wal", "-shm", "-journal"] {
        assert!(
            !std::path::PathBuf::from(format!("{path}{suffix}")).exists(),
            "standalone candidate must not retain {suffix}"
        );
    }
    assert_eq!(
        UserDb::inspect_file(&path)
            .expect("migrated candidate inspects")
            .compatibility,
        UserDbSchemaCompatibility::Current
    );
    remove_temp_db(&path);
}

#[test]
fn concurrent_open_serializes_schema_initialization() {
    let path = temp_db_path("concurrent-schema-initialization");
    const CONCURRENT_OPENERS: usize = 8;
    let barrier = Arc::new(Barrier::new(CONCURRENT_OPENERS + 1));
    let handles = (0..CONCURRENT_OPENERS)
        .map(|_| {
            let path = path.clone();
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                UserDb::open(&path)
                    .and_then(|db| db.schema_version())
                    .expect("concurrent userdb open succeeds")
            })
        })
        .collect::<Vec<_>>();

    barrier.wait();
    for handle in handles {
        assert_eq!(handle.join().expect("open thread joins"), 9);
    }

    let db = UserDb::open(&path).expect("initialized userdb reopens");
    assert!(db.list_active_terms().expect("terms").is_empty());
    drop(db);
    remove_temp_db(&path);
}

#[test]
fn open_waits_for_short_database_initialization_lock() {
    let path = temp_db_path("open-waits-for-initialization-lock");
    let mut lock_holder = rusqlite::Connection::open(&path).expect("lock holder opens");
    let transaction = lock_holder
        .transaction_with_behavior(rusqlite::TransactionBehavior::Exclusive)
        .expect("exclusive initialization lock starts");
    transaction
        .execute_batch("CREATE TABLE lock_holder_sentinel (id INTEGER PRIMARY KEY);")
        .expect("lock holder writes synthetic schema");

    let worker_path = path.clone();
    let worker = thread::spawn(move || UserDb::open(worker_path));
    thread::sleep(Duration::from_millis(50));
    transaction
        .rollback()
        .expect("initialization lock rolls back");

    let db = worker
        .join()
        .expect("open worker joins")
        .expect("userdb open waits for the short initialization lock");
    assert_eq!(db.schema_version().expect("schema version"), 9);
    drop(db);
    drop(lock_holder);
    remove_temp_db(&path);
}

#[test]
fn live_input_and_manager_connections_share_wal_state() {
    let path = temp_db_path("shared-runtime-connections");
    let mut input_connection = UserDb::open(&path).expect("input connection opens");
    let mut manager_connection = UserDb::open(&path).expect("manager connection opens");

    input_connection
        .record_selection(
            SelectionEventDraft::new("synthetic-session", "gongxiang", "共享词", 0, 1)
                .with_reading("gong xiang")
                .with_context_kind("editor"),
        )
        .expect("input selection is recorded");
    assert_eq!(
        manager_connection
            .list_active_terms()
            .expect("manager reads input write")
            .len(),
        1
    );

    manager_connection
        .delete_term("gongxiang", "共享词", Some("gong xiang"))
        .expect("manager deletes term");
    let input_signals = input_connection
        .ranking_signals(
            "gongxiang",
            &[super::RankingCandidateIdentity::new(
                "共享词",
                Some("gong xiang"),
            )],
        )
        .expect("input reads manager tombstone");
    assert_eq!(input_signals.deleted_terms.len(), 1);

    manager_connection
        .restore_term("gongxiang", "共享词", Some("gong xiang"))
        .expect("manager restores term");
    assert_eq!(
        input_connection
            .fetch_term("gongxiang", "共享词", "gong xiang")
            .expect("input reads restored term")
            .expect("restored term exists")
            .status,
        TermStatus::Active
    );

    drop(manager_connection);
    drop(input_connection);
    remove_temp_db(&path);
}

#[test]
fn migration_upgrades_v1_import_batches() {
    let path = temp_db_path("migration-v1");
    {
        let connection = rusqlite::Connection::open(&path).expect("sqlite opens");
        connection
            .execute_batch(
                "
                CREATE TABLE import_batches (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    source_name TEXT NOT NULL,
                    term_count INTEGER NOT NULL,
                    created_at_ms INTEGER NOT NULL,
                    notes TEXT NOT NULL DEFAULT ''
                );
                INSERT INTO import_batches (source_name, term_count, created_at_ms, notes)
                VALUES ('legacy', 3, 42, '');
                PRAGMA user_version = 1;
                ",
            )
            .expect("legacy schema is created");
    }

    let db = UserDb::open(&path).expect("userdb migrates");
    assert_eq!(db.schema_version().expect("schema version"), 9);

    let batches = db.list_import_batches().expect("batches");
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].source_name, "legacy");
    assert_eq!(batches[0].total_records, 3);
    assert_eq!(batches[0].imported_terms, 3);
    assert_eq!(batches[0].inserted_terms, 3);

    remove_temp_db(&path);
}

#[test]
fn migration_upgrades_v3_terms_without_inventing_import_provenance() {
    let path = temp_db_path("migration-v3-import-batch");
    {
        let mut db = UserDb::open(&path).expect("v4 userdb opens");
        db.add_term("legacy", "合成旧词", None, TermSource::ManualAdd)
            .expect("synthetic term is added");
    }
    {
        let connection = rusqlite::Connection::open(&path).expect("sqlite reopens");
        connection
            .execute_batch(
                "
                ALTER TABLE user_terms DROP COLUMN import_batch_id;
                PRAGMA user_version = 3;
                ",
            )
            .expect("complete v4 schema is reduced to v3");
    }

    let db = UserDb::open(&path).expect("v3 userdb migrates");
    assert_eq!(db.schema_version().expect("schema version"), 9);
    let terms = db.list_active_terms().expect("terms");
    assert_eq!(terms.len(), 1);
    assert_eq!(terms[0].input_code, "legacy");
    assert_eq!(terms[0].import_batch_id, None);

    remove_temp_db(&path);
}

#[test]
fn malformed_v4_sync_schema_rolls_back_migration_without_advancing_version() {
    let path = temp_db_path("migration-v4-sync-rollback");
    {
        let mut db = UserDb::open(&path).expect("v6 userdb opens");
        db.add_term("preserve", "合成保留词", None, TermSource::ManualAdd)
            .expect("synthetic term is added");
    }
    {
        let connection = rusqlite::Connection::open(&path).expect("sqlite reopens");
        connection
            .execute_batch(
                "DROP TABLE sync_cycle_journal;
                 DROP TABLE sync_prepared_outbox;
                 DROP TABLE sync_local_objects;
                 DROP TABLE sync_remote_objects;
                 DROP TABLE sync_domain_state;
                 CREATE TABLE sync_domain_state (domain_id TEXT PRIMARY KEY);
                 PRAGMA user_version = 4;",
            )
            .expect("malformed v4 sync schema is created");
    }

    let error = UserDb::open(&path).expect_err("malformed v4 migration fails");
    assert!(error.to_string().contains("sync_domain_state"));
    let connection = rusqlite::Connection::open(&path).expect("sqlite reopens after rollback");
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("schema version");
    let term_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM user_terms WHERE input_code = 'preserve'",
            [],
            |row| row.get(0),
        )
        .expect("preserved term count");
    let remote_table_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master
             WHERE type = 'table' AND name = 'sync_remote_objects'",
            [],
            |row| row.get(0),
        )
        .expect("rolled back sync table count");
    let domain_columns = connection
        .prepare("PRAGMA table_info(sync_domain_state)")
        .expect("domain columns prepare")
        .query_map([], |row| row.get::<_, String>(1))
        .expect("domain columns query")
        .collect::<Result<Vec<_>, _>>()
        .expect("domain columns");
    assert_eq!(version, 4);
    assert_eq!(term_count, 1);
    assert_eq!(remote_table_count, 0);
    assert_eq!(domain_columns, vec!["domain_id"]);
    drop(connection);
    remove_temp_db(&path);
}

#[test]
fn malformed_v5_lifecycle_schema_rolls_back_without_advancing_version() {
    let path = temp_db_path("migration-v5-lifecycle-rollback");
    {
        let mut db = UserDb::open(&path).expect("v6 userdb opens");
        db.add_term(
            "preserve",
            "合成生命周期保留词",
            None,
            TermSource::ManualAdd,
        )
        .expect("synthetic term is added");
    }
    {
        let connection = rusqlite::Connection::open(&path).expect("sqlite reopens");
        connection
            .execute_batch(
                "DROP TABLE sync_trusted_lifecycle_events;
                 DROP TABLE sync_trusted_devices;
                 DROP TABLE sync_trusted_domains;
                 CREATE TABLE sync_trusted_domains (domain_id TEXT PRIMARY KEY);
                 PRAGMA user_version = 5;",
            )
            .expect("malformed v5 lifecycle schema is created");
    }

    let error = UserDb::open(&path).expect_err("malformed v5 migration fails");
    assert!(error.to_string().contains("sync_trusted_domains"));
    let connection = rusqlite::Connection::open(&path).expect("sqlite reopens after rollback");
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("schema version");
    let term_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM user_terms WHERE input_code = 'preserve'",
            [],
            |row| row.get(0),
        )
        .expect("preserved term count");
    let device_table_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master
             WHERE type = 'table' AND name = 'sync_trusted_devices'",
            [],
            |row| row.get(0),
        )
        .expect("rolled back trusted device table count");
    assert_eq!(version, 5);
    assert_eq!(term_count, 1);
    assert_eq!(device_table_count, 0);
    drop(connection);
    remove_temp_db(&path);
}

#[test]
fn add_query_and_delete_term_records_tombstone() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");

    let term = db
        .add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");
    assert_eq!(term.status, TermStatus::Active);
    assert_eq!(term.reading.as_deref(), Some("luo bo"));

    let terms = db.list_active_terms().expect("terms");
    assert_eq!(terms.len(), 1);

    db.delete_term("luobo", "萝卜", Some("luo bo"))
        .expect("term is deleted");

    assert!(db.list_active_terms().expect("terms").is_empty());
    assert_eq!(db.deleted_term_count().expect("deleted count"), 1);
    let tombstones = db
        .list_deleted_term_tombstones()
        .expect("tombstones are listed");
    assert_eq!(tombstones.len(), 1);
    assert_eq!(tombstones[0].input_code, "luobo");
    assert_eq!(tombstones[0].text, "萝卜");
    assert_eq!(tombstones[0].reading.as_deref(), Some("luo bo"));
    assert_eq!(tombstones[0].reason, "manual_delete");
}

#[test]
fn selection_event_updates_term_and_ranker_summary() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    let event = SelectionEventDraft::new("session-1", "luobo", "萝卜", 0, 5)
        .with_reading("luo bo")
        .with_context_kind("chat");

    assert!(db.record_selection(event.clone()).expect("event").is_some());
    assert!(db.record_selection(event).expect("event").is_some());

    assert_eq!(db.selection_event_count().expect("event count"), 2);
    let term = db
        .fetch_term("luobo", "萝卜", "luo bo")
        .expect("term lookup")
        .expect("term exists");
    assert_eq!(term.weight, 1.0);

    let weight = db
        .ranker_weight("luobo", "萝卜", Some("luo bo"), "chat")
        .expect("ranker weight")
        .expect("ranker weight exists");
    assert_eq!(weight.frequency, 2);
    assert_eq!(weight.negative_score, 0.0);
}

#[test]
fn exact_learning_case_inspection_tracks_active_deleted_and_restored_state() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    let event = SelectionEventDraft::new("private-session", "luobo", "合成萝卜", 1, 5)
        .with_context_kind("editor");
    db.record_selection(event.clone())
        .expect("first selection records");
    db.record_selection(event)
        .expect("second selection records");
    db.record_selection(
        SelectionEventDraft::new(
            "unrelated-private-session",
            "other",
            "不应出现的合成词",
            0,
            1,
        )
        .with_context_kind("code"),
    )
    .expect("unrelated selection records");

    let active = db
        .inspect_learning_case("luobo", "合成萝卜", None, "editor")
        .expect("active case inspects");
    assert_eq!(active.inspection_version, LEARNING_CASE_INSPECTION_VERSION);
    assert_eq!(active.identity.input_code, "luobo");
    assert_eq!(active.identity.text, "合成萝卜");
    assert_eq!(active.identity.reading, None);
    assert_eq!(active.identity.context_kind, "editor");
    assert_eq!(active.aggregate.active_user_terms, 2);
    assert_eq!(active.aggregate.selection_events, 3);
    let term = active.term.expect("active term is present");
    assert_eq!(term.source, TermSource::EngineSelection);
    assert_eq!(term.status, TermStatus::Active);
    assert_eq!(term.weight, 1.0);
    assert!(term.version_ms > 0);
    assert!(term.last_used_at_ms.is_some());
    assert_eq!(term.restored_at_ms, None);
    let ranker = active
        .ranker_weight
        .expect("active ranker weight is present");
    assert_eq!(ranker.frequency, 2);
    assert_eq!(ranker.negative_score, 0.0);
    assert!(ranker.last_used_at_ms.is_some());
    assert!(ranker.updated_at_ms > 0);
    assert_eq!(active.deleted_tombstone, None);

    db.delete_term("luobo", "合成萝卜", None)
        .expect("case term deletes");
    let deleted = db
        .inspect_learning_case("luobo", "合成萝卜", None, "editor")
        .expect("deleted case inspects");
    let deleted_term = deleted.term.expect("deleted term remains inspectable");
    assert_eq!(deleted_term.status, TermStatus::Deleted);
    assert_eq!(deleted_term.weight, 0.0);
    assert!(deleted_term.version_ms >= term.version_ms);
    assert_eq!(deleted_term.last_used_at_ms, None);
    assert_eq!(deleted.ranker_weight, None);
    let tombstone = deleted
        .deleted_tombstone
        .expect("deleted tombstone is inspectable");
    assert_eq!(deleted.aggregate.deleted_term_tombstones, 1);
    assert_eq!(deleted.aggregate.negative_feedback, 1);

    let restored = db
        .restore_term("luobo", "合成萝卜", None)
        .expect("case term restores");
    assert!(restored.updated_at_ms > tombstone.deleted_at_ms);
    let restored_case = db
        .inspect_learning_case("luobo", "合成萝卜", None, "editor")
        .expect("restored case inspects");
    let restored_term = restored_case.term.expect("restored term is present");
    assert_eq!(restored_term.status, TermStatus::Active);
    assert_eq!(restored_term.weight, 1.0);
    assert_eq!(restored_term.restored_at_ms, Some(restored.updated_at_ms));
    assert_eq!(restored_case.ranker_weight, None);
    assert_eq!(restored_case.deleted_tombstone, None);
    assert_eq!(restored_case.aggregate.selection_events, 3);
}

#[test]
fn p0_selection_is_not_recorded() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    let event = SelectionEventDraft::new("session-1", "secret", "敏感", 0, 1)
        .with_privacy(PrivacyLevel::P0NeverLearn);

    assert_eq!(db.record_selection(event).expect("event"), None);
    assert_eq!(db.selection_event_count().expect("event count"), 0);
    assert!(db.list_active_terms().expect("terms").is_empty());
}

#[test]
fn p0_p1_p2_learning_boundaries_remain_isolated() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    let p0_selection = SelectionEventDraft::new("p0-session", "secret", "合成敏感词", 0, 1)
        .with_privacy(PrivacyLevel::P0NeverLearn);
    let p0_feedback = NegativeFeedbackDraft::new(
        "secret",
        "合成敏感词",
        NegativeFeedbackReason::ManualSuppress,
    )
    .with_privacy(PrivacyLevel::P0NeverLearn);
    assert_eq!(
        db.record_selection(p0_selection).expect("p0 selection"),
        None
    );
    assert_eq!(
        db.record_negative_feedback(p0_feedback)
            .expect("p0 feedback"),
        None
    );

    db.record_selection(
        SelectionEventDraft::new("p1-session", "privacy", "合成本地词", 0, 1)
            .with_context_kind("chat"),
    )
    .expect("p1 selection");
    db.record_negative_feedback(
        NegativeFeedbackDraft::new(
            "privacy",
            "合成本地词",
            NegativeFeedbackReason::ManualSuppress,
        )
        .with_context_kind("chat"),
    )
    .expect("p1 feedback");

    assert_eq!(db.selection_event_count().expect("selection count"), 1);
    assert_eq!(db.negative_feedback_count().expect("feedback count"), 1);
    let payload_text = db
        .p2_plaintext_payloads()
        .expect("p2 payloads")
        .map(|payload| payload.as_str().expect("utf-8 payload").to_owned())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(payload_text.contains("合成本地词"));
    assert!(!payload_text.contains("合成敏感词"));
    assert!(!payload_text.contains("p0-session"));
    assert!(!payload_text.contains("p1-session"));
    assert!(!payload_text.contains("manual_suppress"));
    assert!(!payload_text.contains("candidate_index"));
}

#[test]
fn negative_feedback_suppresses_term_and_records_penalty() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    db.add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");

    let feedback =
        NegativeFeedbackDraft::new("luobo", "萝卜", NegativeFeedbackReason::ManualSuppress)
            .with_reading("luo bo")
            .with_context_kind("general");
    assert!(db
        .record_negative_feedback(feedback)
        .expect("feedback")
        .is_some());

    assert_eq!(
        db.fetch_term("luobo", "萝卜", "luo bo")
            .expect("term lookup")
            .expect("term exists")
            .status,
        TermStatus::Suppressed
    );
    assert_eq!(db.negative_feedback_count().expect("count"), 1);

    let weight = db
        .ranker_weight("luobo", "萝卜", Some("luo bo"), "general")
        .expect("ranker weight")
        .expect("ranker weight exists");
    assert_eq!(weight.negative_score, 1.0);
}

#[test]
fn deleted_term_is_not_revived_by_later_selection_event() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    db.add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");
    db.delete_term("luobo", "萝卜", Some("luo bo"))
        .expect("term is deleted");

    let event = SelectionEventDraft::new("session-2", "luobo", "萝卜", 0, 5).with_reading("luo bo");
    db.record_selection(event).expect("event is recorded");

    assert_eq!(db.selection_event_count().expect("event count"), 1);
    assert!(db.list_active_terms().expect("terms").is_empty());
    assert_eq!(
        db.fetch_term("luobo", "萝卜", "luo bo")
            .expect("term lookup")
            .expect("term exists")
            .status,
        TermStatus::Deleted
    );
    assert!(db
        .ranker_weight("luobo", "萝卜", Some("luo bo"), "general")
        .expect("ranker weight")
        .is_none());
}

#[test]
fn manual_import_does_not_revive_deleted_term() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    db.add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");
    db.delete_term("luobo", "萝卜", Some("luo bo"))
        .expect("term is deleted");

    let error = db
        .add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualImport)
        .expect_err("import is blocked by tombstone");

    assert!(error.to_string().contains("explicit restore"));
    assert!(db.list_active_terms().expect("terms").is_empty());
    assert_eq!(db.deleted_term_count().expect("deleted count"), 1);
}

#[test]
fn explicit_restore_is_distinct_from_manual_add() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    db.add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");
    db.delete_term("luobo", "萝卜", Some("luo bo"))
        .expect("term is deleted");

    let error = db
        .add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect_err("manual add cannot restore term");
    assert!(error.to_string().contains("explicit restore"));

    let deleted_version = db
        .fetch_term("luobo", "萝卜", "luo bo")
        .expect("term lookup")
        .expect("deleted term")
        .updated_at_ms;
    let term = db
        .restore_term("luobo", "萝卜", Some("luo bo"))
        .expect("explicit restore succeeds");

    assert_eq!(term.status, TermStatus::Active);
    assert!(term.updated_at_ms > deleted_version);
    assert_eq!(term.restored_at_ms, Some(term.updated_at_ms));
    assert_eq!(db.list_active_terms().expect("terms").len(), 1);
    assert_eq!(db.deleted_term_count().expect("deleted count"), 0);
}

#[test]
fn dictionary_export_contains_only_p2_terms() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    let active = db
        .add_term("shi", "时", None, TermSource::ManualAdd)
        .expect("active term added");
    db.add_term("shan", "删", None, TermSource::ManualAdd)
        .expect("term added before deletion");
    db.delete_term("shan", "删", None).expect("term deleted");
    db.record_selection(
        SelectionEventDraft::new("session-secret", "luobo", "萝卜", 0, 1).with_context_kind("chat"),
    )
    .expect("selection is recorded");
    db.record_negative_feedback(NegativeFeedbackDraft::new(
        "luobo",
        "萝卜",
        NegativeFeedbackReason::ManualSuppress,
    ))
    .expect("feedback is recorded");

    let records = db
        .export_dictionary_records()
        .expect("dictionary records export");
    assert_eq!(records.len(), 2);
    assert!(records.contains(&DictionaryTermRecord::from(&active)));
    assert!(records
        .iter()
        .any(|term| term.text == "萝卜" && term.status == TermStatus::Suppressed));
    let encoded = encode_dictionary_terms_tsv(&records);

    assert!(encoded.contains("# radishlex-user-terms-v1"));
    assert!(encoded.contains("luobo\t萝卜\t"));
    assert!(encoded.contains("\tsuppressed"));
    assert!(!encoded.contains("session-secret"));
    assert!(!encoded.contains("chat"));
    assert!(!encoded.contains("manual_suppress"));
}

#[test]
fn p2_plaintext_payloads_export_stable_user_and_deleted_term_schema() {
    let db = UserDb::open_in_memory().expect("userdb opens");
    db.connection
        .execute(
            "INSERT INTO user_terms (
                text, reading, input_code, source, weight, status, created_at_ms, updated_at_ms, last_used_at_ms
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                "词核",
                "",
                "cihe",
                "manual_add",
                2.5,
                "active",
                10,
                20,
                Option::<i64>::None
            ],
        )
        .expect("insert active term");
    db.connection
        .execute(
            "INSERT INTO user_terms (
                text, reading, input_code, source, weight, status, created_at_ms, updated_at_ms, last_used_at_ms
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                "萝卜",
                "luo bo",
                "luobo",
                "engine_selection",
                4.0,
                "suppressed",
                30,
                40,
                Some(35_i64)
            ],
        )
        .expect("insert suppressed term");
    db.connection
        .execute(
            "INSERT INTO user_terms (
                text, reading, input_code, source, weight, status, created_at_ms, updated_at_ms, last_used_at_ms
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL)",
            params!["删除", "shan chu", "shanchu", "manual_add", 0.0, "deleted", 50, 60],
        )
        .expect("insert deleted term");
    db.connection
        .execute(
            "INSERT INTO deleted_terms (
                term_id, input_code, text, reading, deleted_at_ms, reason
             )
             VALUES (NULL, ?1, ?2, ?3, ?4, ?5)",
            params!["shanchu", "删除", "shan chu", 55, "manual_delete"],
        )
        .expect("insert tombstone");

    let payloads: Vec<_> = db
        .p2_plaintext_payloads()
        .expect("payload iterator")
        .collect();

    assert_eq!(payloads.len(), 2);
    assert_eq!(
        payloads[0].object_type,
        UserDbSyncPayloadObjectType::DictionaryUserTerms
    );
    assert_eq!(payloads[0].record_count, 2);
    assert_eq!(
        payloads[0].as_str().expect("utf-8 payload"),
        r#"{"payload_schema_version":1,"object_type":"dictionary.user_terms","terms":[{"input_code":"cihe","text":"词核","reading":"","source":"manual_add","weight":2.5,"status":"active","created_at_ms":10,"updated_at_ms":20,"last_used_at_ms":null},{"input_code":"luobo","text":"萝卜","reading":"luo bo","source":"engine_selection","weight":4,"status":"suppressed","created_at_ms":30,"updated_at_ms":40,"last_used_at_ms":35}]}"#
    );

    assert_eq!(
        payloads[1].object_type,
        UserDbSyncPayloadObjectType::DictionaryDeletedTerms
    );
    assert_eq!(payloads[1].record_count, 1);
    assert_eq!(
        payloads[1].as_str().expect("utf-8 payload"),
        r#"{"payload_schema_version":1,"object_type":"dictionary.deleted_terms","tombstones":[{"input_code":"shanchu","text":"删除","reading":"shan chu","deleted_at_ms":55,"reason":"manual_delete"}]}"#
    );
}

#[test]
fn p2_plaintext_payloads_export_stable_ranker_weight_schema() {
    let db = UserDb::open_in_memory().expect("userdb opens");
    db.connection
        .execute(
            "INSERT INTO ranker_weights (
                input_code, text, reading, frequency, last_used_at_ms, negative_score, context_kind, updated_at_ms
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params!["luo\\bo", "萝\"卜\\词", "luo\tbo\nline", 1, 20.0, 0.0, "general", 10],
        )
        .expect("insert escaped ranker weight");
    db.connection
        .execute(
            "INSERT INTO ranker_weights (
                input_code, text, reading, frequency, last_used_at_ms, negative_score, context_kind, updated_at_ms
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params!["cihe", "词核", "", 2, 1000, 1.25, "chat", 30],
        )
        .expect("insert ranker weight");

    let payloads: Vec<_> = db
        .p2_plaintext_payloads()
        .expect("payload iterator")
        .collect();

    assert_eq!(payloads.len(), 1);
    assert_eq!(
        payloads[0].object_type,
        UserDbSyncPayloadObjectType::RankerWeights
    );
    assert_eq!(payloads[0].record_count, 2);
    assert_eq!(
        payloads[0].as_str().expect("utf-8 payload"),
        r#"{"payload_schema_version":1,"object_type":"ranker.weights","weights":[{"input_code":"cihe","text":"词核","reading":"","frequency":2,"recency_score":1000,"negative_score":1.25,"context_kind":"chat","updated_at_ms":30},{"input_code":"luo\\bo","text":"萝\"卜\\词","reading":"luo\tbo\nline","frequency":1,"recency_score":20,"negative_score":0,"context_kind":"general","updated_at_ms":10}]}"#
    );
}

#[test]
fn p2_plaintext_payloads_exclude_p1_and_local_audit_sources() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    db.add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");
    db.record_selection(
        SelectionEventDraft::new("session-private", "cihe", "词核", 0, 1).with_context_kind("chat"),
    )
    .expect("selection is recorded");
    db.record_negative_feedback(
        NegativeFeedbackDraft::new("cihe", "词核", NegativeFeedbackReason::ManualSuppress)
            .with_context_kind("chat"),
    )
    .expect("feedback is recorded");
    db.import_dictionary_records(
        &[DictionaryTermRecord::new(
            "daoru",
            "导入",
            None::<String>,
            TermSource::ManualImport,
            1.0,
            TermStatus::Active,
        )],
        "source-secret",
    )
    .expect("import records local audit batch");
    db.delete_term("luobo", "萝卜", Some("luo bo"))
        .expect("term is deleted");

    let payloads: Vec<_> = db
        .p2_plaintext_payloads()
        .expect("payload iterator")
        .collect();
    let payload_debug = format!("{payloads:?}");
    let payload_text = payloads
        .iter()
        .map(|payload| payload.as_str().expect("utf-8 payload").to_owned())
        .collect::<Vec<_>>()
        .join("\n");

    assert!(payload_debug.contains("[redacted]"));
    assert!(!payload_debug.contains("词核"));
    assert!(!payload_debug.contains("萝卜"));
    assert!(payload_text.contains("dictionary.user_terms"));
    assert!(payload_text.contains("dictionary.deleted_terms"));
    assert!(payload_text.contains("ranker.weights"));
    assert!(payload_text.contains(r#""weights":"#));
    assert!(payload_text.contains(r#""context_kind":"chat""#));
    assert!(payload_text.contains(r#""frequency":"#));
    assert!(payload_text.contains(r#""negative_score":"#));
    assert!(payload_text.contains("词核"));
    assert!(payload_text.contains("导入"));
    assert!(payload_text.contains("萝卜"));
    assert!(!payload_text.contains("session-private"));
    assert!(!payload_text.contains("manual_suppress"));
    assert!(!payload_text.contains("source-secret"));
    assert!(!payload_text.contains("candidate_index"));
    assert!(!payload_text.contains("candidate_count"));
    assert!(!payload_text.contains("selection_events"));
    assert!(!payload_text.contains("negative_feedback"));
    assert!(!payload_text.contains("import_batches"));
}

#[test]
fn p2_plaintext_payloads_escape_json_strings() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    db.add_term(
        "luo\\bo",
        "萝\"卜\\词",
        Some("luo\tbo\nline"),
        TermSource::ManualAdd,
    )
    .expect("term is added");

    let payloads: Vec<_> = db
        .p2_plaintext_payloads()
        .expect("payload iterator")
        .collect();
    let payload = payloads[0].as_str().expect("utf-8 payload");

    assert!(payload.contains(r#""input_code":"luo\\bo""#));
    assert!(payload.contains(r#""text":"萝\"卜\\词""#));
    assert!(payload.contains(r#""reading":"luo\tbo\nline""#));
}

#[test]
fn p2_plaintext_payloads_empty_database_exports_no_payloads() {
    let db = UserDb::open_in_memory().expect("userdb opens");

    let payloads: Vec<_> = db
        .p2_plaintext_payloads()
        .expect("payload iterator")
        .collect();

    assert!(payloads.is_empty());
}

#[test]
fn dictionary_import_preserves_term_fields_and_skips_deleted_tombstones() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    db.add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");
    db.delete_term("luobo", "萝卜", Some("luo bo"))
        .expect("term is deleted");

    let records = vec![
        DictionaryTermRecord::new(
            "luobo",
            "萝卜",
            Some("luo bo"),
            TermSource::ManualImport,
            9.0,
            TermStatus::Active,
        ),
        DictionaryTermRecord::new(
            "cihe",
            "词核",
            None::<String>,
            TermSource::ManualImport,
            3.5,
            TermStatus::Suppressed,
        ),
    ];
    let summary = db
        .import_dictionary_records(&records, "unit-test")
        .expect("dictionary import succeeds");

    assert_eq!(summary.total_records, 2);
    assert_eq!(summary.imported_terms, 1);
    assert_eq!(summary.inserted_terms, 1);
    assert_eq!(summary.updated_terms, 0);
    assert_eq!(summary.skipped_deleted_terms, 1);
    assert_eq!(summary.skipped_duplicate_terms, 0);
    assert!(summary.import_batch_id.is_some());
    assert_eq!(db.import_batch_count().expect("batch count"), 1);

    let batches = db.list_import_batches().expect("batches");
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].source_name, "unit-test");
    assert_eq!(batches[0].total_records, 2);
    assert_eq!(batches[0].imported_terms, 1);
    assert_eq!(batches[0].inserted_terms, 1);
    assert_eq!(batches[0].skipped_deleted_terms, 1);

    let terms = db.list_active_terms().expect("terms");
    assert_eq!(terms.len(), 1);
    assert_eq!(terms[0].input_code, "cihe");
    assert_eq!(terms[0].text, "词核");
    assert_eq!(terms[0].weight, 3.5);
    assert_eq!(terms[0].status, TermStatus::Suppressed);
    assert_eq!(terms[0].import_batch_id, summary.import_batch_id);
}

#[test]
fn dictionary_import_preview_does_not_write_batch_or_terms() {
    let db = UserDb::open_in_memory().expect("userdb opens");
    let records = vec![DictionaryTermRecord::new(
        "cihe",
        "词核",
        None::<String>,
        TermSource::ManualImport,
        1.0,
        TermStatus::Active,
    )];

    let summary = db
        .preview_dictionary_import(&records, "preview")
        .expect("preview succeeds");

    assert_eq!(summary.import_batch_id, None);
    assert_eq!(summary.total_records, 1);
    assert_eq!(summary.imported_terms, 1);
    assert_eq!(summary.inserted_terms, 1);
    assert_eq!(db.import_batch_count().expect("batch count"), 0);
    assert!(db.list_active_terms().expect("terms").is_empty());
}

#[test]
fn dictionary_import_reports_updates_duplicates_and_distinct_readings() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    db.add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");

    let records = vec![
        DictionaryTermRecord::new(
            "luobo",
            "萝卜",
            Some("luo bo"),
            TermSource::ManualImport,
            4.0,
            TermStatus::Suppressed,
        ),
        DictionaryTermRecord::new(
            "luobo",
            "萝卜",
            Some("luo bo"),
            TermSource::ManualImport,
            8.0,
            TermStatus::Active,
        ),
        DictionaryTermRecord::new(
            "luobo",
            "萝卜",
            Some("luo bu"),
            TermSource::ManualImport,
            2.0,
            TermStatus::Active,
        ),
    ];

    let preview = db
        .preview_dictionary_import(&records, "batch-1")
        .expect("preview succeeds");
    assert_eq!(preview.total_records, 3);
    assert_eq!(preview.imported_terms, 2);
    assert_eq!(preview.inserted_terms, 1);
    assert_eq!(preview.updated_terms, 1);
    assert_eq!(preview.skipped_duplicate_terms, 1);

    let summary = db
        .import_dictionary_records(&records, "batch-1")
        .expect("import succeeds");
    assert_eq!(summary.imported_terms, 2);
    assert_eq!(summary.inserted_terms, 1);
    assert_eq!(summary.updated_terms, 1);
    assert_eq!(summary.skipped_duplicate_terms, 1);

    let updated = db
        .fetch_term("luobo", "萝卜", "luo bo")
        .expect("term lookup")
        .expect("term exists");
    assert_eq!(updated.status, TermStatus::Suppressed);
    assert_eq!(updated.weight, 4.0);
    assert_eq!(updated.import_batch_id, summary.import_batch_id);
    let distinct_reading = db
        .fetch_term("luobo", "萝卜", "luo bu")
        .expect("term lookup")
        .expect("distinct reading exists");
    assert_eq!(distinct_reading.import_batch_id, summary.import_batch_id);
}

#[test]
fn dictionary_tsv_round_trips_escaped_fields() {
    let records = vec![DictionaryTermRecord::new(
        "luobo",
        "萝\t卜\\词",
        Some("luo\nbo"),
        TermSource::ManualImport,
        1.25,
        TermStatus::Active,
    )];

    let encoded = encode_dictionary_terms_tsv(&records);
    assert!(encoded.contains("萝\\t卜\\\\词"));
    assert!(encoded.contains("luo\\nbo"));

    let decoded = decode_dictionary_terms_tsv(&encoded).expect("decode succeeds");
    assert_eq!(decoded, records);

    let document = decode_dictionary_terms_tsv_document(&encoded).expect("document decodes");
    assert_eq!(document.format, DictionaryTermsFormat::V1);
    assert_eq!(document.records, records);
}

#[test]
fn dictionary_import_rejects_malformed_files() {
    let missing_field = "\
# radishlex-user-terms-v1
input_code\ttext\treading\tsource\tweight\tstatus
luobo\t萝卜\t\tmanual_import\t1.0
";
    let error = decode_dictionary_terms_tsv(missing_field).expect_err("field count fails");
    assert!(error.to_string().contains("expected 6"));

    let deleted_term = "\
# radishlex-user-terms-v1
input_code\ttext\treading\tsource\tweight\tstatus
luobo\t萝卜\t\tmanual_import\t1.0\tdeleted
";
    let error = decode_dictionary_terms_tsv(deleted_term).expect_err("deleted status fails");
    assert!(error.to_string().contains("does not accept deleted"));

    let bad_source = "\
# radishlex-user-terms-v1
input_code\ttext\treading\tsource\tweight\tstatus
luobo\t萝卜\t\tunknown\t1.0\tactive
";
    let error = decode_dictionary_terms_tsv(bad_source).expect_err("source fails");
    assert!(error.to_string().contains("unknown term source"));

    let future_version = "\
# radishlex-user-terms-v2
input_code\ttext\treading\tsource\tweight\tstatus
luobo\t萝卜\t\tmanual_import\t1.0\tactive
";
    let error = decode_dictionary_terms_tsv(future_version).expect_err("future version fails");
    assert!(error.to_string().contains("unsupported dictionary format"));
    assert!(error.to_string().contains("radishlex-user-terms-v1"));
}

#[test]
fn dictionary_import_rejects_invalid_batch_source_name() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    let records = vec![DictionaryTermRecord::new(
        "cihe",
        "词核",
        None::<String>,
        TermSource::ManualImport,
        1.0,
        TermStatus::Active,
    )];

    let error = db
        .import_dictionary_records(&records, "bad source")
        .expect_err("bad source fails");
    assert!(error.to_string().contains("source_name"));

    let error = db
        .preview_dictionary_import(&records, "bad source")
        .expect_err("bad preview source fails");
    assert!(error.to_string().contains("source_name"));
}

#[test]
fn sync_preflight_separates_syncable_and_local_only_counts() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");
    db.add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");
    db.record_selection(
        SelectionEventDraft::new("session-local", "cihe", "词核", 0, 1).with_context_kind("chat"),
    )
    .expect("selection is recorded");
    db.record_negative_feedback(
        NegativeFeedbackDraft::new("cihe", "词核", NegativeFeedbackReason::ManualSuppress)
            .with_context_kind("chat"),
    )
    .expect("feedback is recorded");
    db.delete_term("luobo", "萝卜", Some("luo bo"))
        .expect("term is deleted");

    let summary = db.sync_preflight_summary().expect("summary");

    assert_eq!(summary.schema_version, 9);
    assert_eq!(summary.syncable_user_terms, 1);
    assert_eq!(summary.syncable_ranker_weights, 1);
    assert_eq!(summary.syncable_deleted_terms, 1);
    assert_eq!(summary.local_selection_events, 1);
    assert_eq!(summary.local_negative_feedback, 2);
    assert_eq!(summary.local_import_batches, 0);
}

#[test]
fn learning_status_reports_only_aggregate_counts_and_timestamps() {
    let mut db = UserDb::open_in_memory().expect("userdb opens");

    let empty = db.learning_status_summary().expect("empty summary");
    assert_eq!(empty.schema_version, 9);
    assert_eq!(empty.active_user_terms, 0);
    assert_eq!(empty.suppressed_user_terms, 0);
    assert_eq!(empty.selection_events, 0);
    assert_eq!(empty.negative_feedback, 0);
    assert_eq!(empty.latest_activity_at_ms, None);

    db.add_term("luobo", "萝卜", Some("luo bo"), TermSource::ManualAdd)
        .expect("term is added");
    db.record_selection(
        SelectionEventDraft::new("session-local", "cihe", "词核", 0, 1).with_context_kind("chat"),
    )
    .expect("selection is recorded");
    db.record_negative_feedback(
        NegativeFeedbackDraft::new("cihe", "词核", NegativeFeedbackReason::ManualSuppress)
            .with_context_kind("chat"),
    )
    .expect("feedback is recorded");
    db.delete_term("luobo", "萝卜", Some("luo bo"))
        .expect("term is deleted");

    let summary = db.learning_status_summary().expect("summary");

    assert_eq!(summary.schema_version, 9);
    assert_eq!(summary.active_user_terms, 0);
    assert_eq!(summary.suppressed_user_terms, 1);
    assert_eq!(summary.ranker_weights, 1);
    assert_eq!(summary.deleted_term_tombstones, 1);
    assert_eq!(summary.selection_events, 1);
    assert_eq!(summary.negative_feedback, 2);
    assert_eq!(summary.import_batches, 0);
    assert!(summary.latest_user_term_updated_at_ms.is_some());
    assert!(summary.latest_selection_event_at_ms.is_some());
    assert!(summary.latest_negative_feedback_at_ms.is_some());
    assert!(summary.latest_deleted_term_at_ms.is_some());
    assert_eq!(summary.latest_import_batch_at_ms, None);
    assert_eq!(
        summary.latest_activity_at_ms,
        [
            summary.latest_user_term_updated_at_ms,
            summary.latest_selection_event_at_ms,
            summary.latest_negative_feedback_at_ms,
            summary.latest_deleted_term_at_ms,
            summary.latest_import_batch_at_ms,
        ]
        .into_iter()
        .flatten()
        .max()
    );

    let debug = format!("{summary:?}");
    assert!(!debug.contains("session-local"));
    assert!(!debug.contains("chat"));
    assert!(!debug.contains("manual_suppress"));
    assert!(!debug.contains("萝卜"));
    assert!(!debug.contains("词核"));
}

mod r02l;
mod snapshot;
mod wal;
