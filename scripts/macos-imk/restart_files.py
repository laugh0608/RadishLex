"""Read-only, descriptor-bound IMK inventory for one observation window."""
from __future__ import annotations

import fcntl
import hashlib
import json
import os
import stat
from contextlib import ExitStack
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

import restart_darwin as darwin
import verify_origin as origin
from fresh_userdb import DB, ROOT
from restart_identity import FILES, Node, Phase, Rejected, Role, require

DATA_NAMES = {Role.RIME: "Rime", Role.DATABASE: DB, Role.WAL: DB + "-wal", Role.SHM: DB + "-shm"}


@dataclass(frozen=True, repr=False)
class Entry:
    path: Path
    fd: int
    parent_fd: int | None
    info: os.stat_result
    attributes: darwin.Attributes
    metadata_only: bool = False

    def recheck(self) -> None:
        observed = fcntl.fcntl(self.fd, fcntl.F_GETPATH, bytes(1024)).split(b"\0", 1)[0]
        require(observed == os.fsencode(self.path), "path_changed")
        if self.parent_fd is None:
            anchor = os.open(self.path, os.O_DIRECTORY | os.O_NOFOLLOW_ANY | os.O_RDONLY)
            try:
                named = os.fstat(anchor)
            finally:
                os.close(anchor)
        else:
            named = os.stat(self.path.name, dir_fd=self.parent_fd, follow_symlinks=False)
        require(darwin.version(named) == darwin.version(self.info)
                == darwin.version(os.fstat(self.fd))
                and darwin.read_attributes(self.fd) == self.attributes, "entry_changed")

    def node(self, role: Role) -> Node:
        s = self.info
        return Node(role, self.attributes.volume, s.st_dev, s.st_ino,
                    self.attributes.file_id, self.attributes.birth_ns, s.st_uid, s.st_gid,
                    s.st_mode, s.st_flags, s.st_nlink, s.st_size, s.st_mtime_ns, s.st_ctime_ns)


class Inventory:
    """Keep all checked objects open through the last pathname and content checks."""

    def __init__(self, stack: ExitStack, volume: darwin.Volume):
        self.stack = stack
        self.volume = volume
        self.entries: dict[int, Entry] = {}

    def open(self, path: Path, *, parent: Entry | None = None, directory: bool = True,
             metadata_only: bool = False) -> Entry:
        require(path.is_absolute() and ".." not in path.parts, "absolute_path")
        flags = os.O_EVTONLY if metadata_only else os.O_RDONLY
        flags |= os.O_DIRECTORY if directory else os.O_NONBLOCK
        if parent is None:
            # OS rejects symlinks in any component of either trusted anchor.
            fd = os.open(path, flags | os.O_NOFOLLOW_ANY)
        else:
            require(path.parent == parent.path, "unexpected_parent")
            before = os.stat(path.name, dir_fd=parent.fd, follow_symlinks=False)
            require(stat.S_ISDIR(before.st_mode) if directory else stat.S_ISREG(before.st_mode),
                    "unexpected_type")
            fd = os.open(path.name, flags | os.O_NOFOLLOW, dir_fd=parent.fd)
        self.stack.callback(os.close, fd)
        info = os.fstat(fd)
        if parent is not None:
            require(darwin.version(before) == darwin.version(info), "entry_replaced")
        require(stat.S_ISDIR(info.st_mode) if directory else
                stat.S_ISREG(info.st_mode) and info.st_nlink == 1, "unsafe_type_or_link")
        require(info.st_uid == os.geteuid() and not info.st_mode & 0o7022, "owner_or_mode")
        attrs = darwin.read_attributes(fd)
        require(attrs.volume == self.volume.uuid and info.st_dev == self.volume.device,
                "unexpected_volume")
        require(attrs.file_id not in self.entries, "aliased_entry")
        entry = Entry(path, fd, parent.fd if parent else None, info, attrs, metadata_only)
        entry.recheck()
        self.entries[attrs.file_id] = entry
        return entry

    def recheck(self) -> None:
        for entry in self.entries.values():
            entry.recheck()

    def user_files(self, home: Path, phase: Phase = Phase.RETAINED) -> dict[Role, Entry]:
        expected = {
            Role.APPLICATIONS: (Role.HOME, "Applications"),
            Role.LIBRARY: (Role.HOME, "Library"),
            Role.INPUT_METHODS: (Role.LIBRARY, "Input Methods"),
            Role.SUPPORT: (Role.LIBRARY, "Application Support"),
            Role.BUNDLE: (Role.INPUT_METHODS, origin.BUNDLE),
            Role.ROOT: (Role.SUPPORT, ROOT),
            **{role: (Role.ROOT, name) for role, name in DATA_NAMES.items()},
        }
        entries = {Role.HOME: self.open(home)}
        for role in phase.roles[1:]:
            key, name = expected[role]
            parent = entries[key]
            entries[role] = self.open(parent.path / name, parent=parent,
                                      directory=role not in FILES, metadata_only=role in FILES)
        check_layout(entries, phase)
        return entries

    def program(self, root: Entry, manifest: dict[str, str]) -> dict[str, Entry]:
        """Match all names before reading any executable, resource or plist."""
        files = {"Contents/" + name for name in manifest}
        folders = {str(parent) for name in files for parent in Path(name).parents}
        tree = {".": root}
        for key in sorted(folders, key=lambda p: (len(Path(p).parts), p)):
            require(key in tree, "missing_directory")
            parent = tree[key]
            for name in sorted(os.listdir(parent.fd)):
                child = str(Path(key) / name)
                require(child in folders or child in files, "extra_program_entry")
                tree[child] = self.open(parent.path / name, parent=parent,
                                        directory=child in folders)
            parent.recheck()
        require(tree.keys() == files | folders, "missing_program_entry")
        require(bool(tree["Contents/MacOS/RadishLex"].info.st_mode & stat.S_IXUSR),
                "not_executable")
        return tree


