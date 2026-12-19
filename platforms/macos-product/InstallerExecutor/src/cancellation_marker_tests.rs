//! Reserved, pre-maintenance only. No SQLite, native programs or policy source.
use super::*;
use radishlex_macos_installer_driver::{
    InstallerAction, InstallerProductSituation, InstallerViewPhase, InstallerViewSnapshot,
};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use CancellationReleaseCheckpoint as Point;

const HISTORY: &str = ".radishlex-upgrade-history-v1";
const MARKER: &str = "preparation-cancellation.json";
const INDEX: &str = "latest-release.json";
const ACTIVE_OUTER: &str = ".radishlex-install-v1/receipt.json";

#[test]
fn occupied_destinations_leave_both_the_source_and_the_competing_file_intact() {
    use radishlex_ime_product_upgrade::{
        CancellationArchiveCheckpoint as Archive, CancellationArchiveSlot as Slot,
        CancellationSourcePhase,
    };
    use ExecutionCheckpoint as At;
    use PreparationCancellationCheckpoint::BeforeRename;
    let state = Path::new(STATE);
    let history = Path::new(HISTORY);
    let op = history.join(NEW);
    for (point, source, target) in [
        (
            At::Request(BeforeRename),
            state.join("preparation-cancellation.json.tmp"),
            state.join(MARKER),
        ),
        (
            At::Source(CancellationSourceCheckpoint::Write(
                CancellationSourcePhase::Finishing,
                BeforeRename,
            )),
            state.join("cancellation-source.json.tmp"),
            state.join("cancellation-source.json"),
        ),
        (
            At::Archive(Archive::Record(BeforeRename)),
            state.join("cancellation-archive.json.tmp"),
            state.join("cancellation-archive.json"),
        ),
        (
            At::Archive(Archive::FileSynced(Slot::NewOuter)),
            ACTIVE_OUTER.into(),
            op.join("cancelled-outer.json"),
        ),
        (
            At::Archive(Archive::BeforeCompatibilityPublish),
            op.join("compatibility-outer.json"),
            ACTIVE_OUTER.into(),
        ),
        (
            At::Release(Point::ProofFileSynced),
            op.join("cancellation-release.json.tmp"),
            op.join("cancellation-release.json"),
        ),
        (
            At::Release(Point::ArchiveFileSynced),
            state.join("cancellation-archive.json"),
            op.join("cancellation-archive.json"),
        ),
        (
            At::Release(Point::IndexFileSynced),
            history.join("latest-release.json.tmp"),
            history.join(INDEX),
        ),
        (
            At::Release(Point::MarkerFileSynced),
            state.join(MARKER),
            op.join(MARKER),
        ),
    ] {
        let f = Fixture::reserved_bytes(true);
        let source = f.path.join(source);
        let target = f.path.join(target);
        let (src, dst) = (source.clone(), target.clone());
        let (send, receive) = std::sync::mpsc::channel();
        let mut observer = Observer {
            mutation: Some((
                point,
                Box::new(move || {
                    put(&dst, b"competing owner");
                    send.send((tree(&src), tree(&dst))).unwrap();
                }),
            )),
            ..Observer::default()
        };
        if point == At::Release(Point::MarkerFileSynced) {
            let proof = preserve(&f, &mut Observer::default()).unwrap();
            assert!(finish(&f, &proof, &mut observer).is_err());
        } else {
            assert!(preserve(&f, &mut observer).is_err());
        }
        assert_eq!(observer.seen.last(), Some(&point));
        assert_eq!(
            (tree(&source), tree(&target)),
            receive.try_recv().unwrap(),
            "{point:?}"
        );
        assert_eq!(query(&f).phase(), InstallerViewPhase::Blocked);
    }
}

fn preserve(f: &Fixture, observer: &mut Observer) -> Result<CancellationReleaseReceipt> {
    let (grant, _control) = f.grant();
    preserve_with_observer(grant, &f.install(), observer)
}

fn finish(f: &Fixture, proof: &CancellationReleaseReceipt, observer: &mut Observer) -> Result<()> {
    let (auth, _control) = crate::authorize_cancellation_release(
        proof,
        &f.source,
        confirmation(),
        Duration::from_secs(300),
    )
    .unwrap();
    let mut qualifier = Qualifier {
        available: true,
        ..Qualifier::default()
    };
    let released = finish_with_observer(auth, &f.install(), &f.target, observer, &mut qualifier)?;
    assert_eq!(&released, proof);
    assert_eq!(qualifier.calls, 8);
    Ok(())
}

