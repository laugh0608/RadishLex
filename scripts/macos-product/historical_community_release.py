#!/usr/bin/env python3
"""Compare unmounted community release files against an independently pinned record.

This tool does not produce records, inspect a mounted Installer, or authorize use.
"""

from __future__ import annotations

import argparse
from contextlib import ExitStack, contextmanager
from dataclasses import dataclass, fields
import hashlib
import json
import os
from pathlib import Path
import re
import stat
from typing import Iterator

import community_release
import product_manifest


MAX_JSON_BYTES = 16 * 1024
SHA256 = re.compile(r"[0-9a-f]{64}")


class HistoricalReleaseError(ValueError):
    pass


@dataclass(frozen=True)
class ReleaseRecord:
    """Local custody facts. Neither the batch nor the commit exists in v1 evidence."""

    batch_id: str
    source_commit: str
    product_version: str
    build_number: str
    carrier_size: int
    carrier_sha256: str
    release_identity_sha256: str
    evidence_sha256: str

    @property
    def carrier_name(self) -> str:
        return f"RadishLex-{self.product_version}-{self.build_number}.dmg"

    def expected_evidence(self) -> bytes:
        # Pin the v1 wire image independently of the current checkout's product.json.
        return community_release.encoded({
            "format_version": 1,
            "distribution_identity": "community-adhoc-v1",
            "product_id": "radishlex-macos",
            "product_version": self.product_version,
            "build_number": self.build_number,
            "carrier_file": self.carrier_name,
            "carrier_size": self.carrier_size,
            "carrier_sha256": self.carrier_sha256,
            "release_identity_sha256": self.release_identity_sha256,
            "apple_notarized": False,
        })


def _unique_fields(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise HistoricalReleaseError("duplicate release record field")
        result[key] = value
    return result


def _parse_record(raw: bytes, trusted_sha256: str) -> ReleaseRecord:
    if hashlib.sha256(raw).hexdigest() != trusted_sha256:
        raise HistoricalReleaseError("independent release record digest mismatch")
    try:
        data = json.loads(raw.decode("utf-8"), object_pairs_hook=_unique_fields)
    except (ValueError, RecursionError) as error:
        raise HistoricalReleaseError("invalid release record JSON") from error
    if not isinstance(data, dict) or set(data) != {f.name for f in fields(ReleaseRecord)}:
        raise HistoricalReleaseError("unexpected release record fields")
    if any(not isinstance(value, str) for key, value in data.items() if key != "carrier_size"):
        raise HistoricalReleaseError("invalid release record field type")
    record = ReleaseRecord(**data)
    if (
        not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}", record.batch_id)
        or not re.fullmatch(r"[0-9a-f]{40}", record.source_commit)
        or record.source_commit == "0" * 40
        or not product_manifest.CALVER_PATTERN.fullmatch(record.product_version)
        or not re.fullmatch(r"[1-9][0-9]*", record.build_number)
        or type(record.carrier_size) is not int
        or record.carrier_size <= 0
        or not SHA256.fullmatch(record.carrier_sha256)
        or not SHA256.fullmatch(record.release_identity_sha256)
        or not SHA256.fullmatch(record.evidence_sha256)
    ):
        raise HistoricalReleaseError("invalid release record value")
    return record


def _identity(info: os.stat_result) -> tuple[int, ...]:
    return (
        info.st_dev, info.st_ino, info.st_mode, info.st_nlink, info.st_uid,
        info.st_gid, info.st_size, info.st_mtime_ns, info.st_ctime_ns,
    )


@contextmanager
def _parent(path: Path) -> Iterator[int]:
    """Walk every directory without following links, including on the final recheck."""
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    with ExitStack() as stack:
        parent = os.open("/", flags)
        stack.callback(os.close, parent)
        for part in path.parts[1:-1]:
            parent = os.open(part, flags, dir_fd=parent)
            stack.callback(os.close, parent)
        yield parent


@contextmanager
def _file_errors(label: str, stage: str) -> Iterator[None]:
    """Report the failing item and operation without exposing local paths."""
    try:
        yield
    except OSError as error:
        raise HistoricalReleaseError(f"{label}: {stage} failed (errno {error.errno})") from error


