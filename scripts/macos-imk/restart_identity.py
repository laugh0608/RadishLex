"""Offline model for a quiescent IMK acceptance handoff at one exact phase.

The caller supplies an independently pinned, latest historical observation and
two samples from one current inspection. No filesystem or receipt I/O. Neither
result grants permission to open a database, resume input or mutate anything.
"""
from __future__ import annotations

import hashlib
import re
import stat
from dataclasses import dataclass
from enum import Enum, auto
from uuid import UUID


class Rejected(ValueError):
    """Report only fixed categories, never observed identifiers."""


def require(condition: bool, category: str) -> None:
    if not condition:
        raise Rejected(category)


class Comparison(Enum):
    SAME_DEVICE = auto()
    RENUMBERED = auto()


class Role(Enum):
    HOME = auto()
    APPLICATIONS = auto()
    LIBRARY = auto()
    INPUT_METHODS = auto()
    SUPPORT = auto()
    BUNDLE = auto()
    ROOT = auto()
    RIME = auto()
    DATABASE = auto()
    WAL = auto()
    SHM = auto()


ANCESTORS = {Role.HOME, Role.APPLICATIONS, Role.LIBRARY, Role.INPUT_METHODS, Role.SUPPORT}
FILES = {Role.DATABASE, Role.WAL, Role.SHM}
EMPTY_SHA256 = hashlib.sha256(b"").hexdigest()


class Phase(Enum):
    ABSENT = "absent"
    EMPTY_ROOT = "empty-root"
    RESERVED = "reserved"
    SEEDED = "seeded"
    CLOSED = "runtime-closed"
    RETAINED = "seeded-quiescent-wal-shm"
    ROLLED_BACK = "rolled-back"

    @property
    def roles(self) -> tuple[Role, ...]:
        data = {
            Phase.ABSENT: (),
            Phase.EMPTY_ROOT: (Role.ROOT,),
            Phase.RESERVED: (Role.ROOT, Role.DATABASE),
            Phase.SEEDED: (Role.ROOT, Role.DATABASE),
            Phase.CLOSED: (Role.ROOT, Role.RIME, Role.DATABASE),
            Phase.RETAINED: (Role.ROOT, Role.RIME, Role.DATABASE, Role.WAL, Role.SHM),
            Phase.ROLLED_BACK: (),
        }
        return tuple(r for r in Role if r in ANCESTORS or r is Role.BUNDLE) + data[self]


@dataclass(frozen=True, repr=False)
class Node:
    role: Role
    volume: UUID
    device: int
    inode: int
    file_id: int
    birth_ns: int
    uid: int
    gid: int
    mode: int
    flags: int
    nlink: int
    size: int
    mtime_ns: int
    ctime_ns: int

    def validate(self, uid: int, phase: Phase) -> None:
        require(type(self.volume) is UUID and self.volume.int != 0, "volume_uuid")
        for value in (self.device, self.file_id, self.birth_ns, self.nlink,
                      self.mtime_ns, self.ctime_ns):
            require(type(value) is int and 0 < value < 2**64, "node_identity")
        # Only model the APFS case with independent fstat and FILEID agreement.
        require(type(self.inode) is int and self.inode == self.file_id, "file_id_mismatch")
        for value in (self.uid, self.gid, self.flags, self.mode):
            require(type(value) is int and 0 <= value < 2**32, "node_attributes")
        require(type(self.size) is int and 0 <= self.size < 2**63, "size")
        require(self.uid == uid, "owner")
        if self.role in FILES:
            require(self.mode == stat.S_IFREG | 0o600 and self.nlink == 1, "unsafe_file")
            if self.role is Role.DATABASE and phase is Phase.RESERVED:
                require(self.size == 0, "reservation_not_empty")
            else:
                require(self.role is Role.WAL or self.size > 0, "empty_file")
        elif self.role in (Role.ROOT, Role.RIME):
            require(self.mode == stat.S_IFDIR | 0o700, "private_directory")
        else:
            require((self.mode & ~0o055) == (stat.S_IFDIR | 0o700), "unsafe_directory")

    def object_identity(self) -> tuple:
        return (self.role, self.volume, self.file_id, self.birth_ns,
                self.uid, self.gid, self.mode, self.flags)

    def persistent_identity(self) -> tuple:
        # Unrelated siblings can change a shared ancestor's directory counters.
        identity = self.object_identity()
        if self.role in ANCESTORS:
            return identity
        version = identity + (self.nlink, self.size)
        if self.role is Role.SHM:
            return version
        return version + (self.mtime_ns, self.ctime_ns)


