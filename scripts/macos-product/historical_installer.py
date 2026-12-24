#!/usr/bin/env python3
"""Compare a read-only historical DMG with independently preserved signed originals."""

from __future__ import annotations

import argparse
from contextlib import contextmanager
from dataclasses import replace
import hashlib
import json
import os
from pathlib import Path
import plistlib
import stat
import subprocess
import tempfile
from typing import Iterator

import community_release
import historical_community_release as history
from historical_community_release import HistoricalReleaseError, ReleaseRecord
import install_layout as layout
import product_manifest
import release_identity as signing


INSTALLER = "RadishLex Installer.app"
EXECUTABLE = "RadishLex Installer"
IDS = signing.EXPECTED_BUNDLE_IDS
Tree = tuple[str, dict[str, int]]
FileIdentities = dict[Path, tuple[int, ...]]


def _require(ok: bool, message: str) -> None:
    if not ok:
        raise HistoricalReleaseError(message)


def _directory(path: Path) -> None:
    _require(path.is_absolute() and path.resolve(strict=True) == path and path.is_dir(),
             "expected a physical directory")


def _field(value: bytes) -> bytes:
    return len(value).to_bytes(8, "big") + value


def bundle_snapshot(root: Path, identities: FileIdentities | None = None) -> Tree:
    """Use the native InstallAdapter radishlex-bundle-tree-v1 encoding.

    Compare directories and modes separately, including empty directories.
    """
    _directory(root)
    root_info = root.lstat()
    _require(stat.S_ISDIR(root_info.st_mode) and not root_info.st_mode & 0o022,
             "unsafe tree root")
    if identities is not None:
        identities[root] = history._identity(root_info)
    records = {}
    modes = {".": stat.S_IMODE(root_info.st_mode)}

    def visit(directory: Path) -> None:
        for entry in directory.iterdir():
            name = entry.relative_to(root).as_posix()
            info = entry.lstat()
            if identities is not None:
                identities[entry] = history._identity(info)
            _require("\\" not in name, "invalid entry name")
            key = _field(name.encode())
            if stat.S_ISLNK(info.st_mode):
                link = product_manifest.symlink_record(entry, root, "tree")["target"]
                _require("\\" not in link, "invalid relative link")
                records[name] = _field(b"symlink") + key + _field(link.encode())
                continue
            _require(not info.st_mode & 0o022, "unsafe writable entry")
            modes[name] = stat.S_IMODE(info.st_mode)
            if stat.S_ISDIR(info.st_mode):
                visit(entry)
            else:
                _require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1, "unsafe tree entry")
                digest = bytes.fromhex(product_manifest.sha256(entry))
                _require(history._identity(entry.lstat()) == history._identity(info),
                         "file changed during tree inspection")
                records[name] = _field(b"file") + key + info.st_size.to_bytes(8, "big") + digest

    visit(root)
    _require(0 < len(records) <= 20_000, "unsupported tree size")
    digest = hashlib.sha256(_field(b"radishlex-bundle-tree-v1"))
    digest.update(len(records).to_bytes(8, "big"))
    for name in sorted(records):
        digest.update(records[name])
    return digest.hexdigest(), modes


def tree_sha256(path: Path) -> str:
    return bundle_snapshot(path)[0]


def _pair(product: Path) -> tuple[signing.SignedBundleIdentity, signing.SignedBundleIdentity]:
    components = product / "Components"
    return (
        signing.inspect_signed_bundle(components / "radishlex_manager.app", IDS["manager"]),
        signing.inspect_signed_bundle(components / "RadishLexInputMethod.app", IDS["input_method"]),
    )


def _payload(payload: Path, release: ReleaseRecord) -> list[str]:
    _require({p.name for p in payload.iterdir()} == {
        "InstallLayout.json", layout.PAYLOAD_MANIFEST_NAME, "Product", "UpgradeSources"
    }, "invalid payload entries")
    layout_file = payload / "InstallLayout.json"
    _require(layout_file.read_bytes() == layout.LAYOUT_PATH.read_bytes(), "unsupported layout")
    contract = layout.InstallLayout.load(layout_file)
    target = payload / "Product"
    product_release = layout.verify_historical_product_root(contract, target)
    _require(product_release == (release.product_version, release.build_number),
             "embedded product release differs from record")
    metadata = replace(product_manifest.ProductMetadata.load(),
                       product_version=release.product_version, build_number=release.build_number)
    expected = layout.payload_manifest_fields(contract, target, layout_file, metadata)
    _require((payload / layout.PAYLOAD_MANIFEST_NAME).read_bytes() ==
             community_release.encoded(expected), "noncanonical or inconsistent payload")
    return [Path(item["product_path"]).name for item in expected["upgrade_sources"]]


