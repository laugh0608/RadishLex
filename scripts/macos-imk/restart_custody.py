"""Independent batch controller simulation. Never enroll or recover from local evidence."""
from __future__ import annotations

import fcntl
import hashlib
import json
import os
import re
from contextlib import contextmanager
from dataclasses import dataclass, replace
from enum import Enum, auto
from typing import Callable, Iterator
from uuid import UUID

import verify_origin as origin
from restart_identity import Observation, Phase, Rejected, require
from restart_records import Head, Journal, NEXT, _directory, _json, _read, _write

VerifyPending = Callable[[], None]


class Status(Enum):
    REGISTERED = auto()
    PENDING = auto()
    LOCAL_ONLY = auto()
    CONFIRMED = auto()
    TERMINAL = auto()


@dataclass(frozen=True, repr=False)
class Review:
    status: Status
    phase: Phase | None
    # Never expose a usable head while a transition is pending.
    head: Head | None = None


@dataclass(frozen=True, repr=False)
class _State:
    cdhash: str
    head: Head | None = None
    phase: Phase | None = None
    pending: Phase | None = None

    def encode(self, registration: bytes) -> bytes:
        require((self.head is None) == (self.phase is None), "custody_phase")
        confirmed = None
        if self.head is not None:
            self.head.validate()
            require((self.head.number == 1) == (self.phase is Phase.ABSENT), "custody_phase")
            confirmed = [self.head.number, self.head.digest, self.phase.value]
        intent = None
        if self.pending is not None:
            require(self.pending in NEXT[self.phase], "invalid_transition")
            intent = [self.head.number + 1 if self.head else 1, self.pending.value]
        body = [self.cdhash, confirmed, intent]
        checksum = hashlib.sha256(registration + _json(body)).hexdigest()
        return _json([body, checksum])


def _registration(journal: Journal, cdhash: str) -> bytes:
    run = journal.run
    require(type(run.batch) is UUID and run.batch.int != 0 and type(run.manifest) is bytes
            and type(cdhash) is str and re.fullmatch("[0-9a-f]{40}", cdhash) is not None,
            "custody_binding")
    context = [str(journal.custody), str(run.home), str(run.candidate),
               hashlib.sha256(run.manifest).hexdigest(), cdhash]
    return _json(["imk-rehearsal-custody-v1", run.batch.hex, hashlib.sha256(_json(context)).hexdigest()])


def _check_directory(journal: Journal, fd: int) -> None:
    with _directory(journal.custody) as current:
        require(os.path.samestat(os.fstat(current), os.fstat(fd)), "custody_directory_changed")


@contextmanager
def _exclusive(journal: Journal) -> Iterator[int]:
    # Lock the stable directory, never the replaceable state file.
    journal.run.rehearsal_root()
    path = journal.custody
    require(path.parent == origin.ROOT / "target" and path.name.startswith("imk-custody-test."),
            "outside_custody")
    try:
        with _directory(path) as fd:
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise Rejected("custody_busy") from None
            _check_directory(journal, fd)
            yield fd
    except OSError:
        raise Rejected("custody_io") from None


def _read_state(journal: Journal, fd: int, *, staged: bytes | None = None) -> _State:
    _check_directory(journal, fd)
    names = {"registration", "state"}
    if staged is not None:
        names.add("next")
        require(_read(fd, "next") == staged, "custody_staged")
    require(set(os.listdir(fd)) == names, "custody_incomplete")
    registration = _read(fd, "registration")
    raw = _read(fd, "state")
    try:
        (cdhash, confirmed, intent), _ = json.loads(raw)
        require(registration == _registration(journal, cdhash), "custody_binding")
        state = _State(cdhash)
        if confirmed is not None:
            number, digest, phase = confirmed
            state = replace(state, head=Head(number, digest), phase=Phase(phase))
        if intent is not None:
            _, pending = intent
            state = replace(state, pending=Phase(pending))
        require(raw == state.encode(registration), "custody_format")
        return state
    except Rejected:
        raise
    except (TypeError, ValueError, RecursionError):
        raise Rejected("custody_format") from None


