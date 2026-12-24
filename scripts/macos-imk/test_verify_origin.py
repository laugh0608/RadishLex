#!/usr/bin/env python3
"""Storage and observation contracts, independent of any installed input method."""
from __future__ import annotations

import contextlib
import hashlib
import io
import json
import os
import plistlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import verify_origin as origin


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


class InventoryTests(unittest.TestCase):
    def setUp(self) -> None:
        (origin.ROOT / "target").mkdir(exist_ok=True)
        tmp = tempfile.TemporaryDirectory(prefix="imk-origin-test.", dir=origin.ROOT / "target")
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.meta = origin.ProductMetadata.load()
        # No .app suffix, usable executable, or interaction with Launch Services.
        self.path = Path("Library/Input Methods/fixture")
        self.contents = self.root / self.path / "Contents"
        self.info = {
            "CFBundleIdentifier": origin.IDENTIFIER,
            "CFBundleExecutable": "RadishLex",
            "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": self.meta.product_version,
            "CFBundleVersion": self.meta.build_number,
            "InputMethodConnectionName": origin.IDENTIFIER + "_Connection",
            "RadishLexRimeSchema": "radishlex_pinyin",
            "ComponentInputModeDict": {
                "tsInputModeListKey": {origin.MODE: {}},
                "tsVisibleInputModeOrderedArrayKey": [origin.MODE],
            },
        }
        self.entries = {}
        for name in sorted(origin.REQUIRED):
            file = self.contents / name
            file.parent.mkdir(parents=True, exist_ok=True)
            data = plistlib.dumps(self.info) if name == "Info.plist" else name.encode("ascii")
            file.write_bytes(data)
            file.chmod(0o700 if name == "MacOS/RadishLex" else 0o600)
            self.entries[name] = digest(data)
        self.raw = "".join(f"{sha}  {name}\n" for name, sha in self.entries.items()).encode()
        self.manifest = self.root / "target" / "files.sha256"
        self.manifest.parent.mkdir()
        self.manifest.write_bytes(self.raw)
        self.params = ["--manifest", "target/files.sha256", "--manifest-sha256",
                       digest(self.raw), "--cdhash", "1" * 40]

    def inventory(self):
        return origin.inventory_bundle(self.root, self.path, self.entries, self.meta)

    def test_manifest_requires_exact_pin_paths_and_fields(self):
        self.assertEqual(origin.parse_manifest(self.raw, digest(self.raw)), self.entries)
        with self.assertRaisesRegex(origin.Rejected, "manifest_digest"):
            origin.parse_manifest(self.raw, "0" * 64)
        for name in ("", "/file", "../file", "a//b", "a/./b", "a\\b", "a\x00b",
                     "Info.plist", "MacOS", "Info.plist/suffix"):
            data = self.raw + ("a" * 64 + "  " + name + "\n").encode()
            with self.subTest(name=name), self.assertRaises(origin.Rejected):
                origin.parse_manifest(data, digest(data))
        for raw in [self.raw[:-1], self.raw.split(b"\n", 1)[1], b"oops\n" + self.raw]:
            with self.assertRaises(origin.Rejected):
                origin.parse_manifest(raw, digest(raw))
        for path in ("target", "/outside", "target/../archive", "apps/candidate"):
            with self.assertRaises(origin.Rejected):
                origin.target_path(path)

    def test_metadata_rejects_other_build_mode_and_schema(self):
        for key, value in {
            "CFBundleIdentifier": "invalid.example",
            "CFBundleVersion": "0",
            "CFBundleExecutable": "../RadishLex",
            "CFBundleShortVersionString": "0.0.1",
            "RadishLexRimeSchema": "pinyin_simp",
            "InputMethodConnectionName": "other",
            "ComponentInputModeDict": {"tsInputModeListKey": {origin.MODE: {}}},
        }.items():
            with self.subTest(key=key), self.assertRaises(origin.Rejected):
                origin.check_info(plistlib.dumps({**self.info, key: value}), self.meta)
        with self.assertRaises(origin.Rejected):
            origin.check_info(b"<?xml version='1.0'?><plist>", self.meta)

    def test_extra_missing_and_modified_nodes(self):
        self.assertEqual(self.inventory(), self.inventory())
        extra = self.contents.parent / "extra"
        extra.mkdir()
        with self.assertRaisesRegex(origin.Rejected, "extra_directory"):
            self.inventory()
        extra.rmdir()
        extra.write_bytes(b"")
        with self.assertRaisesRegex(origin.Rejected, "extra_file"):
            self.inventory()
        extra.unlink()
        file = self.contents / "MacOS/RadishLex"
        file.write_bytes(b"corrupt")
        with self.assertRaisesRegex(origin.Rejected, "file_digest"):
            self.inventory()
        file.unlink()
        with self.assertRaisesRegex(origin.Rejected, "missing_entry"):
            self.inventory()

    def test_rejects_aliases_even_when_content_matches(self):
        file = self.contents / "Info.plist"
        other = self.root / "fixture.plist"
        file.rename(other)
        file.symlink_to(other)
        with self.assertRaisesRegex(origin.Rejected, "unsafe_file"):
            self.inventory()
        file.unlink()
        os.link(other, file)
        with self.assertRaisesRegex(origin.Rejected, "unsafe_file"):
            self.inventory()
        file.unlink()
        other.rename(file)
        top = self.root / "Library"
        top.rename(self.root / "other")
        top.symlink_to(self.root / "other", target_is_directory=True)
        with self.assertRaises(OSError):
            self.inventory()

    def test_permissions_and_executable(self):
        file = self.contents / "MacOS/RadishLex"
        file.chmod(0o600)
        with self.assertRaisesRegex(origin.Rejected, "not_executable"):
            self.inventory()
        file.chmod(0o775)
        with self.assertRaisesRegex(origin.Rejected, "unsafe_owner_or_mode"):
            self.inventory()
        file.chmod(0o700)
        self.contents.chmod(0o777)
        with self.assertRaisesRegex(origin.Rejected, "unsafe_owner_or_mode"):
            self.inventory()

    def test_invalid_reference_cannot_query_the_session(self):
        with patch.object(origin, "ROOT", self.root), \
                patch.object(origin, "console_home", side_effect=AssertionError):
            with self.assertRaisesRegex(origin.Rejected, "invalid_session"):
                self.verify("--after", "bogus")
            self.manifest.write_bytes(b"replaced")
            with self.assertRaisesRegex(origin.Rejected, "manifest_digest"):
                self.verify("--before")
            self.manifest.unlink()
            self.manifest.symlink_to(self.contents / "Info.plist")
            with self.assertRaisesRegex(origin.Rejected, "unsafe_file"):
                self.verify("--before")

    def test_candidate_cannot_be_passed_as_a_live_app(self):
        for argv in [
            ["--before", "--candidate", "target/fixture"],
            ["--after", "x", "--before"],
            ["--before", "--pid", "5"],
            ["--candidate", "target/test", "--manifest", "bad"],
            ["--before", "--home", "/other"],
            ["--before", "--before"],
            ["--cand", "target/file"],
        ]:
            with self.subTest(argv=argv), self.assertRaisesRegex(origin.Rejected, "arguments"):
                origin.arguments(self.params + argv)
        with patch.object(origin, "ROOT", self.root), patch.object(origin, "read_native") as native:
            with self.assertRaisesRegex(origin.Rejected, "bundle_name"):
                self.verify("--candidate", "target/other")
            native.assert_not_called()

    def verify(self, *mode):
        return origin.verify(origin.arguments([*mode, *self.params]), Path("unused"), self.meta)

    def test_candidate_has_no_session_or_real_state_lookup(self):
        candidate = self.root / "target/fixture"
        (self.root / self.path).rename(candidate)
        with patch.multiple(origin, ROOT=self.root, BUNDLE="fixture"), \
                patch.object(origin, "only_process", side_effect=AssertionError), \
                patch.object(origin, "console_home", side_effect=AssertionError), \
                patch.object(origin, "read_native", return_value=b"static\n") as native:
            self.assertEqual(self.verify("--candidate", "target/fixture"), "candidate=verified live=not_checked")
            self.assertIsNone(native.call_args.args[-1])

    def test_live_brackets_process_source_and_file_identity(self):
        with patch.multiple(origin, ROOT=self.root, BUNDLE="fixture"), \
                patch.object(origin, "console_home", return_value=self.root), \
                patch.object(origin, "only_process", return_value=3131) as process, \
                patch.object(origin, "read_native", return_value=b"live 10 20 40\n") as observe:
            before = self.verify("--before")
            token = before.split("session=")[1]
            self.assertRegex(token, "^[0-9a-f]{64}$")
            self.assertEqual(self.verify("--after", token), "origin=matched phase=after same_session=1")
            for change in (b"live 10 21 40\n", b"live 10 20 41\n"):
                observe.return_value = change
                with self.assertRaisesRegex(origin.Rejected, "session_changed"):
                    self.verify("--after", token)
            observe.return_value = b"live 10 20 40\n"
            process.side_effect = [3131, 3132]
            with self.assertRaisesRegex(origin.Rejected, "process_changed"):
                self.verify("--before")
            process.side_effect = None
            observe.side_effect = [b"live 10 20 40\n", origin.Rejected("input_source")]
            with self.assertRaisesRegex(origin.Rejected, "input_source"):
                self.verify("--before")
            observe.side_effect = None
            f = self.contents / "Info.plist"
            replacement = self.root / "new"
            replacement.write_bytes(f.read_bytes())
            replacement.chmod(0o600)
            replacement.replace(f)
            with self.assertRaisesRegex(origin.Rejected, "session_changed"):
                self.verify("--after", token)

    def test_community_live_mode_needs_an_explicit_independent_product_pin(self):
        self.assertEqual(origin.arguments(self.params + ["--before"]).signature_mode,
                         origin.DEVELOPMENT)
        for extra in (
            ["--signature-mode", origin.COMMUNITY],
            ["--signature-mode", origin.COMMUNITY, "--product-manifest-sha256", "bad"],
            ["--product-manifest-sha256", "a" * 64],
            ["--signature-mode", "any"],
            ["--signature-mode", origin.DEVELOPMENT, "--signature-mode", origin.COMMUNITY],
        ):
            with self.subTest(extra=extra), self.assertRaises(origin.Rejected):
                origin.arguments(self.params + ["--before"] + extra)

    def test_community_brackets_live_sample_and_binds_the_same_receipt(self):
        mode = ["--signature-mode", origin.COMMUNITY, "--product-manifest-sha256", "a" * 64]
        with patch.multiple(origin, ROOT=self.root, BUNDLE="fixture"), \
                patch.object(origin, "console_home", return_value=self.root), \
                patch.object(origin, "only_process", return_value=3131), \
                patch.object(origin, "build_managed_reader", return_value=Path("synthetic")), \
                patch.object(origin, "managed_receipt", return_value="b" * 64) as installed, \
                patch.object(origin, "read_native", return_value=b"live 10 20 40\n") as native:
            before = self.verify("--before", *mode)
            self.assertEqual(installed.call_count, 2)
            self.assertEqual(native.call_args.args[-1], origin.COMMUNITY)
            token = before.split("session=")[1]
            self.assertEqual(self.verify("--after", token, *mode),
                             "origin=matched phase=after same_session=1")
            with self.assertRaisesRegex(origin.Rejected, "session_changed"):
                self.verify("--after", token)
            installed.return_value = "c" * 64
            with self.assertRaisesRegex(origin.Rejected, "session_changed"):
                self.verify("--after", token, *mode)
            installed.side_effect = ["a" * 64, "b" * 64]
            with self.assertRaisesRegex(origin.Rejected, "managed_installation_changed"):
                self.verify("--before", *mode)

    def test_community_static_does_not_read_managed_receipt_or_fallback(self):
        candidate = self.root / "target/fixture"
        (self.root / self.path).rename(candidate)
        with patch.multiple(origin, ROOT=self.root, BUNDLE="fixture"), \
                patch.object(origin, "build_managed_reader", side_effect=AssertionError), \
                patch.object(origin, "console_home", side_effect=AssertionError), \
                patch.object(origin, "read_native", side_effect=origin.Rejected("signature")) as native:
            with self.assertRaisesRegex(origin.Rejected, "signature"):
                self.verify("--candidate", "target/fixture", "--signature-mode", origin.COMMUNITY)
            self.assertEqual(native.call_count, 1)
            self.assertEqual(native.call_args.args[-1], origin.COMMUNITY)

    def test_disk_change_during_sampling(self):
        def replace(*_):
            f = self.contents / "Info.plist"
            f.chmod(0o400)
            return b"live 1 2 3\n"

        with patch.multiple(origin, ROOT=self.root, BUNDLE="fixture"), \
                patch.object(origin, "console_home", return_value=self.root), \
                patch.object(origin, "only_process", return_value=3131), \
                patch.object(origin, "read_native", side_effect=replace):
            with self.assertRaisesRegex(origin.Rejected, "bundle_changed"):
                self.verify("--before")

    def test_console_change_stops_the_sample(self):
        with patch.multiple(origin, ROOT=self.root, BUNDLE="fixture"), \
                patch.object(origin, "console_home", side_effect=[self.root, self.root / "other"]), \
                patch.object(origin, "only_process", return_value=3131), \
                patch.object(origin, "read_native", return_value=b"live 1 2 3\n"):
            with self.assertRaisesRegex(origin.Rejected, "console_user"):
                self.verify("--before")


