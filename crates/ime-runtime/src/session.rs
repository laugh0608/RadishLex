use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use radishlex_ime_core::{
    Candidate, CandidateSource, Commit, CommitSource, Composition, Engine, InputSession, KeyEvent,
    KeyOutcome, SchemaId,
};
use radishlex_ime_ranker::{
    CandidateExplanation, DeletedTermSummary, RankRequest, RankedCandidate, Ranker,
};
use radishlex_ime_userdb::{
    PrivacyLevel, RankingCandidateIdentity, SelectionEventDraft, UserDb, UserTerm,
};

use crate::{LearningContext, PersonalizationPolicy, RuntimeError, RuntimeResult};

const RECALL_ENGINE_PAGE_SIZE: usize = 5;
static NEXT_SELECTION_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonalizationStatus {
    Ready,
    PolicyBlocked,
    StorageUnavailable,
    ReadFailed,
    RankFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearningDisposition {
    NotApplicable,
    Recorded,
    Deferred,
    SkippedByPolicy,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeCandidate {
    candidate: Candidate,
    display_index: usize,
    target: SelectionTarget,
    final_score: Option<f64>,
    explanation: Option<CandidateExplanation>,
}

#[derive(Debug, Clone, PartialEq)]
enum SelectionTarget {
    Engine(usize),
    UserTerm(Box<UserTerm>),
}

impl RuntimeCandidate {
    pub fn candidate(&self) -> &Candidate {
        &self.candidate
    }

    pub fn display_index(&self) -> usize {
        self.display_index
    }

    /// Returns `usize::MAX` for a recalled word without an engine index.
    pub fn engine_index(&self) -> usize {
        match self.target {
            SelectionTarget::Engine(index) => index,
            SelectionTarget::UserTerm(_) => usize::MAX,
        }
    }

    pub fn final_score(&self) -> Option<f64> {
        self.final_score
    }

    pub fn explanation(&self) -> Option<&CandidateExplanation> {
        self.explanation.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeSnapshot {
    composition: Composition,
    candidates: Vec<RuntimeCandidate>,
    schema: SchemaId,
    personalization_status: PersonalizationStatus,
    selection_id: u64,
}

impl RuntimeSnapshot {
    /// Nonzero only for sessions that require snapshot-bound selection.
    pub fn selection_id(&self) -> u64 {
        self.selection_id
    }

    fn append_recalled_term(&mut self, term: UserTerm) {
        // Rime advances by a full engine page. Dropping its last item here
        // would make that choice unreachable even after paging.
        let mut candidate = Candidate::new(&term.text).with_source(CandidateSource::UserDictionary);
        if let Some(reading) = &term.reading {
            candidate = candidate.with_reading(reading);
        }
        self.candidates.push(RuntimeCandidate {
            candidate,
            display_index: self.candidates.len(),
            target: SelectionTarget::UserTerm(Box::new(term)),
            final_score: None,
            explanation: None,
        });
    }

    pub fn composition(&self) -> &Composition {
        &self.composition
    }

    pub fn candidates(&self) -> &[RuntimeCandidate] {
        &self.candidates
    }

    pub fn schema(&self) -> &SchemaId {
        &self.schema
    }

    pub fn personalization_status(&self) -> PersonalizationStatus {
        self.personalization_status
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeEventResult {
    outcome: KeyOutcome,
    snapshot: RuntimeSnapshot,
    learning_disposition: LearningDisposition,
}

impl RuntimeEventResult {
    pub fn outcome(&self) -> &KeyOutcome {
        &self.outcome
    }

    pub fn snapshot(&self) -> &RuntimeSnapshot {
        &self.snapshot
    }

    pub fn learning_disposition(&self) -> LearningDisposition {
        self.learning_disposition
    }
}

#[derive(Debug, Clone)]
struct SelectionIntent {
    input_code: String,
    candidate: Candidate,
    display_index: usize,
    candidate_count: usize,
    context_kind: String,
}

pub struct PersonalizedInputSession<E> {
    input: InputSession<E>,
    userdb: Option<UserDb>,
    ranker: Ranker,
    context: LearningContext,
    session_id: String,
    display_candidates: Vec<RuntimeCandidate>,
    recall_enabled: bool,
    active_selection_id: u64,
    pending_selection: Option<SelectionIntent>,
    composition_active: bool,
    composition_policy: PersonalizationPolicy,
}

impl<E: Engine> PersonalizedInputSession<E> {
    pub fn open(
        engine: E,
        userdb_path: impl AsRef<Path>,
        session_id: impl Into<String>,
    ) -> RuntimeResult<Self> {
        let session_id = validated_session_id(session_id.into())?;
        let userdb = UserDb::open_for_input_session(userdb_path).ok();
        Self::from_parts(engine, userdb, session_id)
    }

    pub fn with_userdb(
        engine: E,
        userdb: UserDb,
        session_id: impl Into<String>,
    ) -> RuntimeResult<Self> {
        let session_id = validated_session_id(session_id.into())?;
        Self::from_parts(engine, Some(userdb), session_id)
    }

    fn from_parts(engine: E, userdb: Option<UserDb>, session_id: String) -> RuntimeResult<Self> {
        // A precomposed engine has no context provenance in this runtime.
        // Preserve its input, but never learn it as a fresh normal composition.
        let composition_active =
            !engine.composition()?.is_empty() || !engine.input_code()?.is_empty();
        Ok(Self {
            input: InputSession::new(engine),
            userdb,
            ranker: Ranker::with_default_config(),
            context: LearningContext::default(),
            session_id,
            display_candidates: Vec::new(),
            recall_enabled: false,
            active_selection_id: 0,
            pending_selection: None,
            composition_active,
            composition_policy: if composition_active {
                PersonalizationPolicy::EngineOnly
            } else {
                PersonalizationPolicy::ReadWrite
            },
        })
    }

    pub fn with_user_phrase_recall(mut self) -> Self {
        self.recall_enabled = true;
        self.set_learning_context(self.context.clone().with_context_known(false));
        self.invalidate_selection();
        self
    }

    pub fn set_learning_context(&mut self, context: LearningContext) {
        if self.context != context {
            if self.composition_active {
                self.composition_policy = self.composition_policy.restricted_by(context.policy());
            }
            self.pending_selection = None;
            self.invalidate_selection();
            self.context = context;
        }
    }

    pub fn learning_context(&self) -> &LearningContext {
        &self.context
    }

    pub fn reset(&mut self) -> RuntimeResult<()> {
        self.pending_selection = None;
        self.invalidate_selection();
        self.input.reset()?;
        self.refresh_composition_policy()?;
        Ok(())
    }

    pub fn set_schema(&mut self, schema: SchemaId) -> RuntimeResult<()> {
        self.pending_selection = None;
        self.invalidate_selection();
        self.input.set_schema(schema)?;
        self.refresh_composition_policy()?;
        Ok(())
    }

    pub fn snapshot(&mut self) -> RuntimeResult<RuntimeSnapshot> {
        self.invalidate_selection();
        let selection_id = if self.recall_enabled {
            next_selection_id()?
        } else {
            0
        };
        let mut snapshot = self.build_snapshot()?;
        snapshot.selection_id = selection_id;
        self.publish_snapshot(&snapshot);
        Ok(snapshot)
    }

    fn build_snapshot(&mut self) -> RuntimeResult<RuntimeSnapshot> {
        let state = self.input.state()?;
        let input_code = self.input.input_code()?;
        self.observe_composition(!state.composition().is_empty() || !input_code.is_empty());
        let policy = self.effective_policy();

        let with_engine_order = |status| {
            Self::engine_snapshot(
                state.composition().clone(),
                state.candidates().to_vec(),
                state.schema().clone(),
                status,
            )
        };
        if policy == PersonalizationPolicy::EngineOnly {
            return Ok(with_engine_order(PersonalizationStatus::PolicyBlocked));
        }
        let Some(userdb) = self.userdb.as_mut() else {
            return Ok(with_engine_order(PersonalizationStatus::StorageUnavailable));
        };

        let recall_eligible = if self.recall_enabled
            && policy == PersonalizationPolicy::ReadWrite
            && self.pending_selection.is_none()
            && state.candidates().len() <= RECALL_ENGINE_PAGE_SIZE
            && !state.composition().is_empty()
        {
            let Ok(eligible) = self
                .input
                .engine()
                .can_replace_preedit_for_code(&input_code)
            else {
                return Ok(with_engine_order(PersonalizationStatus::ReadFailed));
            };
            eligible
        } else {
            false
        };
        if (state.candidates().is_empty() && !recall_eligible) || input_code.trim().is_empty() {
            return Ok(with_engine_order(PersonalizationStatus::Ready));
        }

        let candidate_identities = state
            .candidates()
            .iter()
            .map(|candidate| RankingCandidateIdentity::new(candidate.text(), candidate.reading()))
            .collect::<Vec<_>>();
        let Ok(signals) = userdb.ranking_signals(&input_code, &candidate_identities) else {
            return Ok(with_engine_order(PersonalizationStatus::ReadFailed));
        };
        let deleted_terms = signals
            .deleted_terms
            .into_iter()
            .map(|term| DeletedTermSummary::new(term.input_code, term.text, term.reading))
            .collect();
        let request = RankRequest::new(&input_code, state.candidates().to_vec(), now_ms()?)
            .with_context_kind(self.context.context_kind())
            .with_user_terms(signals.user_terms)
            .with_ranker_weights(signals.ranker_weights)
            .with_deleted_terms(deleted_terms);
        let Ok(ranked) = self.ranker.rank(request) else {
            return Ok(with_engine_order(PersonalizationStatus::RankFailed));
        };
        let mut snapshot =
            Self::ranked_snapshot(state.composition().clone(), ranked, state.schema().clone());
        if recall_eligible {
            let visible_texts = state
                .candidates()
                .iter()
                .map(Candidate::text)
                .collect::<Vec<_>>();
            match userdb.recall_user_term(&input_code, &visible_texts) {
                Ok(Some(term)) => snapshot.append_recalled_term(term),
                Ok(None) => {}
                Err(_) => return Ok(with_engine_order(PersonalizationStatus::ReadFailed)),
            }
        }
        Ok(snapshot)
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> RuntimeResult<RuntimeEventResult> {
        self.invalidate_selection();
        self.restrict_composition_before_input();
        let outcome = self.input.push_key(key)?;
        let learning_disposition = if let Some(commit) = outcome.commit() {
            let intent = self.pending_selection.take();
            if self.effective_policy() != PersonalizationPolicy::ReadWrite {
                LearningDisposition::SkippedByPolicy
            } else {
                match intent {
                    Some(intent) if commit.text() == intent.candidate.text() => {
                        self.record_selection(&intent)
                    }
                    Some(_) | None => LearningDisposition::NotApplicable,
                }
            }
        } else {
            LearningDisposition::NotApplicable
        };
        let snapshot = self.snapshot()?;
        if outcome.commit().is_none() && snapshot.composition().is_empty() {
            self.pending_selection = None;
        }
        Ok(RuntimeEventResult {
            outcome,
            snapshot,
            learning_disposition,
        })
    }

    pub fn select_candidate(&mut self, display_index: usize) -> RuntimeResult<RuntimeEventResult> {
        if self.recall_enabled {
            return Err(RuntimeError::invalid_input(
                "selection_id",
                "user phrase recall requires snapshot-bound selection",
            ));
        }
        if self.display_candidates.is_empty() {
            self.snapshot()?;
        }
        self.select_display_candidate(display_index)
    }

    pub fn select_candidate_from_snapshot(
        &mut self,
        selection_id: u64,
        display_index: usize,
    ) -> RuntimeResult<RuntimeEventResult> {
        if !self.recall_enabled {
            return Err(RuntimeError::invalid_input(
                "selection_id",
                "snapshot selection is disabled",
            ));
        }
        if selection_id == 0 || selection_id != self.active_selection_id {
            return self.refresh_rejected_selection();
        }
        self.select_display_candidate(display_index)
    }

    fn select_display_candidate(
        &mut self,
        display_index: usize,
    ) -> RuntimeResult<RuntimeEventResult> {
        let candidate_count = self.display_candidates.len();
        let selected =
            self.display_candidates
                .get(display_index)
                .cloned()
                .ok_or(RuntimeError::Core(
                    radishlex_ime_core::CoreError::InvalidCandidateIndex {
                        index: display_index,
                        len: candidate_count,
                    },
                ))?;
        let intent = SelectionIntent {
            input_code: match &selected.target {
                SelectionTarget::Engine(_) => self.input.input_code()?,
                SelectionTarget::UserTerm(term) => term.input_code.clone(),
            },
            candidate: selected.candidate.clone(),
            display_index,
            candidate_count,
            context_kind: self.context.context_kind().to_owned(),
        };

        let engine_index = match selected.target {
            SelectionTarget::Engine(index) => index,
            SelectionTarget::UserTerm(term) => return self.select_recalled_term(*term, intent),
        };

        self.invalidate_selection();
        self.restrict_composition_before_input();
        let outcome = self.input.select_candidate(engine_index)?;
        let learning_disposition = if let Some(commit) = outcome.commit() {
            self.pending_selection = None;
            if self.effective_policy() != PersonalizationPolicy::ReadWrite {
                LearningDisposition::SkippedByPolicy
            } else if commit.text() == intent.candidate.text() {
                self.record_selection(&intent)
            } else {
                LearningDisposition::NotApplicable
            }
        } else if self.effective_policy() == PersonalizationPolicy::ReadWrite {
            self.pending_selection = Some(intent);
            LearningDisposition::Deferred
        } else {
            self.pending_selection = None;
            LearningDisposition::SkippedByPolicy
        };
        let snapshot = self.snapshot()?;
        Ok(RuntimeEventResult {
            outcome,
            snapshot,
            learning_disposition,
        })
    }

    fn select_recalled_term(
        &mut self,
        term: UserTerm,
        intent: SelectionIntent,
    ) -> RuntimeResult<RuntimeEventResult> {
        self.invalidate_selection();
        if self.effective_policy() != PersonalizationPolicy::ReadWrite
            || self.pending_selection.is_some()
            || !matches!(
                self.input
                    .engine()
                    .can_replace_preedit_for_code(&intent.input_code),
                Ok(true)
            )
            || !self
                .userdb
                .as_ref()
                .is_some_and(|db| matches!(db.recalled_term_is_current(&term), Ok(true)))
        {
            return self.refresh_rejected_selection();
        }

        // Prepare the result before clearing Rime. Only the clear and its
        // postcondition can stop the text from committing once verified.
        let mut snapshot = Self::engine_snapshot(
            Composition::empty(),
            Vec::new(),
            self.input.engine().schema()?,
            PersonalizationStatus::Ready,
        );
        snapshot.selection_id = next_selection_id()?;
        self.input.reset()?;
        self.refresh_composition_policy()?;
        if self.composition_active {
            return Err(radishlex_ime_core::CoreError::engine(
                "engine retained preedit after clearing a recalled selection",
            )
            .into());
        }
        let learning_disposition = self.record_selection(&intent);
        self.publish_snapshot(&snapshot);
        Ok(RuntimeEventResult {
            outcome: KeyOutcome::committed(Commit::new(term.text, CommitSource::UserDictionary)),
            snapshot,
            learning_disposition,
        })
    }

    fn refresh_rejected_selection(&mut self) -> RuntimeResult<RuntimeEventResult> {
        Ok(RuntimeEventResult {
            outcome: KeyOutcome::consumed(),
            snapshot: self.snapshot()?,
            learning_disposition: LearningDisposition::NotApplicable,
        })
    }

    pub fn engine(&self) -> &E {
        self.input.engine()
    }

    pub fn engine_mut(&mut self) -> &mut E {
        // Direct engine mutation cannot supply an input's privacy provenance.
        // Keep it blocked until an observed empty composition or explicit reset.
        self.composition_active = true;
        self.composition_policy = PersonalizationPolicy::EngineOnly;
        self.pending_selection = None;
        self.invalidate_selection();
        self.input.engine_mut()
    }

    fn effective_policy(&self) -> PersonalizationPolicy {
        self.context.policy().restricted_by(self.composition_policy)
    }

    fn restrict_composition_before_input(&mut self) {
        // Mark before invoking the engine: failed calls may retain partial input.
        self.composition_active = true;
        self.composition_policy = self.composition_policy.restricted_by(self.context.policy());
    }

    fn observe_composition(&mut self, active: bool) {
        self.composition_active = active;
        if active {
            self.composition_policy = self.composition_policy.restricted_by(self.context.policy());
        } else {
            self.composition_policy = PersonalizationPolicy::ReadWrite;
            self.pending_selection = None;
        }
    }

    fn refresh_composition_policy(&mut self) -> RuntimeResult<()> {
        let active =
            !self.input.engine().composition()?.is_empty() || !self.input.input_code()?.is_empty();
        self.observe_composition(active);
        Ok(())
    }

    fn record_selection(&mut self, intent: &SelectionIntent) -> LearningDisposition {
        if self.effective_policy() != PersonalizationPolicy::ReadWrite {
            return LearningDisposition::SkippedByPolicy;
        }
        let Some(userdb) = self.userdb.as_mut() else {
            return LearningDisposition::Failed;
        };
        let mut event = SelectionEventDraft::new(
            &self.session_id,
            &intent.input_code,
            intent.candidate.text(),
            intent.display_index,
            intent.candidate_count,
        )
        .with_context_kind(&intent.context_kind)
        .with_privacy(PrivacyLevel::P1LocalOnly);
        if let Some(reading) = intent.candidate.reading() {
            event = event.with_reading(reading);
        }
        match userdb.record_selection(event) {
            Ok(Some(_)) => LearningDisposition::Recorded,
            Ok(None) => LearningDisposition::SkippedByPolicy,
            Err(_) => LearningDisposition::Failed,
        }
    }

    fn engine_snapshot(
        composition: Composition,
        candidates: Vec<Candidate>,
        schema: SchemaId,
        status: PersonalizationStatus,
    ) -> RuntimeSnapshot {
        let candidates = candidates
            .into_iter()
            .enumerate()
            .map(|(index, candidate)| RuntimeCandidate {
                candidate,
                display_index: index,
                target: SelectionTarget::Engine(index),
                final_score: None,
                explanation: None,
            })
            .collect();
        RuntimeSnapshot {
            composition,
            candidates,
            schema,
            personalization_status: status,
            selection_id: 0,
        }
    }

    fn ranked_snapshot(
        composition: Composition,
        ranked: Vec<RankedCandidate>,
        schema: SchemaId,
    ) -> RuntimeSnapshot {
        let candidates = ranked
            .into_iter()
            .enumerate()
            .map(|(display_index, ranked)| RuntimeCandidate {
                candidate: ranked.candidate,
                display_index,
                target: SelectionTarget::Engine(ranked.original_index),
                final_score: Some(ranked.final_score),
                explanation: Some(ranked.explanation),
            })
            .collect();
        RuntimeSnapshot {
            composition,
            candidates,
            schema,
            personalization_status: PersonalizationStatus::Ready,
            selection_id: 0,
        }
    }

    fn publish_snapshot(&mut self, snapshot: &RuntimeSnapshot) {
        self.display_candidates.clone_from(&snapshot.candidates);
        self.active_selection_id = snapshot.selection_id;
    }

    fn invalidate_selection(&mut self) {
        self.display_candidates.clear();
        self.active_selection_id = 0;
    }
}

fn next_selection_id() -> RuntimeResult<u64> {
    // Process-wide uniqueness also rejects an identifier issued for another session.
    NEXT_SELECTION_ID
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map_err(|_| RuntimeError::SelectionIdExhausted)
}

fn validated_session_id(value: String) -> RuntimeResult<String> {
    let value = value.trim().to_owned();
    if value.is_empty() {
        Err(RuntimeError::invalid_input(
            "session_id",
            "value cannot be empty",
        ))
    } else if value.len() > 128 {
        Err(RuntimeError::invalid_input(
            "session_id",
            "value exceeds 128 bytes",
        ))
    } else {
        Ok(value)
    }
}

fn now_ms() -> RuntimeResult<i64> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| RuntimeError::ClockFailure)?;
    i64::try_from(elapsed.as_millis()).map_err(|_| RuntimeError::ClockFailure)
}
