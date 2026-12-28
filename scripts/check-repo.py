#!/usr/bin/env python3
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

from repository_governance import check_community_governance, check_markdown_links
from validation_process import run_command as run_validation_command
from validation_suites import DEV_RUST_COMMANDS, repository_rust_commands, run_suite, run_reliability_command


REPO_ROOT = Path(__file__).resolve().parents[1]
MAX_COMMITTED_PATH_LENGTH = 180
REQUIRED_FILES = [
    ".cargo/config.toml",
    ".editorconfig",
    ".gitattributes",
    ".gitignore",
    ".github/ISSUE_TEMPLATE/bug-report.yml",
    ".github/ISSUE_TEMPLATE/change-proposal.yml",
    ".github/ISSUE_TEMPLATE/config.yml",
    ".github/PULL_REQUEST_TEMPLATE.md",
    ".github/rulesets/README.md",
    ".github/rulesets/master-protection.json",
    ".github/workflows/dev-check.yml",
    ".github/workflows/pr-check.yml",
    ".github/workflows/release-check.yml",
    ".radish-layout/check.sh",
    ".radish-layout/policy.tsv",
    "AGENTS.md",
    "CLAUDE.md",
    "CODE_OF_CONDUCT.md",
    "CONTRIBUTING.md",
    "Cargo.lock",
    "Cargo.toml",
    "server/sync-server/go.mod",
    "server/sync-server/internal/storage/store.go",
    "server/sync-server/migrations/0001_init.sql",
    "crates/ime-cli/Cargo.toml",
    "crates/ime-cli/src/lib.rs",
    "crates/ime-cli/src/main.rs",
    "LICENSE",
    "README.md",
    "SECURITY.md",
    "crates/ime-core/Cargo.toml",
    "crates/ime-core/src/lib.rs",
    "crates/ime-runtime/Cargo.toml",
    "crates/ime-runtime/src/lib.rs",
    "crates/ime-engine-rime/Cargo.toml",
    "crates/ime-engine-rime/build.rs",
    "crates/ime-engine-rime/src/lib.rs",
    "crates/ime-ffi/src/abi/user_terms.rs",
    "docs/engine-boundary.md",
    "docs/engine-rime-adapter.md",
    "docs/privacy-sync.md",
    "docs/repository-layout.md",
    "docs/roadmap.md",
    "docs/technical-plan.md",
    "docs/macos-product-package-boundary.md",
    "docs/macos-data-upgrade-coordinator.md",
    "docs/macos-installation-transaction.md",
    "docs/macos-installer-app-boundary.md",
    "docs/linux-installation-maintenance-boundary.md",
    "docs/adr/0008-macos-installation-carrier.md",
    "docs/adr/0007-apple-secure-enclave-p256-backend.md",
    "docs/runbooks/apple-secure-enclave-p256-backend.md",
    "docs/runbooks/apple-secure-enclave-key-agreement-backend.md",
    "docs/runbooks/macos-m2-manager-product-acceptance.md",
    "docs/runbooks/macos-installer-user-domain-acceptance.md",
    "docs/runbooks/macos-release-carrier.md",
    "docs/runbooks/linux-l6-package-matrix.md",
    "platforms/macos-imk/Sources/main.m",
    "platforms/macos-imk/Tools/imk_origin.h",
    "platforms/macos-imk/Tools/imk_origin.m",
    "platforms/macos-imk/Tools/imk_origin_main.m",
    "platforms/macos-imk/Tests/contract_entry.c",
    "platforms/macos-imk/Tests/imk_origin_contract.m",
    "platforms/macos-imk/Tools/tis_source_status.m",
    "platforms/macos-imk/Tools/test_data_cleanup.c",
    "platforms/macos-imk/build-bundle.sh",
    "platforms/macos-imk/Tools/cleanup-manager-test-data.sh",
    "platforms/macos-imk/cleanup-user-install.sh",
    "platforms/linux-fcitx5/CMakeLists.txt",
    "platforms/linux-fcitx5/README.md",
    "platforms/linux-fcitx5/dev/Dockerfile",
    "platforms/linux-fcitx5/include/radishlex/linux/ffi_projection.h",
    "platforms/linux-fcitx5/include/radishlex/linux/key_projection.h",
    "platforms/linux-fcitx5/include/radishlex/linux/product_startup.h",
    "platforms/linux-fcitx5/include/radishlex/linux/runtime_layout.h",
    "platforms/linux-fcitx5/include/radishlex/linux/xdg_paths.h",
    "platforms/linux-fcitx5/config/radishlex-addon.conf.in",
    "platforms/linux-fcitx5/config/radishlex.conf.in",
    "platforms/linux-fcitx5/src/fcitx_addon.cpp",
    "platforms/linux-fcitx5/src/fcitx_addon.h",
    "platforms/linux-fcitx5/src/ffi_projection.cpp",
    "platforms/linux-fcitx5/src/key_projection.cpp",
    "platforms/linux-fcitx5/src/linked_ffi_api.cpp",
    "platforms/linux-fcitx5/src/linked_product_startup.cpp",
    "platforms/linux-fcitx5/src/product_startup.cpp",
    "platforms/linux-fcitx5/src/runtime_layout.cpp",
    "platforms/linux-fcitx5/src/xdg_paths.cpp",
    "platforms/linux-fcitx5/tests/ffi_projection_test.cpp",
    "platforms/linux-fcitx5/tests/product_startup_test.cpp",
    "platforms/linux-fcitx5/tests/runtime_layout_test.cpp",
    "platforms/linux-fcitx5/tests/system_runtime_layout_test.cpp",
    "platforms/linux-fcitx5/tests/xdg_paths_test.cpp",
    "platforms/linux-fcitx5/tools/runtime_probe.cpp",
    "tools/linux-acceptance/Cargo.toml",
    "tools/linux-acceptance/README.md",
    "tools/linux-acceptance/src/lib.rs",
    "tools/linux-acceptance/src/command.rs",
    "tools/linux-acceptance/src/controller.rs",
    "tools/linux-acceptance/src/evidence.rs",
    "tools/linux-acceptance/src/process.rs",
    "tools/linux-acceptance/src/scenario.rs",
    "tools/linux-acceptance/src/bin/radishlex-linux-l6-acceptance.rs",
    "platforms/linux-product/Cargo.toml",
    "platforms/linux-product/README.md",
    "platforms/linux-product/src/checkpoint.rs",
    "platforms/linux-product/src/coordinator.rs",
    "platforms/linux-product/src/debian/command.rs",
    "platforms/linux-product/src/debian/mod.rs",
    "platforms/linux-product/src/debian/relationship/archive/ar.rs",
    "platforms/linux-product/src/debian/relationship/archive/mod.rs",
    "platforms/linux-product/src/debian/relationship/archive/tar.rs",
    "platforms/linux-product/src/debian/relationship/archive/tests/fixture.rs",
    "platforms/linux-product/src/debian/relationship/archive/tests/mod.rs",
    "platforms/linux-product/src/debian/relationship/evidence.rs",
    "platforms/linux-product/src/debian/relationship/manifest.rs",
    "platforms/linux-product/src/debian/relationship/mod.rs",
    "platforms/linux-product/src/debian/relationship/status.rs",
    "platforms/linux-product/src/debian/relationship/tests/artifact.rs",
    "platforms/linux-product/src/debian/relationship/tests/helper.rs",
    "platforms/linux-product/src/debian/relationship/tests/mod.rs",
    "platforms/linux-product/src/debian/relationship/tests/status_version.rs",
    "platforms/linux-product/src/debian/relationship/version.rs",
    "platforms/linux-product/src/lib.rs",
    "platforms/linux-product/src/model.rs",
    "platforms/linux-product/src/startup/decision.rs",
    "platforms/linux-product/src/startup/mod.rs",
    "platforms/linux-product/src/startup/read_only_state.rs",
    "platforms/linux-product/src/startup/system_port.rs",
    "platforms/linux-product/src/startup/system_port/manifest.rs",
    "platforms/linux-product/src/startup/tests/core.rs",
    "platforms/linux-product/src/startup/tests/helper.rs",
    "platforms/linux-product/src/startup/tests/mod.rs",
    "platforms/linux-product/src/startup/tests/system.rs",
    "platforms/linux-product/src/startup/types.rs",
    "platforms/linux-product/src/store.rs",
    "platforms/linux-product/src/store/filesystem.rs",
    "platforms/linux-product/src/store/guard.rs",
    "platforms/linux-product/src/store/mode.rs",
    "platforms/linux-product/src/store/operation.rs",
    "platforms/linux-product/src/store_tests.rs",
    "platforms/linux-product/src/system/executor.rs",
    "platforms/linux-product/src/system/host.rs",
    "platforms/linux-product/src/system/mod.rs",
    "platforms/linux-product/src/system/observer.rs",
    "platforms/linux-product/src/system/port.rs",
    "platforms/linux-product/src/system/process.rs",
    "platforms/linux-product/src/bin/radishlex-linux-maintenance.rs",
    "platforms/linux-product/src/bin/radishlex-linux-artifact-verifier.rs",
    "platforms/linux-product/src/tests/core.rs",
    "platforms/linux-product/src/tests/checkpoints.rs",
    "platforms/linux-product/src/tests/helper.rs",
    "platforms/linux-product/src/tests/mod.rs",
    "platforms/linux-product/src/tests/recovery.rs",
    "platforms/linux-product/src/tests/system_port.rs",
    "packaging/linux/l6-release-pair.json",
    "packaging/linux/source-first-candidate.json",
    "packaging/linux/source-first-40-4-candidate.json",
    "packaging/linux/l6-maintenance-refresh.json",
    "platforms/macos-product/UpgradePreflightHost/Sources/RLXUpgradePreflight.h",
    "platforms/macos-product/UpgradePreflightHost/Sources/RLXUpgradePreflight.m",
    "platforms/macos-product/UpgradePreflightHost/Sources/main.m",
    "platforms/macos-product/UpgradePreflightHost/Tests/contract_smoke.m",
    "platforms/macos-product/UpgradePreflightHost/build.sh",
    "platforms/macos-product/UpgradePreflightHost/check.sh",
    "platforms/macos-product/upgrade-coordinator-adapter/Cargo.toml",
    "platforms/macos-product/upgrade-coordinator-adapter/src/lib.rs",
    "platforms/macos-product/upgrade-coordinator-adapter/tests/product_coordination.rs",
    "platforms/macos-product/upgrade-coordinator-adapter/fixtures/qualification.marker",
    "platforms/macos-product/upgrade-coordinator-adapter/fixtures/source-product.json",
    "platforms/macos-product/install-adapter/Cargo.toml",
    "platforms/macos-product/install-adapter/README.md",
    "platforms/macos-product/install-adapter/src/lib.rs",
    "platforms/macos-product/install-adapter/examples/community_origin.rs",
    "platforms/macos-product/install-adapter/src/maintenance.rs",
    "platforms/macos-product/install-adapter/src/maintenance_installer.rs",
    "platforms/macos-product/install-adapter/src/maintenance_tests.rs",
    "platforms/macos-product/install-adapter/src/manifest.rs",
    "platforms/macos-product/install-adapter/src/codesign.rs",
    "platforms/macos-product/install-coordinator-adapter/Cargo.toml",
    "platforms/macos-product/install-coordinator-adapter/README.md",
    "platforms/macos-product/install-coordinator-adapter/src/lib.rs",
    "platforms/macos-product/install-coordinator-adapter/src/tests.rs",
    "platforms/macos-product/installer-driver/Cargo.toml",
    "platforms/macos-product/installer-driver/README.md",
    "platforms/macos-product/installer-driver/src/lib.rs",
    "platforms/macos-product/installer-driver/src/tests.rs",
    "platforms/macos-product/installer-executor/Cargo.toml",
    "platforms/macos-product/installer-executor/README.md",
    "platforms/macos-product/installer-executor/src/lib.rs",
    "platforms/macos-product/installer-executor/src/ordinary_maintenance.rs",
    "platforms/macos-product/installer-executor/src/tests/maintenance.rs",
    "platforms/macos-product/installer-executor/src/tests.rs",
    "platforms/macos-product/installer-bridge/Cargo.toml",
    "platforms/macos-product/installer-bridge/README.md",
    "platforms/macos-product/installer-bridge/include/radishlex_installer_bridge.h",
    "platforms/macos-product/installer-bridge/src/lib.rs",
    "platforms/macos-product/installer-bridge/src/maintenance.rs",
    "platforms/macos-product/installer-bridge/src/maintenance_tests.rs",
    "platforms/macos-product/installer-bridge/src/tests.rs",
    "platforms/macos-product/InstallerApp/README.md",
    "platforms/macos-product/InstallerApp/Resources/Info.plist.in",
    "platforms/macos-product/InstallerApp/Sources/RLXInstallerApplicationMenu.h",
    "platforms/macos-product/InstallerApp/Sources/RLXInstallerApplicationMenu.m",
    "platforms/macos-product/InstallerApp/Sources/RLXInstallerPresentation.h",
    "platforms/macos-product/InstallerApp/Sources/RLXInstallerPresentation.m",
    "platforms/macos-product/InstallerApp/Sources/RLXInstallerBridge.h",
    "platforms/macos-product/InstallerApp/Sources/RLXInstallerBridge.m",
    "platforms/macos-product/InstallerApp/Sources/main.m",
    "platforms/macos-product/InstallerApp/Tests/presentation_contract.m",
    "platforms/macos-product/InstallerApp/build.sh",
    "platforms/macos-product/InstallerApp/check.sh",
    "scripts/check-android-target.py",
    "scripts/check-android-target.sh",
    "scripts/check-docs.py",
    "scripts/check-docs.sh",
    "scripts/check-manager-ffi-smoke.sh",
    "scripts/check-manager-product.sh",
    "scripts/check-linux-fcitx5.sh",
    "scripts/check-linux-product-metadata.sh",
    "scripts/check-linux-product-layout.sh",
    "scripts/check-linux-deb-artifact.sh",
    "scripts/check-linux-package-transaction.sh",
    "scripts/check-linux-startup-gate.sh",
    "scripts/check-linux-l6-contract.sh",
    "scripts/check-linux-l6-controller.sh",
    "scripts/check-linux-l6-release-pair.sh",
    "scripts/check-linux-source-first.sh",
    "scripts/linux-product/source_first.py",
    "scripts/linux-product/source_first_contract.py",
    "scripts/linux-product/source_first_io.py",
    "scripts/linux-product/source_first_stage.py",
    "scripts/linux-product/test_source_first.py",
    "scripts/linux-product/test_source_first_history.py",
    "scripts/linux-product/source_first_build.py",
    "scripts/linux-product/source_first_capture.py",
    "scripts/linux-product/source_first_process.py",
    "scripts/linux-product/test_source_first_pipeline.py",
    "scripts/check-linux-l6-maintenance-refresh.sh",
    "scripts/build-linux-product-addon-stage.sh",
    "scripts/build-linux-deb-artifact.sh",
    "scripts/build-linux-l6-release-pair.sh",
    "scripts/build-linux-l6-maintenance-refresh.sh",
    "scripts/linux-product/l6_contract.py",
    "scripts/linux-product/l6_guest_case_contract.py",
    "scripts/linux-product/l6_utm_start_once.py",
    "scripts/linux-product/l6_utm_clone_once.py",
    "scripts/linux-product/l6_upgrade_quiesced_registration_shell.py",
    "scripts/linux-product/l6_upgrade_quiesced_registration_shell_bindings.py",
    "scripts/linux-product/l6_upgrade_quiesced_registration_shell.applescript",
    "scripts/linux-product/l6_upgrade_quiesced_clone_front_door.py",
    "scripts/linux-product/l6_upgrade_quiesced_clone_bindings.py",
    "scripts/linux-product/l6_utm_launch_diagnostics.py",
    "scripts/linux-product/l6_utm_launch_diagnostic_bindings.py",
    "scripts/linux-product/l6_utm_launch_transport_v2.py",
    "scripts/linux-product/l6_utm_launch_transport_bindings.py",
    "scripts/linux-product/l6_utm_launch_prepared_bindings.py",
    "scripts/linux-product/l6_utm_launch_transport_v2.applescript",
    "scripts/linux-product/l6_utm_guest_network_ready.py",
    "scripts/linux-product/l6_v4_guest_network_ready.sh",
    "scripts/linux-product/l6_utm_canonical_input_transfer.py",
    "scripts/linux-product/l6_utm_canonical_input_bindings.py",
    "scripts/linux-product/l6_v4_canonical_input_install.py",
    "scripts/linux-product/l6_utm_canonical_input_resolution.py",
    "scripts/linux-product/l6_utm_canonical_input_resolution_bindings.py",
    "scripts/linux-product/l6_utm_canonical_input_resolution_evidence.py",
    "scripts/linux-product/l6_v4_canonical_input_resolution_probe.py",
    "scripts/linux-product/l6_utm_canonical_input_preflight.py",
    "scripts/linux-product/l6_utm_canonical_input_preflight_bindings.py",
    "scripts/linux-product/l6_v4_canonical_input_preflight_probe.py",
    "scripts/linux-product/l6_utm_install_artifacts_staged_checkpoint.py",
    "scripts/linux-product/l6_utm_install_artifacts_staged_checkpoint_bindings.py",
    "scripts/linux-product/l6_utm_install_artifacts_staged_checkpoint_evidence.py",
    "scripts/linux-product/l6_v4_install_artifacts_staged_checkpoint_driver.py",
    "scripts/linux-product/l6_utm_install_artifacts_staged_resume.py",
    "scripts/linux-product/l6_utm_install_artifacts_staged_resume_bindings.py",
    "scripts/linux-product/l6_utm_install_artifacts_staged_resume_evidence.py",
    "scripts/linux-product/l6_v4_install_artifacts_staged_resume_driver.py",
    "scripts/linux-product/l6_v4_canonical_input_bundle.py",
    "scripts/linux-product/l6_controller_contract.py",
    "scripts/linux-product/l6_release_pair.py",
    "scripts/linux-product/l6_maintenance_refresh.py",
    "scripts/linux-product/l6_maintenance_refresh_environment.py",
    "scripts/linux-product/l6_maintenance_refresh_io.py",
    "scripts/linux-product/l6_source_anchor.py",
    "scripts/linux-product/l6_release_pair_contract.py",
    "scripts/linux-product/l6_maintenance_refresh_contract.py",
    "scripts/linux-product/product_metadata.py",
    "scripts/linux-product/source_contract.py",
    "scripts/linux-product/test_startup_gate_order.py",
    "scripts/linux-product/rootfs.py",
    "scripts/linux-product/deb_artifact.py",
    "scripts/linux-product/test_product_metadata.py",
    "scripts/linux-product/test_rootfs.py",
    "scripts/linux-product/test_deb_artifact.py",
    "scripts/linux-product/test_l6_contract.py",
    "scripts/linux-product/test_l6_guest_case_contract.py",
    "scripts/linux-product/test_l6_utm_start_once.py",
    "scripts/linux-product/test_l6_utm_clone_once.py",
    "scripts/linux-product/test_l6_upgrade_quiesced_clone_front_door.py",
    "scripts/linux-product/test_l6_upgrade_quiesced_registration_shell.py",
    "scripts/linux-product/test_l6_utm_launch_diagnostics.py",
    "scripts/linux-product/test_l6_utm_launch_diagnostics_v5.py",
    "scripts/linux-product/test_l6_utm_launch_diagnostics_v6.py",
    "scripts/linux-product/test_l6_utm_launch_diagnostics_v7.py",
    "scripts/linux-product/test_l6_utm_launch_transport_v2.py",
    "scripts/linux-product/test_l6_utm_launch_prepared_bindings.py",
    "scripts/linux-product/test_l6_utm_guest_network_ready.py",
    "scripts/linux-product/test_l6_utm_canonical_input_transfer.py",
    "scripts/linux-product/test_l6_utm_canonical_input_resolution.py",
    "scripts/linux-product/test_l6_v4_canonical_input_resolution_probe.py",
    "scripts/linux-product/test_l6_utm_canonical_input_preflight.py",
    "scripts/linux-product/test_l6_v4_canonical_input_preflight_probe.py",
    "scripts/linux-product/test_l6_utm_install_artifacts_staged_checkpoint.py",
    "scripts/linux-product/test_l6_v4_install_artifacts_staged_checkpoint_driver.py",
    "scripts/linux-product/test_l6_utm_install_artifacts_staged_resume.py",
    "scripts/linux-product/test_l6_v4_install_artifacts_staged_resume_driver.py",
    "scripts/linux-product/test_l6_v4_canonical_input_bundle.py",
    "scripts/linux-product/test_l6_controller_contract.py",
    "scripts/linux-product/test_l6_release_pair.py",
    "scripts/linux-product/test_l6_release_pair_contract.py",
    "scripts/linux-product/test_l6_maintenance_refresh.py",
    "scripts/linux-product/test_l6_maintenance_refresh_contract.py",
    "scripts/build-manager-linux-product.sh",
    "scripts/check-manager-linux-product.sh",
    "scripts/build-linux-fcitx5-container.sh",
    "scripts/build-macos-product.sh",
    "scripts/build-macos-install-payload.sh",
    "scripts/build-macos-release-installer.sh",
    "scripts/build-macos-release-dmg.sh",
    "scripts/notarize-macos-release-dmg.sh",
    "scripts/macos-product/release_identity.py",
    "scripts/macos-product/test_release_identity.py",
    "scripts/macos-product/community_release.py",
    "scripts/macos-product/test_community_release.py",
    "scripts/macos-product/historical_community_release.py",
    "scripts/macos-product/test_historical_community_release.py",
    "scripts/macos-product/historical_installer.py",
    "scripts/macos-product/test_historical_installer.py",
    "scripts/macos-product/release_image.py",
    "scripts/macos-product/test_release_image.py",
    "scripts/macos-product/test_release_dmg_build.py",
    "scripts/macos-product/release_carrier.py",
    "scripts/macos-product/test_release_carrier.py",
    "scripts/check-macos-product-metadata.sh",
    "scripts/check-macos-install-layout.sh",
    "scripts/check-macos-install-adapter.sh",
    "scripts/check-macos-install-coordinator.sh",
    "scripts/check-macos-installer.sh",
    "scripts/check-macos-release-carrier.sh",
    "scripts/check-product-install-core.sh",
    "scripts/check-macos-upgrade-preflight.sh",
    "scripts/check-macos-upgrade-coordinator.sh",
    "scripts/check-macos-upgrade-product-coordination.sh",
    "scripts/check-manager.sh",
    "scripts/build-manager-macos-product.sh",
    "scripts/build-manager-macos-dpk-qualified-product.sh",
    "scripts/embed-manager-native-library.sh",
    "scripts/check-macos-imk.sh",
    "scripts/check-macos-imk-native.sh",
    "scripts/verify-macos-imk-origin.sh",
    "scripts/cleanup-macos-m2-manager-test-data.sh",
    "scripts/cleanup-macos-imk.sh",
    "scripts/run-manager-apple-secure-enclave-p256-product-smoke.sh",
    "scripts/run-manager-apple-secure-enclave-key-agreement-product-smoke.sh",
    "scripts/macos-imk/contract_metadata.py",
    "scripts/macos-imk/test_contract_metadata.py",
    "scripts/macos-imk/registration_isolation.py",
    "scripts/macos-imk/test_registration_isolation.py",
    "scripts/macos-imk/fresh_userdb.py",
    "scripts/macos-imk/test_fresh_userdb.py",
    "scripts/macos-imk/restart_identity.py",
    "scripts/macos-imk/test_restart_identity.py",
    "scripts/macos-imk/restart_capture.py",
    "scripts/macos-imk/restart_darwin.py",
    "scripts/macos-imk/restart_files.py",
    "scripts/macos-imk/test_restart_capture.py",
    "scripts/macos-imk/restart_records.py",
    "scripts/macos-imk/restart_lifecycle.py",
    "scripts/macos-imk/test_restart_lifecycle.py",
    "scripts/macos-imk/restart_handles.py",
    "scripts/macos-imk/test_restart_handles.py",
    "scripts/macos-imk/restart_custody.py",
    "scripts/macos-imk/test_restart_custody.py",
    "scripts/macos-imk/native_manifest.py",
    "scripts/macos-imk/test_native_manifest.py",
    "scripts/macos-imk/verify_origin.py",
    "scripts/macos-imk/test_verify_origin.py",
    "scripts/macos-product/product_manifest.py",
    "scripts/macos-product/test_product_manifest.py",
    "scripts/macos-product/install_layout.py",
    "scripts/macos-product/test_install_layout.py",
    "scripts/prepare-rime-product-data.sh",
    "scripts/rime-product/product_data.py",
    "scripts/rime-product/test_product_data.py",
    "version.json",
    "packaging/macos/product.json",
    "packaging/macos/install-layout.json",
    "packaging/macos/README.md",
    "packaging/linux/README.md",
    "packaging/linux/product.json",
    "packaging/linux/install-layout.json",
    "packaging/linux/l6-matrix.json",
    "packaging/linux/debian/control.in",
    "packaging/linux/debian/artifact.json",
    "packaging/linux/assets/dev.radishlex.radishlexManager.desktop",
    "packaging/linux/assets/radishlex.svg",
    "packaging/rime/README.md",
    "packaging/rime/product-rime-data.json",
    "packaging/rime/data/default.yaml",
    "packaging/rime/data/radishlex_pinyin.schema.yaml",
    "packaging/rime/data/pinyin_simp.dict.yaml",
    "packaging/rime/licenses/rime-pinyin-simp/LICENSE",
    "packaging/rime/licenses/rime-pinyin-simp/AUTHORS",
    "crates/ime-product-install/Cargo.toml",
    "crates/ime-product-install/README.md",
    "crates/ime-product-install/src/lib.rs",
    "crates/ime-product-install/src/filesystem.rs",
    "scripts/check-repo.py",
    "scripts/check-repo.sh",
    "scripts/repository_governance.py",
    "scripts/doc_sync_routes.py",
    "scripts/test_repository_sync_routes.py",
    "scripts/test_repository_checkers.py",
    "scripts/test_repository_governance.py",
    "scripts/check-sync-deployment-evidence.py",
    "scripts/check-sync-deployment-evidence.sh",
    "scripts/check-sync-server-deployment-rehearsal.py",
    "scripts/check-sync-server-deployment-rehearsal.sh",
    "scripts/check-sync-server-local-https.py",
    "scripts/check-sync-server-local-https.sh",
    "scripts/check-sync-server-connection-health.py",
    "scripts/check-sync-server-connection-health.sh",
    "scripts/check-text-files.py",
    "scripts/check-text-files.sh",
    "scripts/validation_process.py",
    "scripts/validation_suites.py",
    "scripts/validation_impact.py",
    "scripts/reliability-cases.json",
    "scripts/test_repository_impact.py",
    ".github/workflows/quality.yml",
    "scripts/test_repository_validation.py",
    "tests/fixtures/sync-deployment-evidence-valid.txt",
    "apps/radishlex-manager/README.md",
    "apps/radishlex-manager/pubspec.yaml",
    "apps/radishlex-manager/lib/main.dart",
    "apps/radishlex-manager/lib/src/bridge/manager_platform_control.dart",
    "apps/radishlex-manager/lib/src/bridge/method_channel_manager_platform_control.dart",
    "apps/radishlex-manager/macos/Runner/MainFlutterWindow.swift",
    "apps/radishlex-manager/macos/Runner/DPKQualification.entitlements",
    "apps/radishlex-manager/tool/ffi_bridge_smoke.dart",
    "apps/radishlex-manager/test/widget_test.dart",
]
PR_QUALITY_COMPONENTS = {
    "Repo Hygiene",
    "Rust Quality (ubuntu-24.04)",
    "Build macOS Installer Payload",
    "Flutter Manager",
    "Go Quality",
}
REQUIRED_STATUS_CHECKS = {"Candidate Quality"}
CONVENTIONAL_COMMIT_PATTERN = "^(feat|fix|docs|refactor|test|chore|ci|build|perf|revert)(\\([a-z0-9._/-]+\\))?!?: .+"