class ProcessTests(unittest.TestCase):
    def test_community_reader_requires_the_current_build_output(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(origin, "ROOT", Path(tmp).resolve()):
            binary = origin.ROOT / "target/debug/examples/community_origin"
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b"synthetic")
            binary.chmod(0o700)
            def artifact(path):
                return json.dumps({
                    "reason": "compiler-artifact", "executable": str(path),
                    "target": {"name": binary.name, "kind": ["example"]},
                }).encode() + b"\n"
            expected = artifact(binary)
            with patch.object(subprocess, "run") as build:
                build.return_value = subprocess.CompletedProcess([], 0, expected, b"")
                self.assertEqual(origin.build_managed_reader(), binary)
                self.assertIn("--message-format=json", build.call_args.args[0])
                for output in (b"", artifact(binary.parent / "cross" / binary.name), expected * 2):
                    build.return_value = subprocess.CompletedProcess([], 0, output, b"")
                    with self.assertRaisesRegex(origin.Rejected, "managed_reader"):
                        origin.build_managed_reader()

    def test_process_count_and_unavailable(self):
        for code, output, stderr, want in [
            (1, b"", b"", "no_process"),
            (1, b"", b"restricted", "process_query"),
            (2, b"", b"", "process_query"),
            (0, b"3\n4\n", b"", "ambiguous_process"),
            (0, b"unknown\n", b"", "process_query"),
        ]:
            answer = subprocess.CompletedProcess([], code, output, stderr)
            with patch.object(subprocess, "run", return_value=answer), \
                    self.assertRaisesRegex(origin.Rejected, want):
                origin.only_process()
        with patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], 0, b"42\n", b"")):
            self.assertEqual(origin.only_process(), 42)

    def test_native_result_cannot_upgrade_static_to_live(self):
        for code, data in [(0, b"static\n"), (0, b""), (0, b"live 1 2 3\nextra\n"),
                           (10, b""), (11, b""), (12, b""), (13, b""), (14, b""), (15, b"")]:
            with patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], code, data, b"")), \
                    self.assertRaises(origin.Rejected):
                origin.read_native(Path("dummy"), Path("app"), "a" * 40, 42)

    def test_community_reader_rejects_errors_noise_and_incomplete_evidence(self):
        for rc, output, diagnostic in [(1, b"a" * 64 + b"\n", b""), (0, b"", b""),
                                       (0, b"a" * 64 + b"\n", b"warning"),
                                       (0, b"a" * 64 + b"\nextra", b"")]:
            result = subprocess.CompletedProcess([], rc, output, diagnostic)
            with patch.object(subprocess, "run", return_value=result), self.assertRaises(origin.Rejected):
                origin.managed_receipt(Path("unused"), Path("fixture"), "a" * 64)

    def test_error_does_not_print_arguments(self):
        stream = io.StringIO()
        with contextlib.redirect_stderr(stream):
            self.assertNotEqual(origin.main(["--unknown", "synthetic-marker"]), 0)
        self.assertEqual(stream.getvalue(), "origin=unverified reason=arguments\n")


