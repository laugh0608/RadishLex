"""Isolated SQLite lifecycle checks. No product launch, source registration or real home."""
from __future__ import annotations

import ctypes
import json
import os
import sqlite3
import stat
import subprocess
import sys
import tempfile
import unittest
from contextlib import closing
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock, patch
from uuid import UUID

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fresh_userdb as fresh
import restart_files as files
import restart_records as records
import verify_origin as origin
from restart_capture import handoff_bytes
from restart_custody import Review, Status, enroll, review
from restart_identity import Comparison, Phase, Rejected, Role
from restart_lifecycle import WriteResult, advance, begin, resume
from restart_records import Head, Journal
from test_restart_capture import ProgramFixture, sha

TERMS = (("shi", "室"), ("shiqiqingma", "拾柒晴码"),
         ("lanlvzhou", "兰铝轴"), ("boluonadeng", "菠萝拿灯"))


def connect(path: Path):
    return closing(sqlite3.connect(path.as_uri() + "?mode=rw", uri=True, timeout=0))


def seed(path: Path) -> WriteResult:
    with connect(path) as db:
        if db.execute("PRAGMA journal_mode=WAL").fetchone() != ("wal",):
            raise AssertionError("WAL unavailable")
        db.execute("CREATE TABLE terms (code TEXT, term TEXT, selections INTEGER DEFAULT 0)")
        db.executemany("INSERT INTO terms (code, term) VALUES (?, ?)", TERMS)
        db.commit()
    return WriteResult(fresh.version(path.lstat()))


def retain(path: Path) -> WriteResult:
    with connect(path) as db:
        db.setconfig(sqlite3.SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, True)
        db.execute("UPDATE terms SET selections=selections+1 WHERE code='shi'")
        db.commit()
        wal = fresh.identity(path.with_name(path.name + "-wal").lstat())
        shm = fresh.identity(path.with_name(path.name + "-shm").lstat())
    return WriteResult(fresh.version(path.lstat()), wal, shm)


def normal_close(path: Path) -> WriteResult:
    with connect(path) as db:
        if db.execute("SELECT COUNT(*) FROM terms").fetchone() != (4,):
            raise AssertionError("four synthetic terms expected")
    return WriteResult(fresh.version(path.lstat()))


class BatchFixture(ProgramFixture):
    def setUp(self):
        super().setUp()
        self.records = self.base / "records"
        self.anchors = self.base / "anchors"
        self.records.mkdir(mode=0o700)
        self.anchors.mkdir(mode=0o700)
        self.custody = Path(self.stack.enter_context(tempfile.TemporaryDirectory(
            prefix="imk-custody-test.", suffix=".noindex", dir=self.base.parent)))
        self.journal = Journal(self.records, self.anchors, self.run, self.custody)
        enroll(self.journal, sha(self.run.manifest), "a" * 40)
        self.allow = Mock(return_value=True)
        self.db = self.root / fresh.DB
        self.wal = self.root / (fresh.DB + "-wal")
        self.shm = self.root / (fresh.DB + "-shm")

    def start(self):
        self.head = begin(self.journal, sha(self.run.manifest), "a" * 40, self.allow)

    def step(self, phase, writer=None):
        self.head = advance(self.journal, self.head, phase, self.allow, writer=writer)
        self.assertIs(self.journal.load(self.head).phase, phase)

    def reserve(self):
        self.start()
        self.step(Phase.EMPTY_ROOT)
        self.step(Phase.RESERVED)

    def seeded(self):
        self.reserve()
        self.step(Phase.SEEDED, seed)


