use super::*;
use crate::{inspect_source_preparation, InstallerAction};

fn observe(f: &Fixture) -> Option<crate::SourcePreparationObservation> {
    inspect_source_preparation(&f.install(), &f.target).unwrap()
}

#[test]
fn preparation_selection_reaches_existing_executor_and_rejects_stale_actions() {
    let f = Fixture::new();
    let before = tree(&f.path);
    let start = observe(&f).unwrap();
    assert!(start.offers(InstallerAction::BeginSourcePreparation));
    assert!(!start.offers(InstallerAction::ContinuePreparedUpgrade));
    assert_eq!(tree(&f.path), before, "query cannot reserve or checkpoint");
    let (auth, _control) = authorize_source_preparation(
        start.previous().unwrap(),
        start.target(),
        confirmation(),
        Duration::from_secs(300),
    )
    .unwrap();
    execute(
        auth,
        &f.install(),
        &mut Observer {
            fail: Some(ExecutionPoint::OuterPersisted),
            ..Observer::default()
        },
        &mut Ids,
    )
    .unwrap_err();
    let before = tree(&f.path);
    let resumed = observe(&f).unwrap();
    assert!(!resumed.offers(InstallerAction::BeginSourcePreparation));
    assert!(resumed.offers(InstallerAction::ResumeSourcePreparation));
    assert!(resumed.offers(InstallerAction::PreservePreparationCancellation));
    assert_eq!(resumed.source(), &f.source);
    assert_eq!(tree(&f.path), before);
    let (auth, _control) = authorize_preparation_resume(
        resumed.maintenance().unwrap().preparation(),
        resumed.source(),
        resumed.target(),
        confirmation(),
        Duration::from_secs(300),
    )
    .unwrap();
    let result = execute(auth, &f.install(), &mut Observer::default(), &mut NoIds).unwrap();
    assert_eq!(result.state(), UpgradeState::Preflighted);
    assert_eq!(
        f.install()
            .load_for_recovery_inspection()
            .unwrap()
            .unwrap()
            .state(),
        radishlex_ime_product_install::InstallState::Prepared
    );
    assert_eq!(
        observe(&f),
        None,
        "handoff must use a separately confirmed action 10"
    );
}

#[test]
fn persisted_handoff_intent_removes_cancellation_before_marker_is_moved() {
    let f = Fixture::new();
    f.run(&mut Observer {
        fail: Some(ExecutionPoint::Source(
            SourcePreparationCheckpoint::HandoffIntentRecorded,
        )),
        ..Observer::default()
    })
    .unwrap_err();
    let before = tree(&f.path);
    let selected = observe(&f).unwrap();
    assert!(selected.offers(InstallerAction::ResumeSourcePreparation));
    assert!(!selected.offers(InstallerAction::PreservePreparationCancellation));
    assert!(crate::authorize_cancellation_preservation(
        selected.maintenance().unwrap(),
        selected.source(),
        selected.target(),
        confirmation(),
        Duration::from_secs(300)
    )
    .is_err());
    assert_eq!(tree(&f.path), before);
}

#[test]
fn preparation_selection_rejects_foreign_products_active_guards_and_unbound_materials() {
    let f = Fixture::new();
    let store = f.install();
    let guard = store.acquire_guard().unwrap();
    assert!(inspect_source_preparation(&store, &f.target).is_err());
    drop(guard);
    assert!(inspect_source_preparation(&store, &f.source).is_err());
    put(&f.path.join(".radishlex-upgrade-history-v1"), b"orphan");
    let before = tree(&f.path);
    assert!(inspect_source_preparation(&store, &f.target).is_err());
    assert_eq!(tree(&f.path), before);
}

#[test]
fn source_precheck_rejects_unsafe_families_before_consuming_history() {
    for existing_state in [false, true] {
        for case in [
            "absent",
            "orphan_wal",
            "journal",
            "linked_wal",
            "unsafe_shm",
            "unsafe_settings",
            "symlink",
        ] {
            let f = Fixture::without_database();
            if existing_state {
                UpgradeReceiptStore::open(VerifiedDataRoot::verify(&f.path, f.owner()).unwrap())
                    .unwrap();
            }
            let db = f.path.join("userdb.sqlite3");
            if !matches!(case, "absent" | "orphan_wal" | "symlink") {
                put(&db, b"synthetic-source");
            }
            match case {
                "absent" => (),
                "orphan_wal" => put(&f.path.join("userdb.sqlite3-wal"), b"orphan"),
                "journal" => put(&f.path.join("userdb.sqlite3-journal"), b"journal"),
                "linked_wal" => {
                    let wal = f.path.join("userdb.sqlite3-wal");
                    put(&wal, b"wal");
                    fs::hard_link(wal, f.path.join("alias")).unwrap();
                }
                "unsafe_shm" => {
                    let shm = f.path.join("userdb.sqlite3-shm");
                    put(&shm, b"shm");
                    fs::set_permissions(shm, fs::Permissions::from_mode(0o644)).unwrap();
                }
                "unsafe_settings" => fs::set_permissions(
                    f.path.join("manager-settings.json"),
                    fs::Permissions::from_mode(0o644),
                )
                .unwrap(),
                "symlink" => std::os::unix::fs::symlink("manager-settings.json", db).unwrap(),
                _ => unreachable!(),
            }
            let before = tree(&f.path);
            assert!(
                inspect_source_preparation(&f.install(), &f.target).is_err(),
                "{case}"
            );
            assert!(f.run(&mut Observer::default()).is_err(), "{case}");
            assert_eq!(tree(&f.path), before, "{case}, existing={existing_state}");
        }
    }
}

