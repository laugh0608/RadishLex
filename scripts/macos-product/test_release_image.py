#!/usr/bin/env python3
"""Exercise release image inspection on synthetic files, without macOS tools."""

import argparse
from dataclasses import asdict, replace
import hashlib
import json
import shutil
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import community_release
import historical_installer as history
import install_layout
import product_manifest
import release_identity
import release_image
from historical_community_release import HistoricalReleaseError
from test_historical_installer import HistoricalInstallerFixture


class ReleaseImageTests(HistoricalInstallerFixture):
    predecessors = ()
    current_release = True

    def setUp(self):
        super().setUp()  # Synthetic signatures and a hard ban on subprocesses.
        metadata = product_manifest.ProductMetadata.load()
        name = f"{metadata.product_version}-{metadata.build_number}"
        root = self.root / "target/macos-release" / name
        root.parent.mkdir(parents=True)
        self.original.rename(root)
        self.app = root / history.INSTALLER
        self.carrier = root / ".release-dmg.synthetic" / self.release.carrier_name
        self.carrier.parent.mkdir()
        self.carrier.write_bytes(b"synthetic image")
        self.attached = False
        self.calls = []
        self.detach = "success"
        self.point = self.root / "mount"
        self.point.mkdir()
        for mock in (
            patch.object(product_manifest, "REPO_ROOT", self.root),
            patch.object(history, "_hdiutil", side_effect=self.tool),
            patch.object(history.tempfile, "mkdtemp", return_value=str(self.point)),
            patch.object(history.os.path, "ismount", side_effect=lambda p: self.attached),
            patch.object(history.os, "statvfs",
                         return_value=SimpleNamespace(f_flag=history.os.ST_RDONLY)),
        ):
            mock.start()
            self.addCleanup(mock.stop)

    def tool(self, command, *args):
        self.calls.append(command)
        if command == "attach":
            self.assertIn("-readonly", args)
            self.assertEqual(args[-1], str(self.carrier))
            self.copy.rename(self.point / history.INSTALLER)
            self.attached = True
        if command == "detach":
            self.assertEqual(args, (str(self.point),))
            if self.detach == "error":
                raise HistoricalReleaseError("detach failed")
            if self.detach == "success":
                (self.point / history.INSTALLER).rename(self.copy)
                self.attached = False
            return {}
        device = "/dev/disk1"
        if self.detach == "changed" and self.calls.count("info") > 2:
            device = "/dev/disk2"
        entities = [{"mount-point": str(self.point), "dev-entry": device}]
        if command == "attach" and self.detach == "extra_volume":
            entities.append({"mount-point": str(self.root / "other"), "dev-entry": "/dev/disk2"})
        if self.detach == "no_device":
            entities[0]["dev-entry"] = ""
        image = {"image-path": str(self.carrier), "system-entities": entities}
        return image if command == "attach" else {"images": [image] if self.attached else []}

    def check(self):
        release_image.verify_build(self.carrier, self.app)

    def test_verified_image_rechecks_attachment_after_detach(self):
        self.check()
        self.assertEqual(self.calls, ["info", "attach", "info", "info", "detach", "info"])
        self.assertFalse(self.point.exists())
        self.assertEqual({c.args[1] for c in self.inspect.call_args_list},
                         set(release_identity.EXPECTED_BUNDLE_IDS.values()))

    def test_current_release_without_sources_round_trips_independent_retention(self):
        # Freeze only synthetic evidence here. Production verification requires
        # a separately trusted record and must never derive its own pins.
        self.check()
        original = self.app.parent
        payload = original / "InstallPayload"
        fields = json.loads((payload / install_layout.PAYLOAD_MANIFEST_NAME).read_bytes())
        self.assertEqual(fields["upgrade_sources"], [])
        self.assertEqual(list((payload / "UpgradeSources").iterdir()), [])
        identity = self.root / "ReleaseIdentity.json"
        shutil.copyfile(self.app / "Contents/Resources" / identity.name, identity)
        evidence = self.root / community_release.EVIDENCE_NAME
        community_release.create(argparse.Namespace(
            carrier=self.carrier, identity=identity, output=evidence
        ))
        digest = community_release.sha256
        facts = replace(self.release, carrier_size=self.carrier.stat().st_size,
                        carrier_sha256=digest(self.carrier), evidence_sha256=digest(evidence))
        record = self.root / "record.json"
        record.write_bytes(community_release.encoded(asdict(facts)))
        pins = dict(record=record, record_sha256=digest(record), installer_sha256=self.digest)
        self.point.mkdir()
        history.verify_image(original=original, sources=self.sources, identity=identity,
                             evidence=evidence, carrier=self.carrier, **pins)
        self.assertEqual(self.calls.count("detach"), 2)
        self.assertFalse(self.point.exists())
        identity.write_bytes(b"other batch")
        with self.assertRaises(HistoricalReleaseError):
            history.verify_image(original=original, sources=self.sources, identity=identity,
                                 evidence=evidence, carrier=self.carrier, **pins)
        self.assertEqual(self.calls.count("attach"), 2)

    def test_detach_error_preserves_mount_without_retry(self):
        self.detach = "error"
        with self.assertRaisesRegex(HistoricalReleaseError, "detach failed"):
            self.check()
        self.assertEqual(self.calls.count("detach"), 1)
        self.assertTrue((self.point / history.INSTALLER).exists())
        self.assertTrue(self.carrier.is_file())

    def test_successful_detach_command_must_leave_no_attachment(self):
        self.detach = "still_attached"
        with self.assertRaisesRegex(HistoricalReleaseError, "detach unconfirmed"):
            self.check()
        self.assertEqual(self.calls.count("detach"), 1)
        self.assertTrue(self.point.exists())

    def test_ambiguous_attach_report_preserves_mount(self):
        self.detach = "extra_volume"
        with self.assertRaisesRegex(HistoricalReleaseError, "attachment mismatch"):
            self.check()
        self.assertNotIn("detach", self.calls)
        self.assertTrue(self.point.exists())

    def test_empty_device_ownership_is_not_evidence(self):
        self.detach = "no_device"
        with self.assertRaisesRegex(HistoricalReleaseError, "missing attachment device"):
            self.check()
        self.assertNotIn("detach", self.calls)
        self.assertTrue(self.point.exists())

    def test_changed_device_withholds_detach(self):
        self.detach = "changed"
        with self.assertRaisesRegex(HistoricalReleaseError, "detach withheld"):
            self.check()
        self.assertNotIn("detach", self.calls)
        self.assertTrue(self.point.exists())

    def test_signed_copy_mismatch_stops_even_if_cleanup_succeeds(self):
        (self.copy / "Contents/Resources/ReleaseIdentity.json").write_bytes(b"other batch")
        with self.assertRaisesRegex(HistoricalReleaseError, "differs"):
            self.check()
        self.assertEqual(self.calls.count("detach"), 1)
        self.assertTrue(self.carrier.exists())

    def test_strict_signature_failure_detaches_only_own_mount(self):
        self.inspect.side_effect = release_identity.ReleaseIdentityError("invalid signature")
        with self.assertRaisesRegex(release_identity.ReleaseIdentityError, "invalid signature"):
            self.check()
        self.assertEqual(self.calls.count("detach"), 1)
        self.assertTrue(self.carrier.exists())

    def test_foreign_image_is_rejected_before_attachment(self):
        with self.assertRaisesRegex(HistoricalReleaseError, "unexpected"):
            release_image.verify_build(self.carrier.with_name("other.dmg"), self.app)
        self.assertEqual(self.calls, [])


if __name__ == "__main__":
    unittest.main()
