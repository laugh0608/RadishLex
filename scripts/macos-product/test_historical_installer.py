#!/usr/bin/env python3
"""Historical Installer comparisons in synthetic directories with no disk image or signing."""

from __future__ import annotations

from contextlib import nullcontext
from dataclasses import asdict, replace
import hashlib
import json
from pathlib import Path
import plistlib
import shutil
import unittest
from unittest.mock import patch

from historical_community_release import HistoricalReleaseError, ReleaseRecord
import historical_installer as history
import install_layout
import release_identity as signing
import test_install_layout


INSTALLER = "RadishLex Installer.app"
EXECUTABLE = "Contents/MacOS/RadishLex Installer"
RESOURCES = "Contents/Resources"
PREDECESSORS = (("26.6.1", "27"), ("26.6.2", "28"))


def synthetic_signature(bundle: Path, expected_bundle_id: str) -> signing.SignedBundleIdentity:
    info = plistlib.loads((bundle / "Contents/Info.plist").read_bytes())
    if info["CFBundleIdentifier"] != expected_bundle_id:
        raise signing.ReleaseIdentityError("unexpected synthetic bundle")
    seed = f"{expected_bundle_id}/{info['CFBundleVersion']}".encode()
    requirement = f'cdhash H"{hashlib.sha256(seed).hexdigest()[:40]}"'
    return signing.SignedBundleIdentity(expected_bundle_id, requirement)


class HistoricalInstallerFixture(unittest.TestCase):
    predecessors = PREDECESSORS
    current_release = False

    def setUp(self) -> None:
        fixture = test_install_layout.InstallLayoutTest()
        fixture.setUp()
        self.addCleanup(fixture.tearDown)
        self.root = fixture.root.resolve()
        self.original = self.root / "original"
        self.sources = self.root / "sources"
        self.mounted = self.root / "mounted"
        self.installer = self.original / INSTALLER
        self.copy = self.mounted / INSTALLER
        self.layout = fixture.layout
        metadata = fixture.metadata
        if not self.current_release:
            metadata = replace(metadata, product_version="26.6.3", build_number="29")
        self.original.mkdir()
        self.sources.mkdir()
        self.product = fixture.make_historical_product(
            metadata.product_version, metadata.build_number
        ).rename(self.original / "Product")
        self.previous = [
            fixture.make_historical_product(version, build).rename(
                self.sources / f"{version}-{build}"
            )
            for version, build in self.predecessors
        ]
        self.payload = self.original / "InstallPayload"
        install_layout.assemble_payload(self.product, self.payload, metadata, self.previous)
        fixture.write_plist(
            self.installer / "Contents/Info.plist",
            {
                "CFBundleIdentifier": self.layout.installer_bundle_id,
                "CFBundleVersion": metadata.build_number,
                "CFBundleShortVersionString": metadata.product_version,
                "CFBundleExecutable": "RadishLex Installer",
                "LSMinimumSystemVersion": metadata.minimum_macos,
                "CFBundlePackageType": "APPL",
            },
        )
        executable = self.installer / EXECUTABLE
        executable.parent.mkdir()
        executable.write_bytes(b"synthetic installer bytes")
        executable.chmod(0o755)
        shutil.copytree(self.payload, self.installer / RESOURCES / "InstallPayload")
        shutil.copyfile(self.payload / "InstallLayout.json",
                        self.installer / RESOURCES / "InstallLayout.json")
        products = [self.product, *self.previous]
        identity = signing.build_identity(
            synthetic_signature(self.installer, self.layout.installer_bundle_id),
            [synthetic_signature(p / self.layout.manager_component_path, metadata.manager_bundle_id)
             for p in products],
            [synthetic_signature(p / self.layout.input_method_component_path,
                                 metadata.input_method_bundle_id) for p in products],
        )
        raw = signing.encoded_identity(identity)
        (self.installer / RESOURCES / "ReleaseIdentity.json").write_bytes(raw)
        shutil.copytree(self.installer, self.copy)
        self.release = ReleaseRecord(
            batch_id="synthetic",
            source_commit="a" * 40,
            product_version=metadata.product_version,
            build_number=metadata.build_number,
            carrier_size=1,
            carrier_sha256="b" * 64,
            release_identity_sha256=hashlib.sha256(raw).hexdigest(),
            evidence_sha256="c" * 64,
        )
        self.digest = history.tree_sha256(self.installer)
        self.embedded = self.copy / RESOURCES / "InstallPayload"
        self.signed = patch.object(signing, "inspect_signed_bundle", side_effect=synthetic_signature)
        self.inspect = self.signed.start()
        self.addCleanup(self.signed.stop)
        no_tools = patch("subprocess.run", side_effect=AssertionError("unexpected external tool"))
        no_tools.start()
        self.addCleanup(no_tools.stop)

    def verify(self) -> None:
        history.verify_contents(
            mounted=self.mounted, original=self.original, sources=self.sources,
            release=self.release, installer_sha256=self.digest,
        )