def run_script(script_name: str, args: list[str] | None = None) -> None:
    command = [sys.executable, str(REPO_ROOT / "scripts" / script_name)]
    if args:
        command.extend(args)
    run_command(command)


def run_command(command: list[str], cwd: Path = REPO_ROOT) -> None:
    run_validation_command(command, cwd)


def read_text(relative_path: str) -> str:
    return (REPO_ROOT / relative_path).read_text(encoding="utf-8")


def load_json(relative_path: str) -> Any:
    try:
        return json.loads(read_text(relative_path))
    except Exception as exc:
        raise SystemExit(f"failed to parse {relative_path}: {exc}") from exc


def check_required_files() -> None:
    for relative_path in REQUIRED_FILES:
        if not (REPO_ROOT / relative_path).is_file():
            raise SystemExit(f"missing required file: {relative_path}")


def check_repository_governance() -> None:
    paths = iter_repository_paths()
    errors = check_community_governance(REPO_ROOT)
    errors.extend(check_markdown_links(REPO_ROOT, paths))
    if errors:
        detail = "\n".join(f"- {error}" for error in errors)
        raise SystemExit(f"repository governance checks failed:\n{detail}")


def check_repository_checker_tests() -> None:
    run_command(
        [
            sys.executable,
            "-m",
            "unittest",
            "discover",
            "-s",
            str(REPO_ROOT / "scripts"),
            "-p",
            "test_repository_*.py",
        ]
    )


