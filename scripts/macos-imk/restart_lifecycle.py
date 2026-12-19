"""Repository-only issuer for IMK acceptance rehearsals. No real home or installer."""
from __future__ import annotations

import hashlib
import os
from contextlib import ExitStack
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Callable
from uuid import UUID

import fresh_userdb as fresh
import restart_darwin as darwin
import restart_files as files
import verify_origin as origin
from restart_capture import Capture, Inspection, capture_pair
from restart_custody import Session, VerifyPending, session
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
Guard = Callable[[tuple[files.Entry, ...]], bool]


def _current(control: Session, old: Observation) -> tuple[Comparison, Observation]:
    request = Capture(old.phase, old.manifest_sha256, old.cdhash, old)
    first, last = capture_pair(control.journal.run, request)
    result = compare(old, first, last)
    require(control.confirmed() == old, "history_changed")
    return result, last


def resume(journal: Journal, head: Head) -> Comparison:
    """Revalidate the external head, evidence chain and both fresh observations."""
    with session(journal, head) as control:
        return _current(control, control.confirmed())[0]


def _receipt(user: dict[Role, files.Entry], manifest: str) -> fresh.Receipt:
    # Only a live, double-verified V2 observation may supply the short-lived
    # arguments for fresh_userdb. Never load or rewrite a legacy receipt.
    def identity(role: Role):
        return fresh.identity(user[role].info) if role in user else None

    return fresh.Receipt(manifest, identity(Role.SUPPORT), identity(Role.ROOT),
                         identity(Role.DATABASE))


def _changed_root(root: files.Entry) -> files.Entry:
    """A controlled child creation or removal changed the directory version only."""
    current = os.fstat(root.fd)
    require(fresh.identity(current) == fresh.identity(root.info), "root_changed")
    observed = replace(root, info=current)
    observed.recheck()
    return observed


def _rollback(run: Inspection, previous: Observation, user: dict[Role, files.Entry],
              receipt: fresh.Receipt, guard: Guard) -> None:
    support = user[Role.SUPPORT].fd
    root = user[Role.ROOT]
    if Role.DATABASE in user:
        require(run.authorize_read(run.batch, Role.DATABASE) is True, "read_not_authorized")
    if Role.RIME in user:
        # Rehearsals only create an empty directory. Never recurse or adopt its contents.
        rime = user[Role.RIME]
        require(guard(files.data_entries(user)) and not os.listdir(rime.fd), "rime_not_empty")
        files.check_layout(user, previous.phase)
        for entry in user.values():
            entry.recheck()
        os.rmdir("Rime", dir_fd=root.fd)
        root = _changed_root(root)

    def remaining_quiet(remaining: fresh.Receipt) -> bool:
        if remaining.database is not None:
            return guard((root, user[Role.DATABASE]))
        return guard((_changed_root(root) if receipt.database is not None else root,))

    plan = fresh.plan_removal(support, receipt, lambda: remaining_quiet(receipt))
    require(plan.digest == previous.database_sha256, "rollback_digest")
    if Role.DATABASE in user:
        require(plan.database_version == fresh.version(user[Role.DATABASE].info),
                "rollback_database_changed")
    fresh.remove_open(support, root.fd, plan, remaining_quiet)


