use super::*;

#[test]
fn signature_rejection_and_identity_drift_never_reach_receipt_evidence() {
    let fixture = Fixture::new("0.1.0", "35", "target");
    let rejected = Arc::new(SignatureState::default());
    rejected.reject.store(true, Ordering::SeqCst);
    assert_eq!(
        fixture
            .adapter(rejected, Arc::new(CopyState::default()))
            .expect_err("signature rejected")
            .code(),
        MacOsInstallAdapterErrorCode::SignatureRejected
    );

    let state = Arc::new(SignatureState::default());
    let adapter = fixture
        .adapter(state.clone(), Arc::new(CopyState::default()))
        .expect("adapter");
    state.drift.store(true, Ordering::SeqCst);
    assert_eq!(
        adapter
            .revalidate_target_product()
            .expect_err("signature drift")
            .code(),
        MacOsInstallAdapterErrorCode::ProductChanged
    );
}

#[test]
fn partial_or_replaced_staging_is_preserved_and_not_overwritten() {
    let (fixture, receipt_store) = Fixture::first_install();
    let signature = Arc::new(SignatureState::default());
    let copy = Arc::new(CopyState::default());
    copy.fail_after_root.store(true, Ordering::SeqCst);
    let adapter = fixture.adapter(signature, copy.clone()).expect("adapter");
    let guard = receipt_store.acquire_guard().expect("guard");
    let mut receipt = first_install_receipt(&adapter, &receipt_store);
    receipt_store
        .persist(&guard, &receipt)
        .expect("prepared receipt");
    receipt.advance(InstallState::Quiesced).expect("quiesced");
    receipt_store
        .persist(&guard, &receipt)
        .expect("quiesced receipt");
    let manager = adapter
        .open_program_store(&receipt_store, &guard, ProgramComponent::Manager, &receipt)
        .expect("Manager store");
    assert_eq!(
        adapter
            .prepare_and_record_staged(&receipt_store, &guard, &manager, &mut receipt)
            .expect_err("partial copy")
            .code(),
        MacOsInstallAdapterErrorCode::CopyFailed
    );
    copy.fail_after_root.store(false, Ordering::SeqCst);
    assert_eq!(
        adapter
            .prepare_and_record_staged(&receipt_store, &guard, &manager, &mut receipt)
            .expect_err("preserved partial staging")
            .code(),
        MacOsInstallAdapterErrorCode::ProductChanged
    );
    assert_eq!(copy.calls.load(Ordering::SeqCst), 1);
}

#[test]
fn staged_quarantine_rejection_preserves_verified_staging_for_retry() {
    let (fixture, receipt_store) = Fixture::first_install();
    let signature = Arc::new(SignatureState::default());
    let copy = Arc::new(CopyState::default());
    copy.reject_staged_metadata.store(true, Ordering::SeqCst);
    let adapter = fixture
        .adapter(signature, copy.clone())
        .expect("install adapter");
    let guard = receipt_store.acquire_guard().expect("guard");
    let mut receipt = first_install_receipt(&adapter, &receipt_store);
    receipt_store
        .persist(&guard, &receipt)
        .expect("prepared receipt");
    receipt.advance(InstallState::Quiesced).expect("quiesced");
    receipt_store
        .persist(&guard, &receipt)
        .expect("quiesced receipt");
    let manager = adapter
        .open_program_store(&receipt_store, &guard, ProgramComponent::Manager, &receipt)
        .expect("Manager store");

    assert_eq!(
        adapter
            .prepare_and_record_staged(&receipt_store, &guard, &manager, &mut receipt)
            .expect_err("staged quarantine")
            .code(),
        MacOsInstallAdapterErrorCode::StagedQuarantineRejected
    );
    assert!(manager.staged_bundle_path().is_dir());
    assert_eq!(copy.calls.load(Ordering::SeqCst), 1);
    assert_eq!(copy.metadata_verification_calls.load(Ordering::SeqCst), 1);

    copy.reject_staged_metadata.store(false, Ordering::SeqCst);
    adapter
        .prepare_and_record_staged(&receipt_store, &guard, &manager, &mut receipt)
        .expect("retry verified staging");
    assert_eq!(copy.calls.load(Ordering::SeqCst), 1);
    assert_eq!(copy.metadata_verification_calls.load(Ordering::SeqCst), 2);
}

