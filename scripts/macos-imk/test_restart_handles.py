"""Handle checks with synthetic paths only. Native lsof cases are explicit opt-in."""
from __future__ import annotations

import os
import subprocess
import sys
import unittest
from contextlib import ExitStack
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fresh_userdb as fresh
import restart_files as files
import restart_handles as handles
from fresh_userdb import DB
from restart_identity import Comparison, Phase, Rejected, Role
from restart_lifecycle import resume
from test_restart_capture import Fixture
from test_restart_lifecycle import BatchFixture, normal_close, retain


def hold(stack: ExitStack, fd: int) -> subprocess.Popen:
    # No polling of other processes, input simulation, signals or background service.
    # Closing our pipe releases the short-lived reader even after a failed assertion.
    return stack.enter_context(subprocess.Popen(
        [sys.executable, "-I", "-B", "-c",
         "import select,sys; select.select([sys.stdin], [], [], 120)"],
        stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, pass_fds=(fd,),
    ))


def control_entry(case: Fixture | BatchFixture) -> files.Entry:
    path = case.base / "handle-control"
    path.touch(mode=0o600, exist_ok=False)
    inventory = files.Inventory(case.stack, case.volume)
    return inventory.open(path, parent=inventory.open(case.base), directory=False)


def live_probe(case: Fixture | BatchFixture) -> handles.Probe:
    control = control_entry(case)
    return handles.Probe(control, hold(case.stack, control.fd))


class ReportTests(unittest.TestCase):
    def test_order_independent_processes_with_exact_descriptors(self):
        report = (b"p23\0\nf7\0ar\0tREG\0D0x101\0i999\0\n"
                  b"p12\0\nf7\0ar\0tREG\0D0x101\0i999\0\nf0\0ar\0tDIR\0D0x101\0i2\0\n")
        self.assertEqual(handles.parse(report), {
            handles.Handle(23, 7, b"REG", 257, 999), handles.Handle(12, 7, b"REG", 257, 999),
            handles.Handle(12, 0, b"DIR", 257, 2),
        })

    def test_ambiguous_and_partial_reports_rejected(self):
        process = b"p5\0\n"
        item = b"f3\0ar\0tREG\0D0x2\0i9\0\n"
        for report in (b"", process, item, process + item[:-1], process + item + item,
                       process + item + process + item, process + b"p4\0\n" + item,
                       process + item + b"p7\0\n", b"p0\0\n" + item, process + b"bad\0\n",
                       process + item + item.replace(b"i9", b"i10"), b"x" * 1048577):
            with self.assertRaises(Rejected):
                handles.parse(report)
        for part, wrong in ((b"ar", b"au"), (b"ar", b"aw"), (b"ar", b"a "),
                            (b"f3", b"fcwd"), (b"f3", b"ftxt"), (b"f3", b"f03"),
                            (b"REG", b"CHR"), (b"D0x2", b"D"), (b"i9", b"i-1"),
                            (b"i9", b"i0"), (b"ar", b"ar\0ar"), (b"i9", b"i9\0nextra")):
            with self.assertRaises(Rejected):
                handles.parse(process + item.replace(part, wrong))