CLAUDE_POINTER = "# Claude Code Entry\n\nSee @AGENTS.md\n"


def check_collaboration_docs() -> None:
    agents = read_text("AGENTS.md")
    claude = read_text("CLAUDE.md")
    if claude != CLAUDE_POINTER:
        raise SystemExit("CLAUDE.md must match the @AGENTS.md pointer template")

    required_phrases = [
        "RadishLex Source-Available License",
        "P0 数据永不同步",
        "Engine 边界约束",
        "不要把 RadishLex 做成云端实时输入法 API",
    ]
    for phrase in required_phrases:
        if phrase not in agents:
            raise SystemExit(f"AGENTS.md is missing required collaboration phrase: {phrase}")


def check_license_wording() -> None:
    readme = read_text("README.md")
    forbidden_phrases = [
        "开源中文输入系统",
    ]
    for phrase in forbidden_phrases:
        if phrase in readme:
            raise SystemExit(f"README.md uses license-conflicting wording: {phrase}")

    if "源代码可见中文输入系统" not in readme:
        raise SystemExit("README.md should describe RadishLex as a source-available input system")


def check_manager_product_runtime_contract() -> None:
    factory = read_text(
        "apps/radishlex-manager/lib/src/bridge/manager_bridge_factory.dart"
    )
    for phrase in (
        "defaultValue: 'product'",
        "ManagerRuntimeMode.demo",
        "UnavailableManagerBridge",
        "MethodChannelManagerPlatformControl",
    ):
        if phrase not in factory:
            raise SystemExit(f"manager product bootstrap is missing contract phrase: {phrase}")
    if "Platform.environment" in factory or "fixture_fallback" in factory:
        raise SystemExit("manager product bootstrap must not use environment or fixture fallback")

    swift_bridge = read_text(
        "apps/radishlex-manager/macos/Runner/MainFlutterWindow.swift"
    )
    for phrase in (
        "FileManager.default",
        "libradishlex_ime_ffi.dylib",
        "CFPreferencesCopyValue",
        "CFPreferencesSetValue",
        "CFPreferencesSynchronize",
        "restorePrivacyModeState",
        "kCFPreferencesCurrentUser",
        "kCFPreferencesAnyHost",
        "lstat",
        ".posixPermissions: 0o700",
        ".posixPermissions: 0o600",
    ):
        if phrase not in swift_bridge:
            raise SystemExit(f"manager macOS runtime bridge is missing contract phrase: {phrase}")

    for entitlements_path in (
        "apps/radishlex-manager/macos/Runner/DebugProfile.entitlements",
        "apps/radishlex-manager/macos/Runner/Release.entitlements",
    ):
        if "com.apple.security.app-sandbox" in read_text(entitlements_path):
            raise SystemExit(f"M2 manager must not enable App Sandbox: {entitlements_path}")

    xcode_project = read_text(
        "apps/radishlex-manager/macos/Runner.xcodeproj/project.pbxproj"
    )
    if "Embed RadishLex Native Library" not in xcode_project:
        raise SystemExit("manager Xcode target must embed the RadishLex native library")

    embed_script = read_text("scripts/embed-manager-native-library.sh")
    for symbol in (
        "_radishlex_ffi_contract",
        "_radishlex_manager_sync_product_status",
        "_radishlex_apple_secure_enclave_key_agreement_product_status",
        "_radishlex_apple_secure_enclave_key_agreement_product_smoke",
        "_radishlex_userdb_deleted_terms_new",
        "_radishlex_userdb_restore_term",
    ):
        if symbol not in embed_script:
            raise SystemExit(f"manager native bundle gate is missing symbol: {symbol}")

    linux_product_build = read_text("scripts/build-manager-linux-product.sh")
    for symbol in (
        "radishlex_ffi_contract",
        "radishlex_userdb_terms_new",
        "radishlex_userdb_learning_status",
        "radishlex_userdb_rank_explain_new",
        "radishlex_manager_sync_product_status",
        "radishlex_linux_product_startup_gate",
        "radishlex_manager_sync_qualification_start",
    ):
        if symbol not in linux_product_build:
            raise SystemExit(
                f"manager Linux native bundle gate is missing symbol: {symbol}"
            )


