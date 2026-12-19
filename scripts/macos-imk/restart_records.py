"""Local V2 evidence. Only the independent rehearsal controller can confirm the latest Head."""
from __future__ import annotations

import hashlib
import json
import os
import re
import stat
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Iterator
from uuid import UUID

import restart_darwin as darwin
from restart_capture import Inspection, handoff_bytes
from restart_identity import Node, Observation, Phase, Rejected, Role, require

MAX_RECORD = 128 * 1024
NEXT = {
    None: (Phase.ABSENT,),
    Phase.ABSENT: (Phase.EMPTY_ROOT,),
    Phase.EMPTY_ROOT: (Phase.RESERVED, Phase.ROLLED_BACK),
    Phase.RESERVED: (Phase.SEEDED, Phase.ROLLED_BACK),
    Phase.SEEDED: (Phase.CLOSED, Phase.RETAINED, Phase.ROLLED_BACK),
    Phase.CLOSED: (Phase.CLOSED, Phase.RETAINED, Phase.ROLLED_BACK),
    Phase.RETAINED: (Phase.CLOSED,),
    Phase.ROLLED_BACK: (),
}


@dataclass(frozen=True, repr=False)
class Head:
    number: int
    digest: str

    def validate(self) -> None:
        require(type(self.number) is int and self.number > 0
                and type(self.digest) is str and re.fullmatch("[0-9a-f]{64}", self.digest) is not None,
                "invalid_head")


def _json(value: object) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def _intent(run: Inspection, number: int, parent: str | None, phase: Phase) -> bytes:
    return _json(["imk-acceptance-transition-v2", run.batch.hex, number, parent, phase.value])


def _encode(run: Inspection, number: int, parent: str | None, sample: Observation) -> bytes:
    return _json([number, parent, json.loads(handoff_bytes(sample, run))])


def _decode(raw: bytes, run: Inspection, number: int, parent: str | None) -> Observation:
    try:
        _, _, payload = json.loads(raw)
        _, phase, _, _, _, fields = payload
        nodes = []
        for item in fields.pop("nodes"):
            role = Role[item.pop("role")]
            nodes.append(Node(role=role, volume=UUID(item.pop("volume")), **item))
        sample = Observation(phase=Phase(phase), boot=UUID(fields.pop("boot")),
                             nodes=tuple(nodes), **fields)
        sample.validate()
        # Reject duplicate keys, foreign paths/batches, alias encodings and extra fields.
        require(raw == _encode(run, number, parent, sample), "record_binding")
        return sample
    except Rejected:
        raise
    except (ValueError, TypeError, AttributeError, KeyError, RecursionError):
        raise Rejected("record_format") from None


@contextmanager
def _directory(path: Path) -> Iterator[int]:
    require(path.is_absolute() and ".." not in path.parts, "record_directory")
    fd = os.open(path, os.O_DIRECTORY | os.O_RDONLY | os.O_NOFOLLOW_ANY)
    try:
        info = os.fstat(fd)
        require(info.st_uid == os.getuid() == os.geteuid() != 0
                and info.st_mode == stat.S_IFDIR | 0o700, "record_directory")
        yield fd
        require(os.path.samestat(info, os.lstat(path)) and os.fstat(fd).st_mode == info.st_mode
                and os.fstat(fd).st_uid == info.st_uid, "record_directory_changed")
    finally:
        os.close(fd)


def _read(fd: int, name: str) -> bytes:
    info = os.stat(name, dir_fd=fd, follow_symlinks=False)
    require(info.st_uid == os.geteuid() and info.st_mode == stat.S_IFREG | 0o600
            and info.st_nlink == 1 and 0 < info.st_size <= MAX_RECORD, "unsafe_record")
    child = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=fd)
    try:
        before = darwin.version(info)
        require(darwin.version(os.fstat(child)) == before, "record_replaced")
        raw = os.read(child, info.st_size + 1)
        require(len(raw) == info.st_size and before == darwin.version(os.fstat(child))
                == darwin.version(os.stat(name, dir_fd=fd, follow_symlinks=False)),
                "record_changed")
        return raw
    finally:
        os.close(child)


def _write(fd: int, name: str, raw: bytes) -> None:
    require(0 < len(raw) <= MAX_RECORD, "record_length")
    child = os.open(name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
                    0o600, dir_fd=fd)
    try:
        created = os.fstat(child)
        require(os.write(child, raw) == len(raw), "short_record_write")
        os.fsync(child)
        os.fsync(fd)
        require(os.path.samestat(created, os.stat(name, dir_fd=fd, follow_symlinks=False))
                and _read(fd, name) == raw, "record_readback")
    finally:
        os.close(child)


