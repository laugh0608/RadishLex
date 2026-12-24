//! Read-only outer installation check for the supervised community input session.
//! The caller supplies the home and uid from passwd and a separately held manifest
//! digest. This does not establish the data gate, running process or release custody.
#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use radishlex_ime_product_install::{
    evaluate_install_startup_receipt, inspect_install_startup_gate_with, inspect_install_status,
    InstallArtifactSlot as Slot, InstallOperationKind as Kind, InstallReceipt, InstallReceiptStore,
    InstallStartupGateDecision, InstallStartupGateErrorCode, InstallState, InstallStatusDecision,
    InstallStatusResult, ProgramComponent, ProgramFilesystemIdentity, RunningProgramIdentity,
    VerifiedInstallRoot, VerifiedProgramTarget,
};
use radishlex_macos_product_install::{
    inspect_community_ad_hoc_application, inspect_running_program_identity,
    CodeSignatureRequirements, CodesignCodeSignatureVerifier, MacOsCodeSignatureVerifier,
};
use sha2::{Digest, Sha256};

const DATA_ROOT: &str = "Library/Application Support/RadishLex";
const MANAGER_ID: &str = "dev.radishlex.radishlexManager";
const INPUT_METHOD_ID: &str = "org.radishlex.inputmethod.macos";

struct Request {
    home: PathBuf,
    uid: u32,
    manifest: String,
}

impl Request {
    fn parse(mut args: impl Iterator<Item = OsString>) -> Option<Self> {
        let home = PathBuf::from(args.next()?);
        let owner = args.next()?.into_string().ok()?;
        let uid = owner.parse::<u32>().ok()?;
        let manifest = args.next()?.into_string().ok()?;
        if args.next().is_some()
            || !home.is_absolute()
            || uid == 0
            || uid.to_string() != owner
            || manifest.len() != 64
            || !manifest
                .bytes()
                .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
        {
            return None;
        }
        Some(Self {
            home,
            uid,
            manifest,
        })
    }
}

// Keep stable physical identities separate from the process-local receipt
// binding. In particular its randomized change detector cannot cross processes.
#[derive(PartialEq, Eq)]
struct Observation {
    status: InstallStatusResult,
    receipt: InstallReceipt,
    generation: Vec<u8>,
    bundles: [PathBuf; 2],
}

fn metadata(path: &Path, owner: u32) -> Option<fs::Metadata> {
    if path.canonicalize().ok()?.as_os_str() != path.as_os_str() {
        return None;
    }
    let info = fs::symlink_metadata(path).ok()?;
    (info.uid() == owner && info.ino() != 0 && info.mode() & 0o022 == 0).then_some(info)
}

fn record_node(generation: &mut Vec<u8>, node: &fs::Metadata) {
    generation.extend(node.dev().to_be_bytes());
    generation.extend(node.ino().to_be_bytes());
    generation.extend(node.uid().to_be_bytes());
    generation.extend(node.mode().to_be_bytes());
}

fn program_location(
    request: &Request,
    receipt: &InstallReceipt,
    component: ProgramComponent,
    generation: &mut Vec<u8>,
) -> Option<PathBuf> {
    let (parent, slot, id) = match component {
        ProgramComponent::Manager => ("Applications", Slot::InstalledManager, MANAGER_ID),
        ProgramComponent::InputMethod => (
            "Library/Input Methods",
            Slot::InstalledInputMethod,
            INPUT_METHOD_ID,
        ),
    };
    let parent = request.home.join(parent);
    let target = VerifiedProgramTarget::verify(&parent, component, request.uid).ok()?;
    let entry = receipt.artifact(slot)?;
    let path = target.target_path();
    let bundle = metadata(path, request.uid)?;
    let physical = ProgramFilesystemIdentity::new(
        bundle.dev(),
        bundle.ino(),
        bundle.uid(),
        bundle.mode() & 0o7777,
    )
    .ok()?;
    if !bundle.is_dir()
        || entry.filesystem_identity() != &physical
        || entry.identity() != receipt.installed_product()?.program(component)
        || entry.identity().bundle_id() != id
    {
        return None;
    }
    record_node(generation, &metadata(&parent, request.uid)?);
    record_node(generation, &bundle);
    Some(path.to_owned())
}