class LifecycleTests(BatchFixture):
    def test_real_wal_retention_reopen_checkpoint_and_rollback(self):
        self.reserve()
        initial_inode = self.db.stat().st_ino
        self.step(Phase.SEEDED, seed)
        self.assertEqual(os.listdir(self.root), [fresh.DB])
        self.assertIs(resume(self.journal, self.head), Comparison.SAME_DEVICE)
        before = self.journal.load(self.head).database_sha256
        self.step(Phase.RETAINED, retain)
        retained = self.journal.load(self.head)
        self.assertEqual(retained.database_sha256, before)
        self.assertEqual(retained.wal_sha256, sha(self.wal.read_bytes()))
        self.assertGreater(self.wal.stat().st_size, 0)
        self.assertIs(resume(self.journal, self.head), Comparison.SAME_DEVICE)
        with self.assertRaisesRegex(Rejected, "invalid_transition"):
            self.step(Phase.ROLLED_BACK)
        self.assertTrue(self.wal.exists() and self.shm.exists())

        def checkpoint(path):
            with connect(path) as db:
                self.assertEqual(db.execute("SELECT COUNT(*), sum(selections) FROM terms").fetchone(),
                                 (4, 1))
            return WriteResult(fresh.version(path.lstat()))

        self.step(Phase.CLOSED, checkpoint)
        self.assertFalse(self.wal.exists() or self.shm.exists())
        self.assertNotEqual(before, self.journal.load(self.head).database_sha256)
        self.assertEqual(initial_inode, self.db.stat().st_ino)
        self.assertIs(resume(self.journal, self.head), Comparison.SAME_DEVICE)
        self.step(Phase.ROLLED_BACK)
        self.assertFalse(self.root.exists())
        self.assertTrue(self.root.parent.is_dir())
        self.assertIs(resume(self.journal, self.head), Comparison.SAME_DEVICE)
        with self.assertRaisesRegex(Rejected, "invalid_transition"):
            self.step(Phase.EMPTY_ROOT)

    def test_normal_first_run_then_reopen(self):
        self.seeded()
        self.step(Phase.CLOSED, normal_close)
        self.assertEqual(set(os.listdir(self.root)), {"Rime", fresh.DB})
        self.step(Phase.CLOSED, normal_close)
        self.assertIs(resume(self.journal, self.head), Comparison.SAME_DEVICE)
        self.step(Phase.RETAINED, retain)
        self.step(Phase.CLOSED, normal_close)

    def test_early_rollback(self):
        self.start()
        self.step(Phase.EMPTY_ROOT)
        self.step(Phase.ROLLED_BACK)
        self.assertFalse(self.root.exists())

    def test_reserved_empty_database_is_its_own_phase(self):
        self.reserve()
        sample = self.journal.load(self.head)
        self.assertEqual(sample.database_sha256, sha(b""))
        with self.assertRaises(Rejected):
            replace(sample, phase=Phase.SEEDED).validate()
        self.step(Phase.ROLLED_BACK)

    def test_quiescent_disappearance_is_not_a_close(self):
        self.seeded()
        self.step(Phase.RETAINED, retain)
        self.shm.rename(self.base / "kept")
        with patch.object(files, "read_data") as read, self.assertRaises(Rejected):
            resume(self.journal, self.head)
        read.assert_not_called()
        self.assertTrue(self.wal.exists() and self.db.exists())

    def test_existing_root_never_adopted(self):
        self.root.mkdir(mode=0o700)
        with self.assertRaisesRegex(Rejected, "root_already_present"):
            self.start()
        self.assertTrue(self.root.exists())
        self.assertFalse(list(self.records.iterdir()))

    def test_same_bytes_new_inode_before_write(self):
        self.seeded()
        original = self.base / "kept"
        self.db.rename(original)
        self.db.write_bytes(original.read_bytes())
        self.db.chmod(0o600)
        writer = Mock()
        with self.assertRaisesRegex(Rejected, "object_changed"):
            self.step(Phase.CLOSED, writer)
        writer.assert_not_called()

    def test_denial_before_transition_and_unknown_holder(self):
        self.seeded()
        self.allow.return_value = 1
        with self.assertRaisesRegex(Rejected, "not_approved"):
            self.step(Phase.ROLLED_BACK)
        self.allow.return_value = True
        self.observe.return_value = replace(self.conditions, quiescent=False)
        with self.assertRaisesRegex(Rejected, "unsafe_handoff"):
            self.step(Phase.ROLLED_BACK)
        self.assertTrue(self.db.exists())
        self.assertEqual(self.journal.load(self.head).phase, Phase.SEEDED)

    def test_unknown_members_preserved(self):
        self.seeded()
        self.step(Phase.CLOSED, normal_close)
        extra = self.root / "Rime" / "unknown"
        extra.touch()
        with self.assertRaises(Rejected):
            self.step(Phase.ROLLED_BACK)
        self.assertTrue(self.db.exists() and extra.exists())

    def test_rime_replaced_before_first_run_blocks_writer(self):
        self.seeded()
        rime = self.root / "Rime"
        kept = self.base / "kept"

        def replace_directory(volume):
            if rime.exists() and not kept.exists():
                rime.rename(kept)
                rime.mkdir(mode=0o700)
            return self.conditions

        self.observe.side_effect = replace_directory
        writer = Mock()
        with self.assertRaisesRegex(Rejected, "rime_changed"):
            self.step(Phase.CLOSED, writer)
        writer.assert_not_called()
        self.assertTrue(kept.is_dir() and rime.is_dir() and self.db.exists())

    def test_new_sidecars_require_writer_evidence(self):
        self.seeded()
        with self.assertRaisesRegex(Rejected, "writer_sidecars"):
            self.step(Phase.RETAINED, lambda path: replace(retain(path), wal=None))
        self.assertTrue(self.wal.exists() and self.shm.exists())
        with self.assertRaisesRegex(Rejected, "custody_pending"):
            resume(self.journal, self.head)

    def test_retained_pair_cannot_be_declared_closed(self):
        self.seeded()
        with self.assertRaisesRegex(Rejected, "unexpected_data_members"):
            self.step(Phase.CLOSED, retain)
        self.assertTrue(self.wal.exists() and self.shm.exists())

    def test_rollback_interruption_never_replays_a_deletion(self):
        self.seeded()
        with patch.object(os, "rmdir", side_effect=OSError("interrupted")), \
                self.assertRaisesRegex(Rejected, "transition_failed"):
            self.step(Phase.ROLLED_BACK)
        self.assertFalse(self.db.exists())
        self.assertTrue(self.root.is_dir())
        with self.assertRaisesRegex(Rejected, "custody_pending"):
            self.step(Phase.ROLLED_BACK)


