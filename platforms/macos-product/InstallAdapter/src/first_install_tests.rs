use super::*;

#[path = "maintenance_tests.rs"]
mod maintenance;

fn prepare(f: &Fixture) -> Result<MacOsProductInstallAdapter, MacOsInstallAdapterError> {
    MacOsProductInstallAdapter::prepare_first_install_with_services(
        &f.payload,
        &f.home,
        f.owner_id,
        Box::new(FakeSignatureVerifier {
            state: Arc::default(),
        }),
        Box::new(FakeBundleCopier {
            state: Arc::default(),
        }),
    )
}

fn fresh(f: &Fixture) -> (MacOsProductInstallAdapter, InstallReceiptStore) {
    fs::rename(f.data_root(), f.container.join("retained-root")).unwrap();
    let mut adapter = prepare(f).unwrap();
    let store = adapter.open_install_store().unwrap();
    (adapter, store)
}

fn reload(f: &Fixture) -> MacOsProductInstallAdapter {
    f.adapter(Arc::default(), Arc::default()).unwrap()
}

#[test]
fn only_the_current_exclusive_creator_may_start_without_a_receipt() {
    let f = Fixture::new("0.1.0", "35", "target");
    let mut loaded = reload(&f);
    assert!(loaded.open_install_store().is_err());
    assert!(prepare(&f).is_err());
    assert!(fs::read_dir(f.data_root()).unwrap().next().is_none());

    let (mut creator, store) = fresh(&f);
    let guard = store.acquire_guard().unwrap();
    let plan = first_install_receipt(&creator, &store);
    creator
        .verify_first_install_material(&store, None, Some(&plan))
        .unwrap();
    assert!(reload(&f)
        .verify_first_install_material(&store, None, Some(&plan))
        .is_err());
    assert!(prepare(&f).is_err());
    assert!(store.load_guarded(&guard).unwrap().is_none());
    drop(guard);

    let state = f.data_root().join(".radishlex-install-v1");
    fs::rename(&state, f.container.join("saved-state")).unwrap();
    assert!(creator.open_install_store().is_err());
    assert!(!state.exists());
    create_directory(&state, 0o700);
    let replacement = reload(&f).open_install_store().unwrap();
    assert!(creator.open_install_store().is_err());
    assert!(creator
        .verify_first_install_material(&replacement, None, Some(&plan))
        .is_err());
    assert!(fs::read_dir(state).unwrap().next().is_none());
}

#[test]
fn first_install_creation_and_guarded_recheck_refuse_occupied_slots() {
    for (parent, component) in [
        (MANAGER_PARENT, ProgramComponent::Manager),
        (INPUT_METHOD_PARENT, ProgramComponent::InputMethod),
    ] {
        let f = Fixture::new("0.1.0", "35", "target");
        let target = reload(&f).layout.target_path(component);
        fs::rename(f.data_root(), f.container.join("first-root")).unwrap();
        symlink("absent-target", &target).unwrap();
        assert!(prepare(&f).is_err());
        assert!(!f.data_root().exists());
        assert!(fs::symlink_metadata(&target).unwrap().is_symlink());
        fs::rename(&target, f.container.join("saved-link")).unwrap();

        let parent = f.home.join(parent);
        let residual = parent.join(".RADISHLEX-INSTALL-broken");
        fs::write(&residual, b"reserved").unwrap();
        assert!(prepare(&f).is_err());
        assert!(!f.data_root().exists());
        fs::rename(residual, f.container.join("held")).unwrap();
        fs::write(parent.join("unrelated"), b"ignored").unwrap();
        let mut creator = prepare(&f).unwrap();
        let store = creator.open_install_store().unwrap();
        let guard = store.acquire_guard().unwrap();
        let check = || creator.verify_first_install_material(&store, None, None);
        check().unwrap();
        create_directory(&target, 0o755);
        assert!(check().is_err());
        fs::rename(&target, f.container.join("saved-app")).unwrap();
        let pending = parent.join(".radishlex-install-残留");
        fs::write(&pending, b"preserved").unwrap();
        assert!(check().is_err());
        assert_eq!(fs::read(&pending).unwrap(), b"preserved");
        assert!(store.load_guarded(&guard).unwrap().is_none());
    }
}

fn transactions(
    adapter: &MacOsProductInstallAdapter,
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    receipt: &InstallReceipt,
) -> [ProgramSwitchStore; 2] {
    [ProgramComponent::Manager, ProgramComponent::InputMethod].map(|c| {
        adapter
            .open_program_store(store, guard, c, receipt)
            .unwrap()
    })
}

