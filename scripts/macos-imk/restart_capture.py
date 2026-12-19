"""Read-only IMK acceptance comparison. No CLI, baseline creation or receipt writes.

Only a trusted acceptance runner can supply the independent latest pin, approved
paths, verified native reader, live session checks and separate read authority.
"""
from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
from contextlib import ExitStack
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Callable
from uuid import UUID

import restart_darwin as darwin
import restart_files as files
import verify_origin as origin
from restart_identity import (
    Comparison, Observation, Rejected, Role, compare, compare_metadata, require,
)


@dataclass(frozen=True)
class Conditions:
    unique_volume: bool
    registration_verified: bool
    quiescent: bool
    transaction_clear: bool


@dataclass(frozen=True, repr=False)
class Inspection:
    batch: UUID
    home: Path
    candidate: Path
    manifest: bytes
    metadata: origin.ProductMetadata
    native_reader: Path
    observe: Callable[[darwin.Volume], Conditions]
    authorize_read: Callable[[UUID, Role], bool]

    def check_conditions(self, volume: darwin.Volume) -> Conditions:
        require(origin.console_home() == self.home, "console_home")
        facts = self.observe(volume)
        require(type(facts) is Conditions and facts.unique_volume is True,
                "ambiguous_volume")
        require(facts.registration_verified is True, "registration")
        require(facts.quiescent is True and facts.transaction_clear is True, "unsafe_handoff")
        return facts


def handoff_digest(previous: Observation, inspection: Inspection) -> str:
    """Commit to a validated in-memory record. The expected pin must come separately."""
    require(type(previous) is Observation, "requires_v2_observation")
    previous.validate()
    require(type(inspection.batch) is UUID and inspection.batch.int != 0, "batch")
    require(isinstance(inspection.home, Path) and isinstance(inspection.candidate, Path)
            and inspection.home.is_absolute() and inspection.candidate.is_absolute()
            and ".." not in inspection.home.parts and ".." not in inspection.candidate.parts
            and inspection.candidate.name == origin.BUNDLE, "anchor_paths")
    data = ["imk-acceptance-v2", "seeded-quiescent-wal-shm", inspection.batch.hex,
            str(inspection.home), str(inspection.candidate), asdict(previous)]

    def encode(value: UUID | Role) -> str:
        return value.hex if type(value) is UUID else value.name

    raw = json.dumps(data, default=encode, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(raw).hexdigest()


def _sample(inspection: Inspection, previous: Observation, manifest: dict[str, str],
            first: Observation | None) -> Observation:
    boot = darwin.boot_session()
    volume = darwin.data_volume()
    require(volume.uuid == previous.nodes[0].volume, "volume_changed")
    facts = inspection.check_conditions(volume)
    with ExitStack() as stack:
        inventory = files.Inventory(stack, volume)
        user = inventory.user_files(inspection.home)
        nodes = tuple(user[role].node(role) for role in Role)
        compare_metadata(previous, boot, nodes)
        if first is not None:
            require(first.boot == boot and first.nodes == nodes, "window_changed")

        candidate = inventory.open(inspection.candidate)
        installed = user[Role.BUNDLE]
        trees = (inventory.program(candidate, manifest), inventory.program(installed, manifest))
        candidate_hash, installed_hash = map(files.tree_digest, trees)
        require(candidate_hash == previous.candidate_tree_sha256
                and installed_hash == previous.installed_tree_sha256, "program_changed")
        for tree in trees:
            files.check_program(tree, manifest, inspection.metadata)
            inventory.recheck()
            result = origin.read_native(inspection.native_reader, tree["."].path, previous.cdhash, None)
            require(result == b"static\n", "static_signature")

        digests = {}
        for role, expected in ((Role.DATABASE, previous.database_sha256),
                               (Role.WAL, previous.wal_sha256)):
            require(inspection.authorize_read(inspection.batch, role) is True, "read_not_authorized")
            inspection.check_conditions(volume)
            inventory.recheck()
            digests[role] = files.read_data(user[Role.ROOT], user[role], role)
            require(digests[role] == expected, "data_changed")
        require(darwin.boot_session() == boot and darwin.data_volume() == volume,
                "mount_or_boot_changed")
        inspection.check_conditions(volume)
        files.check_members(user[Role.ROOT])
        inventory.recheck()

    # Positive flags below correspond to mandatory checks on every descriptor,
    # both manifests and both static signatures above.
    return Observation(
        version=2, boot=boot, uid=os.geteuid(), nodes=nodes,
        unique_internal_apfs=facts.unique_volume, persistent_ids_verified=True,
        file_ids_64bit_verified=True, inventory_verified=True, signature_verified=True,
        registration_verified=facts.registration_verified, quiescent=facts.quiescent,
        transaction_clear=facts.transaction_clear, manifest_sha256=previous.manifest_sha256,
        cdhash=previous.cdhash, candidate_tree_sha256=candidate_hash,
        installed_tree_sha256=installed_hash, database_sha256=digests[Role.DATABASE],
        wal_sha256=digests[Role.WAL],
    )


def verify_handoff(previous: Observation, latest_pin: str, inspection: Inspection) -> Comparison:
    """Compare two complete fresh samples. Never authorize follow-up operations."""
    require(type(inspection) is Inspection, "inspection")
    require(type(latest_pin) is str and handoff_digest(previous, inspection) == latest_pin,
            "handoff_pin")
    require(sys.platform == "darwin" and hasattr(os, "O_NOFOLLOW_ANY")
            and hasattr(os, "O_EVTONLY"), "darwin_required")
    require(os.getuid() == os.geteuid() == previous.uid, "console_user")
    require(type(inspection.manifest) is bytes and isinstance(inspection.native_reader, Path)
            and inspection.native_reader.is_absolute() and ".." not in inspection.native_reader.parts
            and type(inspection.metadata) is origin.ProductMetadata
            and callable(inspection.observe) and callable(inspection.authorize_read),
            "inspection_inputs")
    try:
        manifest = origin.parse_manifest(inspection.manifest, previous.manifest_sha256)
        first = _sample(inspection, previous, manifest, None)
        last = _sample(inspection, previous, manifest, first)
        return compare(previous, first, last)
    except Rejected:
        raise
    except origin.Rejected:
        raise Rejected("origin_rejected") from None
    except (OSError, subprocess.SubprocessError, ValueError, KeyError):
        raise Rejected("observation_failed") from None
