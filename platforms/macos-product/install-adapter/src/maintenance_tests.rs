use super::*;
use radishlex_ime_product_install::{
    commit_program_removal, commit_program_target_with_faults, preserve_program_source_with_faults,
    resume_install_finalization,
    InstallOperationKind::{RemovePrograms, Repair},
    ProgramSwitchBoundary, ProgramSwitchFaultInjector, ProgramSwitchFaultPoint,
};

struct StopAt(ProgramSwitchBoundary);

impl ProgramSwitchFaultInjector for StopAt {
    fn should_fail(&mut self, point: ProgramSwitchFaultPoint) -> bool {
        point.boundary() == self.0
    }
}

struct Case {
    guard: InstallProcessGuard,
    store: InstallReceiptStore,
    adapter: MacOsProductInstallAdapter,
    installed: InstallReceipt,
    receipt: InstallReceipt,
    f: Fixture,
}

impl Case {
    fn new(kind: InstallOperationKind) -> Self {
        let f = Fixture::new("0.1.0", "35", "target");
        let (creator, store) = fresh(&f);
        let guard = store.acquire_guard().unwrap();
        creator
            .verify_first_install_material(&store, None, None)
            .unwrap();
        let installed = installed_pair(&f, &store, &guard);
        fs::write(f.data_root().join("retained-data"), b"opaque").unwrap();
        let adapter = reload(&f);
        let receipt = InstallReceipt::new(
            "11112222333344445555666677778888",
            Some(installed.operation_id().to_owned()),
            kind,
            store.root_identity().clone(),
            installed.installed_product().cloned(),
            (kind == Repair).then(|| adapter.target_product().clone()),
        )
        .unwrap();
        for planned in [None, Some(&receipt)] {
            adapter
                .verify_maintenance_material(&store, &installed, planned)
                .unwrap();
        }
        Self {
            guard,
            store,
            adapter,
            installed,
            receipt,
            f,
        }
    }

    fn check(&self) {
        let loaded = self.store.load_guarded(&self.guard).unwrap().unwrap();
        assert_eq!(loaded, self.receipt);
        reload(&self.f)
            .verify_maintenance_material(&self.store, &loaded, None)
            .unwrap();
    }

    fn reject(&self) {
        let before = snapshot(&self.f.home);
        assert!(self
            .adapter
            .verify_maintenance_material(&self.store, &self.receipt, None)
            .is_err());
        assert_eq!(snapshot(&self.f.home), before);
    }

    fn start(&mut self) -> [ProgramSwitchStore; 2] {
        self.store.persist(&self.guard, &self.receipt).unwrap();
        self.check();
        self.receipt.advance(InstallState::Quiesced).unwrap();
        self.store.persist(&self.guard, &self.receipt).unwrap();
        self.check();
        let programs = transactions(&self.adapter, &self.store, &self.guard, &self.receipt);
        self.check();
        programs
    }

    fn ready(&mut self) -> [ProgramSwitchStore; 2] {
        let programs = self.start();
        let repair = self.receipt.operation_kind() == Repair;
        for program in &programs {
            self.adapter
                .verify_and_record_source(&self.store, &self.guard, program, &mut self.receipt)
                .unwrap();
            self.check();
            if repair {
                self.adapter
                    .prepare_and_record_staged(&self.store, &self.guard, program, &mut self.receipt)
                    .unwrap();
                self.check();
            }
        }
        if repair {
            finish_target_staging(
                &self.store,
                &self.guard,
                &programs[0],
                &programs[1],
                &mut self.receipt,
            )
            .unwrap();
            self.check();
        }
        programs
    }
}

fn snapshot(path: &Path) -> Vec<(PathBuf, u64, u32, Vec<u8>)> {
    let m = fs::symlink_metadata(path).unwrap();
    let bytes = if m.is_file() {
        fs::read(path).unwrap()
    } else {
        Vec::new()
    };
    let mut entries = vec![(path.to_owned(), m.ino(), m.mode(), bytes)];
    if m.is_dir() {
        for child in fs::read_dir(path).unwrap() {
            entries.extend(snapshot(&child.unwrap().path()));
        }
        entries.sort_unstable();
    }
    entries
}

