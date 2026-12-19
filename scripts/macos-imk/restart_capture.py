"""Read-only IMK acceptance capture. No CLI, mutations or receipt writes.

Only a trusted acceptance runner can supply the independent latest pin, approved
paths, verified native reader, live session checks and separate read authority.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import stat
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
    Comparison, Node, Observation, Phase, Rejected, Role, compare, compare_metadata,
    require, validate_nodes,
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
    observe_handles: Callable[[tuple[files.Entry, ...]], bool]

    def check_handles(self, entries: tuple[files.Entry, ...]) -> None:
        require(callable(self.observe_handles) and self.observe_handles(entries) is True,
                "handles_unconfirmed")

    def rehearsal_root(self) -> Path:
        """Only isolated acceptance fixtures may issue a new stage."""
        base = self.home.parent
        require(base.parent == origin.ROOT / "target" and base.name.startswith("imk-restart-test.")
                and self.home.name == "home" and self.candidate == base / origin.BUNDLE,
                "outside_rehearsal")
        try:
            for path in (base, self.home):
                require(path.resolve(strict=True) == path, "rehearsal_alias")
                info = path.lstat()
                require(info.st_uid == os.getuid() == os.geteuid() != 0
                        and info.st_mode == stat.S_IFDIR | 0o700, "unsafe_rehearsal")
        except OSError:
            raise Rejected("rehearsal_unavailable") from None
        return base

    def check_conditions(self, volume: darwin.Volume) -> Conditions:
        require(origin.console_home() == self.home, "console_home")
        facts = self.observe(volume)
        require(type(facts) is Conditions and facts.unique_volume is True,
                "ambiguous_volume")
        require(facts.registration_verified is True, "registration")
        require(facts.quiescent is True and facts.transaction_clear is True, "unsafe_handoff")
        return facts


def handoff_bytes(previous: Observation, inspection: Inspection) -> bytes:
    """Canonical phase-bound payload. Preserve the original retained-WAL encoding."""
    require(type(previous) is Observation, "requires_v2_observation")
    previous.validate()
    require(type(inspection.batch) is UUID and inspection.batch.int != 0, "batch")
    require(isinstance(inspection.home, Path) and isinstance(inspection.candidate, Path)
            and inspection.home.is_absolute() and inspection.candidate.is_absolute()
            and ".." not in inspection.home.parts and ".." not in inspection.candidate.parts
            and inspection.candidate.name == origin.BUNDLE, "anchor_paths")
    fields = asdict(previous)
    phase = fields.pop("phase")
    data = ["imk-acceptance-v2", phase.value, inspection.batch.hex,
            str(inspection.home), str(inspection.candidate), fields]

    def encode(value: UUID | Role) -> str:
        return value.hex if type(value) is UUID else value.name

    return json.dumps(data, default=encode, sort_keys=True, separators=(",", ":")).encode()


def handoff_digest(previous: Observation, inspection: Inspection) -> str:
    return hashlib.sha256(handoff_bytes(previous, inspection)).hexdigest()


@dataclass(frozen=True, repr=False)
class Capture:
    phase: Phase
    manifest_sha256: str
    cdhash: str
    previous: Observation | None
    # Only the lifecycle issuer supplies a transition proof. Ordinary handoffs
    # always compare against the exact previous phase, file versions and bytes.
    created: tuple[UUID, tuple[Node, ...]] | None = None


def _sample(inspection: Inspection, request: Capture, manifest: dict[str, str],
            first: Observation | None) -> Observation:
    previous = request.previous
    boot = darwin.boot_session()
    volume = darwin.data_volume()
    if previous is not None:
        require(volume.uuid == previous.nodes[0].volume, "volume_changed")
    facts = inspection.check_conditions(volume)
    with ExitStack() as stack:
        inventory = files.Inventory(stack, volume)
        user = inventory.user_files(inspection.home, request.phase)
        nodes = tuple(user[role].node(role) for role in request.phase.roles)
        validate_nodes(nodes, os.geteuid(), request.phase)
        if request.created is None:
            require(previous is not None and previous.phase is request.phase, "phase_changed")
            compare_metadata(previous, boot, nodes)
        else:
            require(request.created == (boot, nodes), "transition_changed")
        if first is not None:
            require(first.boot == boot and first.nodes == nodes, "window_changed")

        candidate = inventory.open(inspection.candidate)
        installed = user[Role.BUNDLE]
        trees = (inventory.program(candidate, manifest), inventory.program(installed, manifest))
        watched = files.data_entries(user) + tuple(entry for tree in trees for entry in tree.values())
        inspection.check_handles(watched)
        candidate_hash, installed_hash = map(files.tree_digest, trees)
        if previous is not None:
            require(candidate_hash == previous.candidate_tree_sha256
                    and installed_hash == previous.installed_tree_sha256, "program_changed")
        for tree in trees:
            files.check_program(tree, manifest, inspection.metadata)
            inventory.recheck()
            result = origin.read_native(inspection.native_reader, tree["."].path, request.cdhash, None)
            require(result == b"static\n", "static_signature")

        digests = {}
        for role in (Role.DATABASE, Role.WAL):
            if role not in user:
                continue
            require(inspection.authorize_read(inspection.batch, role) is True, "read_not_authorized")
            inspection.check_conditions(volume)
            inspection.check_handles(watched)
            inventory.recheck()
            files.check_layout(user, request.phase)
            digests[role] = files.read_data(
                user[Role.ROOT], user[role], role,
                check_opened=lambda opened: inspection.check_handles((*watched, opened)),
            )
            if request.created is None:
                expected = previous.database_sha256 if role is Role.DATABASE else previous.wal_sha256
                require(digests[role] == expected, "data_changed")
        require(darwin.boot_session() == boot and darwin.data_volume() == volume,
                "mount_or_boot_changed")
        inspection.check_conditions(volume)
        inspection.check_handles(watched)
        files.check_layout(user, request.phase)
        inventory.recheck()

    # Positive flags below correspond to mandatory checks on every descriptor,
    # both manifests and both static signatures above.
    return Observation(
        version=2, boot=boot, uid=os.geteuid(), nodes=nodes,
        unique_internal_apfs=facts.unique_volume, persistent_ids_verified=True,
        file_ids_64bit_verified=True, inventory_verified=True, signature_verified=True,
        registration_verified=facts.registration_verified, quiescent=facts.quiescent,
        transaction_clear=facts.transaction_clear, manifest_sha256=request.manifest_sha256,
        cdhash=request.cdhash, candidate_tree_sha256=candidate_hash, phase=request.phase,
        installed_tree_sha256=installed_hash, database_sha256=digests.get(Role.DATABASE),
        wal_sha256=digests.get(Role.WAL),
    )


def capture_pair(inspection: Inspection, request: Capture) -> tuple[Observation, Observation]:
    """Collect two complete observations for one strictly declared layout."""
    require(type(inspection) is Inspection, "inspection")
    if request.created is not None:
        inspection.rehearsal_root()
    require(type(request.phase) is Phase and type(request.cdhash) is str
            and re.fullmatch("[0-9a-f]{40}", request.cdhash) is not None, "capture_inputs")
    if request.previous is None:
        require(request.phase is Phase.ABSENT and request.created is not None, "initial_phase")
    else:
        request.previous.validate()
        require(request.previous.uid == os.geteuid() and request.previous.cdhash == request.cdhash
                and request.previous.manifest_sha256 == request.manifest_sha256, "capture_source")
    require(sys.platform == "darwin" and hasattr(os, "O_NOFOLLOW_ANY")
            and hasattr(os, "O_EVTONLY"), "darwin_required")
    require(os.getuid() == os.geteuid() != 0, "console_user")
    require(type(inspection.manifest) is bytes and isinstance(inspection.native_reader, Path)
            and inspection.native_reader.is_absolute() and ".." not in inspection.native_reader.parts
            and type(inspection.metadata) is origin.ProductMetadata
            and callable(inspection.observe) and callable(inspection.authorize_read),
            "inspection_inputs")
    try:
        manifest = origin.parse_manifest(inspection.manifest, request.manifest_sha256)
        first = _sample(inspection, request, manifest, None)
        first.validate()
        last = _sample(inspection, request, manifest, first)
        last.validate()
        require(first == last, "window_changed")
        return first, last
    except Rejected:
        raise
    except origin.Rejected:
        raise Rejected("origin_rejected") from None
    except (OSError, subprocess.SubprocessError, ValueError, KeyError):
        raise Rejected("observation_failed") from None


def verify_handoff(previous: Observation, latest_pin: str, inspection: Inspection) -> Comparison:
    """Compare two complete fresh samples. Never authorize follow-up operations."""
    require(type(inspection) is Inspection, "inspection")
    require(type(latest_pin) is str and handoff_digest(previous, inspection) == latest_pin,
            "handoff_pin")
    request = Capture(previous.phase, previous.manifest_sha256, previous.cdhash, previous)
    first, last = capture_pair(inspection, request)
    return compare(previous, first, last)