class PlatformBoundaryTests(BatchFixture):
    """V2 describes the data while both program trees are present."""

    def test_pre_copy_absence_is_not_v2_absent(self):
        self.installed.rename(self.base / "not-installed")
        support = os.open(self.root.parent, fresh.DIR_FLAGS)
        self.addCleanup(os.close, support)
        self.assertIsNone(fresh.baseline(support, sha(self.run.manifest)).root)
        with self.assertRaisesRegex(Rejected, "baseline_failed"):
            self.start()
        self.assertEqual(review(self.journal), Review(Status.PENDING, Phase.ABSENT))
        self.assertFalse(list(self.records.iterdir()))
        self.assertFalse(self.root.exists())

    def test_withdrawn_program_blocks_even_confirmed_data_rollback(self):
        self.seeded()
        self.step(Phase.CLOSED, normal_close)
        before = fresh.version(self.db.stat())
        self.installed.rename(self.base / "withdrawn")
        self.authorize.reset_mock()
        with self.assertRaisesRegex(Rejected, "observation_failed"):
            self.step(Phase.ROLLED_BACK)
        self.authorize.assert_not_called()
        self.assertEqual(review(self.journal), Review(Status.CONFIRMED, Phase.CLOSED, self.head))
        self.assertEqual(fresh.version(self.db.stat()), before)
        self.assertTrue((self.root / "Rime").is_dir())

    def test_disappeared_rime_is_not_an_earlier_seeded_phase(self):
        self.seeded()
        self.step(Phase.CLOSED, normal_close)
        (self.root / "Rime").rename(self.base / "withdrawn-rime")
        self.authorize.reset_mock()
        with self.assertRaisesRegex(Rejected, "observation_failed"):
            self.step(Phase.ROLLED_BACK)
        self.authorize.assert_not_called()
        self.assertEqual(review(self.journal), Review(Status.CONFIRMED, Phase.CLOSED, self.head))
        self.assertEqual(os.listdir(self.root), [fresh.DB])

    def test_data_terminal_does_not_certify_platform_exit(self):
        self.seeded()
        self.step(Phase.ROLLED_BACK)
        self.assertFalse(self.root.exists())
        self.assertTrue(self.installed.is_dir())
        self.assertIs(resume(self.journal, self.head), Comparison.SAME_DEVICE)
        self.installed.rename(self.base / "withdrawn")
        self.assertEqual(review(self.journal), Review(Status.TERMINAL, Phase.ROLLED_BACK, self.head))
        with self.assertRaisesRegex(Rejected, "observation_failed"):
            resume(self.journal, self.head)
        self.assertFalse(self.root.exists())