#[test]
fn both_components_resume_at_each_source_and_target_rename_boundary() {
    use ProgramSwitchBoundary::*;
    for kind in [Repair, RemovePrograms] {
        for boundary in [
            BeforeRename,
            AfterRename,
            AfterTargetDirectorySync,
            AfterSourceDirectorySync,
        ] {
            let mut c = Case::new(kind);
            let [manager, imk] = c.ready();
            for p in [&manager, &imk] {
                assert!(preserve_program_source_with_faults(
                    &c.store,
                    &c.guard,
                    p,
                    &mut c.receipt,
                    &mut StopAt(boundary)
                )
                .is_err());
                c.check();
                preserve_program_source(&c.store, &c.guard, p, &mut c.receipt).unwrap();
                c.check();
            }
            finish_source_preservation(&c.store, &c.guard, &manager, &imk, &mut c.receipt).unwrap();
            c.check();
            for p in [&manager, &imk] {
                if kind == Repair {
                    assert!(commit_program_target_with_faults(
                        &c.store,
                        &c.guard,
                        p,
                        &mut c.receipt,
                        &mut StopAt(boundary)
                    )
                    .is_err());
                    c.check();
                    commit_program_target(&c.store, &c.guard, p, &mut c.receipt).unwrap();
                } else {
                    commit_program_removal(&c.store, &c.guard, p, &mut c.receipt).unwrap();
                }
                c.check();
            }
            resume_install_finalization(
                &c.store,
                &c.guard,
                &mut c.receipt,
                &manager,
                &imk,
                &mut c.adapter,
            )
            .unwrap();
            if kind == Repair {
                c.check();
            } else {
                c.reject();
            }
        }
    }
}

#[test]
fn terminal_and_resume_require_the_whole_product_and_fresh_slots() {
    for kind in [Repair, RemovePrograms] {
        let mut c = Case::new(kind);
        for (index, component) in [ProgramComponent::Manager, ProgramComponent::InputMethod]
            .into_iter()
            .enumerate()
        {
            let path = c.adapter.layout.target_path(component);
            let collision = path
                .parent()
                .unwrap()
                .join(format!(".radishlex-install-{}", c.receipt.operation_id()));
            create_directory(&collision, 0o700);
            let before = snapshot(&c.f.home);
            assert!(c
                .adapter
                .verify_maintenance_material(&c.store, &c.installed, Some(&c.receipt))
                .is_err());
            assert_eq!(snapshot(&c.f.home), before);
            fs::rename(collision, c.f.container.join(format!("collision-{index}"))).unwrap();
            let saved = c.f.container.join(format!("original-{index}"));
            fs::rename(&path, &saved).unwrap();
            copy_tree(&saved, &path).unwrap();
            assert!(c
                .adapter
                .verify_maintenance_material(&c.store, &c.installed, None)
                .is_err());
            fs::rename(&path, c.f.container.join(format!("duplicate-{index}"))).unwrap();
            fs::rename(saved, path).unwrap();
        }

        // Same release, programs and signatures. Only ProductManifest.json
        // differs, and the other payload is internally consistent.
        let alt = c.f.container.join("alternate");
        build_payload(&alt, "0.1.0", "35", "target");
        let manifest = alt.join("Product/ProductManifest.json");
        OpenOptions::new()
            .append(true)
            .open(&manifest)
            .unwrap()
            .write_all(b"\n")
            .unwrap();
        let payload = alt.join("InstallPayloadManifest.json");
        let mut doc: Value = serde_json::from_slice(&fs::read(&payload).unwrap()).unwrap();
        doc["product_manifest"] = manifest_file_record(&manifest, "Product/ProductManifest.json");
        write_json(&payload, &doc);
        let foreign = MacOsProductInstallAdapter::load_with_services(
            &alt,
            &c.f.home,
            c.f.owner_id,
            Box::new(FakeSignatureVerifier {
                state: Arc::default(),
            }),
            Box::new(FakeBundleCopier {
                state: Arc::default(),
            }),
        )
        .unwrap();
        assert_ne!(foreign.target_product(), c.adapter.target_product());
        assert!(foreign
            .verify_maintenance_material(&c.store, &c.installed, None)
            .is_err());
        if kind == Repair {
            let mut old = InstallReceipt::new(
                c.receipt.operation_id(),
                Some(c.installed.operation_id().to_owned()),
                Repair,
                c.store.root_identity().clone(),
                c.installed.installed_product().cloned(),
                Some(foreign.target_product().clone()),
            )
            .unwrap();
            // Valid under the core's same-release rule, but neither carrier
            // may continue a repair between two different assemblies.
            assert!(old.can_replace(&c.installed));
            for adapter in [&c.adapter, &foreign] {
                assert!(adapter
                    .verify_maintenance_material(&c.store, &old, None)
                    .is_err());
            }
            assert!(c
                .adapter
                .verify_maintenance_material(&c.store, &c.installed, Some(&old))
                .is_err());
            old.abort_preserved(InstallFailureCode::ProcessNotQuiescent)
                .unwrap();
            c.adapter
                .verify_maintenance_material(&c.store, &old, None)
                .unwrap();
            assert!(foreign
                .verify_maintenance_material(&c.store, &old, None)
                .is_err());
        }
        c.ready();
        assert!(foreign
            .verify_maintenance_material(&c.store, &c.receipt, None)
            .is_err());
        fs::write(c.f.payload.join("Product/LICENSE"), b"changed").unwrap();
        c.reject();
    }
}