#[test]
fn source_precheck_rejects_drift_across_admission_and_sealing() {
    for point in [ExecutionPoint::Admission, ExecutionPoint::BeforeInventory] {
        let f = Fixture::without_database();
        let db = f.path.join("userdb.sqlite3");
        put(&db, b"synthetic");
        put(&f.path.join("userdb.sqlite3-wal"), b"wal");
        put(&f.path.join("userdb.sqlite3-shm"), b"shm");
        assert!(observe(&f)
            .unwrap()
            .offers(InstallerAction::BeginSourcePreparation));
        let mut observer = Observer {
            mutation: Some((
                point,
                Box::new(move || {
                    if point == ExecutionPoint::Admission {
                        put(&db.with_extension("sqlite3-journal"), b"unexpected");
                    } else {
                        fs::rename(&db, db.with_extension("retained")).unwrap();
                        put(&db, b"synthetic");
                    }
                }),
            )),
            ..Observer::default()
        };
        assert!(f.run(&mut observer).is_err());
        assert!(observer.mutation.is_none());
        assert_eq!(f.install().load().unwrap().unwrap(), f.previous);
        assert!(!f.path.join(STATE).join("source-preparation.json").exists());
        let original = f
            .path
            .join(".radishlex-install-history-v1")
            .join(OLD)
            .join("receipt.json");
        assert!(!original.exists());
        if point == ExecutionPoint::BeforeInventory {
            let staged = f
                .path
                .join(".radishlex-install-history-v1")
                .join(format!(".preparing-{NEW}"))
                .join("receipt.json");
            assert_eq!(fs::read(staged).unwrap(), f.previous.encode().unwrap());
            assert!(!observe(&f)
                .unwrap()
                .offers(InstallerAction::ResumeSourcePreparation));
        }
    }
}

#[test]
fn source_precheck_includes_settings_and_allows_retry_before_reservation() {
    for existing_state in [false, true] {
        let f = Fixture::without_database();
        put(&f.path.join("userdb.sqlite3"), b"synthetic");
        if existing_state {
            UpgradeReceiptStore::open(VerifiedDataRoot::verify(&f.path, f.owner()).unwrap())
                .unwrap();
        }
        let before = tree(&f.path);
        let minimum =
            64 * 1024 * 1024 + 6 * b"synthetic".len() as u64 + b"synthetic-settings".len() as u64;
        assert_eq!(
            f.run(&mut Observer {
                available: Some((ExecutionPoint::Admission, minimum - 1)),
                ..Observer::default()
            }),
            Err(Error::Preparation(
                SourcePreparationError::InsufficientSpace
            ))
        );
        assert_eq!(tree(&f.path), before);
        // Stop before SQLite. No incomplete history may prevent the retry.
        let mut observer = Observer {
            available: Some((ExecutionPoint::Admission, minimum)),
            fail: Some(ExecutionPoint::OuterPersisted),
            ..Observer::default()
        };
        assert_eq!(f.run(&mut observer), Err(Error::NativeObservation));
        assert!(observer.seen.contains(&ExecutionPoint::OuterPersisted));
        assert!(observe(&f)
            .unwrap()
            .offers(InstallerAction::ResumeSourcePreparation));
    }
}

#[test]
fn source_precheck_distinguishes_missing_recorded_database_from_unknown_absence() {
    for previous in [
        None,
        Some(UpgradeState::Completed),
        Some(UpgradeState::AbortedPreserved),
        Some(UpgradeState::RolledBack),
    ] {
        let f = Fixture::without_database();
        let reason = if let Some(state) = previous {
            let db = f.path.join("userdb.sqlite3");
            put(&db, b"synthetic");
            f.legacy_metadata(state);
            fs::rename(&db, f.path.join("retained")).unwrap();
            SourcePreparationError::MissingRecordedDatabase
        } else {
            SourcePreparationError::UnprovenDatabaseAbsence
        };
        let before = tree(&f.path);
        assert_eq!(
            inspect_source_preparation(&f.install(), &f.target),
            Err(Error::Preparation(reason))
        );
        assert_eq!(
            f.run(&mut Observer::default()),
            Err(Error::Preparation(reason))
        );
        assert_eq!(tree(&f.path), before);
    }
}

