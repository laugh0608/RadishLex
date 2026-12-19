"""Temporary, non-app IMK fixtures. Never discover the real installation or userdb."""
from __future__ import annotations

import ctypes
import hashlib
import os
import plistlib
import subprocess
import sys
import tempfile
import unittest
from contextlib import ExitStack
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock, call, patch
from uuid import UUID

sys.path.insert(0, str(Path(__file__).resolve().parent))
import restart_darwin as darwin
import restart_files as files
import verify_origin as origin
from fresh_userdb import DB, ROOT, Receipt
from restart_capture import Conditions, Inspection, handoff_digest, verify_handoff
from restart_identity import Comparison, Observation, Rejected, Role


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


class DarwinTests(unittest.TestCase):
    def test_returned_length_and_every_bitmap_are_checked(self):
        size = darwin.HEADER.size + darwin.OBJECT.size
        valid = [size, darwin.RETURNED | darwin.CREATED | darwin.FILE_ID, 0, 0, 0, 0]

        def reply(fd, request, output, capacity, options):
            darwin.HEADER.pack_into(output, 0, *header)
            return 0

        with patch.object(darwin.ctypes, "CDLL") as lib:
            lib.return_value.fgetattrlist.side_effect = reply
            for i in range(len(valid)):
                header = valid.copy()
                header[i] ^= 1
                with self.assertRaisesRegex(Rejected, "attribute_response"):
                    darwin._attributes(42, darwin.CREATED | darwin.FILE_ID, 0, darwin.OBJECT)
            lib.return_value.fgetattrlist.side_effect = None
            lib.return_value.fgetattrlist.return_value = -1
            with self.assertRaisesRegex(Rejected, "attribute_query"):
                darwin._attributes(42, 0, darwin.VOL_CAPABILITIES | darwin.VOL_UUID, darwin.VOLUME)

    def test_support_and_valid_bits_are_independent(self):
        both = darwin.PERSISTENT_IDS | darwin.IDS_64BIT
        for field in (0, 4):
            for missing in (darwin.PERSISTENT_IDS, darwin.IDS_64BIT):
                fields = [both, 0, 0, 0, both, 0, 0, 0, UUID(int=2).bytes]
                fields[field] ^= missing
                with patch.object(darwin, "_attributes", return_value=fields), \
                        patch.object(os, "fstat"), self.assertRaisesRegex(Rejected, "volume_capabilities"):
                    darwin.read_attributes(42)

    def test_boot_denied_short_or_empty(self):
        def truncated(key, output, length, new, size):
            ctypes.cast(length, ctypes.POINTER(ctypes.c_size_t))[0] = 4
            return 0

        with patch.object(darwin.ctypes, "CDLL") as lib:
            query = lib.return_value.sysctlbyname
            query.return_value = -1
            with self.assertRaisesRegex(Rejected, "boot_query"):
                darwin.boot_session()
            query.return_value = 0
            with self.assertRaisesRegex(Rejected, "boot_uuid"):
                darwin.boot_session()
            query.side_effect = truncated
            with self.assertRaisesRegex(Rejected, "boot_query"):
                darwin.boot_session()

    def test_incomplete_or_wrong_mount_report(self):
        fields = dict(MountPoint=darwin.DATA_MOUNT, FilesystemType="apfs", Internal=True,
                      APFSSnapshot=False, WritableVolume=True, VolumeUUID=str(UUID(int=99)))
        with patch.object(os, "stat", return_value=Mock(st_dev=12, st_ino=34)), \
                patch.object(subprocess, "run") as query:
            query.return_value = Mock(returncode=0, stderr=b"")
            for key in fields:
                incomplete = fields.copy()
                del incomplete[key]
                query.return_value.stdout = plistlib.dumps(incomplete)
                with self.assertRaisesRegex(Rejected, "data_volume_properties"):
                    darwin.data_volume()
            for edit in (dict(APFSSnapshot=True), dict(Internal=1), dict(WritableVolume=False),
                         dict(FilesystemType="other"), dict(MountPoint="/")):
                query.return_value.stdout = plistlib.dumps({**fields, **edit})
                with self.assertRaisesRegex(Rejected, "data_volume_properties"):
                    darwin.data_volume()
            query.return_value.stdout = b"invalid"
            with self.assertRaisesRegex(Rejected, "data_volume_query"):
                darwin.data_volume()


