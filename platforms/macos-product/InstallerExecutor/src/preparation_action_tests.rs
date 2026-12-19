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
        if point == ExecutionPoint::Admission {
            assert!(!original.exists());
        } else {
            assert_eq!(fs::read(original).unwrap(), f.previous.encode().unwrap());
            assert!(inspect_source_preparation(&f.install(), &f.target).is_err());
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
