"""Controller handoffs using only synthetic IMK rehearsal and custody directories."""
from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import unittest
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock, patch
from uuid import UUID

sys.path.insert(0, str(Path(__file__).resolve().parent))
import restart_custody as custody
import restart_darwin as darwin
import restart_records as records
import verify_origin as origin
from restart_capture import Conditions, Inspection
from restart_custody import Review, Status, enroll, review
from restart_identity import Comparison, Phase, Rejected
from restart_lifecycle import advance, begin, resume
from restart_records import Head, Journal
from test_restart_lifecycle import BatchFixture, seed, sha


def contents(directory):
    return {path.name: path.read_bytes() for path in directory.iterdir()}


class CustodyTests(BatchFixture):
    def test_enrollment_is_explicit_and_bound_to_one_scope(self):
        self.assertEqual(review(self.journal), Review(Status.REGISTERED, None))
        self.assertNotEqual(self.custody.parent, self.records.parent)
        initial = contents(self.custody)
        self.assertEqual(initial.keys(), {"registration", "state"})
        for path in self.custody.iterdir():
            self.assertEqual(path.stat().st_mode & 0o7777, 0o600)
            self.assertEqual(path.stat().st_nlink, 1)
            self.assertNotIn(os.fsencode(self.base), path.read_bytes())
        with self.assertRaisesRegex(Rejected, "custody_already_registered"):
            enroll(self.journal, sha(self.run.manifest), "a" * 40)
        with self.assertRaisesRegex(Rejected, "outside_custody"):
            review(replace(self.journal, custody=self.anchors))
        for run in (replace(self.run, batch=UUID(int=721)), replace(self.run, manifest=b"other")):
            with self.assertRaisesRegex(Rejected, "custody_binding"):
                review(replace(self.journal, run=run))
        for manifest, cdhash in ((sha(b"other"), "a" * 40), (sha(self.run.manifest), "b" * 40)):
            with self.assertRaisesRegex(Rejected, "custody_binding"):
                begin(self.journal, manifest, cdhash, self.allow)
        self.allow.assert_not_called()
        self.assertEqual(contents(self.custody), initial)

    def test_blank_or_copied_controller_cannot_adopt_history(self):
        self.start()
        other = Path(self.stack.enter_context(tempfile.TemporaryDirectory(
            prefix="imk-custody-test.", dir=self.base.parent)))
        swapped = replace(self.journal, custody=other)
        with self.assertRaisesRegex(Rejected, "custody_incomplete"):
            resume(swapped, self.head)
        with self.assertRaisesRegex(Rejected, "incomplete_or_stale_history"):
            enroll(swapped, sha(self.run.manifest), "a" * 40)
        self.assertFalse(list(other.iterdir()))
        for name, data in contents(self.custody).items():
            (other / name).touch(mode=0o600)
            (other / name).write_bytes(data)
        with self.assertRaisesRegex(Rejected, "custody_binding"):
            review(swapped)

    def test_missing_controller_state_never_inferred_from_local_files(self):
        self.start()
        self.allow.reset_mock()
        self.observe.reset_mock()
        (self.custody / "state").rename(self.base / "lost")
        for action in (lambda: review(self.journal), lambda: resume(self.journal, self.head),
                       lambda: self.step(Phase.EMPTY_ROOT), self.start):
            with self.assertRaisesRegex(Rejected, "custody_incomplete"):
                action()
        with self.assertRaisesRegex(Rejected, "custody_already_registered"):
            enroll(self.journal, sha(self.run.manifest), "a" * 40)
        self.assertFalse((self.custody / "state").exists())
        self.assertFalse(self.root.exists())
        self.observe.assert_not_called()
        self.allow.assert_not_called()

    def test_corruption_links_permissions_and_unexpected_members(self):
        self.start()
        path = self.custody / "state"
        saved = path.read_bytes()
        for damaged in (b"{}", saved + b" ", saved[:-2], saved.replace(b"absent", b"seeded"),
                        saved.replace(self.head.digest.encode(), b"0" * 64)):
            path.write_bytes(damaged)
            with self.assertRaises(Rejected):
                review(self.journal)
        path.write_bytes(saved)
        path.chmod(0o644)
        with self.assertRaisesRegex(Rejected, "unsafe_record"):
            review(self.journal)
        path.chmod(0o600)
        alias = self.base / "alias"
        os.link(path, alias)
        with self.assertRaisesRegex(Rejected, "unsafe_record"):
            review(self.journal)
        path.unlink()
        path.symlink_to(alias)
        with self.assertRaisesRegex(Rejected, "unsafe_record"):
            review(self.journal)
        (self.custody / "extra").touch()
        with self.assertRaisesRegex(Rejected, "custody_incomplete"):
            review(self.journal)

    def test_rollback_cannot_be_replayed_as_absent(self):
        self.start()
        first = self.head
        state = self.custody / "state"
        original = state.read_bytes()
        self.step(Phase.EMPTY_ROOT)
        self.step(Phase.ROLLED_BACK)
        terminal = self.head
        self.assertFalse(self.root.exists())
        self.assertEqual(review(self.journal), Review(Status.TERMINAL, Phase.ROLLED_BACK, terminal))
        with self.assertRaisesRegex(Rejected, "invalid_transition"):
            self.step(Phase.EMPTY_ROOT)
        # Restore both local trees AND the caller's old head. Both phases lack the root.
        for directory in (self.records, self.anchors):
            for path in list(directory.iterdir()):
                if not path.name.startswith("1."):
                    path.rename(self.base / path.name)
        self.assertIs(self.journal.load(first).phase, Phase.ABSENT)
        self.observe.reset_mock()
        self.allow.reset_mock()
        for action in (lambda: resume(self.journal, first), self.start,
                       lambda: advance(self.journal, first, Phase.EMPTY_ROOT, self.allow)):
            with self.assertRaisesRegex(Rejected, "custody_head_mismatch"):
                action()
        with self.assertRaisesRegex(Rejected, "incomplete_or_stale_history"):
            review(self.journal)
        # Now roll the local controller back too. Only the independently retained
        # terminal head still distinguishes the two layouts with no data root.
        state.write_bytes(original)
        self.assertEqual(review(self.journal), Review(Status.CONFIRMED, Phase.ABSENT, first))
        with self.assertRaisesRegex(Rejected, "custody_head_mismatch"):
            resume(self.journal, terminal)
        self.assertFalse(self.root.exists())
        self.observe.assert_not_called()
        self.allow.assert_not_called()

    def test_wrong_head_or_denial_does_not_reserve_an_operation(self):
        self.start()
        before = contents(self.custody)
        bad = Head(self.head.number, "0" * 64)
        with self.assertRaisesRegex(Rejected, "custody_head_mismatch"):
            advance(self.journal, bad, Phase.EMPTY_ROOT, self.allow)
        self.allow.return_value = False
        with self.assertRaisesRegex(Rejected, "not_approved"):
            self.step(Phase.EMPTY_ROOT)
        self.assertEqual(contents(self.custody), before)
        self.assertEqual(review(self.journal), Review(Status.CONFIRMED, Phase.ABSENT, self.head))

    def test_same_number_different_local_history_is_not_confirmed(self):
        self.start()
        old = self.journal.load(self.head)
        different = replace(old, boot=UUID(int=555))
        alternate = records._encode(self.run, 1, None, different)
        (self.records / "1.json").write_bytes(alternate)
        (self.anchors / "1.pin").write_text(sha(alternate))
        other = Head(1, sha(alternate))
        self.assertEqual(self.journal.load(other), different)
        with self.assertRaisesRegex(Rejected, "latest_pin"):
            review(self.journal)
        with self.assertRaisesRegex(Rejected, "custody_head_mismatch"):
            resume(self.journal, other)

    def test_older_controller_never_advances_itself_from_local_records(self):
        self.start()
        state = self.custody / "state"
        old = state.read_bytes()
        self.step(Phase.EMPTY_ROOT)
        state.write_bytes(old)
        with self.assertRaisesRegex(Rejected, "incomplete_or_stale_history"):
            review(self.journal)
        with self.assertRaisesRegex(Rejected, "custody_head_mismatch"):
            self.step(Phase.RESERVED)
        self.assertEqual(state.read_bytes(), old)
        self.assertFalse(self.db.exists())