const RETRY: &str = "cccccccccccccccccccccccccccccccc";
struct RetryId;
impl InstallerOperationIdSource for RetryId {
    fn next_operation_id(&mut self) -> std::result::Result<String, crate::InstallerExecutionError> {
        Ok(RETRY.into())
    }
}

fn interrupted(point: ExecutionPoint) -> Observer {
    Observer {
        fail: Some(point),
        ..Observer::default()
    }
}

fn synthetic_source(legacy: bool) -> Fixture {
    let f = Fixture::without_database();
    put(&f.path.join("userdb.sqlite3"), b"synthetic");
    if legacy {
        f.legacy_metadata(UpgradeState::Completed);
    }
    f
}

#[test]
fn publication_retries_unreserved_work_with_new_id_without_touching_abandoned_objects() {
    for legacy in [false, true] {
        for point in [
            ExecutionPoint::HistoryDirectoryCreated,
            ExecutionPoint::OriginalCreated,
            ExecutionPoint::OriginalRenamed,
            ExecutionPoint::BeforeReservation,
        ] {
            let f = synthetic_source(legacy);
            let history = f.path.join(".radishlex-install-history-v1");
            let data = f.path.join(".radishlex-upgrade-history-v1").join(DATA);
            assert_eq!(
                f.run(&mut interrupted(point)),
                Err(Error::NativeObservation),
                "{point:?}"
            );
            assert!(!history.join(OLD).exists() && !data.exists());
            let before = tree(&f.path);
            assert!(observe(&f)
                .unwrap()
                .offers(InstallerAction::BeginSourcePreparation));
            assert!(f
                .run(&mut interrupted(ExecutionPoint::OuterPersisted))
                .is_err());
            assert_eq!(tree(&f.path), before);
            let abandoned = history.join(format!(".preparing-{NEW}"));
            let original = tree(&abandoned);
            let inventory = f.path.join(format!(".radishlex-inventory-{NEW}"));
            let prior = inventory.exists().then(|| tree(&inventory));
            let (auth, _control) = f.grant();
            let mut stop = interrupted(ExecutionPoint::OuterPersisted);
            assert_eq!(
                execute(auth, &f.install(), &mut stop, &mut RetryId),
                Err(Error::NativeObservation)
            );
            assert!(stop.seen.contains(&ExecutionPoint::OuterPersisted));
            assert_eq!(f.install().load().unwrap().unwrap().operation_id(), RETRY);
            assert_eq!(tree(&abandoned), original);
            assert_eq!(inventory.exists().then(|| tree(&inventory)), prior);
            assert_eq!(
                fs::read(history.join(OLD).join("receipt.json")).unwrap(),
                f.previous.encode().unwrap()
            );
            assert_eq!(data.join("inventory.json").exists(), legacy);
        }
    }
}

#[test]
fn publication_reopens_reserved_stages_using_bound_inodes_and_fresh_resume_only() {
    for legacy in [false, true] {
        for point in [
            ExecutionPoint::ReservationVisible,
            ExecutionPoint::InventoryPublished,
            ExecutionPoint::ReservationPersisted,
        ] {
            let f = synthetic_source(legacy);
            assert_eq!(
                f.run(&mut interrupted(point)),
                Err(Error::NativeObservation)
            );
            let before = tree(&f.path);
            let selection = observe(&f).unwrap();
            assert!(selection.offers(InstallerAction::ResumeSourcePreparation));
            assert!(!selection.offers(InstallerAction::BeginSourcePreparation));
            assert_eq!(
                selection.offers(InstallerAction::PreservePreparationCancellation),
                point == ExecutionPoint::ReservationPersisted
            );
            let prep = f.preparation();
            assert!(f
                .run(&mut interrupted(ExecutionPoint::OuterPersisted))
                .is_err());
            assert_eq!(tree(&f.path), before);
            let mut stop = interrupted(ExecutionPoint::OuterPersisted);
            assert_eq!(f.resume(&mut stop), Err(Error::NativeObservation));
            assert!(stop.seen.contains(&ExecutionPoint::OuterPersisted));
            assert_eq!(f.preparation(), prep);
            assert_eq!(
                outer::verify_preparation(&f.install(), &prep).unwrap(),
                f.previous
            );
            assert_eq!(f.install().load().unwrap().unwrap().operation_id(), NEW);
            assert!(observe(&f)
                .unwrap()
                .offers(InstallerAction::PreservePreparationCancellation));
            if legacy {
                let path = f
                    .path
                    .join(".radishlex-upgrade-history-v1")
                    .join(DATA)
                    .join("inventory.json");
                assert_eq!(
                    fs::metadata(path).unwrap().ino(),
                    prep.previous_inventory_identity().unwrap().inode
                );
            }
        }
    }
}

