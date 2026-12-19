use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use radishlex_ime_core::{
    Candidate, CandidateSource, Commit, CommitSource, Composition, CoreError, CoreResult, Engine,
    Key, KeyEvent, KeyOutcome, KeyPhase, NamedKey, SchemaId,
};
use radishlex_ime_runtime::{
    LearningContext, LearningDisposition, PersonalizationStatus, PersonalizedInputSession,
};
use radishlex_ime_userdb::{SelectionEventDraft, TermSource, UserDb};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempUserDb {
    directory: PathBuf,
    path: PathBuf,
}

impl TempUserDb {
    fn new(label: &str) -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let unique = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "radishlex-ime-runtime-{label}-{}-{timestamp}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("temp directory creates");
        let path = directory.join("userdb.sqlite3");
        Self { directory, path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempUserDb {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

struct TestEngine {
    schema: SchemaId,
    buffer: String,
    segmented_selection: bool,
    pending_commit: Option<String>,
    fail_next_reset: bool,
    fail_next_schema: bool,
    fail_next_selection: bool,
    retain_after_auto_commit: bool,
    recall_supported: bool,
}

impl TestEngine {
    fn immediate() -> Self {
        Self::new(false)
    }

    fn segmented() -> Self {
        Self::new(true)
    }

    fn new(segmented_selection: bool) -> Self {
        Self {
            schema: SchemaId::new("test.pinyin").expect("schema"),
            buffer: String::new(),
            segmented_selection,
            pending_commit: None,
            fail_next_reset: false,
            fail_next_schema: false,
            fail_next_selection: false,
            retain_after_auto_commit: false,
            recall_supported: false,
        }
    }

    fn current_candidates(&self) -> Vec<Candidate> {
        match self.buffer.as_str() {
            "luobo" => vec![
                Candidate::new("落泊")
                    .with_reading("luobo")
                    .with_source(CandidateSource::Engine),
                Candidate::new("萝卜")
                    .with_reading("luobo")
                    .with_source(CandidateSource::Engine),
            ],
            "full" => ["甲", "乙", "丙", "丁", "戊"]
                .into_iter()
                .map(|text| Candidate::new(text).with_source(CandidateSource::Engine))
                .collect(),
            "bulk" => (0..50)
                .map(|index| {
                    Candidate::new(format!("合成候选{index:02}"))
                        .with_reading("bulk")
                        .with_source(CandidateSource::Engine)
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl Engine for TestEngine {
    fn reset(&mut self) -> CoreResult<()> {
        if std::mem::take(&mut self.fail_next_reset) {
            return Err(CoreError::engine("synthetic reset failure"));
        }
        self.buffer.clear();
        self.pending_commit = None;
        Ok(())
    }

    fn push_key(&mut self, key: KeyEvent) -> CoreResult<KeyOutcome> {
        if key.phase() != KeyPhase::Press {
            return Ok(KeyOutcome::ignored());
        }
        match key.key() {
            Key::Char('!') => {
                self.buffer = "luobo".to_owned();
                Err(CoreError::engine("synthetic failure after partial input"))
            }
            Key::Char(ch) if ch.is_ascii_alphanumeric() => {
                self.buffer.push(ch.to_ascii_lowercase());
                Ok(KeyOutcome::consumed())
            }
            Key::Named(NamedKey::Enter) => {
                if let Some(text) = self.pending_commit.take() {
                    self.buffer.clear();
                    Ok(KeyOutcome::committed(Commit::new(
                        text,
                        CommitSource::Engine,
                    )))
                } else {
                    Ok(KeyOutcome::ignored())
                }
            }
            Key::Named(NamedKey::Backspace) => {
                self.buffer.pop();
                Ok(KeyOutcome::consumed())
            }
            Key::Named(NamedKey::Space) if !self.current_candidates().is_empty() => {
                let candidate = self.current_candidates().remove(0);
                if !self.retain_after_auto_commit {
                    self.buffer.clear();
                }
                Ok(KeyOutcome::committed(Commit::new(
                    candidate.text(),
                    CommitSource::Engine,
                )))
            }
            _ => Ok(KeyOutcome::ignored()),
        }
    }

    fn composition(&self) -> CoreResult<Composition> {
        Composition::new(self.buffer.clone(), self.buffer.len())
    }

    fn candidates(&self) -> CoreResult<Vec<Candidate>> {
        Ok(self.current_candidates())
    }

    fn input_code(&self) -> CoreResult<String> {
        Ok(self.buffer.clone())
    }

    fn can_replace_preedit_for_code(&self, input_code: &str) -> CoreResult<bool> {
        Ok(self.recall_supported && self.buffer == input_code && self.pending_commit.is_none())
    }

    fn select_candidate(&mut self, index: usize) -> CoreResult<KeyOutcome> {
        if std::mem::take(&mut self.fail_next_selection) {
            return Err(CoreError::engine("synthetic selection failure"));
        }
        let candidates = self.current_candidates();
        let candidate = candidates
            .get(index)
            .ok_or(CoreError::InvalidCandidateIndex {
                index,
                len: candidates.len(),
            })?;
        if self.segmented_selection {
            self.pending_commit = Some(candidate.text().to_owned());
            self.buffer = "segment".to_owned();
            Ok(KeyOutcome::consumed())
        } else {
            self.buffer.clear();
            Ok(KeyOutcome::committed(Commit::new(
                candidate.text(),
                CommitSource::Candidate { index },
            )))
        }
    }

    fn set_schema(&mut self, schema: SchemaId) -> CoreResult<()> {
        if std::mem::take(&mut self.fail_next_schema) {
            return Err(CoreError::engine("synthetic schema failure"));
        }
        if schema == self.schema {
            return Ok(());
        }
        self.schema = schema;
        self.reset()
    }

    fn schema(&self) -> CoreResult<SchemaId> {
        Ok(self.schema.clone())
    }
}

fn type_input(session: &mut PersonalizedInputSession<TestEngine>, input: &str) {
    for ch in input.chars() {
        let result = session
            .handle_key(KeyEvent::press_char(ch))
            .expect("key handles");
        assert!(result.outcome().is_consumed());
    }
}

fn candidate_texts(session: &mut PersonalizedInputSession<TestEngine>) -> Vec<String> {
    session
        .snapshot()
        .expect("snapshot")
        .candidates()
        .iter()
        .map(|candidate| candidate.candidate().text().to_owned())
        .collect()
}

#[test]
fn selection_changes_display_order_maps_back_to_engine_and_persists_restart() {
    let temp = TempUserDb::new("persistence");
    {
        let mut session =
            PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "session-a")
                .expect("runtime opens");
        type_input(&mut session, "luobo");
        assert_eq!(candidate_texts(&mut session), ["落泊", "萝卜"]);
        let selected = session.select_candidate(1).expect("candidate selects");
        assert_eq!(selected.outcome().commit().expect("commit").text(), "萝卜");
        assert_eq!(
            selected.learning_disposition(),
            LearningDisposition::Recorded
        );
    }

    let mut restarted =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "session-b")
            .expect("runtime reopens");
    type_input(&mut restarted, "luobo");
    let snapshot = restarted.snapshot().expect("ranked snapshot");
    assert_eq!(snapshot.candidates()[0].candidate().text(), "萝卜");
    assert_eq!(snapshot.candidates()[0].display_index(), 0);
    assert_eq!(snapshot.candidates()[0].engine_index(), 1);
    let selected = restarted
        .select_candidate(0)
        .expect("display candidate maps");
    assert_eq!(
        selected.outcome().commit().expect("commit").source(),
        &CommitSource::Candidate { index: 1 }
    );

    drop(restarted);
    let db = UserDb::open(temp.path()).expect("userdb opens");
    assert_eq!(db.selection_event_count().expect("count"), 2);
}

#[test]
fn secure_unknown_and_privacy_contexts_do_not_write() {
    let temp = TempUserDb::new("privacy");
    let mut seed = UserDb::open(temp.path()).expect("userdb opens");
    seed.record_selection(
        SelectionEventDraft::new("seed", "luobo", "萝卜", 1, 2).with_reading("luobo"),
    )
    .expect("seed records");
    drop(seed);

    let mut privacy =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "privacy-session")
            .expect("runtime opens");
    privacy.set_learning_context(
        LearningContext::new("editor")
            .expect("context")
            .with_privacy_mode(true),
    );
    type_input(&mut privacy, "luobo");
    assert_eq!(candidate_texts(&mut privacy)[0], "萝卜");
    let selected = privacy.select_candidate(0).expect("candidate selects");
    assert_eq!(
        selected.learning_disposition(),
        LearningDisposition::SkippedByPolicy
    );
    drop(privacy);

    for context in [
        LearningContext::new("general")
            .expect("context")
            .with_secure_input(true),
        LearningContext::new("general")
            .expect("context")
            .with_context_known(false),
        LearningContext::new("general")
            .expect("context")
            .with_sensitive_application(true),
    ] {
        let mut session =
            PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "blocked-session")
                .expect("runtime opens");
        session.set_learning_context(context);
        type_input(&mut session, "luobo");
        let snapshot = session.snapshot().expect("snapshot");
        assert_eq!(
            snapshot.personalization_status(),
            PersonalizationStatus::PolicyBlocked
        );
        assert_eq!(snapshot.candidates()[0].candidate().text(), "落泊");
        assert_eq!(
            session
                .select_candidate(1)
                .expect("candidate selects")
                .learning_disposition(),
            LearningDisposition::SkippedByPolicy
        );
    }

    let db = UserDb::open(temp.path()).expect("userdb opens");
    assert_eq!(db.selection_event_count().expect("count"), 1);
}

#[test]
fn context_transition_invalidates_personalized_order_before_selection() {
    let temp = TempUserDb::new("policy-transition");
    let mut seed = UserDb::open(temp.path()).expect("userdb opens");
    seed.record_selection(
        SelectionEventDraft::new("seed", "luobo", "萝卜", 1, 2).with_reading("luobo"),
    )
    .expect("seed records");
    drop(seed);

    let mut session =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "transition-session")
            .expect("runtime opens");
    type_input(&mut session, "luobo");
    assert_eq!(candidate_texts(&mut session)[0], "萝卜");

    session.set_learning_context(
        LearningContext::new("general")
            .expect("context")
            .with_secure_input(true),
    );
    let snapshot = session.snapshot().expect("engine-only snapshot");
    assert_eq!(
        snapshot.personalization_status(),
        PersonalizationStatus::PolicyBlocked
    );
    assert_eq!(snapshot.candidates()[0].candidate().text(), "落泊");
    assert_eq!(snapshot.candidates()[0].engine_index(), 0);
}

#[test]
fn segmented_selection_records_only_after_matching_commit() {
    let temp = TempUserDb::new("segmented");
    let mut session =
        PersonalizedInputSession::open(TestEngine::segmented(), temp.path(), "segmented-session")
            .expect("runtime opens");
    type_input(&mut session, "luobo");
    let selected = session.select_candidate(1).expect("segment selects");
    assert!(selected.outcome().commit().is_none());
    assert_eq!(
        selected.learning_disposition(),
        LearningDisposition::Deferred
    );
    {
        let db = UserDb::open(temp.path()).expect("userdb opens");
        assert_eq!(db.selection_event_count().expect("count"), 0);
    }
    let committed = session
        .handle_key(KeyEvent::press(Key::Named(NamedKey::Enter)))
        .expect("segment commits");
    assert_eq!(committed.outcome().commit().expect("commit").text(), "萝卜");
    assert_eq!(
        committed.learning_disposition(),
        LearningDisposition::Recorded
    );
    drop(session);
    let db = UserDb::open(temp.path()).expect("userdb opens");
    assert_eq!(db.selection_event_count().expect("count"), 1);
}

#[test]
fn context_change_clears_deferred_selection() {
    let temp = TempUserDb::new("context-change");
    let mut session =
        PersonalizedInputSession::open(TestEngine::segmented(), temp.path(), "segmented-session")
            .expect("runtime opens");
    type_input(&mut session, "luobo");
    session.select_candidate(1).expect("segment selects");
    session.set_learning_context(
        LearningContext::new("editor")
            .expect("context")
            .with_privacy_mode(true),
    );
    let committed = session
        .handle_key(KeyEvent::press(Key::Named(NamedKey::Enter)))
        .expect("segment commits");
    assert!(committed.outcome().commit().is_some());
    assert_eq!(
        committed.learning_disposition(),
        LearningDisposition::SkippedByPolicy
    );
    drop(session);
    let db = UserDb::open(temp.path()).expect("userdb opens");
    assert_eq!(db.selection_event_count().expect("count"), 0);
}

fn restricted_contexts() -> [LearningContext; 4] {
    [
        LearningContext::default().with_privacy_mode(true),
        LearningContext::default().with_context_known(false),
        LearningContext::default().with_secure_input(true),
        LearningContext::default().with_sensitive_application(true),
    ]
}

#[test]
fn restricted_input_stays_unlearned_after_returning_to_normal_then_next_input_learns() {
    for context in restricted_contexts() {
        for enter_mid_composition in [false, true] {
            let temp = TempUserDb::new("sticky-policy");
            let mut session =
                PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "sticky")
                    .unwrap();
            if enter_mid_composition {
                type_input(&mut session, "lu");
                session.set_learning_context(context.clone());
                type_input(&mut session, "obo");
            } else {
                session.set_learning_context(context.clone());
                type_input(&mut session, "luobo");
            }
            session.set_learning_context(LearningContext::default());
            let result = session.select_candidate(1).unwrap();
            assert_eq!(result.outcome().commit().unwrap().text(), "萝卜");
            assert_eq!(
                result.learning_disposition(),
                LearningDisposition::SkippedByPolicy
            );
            let db = UserDb::open(temp.path()).unwrap();
            assert_eq!(db.selection_event_count().unwrap(), 0);
            type_input(&mut session, "luobo");
            assert_eq!(
                session.select_candidate(1).unwrap().learning_disposition(),
                LearningDisposition::Recorded
            );
            assert_eq!(db.selection_event_count().unwrap(), 1);
        }
    }
}

#[test]
fn context_round_trip_taints_existing_composition_even_without_a_key_in_between() {
    for context in restricted_contexts() {
        let temp = TempUserDb::new("context-round-trip");
        let mut session =
            PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "round-trip")
                .unwrap();
        type_input(&mut session, "luobo");
        session.set_learning_context(context);
        session.set_learning_context(LearningContext::default());
        assert_eq!(
            session.select_candidate(1).unwrap().learning_disposition(),
            LearningDisposition::SkippedByPolicy
        );
        assert_eq!(
            UserDb::open(temp.path())
                .unwrap()
                .selection_event_count()
                .unwrap(),
            0
        );
    }
}

#[test]
fn idle_context_changes_do_not_block_a_future_normal_composition() {
    for context in restricted_contexts() {
        let db = UserDb::open_in_memory().unwrap();
        let mut session =
            PersonalizedInputSession::with_userdb(TestEngine::immediate(), db, "idle").unwrap();
        session.set_learning_context(context);
        session.set_learning_context(LearningContext::default());
        type_input(&mut session, "luobo");
        assert_eq!(
            session.select_candidate(1).unwrap().learning_disposition(),
            LearningDisposition::Recorded
        );
    }
}

#[test]
fn blocked_read_policy_survives_return_to_normal_for_the_same_composition() {
    let temp = TempUserDb::new("sticky-read");
    let mut seed = UserDb::open(temp.path()).unwrap();
    seed.record_selection(
        SelectionEventDraft::new("seed", "luobo", "萝卜", 1, 2).with_reading("luobo"),
    )
    .unwrap();
    let mut session =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "read").unwrap();
    session.set_learning_context(LearningContext::default().with_context_known(false));
    type_input(&mut session, "luobo");
    session.set_learning_context(LearningContext::default().with_privacy_mode(true));
    session.set_learning_context(LearningContext::default());
    let snapshot = session.snapshot().unwrap();
    assert_eq!(
        snapshot.personalization_status(),
        PersonalizationStatus::PolicyBlocked
    );
    assert_eq!(snapshot.candidates()[0].candidate().text(), "落泊");
    session.reset().unwrap();
    type_input(&mut session, "luobo");
    assert_eq!(candidate_texts(&mut session)[0], "萝卜");
}