fn query(f: &Fixture) -> InstallerViewSnapshot {
    let before = tree(&f.path);
    let view = crate::inspect_installer_view_with_recovery(
        &f.path,
        f.owner(),
        InstallerProductSituation::OlderReleaseInstalled,
    );
    assert_eq!(tree(&f.path), before);
    assert_eq!(view.primary_action(), InstallerAction::Refresh);
    assert_eq!(view.secondary_action(), InstallerAction::None);
    view
}

fn verify_observation(f: &Fixture, proof: &CancellationReleaseReceipt) -> bool {
    let install = f.install();
    let _outer = install.acquire_guard().unwrap();
    let release = CancellationReleaseStore::open_existing(
        VerifiedDataRoot::verify(&f.path, f.owner()).unwrap(),
    )
    .unwrap();
    let inner = release.acquire_guard().unwrap();
    let before = tree(&f.path);
    let result = release.verify_cancellation_observation(&inner, proof, &MacOsPreparationHasher);
    assert_eq!(tree(&f.path), before);
    result.is_ok()
}

fn replace_same_bytes(path: &Path, saved: &Path) {
    fs::rename(path, saved).unwrap();
    put(path, &fs::read(saved).unwrap());
}

#[test]
fn observation_requires_published_index_and_active_marker() {
    let f = Fixture::reserved_bytes(true);
    let proof = preserve(&f, &mut Observer::default()).unwrap();
    assert!(verify_observation(&f, &proof));
    let index = f.path.join(HISTORY).join(INDEX);
    let saved = f.path.join("saved-index");
    fs::rename(&index, &saved).unwrap();
    assert_eq!(
        f.observe().phase(),
        MaintenancePhase::CancellationPreserving
    );
    assert!(!verify_observation(&f, &proof));
    fs::rename(&saved, &index).unwrap();
    assert!(verify_observation(&f, &proof));
    finish(&f, &proof, &mut Observer::default()).unwrap();
    assert!(!verify_observation(&f, &proof));
}

#[test]
fn current_outer_must_keep_the_compatible_or_original_inode() {
    for new_outer in [true, false] {
        let f = Fixture::reserved_bytes(new_outer);
        let proof = preserve(&f, &mut Observer::default()).unwrap();
        assert_eq!(proof.archive().outer().new_bytes().is_some(), new_outer);
        finish(&f, &proof, &mut Observer::default()).unwrap();
        // Historical queries must not bind normal later use to the old DB hash.
        fs::write(f.path.join("userdb.sqlite3"), b"changed synthetic bytes").unwrap();
        assert_eq!(query(&f).phase(), InstallerViewPhase::CancellationCompleted);
        let outer = f.path.join(ACTIVE_OUTER);
        replace_same_bytes(&outer, &f.path.join("saved-outer"));
        assert_eq!(query(&f).phase(), InstallerViewPhase::Blocked);
        assert!(inspect_maintenance(&f.path, f.owner(), &MacOsPreparationHasher).is_err());
        fs::rename(&outer, f.path.join("replacement")).unwrap();
        assert_eq!(query(&f).phase(), InstallerViewPhase::Blocked);
        fs::rename(f.path.join("saved-outer"), &outer).unwrap();
        assert_eq!(query(&f).phase(), InstallerViewPhase::CancellationCompleted);
    }
}

#[test]
fn release_rejects_early_marker_move_even_when_original_inode_is_preserved() {
    let f = Fixture::reserved_bytes(true);
    let proof = preserve(&f, &mut Observer::default()).unwrap();
    let marker = f.path.join(STATE).join(MARKER);
    let archived = f.path.join(HISTORY).join(NEW).join(MARKER);
    let mut observer = Observer {
        mutation: Some((
            ExecutionCheckpoint::Release(Point::SourceVerified),
            Box::new(move || fs::rename(marker, archived).unwrap()),
        )),
        ..Observer::default()
    };
    assert!(finish(&f, &proof, &mut observer).is_err());
    assert!(observer.mutation.is_none());
    assert!(!observer
        .seen
        .contains(&ExecutionCheckpoint::Release(Point::BeforeMarkerMove)));
    assert!(f.path.join(HISTORY).join(NEW).join(MARKER).is_file());
}

