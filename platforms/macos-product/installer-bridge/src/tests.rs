use std::fs::{self, DirBuilder};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use radishlex_ime_product_install::{
    InstallFinalizationPort, InstallFinalizationValidationStage, InstallProcessGuard,
    InstallProgramValidationPort, InstallReceipt, InstallState, ProductArtifactIdentity,
    ProductRelease, ProgramBundleIdentity, ProgramComponent, ProgramSwitchStore,
    INSTALL_PRODUCT_ID,
};
use radishlex_ime_product_upgrade::{
    ProductRelease as UpgradeProductRelease, UpgradeCandidateValidationReport,
    UpgradeCoordinatorCheckpoint, UpgradePostSwitchValidationReport,
    UpgradeRollbackValidationEvidence,
};
use radishlex_macos_installer_executor::{InstallerExecutionError, InstallerPreflightEvidence};

use super::*;

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(1);

struct TestFixture {
    root: PathBuf,
    data_root: PathBuf,
    owner_id: u32,
    store: InstallReceiptStore,
    initial: InstallerViewSnapshot,
    programs: PrepareOnlyPrograms,
    preflight: PassingPreflight,
    operation_ids: OneOperationId,
}

fn confirmed() -> InstallerUserAuthorization {
    InstallerUserAuthorization {
        explicit_action_confirmed: true,
        data_retention_acknowledged: true,
        neutral_input_source_selected: true,
        manager_closed: true,
    }
}