def _separate(a: Path, b: Path) -> None:
    _require(a != b and a not in b.parents and b not in a.parents,
             "overlapping originals or mount")


def _originals(original: Path, sources: Path,
               installer_sha256: str) -> tuple[dict[Path, Tree], FileIdentities]:
    for root in (original, sources):
        _directory(root)
    _separate(original, sources)
    identities = {p: history._identity(p.lstat()) for p in (original, sources)}
    frozen = original / INSTALLER
    trees = {frozen: bundle_snapshot(frozen, identities)}
    _require(trees[frozen][0] == installer_sha256, "independent Installer digest mismatch")
    payload = original / "InstallPayload"
    trees[payload] = bundle_snapshot(payload, identities)
    trees[original / "Product"] = bundle_snapshot(original / "Product", identities)
    listed = payload / "UpgradeSources"
    _directory(listed)
    expected = {p.name for p in listed.iterdir()}
    _require(len(expected) <= layout.MAX_UPGRADE_SOURCES
             and expected == {p.name for p in sources.iterdir()},
             "predecessor set differs from independent originals")
    for name in expected:
        trees[sources / name] = bundle_snapshot(sources / name, identities)
    return trees, identities


@contextmanager
def _check_originals(original: Path, sources: Path,
                     installer_sha256: str) -> Iterator[dict[Path, Tree]]:
    # Device and inode identify each retained object across the operation.
    # They must never be compared between the retained and mounted copies.
    try:
        before = _originals(original, sources, installer_sha256)
        yield before[0]
        _require(_originals(original, sources, installer_sha256) == before,
                 "independent originals changed during verification")
    except HistoricalReleaseError:
        raise
    except (OSError, RuntimeError, ValueError, TypeError, KeyError, AttributeError,
            plistlib.InvalidFileException) as error:
        raise HistoricalReleaseError(
            "invalid historical assembly or signature; check any active attachment"
        ) from error


def _verify_contents(mounted: Path, original: Path, sources: Path, release: ReleaseRecord,
                     trees: dict[Path, Tree]) -> None:
    _directory(mounted)
    _separate(mounted, original)
    _separate(mounted, sources)
    _require([p.name for p in mounted.iterdir()] == [INSTALLER], "unexpected DMG root")
    app = mounted / INSTALLER
    frozen = original / INSTALLER
    before = trees[frozen]
    _require(bundle_snapshot(app) == before,
             "Installer tree differs from independent original")
    contents = app / "Contents"
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    expected = {"CFBundleIdentifier": IDS["installer"], "CFBundleExecutable": EXECUTABLE,
                "CFBundlePackageType": "APPL",
                "CFBundleShortVersionString": release.product_version,
                "CFBundleVersion": release.build_number}
    _require(all(info.get(k) == v for k, v in expected.items())
             and (contents / "MacOS" / EXECUTABLE).is_file()
             and bool((contents / "MacOS" / EXECUTABLE).stat().st_mode & 0o111),
             "Installer executable or release changed")
    installer = signing.inspect_signed_bundle(app, IDS["installer"])
    _require(installer == signing.inspect_signed_bundle(frozen, IDS["installer"]),
             "Installer signature changed")

    resources = contents / "Resources"
    payload = resources / "InstallPayload"
    _require(bundle_snapshot(payload) == trees[original / "InstallPayload"], "payload changed")
    _require((resources / "InstallLayout.json").read_bytes() ==
             (payload / "InstallLayout.json").read_bytes(), "Installer layout differs from payload")
    predecessors = _payload(payload, release)
    _require(set(predecessors) == {p.name for p in sources.iterdir()},
             "predecessor set differs from independent originals")
    products = [(payload / "Product", original / "Product")]
    products.extend((payload / "UpgradeSources" / name, sources / name) for name in predecessors)
    managers, methods = [], []
    for embedded, retained in products:
        _require(bundle_snapshot(embedded) == trees[retained], "signed product tree mismatch")
        raw = (embedded / "ProductManifest.json").read_bytes()
        manifest = json.loads(raw)
        _require(raw == community_release.encoded(manifest), "noncanonical product manifest")
        if embedded == payload / "Product":
            _require(info.get("LSMinimumSystemVersion") == manifest["minimum_macos"],
                     "Installer and target minimum macOS differ")
        pair = _pair(embedded)
        _require(pair == _pair(retained), "signature pair differs at exact release")
        managers.append(pair[0])
        methods.append(pair[1])

    identity = (resources / "ReleaseIdentity.json").read_bytes()
    required = signing.encoded_identity(signing.build_identity(installer, managers, methods))
    _require(identity == required and hashlib.sha256(identity).hexdigest() ==
             release.release_identity_sha256, "embedded release identity mismatch")
    _require(bundle_snapshot(app) == before
             and [p.name for p in mounted.iterdir()] == [INSTALLER],
             "Installer changed during verification")