#[test]
fn reject_source_moves_before_both_records_or_out_of_order() {
    for kind in [Repair, RemovePrograms] {
        let mut c = Case::new(kind);
        let [manager, imk] = c.start();
        c.adapter
            .verify_and_record_source(&c.store, &c.guard, &manager, &mut c.receipt)
            .unwrap();
        fs::rename(manager.target_path(), manager.source_backup_bundle_path()).unwrap();
        c.reject();
        fs::rename(manager.source_backup_bundle_path(), manager.target_path()).unwrap();
        if kind == Repair {
            copy_tree(manager.target_path(), manager.staged_bundle_path()).unwrap();
            c.check();
            c.adapter
                .prepare_and_record_staged(&c.store, &c.guard, &manager, &mut c.receipt)
                .unwrap();
        }
        c.adapter
            .verify_and_record_source(&c.store, &c.guard, &imk, &mut c.receipt)
            .unwrap();
        if kind == Repair {
            c.adapter
                .prepare_and_record_staged(&c.store, &c.guard, &imk, &mut c.receipt)
                .unwrap();
            finish_target_staging(&c.store, &c.guard, &manager, &imk, &mut c.receipt).unwrap();
        }
        c.check();
        fs::rename(imk.target_path(), imk.source_backup_bundle_path()).unwrap();
        c.reject();
        fs::rename(manager.target_path(), manager.source_backup_bundle_path()).unwrap();
        c.reject();
        fs::rename(imk.source_backup_bundle_path(), imk.target_path()).unwrap();
        c.check();
        copy_tree(manager.source_backup_bundle_path(), manager.target_path()).unwrap();
        c.reject();
        fs::rename(manager.target_path(), c.f.container.join("duplicate")).unwrap();
        let saved = c.f.container.join("held-source");
        fs::rename(manager.source_backup_bundle_path(), &saved).unwrap();
        c.reject();
        copy_tree(&saved, manager.source_backup_bundle_path()).unwrap();
        c.reject();
    }
}