def validate_nodes(nodes: tuple[Node, ...], uid: int, phase: Phase) -> None:
    require(type(phase) is Phase, "unknown_phase")
    require(type(nodes) is tuple and len(nodes) == len(phase.roles), "incomplete_roles")
    for role, node in zip(phase.roles, nodes):
        require(type(node) is Node and node.role is role, "role_order")
        node.validate(uid, phase)
    require(len({n.volume for n in nodes}) == 1, "mixed_volumes")
    require(len({n.device for n in nodes}) == 1, "mixed_devices")
    require(len({n.file_id for n in nodes}) == len(nodes), "aliased_roles")


@dataclass(frozen=True, repr=False)
class Observation:
    version: int
    boot: UUID
    uid: int
    nodes: tuple[Node, ...]  # Exactly the roles of this phase, in Role order.
    unique_internal_apfs: bool
    persistent_ids_verified: bool
    file_ids_64bit_verified: bool
    inventory_verified: bool
    signature_verified: bool
    registration_verified: bool
    quiescent: bool
    transaction_clear: bool
    manifest_sha256: str
    cdhash: str
    candidate_tree_sha256: str
    installed_tree_sha256: str
    database_sha256: str | None
    wal_sha256: str | None
    phase: Phase = Phase.RETAINED

    def validate(self) -> None:
        require(type(self.version) is int and self.version == 2, "unsupported_version")
        require(type(self.boot) is UUID and self.boot.int != 0, "boot_uuid")
        require(type(self.uid) is int and 0 < self.uid < 2**32, "console_user")
        require(self.unique_internal_apfs is True and self.persistent_ids_verified is True
                and self.file_ids_64bit_verified is True, "volume_capabilities")
        require(self.inventory_verified is True and self.signature_verified is True
                and self.registration_verified is True, "origin_or_inventory")
        require(self.quiescent is True and self.transaction_clear is True, "unsafe_handoff")
        validate_nodes(self.nodes, self.uid, self.phase)
        require(type(self.cdhash) is str and re.fullmatch("[0-9a-f]{40}", self.cdhash) is not None,
                "cdhash")
        for digest in (self.manifest_sha256, self.candidate_tree_sha256, self.installed_tree_sha256):
            require(type(digest) is str and re.fullmatch("[0-9a-f]{64}", digest) is not None,
                    "digest")
        for role, digest in ((Role.DATABASE, self.database_sha256), (Role.WAL, self.wal_sha256)):
            if role not in self.phase.roles:
                require(digest is None, "unexpected_digest")
                continue
            require(type(digest) is str and re.fullmatch("[0-9a-f]{64}", digest) is not None,
                    "digest")
            node = next(n for n in self.nodes if n.role is role)
            require((node.size == 0) == (digest == EMPTY_SHA256), "digest_length")


def compare_metadata(previous: Observation, boot: UUID, nodes: tuple[Node, ...]) -> Comparison:
    """The pre-read gate and final comparison must enforce the same object rules."""
    require(type(previous) is Observation, "requires_v2_observation")
    previous.validate()
    require(type(boot) is UUID and boot.int != 0, "boot_uuid")
    validate_nodes(nodes, previous.uid, previous.phase)
    for old, new in zip(previous.nodes, nodes):
        require(old.persistent_identity() == new.persistent_identity(), "object_changed")
    if previous.nodes[0].device == nodes[0].device:
        return Comparison.SAME_DEVICE
    require(previous.boot != boot, "device_changed_within_boot")
    return Comparison.RENUMBERED


def compare(previous: Observation, first: Observation, last: Observation) -> Comparison:
    for sample in (previous, first, last):
        # No conversion from a fresh_userdb receipt or an untyped record.
        require(type(sample) is Observation, "requires_v2_observation")
        sample.validate()
    require(first == last, "window_changed")
    require(previous.phase is first.phase, "phase_changed")
    require(previous.manifest_sha256 == first.manifest_sha256
            and previous.cdhash == first.cdhash
            and previous.candidate_tree_sha256 == first.candidate_tree_sha256
            and previous.installed_tree_sha256 == first.installed_tree_sha256,
            "program_changed")
    result = compare_metadata(previous, first.boot, first.nodes)
    require(previous.database_sha256 == first.database_sha256
            and previous.wal_sha256 == first.wal_sha256, "data_changed")
    return result
