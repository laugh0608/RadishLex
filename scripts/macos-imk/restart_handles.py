"""Observe only explicitly registered, read-only IMK rehearsal handles on Darwin."""
from __future__ import annotations

import fcntl
import os
import re
import stat
import subprocess
import sys
from dataclasses import dataclass

import restart_files as files
import verify_origin as origin
from restart_identity import Rejected, require


@dataclass(frozen=True, repr=False)
class Handle:
    pid: int
    fd: int
    kind: bytes
    device: int
    inode: int


# Fixed /usr/sbin/lsof -F0pfaDti response. Never request names or command lines.
PROCESS = re.compile(rb"p([1-9][0-9]{0,9})")
FILE = re.compile(rb"f(0|[1-9][0-9]{0,9})\0ar\0t(REG|DIR)\0D0x([0-9a-f]{1,16})\0i([1-9][0-9]{0,19})")


def parse(raw: bytes) -> set[Handle]:
    """Accept complete read-only descriptor sets only, including the positive control."""
    require(type(raw) is bytes and 0 < len(raw) <= 1024 * 1024
            and raw.endswith(b"\0\n"), "handle_report")
    seen = set()
    processes = set()
    descriptors = set()
    pid = None
    has_files = False
    for record in raw[:-2].split(b"\0\n"):
        process = PROCESS.fullmatch(record)
        if process:
            require(pid is None or has_files, "handle_report")
            pid = int(process[1])
            require(pid not in processes, "handle_report")
            processes.add(pid)
            has_files = False
            continue
        item = FILE.fullmatch(record)
        # Writers, mappings, cwd, ambiguous access and unknown formats all stop.
        require(item is not None and pid is not None, "busy_or_unknown_handle")
        fd = int(item[1])
        require((pid, fd) not in descriptors, "handle_report")
        descriptors.add((pid, fd))
        seen.add(Handle(pid, fd, item[2], int(item[3], 16), int(item[4])))
        has_files = True
    require(has_files, "handle_report")
    return seen


def _owned(entry: files.Entry) -> Handle:
    entry.recheck()
    flags = fcntl.fcntl(entry.fd, fcntl.F_GETFL)
    require(flags & os.O_ACCMODE == os.O_RDONLY
            and bool(flags & os.O_EVTONLY) is entry.metadata_only, "observer_access")
    info = entry.info
    kind = b"DIR" if stat.S_ISDIR(info.st_mode) else b"REG"
    return Handle(os.getpid(), entry.fd, kind, info.st_dev, info.st_ino)


@dataclass(frozen=True, repr=False)
class Probe:
    """A separate child must hold the same private control fd via pass_fds."""
    control: files.Entry
    child: subprocess.Popen

    def _check_scope(self, entries: tuple[files.Entry, ...]) -> None:
        require(type(entries) is tuple and bool(entries), "missing_handle_targets")
        base = self.control.path.parent
        require(sys.platform == "darwin" and base.parent == origin.ROOT / "target"
                and base.name.startswith("imk-restart-test.") and base.resolve(strict=True) == base
                and self.control.path.name == "handle-control", "outside_rehearsal")
        info = base.lstat()
        require(info.st_mode == stat.S_IFDIR | 0o700 and info.st_uid == os.getuid() == os.geteuid() != 0
                and self.control.info.st_mode == stat.S_IFREG | 0o600
                and self.control.info.st_uid == info.st_uid and self.control.info.st_nlink == 1,
                "unsafe_handle_control")
        library = base / "home/Library"
        root = library / "Application Support" / files.ROOT
        installed = library / "Input Methods" / origin.BUNDLE
        for entry in entries:
            path = entry.path
            require(path == root or (path.parent == root and path.name in files.DATA_NAMES.values())
                    or path.is_relative_to(installed) or path.is_relative_to(base / origin.BUNDLE),
                    "outside_rehearsal")
            require(path.resolve(strict=True) == path, "handle_alias")
        require(self.child.pid != os.getpid() and self.child.poll() is None, "handle_control_lost")

    def __call__(self, entries: tuple[files.Entry, ...]) -> bool:
        """Match every (pid, fd) and object. No per-process or per-path exemptions."""
        try:
            self._check_scope(entries)
            items = (self.control, *entries)
            expected = {_owned(entry) for entry in items}
            require(len(expected) == len(items), "duplicate_observer")
            witness = Handle(self.child.pid, self.control.fd, b"REG",
                             self.control.info.st_dev, self.control.info.st_ino)
            paths = list(dict.fromkeys(entry.path for entry in items))
            result = subprocess.run(
                ["/usr/sbin/lsof", "-n", "-P", "-F0pfaDti", "--", *paths],
                stdin=subprocess.DEVNULL, capture_output=True, timeout=8, env={"LC_ALL": "C"},
            )
            require(result.returncode == 0 and not result.stderr, "handle_query")
            actual = parse(result.stdout)
            require(witness in actual, "handle_control_missing")
            require(expected <= actual, "observer_handle_missing")
            extra = actual - expected - {witness}
            require(all(item.pid == os.getpid() for item in extra), "external_handle")
            require(not extra, "unregistered_handle")
            self._check_scope(entries)
            require({_owned(entry) for entry in items} == expected, "observer_changed")
            return True
        except (OSError, subprocess.SubprocessError, RuntimeError):
            raise Rejected("handle_query") from None