#[test]
fn installed_evidence_prevents_return_to_staging_and_rollback_requires_originals() {
    use radishlex_ime_product_install::{InstallArtifactEvidence, InstallArtifactSlot::*};
    let mut c = Case::new(Repair);
    let [manager, imk] = c.ready();
    for p in [&manager, &imk] {
        preserve_program_source(&c.store, &c.guard, p, &mut c.receipt).unwrap();
    }
    finish_source_preservation(&c.store, &c.guard, &manager, &imk, &mut c.receipt).unwrap();
    fs::rename(imk.staged_bundle_path(), imk.target_path()).unwrap();
    c.reject();
    fs::rename(imk.target_path(), imk.staged_bundle_path()).unwrap();

    for (p, staged, installed) in [
        (&manager, StagedManager, InstalledManager),
        (&imk, StagedInputMethod, InstalledInputMethod),
    ] {
        fs::rename(p.staged_bundle_path(), p.target_path()).unwrap();
        c.check();
        let evidence = c.receipt.artifact(staged).unwrap();
        let installed = InstallArtifactEvidence::new(
            installed,
            evidence.identity().clone(),
            evidence.filesystem_identity().clone(),
        )
        .unwrap();
        c.receipt.record_artifact(installed).unwrap();
        c.store.persist(&c.guard, &c.receipt).unwrap();
        c.check();
        fs::rename(p.target_path(), p.staged_bundle_path()).unwrap();
        c.reject();
        fs::rename(p.staged_bundle_path(), p.target_path()).unwrap();
        commit_program_target(&c.store, &c.guard, p, &mut c.receipt).unwrap();
        c.check();
    }
    c.receipt
        .require_rollback(InstallFailureCode::TargetValidationFailed)
        .unwrap();
    c.store.persist(&c.guard, &c.receipt).unwrap();
    c.reject();
    for p in [&manager, &imk] {
        restore_program_source(&c.store, &c.guard, p, &c.receipt).unwrap();
    }
    finish_program_restore(&c.store, &c.guard, &manager, &imk, &mut c.receipt).unwrap();
    c.receipt.mark_rolled_back().unwrap();
    c.store.persist(&c.guard, &c.receipt).unwrap();
    c.check();
    let retry = InstallReceipt::new(
        "55556666777788889999aaaabbbbcccc",
        Some(c.receipt.operation_id().to_owned()),
        Repair,
        c.store.root_identity().clone(),
        c.receipt.installed_product().cloned(),
        c.receipt.installed_product().cloned(),
    )
    .unwrap();
    c.adapter
        .verify_maintenance_material(&c.store, &c.receipt, Some(&retry))
        .unwrap();
    fs::write(imk.target_path().join("changed"), b"drift").unwrap();
    c.reject();
}

#[test]
fn transactions_must_open_in_order_and_preserve_both_staged_objects() {
    let mut c = Case::new(Repair);
    let [manager, imk] = c.start();
    let manager_dir = manager.staged_bundle_path().parent().unwrap();
    let imk_dir = imk.staged_bundle_path().parent().unwrap();
    let held_m = c.f.container.join("held-manager");
    let held_i = c.f.container.join("held-imk");
    fs::rename(manager_dir, &held_m).unwrap();
    c.reject();
    fs::rename(imk_dir, &held_i).unwrap();
    c.check();
    fs::rename(&held_m, manager_dir).unwrap();
    c.check();
    fs::rename(&held_i, imk_dir).unwrap();
    for p in [&manager, &imk] {
        c.adapter
            .verify_and_record_source(&c.store, &c.guard, p, &mut c.receipt)
            .unwrap();
        fs::rename(imk_dir, &held_i).unwrap();
        c.reject();
        fs::rename(&held_i, imk_dir).unwrap();
        let staged = p.staged_bundle_path();
        copy_tree(p.target_path(), staged).unwrap();
        c.check();
        let drift = staged.join("unexpected");
        fs::write(&drift, b"extra").unwrap();
        c.reject();
        fs::rename(
            &drift,
            c.f.container.join(format!("extra-{:?}", p.component())),
        )
        .unwrap();
        c.adapter
            .prepare_and_record_staged(&c.store, &c.guard, p, &mut c.receipt)
            .unwrap();
        c.check();
        let saved = c.f.container.join(format!("saved-{:?}", p.component()));
        fs::rename(staged, &saved).unwrap();
        copy_tree(&saved, staged).unwrap();
        c.reject();
        fs::rename(
            staged,
            c.f.container.join(format!("dup-{:?}", p.component())),
        )
        .unwrap();
        fs::rename(&saved, staged).unwrap();
    }
    fs::set_permissions(imk_dir, fs::Permissions::from_mode(0o755)).unwrap();
    c.reject();
    fs::set_permissions(imk_dir, fs::Permissions::from_mode(0o700)).unwrap();
    c.check();
    fs::write(imk_dir.join("extra"), b"extra").unwrap();
    c.reject();
}