#[test]
fn deferred_and_automatic_commits_keep_privacy_provenance() {
    for context in restricted_contexts() {
        let temp = TempUserDb::new("deferred-private");
        let mut session =
            PersonalizedInputSession::open(TestEngine::segmented(), temp.path(), "deferred")
                .unwrap();
        session.set_learning_context(context.clone());
        type_input(&mut session, "luobo");
        session.set_learning_context(LearningContext::default());
        let partial = session.select_candidate(1).unwrap();
        assert_eq!(
            partial.learning_disposition(),
            LearningDisposition::SkippedByPolicy
        );
        assert!(partial.outcome().commit().is_none());
        let result = session
            .handle_key(KeyEvent::press(Key::Named(NamedKey::Enter)))
            .unwrap();
        assert_eq!(result.outcome().commit().unwrap().text(), "萝卜");
        assert_eq!(
            result.learning_disposition(),
            LearningDisposition::SkippedByPolicy
        );
        assert_eq!(
            UserDb::open(temp.path())
                .unwrap()
                .selection_event_count()
                .unwrap(),
            0
        );

        let db = UserDb::open_in_memory().unwrap();
        let mut session =
            PersonalizedInputSession::with_userdb(TestEngine::immediate(), db, "automatic")
                .unwrap();
        session.set_learning_context(context);
        type_input(&mut session, "luobo");
        session.set_learning_context(LearningContext::default());
        let result = session
            .handle_key(KeyEvent::press(Key::Named(NamedKey::Space)))
            .unwrap();
        assert_eq!(result.outcome().commit().unwrap().text(), "落泊");
        assert_eq!(
            result.learning_disposition(),
            LearningDisposition::SkippedByPolicy
        );
    }
}