class GuardTests(Fixture):
    """Use real descriptors and synthetic lsof output. Never query other processes."""
    def setUp(self):
        super().setUp()
        self.control = control_entry(self)
        self.child = Mock(pid=os.getpid() + 1)
        self.child.poll.return_value = None
        self.probe = handles.Probe(self.control, self.child)
        inventory = files.Inventory(self.stack, self.volume)
        self.user = inventory.user_files(self.home)
        self.entries = files.data_entries(self.user)
        self.query = self.stack.enter_context(patch.object(subprocess, "run"))
        self.query.return_value = subprocess.CompletedProcess([], 0, self.report(), b"")

    @staticmethod
    def row(entry):
        kind = "DIR" if entry.path.is_dir() else "REG"
        return (f"f{entry.fd}\0ar\0t{kind}\0D{entry.info.st_dev:#x}\0i{entry.info.st_ino}\0\n").encode()

    def report(self):
        rows = b"".join(self.row(entry) for entry in (self.control, *self.entries))
        return (f"p{os.getpid()}\0\n".encode() + rows
                + f"p{self.child.pid}\0\n".encode() + self.row(self.control))

    def test_query_is_path_scoped_and_has_no_names(self):
        self.assertIs(self.probe(self.entries), True)
        args = self.query.call_args
        self.assertEqual(args.args[0], ["/usr/sbin/lsof", "-n", "-P", "-F0pfaDti", "--",
                                       self.control.path, *(e.path for e in self.entries)])
        self.assertEqual(args.kwargs["stdin"], subprocess.DEVNULL)
        self.assertTrue(args.kwargs["capture_output"])
        self.assertEqual(args.kwargs["env"], {"LC_ALL": "C"})
        self.assertGreater(args.kwargs["timeout"], 0)

    def test_query_errors_are_not_quiet(self):
        for code, stdout, stderr in ((0, b"", b""), (1, b"", b""), (1, self.report(), b""),
                                     (-1, b"", b""), (0, self.report(), b"warning")):
            self.query.return_value = subprocess.CompletedProcess([], code, stdout, stderr)
            with self.assertRaises(Rejected):
                self.probe(self.entries)
        for error in (PermissionError(), subprocess.TimeoutExpired("lsof", 8)):
            self.query.side_effect = error
            with self.assertRaisesRegex(Rejected, "handle_query"):
                self.probe(self.entries)

    def test_cross_process_positive_control_required_each_time(self):
        self.assertTrue(self.probe(self.entries))
        raw = self.report().split(f"p{self.child.pid}\0\n".encode())[0]
        self.query.return_value.stdout = raw
        with self.assertRaisesRegex(Rejected, "handle_control_missing"):
            self.probe(self.entries)
        self.query.return_value.stdout = self.report()
        self.child.poll.side_effect = [None, 0]
        with self.assertRaisesRegex(Rejected, "handle_control_lost"):
            self.probe(self.entries)

    def test_missing_fd_and_wrong_identity_fail_closed(self):
        main = self.user[Role.DATABASE]
        row = self.row(main)
        for wrong in (b"", row.replace(b"REG", b"DIR"),
                      row.replace(f"i{main.info.st_ino}".encode(), b"i1"),
                      row.replace(f"D{main.info.st_dev:#x}".encode(), b"D0x1"),
                      row.replace(f"f{main.fd}".encode(), b"f10000")):
            self.query.return_value.stdout = self.report().replace(row, wrong)
            with self.assertRaisesRegex(Rejected, "observer_handle_missing"):
                self.probe(self.entries)

    def test_changed_path_after_query_rejected(self):
        path = self.root / DB

        def substitute(*args, **kwargs):
            path.rename(self.base / "kept")
            path.touch(mode=0o600)
            return self.query.return_value

        self.query.side_effect = substitute
        with self.assertRaisesRegex(Rejected, "path_changed|entry_changed"):
            self.probe(self.entries)

    def test_fd_reuse_cannot_upgrade_a_metadata_handle(self):
        entry = self.user[Role.SHM]
        with entry.path.open("rb") as readable:
            os.dup2(readable.fileno(), entry.fd)
            with self.assertRaisesRegex(Rejected, "observer_access"):
                self.probe(self.entries)
        self.query.assert_not_called()

    def test_invalid_scope_and_duplicate_registration_never_query(self):
        with self.assertRaisesRegex(Rejected, "missing_handle_targets"):
            self.probe(())
        with self.assertRaisesRegex(Rejected, "outside_rehearsal"):
            self.probe((self.user[Role.HOME],))
        with self.assertRaisesRegex(Rejected, "duplicate_observer"):
            self.probe((*self.entries, self.user[Role.WAL]))
        self.query.assert_not_called()

    def test_observer_must_confirm_every_window(self):
        for value in (False, None, 1):
            self.handles.return_value = value
            self.reject_before_read("handles_unconfirmed")
        self.handles.side_effect = [True, True, False]
        digest = files.digest_fd
        database = self.user[Role.DATABASE].info

        def check_read(fd, size, **kwargs):
            self.assertFalse(os.path.samestat(database, os.fstat(fd)))
            return digest(fd, size, **kwargs)

        with patch.object(files, "digest_fd", side_effect=check_read), self.assertRaisesRegex(
                Rejected, "handles_unconfirmed"):
            self.verify()
        self.assertEqual(self.read.call_count, 1)
        main = [e for e in self.handles.call_args.args[0] if e.path == self.root / DB]
        self.assertEqual([entry.metadata_only for entry in main], [True, False])
        for entry in main:
            with self.assertRaises(OSError):
                os.fstat(entry.fd)
        self.query.assert_not_called()