class InterruptionTests(BatchFixture):
    def test_restoring_local_controller_can_hide_a_pending_operation(self):
        self.start()
        state = self.custody / "state"
        old_state = state.read_bytes()
        old_head = self.head
        # Interrupt after the controller records intent but before any local write.
        with patch.object(records, "_write", side_effect=OSError()), self.assertRaisesRegex(
                Rejected, "record_io"):
            self.step(Phase.EMPTY_ROOT)
        pending = review(self.journal)
        self.assertEqual(pending, Review(Status.PENDING, Phase.EMPTY_ROOT))
        self.assertFalse(self.root.exists() or (self.anchors / "2.intent").exists())
        # Keep a witness outside the files rolled back by this test, in memory only.
        witnessed = sha(state.read_bytes())
        state.write_bytes(old_state)
        self.observe.reset_mock()
        self.allow.reset_mock()
        restored = review(self.journal)
        self.assertEqual(restored, Review(Status.CONFIRMED, Phase.ABSENT, old_head))
        self.assertNotEqual(sha(state.read_bytes()), witnessed)
        self.assertNotEqual(restored, pending)
        self.observe.assert_not_called()
        self.allow.assert_not_called()
        self.assertFalse(self.root.exists())

    def test_pending_fails_before_first_local_intent(self):
        with patch.object(records, "_write", side_effect=OSError()), self.assertRaisesRegex(
                Rejected, "record_io"):
            self.start()
        self.assertFalse(list(self.anchors.iterdir()) or list(self.records.iterdir()))
        self.assertEqual(review(self.journal), Review(Status.PENDING, Phase.ABSENT))
        with self.assertRaisesRegex(Rejected, "custody_pending"):
            self.start()
        self.observe.assert_not_called()

    def test_unfinished_publication_blocks_operation_and_reopen(self):
        self.start()
        with patch.object(os, "replace", side_effect=OSError()), self.assertRaisesRegex(
                Rejected, "custody_publication_unknown"):
            self.step(Phase.EMPTY_ROOT)
        self.assertTrue((self.custody / "next").exists())
        self.assertFalse(self.root.exists() or (self.anchors / "2.intent").exists())
        with self.assertRaisesRegex(Rejected, "custody_incomplete"):
            review(self.journal)
        with self.assertRaisesRegex(Rejected, "custody_incomplete"):
            self.step(Phase.EMPTY_ROOT)

    def test_staged_state_substitution_stops_publication(self):
        self.start()
        old = (self.custody / "state").read_bytes()
        write = custody._write

        def substitute(fd, name, raw):
            write(fd, name, raw)
            (self.custody / "next").write_bytes(old)

        with patch.object(custody, "_write", side_effect=substitute), self.assertRaisesRegex(
                Rejected, "custody_staged"):
            self.step(Phase.EMPTY_ROOT)
        self.assertEqual((self.custody / "state").read_bytes(), old)
        self.assertFalse(self.root.exists())

    def test_lost_result_of_pending_replace_stops_before_local_intent(self):
        self.start()
        publish = os.replace

        def lose_result(*args, **kwargs):
            publish(*args, **kwargs)
            raise OSError()

        with patch.object(os, "replace", side_effect=lose_result), self.assertRaisesRegex(
                Rejected, "custody_publication_unknown"):
            self.step(Phase.EMPTY_ROOT)
        self.assertEqual(review(self.journal), Review(Status.PENDING, Phase.EMPTY_ROOT))
        self.assertFalse(self.root.exists() or (self.anchors / "2.intent").exists())

    def test_custody_loss_before_mutation_blocks_writer(self):
        self.reserve()
        writer = Mock()
        write = records._write

        def lose(fd, name, raw):
            write(fd, name, raw)
            if name == "4.intent":
                (self.custody / "state").rename(self.base / "lost")

        with patch.object(records, "_write", side_effect=lose), self.assertRaisesRegex(
                Rejected, "custody_incomplete"):
            self.step(Phase.SEEDED, writer)
        writer.assert_not_called()
        self.assertEqual(self.db.stat().st_size, 0)
        self.assertFalse((self.records / "4.json").exists())

    def test_sqlite_write_without_pin_is_pending(self):
        self.reserve()
        write = records._write

        def interrupt(fd, name, raw):
            if name == "4.pin":
                raise OSError()
            write(fd, name, raw)

        writer = Mock(side_effect=seed)
        with patch.object(records, "_write", side_effect=interrupt), self.assertRaisesRegex(
                Rejected, "record_io"):
            self.step(Phase.SEEDED, writer)
        self.assertGreater(self.db.stat().st_size, 0)
        self.assertTrue((self.records / "4.json").exists())
        self.assertEqual(review(self.journal), Review(Status.PENDING, Phase.SEEDED))
        with self.assertRaisesRegex(Rejected, "custody_pending"):
            self.step(Phase.SEEDED, writer)
        writer.assert_called_once()

    def test_complete_local_record_does_not_confirm_itself(self):
        self.reserve()
        publish = custody._publish

        def interrupt(journal, fd, old, new):
            if new.pending is None:
                raise OSError()
            publish(journal, fd, old, new)

        writer = Mock(side_effect=seed)
        with patch.object(custody, "_publish", side_effect=interrupt), self.assertRaises(Rejected):
            self.step(Phase.SEEDED, writer)
        directories = (self.records, self.anchors, self.custody)
        before = [contents(path) for path in directories]
        self.observe.reset_mock()
        self.assertEqual(review(self.journal), Review(Status.LOCAL_ONLY, Phase.SEEDED))
        local = Head(4, (self.anchors / "4.pin").read_text())
        for value in (self.head, local):
            with self.assertRaisesRegex(Rejected, "custody_pending"):
                advance(self.journal, value, Phase.SEEDED, self.allow, writer=writer)
        self.assertEqual([contents(path) for path in directories], before)
        self.observe.assert_not_called()
        writer.assert_called_once()
        (self.anchors / "4.pin").write_bytes(b"0" * 64)
        with self.assertRaisesRegex(Rejected, "record_pin"):
            review(self.journal)

    def test_ack_lost_after_rollback_remains_terminal(self):
        self.seeded()
        publish = custody._publish

        def lose_ack(journal, fd, old, new):
            publish(journal, fd, old, new)
            if new.pending is None:
                raise OSError()

        with patch.object(custody, "_publish", side_effect=lose_ack), self.assertRaises(Rejected):
            self.step(Phase.ROLLED_BACK)
        self.assertFalse(self.root.exists())
        result = review(self.journal)
        self.assertIs(result.status, Status.TERMINAL)
        self.assertEqual(result.head.number, 5)
        with self.assertRaisesRegex(Rejected, "custody_head_mismatch"):
            self.step(Phase.ROLLED_BACK)
        with self.assertRaisesRegex(Rejected, "invalid_transition"):
            advance(self.journal, result.head, Phase.EMPTY_ROOT, self.allow)
        self.assertIs(resume(self.journal, result.head), Comparison.SAME_DEVICE)