#[test]
fn automatic_commit_with_remaining_composition_does_not_clear_privacy() {
    let db = UserDb::open_in_memory().unwrap();
    let mut engine = TestEngine::immediate();
    engine.retain_after_auto_commit = true;
    let mut session = PersonalizedInputSession::with_userdb(engine, db, "remainder").unwrap();
    session.set_learning_context(LearningContext::default().with_privacy_mode(true));
    type_input(&mut session, "luobo");
    session.set_learning_context(LearningContext::default());
    let result = session
        .handle_key(KeyEvent::press(Key::Named(NamedKey::Space)))
        .unwrap();
    assert!(result.outcome().commit().is_some());
    assert!(!result.snapshot().composition().is_empty());
    assert_eq!(
        session.select_candidate(1).unwrap().learning_disposition(),
        LearningDisposition::SkippedByPolicy
    );
}

#[test]
fn only_observed_empty_composition_releases_privacy_after_reset_or_schema_change() {
    for failure in ["reset", "schema", "selection", "key", "same-schema"] {
        let db = UserDb::open_in_memory().unwrap();
        let mut engine = TestEngine::immediate();
        engine.fail_next_reset = failure == "reset";
        engine.fail_next_schema = failure == "schema";
        engine.fail_next_selection = failure == "selection";
        let mut session =
            PersonalizedInputSession::with_userdb(engine, db, "failed-action").unwrap();
        session.set_learning_context(LearningContext::default().with_privacy_mode(true));
        if failure == "key" {
            assert!(session.handle_key(KeyEvent::press_char('!')).is_err());
        } else {
            type_input(&mut session, "luobo");
        }
        match failure {
            "reset" => assert!(session.reset().is_err()),
            "schema" => assert!(session.set_schema(SchemaId::new("other").unwrap()).is_err()),
            "selection" => assert!(session.select_candidate(1).is_err()),
            "same-schema" => session
                .set_schema(SchemaId::new("test.pinyin").unwrap())
                .unwrap(),
            "key" => (),
            _ => unreachable!(),
        }
        session.set_learning_context(LearningContext::default());
        let result = session.select_candidate(1).unwrap();
        assert_eq!(result.outcome().commit().unwrap().text(), "萝卜");
        assert_eq!(
            result.learning_disposition(),
            LearningDisposition::SkippedByPolicy
        );
        type_input(&mut session, "luobo");
        assert_eq!(
            session.select_candidate(1).unwrap().learning_disposition(),
            LearningDisposition::Recorded
        );
    }
}