#[cfg(target_os = "macos")]
#[test]
fn ditto_excludes_quarantine_from_read_only_files_without_following_symlinks() {
    let fixture = Fixture::new("0.1.0", "35", "target");
    let downloaded_container = fixture.container.join("downloaded-container");
    let source = downloaded_container.join("payload-source.app");
    let staged = fixture.container.join("verified-staged.app");
    let child = source.join("Contents/child");
    let external = fixture.container.join("external-target");
    create_directory(&downloaded_container, 0o755);
    create_directory(&source, 0o755);
    create_directory(&source.join("Contents"), 0o755);
    fs::write(&child, b"staged child\n").expect("staged child");
    fs::write(&external, b"external target\n").expect("external target");
    symlink(&external, source.join("Contents/external-link")).expect("external symlink");
    write_test_xattr(
        &downloaded_container,
        "com.apple.quarantine",
        "container-quarantine",
    );
    write_test_xattr(&child, "org.radishlex.test", "keep");
    write_test_xattr(&external, "com.apple.quarantine", "external-quarantine");
    fs::set_permissions(&child, fs::Permissions::from_mode(0o444)).expect("read-only child");

    DittoBundleCopier
        .copy_bundle(&source, &staged)
        .expect("copy without quarantine");
    DittoBundleCopier
        .verify_staged_bundle_metadata(&staged)
        .expect("verify staged metadata");

    let staged_child = staged.join("Contents/child");
    assert!(!test_xattr_exists(&staged, "com.apple.quarantine"));
    assert!(!test_xattr_exists(&staged_child, "com.apple.quarantine"));
    assert!(test_xattr_exists(&staged_child, "org.radishlex.test"));
    assert!(test_xattr_exists(&external, "com.apple.quarantine"));
    assert!(test_xattr_exists(
        &downloaded_container,
        "com.apple.quarantine"
    ));
    assert_eq!(
        fs::metadata(&staged_child)
            .expect("staged child metadata")
            .permissions()
            .mode()
            & 0o7777,
        0o444
    );
}

#[cfg(target_os = "macos")]
#[test]
fn staged_metadata_audit_rejects_any_residual_quarantine() {
    let fixture = Fixture::new("0.1.0", "35", "target");
    let staged = fixture.container.join("quarantined-staged.app");
    create_directory(&staged, 0o755);
    write_test_xattr(&staged, "com.apple.quarantine", "residual");

    assert_eq!(
        DittoBundleCopier
            .verify_staged_bundle_metadata(&staged)
            .expect_err("residual quarantine")
            .code(),
        MacOsInstallAdapterErrorCode::StagedQuarantineRejected
    );
}

#[test]
fn home_alias_permissions_and_bundle_hardlinks_are_rejected() {
    let fixture = Fixture::new("0.1.0", "35", "target");
    let alias = fixture.container.join("home-alias");
    symlink(&fixture.home, &alias).expect("home alias");
    assert_eq!(
        MacOsProductInstallAdapter::load_with_services(
            &fixture.payload,
            &alias,
            fixture.owner_id,
            Box::new(FakeSignatureVerifier {
                state: Arc::new(SignatureState::default())
            }),
            Box::new(FakeBundleCopier {
                state: Arc::new(CopyState::default())
            }),
        )
        .expect_err("home alias")
        .code(),
        MacOsInstallAdapterErrorCode::UnsafeUserHome
    );

    fs::set_permissions(
        fixture.home.join("Applications"),
        fs::Permissions::from_mode(0o777),
    )
    .expect("unsafe target permissions");
    assert_eq!(
        fixture
            .adapter(
                Arc::new(SignatureState::default()),
                Arc::new(CopyState::default())
            )
            .expect_err("unsafe target")
            .code(),
        MacOsInstallAdapterErrorCode::UnsafeTarget
    );

    let hardlink_fixture = Fixture::new("0.1.0", "35", "target");
    let info = hardlink_fixture
        .payload
        .join("Product/Components/radishlex_manager.app/Contents/Info.plist");
    fs::hard_link(&info, hardlink_fixture.container.join("external-link")).expect("hardlink");
    assert_eq!(
        hardlink_fixture
            .adapter(
                Arc::new(SignatureState::default()),
                Arc::new(CopyState::default())
            )
            .expect_err("hardlinked bundle file")
            .code(),
        MacOsInstallAdapterErrorCode::ProductChanged
    );
}