def _child():
    """A short-lived test process, with no access to the parent's in-memory state."""
    request = json.load(sys.stdin)
    base = origin.ROOT / "target" / request["local"]
    directory = origin.ROOT / "target" / request["controller"]
    home = base / "home"
    origin.BUNDLE = "fixture"
    run = Inspection(UUID(int=500), home, base / origin.BUNDLE, request["manifest"].encode(),
                     origin.ProductMetadata.load(), base / "unused-reader",
                     Mock(return_value=Conditions(True, True, True, True)),
                     Mock(return_value=True), Mock(return_value=True))
    journal = Journal(base / "records", base / "anchors", run, directory)
    mode = request["mode"]
    if mode == "review":
        result = review(journal)
        print(result.status.name)
        return
    head = Head(*request["head"])
    if mode == "compete":
        try:
            advance(journal, head, Phase.ROLLED_BACK, lambda *args: False)
        except Rejected as exc:
            if str(exc) == "custody_busy":
                print("busy")
                return
            raise
        raise AssertionError("unexpected transition")

    # Only the child itself exits at the indicated publication boundary. Do not
    # unwind controller contexts or signal another process. The parent owns cleanup.
    if mode not in ("before_confirm", "after_confirm"):
        raise AssertionError("unexpected test case")
    run.rehearsal_root()
    fd = os.open(base, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW_ANY)
    try:
        volume = darwin.Volume(darwin.read_attributes(fd).volume, os.fstat(fd).st_dev)
    finally:
        os.close(fd)
    publish = custody._publish

    def interrupt(journal, fd, old, new):
        if new.pending is None and mode == "before_confirm":
            os._exit(71)
        publish(journal, fd, old, new)
        if new.pending is None and mode == "after_confirm":
            os._exit(72)

    with patch.object(origin, "console_home", return_value=home), \
            patch.object(origin, "read_native", return_value=b"static\n"), \
            patch.object(darwin, "boot_session", return_value=UUID(int=1234)), \
            patch.object(darwin, "data_volume", return_value=volume), \
            patch.object(custody, "_publish", side_effect=interrupt):
        advance(journal, head, Phase.SEEDED, lambda *args: True, writer=seed)
    raise AssertionError("exit point not reached")