#[test]
fn reset_schema_change_and_backspacing_to_empty_allow_fresh_normal_input() {
    for action in ["reset", "schema", "backspace"] {
        let db = UserDb::open_in_memory().unwrap();
        let mut session =
            PersonalizedInputSession::with_userdb(TestEngine::immediate(), db, "fresh").unwrap();
        session.set_learning_context(LearningContext::default().with_privacy_mode(true));
        type_input(&mut session, "luobo");
        match action {
            "reset" => session.reset().unwrap(),
            "schema" => session.set_schema(SchemaId::new("other").unwrap()).unwrap(),
            "backspace" => {
                for _ in 0..5 {
                    session
                        .handle_key(KeyEvent::press(Key::Named(NamedKey::Backspace)))
                        .unwrap();
                }
            }
            _ => unreachable!(),
        }
        session.set_learning_context(LearningContext::default());
        type_input(&mut session, "luobo");
        assert_eq!(
            session.select_candidate(1).unwrap().learning_disposition(),
            LearningDisposition::Recorded
        );
    }
}

#[test]
fn private_session_does_not_taint_a_peer_using_the_same_userdb() {
    let temp = TempUserDb::new("peers");
    let mut private =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "private").unwrap();
    let mut normal =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "normal").unwrap();
    private.set_learning_context(LearningContext::default().with_privacy_mode(true));
    type_input(&mut private, "luobo");
    private.set_learning_context(LearningContext::default());
    type_input(&mut normal, "luobo");
    assert_eq!(
        normal.select_candidate(1).unwrap().learning_disposition(),
        LearningDisposition::Recorded
    );
    assert_eq!(
        private.select_candidate(1).unwrap().learning_disposition(),
        LearningDisposition::SkippedByPolicy
    );
    assert_eq!(
        UserDb::open(temp.path())
            .unwrap()
            .selection_event_count()
            .unwrap(),
        1
    );
}