@dataclass(frozen=True, repr=False)
class Journal:
    records: Path
    anchors: Path
    run: Inspection
    custody: Path

    @contextmanager
    def _open(self) -> Iterator[tuple[int, int]]:
        base = self.run.rehearsal_root()
        require(self.records == base / "records" and self.anchors == base / "anchors",
                "outside_rehearsal")
        try:
            with _directory(self.records) as records, _directory(self.anchors) as anchors:
                require(not os.path.samestat(os.fstat(records), os.fstat(anchors)),
                        "shared_record_directory")
                yield records, anchors
        except OSError:
            raise Rejected("record_io") from None

    def _history(self, records: int, anchors: int, head: Head | None,
                 pending: Phase | None = None) -> Observation | None:
        if head is not None:
            require(type(head) is Head, "invalid_head")
            head.validate()
        count = 0 if head is None else head.number
        # A newer pin, partial write or extra intent never authorizes fallback.
        before = (darwin.version(os.fstat(records)), darwin.version(os.fstat(anchors)))
        names, pins = set(os.listdir(records)), set(os.listdir(anchors))
        require(len(names) == count and len(pins) == count * 2 + int(pending is not None),
                "incomplete_or_stale_history")
        parent = None
        previous = None
        for number in range(1, count + 1):
            # A case-insensitive volume can open a renamed file by its old spelling.
            require(f"{number}.json" in names and f"{number}.pin" in pins
                    and f"{number}.intent" in pins, "record_names")
            raw = _read(records, f"{number}.json")
            digest = hashlib.sha256(raw).hexdigest()
            require(_read(anchors, f"{number}.pin") == digest.encode(), "record_pin")
            sample = _decode(raw, self.run, number, parent)
            require(sample.phase in NEXT[previous.phase if previous else None], "invalid_transition")
            require(_read(anchors, f"{number}.intent")
                    == _intent(self.run, number, parent, sample.phase), "intent_changed")
            parent, previous = digest, sample
        require(head is None or head.digest == parent, "latest_pin")
        if pending is not None:
            require(f"{count + 1}.intent" in pins and _read(anchors, f"{count + 1}.intent")
                    == _intent(self.run, count + 1, parent, pending), "intent_changed")
        require(before == (darwin.version(os.fstat(records)), darwin.version(os.fstat(anchors))),
                "history_changed")
        return previous

    def load(self, head: Head) -> Observation:
        """Check local consistency only. This does not establish freshness."""
        with self._open() as (records, anchors):
            sample = self._history(records, anchors, head)
            require(sample is not None, "missing_head")
            return sample

    def check_empty(self) -> None:
        with self._open() as (records, anchors):
            self._history(records, anchors, None)

    def locally_complete(self, head: Head | None, phase: Phase) -> bool:
        """Classify an interrupted handoff without returning a recoverable local Head."""
        number = head.number + 1 if head else 1
        parent = head.digest if head else None
        with self._open() as (records, anchors):
            name = f"{number}.pin"
            if name not in os.listdir(anchors):
                return False
            # Only diagnose a fully written chain. Never promote this unconfirmed value.
            raw = _read(records, f"{number}.json")
            sample = _decode(raw, self.run, number, parent)
            require(sample.phase is phase, "pending_phase")
            candidate = Head(number, hashlib.sha256(raw).hexdigest())
            require(self._history(records, anchors, candidate) == sample, "history_changed")
            return True

    def _append(self, head: Head | None, phase: Phase, issue: Callable[[], Observation]) -> Head:
        """No restart entry point for an unfinished transition, including a failed write."""
        with self._open() as (records, anchors):
            old = self._history(records, anchors, head)
            require(type(phase) is Phase and phase in NEXT[old.phase if old else None],
                    "invalid_transition")
            number = head.number + 1 if head else 1
            raw = _intent(self.run, number, head.digest if head else None, phase)
            _write(anchors, f"{number}.intent", raw)

        sample = issue()
        require(type(sample) is Observation and sample.phase is phase, "unexpected_phase")
        with self._open() as (records, anchors):
            self._history(records, anchors, head, phase)
            raw = _encode(self.run, number, head.digest if head else None, sample)
            latest = Head(number, hashlib.sha256(raw).hexdigest())
            _write(records, f"{number}.json", raw)
            _write(anchors, f"{number}.pin", latest.digest.encode())
            require(self._history(records, anchors, latest) == sample, "history_readback")
            return latest