class PreservationTests(ProgramFixture):
    """Same-session file contracts only. No archive or platform executor."""

    def setUp(self):
        super().setUp()
        self.support = os.open(self.root.parent, fresh.DIR_FLAGS)
        self.addCleanup(os.close, self.support)
        self.manifest_digest = sha(self.run.manifest)
        initial = fresh.baseline(self.support, self.manifest_digest)
        root = fresh.create_root(self.support, initial)
        self.receipt = fresh.reserve_database(self.support, root)
        self.db = self.root / fresh.DB
        seed(self.db)
        self.rime = self.root / "Rime"
        (self.rime / "nested").mkdir(mode=0o700, parents=True)
        (self.rime / "nested" / "sample").write_bytes(b"synthetic")
        self.kept = self.run.rehearsal_root() / "kept"
        self.kept.mkdir(mode=0o700)

    def move_fixture(self, role):
        # Exercise Darwin's no-replace operation only on the two fixed test slots.
        self.assertEqual(self.run.rehearsal_root(), self.base)
        self.assertEqual(self.kept.parent, self.base)
        source, slot = {
            Role.BUNDLE: (self.installed, b"installed-imk"),
            Role.ROOT: (self.root, b"data-root"),
        }[role]
        self.assertTrue(source.is_relative_to(self.home))
        rename = ctypes.CDLL(None, use_errno=True).renameatx_np
        rename.argtypes = (ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p,
                           ctypes.c_uint)
        rename.restype = ctypes.c_int
        flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW_ANY
        parent = os.open(source.parent, flags)
        self.addCleanup(os.close, parent)
        target = os.open(self.kept, flags)
        self.addCleanup(os.close, target)
        if rename(parent, os.fsencode(source.name), target, slot, 0x00000004) != 0:  # RENAME_EXCL
            error = ctypes.get_errno()
            raise OSError(error, os.strerror(error))

    def snapshot(self, root):
        # Renaming can change the root's ctime. Descendants must keep their versions.
        info = root.lstat()
        self.assertTrue(stat.S_ISDIR(info.st_mode))
        tree = {".": fresh.version(info)[:-1]}
        pending = list(root.iterdir())
        while pending:
            path = pending.pop()
            info = path.lstat()
            digest = None
            if stat.S_ISDIR(info.st_mode):
                pending.extend(path.iterdir())
            else:
                self.assertTrue(stat.S_ISREG(info.st_mode) and info.st_nlink == 1)
                if path != root / (fresh.DB + "-shm"):
                    digest = sha(path.read_bytes())
            tree[str(path.relative_to(root))] = (fresh.version(info), digest)
        return tree

    def test_dangling_first_slot_cannot_be_overwritten(self):
        slot = self.kept / "installed-imk"
        slot.symlink_to("missing")
        before = self.snapshot(self.installed), self.snapshot(self.root)
        with self.assertRaises(FileExistsError):
            self.move_fixture(Role.BUNDLE)
        self.assertEqual(os.readlink(slot), "missing")
        self.assertEqual((self.snapshot(self.installed), self.snapshot(self.root)), before)

    def test_second_slot_collision_leaves_program_preserved_and_data_in_place(self):
        retain(self.db)
        program, data = self.snapshot(self.installed), self.snapshot(self.root)
        self.move_fixture(Role.BUNDLE)
        slot = self.kept / "data-root"
        slot.mkdir(mode=0o700)
        existing = fresh.version(slot.lstat())
        with self.assertRaises(FileExistsError):
            self.move_fixture(Role.ROOT)
        self.assertEqual(fresh.version(slot.lstat()), existing)
        self.assertFalse(os.path.lexists(self.installed))
        self.assertEqual(self.snapshot(self.kept / "installed-imk"), program)
        self.assertEqual(self.snapshot(self.root), data)
        with self.assertRaisesRegex(fresh.Rejected, "root_already_present"):
            fresh.baseline(self.support, self.manifest_digest)

    def test_moving_program_alone_does_not_free_the_data_root(self):
        retain(self.db)
        program, data = self.snapshot(self.installed), self.snapshot(self.root)
        candidate = self.snapshot(self.candidate)
        self.move_fixture(Role.BUNDLE)
        self.assertFalse(os.path.lexists(self.installed))
        self.assertEqual(self.snapshot(self.kept / "installed-imk"), program)
        self.assertEqual(self.snapshot(self.root), data)
        with self.assertRaisesRegex(fresh.Rejected, "root_already_present"):
            fresh.baseline(self.support, self.manifest_digest)

        kept = self.kept / "data-root"
        self.move_fixture(Role.ROOT)
        self.assertEqual(self.snapshot(kept), data)
        self.assertEqual(fresh.identity(kept.lstat()), self.receipt.root)
        initial = fresh.baseline(self.support, self.manifest_digest)
        new = fresh.reserve_database(self.support, fresh.create_root(self.support, initial))
        self.assertNotEqual(new.root, self.receipt.root)
        self.assertNotEqual(new.database, self.receipt.database)
        with self.assertRaisesRegex(fresh.Rejected, "root_changed"):
            fresh.plan_removal(self.support, self.receipt, lambda: True)
        self.assertEqual(self.snapshot(kept), data)
        self.assertEqual(self.snapshot(self.kept / "installed-imk"), program)
        self.assertEqual(self.snapshot(self.candidate), candidate)
        self.assertEqual(self.db.stat().st_size, 0)

    def test_original_reservation_and_closed_version_survive_separate_withdrawal(self):
        closed = fresh.version(self.db.stat()), sha(self.db.read_bytes())
        self.installed.rename(self.base / "withdrawn")
        with self.assertRaisesRegex(fresh.Rejected, "unexpected_contents"):
            fresh.plan_removal(self.support, self.receipt, lambda: True)
        kept = self.base / "kept-rime"
        self.rime.rename(kept)
        with self.assertRaisesRegex(fresh.Rejected, "not_quiet"):
            fresh.plan_removal(self.support, self.receipt, lambda: False)
        plan = fresh.plan_removal(self.support, self.receipt, lambda: True)
        self.assertEqual((plan.database_version, plan.digest), closed)
        fresh.remove(self.support, plan, lambda: True)
        fresh.absent(self.support)
        self.assertEqual((kept / "nested" / "sample").read_bytes(), b"synthetic")

    def test_platform_absence_does_not_allow_removal_with_sidecars(self):
        retain(self.db)
        self.installed.rename(self.base / "withdrawn")
        self.rime.rename(self.base / "kept-rime")
        with self.assertRaisesRegex(fresh.Rejected, "unexpected_contents"):
            fresh.plan_removal(self.support, self.receipt, lambda: True)
        self.assertEqual(set(os.listdir(self.root)), {fresh.DB, fresh.DB + "-wal", fresh.DB + "-shm"})

    def test_reservation_alone_does_not_prove_closed_contents(self):
        closed = fresh.version(self.db.stat()), sha(self.db.read_bytes())
        self.installed.rename(self.base / "withdrawn")
        self.rime.rename(self.base / "kept-rime")
        with connect(self.db) as db:
            db.execute("UPDATE terms SET selections=1 WHERE code='shi'")
            db.commit()
        plan = fresh.plan_removal(self.support, self.receipt, lambda: True)
        self.assertNotEqual(plan.database_version, closed[0])
        self.assertNotEqual(plan.digest, closed[1])
        self.assertTrue(self.db.exists())