#[test]
fn precomposed_or_directly_mutated_engine_has_no_learnable_provenance() {
    let mut engine = TestEngine::new(false);
    for ch in "luobo".chars() {
        engine.push_key(KeyEvent::press_char(ch)).unwrap();
    }
    let mut session = PersonalizedInputSession::with_userdb(
        engine,
        UserDb::open_in_memory().unwrap(),
        "precomposed-engine",
    )
    .unwrap();
    assert_eq!(
        session.select_candidate(1).unwrap().learning_disposition(),
        LearningDisposition::SkippedByPolicy
    );
    type_input(&mut session, "luobo");
    assert_eq!(
        session.select_candidate(1).unwrap().learning_disposition(),
        LearningDisposition::Recorded
    );
    for ch in "luobo".chars() {
        session
            .engine_mut()
            .push_key(KeyEvent::press_char(ch))
            .unwrap();
    }
    assert_eq!(
        session.select_candidate(1).unwrap().learning_disposition(),
        LearningDisposition::SkippedByPolicy
    );
}

#[test]
fn learning_write_failure_keeps_commit_and_rolls_back_selection() {
    let temp = TempUserDb::new("write-failure");
    let mut session =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "failure-session")
            .expect("runtime opens");
    let connection = rusqlite::Connection::open(temp.path()).expect("second connection opens");
    connection
        .execute_batch(
            "CREATE TRIGGER fail_runtime_selection
             BEFORE INSERT ON selection_events
             BEGIN
               SELECT RAISE(FAIL, 'synthetic runtime write failure');
             END;",
        )
        .expect("failure trigger creates");
    drop(connection);

    type_input(&mut session, "luobo");
    let selected = session
        .select_candidate(1)
        .expect("engine selection succeeds");
    assert_eq!(
        selected.outcome().commit().expect("commit survives").text(),
        "萝卜"
    );
    assert_eq!(selected.learning_disposition(), LearningDisposition::Failed);
    drop(session);

    let db = UserDb::open(temp.path()).expect("userdb opens");
    assert_eq!(db.selection_event_count().expect("count"), 0);
    assert!(db
        .fetch_term("luobo", "萝卜", "luobo")
        .expect("term query")
        .is_none());
}