class HistoricalInstallerTests(HistoricalInstallerFixture):
    def test_tree_encoding_matches_native_adapter(self):
        app = self.root / "separate"
        payload = app / "Contents/Resources/InstallPayload"
        payload.mkdir(parents=True)
        (payload / "test").write_bytes(b"synthetic")
        (payload / "link").symlink_to("test")
        self.assertEqual(history.tree_sha256(app),
                         "0cbd864e95acbdfafbab2f27bfd4aa34e7da618404b28c0abe1b2244a28ad230")

    def test_exact_original_and_both_predecessors_pass_without_writing(self) -> None:
        before = history.tree_sha256(self.root)
        self.verify()
        self.assertEqual(history.tree_sha256(self.root), before)
        checked = {call.args[0] for call in self.inspect.call_args_list}
        self.assertIn(self.copy, checked)
        for source in self.previous:
            for component in (self.layout.manager_component_path,
                              self.layout.input_method_component_path):
                self.assertIn(source / component, checked)
                self.assertIn(self.embedded / "UpgradeSources" / source.name / component, checked)

    def check_image(self, *, fail_inside=False, change_mount=False, already_attached=False,
                    unknown_attachment=False, on_detach=None):
        calls = []
        attached = already_attached
        point = ""
        carrier = self.root / "synthetic.dmg"
        carrier.write_bytes(b"synthetic")

        def tool(command, *args):
            nonlocal attached, point
            calls.append(command)
            if command == "attach":
                self.assertIn("-readonly", args)
                self.assertIn("-nobrowse", args)
                self.assertIn("-noautoopen", args)
                point = args[args.index("-mountpoint") + 1]
                attached = True
            if command == "detach":
                self.assertEqual(args, (point,))
                attached = False
                if on_detach:
                    on_detach(carrier)
                return {}
            dev = "disk2" if change_mount and calls.count("info") > 2 else "disk1"
            entry = {"mount-point": point, "dev-entry": dev}
            if unknown_attachment and command == "attach":
                entry["dev-entry"] = "unexpected"
            image = {"image-path": str(carrier), "system-entities": [entry]}
            return image if command == "attach" else {"images": [image] if attached else []}

        with patch.object(history, "_hdiutil", side_effect=tool), patch.object(
            history.history, "verify", return_value=self.release
        ) as external, patch.object(
            history, "_verify_contents", side_effect=HistoricalReleaseError("bad payload")
            if fail_inside else None
        ) as inner, patch.object(history.os.path, "ismount", side_effect=lambda p: attached), patch.object(
            history.os, "statvfs"
        ) as statvfs:
            statvfs.return_value.f_flag = history.os.ST_RDONLY
            def verify():
                history.verify_image(original=self.original, sources=self.sources,
                                     carrier=carrier, installer_sha256=self.digest)
            if change_mount or already_attached or fail_inside or unknown_attachment or on_detach:
                with self.assertRaises(HistoricalReleaseError):
                    verify()
            else:
                verify()
                self.assertEqual(external.call_count, 2)
            own = not already_attached and not unknown_attachment
            self.assertEqual(inner.call_count, int(own))
            self.assertEqual(calls.count("detach"), int(own and not change_mount))
            if change_mount or unknown_attachment:
                Path(point).rmdir()  # Synthetic directory left by the uncertain mount case.

    def test_attach_is_read_only_and_external_inputs_are_rechecked_after_detach(self):
        self.check_image()

    def test_internal_failure_still_detaches_the_confirmed_volume(self):
        self.check_image(fail_inside=True)

    def test_existing_or_changed_mount_is_never_detached(self):
        self.check_image(already_attached=True)
        self.check_image(change_mount=True)
        self.check_image(unknown_attachment=True)

    def test_interrupted_attach_preserves_uncertain_mount_point(self):
        carrier = self.root / "synthetic.dmg"
        carrier.write_bytes(b"synthetic")
        point = self.root / "uncertain"
        point.mkdir()
        with patch.object(history.tempfile, "mkdtemp", return_value=str(point)), patch.object(
            history, "_hdiutil",
            side_effect=[{"images": []}, HistoricalReleaseError("attach interrupted")],
        ) as tool, patch.object(history.history, "verify", return_value=self.release):
            with self.assertRaisesRegex(HistoricalReleaseError, "attach interrupted"):
                history.verify_image(original=self.original, sources=self.sources,
                                     carrier=carrier, installer_sha256=self.digest)
            self.assertEqual([call.args[0] for call in tool.call_args_list], ["info", "attach"])
            self.assertTrue(point.is_dir())

    def test_bad_originals_are_rejected_before_attach(self):
        carrier = self.root / "synthetic.dmg"
        carrier.write_bytes(b"synthetic")
        with patch.object(history, "_hdiutil") as tool, patch.object(
            history.history, "verify", return_value=self.release
        ):
            def reject(sources, digest):
                with self.assertRaises(HistoricalReleaseError):
                    history.verify_image(original=self.original, sources=sources,
                                         carrier=carrier, installer_sha256=digest)
                tool.assert_not_called()

            reject(self.sources, "e" * 64)
            reject(self.payload / "UpgradeSources", self.digest)
            self.previous[1].rename(self.root / "missing")
            reject(self.sources, self.digest)

    def test_image_replacement_with_identical_bytes_is_detected_across_mount(self):
        def swap(carrier):
            replacement = self.root / "replacement"
            replacement.write_bytes(carrier.read_bytes())
            replacement.replace(carrier)

        self.check_image(on_detach=swap)

    def test_originals_are_rechecked_after_detach(self):
        for path in (self.product / "LICENSE", self.payload / "InstallLayout.json",
                     self.previous[0] / "ProductManifest.json"):
            with self.subTest(path=path.relative_to(self.root)):
                def replace_original(_):
                    copy = self.root / "replacement"
                    shutil.copy2(path, copy)
                    copy.replace(path)

                self.check_image(on_detach=replace_original)
        self.check_image(on_detach=lambda _: self.previous[1].rename(self.root / "missing"))

    def test_late_predecessor_change_is_detected_without_mount(self):
        def change_predecessor(path: Path, key: str) -> signing.SignedBundleIdentity:
            result = synthetic_signature(path, key)
            if path == self.previous[-1] / self.layout.input_method_component_path:
                (self.previous[0] / "LICENSE").write_bytes(b"late change")
            return result

        self.inspect.side_effect = change_predecessor
        with self.assertRaisesRegex(HistoricalReleaseError, "independent originals changed"):
            self.verify()

    def test_tree_root_modes_are_checked_separately_from_native_digest(self):
        self.installer.chmod(0o755)
        self.copy.chmod(0o700)
        self.assertEqual(history.tree_sha256(self.copy), self.digest)
        with self.assertRaisesRegex(HistoricalReleaseError, "Installer tree"):
            self.verify()
        self.installer.chmod(0o775)
        self.copy.chmod(0o775)
        with self.assertRaisesRegex(HistoricalReleaseError, "unsafe tree root"):
            self.verify()

    def test_swapping_signed_inputs_preserves_the_set_but_breaks_both_pairs(self) -> None:
        entries = [
            self.embedded / "UpgradeSources" / p.name / self.layout.input_method_component_path
            for p in self.previous
        ]
        swapped = {entries[0]: entries[1], entries[1]: entries[0]}
        self.inspect.side_effect = lambda path, key: synthetic_signature(swapped.get(path, path), key)
        with self.assertRaises(HistoricalReleaseError):
            self.verify()

    def test_strict_signature_failure_on_embedded_predecessor_is_final(self) -> None:
        broken = self.embedded / "UpgradeSources" / self.previous[0].name

        def fail_one(path: Path, key: str) -> signing.SignedBundleIdentity:
            if path == broken / self.layout.manager_component_path:
                raise signing.ReleaseIdentityError("synthetic strict signature failure")
            return synthetic_signature(path, key)

        self.inspect.side_effect = fail_one
        with self.assertRaises(HistoricalReleaseError):
            self.verify()

    def test_changed_shell_rejected_even_if_the_original_is_also_replaced(self) -> None:
        for location in (self.copy, self.installer):
            with self.subTest(location=location.name, original=location == self.installer):
                (location / EXECUTABLE).write_bytes(b"changed installer")
                with self.assertRaises(HistoricalReleaseError):
                    self.verify()

    def test_rejects_installer_version_inconsistent_with_pinned_release(self) -> None:
        for bundle in (self.installer, self.copy):
            path = bundle / "Contents/Info.plist"
            info = plistlib.loads(path.read_bytes())
            path.write_bytes(plistlib.dumps(dict(info, CFBundleVersion="30")))
        self.digest = history.tree_sha256(self.installer)
        with self.assertRaises(HistoricalReleaseError):
            self.verify()

    def test_installer_package_and_minimum_macos_must_match_target(self):
        for key, bad in (("LSMinimumSystemVersion", "1.0"), ("CFBundlePackageType", "BNDL")):
            with self.subTest(key=key):
                for bundle in (self.installer, self.copy):
                    path = bundle / "Contents/Info.plist"
                    info = plistlib.loads(path.read_bytes())
                    path.write_bytes(plistlib.dumps({**info, key: bad}))
                self.digest = history.tree_sha256(self.installer)
                with self.assertRaises(HistoricalReleaseError):
                    self.verify()

    def test_duplicate_product_fields_rejected_even_with_matching_payload_hash(self):
        path = self.previous[0] / "ProductManifest.json"
        raw = path.read_bytes().replace(b"{", b'{"format_version":3,', 1)
        path.write_bytes(raw)
        for payload in (self.payload, self.installer / RESOURCES / "InstallPayload", self.embedded):
            entry = payload / "UpgradeSources" / self.previous[0].name / path.name
            entry.write_bytes(raw)
            manifest_path = payload / install_layout.PAYLOAD_MANIFEST_NAME
            manifest = json.loads(manifest_path.read_bytes())
            source = manifest["upgrade_sources"][0]
            source["product_manifest"] = install_layout.regular_file_record(
                entry, source["product_path"] + "/" + path.name
            )
            install_layout.write_json(manifest_path, manifest)
        self.digest = history.tree_sha256(self.installer)
        with self.assertRaisesRegex(HistoricalReleaseError, "noncanonical product manifest"):
            self.verify()

    def test_pinned_identity_digest_must_match_embedded_bytes(self) -> None:
        self.release = replace(self.release, release_identity_sha256="d" * 64)
        with self.assertRaises(HistoricalReleaseError):
            self.verify()

    def test_matching_identity_bytes_must_still_describe_the_verified_components(self) -> None:
        name = "ReleaseIdentity.json"
        value = json.loads((self.installer / RESOURCES / name).read_bytes())
        value["manager_designated_requirements"].pop()
        raw = signing.encoded_identity(value)
        for bundle in (self.installer, self.copy):
            (bundle / RESOURCES / name).write_bytes(raw)
        self.release = replace(self.release, release_identity_sha256=hashlib.sha256(raw).hexdigest())
        self.digest = history.tree_sha256(self.installer)
        with self.assertRaises(HistoricalReleaseError):
            self.verify()

    def test_payload_manifest_must_validate_even_when_all_copies_agree(self) -> None:
        for payload in (self.payload, self.installer / RESOURCES / "InstallPayload", self.embedded):
            path = payload / install_layout.PAYLOAD_MANIFEST_NAME
            manifest = json.loads(path.read_bytes())
            manifest["upgrade_sources"].pop()
            install_layout.write_json(path, manifest)
        self.digest = history.tree_sha256(self.installer)
        with self.assertRaises(HistoricalReleaseError):
            self.verify()

    def test_installer_layout_must_match_embedded_layout(self) -> None:
        for bundle in (self.copy, self.installer):
            (bundle / RESOURCES / "InstallLayout.json").write_text("{}")
        self.digest = history.tree_sha256(self.installer)
        with self.assertRaisesRegex(HistoricalReleaseError, "layout"):
            self.verify()

    def test_independent_originals_are_each_required(self) -> None:
        for path in (self.product / "LICENSE", self.payload / "InstallLayout.json",
                     self.previous[1] / "ProductManifest.json"):
            with self.subTest(path=path.relative_to(self.root)):
                raw = path.read_bytes()
                path.write_bytes(raw + b" ")
                with self.assertRaises(HistoricalReleaseError):
                    self.verify()
                path.write_bytes(raw)

    def test_unexpected_root_entry_or_unlisted_source_stops_verification(self) -> None:
        for root in (self.mounted, self.sources):
            with self.subTest(root=root.name):
                extra = root / ".extra"
                extra.mkdir()
                with self.assertRaises(HistoricalReleaseError):
                    self.verify()
                extra.rmdir()

    def test_interrupted_copy_never_recreates_missing_predecessor(self) -> None:
        missing = self.previous[0]
        missing.rename(self.root / "interrupted")
        with self.assertRaises(HistoricalReleaseError):
            self.verify()
        self.assertFalse(missing.exists())

    def test_late_shell_change_stops_verification(self) -> None:
        def change_shell(path: Path, key: str) -> signing.SignedBundleIdentity:
            result = synthetic_signature(path, key)
            if path == self.copy:
                (self.copy / EXECUTABLE).write_bytes(b"changed during inspection")
            return result

        self.inspect.side_effect = change_shell
        with self.assertRaises(HistoricalReleaseError):
            self.verify()


