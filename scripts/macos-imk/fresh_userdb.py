"""File ownership contract for a fresh REV-03/04 test database.

No command line or system discovery. The acceptance runner owns the verified
Application Support descriptor, external receipt pins and platform checks.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import stat
from contextlib import contextmanager
from dataclasses import asdict, dataclass, replace
from typing import Callable, Iterator

ROOT = "RadishLex"
DB = "userdb.sqlite3"
DIR_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
FILE_FLAGS = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK


class Rejected(ValueError):
    """Stop and preserve the remaining files on an unexpected state."""


def require(condition: bool, reason: str) -> None:
    if not condition:
        raise Rejected(reason)


def identity(s: os.stat_result) -> tuple[int, ...]:
    # SQLite writes change ctime and size. The creating inode must survive.
    birth = getattr(s, "st_birthtime_ns", None)
    if birth is None:
        birth = int(getattr(s, "st_birthtime", 0) * 1_000_000_000)
    return (s.st_dev, s.st_ino, s.st_uid, s.st_gid, s.st_mode,
            birth, getattr(s, "st_flags", 0))


def version(s: os.stat_result) -> tuple[int, ...]:
    return identity(s) + (s.st_nlink, s.st_size, s.st_mtime_ns, s.st_ctime_ns)


@dataclass(frozen=True)
class Receipt:
    manifest: str
    support: tuple[int, ...]
    root: tuple[int, ...] | None = None
    database: tuple[int, ...] | None = None

    def encode(self) -> bytes:
        return json.dumps(asdict(self), sort_keys=True, separators=(",", ":")).encode()

    @classmethod
    def load(cls, raw: bytes, pin: str, manifest: str) -> Receipt:
        # Both pins come from the independent run record, never from the file.
        require(hashlib.sha256(raw).hexdigest() == pin, "receipt_pin")
        record = json.loads(raw)
        require(isinstance(record, dict) and record.get("manifest") == manifest
                and re.fullmatch("[0-9a-f]{64}", manifest) is not None,
                "receipt_manifest")
        values = []
        for name in ("support", "root", "database"):
            value = record.get(name)
            if value is not None:
                require(isinstance(value, list) and len(value) == 7
                        and all(type(i) is int for i in value), "receipt_identity")
            values.append(tuple(value) if value is not None else None)
        require(values[0] is not None and (values[1] is not None or values[2] is None),
                "receipt_phase")
        result = cls(manifest, *values)
        require(result.encode() == raw, "receipt_format")
        return result


def support_identity(fd: int) -> tuple[int, ...]:
    s = os.fstat(fd)
    require(stat.S_ISDIR(s.st_mode) and s.st_uid == os.getuid() == os.geteuid()
            and not s.st_mode & 0o7022, "unsafe_support")
    return identity(s)


def absent(support: int) -> None:
    try:
        os.stat(ROOT, dir_fd=support, follow_symlinks=False)
    except FileNotFoundError:
        return
    raise Rejected("root_already_present")


def baseline(support: int, manifest: str) -> Receipt:
    require(re.fullmatch("[0-9a-f]{64}", manifest) is not None, "manifest")
    parent = support_identity(support)
    absent(support)
    return Receipt(manifest, parent)


def check_root(support: int, fd: int, receipt: Receipt) -> None:
    require(support_identity(support) == receipt.support, "support_changed")
    current = os.stat(ROOT, dir_fd=support, follow_symlinks=False)
    require(current.st_uid == os.getuid() and current.st_dev == receipt.support[0]
            and current.st_mode == (stat.S_IFDIR | 0o700)
            and identity(current) == identity(os.fstat(fd)) == receipt.root, "root_changed")


@contextmanager
def directory(support: int, receipt: Receipt) -> Iterator[int]:
    require(receipt.root is not None, "missing_root_receipt")
    require(support_identity(support) == receipt.support, "support_changed")
    fd = os.open(ROOT, DIR_FLAGS, dir_fd=support)
    try:
        check_root(support, fd, receipt)
        yield fd
    finally:
        os.close(fd)


def create_root(support: int, receipt: Receipt) -> Receipt:
    require(receipt.root is None and receipt.database is None, "not_baseline")
    require(support_identity(support) == receipt.support, "support_changed")
    # Never adopt an existing directory, including an empty 0700 directory.
    os.mkdir(ROOT, 0o700, dir_fd=support)
    created = os.stat(ROOT, dir_fd=support, follow_symlinks=False)
    owned = replace(receipt, root=identity(created))
    with directory(support, owned) as fd:
        require(not os.listdir(fd), "new_root_not_empty")
    return owned


def check_database(fd: int, receipt: Receipt) -> os.stat_result:
    s = os.stat(DB, dir_fd=fd, follow_symlinks=False)
    require(s.st_mode == (stat.S_IFREG | 0o600) and s.st_nlink == 1
            and s.st_uid == os.getuid() and s.st_dev == receipt.support[0]
            and identity(s) == receipt.database, "database_changed")
    return s


def reserve_database(support: int, receipt: Receipt) -> Receipt:
    """Reserve the inode before the synthetic seed writer opens SQLite."""
    require(receipt.database is None, "already_reserved")
    with directory(support, receipt) as fd:
        require(not os.listdir(fd), "root_not_empty")
        file = os.open(DB, os.O_CREAT | os.O_EXCL | FILE_FLAGS, 0o600, dir_fd=fd)
        try:
            owned = replace(receipt, database=identity(os.fstat(file)))
            require(check_database(fd, owned).st_size == 0 and os.listdir(fd) == [DB],
                    "reservation_changed")
            check_root(support, fd, owned)
            return owned
        finally:
            os.close(file)


@dataclass(frozen=True)
class Removal:
    receipt: Receipt
    directory_version: tuple[int, ...]
    database_version: tuple[int, ...] | None
    digest: str | None


def inspect(support: int, fd: int, receipt: Receipt) -> Removal:
    check_root(support, fd, receipt)
    before = version(os.fstat(fd))
    # A sidecar can be created independently after the reservation. Even a
    # familiar name cannot establish ownership. Preserve the whole family.
    names = [] if receipt.database is None else [DB]
    require(os.listdir(fd) == names, "unexpected_contents")
    stamp = digest = None
    if receipt.database is not None:
        stamp = version(check_database(fd, receipt))
        with os.fdopen(os.open(DB, FILE_FLAGS, dir_fd=fd), "rb") as file:
            require(version(os.fstat(file.fileno())) == stamp, "database_replaced")
            h = hashlib.sha256()
            for block in iter(lambda: file.read(256 * 1024), b""):
                h.update(block)
            digest = h.hexdigest()
            require(version(os.fstat(file.fileno())) == stamp
                    == version(check_database(fd, receipt)), "database_modified")
    require(os.listdir(fd) == names and version(os.fstat(fd)) == before, "root_modified")
    check_root(support, fd, receipt)
    return Removal(receipt, before, stamp, digest)


def plan_removal(support: int, receipt: Receipt, check_quiet: Callable[[], bool]) -> Removal:
    require(check_quiet() is True, "not_quiet")
    with directory(support, receipt) as fd:
        return inspect(support, fd, receipt)


def remove(support: int, plan: Removal, check_quiet: Callable[[], bool]) -> None:
    """Recheck the runner's platform/handle guard at each mutation boundary."""
    with directory(support, plan.receipt) as fd:
        remove_open(support, fd, plan, lambda remaining: check_quiet())


def remove_open(support: int, fd: int, plan: Removal, check_quiet: Callable[[Receipt], bool]) -> None:
    """Reuse the runner's verified directory fd and check only the remaining objects."""
    receipt = plan.receipt
    check_root(support, fd, receipt)
    require(check_quiet(receipt) is True, "not_quiet")
    require(inspect(support, fd, receipt) == plan, "removal_plan_changed")
    if receipt.database is not None:
        require(check_quiet(receipt) is True, "not_quiet")
        check_root(support, fd, receipt)
        require(os.listdir(fd) == [DB] and version(os.fstat(fd)) == plan.directory_version,
                "root_modified")
        require(version(check_database(fd, receipt)) == plan.database_version,
                "database_modified")
        os.unlink(DB, dir_fd=fd)
        require(check_quiet(replace(receipt, database=None)) is True, "not_quiet")
    require(not os.listdir(fd), "root_not_empty")
    check_root(support, fd, receipt)
    os.rmdir(ROOT, dir_fd=support)
    require(support_identity(support) == receipt.support, "support_changed")
    absent(support)
