#!/usr/bin/env python3
"""Verify a freshly built community DMG before moving it out of staging."""

from __future__ import annotations

import argparse
from pathlib import Path
import plistlib

from historical_community_release import HistoricalReleaseError, _open_input
from historical_installer import INSTALLER, bundle_snapshot, readonly_mount
import product_manifest
import release_identity


def verify_build(carrier: Path, installer: Path) -> None:
    metadata = product_manifest.ProductMetadata.load()
    name = f"{metadata.product_version}-{metadata.build_number}"
    root = product_manifest.REPO_ROOT / "target/macos-release" / name
    if (installer != root / INSTALLER or carrier.parent.parent != root
            or not carrier.parent.name.startswith(".release-dmg.")
            or carrier.name != f"RadishLex-{name}.dmg"):
        raise HistoricalReleaseError("unexpected DMG build inputs")
    with _open_input(carrier, "new community DMG"):
        original = bundle_snapshot(installer)
        with readonly_mount(carrier, root) as mounted:
            app = mounted / INSTALLER
            if list(mounted.iterdir()) != [app] or bundle_snapshot(app) != original:
                raise HistoricalReleaseError("mounted Installer differs from signed original")
            resources = app / "Contents/Resources"
            components = resources / "InstallPayload/Product/Components"
            # Includes strict, deep verification of the shell and its signed bundles.
            release_identity.verify(argparse.Namespace(
                installer_bundle=app,
                manager_bundle=components / "radishlex_manager.app",
                input_method_bundle=components / "RadishLexInputMethod.app",
                identity=resources / "ReleaseIdentity.json",
            ))
        if bundle_snapshot(installer) != original:
            raise HistoricalReleaseError("original Installer changed during verification")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--carrier", type=Path, required=True)
    parser.add_argument("--installer", type=Path, required=True)
    args = parser.parse_args()
    try:
        verify_build(args.carrier, args.installer)
    except HistoricalReleaseError as error:
        raise SystemExit(str(error)) from error
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, plistlib.InvalidFileException) as error:
        raise SystemExit("DMG verification failed; preserve staging and check attachments") from error


if __name__ == "__main__":
    main()