def check_macos_product_metadata() -> None:
    run_command([str(REPO_ROOT / "scripts/check-macos-product-metadata.sh")])





def check_macos_installer() -> None:
    if sys.platform != "darwin":
        return
    run_suite("macos-installer", "native")


def check_macos_release_carrier() -> None:
    run_command([str(REPO_ROOT / "scripts/check-macos-release-carrier.sh")])


def check_macos_upgrade_preflight() -> None:
    if sys.platform != "darwin":
        return
    run_suite("macos-upgrade-coordinator", "native")


def check_linux_fcitx5() -> None:
    run_command([str(REPO_ROOT / "scripts/check-linux-fcitx5.sh")])


def check_linux_product_layout() -> None:
    run_command([str(REPO_ROOT / "scripts/check-linux-product-layout.sh")])


def check_linux_deb_artifact() -> None:
    run_command([str(REPO_ROOT / "scripts/check-linux-deb-artifact.sh")])




def check_linux_l6_contract() -> None:
    run_command([str(REPO_ROOT / "scripts/check-linux-l6-contract.sh")])



def check_linux_l6_release_pair() -> None:
    run_command([str(REPO_ROOT / "scripts/check-linux-l6-release-pair.sh")])


def check_linux_l6_maintenance_refresh() -> None:
    run_command([str(REPO_ROOT / "scripts/check-linux-l6-maintenance-refresh.sh")])