fn snapshot(request: &Request) -> Option<Observation> {
    let root = request.home.join(DATA_ROOT);
    let state = root.join(".radishlex-install-v1");
    let mut generation = Vec::new();
    for directory in [
        &request.home,
        &request.home.join("Library"),
        root.parent()?,
        &root,
        &state,
    ] {
        let info = metadata(directory, request.uid)?;
        if !info.is_dir() {
            return None;
        }
        record_node(&mut generation, &info);
    }
    let status = inspect_install_status(&root, request.uid);
    if status.decision() != InstallStatusDecision::TerminalReceipt
        || status.error_code() != InstallStartupGateErrorCode::None
        || status.receipt_state() != Some(InstallState::Completed)
        || status.receipt_binding().is_none()
        || status.failure_code().is_some()
        || status.manual_recovery_required()
        || status.operation_kind() == Some(Kind::RemovePrograms)
    {
        return None;
    }
    let store =
        InstallReceiptStore::open_existing(VerifiedInstallRoot::verify(&root, request.uid).ok()?)
            .ok()?;
    let receipt = store.load_for_product_inspection(status).ok()?;
    let product = receipt.installed_product()?;
    if product.product_manifest_sha256() != request.manifest
        || (receipt.operation_kind() == Kind::Repair && receipt.source_product() != Some(product))
    {
        return None;
    }
    let file = metadata(&state.join("receipt.json"), request.uid)?;
    if !file.is_file() || file.nlink() != 1 || file.mode() & 0o7777 != 0o600 {
        return None;
    }
    record_node(&mut generation, &file);
    generation.extend(file.ctime().to_be_bytes());
    generation.extend(file.ctime_nsec().to_be_bytes());
    let bundles = [
        program_location(
            request,
            &receipt,
            ProgramComponent::Manager,
            &mut generation,
        )?,
        program_location(
            request,
            &receipt,
            ProgramComponent::InputMethod,
            &mut generation,
        )?,
    ];
    Some(Observation {
        status,
        receipt,
        generation,
        bundles,
    })
}

fn inspect_community_pair(observed: &Observation) -> Option<[RunningProgramIdentity; 2]> {
    let [manager, input] = &observed.bundles;
    let manager_signature = inspect_community_ad_hoc_application(manager, MANAGER_ID).ok()?;
    let input_signature = inspect_community_ad_hoc_application(input, INPUT_METHOD_ID).ok()?;
    // The general running-identity inspector also accepts Developer ID. Require
    // explicit community evidence matching the receipt for both components.
    let verifier = CodesignCodeSignatureVerifier::new(
        CodeSignatureRequirements::community_ad_hoc(
            vec![manager_signature.designated_requirement().to_owned()],
            vec![input_signature.designated_requirement().to_owned()],
        )
        .ok()?,
    );
    let inspect = |path: &Path, component| {
        let expected = observed.receipt.installed_product()?.program(component);
        let running = inspect_running_program_identity(path, component).ok()?;
        let code = verifier
            .verify(path, component, expected.bundle_id())
            .ok()?;
        (code.evidence_sha256() == expected.code_identity_sha256()).then_some(running)
    };
    Some([
        inspect(manager, ProgramComponent::Manager)?,
        inspect(input, ProgramComponent::InputMethod)?,
    ])
}

fn observe(
    request: &Request,
    inspect: impl FnOnce(&Observation) -> Option<[RunningProgramIdentity; 2]>,
) -> Option<String> {
    let before = snapshot(request)?;
    // Hold the existing read-only directory observation across both identity
    // inspections. The core re-reads the exact receipt after the callback.
    let gate = inspect_install_startup_gate_with(request.home.join(DATA_ROOT), request.uid, || {
        let [manager, input] = inspect(&before)?;
        for (identity, component) in [
            (&manager, ProgramComponent::Manager),
            (&input, ProgramComponent::InputMethod),
        ] {
            if identity.component() != component
                || evaluate_install_startup_receipt(&before.receipt, identity).decision()
                    != InstallStartupGateDecision::AllowedTerminalReceipt
            {
                return None;
            }
        }
        Some(manager)
    });
    if gate.decision() != InstallStartupGateDecision::AllowedTerminalReceipt
        || gate.receipt_state() != Some(InstallState::Completed)
        || before != snapshot(request)?
    {
        return None;
    }
    let bytes = before.receipt.encode().ok()?;
    let mut hash = Sha256::new();
    hash.update(b"radishlex-community-origin-v1\0");
    hash.update((bytes.len() as u64).to_be_bytes());
    hash.update(bytes);
    hash.update(before.generation);
    Some(format!("{:x}", hash.finalize()))
}