class RecordTests(BatchFixture):
    def test_only_exact_record_names_allowed(self):
        self.start()
        (self.anchors / "1.pin").rename(self.anchors / "1.PIN")
        with self.assertRaisesRegex(Rejected, "record_names"):
            resume(self.journal, self.head)

    def test_independent_latest_head_and_private_files(self):
        self.start()
        old = self.head
        self.step(Phase.EMPTY_ROOT)
        restored = Journal(self.records, self.anchors, self.run, self.custody)
        self.assertIs(resume(restored, self.head), Comparison.SAME_DEVICE)
        self.assertEqual(len(list(self.records.iterdir())), 2)
        self.assertEqual(len(list(self.anchors.iterdir())), 4)
        for path in (*self.records.iterdir(), *self.anchors.iterdir()):
            self.assertEqual(path.stat().st_mode & 0o7777, 0o600)
            self.assertEqual(path.stat().st_nlink, 1)
        for invalid in (old, Head(2, old.digest), Head(True, self.head.digest)):
            with self.assertRaises(Rejected):
                resume(restored, invalid)
        with self.assertRaisesRegex(Rejected, "custody_head_mismatch"):
            self.start()

    def test_canonical_format_and_batch_binding(self):
        self.start()
        sample = self.journal.load(self.head)
        canonical = handoff_bytes(sample, self.run)
        raw = (self.records / "1.json").read_bytes()
        self.assertEqual(json.loads(raw)[2], json.loads(canonical))
        for malformed in (raw + b" ", raw.replace(b'"version":2', b'"version":2,"version":2'),
                          raw.replace(b'"absent"', b'"unknown"'),
                          raw.replace(b'"version":2', b'"version":true'), b"{}"):
            with self.assertRaises(Rejected):
                records._decode(malformed, self.run, 1, None)
        with self.assertRaisesRegex(Rejected, "record_binding"):
            replace(self.journal, run=replace(self.run, batch=UUID(int=555))).load(self.head)
        with self.assertRaisesRegex(Rejected, "outside_rehearsal"):
            replace(self.journal, run=replace(self.run, home=self.base / "different")).load(self.head)

    def test_altered_ancestor_cannot_be_repaired_by_changing_its_pin(self):
        self.reserve()
        path = self.records / "1.json"
        edited = path.read_bytes().replace(b'"cdhash":"' + b"a" * 40, b'"cdhash":"' + b"b" * 40)
        path.write_bytes(edited)
        (self.anchors / "1.pin").write_bytes(sha(edited).encode())
        with self.assertRaisesRegex(Rejected, "record_binding"):
            resume(self.journal, self.head)

    def test_links_swapped_anchors_and_unsafe_modes(self):
        self.start()
        path = self.records / "1.json"
        path.chmod(0o644)
        with self.assertRaisesRegex(Rejected, "unsafe_record"):
            resume(self.journal, self.head)
        path.chmod(0o600)
        alias = self.base / "alias"
        os.link(path, alias)
        with self.assertRaisesRegex(Rejected, "unsafe_record"):
            resume(self.journal, self.head)
        path.unlink()
        path.symlink_to(alias)
        with self.assertRaisesRegex(Rejected, "unsafe_record"):
            resume(self.journal, self.head)
        with self.assertRaises(Rejected):
            resume(replace(self.journal, anchors=self.records), self.head)

    def test_new_intent_is_exclusive(self):
        self.start()
        intent = self.anchors / "2.intent"
        write = records._write

        def race(fd, name, raw):
            intent.write_bytes(b"independent")
            write(fd, name, raw)

        with patch.object(records, "_write", side_effect=race), self.assertRaises(Rejected):
            self.step(Phase.EMPTY_ROOT)
        self.assertEqual(intent.read_bytes(), b"independent")
        self.assertFalse(self.root.exists())

    def test_process_interruption_after_creation_does_not_reissue(self):
        self.start()
        write = records._write

        def fail_pin(fd, name, raw):
            if name == "2.pin":
                raise OSError("interrupted")
            write(fd, name, raw)

        with patch.object(records, "_write", side_effect=fail_pin), self.assertRaisesRegex(
                Rejected, "record_io"):
            self.step(Phase.EMPTY_ROOT)
        self.assertTrue(self.root.is_dir())
        self.assertTrue((self.records / "2.json").exists())
        self.assertTrue((self.anchors / "2.intent").exists())
        with self.assertRaisesRegex(Rejected, "custody_pending"):
            self.step(Phase.EMPTY_ROOT)

    def test_writer_interruption_preserves_old_head_and_new_state(self):
        self.reserve()

        def interrupted(path):
            seed(path)
            raise OSError("interrupted")

        with self.assertRaisesRegex(Rejected, "transition_failed"):
            self.step(Phase.SEEDED, interrupted)
        self.assertGreater(self.db.stat().st_size, 0)
        self.assertEqual(self.head.number, 3)
        with self.assertRaisesRegex(Rejected, "custody_pending"):
            self.step(Phase.SEEDED, seed)

    def test_device_change_requires_a_different_boot_after_reload(self):
        self.seeded()
        raw = (self.records / "4.json").read_bytes()
        node = files.Entry.node

        def renumbered(entry, role):
            result = node(entry, role)
            return replace(result, device=result.device + 1)

        with patch.object(files.Entry, "node", renumbered):
            with self.assertRaisesRegex(Rejected, "device_changed_within_boot"):
                resume(self.journal, self.head)
            self.session.return_value = UUID(int=5678)
            self.assertIs(resume(self.journal, self.head), Comparison.RENUMBERED)
        self.assertEqual((self.records / "4.json").read_bytes(), raw)

    def test_replacement_inside_writer_stops_and_never_rolls_back(self):
        self.reserve()

        def substitute(path):
            path.rename(self.base / "kept")
            path.touch(mode=0o600)
            return seed(path)

        with self.assertRaisesRegex(Rejected, "creation_identity"):
            self.step(Phase.SEEDED, substitute)
        with self.assertRaisesRegex(Rejected, "custody_pending"):
            self.step(Phase.ROLLED_BACK)
        self.assertTrue(self.db.exists() and (self.base / "kept").exists())


