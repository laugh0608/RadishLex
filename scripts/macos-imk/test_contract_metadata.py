#!/usr/bin/env python3
"""Test IMK contract isolation without creating or launching an application."""
from __future__ import annotations

import os
import plistlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import contract_metadata as contract
import product_manifest
import verify_origin


class ContractIdentityTests(unittest.TestCase):
    def setUp(self) -> None:
        target = contract.ROOT / "target"
        target.mkdir(exist_ok=True)
        work = tempfile.TemporaryDirectory(prefix="imk-metadata.", dir=target)
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.contents = self.root / "fixture/Contents"
        (self.contents / "Resources").mkdir(parents=True)
        self.product = product_manifest.ProductMetadata.load()
        self.template = (contract.RESOURCES / "Info.plist.in").read_bytes()

    def test_only_contract_identity_is_written(self) -> None:
        contract.write_metadata(self.contents)
        data = (self.contents / "Info.plist").read_bytes()
        info = plistlib.loads(data)
        self.assertNotIn(self.product.input_method_bundle_id.encode(), data)
        self.assertEqual(info["CFBundleIdentifier"], "org.radishlex.contract.imk")
        self.assertEqual(info["InputMethodConnectionName"], "org.radishlex.contract.imk_Connection")
        self.assertEqual(info["CFBundleExecutable"], "RadishLexIMKContract")
        self.assertEqual(info["CFBundleName"], "RadishLexIMKContract")
        self.assertEqual(info["CFBundleVersion"], self.product.build_number)
        self.assertEqual(info["CFBundleShortVersionString"], self.product.product_version)
        self.assertEqual(info["RadishLexRimeSchema"], "contract.demo")
        self.assertFalse(info["RadishLexRimeDeployOnStart"])
        mode = "org.radishlex.contract.imk.Pinyin"
        modes = info["ComponentInputModeDict"]
        self.assertEqual(modes["tsVisibleInputModeOrderedArrayKey"], [mode])
        self.assertEqual(list(modes["tsInputModeListKey"]), [mode])
        self.assertEqual(modes["tsInputModeListKey"][mode]["TISInputSourceID"], mode)
        for language in ("zh-Hans", "en"):
            resource = self.contents / "Resources" / f"{language}.lproj"
            labels = (resource / "InfoPlist.strings").read_text(encoding="utf-8")
            self.assertIn('"org.radishlex.contract.imk" = ', labels)
            self.assertIn(f'"{mode}" = ', labels)
            self.assertNotIn(self.product.input_method_bundle_id, labels)
            self.assertEqual(
                (resource / "Localizable.strings").read_bytes(),
                (contract.RESOURCES / resource.name / "Localizable.strings").read_bytes(),
            )

    def test_product_assembly_and_origin_check_reject_contract_metadata(self) -> None:
        contract.write_metadata(self.contents)
        with self.assertRaisesRegex(product_manifest.ProductManifestError, "CFBundleIdentifier"):
            product_manifest.validate_bundle_info(
                self.contents.parent, self.product.input_method_bundle_id, self.product, "InputMethod"
            )
        with self.assertRaisesRegex(verify_origin.Rejected, "bundle_metadata"):
            verify_origin.check_info((self.contents / "Info.plist").read_bytes(), self.product)

    def test_native_template_still_qualifies_for_origin_metadata_check(self) -> None:
        data = self.template.replace(b"__RADISHLEX_RIME_SCHEMA__", b"radishlex_pinyin")
        data = data.replace(b"__RADISHLEX_PRODUCT_VERSION__", self.product.product_version.encode())
        data = data.replace(b"__RADISHLEX_PRODUCT_BUILD__", self.product.build_number.encode())
        verify_origin.check_info(data, self.product)
        self.assertNotIn(b"org.radishlex.contract.imk", data)
        self.assertNotIn(b"RadishLexIMKContract", data)

    @unittest.skipUnless(sys.platform == "darwin", "requires plutil")
    def test_localized_mode_names_belong_to_their_own_bundle(self) -> None:
        contract.write_metadata(self.contents)
        for language, native, demo in (
            ("zh-Hans", "萝卜词核拼音", "萝卜词核拼音合同验证"),
            ("en", "RadishLex Pinyin", "RadishLex Pinyin Contract"),
        ):
            for directory, identifier, label in (
                (contract.RESOURCES, self.product.input_method_bundle_id, native),
                (self.contents / "Resources", "org.radishlex.contract.imk", demo),
            ):
                source = directory / f"{language}.lproj/InfoPlist.strings"
                data = subprocess.check_output(
                    ["plutil", "-convert", "xml1", "-o", "-", source], timeout=5
                )
                labels = plistlib.loads(data)
                self.assertEqual(labels[identifier + ".Pinyin"], label)
                self.assertEqual(labels[identifier], labels["CFBundleDisplayName"])
                self.assertEqual(set(labels), {
                    "CFBundleName", "CFBundleDisplayName", identifier, identifier + ".Pinyin"
                })

    def test_refuses_identity_drift_instead_of_masking_it(self) -> None:
        for key in ("CFBundleIdentifier", "CFBundleExecutable", "InputMethodConnectionName"):
            info = plistlib.loads(self.template)
            info[key] = "other"
            with self.subTest(key=key), self.assertRaises(ValueError):
                contract.render_info(plistlib.dumps(info), self.product)
        for case in ("extra_mode", "source", "order", "leak"):
            info = plistlib.loads(self.template)
            modes = info["ComponentInputModeDict"]
            entries = modes["tsInputModeListKey"]
            if case == "extra_mode":
                entries["extra"] = {}
            elif case == "source":
                entries[verify_origin.MODE]["TISInputSourceID"] = "other"
            elif case == "order":
                modes["tsVisibleInputModeOrderedArrayKey"].append("extra")
            else:
                info["unexpected"] = verify_origin.IDENTIFIER
            with self.subTest(case=case), self.assertRaises(ValueError):
                contract.render_info(plistlib.dumps(info), self.product)

    def isolated_build_script(self) -> Path:
        # No product tool or Cargo project is copied to this fixture.
        script = self.root / "platforms/macos-imk/build-bundle.sh"
        script.parent.mkdir(parents=True)
        shutil.copyfile(contract.ROOT / "platforms/macos-imk/build-bundle.sh", script)
        return script

    def test_named_signing_fails_before_build_or_output_changes(self) -> None:
        script = self.isolated_build_script()
        for args in ([], ["contract"]):
            result = subprocess.run(
                ["bash", script, *args], capture_output=True, timeout=5,
                env={**os.environ, "RADISHLEX_CODESIGN_IDENTITY": "synthetic-identity"},
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn(b"require ad-hoc signing", result.stderr)
            self.assertFalse((self.root / "target").exists())

    def test_refuses_unknown_output_and_link_to_legacy_output(self) -> None:
        script = self.isolated_build_script()
        directory = self.root / "target/macos-imk/contract"
        directory.mkdir(parents=True)
        legacy = directory / "RadishLexInputMethod.app"
        output = directory / "RadishLexIMKContract.app"
        # Regular sentinel files only. Neither path contains application metadata.
        legacy.write_bytes(b"legacy")
        for linked in (False, True):
            if linked:
                output.symlink_to(legacy)
            else:
                output.write_bytes(b"unrelated")
            result = subprocess.run(
                ["bash", script, "contract"], capture_output=True, timeout=5,
                env={**os.environ, "RADISHLEX_CODESIGN_IDENTITY": "-"},
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn(b"symbolic link" if linked else b"unrecognized", result.stderr)
            self.assertEqual(legacy.read_bytes(), b"legacy")
            self.assertEqual(output.read_bytes(), b"legacy" if linked else b"unrelated")
            output.unlink()

    @unittest.skipUnless(sys.platform == "darwin", "requires the macOS compiler")
    def test_contract_entry_exits_before_linked_main(self) -> None:
        # This command-line fixture has no IMK code, app wrapper or FFI dependencies.
        obj = self.root / "entry.o"
        probe = self.root / "probe"
        clang = ["clang", "-std=c11", "-Wall", "-Wextra", "-Werror", "-mmacosx-version-min=13.0"]
        env = {**os.environ, "TMPDIR": str(self.root)}
        source = contract.ROOT / "platforms/macos-imk/Tests/contract_entry.c"
        subprocess.run([*clang, "-c", source, "-o", obj], check=True, env=env, timeout=30)
        subprocess.run(
            [*clang, "-Dmain=RLXContractLinkedMain", obj, "-x", "c", "-", "-o", probe],
            input=b"int main(void) { return 0; }\n", check=True, env=env, timeout=30,
        )
        for args in ([], ["--post-switch"]):
            result = subprocess.run([probe, *args], capture_output=True, timeout=5)
            self.assertEqual(result.returncode, os.EX_UNAVAILABLE)
            self.assertEqual(result.stdout + result.stderr, b"")


if __name__ == "__main__":
    unittest.main()