fn main() -> ExitCode {
    if cfg!(target_os = "macos") {
        if let Some(digest) = Request::parse(std::env::args_os().skip(1))
            .and_then(|request| observe(&request, inspect_community_pair))
        {
            if writeln!(io::stdout().lock(), "{digest}").is_ok() {
                return ExitCode::SUCCESS;
            }
        }
    }
    eprintln!("community_origin_unavailable");
    ExitCode::FAILURE
}

#[cfg(test)]
mod community_origin_tests {
    use super::*;
    use radishlex_ime_product_install::{
        InstallArtifactEvidence, ProductArtifactIdentity, ProductRelease, ProgramBundleIdentity,
        INPUT_METHOD_BUNDLE_NAME, INSTALL_PRODUCT_ID, MANAGER_BUNDLE_NAME,
    };
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    use std::sync::atomic::{AtomicU64, Ordering};

    const ROLES: [ProgramComponent; 2] = [ProgramComponent::Manager, ProgramComponent::InputMethod];
    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn product(build: u64, manifest: &str) -> ProductArtifactIdentity {
        ProductArtifactIdentity::new(
            INSTALL_PRODUCT_ID,
            ProductRelease::new("26.12.1", build).unwrap(),
            manifest,
            ProgramBundleIdentity::new(ROLES[0], MANAGER_ID, "1".repeat(64), "2".repeat(64))
                .unwrap(),
            ProgramBundleIdentity::new(ROLES[1], INPUT_METHOD_ID, "3".repeat(64), "4".repeat(64))
                .unwrap(),
        )
        .unwrap()
    }

    fn synthetic_pair(value: &Observation) -> Option<[RunningProgramIdentity; 2]> {
        let target = value.receipt.installed_product()?;
        Some(ROLES.map(|role| {
            RunningProgramIdentity::new(target.release().clone(), target.program(role).clone())
                .unwrap()
        }))
    }

    fn directory(path: &Path) {
        fs::DirBuilder::new().mode(0o700).create(path).unwrap();
    }

    struct Fixture {
        request: Request,
        file: PathBuf,
        bundles: [PathBuf; 2],
    }

    impl Fixture {
        fn new() -> Self {
            let home = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "radishlex-community-origin-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
            directory(&home);
            let uid = fs::metadata(&home).unwrap().uid();
            for path in [
                "Applications",
                "Library",
                "Library/Input Methods",
                "Library/Application Support",
            ] {
                directory(&home.join(path));
            }
            let bundles = [
                home.join("Applications").join(MANAGER_BUNDLE_NAME),
                home.join("Library/Input Methods")
                    .join(INPUT_METHOD_BUNDLE_NAME),
            ];
            for bundle in &bundles {
                directory(bundle);
            }
            let root = home.join(DATA_ROOT);
            InstallReceiptStore::create_for_first_install(&root, uid).unwrap();
            Self {
                request: Request {
                    home,
                    uid,
                    manifest: "a".repeat(64),
                },
                file: root.join(".radishlex-install-v1/receipt.json"),
                bundles,
            }
        }

        fn prepared(&self, kind: Kind, repacked: bool) -> InstallReceipt {
            let root =
                VerifiedInstallRoot::verify(self.request.home.join(DATA_ROOT), self.request.uid)
                    .unwrap();
            let target = product(2, &self.request.manifest);
            let source = match kind {
                Kind::FirstInstall => None,
                Kind::Upgrade => Some(product(1, &"b".repeat(64))),
                Kind::Repair if repacked => Some(product(2, &"c".repeat(64))),
                _ => Some(target.clone()),
            };
            InstallReceipt::new(
                "00112233445566778899aabbccddeeff",
                None,
                kind,
                root.identity().clone(),
                source,
                (kind != Kind::RemovePrograms).then_some(target),
            )
            .unwrap()
        }