@contextmanager
def _open_input(path: Path, label: str) -> Iterator[tuple[int, int]]:
    if path.anchor != "/" or ".." in path.parts or not path.name:
        raise HistoricalReleaseError(f"{label}: expected an absolute physical path")
    with ExitStack() as files:
        with _file_errors(label, "open"), _parent(path) as parent:
            info = os.stat(path.name, dir_fd=parent, follow_symlinks=False)
            if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or info.st_size <= 0:
                raise HistoricalReleaseError(f"{label}: expected a nonempty single-link file")
            fd = os.open(path.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent)
            files.callback(os.close, fd)
            before = _identity(info)
            if _identity(os.fstat(fd)) != before:
                raise HistoricalReleaseError(f"{label}: file changed on open")
        yield fd, info.st_size
        with _file_errors(label, "recheck"), _parent(path) as parent:
            current = os.stat(path.name, dir_fd=parent, follow_symlinks=False)
            if _identity(os.fstat(fd)) != before or _identity(current) != before:
                raise HistoricalReleaseError(f"{label}: file changed during verification")


def _read_json_bytes(label: str, fd: int, size: int) -> bytes:
    if size > MAX_JSON_BYTES:
        raise HistoricalReleaseError(f"{label}: exceeds size limit")
    raw = os.read(fd, size + 1)
    if len(raw) != size:
        raise HistoricalReleaseError(f"{label}: length changed")
    return raw


def _digest(fd: int, size: int) -> str:
    digest = hashlib.sha256()
    remaining = size
    while remaining:
        chunk = os.read(fd, min(remaining, 1024 * 1024))
        if not chunk:
            raise HistoricalReleaseError("unexpected end of release file")
        digest.update(chunk)
        remaining -= len(chunk)
    if os.read(fd, 1):
        raise HistoricalReleaseError("release file grew during verification")
    return digest.hexdigest()


def verify(*, record: Path, record_sha256: str, evidence: Path, carrier: Path, identity: Path) -> ReleaseRecord:
    if not SHA256.fullmatch(record_sha256):
        raise HistoricalReleaseError("expected an independent SHA-256 for the release record")
    if evidence.name != community_release.EVIDENCE_NAME or identity.name != "ReleaseIdentity.json":
        raise HistoricalReleaseError("historical evidence or identity filename changed")
    # Keep all four inputs open until the entire comparison is complete.
    with ExitStack() as stack:
        pinned = stack.enter_context(_open_input(record, "release record"))
        with _file_errors("release record", "read"):
            release = _parse_record(_read_json_bytes("release record", *pinned), record_sha256)
        if carrier.name != release.carrier_name:
            raise HistoricalReleaseError("DMG filename differs from historical release")
        original = stack.enter_context(_open_input(evidence, "community evidence"))
        with _file_errors("community evidence", "read"):
            raw = _read_json_bytes("community evidence", *original)
        if hashlib.sha256(raw).hexdigest() != release.evidence_sha256:
            raise HistoricalReleaseError("historical evidence digest mismatch")
        if raw != release.expected_evidence():
            raise HistoricalReleaseError("evidence differs from canonical historical v1 fields")
        identity_file = stack.enter_context(_open_input(identity, "release identity"))
        dmg = stack.enter_context(_open_input(carrier, "community DMG"))
        if dmg[1] != release.carrier_size:
            raise HistoricalReleaseError("historical DMG size mismatch")
        with _file_errors("release identity", "read"):
            if _digest(*identity_file) != release.release_identity_sha256:
                raise HistoricalReleaseError("historical release identity digest mismatch")
        with _file_errors("community DMG", "read"):
            if _digest(*dmg) != release.carrier_sha256:
                raise HistoricalReleaseError("historical DMG digest mismatch")
    return release


def add_arguments(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--record", type=Path, required=True, help="original local release record")
    parser.add_argument("--record-sha256", required=True, help="trusted digest kept separately")
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--carrier", type=Path, required=True)
    parser.add_argument("--identity", type=Path, required=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    add_arguments(parser)
    try:
        verify(**vars(parser.parse_args()))
    except HistoricalReleaseError as error:
        raise SystemExit(str(error)) from error
    except OSError as error:
        raise SystemExit(f"historical release file access failed (errno {error.errno})") from error
    print("External files match only. DMG contents, signatures and installation eligibility are unverified.")


if __name__ == "__main__":
    main()