def _mutate(run: Inspection, previous: Observation, phase: Phase,
            inventory: files.Inventory, user: dict[Role, files.Entry], guard: Guard,
            writer: Writer | None) -> tuple[fresh.Receipt, tuple | None, WriteResult | None]:
    receipt = _receipt(user, previous.manifest_sha256)
    support = user[Role.SUPPORT].fd
    if phase is Phase.EMPTY_ROOT:
        return fresh.create_root(support, receipt), None, None
    if phase is Phase.RESERVED:
        return fresh.reserve_database(support, receipt), None, None
    if phase is Phase.ROLLED_BACK:
        _rollback(run, previous, user, receipt, guard)
        return fresh.baseline(support, receipt.manifest), None, None

    root = user[Role.ROOT]
    rime_info = None
    if previous.phase is Phase.SEEDED:
        os.mkdir("Rime", 0o700, dir_fd=root.fd)
        rime_info = os.stat("Rime", dir_fd=root.fd, follow_symlinks=False)
        rime = inventory.open(root.path / "Rime", parent=root)
        require(fresh.version(rime.info) == fresh.version(rime_info), "rime_changed")
        user = {**user, Role.ROOT: _changed_root(root), Role.RIME: rime}
    elif Role.RIME in user:
        rime_info = user[Role.RIME].info
    require(guard(files.data_entries(user)), "not_quiet")
    fresh.check_root(support, root.fd, receipt)
    if rime_info is not None:
        require(fresh.version(os.stat("Rime", dir_fd=root.fd, follow_symlinks=False))
                == fresh.version(rime_info) and not os.listdir(user[Role.RIME].fd), "rime_changed")
    for entry in user.values():
        entry.recheck()
    # New sidecars must be observed by the writer that created them. The
    # collector cannot infer ownership from familiar names after the fact.
    files.check_layout(user, Phase.CLOSED if previous.phase is Phase.SEEDED else previous.phase)
    require(callable(writer), "writer_required")
    result = writer(user[Role.DATABASE].path)
    require(type(result) is WriteResult, "writer_result")
    return receipt, fresh.version(rime_info) if rime_info is not None else None, result


def _issue(run: Inspection, phase: Phase, previous: Observation | None,
           manifest: str, cdhash: str, writer: Writer | None, verify_pending: VerifyPending) -> Observation:
    boot = darwin.boot_session()
    volume = darwin.data_volume()

    def quiet() -> None:
        verify_pending()
        run.check_conditions(volume)
        require(boot == darwin.boot_session() and volume == darwin.data_volume(), "mount_or_boot_changed")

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
            expected = origin.parse_manifest(run.manifest, manifest)
            candidate = inventory.program(inventory.open(run.candidate), expected)
            installed = inventory.program(user[Role.BUNDLE], expected)
            require(files.tree_digest(candidate) == previous.candidate_tree_sha256
                    and files.tree_digest(installed) == previous.installed_tree_sha256,
                    "program_changed")

            def guard(data: tuple[files.Entry, ...]) -> bool:
                quiet()
                run.check_handles((*data, *candidate.values(), *installed.values()))
                verify_pending()
                return True

            guard(files.data_entries(user))
            inventory.recheck()
            files.check_layout(user, previous.phase)
            receipt, rime, result = _mutate(run, previous, phase, inventory, user, guard, writer)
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
    with session(journal, None) as control:
        require(manifest == hashlib.sha256(journal.run.manifest).hexdigest()
                and cdhash == control.state.cdhash, "custody_binding")
        require(approve(journal.run.batch, None, Phase.ABSENT) is True, "not_approved")
        try:
            return control.transition(Phase.ABSENT, lambda verify: _issue(
                journal.run, Phase.ABSENT, None, manifest, cdhash, None, verify))
        except (OSError, fresh.Rejected, origin.Rejected):
            raise Rejected("baseline_failed") from None


def advance(journal: Journal, head: Head, phase: Phase, approve: Approval,
            *, writer: Writer | None = None) -> Head:
    """Serial, explicit transitions. Failed operations leave an intent for manual review."""
    with session(journal, head) as control:
        previous = control.confirmed()
        require(type(phase) is Phase and phase in NEXT[previous.phase], "invalid_transition")
        needs_writer = phase in (Phase.SEEDED, Phase.CLOSED, Phase.RETAINED)
        require(callable(writer) if needs_writer else writer is None, "writer_required")
        require(approve(journal.run.batch, head, phase) is True, "not_approved")
        _, current = _current(control, previous)
        try:
            return control.transition(phase, lambda verify: _issue(
                journal.run, phase, current, current.manifest_sha256, current.cdhash, writer, verify))
        except (OSError, fresh.Rejected, origin.Rejected):
            raise Rejected("transition_failed") from None