        fn record(&self, receipt: &mut InstallReceipt, slot: Slot, index: usize, source: bool) {
            let info = fs::metadata(&self.bundles[index]).unwrap();
            let program = if source {
                receipt.source_product()
            } else {
                receipt.target_product()
            }
            .unwrap();
            let object = ProgramFilesystemIdentity::new(
                info.dev(),
                if source {
                    100 + index as u64
                } else {
                    info.ino()
                },
                info.uid(),
                0o700,
            )
            .unwrap();
            receipt
                .record_artifact(
                    InstallArtifactEvidence::new(
                        slot,
                        program.program(ROLES[index]).clone(),
                        object,
                    )
                    .unwrap(),
                )
                .unwrap();
        }

        fn complete(&self, kind: Kind, repacked: bool) {
            let mut receipt = self.prepared(kind, repacked);
            receipt.advance(InstallState::Quiesced).unwrap();
            if kind != Kind::FirstInstall {
                self.record(&mut receipt, Slot::SourceManager, 0, true);
                self.record(&mut receipt, Slot::SourceInputMethod, 1, true);
            }
            if kind != Kind::RemovePrograms {
                self.record(&mut receipt, Slot::StagedManager, 0, false);
                self.record(&mut receipt, Slot::StagedInputMethod, 1, false);
                receipt.advance(InstallState::TargetStaged).unwrap();
            }
            if kind != Kind::FirstInstall {
                self.record(&mut receipt, Slot::BackupManager, 0, true);
                self.record(&mut receipt, Slot::BackupInputMethod, 1, true);
                receipt.advance(InstallState::SourcePreserved).unwrap();
            }
            if kind != Kind::RemovePrograms {
                self.record(&mut receipt, Slot::InstalledManager, 0, false);
            }
            receipt.advance(InstallState::ManagerCommitted).unwrap();
            if kind != Kind::RemovePrograms {
                self.record(&mut receipt, Slot::InstalledInputMethod, 1, false);
            }
            receipt.advance(InstallState::ProgramsCommitted).unwrap();
            if kind == Kind::Upgrade {
                receipt.advance(InstallState::DataCoordinating).unwrap();
                receipt.advance(InstallState::DataSettled).unwrap();
            }
            receipt.advance(InstallState::FinalVerified).unwrap();
            receipt.advance(InstallState::Completed).unwrap();
            self.write(&receipt);
        }