#[test]
fn first_install_refuses_prior_roots_and_program_transactions() {
    let fixture = Fixture::new("0.1.0", "35", "target");
    let home = &fixture.home;
    let available = || {
        MacOsProductInstallAdapter::first_install_targets_are_absent(home, fixture.owner_id)
            == Ok(true)
    };
    let accepted_existing_root = available();
    fs::rename(fixture.data_root(), fixture.container.join("retained")).unwrap();
    assert!(available());
    let mut accepted = vec![accepted_existing_root];
    for (index, parent) in [MANAGER_PARENT, INPUT_METHOD_PARENT].iter().enumerate() {
        let pending = home
            .join(parent)
            .join(".radishlex-install-aabbccddeeff00112233445566778899");
        create_directory(&pending, 0o700);
        accepted.push(available());
        fs::rename(pending, fixture.container.join(format!("saved-{index}"))).unwrap();
    }
    assert_eq!(accepted, [false; 3]);
}

#[test]
fn first_install_layout_provisioning_creates_only_absent_fixed_directories() {
    let container = fs::canonicalize(std::env::temp_dir())
        .expect("temp directory")
        .join(format!(
            "radishlex-install-layout-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    create_directory(&container, 0o700);
    let owner_id = fs::metadata(&container).expect("owner").uid();
    let home = container.join("home");
    create_directory(&home, 0o700);
    create_directory(&home.join("Library"), 0o700);
    create_directory(&home.join("Library/Application Support"), 0o700);

    assert!(
        MacOsProductInstallAdapter::first_install_targets_are_absent(&home, owner_id)
            .expect("read-only target inspection")
    );
    let store = prepare_user_layout(&home, owner_id).expect("prepare fixed layout");
    store.verify_first_publication().unwrap();
    for path in [
        home.join("Applications"),
        home.join("Library/Input Methods"),
        home.join(DATA_ROOT),
    ] {
        let metadata = fs::symlink_metadata(path).expect("prepared directory");
        assert!(metadata.is_dir());
        assert_eq!(metadata.permissions().mode() & 0o7777, 0o700);
    }

    let existing = fs::metadata(home.join(DATA_ROOT)).unwrap().ino();
    assert_eq!(
        prepare_user_layout(&home, owner_id).err().unwrap().code(),
        MacOsInstallAdapterErrorCode::UnsafeTarget
    );
    assert_eq!(fs::metadata(home.join(DATA_ROOT)).unwrap().ino(), existing);
    store.verify_first_publication().unwrap();
    fs::set_permissions(home.join(DATA_ROOT), fs::Permissions::from_mode(0o755))
        .expect("make existing root unsafe");
    assert_eq!(
        prepare_user_layout(&home, owner_id)
            .err()
            .expect("existing data root must not be chmodded")
            .code(),
        MacOsInstallAdapterErrorCode::UnsafeTarget
    );
    assert_eq!(
        fs::metadata(home.join(DATA_ROOT))
            .expect("root metadata")
            .permissions()
            .mode()
            & 0o7777,
        0o755
    );
    let _ = fs::remove_dir_all(container);
}