def verify_contents(*, mounted: Path, original: Path, sources: Path, release: ReleaseRecord,
                    installer_sha256: str) -> None:
    with _check_originals(original, sources, installer_sha256) as trees:
        _verify_contents(mounted, original, sources, release, trees)


def _hdiutil(*args: str) -> dict:
    proc = subprocess.run(["/usr/bin/hdiutil", *args], stdin=subprocess.DEVNULL,
                          capture_output=True, check=False)
    _require(proc.returncode == 0, f"hdiutil {args[0]} failed")
    return {} if args[0] == "detach" else plistlib.loads(proc.stdout)


def _devices(carrier: Path) -> list[dict]:
    return [item for item in _hdiutil("info", "-plist")["images"]
            if Path(item["image-path"]) == carrier]


def _mounted_device(carrier: Path, mount: Path) -> str:
    images = _devices(carrier)
    _require(len(images) == 1, "unknown or ambiguous image attachment")
    volumes = [e for e in images[0]["system-entities"] if "mount-point" in e]
    _require(len(volumes) == 1 and volumes[0]["mount-point"] == str(mount)
             and os.path.ismount(mount) and bool(os.statvfs(mount).f_flag & os.ST_RDONLY),
             "unexpected mount identity or write access")
    device = volumes[0]["dev-entry"]
    _require(isinstance(device, str) and bool(device), "missing attachment device")
    return device


@contextmanager
def readonly_mount(carrier: Path, *protected_roots: Path) -> Iterator[Path]:
    """Only release a verified attachment made here, never a pre-existing volume."""
    _require(not _devices(carrier), "image already attached")
    mount = Path(tempfile.mkdtemp(prefix="radishlex-verify-")).resolve()
    created = mount.lstat()
    may_remove = True
    # Never recursively clean an uncertain mount or detach a pre-existing volume.
    try:
        for root in protected_roots:
            _separate(mount, root)
        may_remove = False
        attachment = _hdiutil("attach", "-readonly", "-nobrowse", "-noautoopen", "-plist",
                              "-mountpoint", str(mount), str(carrier))
        device = _mounted_device(carrier, mount)
        _require([(e["mount-point"], e["dev-entry"]) for e in attachment["system-entities"]
                  if "mount-point" in e] == [(str(mount), device)], "attachment mismatch")
        try:
            yield mount
        finally:
            _require(_mounted_device(carrier, mount) == device, "mount changed, detach withheld")
            _hdiutil("detach", str(mount))
            _require(not _devices(carrier) and not os.path.ismount(mount), "detach unconfirmed")
            may_remove = True
    finally:
        if may_remove and mount.exists():
            _require(os.path.samestat(created, mount.lstat()) and not os.path.ismount(mount),
                     "temporary mount point changed, cleanup withheld")
            mount.rmdir()


def verify_image(*, original: Path, sources: Path, installer_sha256: str, **external) -> None:
    _require(history.SHA256.fullmatch(installer_sha256) is not None,
             "independent Installer digest is required")
    carrier = external["carrier"]
    # Keep the very same file open across both digest passes and the attachment.
    with history._open_input(carrier, "community DMG"):
        release = history.verify(**external)
        with _check_originals(original, sources, installer_sha256) as trees:
            with readonly_mount(carrier, original, sources) as mount:
                _verify_contents(mount, original, sources, release, trees)
        _require(history.verify(**external) == release, "external release changed")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    history.add_arguments(parser)
    parser.add_argument("--original", type=Path, required=True)
    parser.add_argument("--sources", type=Path, required=True)
    parser.add_argument("--installer-sha256", required=True)
    parser.add_argument("--mount-readonly", action="store_true", required=True)
    args = vars(parser.parse_args())
    args.pop("mount_readonly")
    try:
        verify_image(**args)
    except HistoricalReleaseError as exc:
        raise SystemExit(str(exc)) from exc
    except (OSError, ValueError, KeyError, TypeError, plistlib.InvalidFileException) as exc:
        raise SystemExit("image verification interrupted; check attachment before retry") from exc
    print("Historical Installer and exact signed products match. No installation authorization.")


if __name__ == "__main__":
    main()