def enroll(journal: Journal, manifest: str, cdhash: str) -> None:
    """Explicit setup by the rehearsal owner, before begin. Never called on reopen."""
    with _exclusive(journal) as fd:
        require(not os.listdir(fd), "custody_already_registered")
        journal.check_empty()
        registration = _registration(journal, cdhash)
        require(hashlib.sha256(journal.run.manifest).hexdigest() == manifest, "custody_binding")
        initial = _State(cdhash)
        _write(fd, "registration", registration)
        _write(fd, "state", initial.encode(registration))
        require(_read_state(journal, fd) == initial, "custody_readback")


def _publish(journal: Journal, fd: int, expected: _State, updated: _State) -> None:
    try:
        require(_read_state(journal, fd) == expected, "custody_changed")
        raw = updated.encode(_registration(journal, updated.cdhash))
        _write(fd, "next", raw)
        require(_read_state(journal, fd, staged=raw) == expected, "custody_changed")
        os.replace("next", "state", src_dir_fd=fd, dst_dir_fd=fd)
        os.fsync(fd)
        require(_read_state(journal, fd) == updated, "custody_readback")
    except OSError:
        # The replacement may already be visible. Only review() can classify it.
        raise Rejected("custody_publication_unknown") from None


@dataclass(frozen=True, repr=False)
class Session:
    journal: Journal
    fd: int
    state: _State

    def verify(self) -> None:
        require(_read_state(self.journal, self.fd) == self.state, "custody_changed")

    def confirmed(self) -> Observation:
        require(self.state.pending is None and self.state.head is not None, "custody_unconfirmed")
        sample = self.journal.load(self.state.head)
        require(sample.phase is self.state.phase and sample.cdhash == self.state.cdhash
                and sample.manifest_sha256 == hashlib.sha256(self.journal.run.manifest).hexdigest(),
                "custody_binding")
        self.verify()
        return sample

    def transition(self, phase: Phase, issue: Callable[[VerifyPending], Observation]) -> Head:
        require(type(phase) is Phase and self.state.pending is None
                and phase in NEXT[self.state.phase], "invalid_transition")
        if self.state.head is None:
            self.journal.check_empty()
        else:
            self.confirmed()
        pending = replace(self.state, pending=phase)
        _publish(self.journal, self.fd, self.state, pending)
        active = replace(self, state=pending)

        def checked_issue() -> Observation:
            active.verify()
            sample = issue(active.verify)
            active.verify()
            require(sample.cdhash == pending.cdhash
                    and sample.manifest_sha256 == hashlib.sha256(self.journal.run.manifest).hexdigest(),
                    "custody_binding")
            return sample

        latest = self.journal._append(self.state.head, phase, checked_issue)
        active.verify()
        require(latest.number == (self.state.head.number + 1 if self.state.head else 1)
                and self.journal.load(latest).phase is phase, "custody_handoff")
        committed = _State(self.state.cdhash, latest, phase)
        _publish(self.journal, self.fd, pending, committed)
        replace(self, state=committed).confirmed()
        return latest


@contextmanager
def session(journal: Journal, head: Head | None) -> Iterator[Session]:
    """Serialize checks, approval, mutation and confirmation. Never wait or retry."""
    if head is not None:
        require(type(head) is Head, "invalid_head")
        head.validate()
    with _exclusive(journal) as fd:
        state = _read_state(journal, fd)
        require(state.pending is None, "custody_pending")
        require(head == state.head, "custody_head_mismatch")
        yield Session(journal, fd, state)


def review(journal: Journal) -> Review:
    """Read-only interruption diagnosis. No promotion, acknowledgment, or data access."""
    with _exclusive(journal) as fd:
        state = _read_state(journal, fd)
        current = Session(journal, fd, state)
        if state.pending is not None:
            complete = journal.locally_complete(state.head, state.pending)
            result = Review(Status.LOCAL_ONLY if complete else Status.PENDING, state.pending)
        elif state.head is None:
            journal.check_empty()
            result = Review(Status.REGISTERED, None)
        else:
            current.confirmed()
            status = Status.TERMINAL if state.phase is Phase.ROLLED_BACK else Status.CONFIRMED
            result = Review(status, state.phase, state.head)
        current.verify()
        return result