class InitialInstallerTests(HistoricalInstallerFixture):
    predecessors = ()

    def test_external_record_and_installer_must_match_in_the_same_check(self):
        carrier = self.root / self.release.carrier_name
        identity = self.root / "ReleaseIdentity.json"
        evidence = self.root / history.community_release.EVIDENCE_NAME
        record = self.root / "record.json"
        carrier.write_bytes(b"synthetic image")
        shutil.copyfile(self.installer / RESOURCES / identity.name, identity)
        release = replace(self.release, carrier_size=carrier.stat().st_size,
                          carrier_sha256=hashlib.sha256(carrier.read_bytes()).hexdigest())
        evidence.write_bytes(release.expected_evidence())
        release = replace(release, evidence_sha256=hashlib.sha256(evidence.read_bytes()).hexdigest())
        record.write_text(json.dumps(asdict(release)), encoding="utf-8")
        params = dict(original=self.original, sources=self.sources, installer_sha256=self.digest,
                      record=record, record_sha256=hashlib.sha256(record.read_bytes()).hexdigest(),
                      evidence=evidence, carrier=carrier, identity=identity)
        with patch.object(history, "readonly_mount", return_value=nullcontext(self.mounted)) as mount:
            history.verify_image(**params)
            mount.assert_called_once_with(carrier, self.original, self.sources)
            identity.write_bytes(b"other release")
            with self.assertRaises(HistoricalReleaseError):
                history.verify_image(**params)
            self.assertEqual(mount.call_count, 1)

    def test_initial_release_requires_empty_independent_sources(self):
        self.assertFalse(self.previous)
        self.verify()
        (self.sources / "unexpected").mkdir()
        with self.assertRaisesRegex(HistoricalReleaseError, "predecessor set"):
            self.verify()


if __name__ == "__main__":
    unittest.main()