def check_linux_source_first() -> None:
    run_command([str(REPO_ROOT / "scripts/check-linux-source-first.sh")])


def required_status_contexts(ruleset: dict[str, Any]) -> set[str]:
    for rule in ruleset.get("rules", []):
        if rule.get("type") != "required_status_checks":
            continue
        checks = rule.get("parameters", {}).get("required_status_checks", [])
        return {str(check.get("context")) for check in checks}
    return set()


def commit_message_pattern(ruleset: dict[str, Any]) -> str | None:
    for rule in ruleset.get("rules", []):
        if rule.get("type") == "commit_message_pattern":
            return str(rule.get("parameters", {}).get("pattern"))
    return None


def check_ruleset_and_workflows() -> None:
    ruleset = load_json(".github/rulesets/master-protection.json")
    if ruleset.get("target") != "branch":
        raise SystemExit("master-protection ruleset must target branch")
    if ruleset.get("enforcement") != "active":
        raise SystemExit("master-protection ruleset must be active")

    include_refs = set(ruleset.get("conditions", {}).get("ref_name", {}).get("include", []))
    if {"refs/heads/master", "refs/heads/main"} - include_refs:
        raise SystemExit("master-protection ruleset must include refs/heads/master and refs/heads/main")

    contexts = required_status_contexts(ruleset)
    if contexts != REQUIRED_STATUS_CHECKS:
        raise SystemExit(
            "ruleset required checks mismatch: "
            f"expected {sorted(REQUIRED_STATUS_CHECKS)}, got {sorted(contexts)}"
        )

    if commit_message_pattern(ruleset) != CONVENTIONAL_COMMIT_PATTERN:
        raise SystemExit("ruleset conventional commit pattern does not match repository convention")

    pull_request_rule = next(
        (rule for rule in ruleset.get("rules", []) if rule.get("type") == "pull_request"),
        None,
    )
    approving_review_count = (pull_request_rule or {}).get("parameters", {}).get(
        "required_approving_review_count"
    )
    if approving_review_count != 0:
        raise SystemExit("ruleset must not require extra approval during single-maintainer stage")

    dev_workflow = read_text(".github/workflows/dev-check.yml")
    pr_workflow = read_text(".github/workflows/pr-check.yml")
    quality_workflow = read_text(".github/workflows/quality.yml")
    release_workflow = read_text(".github/workflows/release-check.yml")
    for context in PR_QUALITY_COMPONENTS:
        if f"name: {context}" not in quality_workflow:
            raise SystemExit(f"shared quality workflow is missing {context}")
    for phrase in ("name: Dev Checks", "pull_request:\n    branches:\n      - dev\n\n",
                   "name: Dev Quality", "timeout-minutes: 10", "fetch-depth: 0",
                   './scripts/check-repo.sh --component dev --pr-diff "$BASE_SHA" "$HEAD_SHA"'):
        if phrase not in dev_workflow:
            raise SystemExit(f"dev workflow contract missing: {phrase}")
    if any(trigger in dev_workflow for trigger in ("push:", "workflow_dispatch:", "name: Candidate Quality")):
        raise SystemExit("Dev Checks must use a separate status and only run for dev pull requests")
    for phrase in ("name: PR Checks", "pull_request:\n    branches:\n      - master\n\n",
                   "name: Candidate Quality", "needs: [plan, quality]",
                   "./.github/workflows/quality.yml", "validation_impact.py plan",
                   'QUALITY_RESULT: ${{ needs.quality.result }}',
                   'LOCAL_RELIABILITY_REQUIRED: ${{ needs.plan.outputs.reliability }}',
                   '[ "$QUALITY_RESULT" = success ]'):
        if phrase not in pr_workflow:
            raise SystemExit(f"PR workflow contract missing: {phrase}")
    if "push:" in pr_workflow or "workflow_dispatch:" in pr_workflow:
        raise SystemExit("PR Checks must only run for pull requests")
    for phrase in ("workflow_call:", "validation_impact.py aggregate", "if: always()",
                   'QUALITY_RESULTS: ${{ toJSON(needs) }}',
                   "needs: [hygiene, rust-linux, macos-package, manager, go]",
                   "./scripts/build-macos-product.sh", "./scripts/build-macos-install-payload.sh"):
        if phrase not in quality_workflow:
            raise SystemExit(f"shared quality contract missing: {phrase}")
    for tag_pattern in ('"v*-dev"', '"v*-test"', '"v*-release"'):
        if tag_pattern not in release_workflow:
            raise SystemExit(f"release workflow is missing {tag_pattern}")
    if quality_workflow.count("    runs-on: macos-") != 1 or not re.search(
        r"(?m)^  macos-package:\n    name: Build macOS Installer Payload\n    runs-on: macos-",
        quality_workflow,
    ):
        raise SystemExit("shared quality must reserve the macOS runner for the installer payload")
    package = quality_workflow.split("  macos-package:\n", 1)[1].split("\n  manager:", 1)[0]
    if "check-repo.sh" in package:
        raise SystemExit("macOS native regression checks must run locally")
    if "./.github/workflows/quality.yml" not in release_workflow:
        raise SystemExit("release quality contract must call the shared workflow")
    if any(trigger in release_workflow for trigger in ("pull_request:", "branches:", "workflow_dispatch:")):
        raise SystemExit("Release Checks must only run for release tags")


