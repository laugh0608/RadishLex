"""Repository-only issuer for IMK acceptance rehearsals. No real home or installer."""
from __future__ import annotations

import os
from contextlib import ExitStack
from dataclasses import dataclass
from pathlib import Path
from typing import Callable
from uuid import UUID

import fresh_userdb as fresh
import restart_darwin as darwin
import restart_files as files
import verify_origin as origin
from restart_capture import Capture, Inspection, capture_pair
from restart_identity import Comparison, Observation, Phase, Rejected, Role, compare, require
from restart_records import Head, Journal, NEXT


@dataclass(frozen=True, repr=False)
class WriteResult:
    """The trusted writer witnesses both sidecars before closing, then returns the final DB stamp."""
    database: tuple[int, ...]
    wal: tuple[int, ...] | None = None
    shm: tuple[int, ...] | None = None


Writer = Callable[[Path], WriteResult]
Approval = Callable[[UUID, Head | None, Phase], bool]


def _current(journal: Journal, head: Head) -> tuple[Comparison, Observation]:
    old = journal.load(head)
    request = Capture(old.phase, old.manifest_sha256, old.cdhash, old)
    first, last = capture_pair(journal.run, request)
    result = compare(old, first, last)
    require(journal.load(head) == old, "history_changed")
    return result, last


def resume(journal: Journal, head: Head) -> Comparison:
    """Revalidate the external head, evidence chain and both fresh observations."""
    return _current(journal, head)[0]


def _receipt(user: dict[Role, files.Entry], manifest: str) -> fresh.Receipt:
    # Only a live, double-verified V2 observation may supply the short-lived
    # arguments for fresh_userdb. Never load or rewrite a legacy receipt.
    def identity(role: Role):
        return fresh.identity(user[role].info) if role in user else None

    return fresh.Receipt(manifest, identity(Role.SUPPORT), identity(Role.ROOT),
                         identity(Role.DATABASE))


def _rollback(run: Inspection, previous: Observation, user: dict[Role, files.Entry],
              receipt: fresh.Receipt, quiet: Callable[[], bool]) -> None:
    support = user[Role.SUPPORT].fd
    root = user[Role.ROOT]
    if Role.DATABASE in user:
        require(run.authorize_read(run.batch, Role.DATABASE) is True, "read_not_authorized")
    if Role.RIME in user:
        # Rehearsals only create an empty directory. Never recurse or adopt its contents.
        rime = user[Role.RIME]
        require(quiet() and not os.listdir(rime.fd), "rime_not_empty")
        files.check_layout(user, previous.phase)
        for entry in user.values():
            entry.recheck()
        os.rmdir("Rime", dir_fd=root.fd)
    plan = fresh.plan_removal(support, receipt, quiet)
    require(plan.digest == previous.database_sha256, "rollback_digest")
    if Role.DATABASE in user:
        require(plan.database_version == fresh.version(user[Role.DATABASE].info),
                "rollback_database_changed")
    fresh.remove(support, plan, quiet)


def _mutate(run: Inspection, previous: Observation, phase: Phase,
            user: dict[Role, files.Entry], quiet: Callable[[], bool],
            writer: Writer | None) -> tuple[fresh.Receipt, tuple | None, WriteResult | None]:
    receipt = _receipt(user, previous.manifest_sha256)
    support = user[Role.SUPPORT].fd
    if phase is Phase.EMPTY_ROOT:
        return fresh.create_root(support, receipt), None, None
    if phase is Phase.RESERVED:
        return fresh.reserve_database(support, receipt), None, None
    if phase is Phase.ROLLED_BACK:
        _rollback(run, previous, user, receipt, quiet)
        return fresh.baseline(support, receipt.manifest), None, None

    root = user[Role.ROOT]
    rime_info = None
    if previous.phase is Phase.SEEDED:
        os.mkdir("Rime", 0o700, dir_fd=root.fd)
        rime_info = os.stat("Rime", dir_fd=root.fd, follow_symlinks=False)
    elif Role.RIME in user:
        rime_info = user[Role.RIME].info
    require(quiet(), "not_quiet")
    fresh.check_root(support, root.fd, receipt)
    for role, entry in user.items():
        if role is not Role.ROOT or previous.phase is not Phase.SEEDED:
            entry.recheck()
    if rime_info is not None:
        fd = os.open("Rime", fresh.DIR_FLAGS, dir_fd=root.fd)
        try:
            require(fresh.version(os.fstat(fd)) == fresh.version(rime_info)
                    and not os.listdir(fd), "rime_changed")
        finally:
            os.close(fd)
    # New sidecars must be observed by the writer that created them. The
    # collector cannot infer ownership from familiar names after the fact.
    files.check_layout(user, Phase.CLOSED if previous.phase is Phase.SEEDED else previous.phase)
    require(callable(writer), "writer_required")
    result = writer(user[Role.DATABASE].path)
    require(type(result) is WriteResult, "writer_result")
    return receipt, fresh.version(rime_info) if rime_info is not None else None, result