#[test]
fn busy_learning_keeps_direct_and_deferred_commits_without_replay() {
    for segmented in [false, true] {
        let temp = TempUserDb::new("learning-busy");
        let mut session =
            PersonalizedInputSession::open(TestEngine::new(segmented), temp.path(), "busy-session")
                .expect("runtime opens");
        let mut writer = rusqlite::Connection::open(temp.path()).expect("writer opens");
        let readback = UserDb::open(temp.path()).expect("readback opens");
        type_input(&mut session, "luobo");

        let lock = writer
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .expect("other writer holds the lock");
        let result = session.select_candidate(1).expect("candidate selects");
        let committed = if segmented {
            assert!(result.outcome().commit().is_none());
            assert_eq!(result.learning_disposition(), LearningDisposition::Deferred);
            session
                .handle_key(KeyEvent::press(Key::Named(NamedKey::Enter)))
                .expect("segment commits")
        } else {
            result
        };
        assert_eq!(
            committed
                .outcome()
                .commit()
                .expect("commit survives")
                .text(),
            "萝卜"
        );
        assert_eq!(
            committed.learning_disposition(),
            LearningDisposition::Failed
        );
        lock.rollback().expect("other writer releases the lock");
        assert_eq!(readback.selection_event_count().expect("event count"), 0);
        assert!(readback
            .fetch_term("luobo", "萝卜", "luobo")
            .expect("term readback")
            .is_none());
        assert!(readback
            .ranker_weight("luobo", "萝卜", Some("luobo"), "general")
            .expect("weight readback")
            .is_none());

        type_input(&mut session, "luobo");
        let result = session.select_candidate(1).expect("next candidate selects");
        let committed = if segmented {
            session
                .handle_key(KeyEvent::press(Key::Named(NamedKey::Enter)))
                .expect("next segment commits")
        } else {
            result
        };
        assert_eq!(
            committed.outcome().commit().expect("next commit").text(),
            "萝卜"
        );
        assert_eq!(
            committed.learning_disposition(),
            LearningDisposition::Recorded
        );
        assert_eq!(readback.selection_event_count().expect("event count"), 1);
        assert_eq!(
            readback
                .ranker_weight("luobo", "萝卜", Some("luobo"), "general")
                .expect("weight readback")
                .expect("next selection creates a weight")
                .frequency,
            1
        );
    }
}

#[test]
fn ranking_read_failure_falls_back_but_blocked_policy_does_not_read() {
    let temp = TempUserDb::new("read-failure");
    let mut session =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "read-session")
            .expect("runtime opens");
    let connection = rusqlite::Connection::open(temp.path()).expect("second connection opens");
    connection
        .execute_batch("DROP TABLE ranker_weights;")
        .expect("ranking table drops");
    drop(connection);

    type_input(&mut session, "luobo");
    let snapshot = session.snapshot().expect("fallback snapshot");
    assert_eq!(
        snapshot.personalization_status(),
        PersonalizationStatus::ReadFailed
    );
    assert_eq!(snapshot.candidates()[0].candidate().text(), "落泊");

    session.reset().expect("session resets");
    session.set_learning_context(
        LearningContext::new("general")
            .expect("context")
            .with_secure_input(true),
    );
    type_input(&mut session, "luobo");
    let snapshot = session.snapshot().expect("policy snapshot");
    assert_eq!(
        snapshot.personalization_status(),
        PersonalizationStatus::PolicyBlocked
    );
}