def iter_repository_paths() -> list[Path]:
    result = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard"],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise SystemExit("failed to list repository files")
    return [Path(line) for line in result.stdout.splitlines() if line.strip()]


def check_path_budget() -> None:
    for path in iter_repository_paths():
        relative_path = path.as_posix()
        if len(relative_path) > MAX_COMMITTED_PATH_LENGTH:
            raise SystemExit(
                "repository path exceeds path budget "
                f"({MAX_COMMITTED_PATH_LENGTH}): {relative_path}"
            )




def check_deployment_evidence() -> None:
    run_script("check-sync-deployment-evidence.py", ["--self-test"])


def check_sync_deployment_hardening() -> None:
    production_compose = read_text("deploy/sync-server/docker-compose.yaml")
    for phrase in (
        'user: "${RADISHLEX_SYNC_RUNTIME_UID:-10001}:${RADISHLEX_SYNC_RUNTIME_GID:-10001}"',
        "read_only: true",
        "cap_drop:\n      - ALL",
        "no-new-privileges:true",
        '"${RADISHLEX_SYNC_BIND:-127.0.0.1}:${RADISHLEX_SYNC_PORT:-7319}:7319"',
    ):
        if phrase not in production_compose:
            raise SystemExit(f"production sync compose is missing hardening contract: {phrase}")

    dockerfile = read_text("server/sync-server/Dockerfile")
    if "USER 10001:10001" not in dockerfile:
        raise SystemExit("sync server runtime image must use the fixed non-root identity")

    private_storage = read_text("server/sync-server/internal/runtime/private_storage.go")
    for phrase in ("0o700", "0o600", "os.Lstat", "os.ModeSymlink", "os.Chmod"):
        if phrase not in private_storage:
            raise SystemExit(f"sync private storage gate is missing contract phrase: {phrase}")

    rehearsal = read_text("scripts/check-sync-server-deployment-rehearsal.py")
    for phrase in ("runtime_identity()", "0o700", "0o600", "assert_backup_safe", "refuses to run the sync container as root"):
        if phrase not in rehearsal:
            raise SystemExit(f"sync deployment rehearsal is missing hardening contract: {phrase}")