        fn write(&self, receipt: &InstallReceipt) {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&self.file)
                .unwrap();
            file.write_all(&receipt.encode().unwrap()).unwrap();
            file.sync_all().unwrap();
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.request.home).unwrap();
        }
    }

    #[test]
    fn exact_arguments_only() {
        let parse = |values: &[&str]| Request::parse(values.iter().map(OsString::from));
        let pin = "a".repeat(64);
        assert!(parse(&["/synthetic", "501", &pin]).is_some());
        assert!(parse(&["relative", "501", &pin]).is_none());
        assert!(parse(&["/synthetic", "0501", &pin]).is_none());
        assert!(parse(&["/synthetic", "501", &"A".repeat(64)]).is_none());
        assert!(parse(&["/synthetic", "501", &pin, "--fallback"]).is_none());
    }

    #[test]
    fn completed_exact_pair_is_stable_until_physical_receipt_replacement() {
        for kind in [Kind::FirstInstall, Kind::Upgrade, Kind::Repair] {
            let f = Fixture::new();
            f.complete(kind, false);
            let before = fs::read(&f.file).unwrap();
            let first = observe(&f.request, synthetic_pair).unwrap();
            assert_eq!(first.len(), 64);
            assert!(first
                .bytes()
                .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
            assert_eq!(observe(&f.request, synthetic_pair).as_ref(), Some(&first));
            assert_eq!(fs::read(&f.file).unwrap(), before);
            fs::rename(&f.file, f.request.home.join("retained")).unwrap();
            f.write(&InstallReceipt::decode(&before).unwrap());
            assert_ne!(observe(&f.request, synthetic_pair).unwrap(), first);
        }
    }

    #[test]
    fn rejects_missing_nonterminal_repacked_removed_unknown_and_active_state() {
        let f = Fixture::new();
        assert!(observe(&f.request, |_| panic!()).is_none());
        f.write(&f.prepared(Kind::FirstInstall, false));
        assert!(observe(&f.request, |_| panic!()).is_none());
        f.complete(Kind::Repair, true);
        assert!(observe(&f.request, |_| panic!()).is_none());
        f.complete(Kind::RemovePrograms, false);
        assert!(observe(&f.request, |_| panic!()).is_none());
        f.complete(Kind::Repair, false);
        let root =
            VerifiedInstallRoot::verify(f.request.home.join(DATA_ROOT), f.request.uid).unwrap();
        let store = InstallReceiptStore::open_existing(root).unwrap();
        let guard = store.acquire_guard().unwrap();
        assert!(observe(&f.request, |_| panic!()).is_none());
        drop(guard);
        fs::write(f.file.with_extension("unknown"), b"synthetic").unwrap();
        assert!(observe(&f.request, |_| panic!()).is_none());
    }

    #[test]
    fn rejects_wrong_archive_and_either_program_or_version_mismatch() {
        let mut f = Fixture::new();
        f.complete(Kind::FirstInstall, false);
        let original = f.request.manifest.clone();
        f.request.manifest = "d".repeat(64);
        assert!(observe(&f.request, |_| panic!()).is_none());
        f.request.manifest = original;
        for (index, role) in ROLES.into_iter().enumerate() {
            for (wrong_version, wrong_tree) in [(true, false), (false, true), (false, false)] {
                assert!(observe(&f.request, |value| {
                    let mut pair = synthetic_pair(value)?;
                    let installed = value.receipt.installed_product()?;
                    let actual = installed.program(role);
                    pair[index] = if wrong_version {
                        RunningProgramIdentity::new(
                            ProductRelease::new("26.12.1", 9).unwrap(),
                            actual.clone(),
                        )
                        .ok()?
                    } else {
                        let drift = "f".repeat(64);
                        let (tree, signature) = if wrong_tree {
                            (drift.as_str(), actual.code_identity_sha256())
                        } else {
                            (actual.bundle_tree_sha256(), drift.as_str())
                        };
                        let changed =
                            ProgramBundleIdentity::new(role, actual.bundle_id(), tree, signature)
                                .unwrap();
                        RunningProgramIdentity::new(installed.release().clone(), changed).ok()?
                    };
                    Some(pair)
                })
                .is_none());
            }
        }
        assert!(observe(&f.request, |_| None).is_none());
    }

    #[test]
    fn rejects_symlink_to_original_and_replacement_before_inspection() {
        for index in 0..2 {
            let f = Fixture::new();
            f.complete(Kind::FirstInstall, false);
            let retained = f.request.home.join("retained");
            fs::rename(&f.bundles[index], &retained).unwrap();
            std::os::unix::fs::symlink(&retained, &f.bundles[index]).unwrap();
            assert!(observe(&f.request, |_| panic!()).is_none());
            fs::remove_file(&f.bundles[index]).unwrap();
            directory(&f.bundles[index]);
            assert!(observe(&f.request, |_| panic!()).is_none());
        }
    }

    #[test]
    fn rejects_path_or_receipt_drift_across_observation() {
        for index in 0..2 {
            let f = Fixture::new();
            f.complete(Kind::Upgrade, false);
            assert!(observe(&f.request, |value| {
                fs::rename(&f.bundles[index], f.request.home.join("retained")).unwrap();
                directory(&f.bundles[index]);
                synthetic_pair(value)
            })
            .is_none());
        }
        let f = Fixture::new();
        f.complete(Kind::Repair, false);
        assert!(observe(&f.request, |value| {
            fs::rename(&f.file, f.request.home.join("retained")).unwrap();
            f.write(&value.receipt);
            synthetic_pair(value)
        })
        .is_none());
    }
}