def data_entries(entries: dict[Role, Entry]) -> tuple[Entry, ...]:
    return tuple(entry for role, entry in entries.items() if role is Role.ROOT or role in DATA_NAMES)


def check_layout(entries: dict[Role, Entry], phase: Phase) -> None:
    if Role.ROOT not in phase.roles:
        try:
            os.stat(ROOT, dir_fd=entries[Role.SUPPORT].fd, follow_symlinks=False)
        except FileNotFoundError:
            return
        raise Rejected("root_already_present")
    expected = {DATA_NAMES[r] for r in phase.roles if r in DATA_NAMES}
    require(set(os.listdir(entries[Role.ROOT].fd)) == expected, "unexpected_data_members")


def tree_digest(tree: dict[str, Entry]) -> str:
    # Exclude st_dev only. st_ino was checked against the 64-bit persistent ID.
    values = {name: (item.attributes.volume.hex, item.attributes.birth_ns,
                     *darwin.version(item.info)[1:]) for name, item in tree.items()}
    raw = json.dumps(values, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(raw).hexdigest()


def digest_fd(fd: int, size: int, *, capture: bool = False) -> tuple[str, bytes]:
    require(not capture or size <= 4 * 1024 * 1024, "metadata_size")
    digest = hashlib.sha256()
    data = bytearray()
    offset = 0
    while offset < size:
        chunk = os.pread(fd, min(size - offset, 256 * 1024), offset)
        require(bool(chunk), "short_read")
        digest.update(chunk)
        if capture:
            data.extend(chunk)
        offset += len(chunk)
    require(not os.pread(fd, 1, size), "file_grew")
    return digest.hexdigest(), bytes(data)


def check_program(tree: dict[str, Entry], manifest: dict[str, str],
                  metadata: origin.ProductMetadata) -> None:
    for name, expected in manifest.items():
        entry = tree["Contents/" + name]
        entry.recheck()
        digest, data = digest_fd(entry.fd, entry.info.st_size, capture=name == "Info.plist")
        entry.recheck()
        require(digest == expected, "program_digest")
        if name == "Info.plist":
            origin.check_info(data, metadata)


def read_data(root: Entry, entry: Entry, role: Role, *, check_opened: Callable[[Entry], None]) -> str:
    """Reopen only the authorized file and match its metadata-only descriptor."""
    require(role in (Role.DATABASE, Role.WAL) and entry.path.parent == root.path
            and entry.path.name == (DB if role is Role.DATABASE else DB + "-wal"),
            "unexpected_read_target")
    root.recheck()
    entry.recheck()
    fd = os.open(entry.path.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=root.fd)
    try:
        opened = Entry(entry.path, fd, root.fd, entry.info, entry.attributes)
        opened.recheck()
        check_opened(opened)
        opened.recheck()
        digest, _ = digest_fd(fd, entry.info.st_size)
        opened.recheck()
        return digest
    finally:
        os.close(fd)