def check_sync_connection_health() -> None:
    run_script("check-sync-server-connection-health.py", ["--self-test"])


def check_sync_local_https() -> None:
    run_script("check-sync-server-local-https.py", ["--self-test"])


ROUTINE_COMPONENTS = ("hygiene", "rust", "contracts", "go", "manager")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="RadishLex quality components; reliability is an explicit specialist.")
    parser.add_argument("--component", choices=(*ROUTINE_COMPONENTS, "reliability", "dev"))
    parser.add_argument("--pr-diff", nargs=2, metavar=("BASE", "HEAD"),
                        help="Check the PR merge-base diff for the dev component instead of local changes.")
    parser.add_argument("--plan", action="store_true", help="Show command ownership without executing validation.")
    args = parser.parse_args()
    if args.pr_diff and (args.component != "dev" or not all(
        re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", sha) for sha in args.pr_diff
    )):
        parser.error("--pr-diff requires --component dev and complete base and head commit SHAs")
    return args


def check_hygiene() -> None:
    run_script("check-text-files.py", [str(REPO_ROOT)])
    run_script("check-docs.py", [str(REPO_ROOT)])
    check_required_files()
    check_repository_governance()
    check_repository_checker_tests()
    check_collaboration_docs()
    check_license_wording()
    check_ruleset_and_workflows()
    check_path_budget()