#[test]
fn recall_preserves_all_five_ranked_engine_choices_and_their_indices() {
    let temp = TempUserDb::new("full-page");
    let mut db = UserDb::open(temp.path()).unwrap();
    db.add_term("full", "合成词", None, TermSource::ManualAdd)
        .unwrap();
    db.record_selection(SelectionEventDraft::new("seed", "full", "戊", 4, 5))
        .unwrap();
    let mut engine = TestEngine::immediate();
    engine.recall_supported = true;
    let mut session = PersonalizedInputSession::open(engine, temp.path(), "full-page").unwrap();
    type_input(&mut session, "full");
    let ranked = session.snapshot().unwrap();
    assert_eq!(ranked.candidates().len(), 5);
    assert_ne!(ranked.candidates()[4].engine_index(), 4);
    session.reset().unwrap();

    let mut session = session.with_user_phrase_recall();
    session.set_learning_context(LearningContext::default());
    type_input(&mut session, "full");
    let shown = session.snapshot().unwrap();
    assert_eq!(shown.candidates().len(), 6);
    for (original, current) in ranked.candidates().iter().zip(shown.candidates()) {
        assert_eq!(current.candidate(), original.candidate());
        assert_eq!(current.display_index(), original.display_index());
        assert_eq!(current.engine_index(), original.engine_index());
    }
    let sixth = &shown.candidates()[5];
    assert_eq!(sixth.display_index(), 5);
    assert_eq!(sixth.engine_index(), usize::MAX);
    assert_eq!(sixth.candidate().text(), "合成词");

    let fifth = &ranked.candidates()[4];
    let selected = session
        .select_candidate_from_snapshot(shown.selection_id(), 4)
        .unwrap();
    let commit = selected.outcome().commit().unwrap();
    assert_eq!(commit.text(), fifth.candidate().text());
    assert_eq!(
        commit.source(),
        &CommitSource::Candidate {
            index: fifth.engine_index()
        }
    );
    assert_eq!(db.selection_event_count().unwrap(), 2);
}

#[test]
fn recalled_selection_keeps_commit_on_write_contention_and_rejects_read_failure() {
    let temp = TempUserDb::new("recalled-lock");
    let mut manager = UserDb::open(temp.path()).unwrap();
    manager
        .add_term("luobo", "螺波测试词", Some("luo bo"), TermSource::ManualAdd)
        .unwrap();
    let open_session = |id| {
        let mut engine = TestEngine::immediate();
        engine.recall_supported = true;
        let mut session = PersonalizedInputSession::open(engine, temp.path(), id)
            .unwrap()
            .with_user_phrase_recall();
        session.set_learning_context(LearningContext::default());
        type_input(&mut session, "luobo");
        session
    };
    let mut session = open_session("recall");
    let shown = session.snapshot().unwrap();
    assert_eq!(shown.candidates().len(), 3);
    assert_eq!(shown.candidates()[2].engine_index(), usize::MAX);

    let mut second_session = open_session("second-recall");
    let unrelated = second_session.snapshot().unwrap();
    assert_ne!(unrelated.selection_id(), shown.selection_id());
    let foreign = second_session
        .select_candidate_from_snapshot(shown.selection_id(), 2)
        .unwrap();
    assert!(foreign.outcome().commit().is_none());
    assert_eq!(foreign.snapshot().composition().preedit(), "luobo");

    let connection = rusqlite::Connection::open(temp.path()).unwrap();
    connection.execute_batch("BEGIN IMMEDIATE").unwrap();
    let committed = session
        .select_candidate_from_snapshot(shown.selection_id(), 2)
        .unwrap();
    let commit = committed.outcome().commit().unwrap();
    assert_eq!(commit.text(), "螺波测试词");
    assert_eq!(commit.source(), &CommitSource::UserDictionary);
    assert_eq!(
        committed.learning_disposition(),
        LearningDisposition::Failed
    );
    assert!(committed.snapshot().composition().is_empty());
    connection.execute_batch("ROLLBACK").unwrap();
    assert_eq!(manager.selection_event_count().unwrap(), 0);

    type_input(&mut session, "luobo");
    let shown = session.snapshot().unwrap();
    connection
        .execute_batch("ALTER TABLE user_terms RENAME TO unavailable_terms")
        .unwrap();
    let rejected = session
        .select_candidate_from_snapshot(shown.selection_id(), 2)
        .unwrap();
    assert!(rejected.outcome().is_consumed());
    assert!(rejected.outcome().commit().is_none());
    assert_eq!(rejected.snapshot().composition().preedit(), "luobo");
    assert_eq!(
        rejected.snapshot().personalization_status(),
        PersonalizationStatus::ReadFailed
    );
    assert_eq!(rejected.snapshot().candidates().len(), 2);
    assert_eq!(manager.selection_event_count().unwrap(), 0);
}