#[test]
fn publication_rejects_duplicate_missing_replaced_and_unknown_staged_objects() {
    for case in [
        "outer_occupied",
        "wrong_order",
        "inventory_occupied",
        "missing",
        "replaced",
        "extra",
        "inventory_replaced",
        "sidecar",
        "journal_temp",
    ] {
        let f = synthetic_source(true);
        assert_eq!(
            f.run(&mut interrupted(ExecutionPoint::ReservationVisible)),
            Err(Error::NativeObservation)
        );
        let history = f.path.join(".radishlex-install-history-v1");
        let pending = history.join(format!(".preparing-{NEW}"));
        let original = pending.join("receipt.json");
        let inventory = f
            .path
            .join(format!(".radishlex-inventory-{NEW}"))
            .join("inventory.json");
        match case {
            "outer_occupied" => fs::create_dir(history.join(OLD)).unwrap(),
            "wrong_order" => fs::rename(&pending, history.join(OLD)).unwrap(),
            "inventory_occupied" => {
                fs::create_dir(f.path.join(".radishlex-upgrade-history-v1").join(DATA)).unwrap()
            }
            "missing" => fs::rename(original, f.path.join("retained")).unwrap(),
            "replaced" | "inventory_replaced" => {
                let slot = if case == "replaced" {
                    original
                } else {
                    inventory
                };
                let bytes = fs::read(&slot).unwrap();
                fs::rename(&slot, f.path.join("retained")).unwrap();
                put(&slot, &bytes);
            }
            "extra" => put(&pending.join("extra"), b"unknown"),
            "sidecar" => put(&f.path.join("userdb.sqlite3-wal"), b"unknown"),
            "journal_temp" => put(
                &f.path.join(format!(".radishlex-reserve-{NEW}.tmp")),
                b"unknown",
            ),
            _ => unreachable!(),
        }
        let before = tree(&f.path);
        assert!(
            inspect_source_preparation(&f.install(), &f.target).is_err(),
            "{case}"
        );
        let mut stop = interrupted(ExecutionPoint::OuterPersisted);
        assert!(f.resume(&mut stop).is_err());
        assert!(!stop.seen.contains(&ExecutionPoint::OuterPersisted));
        assert_eq!(tree(&f.path), before, "{case}");
    }
}

#[test]
fn publication_reacquires_guards_after_process_exit_on_each_side_of_reservation() {
    for point in [
        ExecutionPoint::OriginalRenamed,
        ExecutionPoint::ReservationVisible,
        ExecutionPoint::InventoryPublished,
    ] {
        let f = synthetic_source(true);
        let index = CRASH_POINTS.iter().position(|&p| p == point).unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "preparation_execution::tests::preparation_task_crash_child",
                "--ignored",
                "--nocapture",
            ])
            .env("RADISHLEX_PREPARATION_TASK_TEST_ROOT", &f.path)
            .env("RADISHLEX_PREPARATION_TASK_TEST_POINT", index.to_string())
            .output()
            .unwrap();
        assert_eq!(
            child.status.code(),
            Some(79),
            "{point:?}: {}",
            String::from_utf8_lossy(&child.stderr)
        );
        let mut stop = interrupted(ExecutionPoint::OuterPersisted);
        let id = if point == ExecutionPoint::OriginalRenamed {
            assert!(observe(&f)
                .unwrap()
                .offers(InstallerAction::BeginSourcePreparation));
            let (auth, _control) = f.grant();
            assert_eq!(
                execute(auth, &f.install(), &mut stop, &mut RetryId),
                Err(Error::NativeObservation)
            );
            RETRY
        } else {
            assert!(observe(&f)
                .unwrap()
                .offers(InstallerAction::ResumeSourcePreparation));
            assert_eq!(f.resume(&mut stop), Err(Error::NativeObservation));
            NEW
        };
        assert!(stop.seen.contains(&ExecutionPoint::OuterPersisted));
        assert_eq!(f.install().load().unwrap().unwrap().operation_id(), id);
    }
}

#[test]
fn publication_rejects_preexisting_scratch_before_staging_history() {
    for scratch in [
        format!(".radishlex-inventory-{NEW}"),
        format!(".radishlex-reserve-{NEW}.tmp"),
    ] {
        let f = synthetic_source(true);
        put(&f.path.join(scratch), b"foreign");
        let before = tree(&f.path);
        assert!(f
            .run(&mut interrupted(ExecutionPoint::OuterPersisted))
            .is_err());
        assert_eq!(tree(&f.path), before);
    }
}