def check_contracts() -> None:
    check_manager_product_runtime_contract()
    check_macos_product_metadata()
    check_macos_installer()
    check_macos_release_carrier()
    check_macos_upgrade_preflight()
    check_linux_fcitx5()
    check_linux_product_layout()
    check_linux_deb_artifact()
    # Rust defaults belong to the workspace; the L6 feature variant belongs
    # to Rust quality. L6 contract already owns controller Python checks.
    check_linux_l6_contract()
    check_linux_l6_release_pair()
    check_linux_l6_maintenance_refresh()
    check_linux_source_first()
    run_script("linux-product/test_startup_gate_order.py")
    check_deployment_evidence()
    check_sync_deployment_hardening()
    check_sync_connection_health()
    check_sync_local_https()


def run_component(name: str) -> None:
    if name == "hygiene":
        check_hygiene()
    elif name == "rust":
        for phase in ("static", "tests"):
            for command in repository_rust_commands(sys.platform, phase):
                run_command(command)
    elif name == "contracts":
        check_contracts()
    elif name == "go":
        directory = REPO_ROOT / "server/sync-server"
        unformatted = run_validation_command(["gofmt", "-l", "."], directory, capture=True)
        if unformatted:
            raise SystemExit(f"Go formatting differs:\n{unformatted}")
        run_command(["go", "vet", "./..."], directory)
        run_command(["go", "test", "-race", "./..."], directory)
    elif name == "manager":
        directory = REPO_ROOT / "apps/radishlex-manager"
        run_command(["dart", "format", "--output=none", "--set-exit-if-changed", "."], directory)
        run_command(["flutter", "analyze", "--no-pub"], directory)
        run_command(["flutter", "test", "--no-pub"], directory)
    elif name == "reliability":
        if sys.platform != "darwin":
            raise SystemExit("macOS is required for the local recovery specialist")
        for command in repository_rust_commands(sys.platform, "reliability-static"):
            run_command(command)
        for command in repository_rust_commands(sys.platform, "reliability"):
            run_reliability_command(command)
    else:
        raise ValueError(name)
    print(f"Quality component {name} passed.", flush=True)


def main() -> int:
    started = time.monotonic()
    args = parse_args()
    if args.component == "dev":
        diff_ref = "...".join(args.pr_diff) if args.pr_diff else "HEAD"
        diff_command = ["git", "diff", "--check", diff_ref, "--"]
        if args.plan:
            print("Dev checks: diff whitespace, hygiene, Rust static and selected tests, Go, Manager.")
            for command in [diff_command, *DEV_RUST_COMMANDS]:
                print("  " + " ".join(command))
            return 0
        run_command(diff_command)
        run_component("hygiene")
        for command in DEV_RUST_COMMANDS:
            run_command(command)
        run_component("go")
        run_component("manager")
        print(f"Dev checks passed in {time.monotonic() - started:.2f}s.", flush=True)
        return 0
    selected = (args.component,) if args.component else ROUTINE_COMPONENTS
    if args.plan:
        print("Selected components: " + ", ".join(selected))
        print("Reliability: explicit specialist; required by affected PRs and release candidates.")
        phases = []
        if "rust" in selected:
            phases += ["static", "tests"]
        if "reliability" in selected:
            phases += ["reliability-static", "reliability"]
        for phase in phases:
            print(f"Rust {phase}:")
            for command in repository_rust_commands(sys.platform, phase):
                print("  " + " ".join(command))
        if "hygiene" in selected:
            print("Hygiene: text/docs/governance/checker self-tests.")
        if "contracts" in selected:
            print("Contracts: native macOS plus repository-only Linux/packaging/sync contracts.")
        if "go" in selected:
            print("Go: format/vet/race once.")
        if "manager" in selected:
            print("Manager: format/analyze/test, no dependency resolution.")
        return 0
    for component in selected:
        run_component(component)
    if not args.component:
        print("Routine repository gate passed; reliability and real-system qualification are separate.")
    print(f"Repository checks elapsed: {time.monotonic() - started:.2f}s", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