class NativeCaptureTests(Fixture):
    def setUp(self):
        super().setUp()
        self.probe = live_probe(self)
        self.run = replace(self.run, observe_handles=self.probe)

    def test_exact_readers_and_metadata_handles(self):
        self.assertIs(self.verify(), Comparison.SAME_DEVICE)
        self.assertEqual(self.read.call_count, 4)
        self.assertEqual({name: (self.root / name).read_bytes() for name in self.data}, self.data)

    def test_same_process_additional_handles_block_before_read(self):
        for path in (self.root, self.root / "Rime", self.root / DB, self.root / (DB + "-wal"),
                     self.root / (DB + "-shm"), self.candidate / "Contents/Info.plist",
                     self.installed / "Contents/MacOS/RadishLex"):
            with self.subTest(name=path.name):
                extra = os.open(path, os.O_RDONLY)
                try:
                    self.reject_before_read("unregistered_handle")
                finally:
                    os.close(extra)

    def test_other_process_only(self):
        with ExitStack() as stack:
            with (self.root / DB).open("rb") as file:
                child = hold(stack, file.fileno())
            self.assertIsNone(child.poll())
            self.reject_before_read("external_handle")
        self.assertEqual(child.returncode, 0)
        self.assertIs(self.verify(), Comparison.SAME_DEVICE)

    def test_writer_access_is_never_quiet(self):
        with (self.root / DB).open("r+b"):
            self.reject_before_read("busy_or_unknown_handle")

    def test_holder_during_digest_prevents_next_read(self):
        digest = files.digest_fd
        inode = (self.root / DB).stat().st_ino

        def interfere(fd, size, **kwargs):
            result = digest(fd, size, **kwargs)
            if os.fstat(fd).st_ino == inode:
                self.stack.enter_context((self.root / (DB + "-wal")).open("rb"))
            return result

        with patch.object(files, "digest_fd", side_effect=interfere), self.assertRaisesRegex(
                Rejected, "unregistered_handle"):
            self.verify()
        self.assertEqual([call.args[2] for call in self.read.call_args_list], [Role.DATABASE])

    def test_duplicate_of_registered_fd_is_not_registered(self):
        def duplicate(entries):
            main = next(item for item in entries if item.path == self.root / DB)
            extra = os.dup(main.fd)
            try:
                return self.probe(entries)
            finally:
                os.close(extra)

        self.run = replace(self.run, observe_handles=duplicate)
        self.reject_before_read("unregistered_handle")


class NativeLifecycleTests(BatchFixture):
    def use_probe(self):
        self.run = replace(self.run, observe_handles=live_probe(self))
        self.journal = replace(self.journal, run=self.run)

    def test_real_sqlite_retained_close_and_rollback(self):
        self.use_probe()
        self.seeded()
        self.step(Phase.RETAINED, retain)
        self.assertIs(resume(self.journal, self.head), Comparison.SAME_DEVICE)
        self.step(Phase.CLOSED, normal_close)
        self.step(Phase.ROLLED_BACK)
        self.assertFalse(self.root.exists())

    def test_unclosed_writer_blocks_next_receipt(self):
        self.seeded()
        self.use_probe()

        def writer(path):
            result = normal_close(path)
            self.stack.enter_context(path.open("rb"))
            return result

        with self.assertRaisesRegex(Rejected, "unregistered_handle"):
            self.step(Phase.CLOSED, writer)
        self.assertTrue(self.db.exists() and (self.root / "Rime").is_dir())
        self.assertTrue((self.anchors / "5.intent").exists())
        self.assertFalse((self.records / "5.json").exists())
        with self.assertRaisesRegex(Rejected, "incomplete_or_stale_history"):
            resume(self.journal, self.head)

    def test_new_rime_holder_prevents_first_write(self):
        self.seeded()
        self.use_probe()
        writer = Mock()
        rime = self.root / "Rime"

        def interfere(volume):
            if rime.is_dir():
                extra = os.open(rime, os.O_RDONLY | os.O_DIRECTORY)
                self.stack.callback(os.close, extra)
                self.observe.side_effect = None
            return self.conditions

        self.observe.side_effect = interfere
        with self.assertRaisesRegex(Rejected, "unregistered_handle"):
            self.step(Phase.CLOSED, writer)
        writer.assert_not_called()
        self.assertTrue(rime.is_dir() and self.db.exists())
        self.assertFalse((self.records / "5.json").exists())

    def test_additional_handle_after_last_hash_blocks_unlink(self):
        self.seeded()
        self.use_probe()
        inspect = fresh.inspect
        calls = []

        def interfere(*args):
            plan = inspect(*args)
            calls.append(plan)
            if len(calls) == 2:
                self.stack.enter_context(self.db.open("rb"))
            return plan

        with patch.object(fresh, "inspect", side_effect=interfere), self.assertRaisesRegex(
                Rejected, "unregistered_handle"):
            self.step(Phase.ROLLED_BACK)
        self.assertEqual(len(calls), 2)
        self.assertTrue(self.db.exists())
        self.assertFalse((self.records / "5.json").exists())

    def test_additional_handle_after_unlink_preserves_directory(self):
        self.seeded()
        self.use_probe()
        unlink = os.unlink

        def interfere(name, *, dir_fd):
            self.assertEqual(name, DB)
            unlink(name, dir_fd=dir_fd)
            extra = os.open(self.root, os.O_RDONLY | os.O_DIRECTORY)
            self.stack.callback(os.close, extra)

        with patch.object(os, "unlink", side_effect=interfere), self.assertRaisesRegex(
                Rejected, "unregistered_handle"):
            self.step(Phase.ROLLED_BACK)
        self.assertFalse(self.db.exists())
        self.assertTrue(self.root.is_dir())
        with self.assertRaisesRegex(Rejected, "incomplete_or_stale_history"):
            self.step(Phase.ROLLED_BACK)


if __name__ == "__main__":
    unittest.main(defaultTest=("ReportTests", "GuardTests"))
