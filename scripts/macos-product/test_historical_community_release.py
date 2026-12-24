#!/usr/bin/env python3
"""External comparison with synthetic, unmounted A and B files only."""

from __future__ import annotations

import argparse
from dataclasses import replace
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import community_release as current
import historical_community_release as history
import product_manifest


def digest(raw: bytes) -> str:
    return hashlib.sha256(raw).hexdigest()


class HistoricalReleaseTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        metadata = product_manifest.ProductMetadata.load()
        self.a = replace(metadata, product_version="26.6.1", build_number="901")
        self.b = replace(metadata, product_version="26.6.2", build_number="902")
        self.inputs = self.release("A", self.a)
        self.record = json.loads(self.inputs["record"].read_bytes())

    def release(
        self, batch: str, metadata: product_manifest.ProductMetadata, *, padding: int = 0,
    ) -> dict:
        directory = self.root / batch
        directory.mkdir()
        carrier = directory / f"RadishLex-{metadata.product_version}-{metadata.build_number}.dmg"
        identity = directory / "ReleaseIdentity.json"
        evidence = directory / current.EVIDENCE_NAME
        carrier.write_bytes(b"synthetic carrier " + batch.encode() + bytes(padding))
        identity.write_bytes(b"synthetic identity " + batch.encode())
        with patch.object(product_manifest.ProductMetadata, "load", return_value=metadata):
            current.create(argparse.Namespace(carrier=carrier, identity=identity, output=evidence))
        # Freeze the reference separately, before any changes to the files being tested.
        record = self.root / f"{batch}.json"
        record.write_text(json.dumps({
            "batch_id": batch,
            "source_commit": batch.lower() * 40,
            "product_version": metadata.product_version,
            "build_number": metadata.build_number,
            "carrier_size": carrier.stat().st_size,
            "carrier_sha256": digest(carrier.read_bytes()),
            "release_identity_sha256": digest(identity.read_bytes()),
            "evidence_sha256": digest(evidence.read_bytes()),
        }), encoding="utf-8")
        return dict(carrier=carrier, identity=identity, evidence=evidence,
                    record=record, record_sha256=digest(record.read_bytes()))

    def pin_record(self, raw: bytes) -> None:
        self.inputs["record"].write_bytes(raw)
        self.inputs["record_sha256"] = digest(raw)

    def cli(self, **changes) -> subprocess.CompletedProcess[str]:
        args = [sys.executable, "-B", history.__file__]
        for key, value in (self.inputs | changes).items():
            if value is not None:
                args.extend(["--" + key.replace("_", "-"), str(value)])
        return subprocess.run(args, cwd=self.root, capture_output=True, text=True, timeout=10)

    def snapshot(self) -> dict[Path, bytes]:
        return {p: p.read_bytes() for p in self.root.rglob("*") if p.is_file()}

    def test_current_and_historical_checks_remain_distinct(self) -> None:
        other = self.release("B", self.b)
        before = self.snapshot()
        with patch.object(product_manifest.ProductMetadata, "load", return_value=self.b) as load:
            history.verify(**self.inputs)
            load.assert_not_called()
            current.verify(argparse.Namespace(**other))
            with self.assertRaisesRegex(current.CommunityReleaseError, "filename"):
                current.verify(argparse.Namespace(**self.inputs))
        result = self.cli()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("External files match only", result.stdout)
        self.assertIn("unverified", result.stdout)
        self.assertEqual(self.snapshot(), before)

    def test_entire_carrier_including_final_short_chunk_is_compared(self) -> None:
        files = self.release("D", self.a, padding=1024 * 1024)
        history.verify(**files)
        with files["carrier"].open("r+b") as stream:
            stream.seek(-1, 2)
            stream.write(b"x")
        with self.assertRaisesRegex(history.HistoricalReleaseError, "DMG digest"):
            history.verify(**files)

    def test_requires_independent_record_digest(self) -> None:
        for value in (None, "0" * 64, "g" * 64, "1" * 63):
            with self.subTest(value=value):
                result = self.cli(record_sha256=value)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(result.stdout, "")

    def test_whole_batch_replacement_fails_even_for_same_version(self) -> None:
        other = self.release("C", self.a)
        for key in ("carrier", "identity", "evidence"):
            self.inputs[key].write_bytes(other[key].read_bytes())
        with self.assertRaisesRegex(history.HistoricalReleaseError, "evidence digest mismatch"):
            history.verify(**self.inputs)
        self.inputs["record"].write_bytes(other["record"].read_bytes())
        with self.assertRaisesRegex(history.HistoricalReleaseError, "record digest mismatch"):
            history.verify(**self.inputs)

    def test_rejects_replaced_shell_mixed_files_and_mutated_identity(self) -> None:
        other = self.release("C", self.a)
        for key, reason in (("carrier", "DMG digest"), ("identity", "identity digest"),
                            ("evidence", "evidence digest")):
            with self.subTest(key=key):
                with self.assertRaisesRegex(history.HistoricalReleaseError, reason):
                    history.verify(**(self.inputs | {key: other[key]}))
        self.inputs["carrier"].write_bytes(b"truncated")
        with self.assertRaisesRegex(history.HistoricalReleaseError, "DMG size"):
            history.verify(**self.inputs)

    def test_rejects_other_version_and_renamed_files(self) -> None:
        other = self.release("B", self.b)
        with self.assertRaisesRegex(history.HistoricalReleaseError, "DMG filename"):
            history.verify(**(self.inputs | {"carrier": other["carrier"]}))
        for key in ("carrier", "evidence", "identity"):
            with self.subTest(key=key):
                renamed = self.root / key
                renamed.write_bytes(self.inputs[key].read_bytes())
                with self.assertRaisesRegex(history.HistoricalReleaseError, "filename"):
                    history.verify(**(self.inputs | {key: renamed}))

    def test_missing_or_interrupted_publication_never_fills_gaps(self) -> None:
        for key, label in (("record", "release record"), ("evidence", "community evidence"),
                           ("identity", "release identity"), ("carrier", "community DMG")):
            with self.subTest(key=key):
                path = self.inputs[key]
                original = path.read_bytes()
                path.unlink()
                before = self.snapshot()
                result = self.cli()
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(result.stdout, "")
                self.assertIn(f"{label}: open failed", result.stderr)
                self.assertNotIn(str(self.root), result.stderr)
                self.assertEqual(self.snapshot(), before)
                path.write_bytes(original)

    def test_read_error_reports_stage_and_leaves_every_input_intact(self) -> None:
        before = self.snapshot()
        error = OSError(5, "read failed", str(self.inputs["identity"]))
        with patch.object(history, "_digest", side_effect=error):
            with self.assertRaises(history.HistoricalReleaseError) as raised:
                history.verify(**self.inputs)
        self.assertEqual(str(raised.exception), "release identity: read failed (errno 5)")
        self.assertEqual(self.snapshot(), before)

    def test_only_dmg_and_original_record_cannot_recreate_evidence(self) -> None:
        self.inputs["identity"].unlink()
        self.inputs["evidence"].unlink()
        before = self.snapshot()
        result = self.cli()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("community evidence: open failed", result.stderr)
        self.assertEqual(self.snapshot(), before)

    def test_rejects_noncanonical_evidence_even_if_its_digest_is_pinned(self) -> None:
        raw = self.inputs["evidence"].read_bytes()
        obj = json.loads(raw)
        for changed in (
            raw.rstrip(), b'{"format_version": 1,' + raw[1:],
            current.encoded(dict(obj, extra=True)), current.encoded(dict(obj, apple_notarized=True)),
            current.encoded(dict(obj, build_number=self.b.build_number)),
            current.encoded(dict(obj, product_id="different-product")),
            current.encoded(dict(obj, distribution_identity="different-mode")),
            current.encoded(dict(obj, carrier_sha256="1" * 64)),
        ):
            with self.subTest(digest=digest(changed)):
                self.inputs["evidence"].write_bytes(changed)
                self.pin_record(json.dumps(dict(self.record, evidence_sha256=digest(changed))).encode())
                with self.assertRaisesRegex(history.HistoricalReleaseError, "canonical"):
                    history.verify(**self.inputs)

    def test_incomplete_malformed_and_duplicate_record_fields(self) -> None:
        raw = self.inputs["record"].read_bytes()
        for malformed in (b"[]", b"{}", b"\xff", b'{"batch_id":"A",' + raw[1:],
                          b" " * (history.MAX_JSON_BYTES + 1)):
            with self.subTest(digest=digest(malformed)):
                self.pin_record(malformed)
                with self.assertRaises(history.HistoricalReleaseError):
                    history.verify(**self.inputs)
        for key, value in (
            ("source_commit", "abc"), ("source_commit", "0" * 40),
            ("product_version", "26.13.1"),
            ("build_number", "0901"), ("build_number", 901), ("batch_id", ""),
            ("carrier_size", True), ("carrier_size", -1), ("carrier_sha256", "z" * 64),
            ("unexpected", "extra"),
        ):
            with self.subTest(key=key, value=value):
                self.pin_record(json.dumps(dict(self.record, **{key: value})).encode())
                with self.assertRaisesRegex(history.HistoricalReleaseError, "release record"):
                    history.verify(**self.inputs)

    def test_oversized_evidence_is_rejected_before_comparison(self) -> None:
        self.inputs["evidence"].write_bytes(b" " * (history.MAX_JSON_BYTES + 1))
        with self.assertRaisesRegex(history.HistoricalReleaseError, "community evidence: exceeds"):
            history.verify(**self.inputs)

    def test_links_and_nonphysical_paths_are_rejected(self) -> None:
        carrier = self.inputs["carrier"]
        linked = self.root / "alias"
        linked.symlink_to(carrier.parent, target_is_directory=True)
        for path in (Path(carrier.name), linked / carrier.name,
                     carrier.parent / ".." / "A" / carrier.name):
            with self.subTest(path=path):
                with self.assertRaises(history.HistoricalReleaseError):
                    history.verify(**(self.inputs | {"carrier": path}))
        alias = self.root / "link"
        alias.hardlink_to(carrier)
        with self.assertRaisesRegex(history.HistoricalReleaseError, "single-link"):
            history.verify(**self.inputs)
        alias.unlink()
        carrier.rename(alias)
        carrier.symlink_to(alias)
        with self.assertRaisesRegex(history.HistoricalReleaseError, "single-link"):
            history.verify(**self.inputs)

    def test_same_bytes_replaced_after_read_are_rejected(self) -> None:
        original_digest = history._digest

        def replace_after_read(fd: int, size: int) -> str:
            result = original_digest(fd, size)
            if size == self.record["carrier_size"]:
                original = self.inputs["evidence"]
                replacement = self.root / "replacement"
                replacement.write_bytes(original.read_bytes())
                replacement.replace(original)
            return result

        with patch.object(history, "_digest", side_effect=replace_after_read):
            with self.assertRaisesRegex(history.HistoricalReleaseError, "evidence: file changed"):
                history.verify(**self.inputs)


if __name__ == "__main__":
    unittest.main()