#[test]
fn first_install_recovers_only_the_exact_staged_or_committing_objects() {
    let f = Fixture::new("0.1.0", "35", "target");
    let (creator, store) = fresh(&f);
    let guard = store.acquire_guard().unwrap();
    let mut receipt = first_install_receipt(&creator, &store);
    creator
        .verify_first_install_material(&store, None, Some(&receipt))
        .unwrap();
    store.persist(&guard, &receipt).unwrap();
    let adapter = reload(&f);
    let check = |r: &InstallReceipt| adapter.verify_first_install_material(&store, Some(r), None);
    check(&receipt).unwrap();
    let premature = f
        .home
        .join(MANAGER_PARENT)
        .join(format!(".radishlex-install-{}", receipt.operation_id()));
    create_directory(&premature, 0o700);
    assert!(check(&receipt).is_err());
    fs::rename(premature, f.container.join("premature")).unwrap();
    receipt.advance(InstallState::Quiesced).unwrap();
    store.persist(&guard, &receipt).unwrap();
    check(&receipt).unwrap();
    let [manager, imk] = transactions(&adapter, &store, &guard, &receipt);
    check(&receipt).unwrap();
    let stray = f
        .home
        .join(INPUT_METHOD_PARENT)
        .join(".radishlex-install-unrelated");
    create_directory(&stray, 0o700);
    assert!(check(&receipt).is_err());
    fs::rename(stray, f.container.join("stray")).unwrap();
    copy_tree(
        adapter.payload.bundle_path(ProgramComponent::Manager),
        manager.staged_bundle_path(),
    )
    .unwrap();
    check(&receipt).unwrap();
    for program in [&manager, &imk] {
        adapter
            .prepare_and_record_staged(&store, &guard, program, &mut receipt)
            .unwrap();
        check(&receipt).unwrap();
    }
    finish_target_staging(&store, &guard, &manager, &imk, &mut receipt).unwrap();
    check(&receipt).unwrap();

    // InputMethod cannot have moved before Manager.
    fs::rename(imk.staged_bundle_path(), imk.target_path()).unwrap();
    assert!(check(&receipt).is_err());
    fs::rename(imk.target_path(), imk.staged_bundle_path()).unwrap();
    for (index, program) in [&manager, &imk].into_iter().enumerate() {
        fs::rename(program.staged_bundle_path(), program.target_path()).unwrap();
        check(&receipt).unwrap();
        copy_tree(program.target_path(), program.staged_bundle_path()).unwrap();
        assert!(check(&receipt).is_err());
        fs::rename(
            program.staged_bundle_path(),
            f.container.join(format!("duplicate-{index}")),
        )
        .unwrap();
        commit_program_target(&store, &guard, program, &mut receipt).unwrap();
        check(&receipt).unwrap();
    }
    let saved = f.container.join("original-manager");
    fs::rename(manager.target_path(), &saved).unwrap();
    copy_tree(&saved, manager.target_path()).unwrap();
    assert!(check(&receipt).is_err());
    assert_eq!(store.load_guarded(&guard).unwrap().unwrap(), receipt);
    fs::rename(
        manager.target_path(),
        f.container.join("unexpected-manager"),
    )
    .unwrap();
    fs::rename(&saved, manager.target_path()).unwrap();

    receipt
        .require_rollback(InstallFailureCode::TargetValidationFailed)
        .unwrap();
    store.persist(&guard, &receipt).unwrap();
    assert!(check(&receipt).is_err());
    for program in [&manager, &imk] {
        restore_program_source(&store, &guard, program, &receipt).unwrap();
    }
    finish_program_restore(&store, &guard, &manager, &imk, &mut receipt).unwrap();
    assert!(check(&receipt).is_err());
    receipt.mark_rolled_back().unwrap();
    store.persist(&guard, &receipt).unwrap();
    check(&receipt).unwrap();
    let retry = InstallReceipt::new(
        "11112222333344445555666677778888",
        Some(receipt.operation_id().to_owned()),
        InstallOperationKind::FirstInstall,
        store.root_identity().clone(),
        None,
        receipt.target_product().cloned(),
    )
    .unwrap();
    assert!(retry.can_replace(&receipt));
    adapter
        .verify_first_install_material(&store, Some(&receipt), Some(&retry))
        .unwrap();
    fs::rename(imk.staged_bundle_path(), imk.target_path()).unwrap();
    assert!(check(&receipt).is_err());
}

fn installed_pair(
    f: &Fixture,
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
) -> InstallReceipt {
    let mut adapter = reload(f);
    let mut receipt = first_install_receipt(&adapter, store);
    store.persist(guard, &receipt).unwrap();
    receipt.advance(InstallState::Quiesced).unwrap();
    store.persist(guard, &receipt).unwrap();
    let [manager, imk] = transactions(&adapter, store, guard, &receipt);
    for program in [&manager, &imk] {
        adapter
            .prepare_and_record_staged(store, guard, program, &mut receipt)
            .unwrap();
    }
    finish_target_staging(store, guard, &manager, &imk, &mut receipt).unwrap();
    for program in [&manager, &imk] {
        commit_program_target(store, guard, program, &mut receipt).unwrap();
    }
    radishlex_ime_product_install::resume_install_finalization(
        store,
        guard,
        &mut receipt,
        &manager,
        &imk,
        &mut adapter,
    )
    .unwrap();
    receipt
}