class ProgramFixture(unittest.TestCase):
    def setUp(self):
        self.stack = ExitStack()
        self.addCleanup(self.stack.close)
        target = origin.ROOT / "target"
        target.mkdir(exist_ok=True)
        self.assertEqual(target.resolve(strict=True), target)
        # Keep disposable program trees out of indexing during handle observations.
        self.base = Path(self.stack.enter_context(
            tempfile.TemporaryDirectory(prefix="imk-restart-test.", suffix=".noindex", dir=target)))
        self.home = self.base / "home"
        self.home.mkdir(mode=0o700)
        (self.home / "Applications").mkdir(mode=0o700)
        self.root = self.home / "Library/Application Support" / ROOT
        self.root.parent.mkdir(mode=0o700, parents=True)

        # No .app suffix, signed product, native helper or real registry calls.
        self.stack.enter_context(patch.object(origin, "BUNDLE", "fixture"))
        self.stack.enter_context(patch.object(origin, "console_home", return_value=self.home))
        self.reader = self.stack.enter_context(patch.object(origin, "read_native", return_value=b"static\n"))
        self.candidate = self.base / origin.BUNDLE
        self.installed = self.home / "Library/Input Methods" / origin.BUNDLE
        metadata = origin.ProductMetadata.load()
        info = plistlib.dumps({
            "CFBundleIdentifier": origin.IDENTIFIER,
            "CFBundleExecutable": "RadishLex", "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": metadata.product_version,
            "CFBundleVersion": metadata.build_number,
            "InputMethodConnectionName": origin.IDENTIFIER + "_Connection",
            "RadishLexRimeSchema": "radishlex_pinyin",
            "ComponentInputModeDict": {"tsInputModeListKey": {origin.MODE: {}},
                                       "tsVisibleInputModeOrderedArrayKey": [origin.MODE]},
        })
        manifest = {}
        for name in sorted(origin.REQUIRED):
            data = info if name == "Info.plist" else name.encode()
            manifest[name] = sha(data)
            for bundle in (self.candidate, self.installed):
                path = bundle / "Contents" / name
                path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
                path.write_bytes(data)
                path.chmod(0o700 if name == "MacOS/RadishLex" else 0o600)
        raw = "".join(f"{value}  {name}\n" for name, value in manifest.items()).encode()
        self.conditions = Conditions(True, True, True, True)
        self.observe = Mock(return_value=self.conditions)
        self.authorize = Mock(return_value=True)
        self.handles = Mock(return_value=True)
        self.run = Inspection(UUID(int=500), self.home, self.candidate, raw, metadata,
                              self.base / "unused-reader", self.observe, self.authorize, self.handles)
        self.boot, self.volume = self.environment()
        self.manifest = manifest

    def environment(self):
        fd = os.open(self.base, os.O_DIRECTORY | os.O_RDONLY)
        try:
            attrs = darwin.read_attributes(fd)
            volume = darwin.Volume(attrs.volume, os.fstat(fd).st_dev)
        finally:
            os.close(fd)
        boot = UUID(int=1234)
        self.mount = self.stack.enter_context(patch.object(darwin, "data_volume", return_value=volume))
        self.session = self.stack.enter_context(patch.object(darwin, "boot_session", return_value=boot))
        return boot, volume


class Fixture(ProgramFixture):
    def setUp(self):
        super().setUp()
        manifest, raw = self.manifest, self.run.manifest
        self.root.mkdir(mode=0o700, parents=True)
        (self.root / "Rime").mkdir(mode=0o700)
        self.data = {DB: b"d" * 4096, DB + "-wal": b"w" * 4096, DB + "-shm": b"s" * 4096}
        for name, data in self.data.items():
            path = self.root / name
            path.write_bytes(data)
            path.chmod(0o600)

        # The fixture owner knows the bytes independently. There is no collector
        # API that can issue a baseline from arbitrary discovered files.
        with ExitStack() as stack:
            inventory = files.Inventory(stack, self.volume)
            user = inventory.user_files(self.home)
            candidate = inventory.program(inventory.open(self.candidate), manifest)
            installed = inventory.program(user[Role.BUNDLE], manifest)
            self.previous = Observation(
                version=2, boot=self.boot, uid=os.getuid(), nodes=tuple(user[r].node(r) for r in Role),
                unique_internal_apfs=True, persistent_ids_verified=True, file_ids_64bit_verified=True,
                inventory_verified=True, signature_verified=True, registration_verified=True,
                quiescent=True, transaction_clear=True, manifest_sha256=sha(raw), cdhash="a" * 40,
                candidate_tree_sha256=files.tree_digest(candidate),
                installed_tree_sha256=files.tree_digest(installed),
                database_sha256=sha(self.data[DB]), wal_sha256=sha(self.data[DB + "-wal"]),
            )
        self.pin = handoff_digest(self.previous, self.run)
        self.read = self.stack.enter_context(patch.object(files, "read_data", wraps=files.read_data))

    def verify(self):
        return verify_handoff(self.previous, self.pin, self.run)

    def reject_before_read(self, category):
        with self.assertRaisesRegex(Rejected, category):
            self.verify()
        self.read.assert_not_called()