#[test]
fn delete_blocks_old_learning_until_explicit_restore() {
    let temp = TempUserDb::new("restore");
    let mut db = UserDb::open(temp.path()).expect("userdb opens");
    db.record_selection(
        SelectionEventDraft::new("seed", "luobo", "萝卜", 1, 2).with_reading("luobo"),
    )
    .expect("selection seeds");
    let saved = db
        .export_dictionary_records()
        .expect("export before delete");
    assert_eq!(saved.len(), 1);
    let mut old =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "old-session")
            .expect("old session opens");
    type_input(&mut old, "luobo");
    assert_eq!(candidate_texts(&mut old)[0], "萝卜");

    db.delete_term("luobo", "萝卜", Some("luobo"))
        .expect("term deletes");
    let tombstones = db.list_deleted_term_tombstones().expect("tombstones");
    assert_eq!(tombstones.len(), 1);
    let assert_still_deleted = |db: &UserDb, events| {
        assert_eq!(db.selection_event_count().expect("selection count"), events);
        assert_eq!(
            db.list_deleted_term_tombstones().expect("tombstones"),
            tombstones
        );
        assert!(db.list_active_terms().expect("active terms").is_empty());
        assert!(db
            .ranker_weight("luobo", "萝卜", Some("luobo"), "general")
            .expect("ranker weight")
            .is_none());
    };

    // The old client selects from its last displayed order, without a refresh.
    let stale = old.select_candidate(0).expect("old selection commits");
    assert_eq!(stale.outcome().commit().expect("commit").text(), "萝卜");
    assert_still_deleted(&db, 2);

    let mut deleted =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "deleted-session")
            .expect("runtime opens");
    type_input(&mut deleted, "luobo");
    assert_eq!(candidate_texts(&mut deleted)[0], "落泊");
    let selected = deleted.select_candidate(1).expect("selection commits");
    assert_eq!(
        selected.learning_disposition(),
        LearningDisposition::Recorded
    );
    assert_eq!(selected.outcome().commit().expect("commit").text(), "萝卜");
    assert_still_deleted(&db, 3);
    drop(deleted);

    let replay = db
        .import_dictionary_records(&saved, "replay")
        .expect("ordinary import");
    assert_eq!(replay.skipped_deleted_terms, 1);
    assert_eq!(replay.imported_terms, 0);
    assert_still_deleted(&db, 3);

    drop(old);
    drop(db);
    let mut db = UserDb::open(temp.path()).expect("userdb reopens");
    let term = db
        .restore_term("luobo", "萝卜", Some("luobo"))
        .expect("term restores explicitly");
    assert!(term.updated_at_ms > tombstones[0].deleted_at_ms);
    assert_eq!(term.restored_at_ms, Some(term.updated_at_ms));
    assert!(db
        .list_deleted_term_tombstones()
        .expect("tombstones")
        .is_empty());
    let mut restored =
        PersonalizedInputSession::open(TestEngine::immediate(), temp.path(), "restored-session")
            .expect("runtime opens");
    type_input(&mut restored, "luobo");
    assert_eq!(candidate_texts(&mut restored)[0], "萝卜");
    assert_eq!(db.selection_event_count().expect("selection count"), 3);
    assert!(db
        .ranker_weight("luobo", "萝卜", Some("luobo"), "general")
        .expect("ranker weight")
        .is_none());

    let selected = restored
        .select_candidate(0)
        .expect("first restored selection");
    assert_eq!(selected.outcome().commit().expect("commit").text(), "萝卜");
    assert_eq!(
        selected.learning_disposition(),
        LearningDisposition::Recorded
    );
    assert_eq!(db.selection_event_count().expect("selection count"), 4);
    let weight = db
        .ranker_weight("luobo", "萝卜", Some("luobo"), "general")
        .expect("ranker weight")
        .expect("first selection creates a weight");
    assert_eq!(weight.frequency, 1);
}

#[test]
fn integrated_fifty_candidate_latency_is_observational_not_a_ci_threshold() {
    const WARM_UP_ITERATIONS: usize = 20;
    const MEASURED_ITERATIONS: usize = 200;

    let db = UserDb::open_in_memory().expect("userdb opens");
    let mut session = PersonalizedInputSession::with_userdb(TestEngine::immediate(), db, "latency")
        .expect("runtime opens");
    type_input(&mut session, "bulk");
    assert_eq!(session.snapshot().expect("snapshot").candidates().len(), 50);
    for _ in 0..WARM_UP_ITERATIONS {
        assert_eq!(session.snapshot().expect("warmup").candidates().len(), 50);
    }

    let mut samples = Vec::with_capacity(MEASURED_ITERATIONS);
    for _ in 0..MEASURED_ITERATIONS {
        let started = Instant::now();
        assert_eq!(session.snapshot().expect("measured").candidates().len(), 50);
        samples.push(started.elapsed());
    }
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    let p95 = samples[samples.len() * 95 / 100];
    assert!(p95 >= median);
    eprintln!(
        "R01B runtime latency baseline: candidates=50 warmup={WARM_UP_ITERATIONS} measured={MEASURED_ITERATIONS} median_us={} p95_us={}",
        duration_micros(median),
        duration_micros(p95)
    );
}

fn duration_micros(duration: Duration) -> u128 {
    duration.as_micros()
}