class ProductSeedTests(BatchFixture):
    """Explicit offline integration. Build only the CLI in a private target."""

    def test_cli_four_terms(self):
        target = self.base / "cli-target"
        subprocess.run([origin.ROOT / "scripts/run-low-impact.sh", "cargo", "build",
                        "--offline", "--locked", "--target-dir", target, "-p", "radishlex-ime-cli"],
                       cwd=origin.ROOT, stdin=subprocess.DEVNULL, check=True, timeout=300)
        binary = target / "debug/radishlex-ime-cli"

        def cli(path, *args):
            return subprocess.run([binary, *args, "--db", path], cwd=self.base,
                                  stdin=subprocess.DEVNULL, capture_output=True, timeout=15,
                                  check=True, text=True).stdout

        def write(path):
            for code, term in TERMS:
                cli(path, "dict", "add", "--input", code, "--text", term)
            status = cli(path, "learn", "status").splitlines()
            for line in ("schema_version: 9", "  active_user_terms: 4", "  selection_events: 0",
                         "  ranker_weights: 0", "  negative_feedback: 0", "  deleted_tombstones: 0",
                         "  import_batches: 0"):
                self.assertIn(line, status)
            for code, term in TERMS:
                detail = cli(path, "learn", "case-status", "--input", code,
                             "--text", term, "--context", "editor")
                self.assertIn("term:\n  present: true\n  source: manual_add\n  status: active\n", detail)
                self.assertIn("ranker_weight:\n  present: false\n", detail)
            return WriteResult(fresh.version(path.lstat()))

        self.reserve()
        self.step(Phase.SEEDED, write)
        self.assertIs(resume(self.journal, self.head), Comparison.SAME_DEVICE)
        self.step(Phase.ROLLED_BACK)
        self.assertFalse(self.root.exists())


if __name__ == "__main__":
    unittest.main(defaultTest=("LifecycleTests", "RecordTests",
                               "PlatformBoundaryTests", "PreservationTests"))