class CaptureTests(Fixture):
    def test_real_descriptors_and_two_complete_read_only_samples(self):
        before = {name: darwin.version((self.root / name).stat()) for name in self.data}
        with patch.object(os, "open", wraps=os.open) as opens:
            self.assertIs(self.verify(), Comparison.SAME_DEVICE)
        for item in opens.call_args_list:
            name, flags = item.args[:2]
            self.assertFalse(flags & (os.O_RDWR | os.O_WRONLY | os.O_CREAT | os.O_TRUNC))
            if name == DB + "-shm":
                self.assertTrue(flags & os.O_EVTONLY)
        self.assertEqual([c.args[2] for c in self.read.call_args_list], [Role.DATABASE, Role.WAL] * 2)
        self.assertEqual(self.authorize.call_args_list,
                         [call(self.run.batch, Role.DATABASE), call(self.run.batch, Role.WAL)] * 2)
        self.assertEqual([c.args[1] for c in self.reader.call_args_list],
                         [self.candidate, self.installed] * 2)
        self.assertEqual(before, {name: darwin.version((self.root / name).stat()) for name in self.data})
        self.assertEqual(self.data, {name: (self.root / name).read_bytes() for name in self.data})

    def test_historical_renumbering_with_same_volume_and_programs(self):
        old = replace(self.previous, boot=UUID(int=1),
                      nodes=tuple(replace(n, device=n.device + 1) for n in self.previous.nodes))
        self.assertIs(verify_handoff(old, handoff_digest(old, self.run), self.run),
                      Comparison.RENUMBERED)

    def test_legacy_replay_and_mixed_batches_stop_before_system_observation(self):
        legacy = Receipt(sha(self.run.manifest), (1,) * 7)
        with self.assertRaisesRegex(Rejected, "requires_v2_observation"):
            verify_handoff(legacy, self.pin, self.run)
        for other in (replace(self.run, batch=UUID(int=501)),
                      replace(self.run, home=self.base / "other"),
                      replace(self.run, candidate=self.installed)):
            with self.assertRaisesRegex(Rejected, "handoff_pin"):
                verify_handoff(self.previous, self.pin, other)
        self.previous = replace(self.previous, boot=UUID(int=2))
        self.reject_before_read("handoff_pin")
        self.session.assert_not_called()
        self.mount.assert_not_called()

    def test_missing_guards_or_wrong_user(self):
        for field in ("registration_verified", "quiescent", "transaction_clear", "unique_volume"):
            for value in (False, None, 1):
                self.observe.return_value = replace(self.conditions, **{field: value})
                self.reject_before_read("registration|unsafe_handoff|ambiguous_volume")
        with patch.object(origin, "console_home", return_value=self.base):
            self.reject_before_read("console_home")
        self.reader.assert_not_called()

    def test_wrong_volume_or_same_boot_remount(self):
        self.mount.return_value = replace(self.volume, uuid=UUID(int=1))
        self.reject_before_read("volume_changed")
        self.mount.return_value = replace(self.volume, device=self.volume.device + 1)
        self.reject_before_read("unexpected_volume")
        self.mount.return_value = self.volume
        self.previous = replace(self.previous, nodes=tuple(
            replace(n, device=n.device + 1) for n in self.previous.nodes))
        self.pin = handoff_digest(self.previous, self.run)
        self.reject_before_read("device_changed_within_boot")

    def test_missing_or_unexpected_database_members(self):
        (self.root / (DB + "-journal")).touch()
        self.reject_before_read("unexpected_data_members")
        (self.root / (DB + "-shm")).unlink()
        self.reject_before_read("observation_failed")

    def test_unsafe_links_or_permissions(self):
        db = self.root / DB
        db.chmod(0o644)
        self.reject_before_read("unsafe_file")
        db.chmod(0o600)
        os.link(db, self.base / "alias")
        self.reject_before_read("unsafe_type_or_link")
        db.unlink()
        db.symlink_to(self.base / "alias")
        self.reject_before_read("unexpected_type")

    def test_ancestor_link_cannot_redirect_an_anchor(self):
        alias = self.base / "alias"
        alias.symlink_to(self.base, target_is_directory=True)
        self.run = replace(self.run, candidate=alias / origin.BUNDLE)
        self.pin = handoff_digest(self.previous, self.run)
        self.reject_before_read("observation_failed")

    def test_manifest_and_signature_checked_before_database(self):
        with self.assertRaisesRegex(Rejected, "origin_rejected"):
            verify_handoff(self.previous, self.pin, replace(self.run, manifest=self.run.manifest + b" "))
        self.reader.return_value = b""
        self.reject_before_read("static_signature")
        self.reader.side_effect = [b"static\n", origin.Rejected("static_signature")]
        self.reject_before_read("origin_rejected")
        self.authorize.assert_not_called()

    def test_identical_program_bytes_on_a_new_inode(self):
        path = self.candidate / "Contents/MacOS/RadishLex"
        tmp = self.base / "replacement"
        tmp.write_bytes(path.read_bytes())
        tmp.chmod(0o700)
        tmp.replace(path)
        self.reject_before_read("program_changed")

    def test_program_bytes_checked_even_with_a_matching_tree_digest(self):
        name = "MacOS/RadishLex"
        self.run = replace(self.run, manifest=self.run.manifest.replace(
            sha(name.encode()).encode(), b"0" * 64))
        self.previous = replace(self.previous, manifest_sha256=sha(self.run.manifest))
        self.pin = handoff_digest(self.previous, self.run)
        self.reject_before_read("program_digest")

    def test_denied_or_lost_read_authority(self):
        self.authorize.return_value = 1
        self.reject_before_read("read_not_authorized")
        self.authorize.side_effect = [True, False]
        with self.assertRaisesRegex(Rejected, "read_not_authorized"):
            self.verify()
        self.assertEqual(self.read.call_count, 1)

    def test_concurrent_substitution_before_read(self):
        def substitute(batch, role):
            other = self.base / "replacement"
            other.write_bytes(self.data[DB])
            other.chmod(0o600)
            other.replace(self.root / DB)
            return True

        self.authorize.side_effect = substitute
        self.reject_before_read("entry_changed|path_changed|observation_failed")

    def test_change_during_read_stops_before_wal_and_releases_descriptors(self):
        pread = os.pread
        db = self.root / DB
        inode = db.stat().st_ino
        touched = []

        def mutate(fd, size, offset):
            chunk = pread(fd, size, offset)
            if not offset and os.fstat(fd).st_ino == inode:
                touched.append(fd)
                db.chmod(0o644)
            return chunk

        with patch.object(os, "pread", side_effect=mutate), self.assertRaisesRegex(Rejected, "entry_changed"):
            self.verify()
        self.assertEqual(self.read.call_count, 1)
        self.assertEqual(len(touched), 1)
        for fd in (touched[0], self.read.call_args.args[0].fd, self.read.call_args.args[1].fd):
            with self.assertRaises(OSError):
                os.fstat(fd)

    def test_new_program_member_stops_before_signature_or_database(self):
        (self.candidate / "Contents/extra").touch()
        self.reject_before_read("extra_program_entry")
        self.reader.assert_not_called()

    def test_new_holder_after_program_check(self):
        self.observe.side_effect = [self.conditions, replace(self.conditions, quiescent=False)]
        self.reject_before_read("unsafe_handoff")

    def test_wrong_db_or_wal_digest_stops_immediately(self):
        for field, count in (("database_sha256", 1), ("wal_sha256", 2)):
            self.read.reset_mock()
            other = replace(self.previous, **{field: sha(b"other")})
            with self.assertRaisesRegex(Rejected, "data_changed"):
                verify_handoff(other, handoff_digest(other, self.run), self.run)
            self.assertEqual(self.read.call_count, count)

    def test_boot_change_during_first_sample(self):
        self.session.side_effect = [self.boot, UUID(int=2345)]
        with self.assertRaisesRegex(Rejected, "mount_or_boot_changed"):
            self.verify()
        self.assertEqual(self.read.call_count, 2)

    def test_shm_time_change_between_samples_stops_before_second_read(self):
        def mount():
            if self.mount.call_count == 3:
                path = self.root / (DB + "-shm")
                info = path.stat()
                os.utime(path, ns=(info.st_atime_ns, info.st_mtime_ns + 1_000_000))
            return self.volume

        self.mount.side_effect = mount
        with self.assertRaisesRegex(Rejected, "window_changed"):
            self.verify()
        self.assertEqual(self.read.call_count, 2)


class HostVolumeTests(Fixture):
    """Explicit host-only coverage. Real volume and boot, still isolated files."""

    def environment(self):
        return darwin.boot_session(), darwin.data_volume()

    def test_live_data_volume_and_boot_with_synthetic_tree(self):
        self.assertIs(self.verify(), Comparison.SAME_DEVICE)


if __name__ == "__main__":
    unittest.main(defaultTest=("DarwinTests", "CaptureTests"))
