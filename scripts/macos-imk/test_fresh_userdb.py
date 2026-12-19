"""Synthetic Application Support only. Never select or query a system input source."""
from __future__ import annotations

import hashlib
import json
import os
import sqlite3
import sys
import tempfile
import unittest
from contextlib import closing
from pathlib import Path
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fresh_userdb as fresh

MANIFEST = "7" * 64


def digest(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


class FreshRootTests(unittest.TestCase):
    def setUp(self):
        target = Path(__file__).resolve().parents[2] / "target"
        target.mkdir(exist_ok=True)
        self.assertEqual(target.resolve(strict=True), target)
        temp = tempfile.TemporaryDirectory(prefix="imk-fresh-test.", dir=target)
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.support = self.base / "Application Support"
        self.support.mkdir(mode=0o700)
        self.root = self.support / fresh.ROOT
        self.db = self.root / fresh.DB
        self.fd = os.open(self.support, fresh.DIR_FLAGS)
        self.addCleanup(os.close, self.fd)
        self.start = fresh.baseline(self.fd, MANIFEST)

    def plan(self, receipt):
        return fresh.plan_removal(self.fd, receipt, lambda: True)

    def reserve(self):
        self.created = fresh.create_root(self.fd, self.start)
        self.owned = fresh.reserve_database(self.fd, self.created)
        return self.owned

    def test_from_absence_through_sqlite_and_back(self):
        userdb = self.reserve()
        self.assertEqual(self.root.stat().st_mode & 0o777, 0o700)
        self.assertEqual(self.db.stat().st_mode & 0o777, 0o600)
        with closing(sqlite3.connect(self.db)) as db:
            self.assertEqual(db.execute("PRAGMA journal_mode=WAL").fetchone()[0], "wal")
            db.execute("CREATE TABLE demo(value TEXT)")
            db.execute("INSERT INTO demo VALUES ('synthetic')")
            db.commit()
            with self.assertRaisesRegex(fresh.Rejected, "unexpected_contents"):
                self.plan(userdb)
        for receipt in (self.start, self.created, userdb):
            raw = receipt.encode()
            self.assertEqual(fresh.Receipt.load(raw, digest(raw), MANIFEST), receipt)
        plan = self.plan(userdb)
        self.assertEqual(plan.digest, digest(self.db.read_bytes()))
        guard = Mock(return_value=True)
        fresh.remove(self.fd, plan, guard)
        self.assertEqual(guard.call_count, 3)
        self.assertFalse(self.root.exists())
        self.assertTrue(self.support.is_dir())
        with self.assertRaises(FileNotFoundError):
            fresh.remove(self.fd, plan, guard)

    def test_empty_root_before_seed(self):
        receipt = fresh.create_root(self.fd, self.start)
        plan = self.plan(receipt)
        fresh.remove(self.fd, plan, lambda: True)
        self.assertFalse(self.root.exists())

    def test_refuse_preexisting_parent_and_creation_race(self):
        for mode in (0o755, 0o700):
            with self.subTest(mode=mode):
                self.root.mkdir(mode=mode)
                with self.assertRaises(fresh.Rejected):
                    fresh.baseline(self.fd, MANIFEST)
                with self.assertRaises(FileExistsError):
                    fresh.create_root(self.fd, self.start)
                self.root.rmdir()

    def test_dangling_symlink_is_not_absence(self):
        self.root.symlink_to(self.base / "absent")
        with self.assertRaises(fresh.Rejected):
            fresh.baseline(self.fd, MANIFEST)
        with self.assertRaises(FileExistsError):
            fresh.create_root(self.fd, self.start)

    def test_support_replaced_or_writable(self):
        self.support.rename(self.base / "old")
        self.support.mkdir(mode=0o700)
        other = os.open(self.support, fresh.DIR_FLAGS)
        self.addCleanup(os.close, other)
        with self.assertRaisesRegex(fresh.Rejected, "support_changed"):
            fresh.create_root(other, self.start)
        self.support.chmod(0o777)
        with self.assertRaisesRegex(fresh.Rejected, "unsafe_support"):
            fresh.baseline(other, MANIFEST)
        self.assertFalse(self.root.exists())

    def test_prior_database_must_not_be_adopted(self):
        root = fresh.create_root(self.fd, self.start)
        self.db.write_bytes(b"preserve")
        self.db.chmod(0o600)
        with self.assertRaises(fresh.Rejected):
            fresh.reserve_database(self.fd, root)
        with self.assertRaises(fresh.Rejected):
            self.plan(root)
        self.assertEqual(self.db.read_bytes(), b"preserve")

    def test_pins_and_strict_receipt_shape(self):
        raw = self.reserve().encode()
        for data, pin, manifest in ((raw, "0" * 64, MANIFEST), (raw, digest(raw), "8" * 64),
                                    (raw + b" ", digest(raw + b" "), MANIFEST)):
            with self.assertRaises(fresh.Rejected):
                fresh.Receipt.load(data, pin, manifest)
        for edit in ({"root": None}, {"database": [True] * 7}, {"extra": 1}):
            other = json.dumps({**json.loads(raw), **edit}).encode()
            with self.assertRaises(fresh.Rejected):
                fresh.Receipt.load(other, digest(other), MANIFEST)

    def test_root_identity_and_permissions(self):
        self.reserve()
        self.root.chmod(0o755)
        with self.assertRaises(fresh.Rejected):
            self.plan(self.owned)
        self.root.rename(self.base / "kept")
        self.root.mkdir(mode=0o700)
        with self.assertRaisesRegex(fresh.Rejected, "root_changed"):
            self.plan(self.created)

    def test_replaced_root_link_is_never_followed(self):
        root = fresh.create_root(self.fd, self.start)
        kept = self.base / "kept"
        self.root.rename(kept)
        self.root.symlink_to(kept)
        with self.assertRaises(OSError):
            self.plan(root)
        self.assertTrue(kept.exists())

    def test_same_bytes_new_inode_refused(self):
        self.reserve()
        self.db.rename(self.root.parent / "old")
        self.db.touch(mode=0o600)
        with self.assertRaisesRegex(fresh.Rejected, "database_changed"):
            self.plan(self.owned)

    def test_unsafe_links_and_mode(self):
        self.reserve()
        kept = self.base / "other"
        self.db.chmod(0o644)
        with self.assertRaises(fresh.Rejected):
            self.plan(self.owned)
        self.db.chmod(0o600)
        os.link(self.db, kept)
        with self.assertRaises(fresh.Rejected):
            self.plan(self.owned)
        self.db.unlink()
        self.db.symlink_to(kept)
        with self.assertRaises(fresh.Rejected):
            self.plan(self.owned)
        self.assertTrue(kept.exists())

    def test_unattributed_files_preserve_database(self):
        self.reserve()
        for name in ("userdb.sqlite3-wal", "userdb.sqlite3-shm", "userdb.sqlite3-journal",
                     "settings.json", ".DS_Store", "Rime"):
            with self.subTest(name=name):
                extra = self.root / name
                extra.touch(mode=0o600)
                with self.assertRaises(fresh.Rejected):
                    self.plan(self.owned)
                self.assertTrue(self.db.exists())
                extra.unlink()

    def test_missing_database_is_not_empty_root_success(self):
        self.reserve()
        self.db.unlink()
        with self.assertRaises(fresh.Rejected):
            self.plan(self.owned)
        self.assertTrue(self.root.exists())

    def test_quiescence_requires_explicit_positive_check(self):
        plan = self.plan(self.reserve())
        for result in (False, None, 1, "unavailable"):
            with self.assertRaisesRegex(fresh.Rejected, "not_quiet"):
                fresh.plan_removal(self.fd, self.owned, lambda: result)
            with self.assertRaisesRegex(fresh.Rejected, "not_quiet"):
                fresh.remove(self.fd, plan, lambda: result)
            self.assertTrue(self.db.exists())
        with self.assertRaises(OSError):
            fresh.remove(self.fd, plan, Mock(side_effect=OSError("unavailable")))
        self.assertTrue(self.db.exists())

    def test_new_holder_after_hash_blocks_unlink(self):
        plan = self.plan(self.reserve())
        with self.assertRaisesRegex(fresh.Rejected, "not_quiet"):
            fresh.remove(self.fd, plan, Mock(side_effect=[True, False]))
        self.assertTrue(self.db.is_file())

    def test_sidecar_after_hash_blocks_unlink(self):
        plan = self.plan(self.reserve())

        def new_wal():
            (self.root / (fresh.DB + "-wal")).touch(mode=0o600)
            return True

        checks = iter((lambda: True, new_wal))
        with self.assertRaisesRegex(fresh.Rejected, "root_modified"):
            fresh.remove(self.fd, plan, lambda: next(checks)())
        self.assertTrue(self.db.is_file())

    def test_wrong_manifest_and_cross_run_replay(self):
        for wrong in ("", "a" * 63, "A" * 64, "0" * 64 + "\n"):
            with self.assertRaisesRegex(fresh.Rejected, "manifest"):
                fresh.baseline(self.fd, wrong)
        first = self.plan(self.reserve())
        self.root.rename(self.base / "earlier")
        self.reserve()
        with self.assertRaisesRegex(fresh.Rejected, "root_changed"):
            fresh.remove(self.fd, first, lambda: True)
        self.assertTrue(self.db.exists())

    def test_write_after_approval_is_not_silently_deleted(self):
        plan = self.plan(self.reserve())
        self.db.write_bytes(b"changed")
        with self.assertRaisesRegex(fresh.Rejected, "removal_plan_changed"):
            fresh.remove(self.fd, plan, lambda: True)
        self.assertEqual(self.db.read_bytes(), b"changed")

    def test_replacement_during_final_guard(self):
        plan = self.plan(self.reserve())

        def replace_db():
            self.db.rename(self.base / "first")
            self.db.touch(mode=0o600)
            return True

        with self.assertRaises(fresh.Rejected):
            fresh.remove(self.fd, plan, replace_db)
        self.assertTrue(self.db.exists())

    def test_partial_removal_stops_and_cannot_replay(self):
        plan = self.plan(self.reserve())
        with self.assertRaisesRegex(fresh.Rejected, "not_quiet"):
            fresh.remove(self.fd, plan, Mock(side_effect=[True, True, False]))
        self.assertFalse(self.db.exists())
        self.assertTrue(self.root.is_dir())
        with self.assertRaises(fresh.Rejected):
            fresh.remove(self.fd, plan, lambda: True)

    def test_unknown_file_after_unlink_stops_rmdir(self):
        plan = self.plan(self.reserve())

        def guard():
            if not self.db.exists():
                (self.root / "preserve").touch()
            return True

        with self.assertRaises(fresh.Rejected):
            fresh.remove(self.fd, plan, guard)
        self.assertTrue((self.root / "preserve").is_file())

    def test_wrong_owner(self):
        receipt = self.reserve()
        with patch.object(os, "getuid", return_value=os.geteuid() + 1):
            with self.assertRaises(fresh.Rejected):
                self.plan(receipt)


if __name__ == "__main__":
    unittest.main()