impl TestFixture {
    fn new() -> Self {
        let root = fs::canonicalize(std::env::temp_dir())
            .expect("temporary root")
            .join(format!(
                "radishlex-installer-bridge-{}-{}",
                std::process::id(),
                TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
        let data_root = root.join("Library/Application Support/RadishLex");
        create_directory(&root, 0o700);
        let owner_id = fs::metadata(&root).expect("root metadata").uid();
        let initial = inspect_installer_view(
            &data_root,
            owner_id,
            InstallerProductSituation::NotInstalled,
        );
        create_directory(data_root.parent().unwrap(), 0o700);
        let store = InstallReceiptStore::create_for_first_install(&data_root, owner_id)
            .expect("install store");
        Self {
            root,
            data_root,
            owner_id,
            store,
            initial,
            programs: PrepareOnlyPrograms {
                target_product: product(),
            },
            preflight: PassingPreflight,
            operation_ids: OneOperationId,
        }
    }

    fn dispatch(
        &mut self,
        action: InstallerAction,
    ) -> Result<InstallerBridgeDispatch, InstallerBridgeError> {
        let authorization = confirmed();
        let view = if action == InstallerAction::BeginFirstInstall
            && self.store.load().unwrap().is_none()
        {
            self.initial
        } else {
            inspect_installer_view(
                &self.data_root,
                self.owner_id,
                InstallerProductSituation::NotInstalled,
            )
        };
        let previous = authorize_installer_action(view, action, authorization)
            .map_err(InstallerBridgeError::Authorization)?;
        dispatch_installer_action(
            &self.data_root,
            self.owner_id,
            InstallerProductSituation::NotInstalled,
            previous,
            authorization,
            &self.store,
            &mut self.programs,
            &mut self.preflight,
            &mut self.operation_ids,
            &mut UnusedUpgradePort,
        )
    }
}

impl Drop for TestFixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct PrepareOnlyPrograms {
    target_product: ProductArtifactIdentity,
}

impl InstallerProgramPort for PrepareOnlyPrograms {
    fn verify_first_install_material(
        &self,
        store: &InstallReceiptStore,
        current: Option<&InstallReceipt>,
        _: Option<&InstallReceipt>,
    ) -> Result<(), InstallerExecutionError> {
        if current.is_some_and(|r| r.state() != InstallState::Prepared) {
            return Err(InstallerExecutionError::InvalidState);
        }
        store
            .verify_install_only_root()
            .map_err(|e| InstallerExecutionError::InstallFilesystem(e.code()))
    }

    fn target_product(&self) -> &ProductArtifactIdentity {
        &self.target_product
    }

    fn open_program_store(
        &self,
        _receipt_store: &InstallReceiptStore,
        _guard: &InstallProcessGuard,
        _component: ProgramComponent,
        _receipt: &InstallReceipt,
    ) -> Result<ProgramSwitchStore, InstallerExecutionError> {
        panic!("prepared bridge action must not open a program store")
    }

    fn verify_and_record_source(
        &self,
        _receipt_store: &InstallReceiptStore,
        _guard: &InstallProcessGuard,
        _program_store: &ProgramSwitchStore,
        _receipt: &mut InstallReceipt,
    ) -> Result<(), InstallerExecutionError> {
        panic!("prepared bridge action must not inspect a program source")
    }

    fn prepare_and_record_staged(
        &self,
        _receipt_store: &InstallReceiptStore,
        _guard: &InstallProcessGuard,
        _program_store: &ProgramSwitchStore,
        _receipt: &mut InstallReceipt,
    ) -> Result<(), InstallerExecutionError> {
        panic!("prepared bridge action must not stage a program")
    }
}

impl InstallFinalizationPort for PrepareOnlyPrograms {
    fn validate_final_state(
        &mut self,
        _manager: &ProgramSwitchStore,
        _input_method: &ProgramSwitchStore,
        _receipt: &InstallReceipt,
        _stage: InstallFinalizationValidationStage,
    ) -> bool {
        panic!("prepared bridge action must not finalize")
    }
}

impl InstallProgramValidationPort for PrepareOnlyPrograms {
    fn validate_installed_targets(
        &mut self,
        _manager: &ProgramSwitchStore,
        _input_method: &ProgramSwitchStore,
        _receipt: &InstallReceipt,
    ) -> bool {
        panic!("prepared bridge action must not validate installed targets")
    }

    fn validate_restored_sources(
        &mut self,
        _manager: &ProgramSwitchStore,
        _input_method: &ProgramSwitchStore,
        _receipt: &InstallReceipt,
    ) -> bool {
        panic!("prepared bridge action must not validate restored sources")
    }
}

struct PassingPreflight;

impl InstallerPreflightPort for PassingPreflight {
    fn inspect_preflight(
        &mut self,
        _target_product: &ProductArtifactIdentity,
    ) -> Result<InstallerPreflightEvidence, InstallerExecutionError> {
        InstallerPreflightEvidence::new(u64::MAX)
    }
}

struct OneOperationId;

impl InstallerOperationIdSource for OneOperationId {
    fn next_operation_id(&mut self) -> Result<String, InstallerExecutionError> {
        Ok("00112233445566778899aabbccddeeff".to_owned())
    }
}

struct UnusedUpgradePort;

impl UpgradeCoordinatorPort for UnusedUpgradePort {
    fn confirm_quiescence(&mut self, _checkpoint: UpgradeCoordinatorCheckpoint) -> bool {
        panic!("first-install bridge action must not coordinate an upgrade")
    }

    fn validate_candidate(
        &mut self,
        _target_release: &UpgradeProductRelease,
        _target_schema_version: i64,
    ) -> UpgradeCandidateValidationReport {
        panic!("first-install bridge action must not validate an upgrade candidate")
    }

    fn validate_post_switch(
        &mut self,
        _target_release: &UpgradeProductRelease,
        _target_schema_version: i64,
    ) -> UpgradePostSwitchValidationReport {
        panic!("first-install bridge action must not validate a switched database")
    }

    fn validate_restored_source(
        &mut self,
        _source_release: &UpgradeProductRelease,
        _source_schema_version: i64,
    ) -> Option<UpgradeRollbackValidationEvidence> {
        panic!("first-install bridge action must not validate an upgrade rollback")
    }
}

#[test]
fn bridge_reauthorizes_fresh_snapshot_and_recovers_prepared_state() {
    let mut fixture = TestFixture::new();
    let prepared = fixture
        .dispatch(InstallerAction::BeginFirstInstall)
        .expect("prepare through bridge");
    assert!(matches!(
        prepared,
        InstallerBridgeDispatch::Executed(summary) if summary.state() == InstallState::Prepared
    ));

    let restarted = inspect_installer_view(
        &fixture.data_root,
        fixture.owner_id,
        InstallerProductSituation::NotInstalled,
    );
    assert_eq!(
        restarted.primary_action(),
        InstallerAction::ConfirmQuiescence
    );
    let encoded = encode_installer_snapshot(restarted);
    assert_eq!(encoded.phase, 2);
    assert_eq!(encoded.primary_action, 5);
    assert_eq!(encoded.operation_kind, 1);
    assert_eq!(encoded.receipt_state, 1);
    assert_eq!(encoded.progress_step, 1);
    assert_eq!(encoded.manual_prompt, 1);
    assert!(matches!(
        fixture
            .dispatch(InstallerAction::BeginFirstInstall)
            .expect_err("stale begin must be rejected"),
        InstallerBridgeError::Authorization(InstallerAuthorizationError::ActionNotOffered)
    ));

    let guard = fixture.store.acquire_guard().expect("active install guard");
    let active = inspect_installer_view(
        &fixture.data_root,
        fixture.owner_id,
        InstallerProductSituation::NotInstalled,
    );
    assert_eq!(active.stable_error(), InstallerStableError::OperationActive);
    assert!(!active.offers(InstallerAction::ConfirmQuiescence));
    drop(guard);
}

#[test]
fn failed_dispatch_with_valid_receipt_is_visible_without_changing_progress() {
    struct FailedPreflight;

    impl InstallerPreflightPort for FailedPreflight {
        fn inspect_preflight(
            &mut self,
            _target_product: &ProductArtifactIdentity,
        ) -> Result<InstallerPreflightEvidence, InstallerExecutionError> {
            Err(InstallerExecutionError::PreflightNotProven)
        }
    }

    let mut fixture = TestFixture::new();
    fixture
        .dispatch(InstallerAction::BeginFirstInstall)
        .expect("prepare through bridge");
    let before = fixture.store.load().expect("receipt read");
    let failed = dispatch_installer_action(
        &fixture.data_root,
        fixture.owner_id,
        InstallerProductSituation::NotInstalled,
        authorize_installer_action(
            inspect_installer_view(
                &fixture.data_root,
                fixture.owner_id,
                InstallerProductSituation::NotInstalled,
            ),
            InstallerAction::ConfirmQuiescence,
            confirmed(),
        )
        .unwrap(),
        InstallerUserAuthorization {
            explicit_action_confirmed: true,
            neutral_input_source_selected: true,
            manager_closed: true,
            ..InstallerUserAuthorization::default()
        },
        &fixture.store,
        &mut fixture.programs,
        &mut FailedPreflight,
        &mut fixture.operation_ids,
        &mut UnusedUpgradePort,
    );
    assert!(matches!(
        failed,
        Err(InstallerBridgeError::Execution(
            InstallerExecutionError::PreflightNotProven
        ))
    ));
    let snapshot = inspect_installer_view(
        &fixture.data_root,
        fixture.owner_id,
        InstallerProductSituation::NotInstalled,
    );
    assert_eq!(snapshot.stable_error(), InstallerStableError::None);
    let projected = project_action_result(failed, encode_installer_snapshot(snapshot));
    assert_eq!(projected.phase, phase_value(InstallerViewPhase::Blocked));
    assert_eq!(
        projected.primary_action,
        action_value(InstallerAction::Refresh)
    );
    assert_eq!(
        projected.secondary_action,
        action_value(InstallerAction::None)
    );
    assert_eq!(
        projected.stable_error,
        error_value(InstallerStableError::UnknownDriverResult)
    );
    assert_eq!(
        projected.receipt_state,
        state_value(Some(InstallState::Prepared))
    );
    assert_eq!(
        projected.operation_kind,
        operation_value(Some(InstallOperationKind::FirstInstall))
    );
    assert_eq!(projected.progress_step, 1);
    assert_eq!(
        projected.manual_prompt,
        prompt_value(InstallerManualPrompt::None)
    );
    assert_eq!(fixture.store.load().expect("receipt after error"), before);

    let refreshed = project_action_result(
        Ok(InstallerBridgeDispatch::Refreshed(snapshot)),
        encode_installer_snapshot(snapshot),
    );
    assert_eq!(
        refreshed.primary_action,
        action_value(InstallerAction::ConfirmQuiescence)
    );
    assert_eq!(
        refreshed.stable_error,
        error_value(InstallerStableError::None)
    );
}

#[test]
fn failed_action_cannot_be_hidden_by_progress_completion_or_existing_diagnostics() {
    for state in [InstallState::DataCoordinating, InstallState::Completed] {
        for existing_error in [
            InstallerStableError::None,
            InstallerStableError::RootIdentityChanged,
        ] {
            let refreshed = RadishLexInstallerBridgeSnapshotV1 {
                contract_version: INSTALLER_BRIDGE_CONTRACT_VERSION,
                phase: phase_value(if state == InstallState::Completed {
                    InstallerViewPhase::Completed
                } else {
                    InstallerViewPhase::InProgress
                }),
                primary_action: action_value(InstallerAction::ResumeOperation),
                secondary_action: action_value(InstallerAction::RetryOperation),
                stable_error: error_value(existing_error),
                operation_kind: operation_value(Some(InstallOperationKind::Upgrade)),
                receipt_state: state_value(Some(state)),
                progress_step: if state == InstallState::Completed {
                    10
                } else {
                    7
                },
                manual_prompt: prompt_value(InstallerManualPrompt::None),
            };
            let failed = project_action_result::<()>(
                Err(InstallerBridgeError::Execution(InstallerExecutionError::UpgradeFilesystem(
                    radishlex_ime_product_upgrade::UpgradeFilesystemErrorCode::InterruptedSwitch,
                ))),
                refreshed,
            );
            assert_eq!(failed.phase, phase_value(InstallerViewPhase::Blocked));
            assert_eq!(
                failed.primary_action,
                action_value(InstallerAction::Refresh)
            );
            assert_eq!(failed.secondary_action, action_value(InstallerAction::None));
            assert_eq!(failed.receipt_state, state_value(Some(state)));
            assert_eq!(
                failed.operation_kind,
                operation_value(Some(InstallOperationKind::Upgrade))
            );
            assert_eq!(
                failed.progress_step,
                if state == InstallState::Completed {
                    10
                } else {
                    7
                }
            );
            let expected_error = if existing_error == InstallerStableError::None {
                InstallerStableError::UnknownDriverResult
            } else {
                existing_error
            };
            assert_eq!(failed.stable_error, error_value(expected_error));
        }
    }
}

#[test]
fn ffi_contract_is_versioned_and_fails_closed_without_release_identity() {
    assert_eq!(
        decode_action(9),
        Some(InstallerAction::AbortPreSwitchUpgrade)
    );
    assert_eq!(action_value(InstallerAction::AbortPreSwitchUpgrade), 9);
    assert_eq!(
        decode_action(10),
        Some(InstallerAction::ContinuePreparedUpgrade)
    );
    assert_eq!(action_value(InstallerAction::ContinuePreparedUpgrade), 10);
    assert_eq!(decode_action(14), None);
    assert_eq!(
        radishlex_installer_bridge_contract_version(),
        INSTALLER_BRIDGE_CONTRACT_VERSION
    );
    let snapshot = radishlex_installer_bridge_snapshot_v1();
    assert_eq!(snapshot.contract_version, 1);
    assert_eq!(snapshot.phase, 6);
    assert_eq!(snapshot.primary_action, 1);
    assert_eq!(snapshot.stable_error, 10);

    let unknown = radishlex_installer_bridge_perform_v1(99, 0);
    assert_eq!(unknown.phase, 6);
    assert_eq!(unknown.stable_error, 13);
    let unknown_flags = radishlex_installer_bridge_perform_v1(1, 1 << 31);
    assert_eq!(unknown_flags.phase, 6);
    assert_eq!(unknown_flags.stable_error, 13);
    assert_eq!(
        decode_authorization(0b1111),
        Some(InstallerUserAuthorization {
            explicit_action_confirmed: true,
            data_retention_acknowledged: true,
            neutral_input_source_selected: true,
            manager_closed: true,
        })
    );
}

#[test]
fn upgrade_source_selection_uses_outer_receipt_identity() {
    let source = product_at("0.0.9", 34, 'a');
    let target = product_at("0.1.0", 35, 'b');
    let root = TestFixture::new();
    let receipt = InstallReceipt::new(
        "00112233445566778899aabbccddeeff",
        None,
        radishlex_ime_product_install::InstallOperationKind::Upgrade,
        root.store.root_identity().clone(),
        Some(source.clone()),
        Some(target),
    )
    .expect("upgrade receipt");
    let selected = Path::new("/manifest-bound/source");
    assert_eq!(
        select_upgrade_source_root(&receipt, |expected| {
            assert_eq!(expected, &source);
            Some(selected)
        }),
        Ok(selected)
    );
    assert_eq!(
        select_upgrade_source_root(&receipt, |_| None),
        Err(InstallerStableError::DriverUnavailable)
    );
}

#[test]
fn bootstrap_derives_only_fixed_bundle_and_user_domain_paths() {
    let root = fs::canonicalize(std::env::temp_dir())
        .expect("temporary root")
        .join(format!(
            "radishlex-installer-bootstrap-{}-{}",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    let home = root.join("home");
    let executable = root.join("RadishLex Installer.app/Contents/MacOS/RadishLex Installer");
    let resources = root.join("RadishLex Installer.app/Contents/Resources");
    create_directory(&home, 0o700);
    create_directory(executable.parent().expect("executable parent"), 0o700);
    create_directory(&resources, 0o700);
    fs::write(&executable, b"synthetic executable").expect("write executable");
    let owner_id = fs::metadata(&home).expect("home metadata").uid();

    let context = InstallerBootstrapContext::discover_from(&executable, owner_id, &home)
        .expect("fixed bootstrap context");
    assert_eq!(context.owner_id(), owner_id);
    assert_eq!(context.user_home(), home);
    assert_eq!(
        context.data_root(),
        home.join("Library/Application Support/RadishLex")
    );
    assert_eq!(context.payload_root(), resources.join("InstallPayload"));
    assert_eq!(
        context.product_root(),
        resources.join("InstallPayload/Product")
    );
    assert_eq!(
        context
            .release_requirements()
            .expect_err("missing release identity"),
        InstallerBootstrapError::ReleaseIdentityUnavailable
    );

    let _ = fs::remove_dir_all(root);
}

#[test]
fn bootstrap_accepts_only_strict_release_identity_resource() {
    let root = fs::canonicalize(std::env::temp_dir())
        .expect("temporary root")
        .join(format!(
            "radishlex-installer-release-identity-{}-{}",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
    let home = root.join("home");
    let executable = root.join("RadishLex Installer.app/Contents/MacOS/RadishLex Installer");
    let resources = root.join("RadishLex Installer.app/Contents/Resources");
    create_directory(&home, 0o700);
    create_directory(executable.parent().expect("executable parent"), 0o700);
    create_directory(&resources, 0o700);
    fs::write(&executable, b"synthetic executable").expect("write executable");
    let owner_id = fs::metadata(&home).expect("home metadata").uid();
    let context = InstallerBootstrapContext::discover_from(&executable, owner_id, &home)
        .expect("fixed bootstrap context");
    let manager_requirement = "cdhash H\"0000000000000000000000000000000000000000\"";
    let input_method_requirement = "cdhash H\"1111111111111111111111111111111111111111\"";
    fs::write(
        resources.join("ReleaseIdentity.json"),
        format!(
            concat!(
                "{{\n",
                "  \"format_version\": 2,\n",
                "  \"distribution_identity\": \"community-adhoc-v1\",\n",
                "  \"manager_designated_requirements\": [{manager:?}],\n",
                "  \"input_method_designated_requirements\": [{input_method:?}]\n",
                "}}\n"
            ),
            manager = manager_requirement,
            input_method = input_method_requirement,
        ),
    )
    .expect("write release identity");
    context
        .unsealed_release_requirements_for_test()
        .expect("strict release identity");
    assert_eq!(
        context
            .release_requirements()
            .expect_err("unsigned synthetic Installer cannot seal the identity"),
        InstallerBootstrapError::ReleaseIdentityUnavailable
    );

    let identity_path = resources.join("ReleaseIdentity.json");
    let identity = fs::read_to_string(&identity_path).expect("read identity");
    fs::write(
        &identity_path,
        identity.replace("community-adhoc-v1", "developer-id-v1"),
    )
    .expect("replace distribution identity");
    assert_eq!(
        context
            .unsealed_release_requirements_for_test()
            .expect_err("foreign distribution identity must fail"),
        InstallerBootstrapError::ReleaseIdentityUnavailable
    );

    fs::write(
        identity_path,
        b"{\"format_version\":2,\"distribution_identity\":\"community-adhoc-v1\",\"manager_designated_requirements\":[\"adhoc\"],\"input_method_designated_requirements\":[\"adhoc\"]}\n",
    )
    .expect("replace release identity");
    assert_eq!(
        context
            .release_requirements()
            .expect_err("malformed ad-hoc requirements must fail"),
        InstallerBootstrapError::ReleaseIdentityUnavailable
    );

    let _ = fs::remove_dir_all(root);
}

fn product() -> ProductArtifactIdentity {
    product_at("1.0.0", 1, '0')
}

fn product_at(version: &str, build: u64, marker: char) -> ProductArtifactIdentity {
    ProductArtifactIdentity::new(
        INSTALL_PRODUCT_ID,
        ProductRelease::new(version, build).expect("release"),
        hash(marker),
        ProgramBundleIdentity::new(
            ProgramComponent::Manager,
            "org.radishlex.manager",
            hash('1'),
            hash('2'),
        )
        .expect("Manager identity"),
        ProgramBundleIdentity::new(
            ProgramComponent::InputMethod,
            "org.radishlex.inputmethod",
            hash('3'),
            hash('4'),
        )
        .expect("InputMethod identity"),
    )
    .expect("product identity")
}

fn hash(marker: char) -> String {
    marker.to_string().repeat(64)
}

fn create_directory(path: &Path, mode: u32) {
    DirBuilder::new()
        .recursive(true)
        .mode(mode)
        .create(path)
        .expect("create directory");
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("directory mode");
}

#[test]
fn maintenance_phases_keep_v1_layout_and_encode_only_refresh() {
    let base = radishlex_macos_installer_driver::inspect_installer_view(
        "/not-a-real-radishlex-maintenance-root",
        0,
        InstallerProductSituation::OlderReleaseInstalled,
    );
    for (phase, number) in [
        (InstallerViewPhase::PreparingSource, 7),
        (InstallerViewPhase::CancellationRequested, 8),
        (InstallerViewPhase::CancellationFinishingSource, 9),
        (InstallerViewPhase::CancellationPreserving, 10),
        (InstallerViewPhase::CancellationAwaitingQualification, 11),
        (InstallerViewPhase::CancellationCompleted, 12),
    ] {
        let encoded = encode_installer_snapshot(base.with_maintenance(phase));
        assert_eq!(encoded.phase, number);
        assert_eq!(encoded.contract_version, 1);
        assert_eq!(encoded.primary_action, 1);
        assert_eq!(encoded.secondary_action, 0);
        assert_eq!(encoded.receipt_state, 0);
        assert_eq!(encoded.progress_step, 0);
        assert_eq!(encoded.manual_prompt, 0);
    }
    assert_eq!(
        std::mem::size_of::<RadishLexInstallerBridgeSnapshotV1>(),
        9 * 4
    );
}

#[test]
fn source_preparation_actions_round_trip_without_changing_the_v1_pod() {
    let base = radishlex_macos_installer_driver::inspect_installer_view(
        "/not-a-real-preparation-bridge-root",
        0,
        InstallerProductSituation::OlderReleaseInstalled,
    );
    for (view, primary, secondary) in [
        (base.with_source_preparation(false, false), 11, 0),
        (base.with_source_preparation(true, true), 12, 13),
        (base.with_source_preparation(true, false), 12, 0),
        (
            base.with_source_preparation(true, true)
                .with_cancellation_preservation(),
            13,
            0,
        ),
    ] {
        let encoded = encode_installer_snapshot(view);
        assert_eq!(encoded.contract_version, 1);
        assert_eq!(encoded.phase, 7);
        assert_eq!(
            (encoded.primary_action, encoded.secondary_action),
            (primary, secondary)
        );
        assert_eq!(
            (
                encoded.operation_kind,
                encoded.receipt_state,
                encoded.progress_step,
                encoded.stable_error,
                encoded.manual_prompt
            ),
            (2, 0, 0, 0, 1)
        );
        let action = decode_action(primary).unwrap();
        assert_eq!(action_value(action), primary);
        assert!(preparation::is_action(action));
    }
    assert!(!preparation::is_action(
        InstallerAction::ContinuePreparedUpgrade
    ));
    assert_eq!(decode_action(0), None);
    assert_eq!(decode_action(14), None);
    assert_eq!(
        std::mem::size_of::<RadishLexInstallerBridgeSnapshotV1>(),
        36
    );
}

#[path = "preparation_tests.rs"]
mod preparation_actions;

#[path = "maintenance_tests.rs"]
mod maintenance_actions;

#[test]
fn production_first_install_requires_a_missing_root_without_program_history() {
    let fixture = TestFixture::new();
    let contents = fixture.root.join("RadishLex Installer.app/Contents");
    let executable = contents.join("MacOS/RadishLex Installer");
    create_directory(executable.parent().unwrap(), 0o700);
    create_directory(&contents.join("Resources"), 0o700);
    fs::write(&executable, b"synthetic executable").unwrap();
    let context =
        InstallerBootstrapContext::discover_from(&executable, fixture.owner_id, &fixture.root)
            .unwrap();
    let requirements = CodeSignatureRequirements::community_ad_hoc(
        vec![format!("cdhash H\"{}\"", hash('a'))],
        vec![format!("cdhash H\"{}\"", hash('b'))],
    )
    .unwrap();
    let inspect =
        |status| inspect_product_situation(&context, requirements.clone(), &product(), status);
    let status = || inspect_install_status(context.data_root(), context.owner_id());
    let blocked = Err(InstallerStableError::ManualRecoveryRequired);
    let state = fixture.data_root.join(".radishlex-install-v1");
    let original = fs::metadata(&state).unwrap().ino();
    assert_eq!(inspect(status()), blocked);
    assert_eq!(fs::metadata(&state).unwrap().ino(), original);
    assert!(fs::read_dir(&state).unwrap().next().is_none());

    fs::rename(&state, fixture.root.join("saved-state")).unwrap();
    assert_eq!(inspect(status()), blocked);
    assert!(fs::read_dir(&fixture.data_root).unwrap().next().is_none());
    let marker = fixture.data_root.join("synthetic-history");
    fs::write(&marker, b"retained").unwrap();
    assert_eq!(inspect(status()), blocked);
    assert_eq!(fs::read(&marker).unwrap(), b"retained");
    assert!(!state.exists());

    fs::rename(&fixture.data_root, fixture.root.join("retained-root")).unwrap();
    let absent = status();
    assert_eq!(absent.decision(), InstallStatusDecision::ReadyFirstLaunch);
    assert_eq!(inspect(absent), Ok(InstallerProductSituation::NotInstalled));
    assert!(!fixture.data_root.exists());
    let manager = fixture.root.join("Applications");
    assert!(!manager.exists());
    let transaction = manager.join(".radishlex-install-incomplete");
    create_directory(&transaction, 0o700);
    assert_eq!(inspect(absent), blocked);
    assert!(transaction.is_dir());
    fs::rename(transaction, fixture.root.join("old-transaction")).unwrap();
    create_directory(&fixture.data_root, 0o700);
    assert_eq!(inspect(absent), blocked);
    assert!(fs::read_dir(&fixture.data_root).unwrap().next().is_none());
}

#[test]
fn bridge_refuses_reauthorization_on_a_replaced_prepared_receipt() {
    let mut fixture = TestFixture::new();
    fixture
        .dispatch(InstallerAction::BeginFirstInstall)
        .unwrap();
    let situation = InstallerProductSituation::NotInstalled;
    let previous = authorize_installer_action(
        inspect_installer_view(&fixture.data_root, fixture.owner_id, situation),
        InstallerAction::ConfirmQuiescence,
        confirmed(),
    )
    .unwrap();
    let path = fixture.data_root.join(".radishlex-install-v1/receipt.json");
    let original = fixture.root.join("retained-receipt");
    fs::rename(&path, &original).unwrap();
    fs::copy(&original, &path).unwrap();
    let replacement = fs::metadata(&path).unwrap().ino();
    let result = dispatch_installer_action(
        &fixture.data_root,
        fixture.owner_id,
        situation,
        previous,
        confirmed(),
        &fixture.store,
        &mut fixture.programs,
        &mut fixture.preflight,
        &mut fixture.operation_ids,
        &mut UnusedUpgradePort,
    );
    assert!(matches!(
        result,
        Err(InstallerBridgeError::Authorization(
            InstallerAuthorizationError::ActionNotOffered
        ))
    ));
    assert_eq!(fs::metadata(&path).unwrap().ino(), replacement);
    assert_eq!(fs::read(&path).unwrap(), fs::read(&original).unwrap());
    assert_eq!(
        fixture.store.load().unwrap().unwrap().state(),
        InstallState::Prepared
    );
}