def _issue(run: Inspection, phase: Phase, previous: Observation | None,
           manifest: str, cdhash: str, writer: Writer | None) -> Observation:
    boot = darwin.boot_session()
    volume = darwin.data_volume()

    def quiet() -> bool:
        run.check_conditions(volume)
        require(boot == darwin.boot_session() and volume == darwin.data_volume(), "mount_or_boot_changed")
        return True

    quiet()
    with ExitStack() as stack:
        inventory = files.Inventory(stack, volume)
        if previous is None:
            after = inventory.user_files(run.home, Phase.ABSENT)
            receipt = fresh.baseline(after[Role.SUPPORT].fd, manifest)
            rime = result = None
        else:
            user = inventory.user_files(run.home, previous.phase)
            require(boot == previous.boot and previous.nodes == tuple(
                user[r].node(r) for r in previous.phase.roles), "before_mutation_changed")
            quiet()
            inventory.recheck()
            files.check_layout(user, previous.phase)
            receipt, rime, result = _mutate(run, previous, phase, user, quiet, writer)
            quiet()
            after = files.Inventory(stack, volume).user_files(run.home, phase)
        require(_receipt(after, manifest) == receipt, "creation_identity")
        if Role.RIME in after:
            require(fresh.version(after[Role.RIME].info) == rime
                    and not os.listdir(after[Role.RIME].fd), "rime_identity")
        if result is not None:
            require(result.database == fresh.version(after[Role.DATABASE].info), "writer_database")
            for role, stamp in ((Role.WAL, result.wal), (Role.SHM, result.shm)):
                expected = fresh.identity(after[role].info) if role in after else None
                require(stamp == expected, "writer_sidecars")
        nodes = tuple(after[r].node(r) for r in phase.roles)
        if previous:
            old = {node.role: node for node in previous.nodes}
            for node in nodes:
                if node.role in old:
                    require(node.object_identity() == old[node.role].object_identity(),
                            "transition_identity")
        request = Capture(phase, manifest, cdhash, previous, (boot, nodes))
    return capture_pair(run, request)[1]


def begin(journal: Journal, manifest: str, cdhash: str, approve: Approval) -> Head:
    """Issue the first receipt only after proving root absence with independently pinned inputs."""
    journal.run.rehearsal_root()
    require(approve(journal.run.batch, None, Phase.ABSENT) is True, "not_approved")
    try:
        return journal.append(None, Phase.ABSENT,
                              lambda: _issue(journal.run, Phase.ABSENT, None, manifest, cdhash, None))
    except (OSError, fresh.Rejected, origin.Rejected):
        raise Rejected("baseline_failed") from None


def advance(journal: Journal, head: Head, phase: Phase, approve: Approval,
            *, writer: Writer | None = None) -> Head:
    """Serial, explicit transitions. Failed operations leave an intent for manual review."""
    previous = journal.load(head)
    require(type(phase) is Phase and phase in NEXT[previous.phase], "invalid_transition")
    needs_writer = phase in (Phase.SEEDED, Phase.CLOSED, Phase.RETAINED)
    require(callable(writer) if needs_writer else writer is None, "writer_required")
    require(approve(journal.run.batch, head, phase) is True, "not_approved")
    _, current = _current(journal, head)
    try:
        return journal.append(head, phase, lambda: _issue(
            journal.run, phase, current, current.manifest_sha256, current.cdhash, writer))
    except (OSError, fresh.Rejected, origin.Rejected):
        raise Rejected("transition_failed") from None