#[test]
fn reinstall_checks_both_retained_backups_the_carrier_and_the_new_operation_slots() {
    use radishlex_ime_product_install::{commit_program_removal, resume_install_finalization};
    let f = Fixture::new("0.1.0", "35", "target");
    let (creator, store) = fresh(&f);
    let guard = store.acquire_guard().unwrap();
    creator
        .verify_first_install_material(&store, None, None)
        .unwrap();
    let installed = installed_pair(&f, &store, &guard);
    let marker = f.data_root().join("synthetic-retained");
    fs::write(&marker, b"opaque").unwrap();
    let marker_inode = fs::metadata(&marker).unwrap().ino();
    let mut adapter = reload(&f);
    let mut removed = InstallReceipt::new(
        "11112222333344445555666677778888",
        Some(installed.operation_id().to_owned()),
        InstallOperationKind::RemovePrograms,
        store.root_identity().clone(),
        installed.installed_product().cloned(),
        None,
    )
    .unwrap();
    store.persist(&guard, &removed).unwrap();
    removed.advance(InstallState::Quiesced).unwrap();
    store.persist(&guard, &removed).unwrap();
    let [manager, imk] = transactions(&adapter, &store, &guard, &removed);
    for program in [&manager, &imk] {
        adapter
            .verify_and_record_source(&store, &guard, program, &mut removed)
            .unwrap();
        preserve_program_source(&store, &guard, program, &mut removed).unwrap();
    }
    finish_source_preservation(&store, &guard, &manager, &imk, &mut removed).unwrap();
    for program in [&manager, &imk] {
        commit_program_removal(&store, &guard, program, &mut removed).unwrap();
    }
    assert!(adapter
        .verify_first_install_material(&store, Some(&removed), None)
        .is_err());
    resume_install_finalization(&store, &guard, &mut removed, &manager, &imk, &mut adapter)
        .unwrap();
    let plan = |id: &str| {
        InstallReceipt::new(
            id,
            Some(removed.operation_id().to_owned()),
            InstallOperationKind::FirstInstall,
            store.root_identity().clone(),
            None,
            Some(adapter.target_product().clone()),
        )
        .unwrap()
    };
    let next = plan("9999aaaabbbbccccddddeeeeffff0000");
    let check = || adapter.verify_first_install_material(&store, Some(&removed), Some(&next));
    check().unwrap();
    // Older operation folders are retained. They cannot be reused for the new installation.
    assert!(adapter
        .verify_first_install_material(
            &store,
            Some(&removed),
            Some(&plan(installed.operation_id()))
        )
        .is_err());
    for (index, program) in [&manager, &imk].into_iter().enumerate() {
        let saved = f.container.join(format!("saved-{index}"));
        let backup = program.source_backup_bundle_path();
        fs::rename(backup, &saved).unwrap();
        assert!(check().is_err());
        copy_tree(&saved, backup).unwrap();
        assert!(check().is_err());
        fs::rename(backup, f.container.join(format!("duplicate-{index}"))).unwrap();
        fs::rename(&saved, backup).unwrap();
        check().unwrap();
        let extra = backup.join("altered");
        fs::write(&extra, b"synthetic change").unwrap();
        assert!(check().is_err());
        fs::rename(extra, f.container.join(format!("change-{index}"))).unwrap();
        for (kind, slot) in [
            ("staged", program.staged_bundle_path()),
            ("installed", program.target_path()),
        ] {
            create_directory(slot, 0o755);
            assert!(check().is_err());
            fs::rename(slot, f.container.join(format!("{kind}-{index}"))).unwrap();
        }
        let collision = program
            .target_path()
            .parent()
            .unwrap()
            .join(format!(".radishlex-install-{}", next.operation_id()));
        create_directory(&collision, 0o700);
        assert!(check().is_err());
        fs::rename(collision, f.container.join(format!("collision-{index}"))).unwrap();
    }
    for (index, (version, build)) in [("0.1.0", "35"), ("0.2.0", "36"), ("0.0.9", "34")]
        .into_iter()
        .enumerate()
    {
        let alternate = f.container.join(format!("alternate-{index}"));
        build_payload(&alternate, version, build, "other");
        let foreign = MacOsProductInstallAdapter::load_with_services(
            &alternate,
            &f.home,
            f.owner_id,
            Box::new(FakeSignatureVerifier {
                state: Arc::default(),
            }),
            Box::new(FakeBundleCopier {
                state: Arc::default(),
            }),
        )
        .unwrap();
        assert!(foreign
            .verify_first_install_material(&store, Some(&removed), None)
            .is_err());
    }
    assert_eq!(store.load_guarded(&guard).unwrap().as_ref(), Some(&removed));
    check().unwrap();
    store.persist(&guard, &next).unwrap();
    reload(&f)
        .verify_first_install_material(&store, Some(&next), None)
        .unwrap();
    assert_eq!(fs::metadata(&marker).unwrap().ino(), marker_inode);
    assert_eq!(fs::read(marker).unwrap(), b"opaque");
}