class ProcessTests(BatchFixture):
    def child(self, mode, expected=0):
        request = dict(local=self.base.name, controller=self.custody.name,
                       manifest=self.run.manifest.decode(), mode=mode)
        if mode != "review":
            request["head"] = [self.head.number, self.head.digest]
        result = subprocess.run(
            [sys.executable, "-I", "-B", "-c",
             "import sys; sys.path.insert(0, sys.argv[1]); from test_restart_custody import _child; _child()",
             str(Path(__file__).resolve().parent)],
            input=json.dumps(request), capture_output=True, text=True, timeout=30,
        )
        self.assertEqual(result.returncode, expected, result.stderr)
        return result.stdout.strip()

    def test_competing_rollback_cannot_acquire_controller_during_seed(self):
        self.reserve()
        old = self.head

        def competing_writer(path):
            self.assertEqual(self.child("compete"), "busy")
            return seed(path)

        self.step(Phase.SEEDED, competing_writer)
        self.assertEqual(self.child("review"), "CONFIRMED")
        self.assertTrue(self.db.exists())
        with self.assertRaisesRegex(Rejected, "custody_head_mismatch"):
            advance(self.journal, old, Phase.ROLLED_BACK, self.allow)

    def test_process_exit_after_local_pin_keeps_pending(self):
        self.reserve()
        self.child("before_confirm", 71)
        self.assertEqual(self.child("review"), "LOCAL_ONLY")
        self.assertEqual(review(self.journal), Review(Status.LOCAL_ONLY, Phase.SEEDED))
        self.assertGreater(self.db.stat().st_size, 0)
        writer = Mock()
        with self.assertRaisesRegex(Rejected, "custody_pending"):
            self.step(Phase.SEEDED, writer)
        writer.assert_not_called()

    def test_process_exit_after_confirmation_recovers_only_confirmed_head(self):
        self.reserve()
        self.child("after_confirm", 72)
        self.assertEqual(self.child("review"), "CONFIRMED")
        self.observe.reset_mock()
        result = review(self.journal)
        self.assertIs(result.status, Status.CONFIRMED)
        self.assertIs(result.phase, Phase.SEEDED)
        self.assertEqual(result.head.number, self.head.number + 1)
        self.observe.assert_not_called()
        with self.assertRaisesRegex(Rejected, "custody_head_mismatch"):
            self.step(Phase.SEEDED, seed)
        self.assertIs(resume(self.journal, result.head), Comparison.SAME_DEVICE)
        self.assertTrue(self.observe.called)


if __name__ == "__main__":
    unittest.main(defaultTest=("CustodyTests", "InterruptionTests"))