#[test]
fn interrupted_release_preserves_the_actual_position_and_rechecks_all_eight_points() {
    for (point, moved) in [
        (Point::MarkerFileSynced, false),
        (Point::MarkerMoved, true),
        (Point::MarkerTargetSynced, true),
        (Point::MarkerSourceSynced, true),
        (Point::Released, true),
    ] {
        let f = Fixture::reserved_bytes(true);
        let proof = preserve(&f, &mut Observer::default()).unwrap();
        let source = f.path.join(STATE).join(MARKER);
        let target = f.path.join(HISTORY).join(NEW).join(MARKER);
        let original = fs::metadata(&source).unwrap().ino();
        let mut stop = Observer {
            fail: Some(ExecutionCheckpoint::Release(point)),
            ..Observer::default()
        };
        assert_eq!(
            finish(&f, &proof, &mut stop),
            Err(CancellationExecutionError::NativeObservation)
        );
        assert_eq!(stop.seen.last(), Some(&ExecutionCheckpoint::Release(point)));
        assert_eq!((source.exists(), target.exists()), (!moved, moved));
        assert_eq!(
            fs::metadata(if moved { &target } else { &source })
                .unwrap()
                .ino(),
            original
        );
        let expected = if moved {
            // ABI value 12 describes only the archived location.
            InstallerViewPhase::CancellationCompleted
        } else {
            InstallerViewPhase::CancellationAwaitingQualification
        };
        assert_eq!(query(&f).phase(), expected);
        assert!(crate::inspect_source_preparation(&f.install(), &f.target)
            .unwrap()
            .is_none());
        assert_eq!(verify_observation(&f, &proof), !moved);
        let before = tree(&f.path.join(HISTORY));
        finish(&f, &proof, &mut Observer::default()).unwrap();
        assert_eq!(fs::metadata(&target).unwrap().ino(), original);
        if moved {
            assert_eq!(tree(&f.path.join(HISTORY)), before);
        }
    }
}

#[test]
fn preservation_does_not_publish_an_index_after_archive_reversal() {
    let f = Fixture::reserved_bytes(true);
    let history = f.path.join(HISTORY);
    let name = "cancellation-archive.json";
    let archived = history.join(NEW).join(name);
    let active = f.path.join(STATE).join(name);
    let mut observer = Observer {
        mutation: Some((
            ExecutionCheckpoint::Release(Point::ArchiveMoved),
            Box::new(move || fs::rename(archived, active).unwrap()),
        )),
        ..Observer::default()
    };
    assert_eq!(
        preserve(&f, &mut observer),
        Err(CancellationExecutionError::Preparation(
            SourcePreparationError::EvidenceChanged
        ))
    );
    assert!(observer.mutation.is_none());
    assert!(!history.join(INDEX).exists());
    assert!(f.path.join(STATE).join(MARKER).is_file());
    assert!(f.path.join(STATE).join(name).is_file());
    let proof = preserve(&f, &mut Observer::default()).unwrap();
    assert!(verify_observation(&f, &proof));
}

#[test]
fn preservation_cannot_return_ready_after_its_request_moves() {
    let f = Fixture::reserved_bytes(false);
    let marker = f.path.join(STATE).join(MARKER);
    let archived = f.path.join(HISTORY).join(NEW).join(MARKER);
    let mut observer = Observer {
        mutation: Some((
            ExecutionCheckpoint::Release(Point::Ready),
            Box::new(move || fs::rename(marker, archived).unwrap()),
        )),
        ..Observer::default()
    };
    assert_eq!(
        preserve(&f, &mut observer),
        Err(CancellationExecutionError::Preparation(
            SourcePreparationError::EvidenceChanged
        ))
    );
    assert!(observer.mutation.is_none());
    assert!(f.path.join(HISTORY).join(NEW).join(MARKER).is_file());
}

#[test]
fn release_stops_on_returned_marker_or_changed_index_after_the_move() {
    for return_marker in [true, false] {
        let f = Fixture::reserved_bytes(true);
        let proof = preserve(&f, &mut Observer::default()).unwrap();
        let base = f.path.clone();
        let mut observer = Observer {
            mutation: Some((
                ExecutionCheckpoint::Release(Point::MarkerTargetSynced),
                Box::new(move || {
                    let history = base.join(HISTORY);
                    if return_marker {
                        fs::rename(
                            history.join(NEW).join(MARKER),
                            base.join(STATE).join(MARKER),
                        )
                        .unwrap();
                    } else {
                        replace_same_bytes(&history.join(INDEX), &base.join("saved-index"));
                    }
                }),
            )),
            ..Observer::default()
        };
        assert_eq!(
            finish(&f, &proof, &mut observer),
            Err(CancellationExecutionError::Preparation(
                SourcePreparationError::EvidenceChanged
            ))
        );
        assert!(observer.mutation.is_none());
        assert!(!observer
            .seen
            .contains(&ExecutionCheckpoint::Release(Point::MarkerSourceSynced)));
        assert_eq!(f.path.join(STATE).join(MARKER).exists(), return_marker);
        assert_eq!(
            f.path.join(HISTORY).join(NEW).join(MARKER).exists(),
            !return_marker
        );
    }
}