@unittest.skipUnless(sys.platform == "darwin", "requires macOS code signing services")
class NativeTests(unittest.TestCase):
    def test_production_build_and_synthetic_processes(self):
        target = origin.ROOT / "target"
        target.mkdir(exist_ok=True)
        platform = origin.ROOT / "platforms/macos-imk"
        with tempfile.TemporaryDirectory(prefix="imk-origin-contract.", dir=target) as tmp:
            work = Path(tmp)
            reader = work / "reader"
            origin.compile_reader(reader)
            self.assertEqual(subprocess.run([reader]).returncode, 2)
            probe = work / "contract"
            subprocess.run([
                "xcrun", "--sdk", "macosx", "clang", "-fobjc-arc", "-fno-modules",
                "-mmacosx-version-min=13.0", "-Wall", "-Wextra", "-Werror",
                platform / "Tools/imk_origin.m", platform / "Tests/imk_origin_contract.m",
                "-framework", "Foundation", "-framework", "Carbon", "-framework", "Security",
                "-o", probe,
            ], check=True, timeout=45, env={**os.environ, "TMPDIR": tmp})
            subprocess.run(["codesign", "--force", "--sign", "-", "--timestamp=none",
                            "--identifier", origin.IDENTIFIER, probe],
                           check=True, timeout=20)
            shutil.copyfile(probe, probe.with_suffix(".twin"))
            probe.with_suffix(".twin").chmod(0o700)
            subprocess.run([probe], check=True, timeout=25)


if __name__ == "__main__":
    unittest.main()
