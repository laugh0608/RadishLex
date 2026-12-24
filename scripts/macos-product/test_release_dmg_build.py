#!/usr/bin/env python3
"""Exercise the DMG shell entry in a synthetic repository without Apple tools."""

from __future__ import annotations

from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / "build-macos-release-dmg.sh"
STEPS = ["create", "verify", "image", "evidence-create", "evidence-verify"]
MOCK = r"""#!/bin/bash
set -eu
step() {
  printf '%s\n' "$1" >> "$TRACE"
  if [[ "$FAIL" == "$1" ]]; then exit 65; fi
}
case "${0##*/}" in
  uname) echo Darwin ;;
  codesign) [[ "$1" == --verify ]] ;;
  ditto) [[ "$1" == "$APP" ]]; mkdir "$2" ;;
  hdiutil)
    case "$1" in
      create) printf synthetic > "${!#}"; step create ;;
      verify) [[ -s "$2" ]]; step verify ;;
      *) echo 'unexpected image operation' >&2; exit 91 ;;
    esac ;;
  python3)
    while [[ "$1" == -* ]]; do shift; done
    tool="${1##*/}"
    shift
    case "$tool" in
      product_manifest.py)
        case "$*" in
          'field product_version') echo 26.6.3 ;;
          'field build_number') echo 29 ;;
          'verify '*) ;;
          *) exit 92 ;;
        esac ;;
      install_layout.py|release_identity.py) [[ "$1" == verify ]] ;;
      release_image.py)
        [[ $# == 4 && "$1" == --carrier && "$3" == --installer && "$4" == "$APP" ]]
        [[ -s "$2" && "$2" == "$RELEASE"/.release-dmg.*/"${DMG##*/}" && ! -e "$DMG" ]]
        if [[ "$FAIL" == "late-output" ]]; then printf preserved > "$DMG"; fi
        step image ;;
      community_release.py)
        [[ "$2" == --carrier && "$3" == "$DMG" && -s "$DMG" && "$7" == "$EVIDENCE" ]]
        step "evidence-$1"
        case "$1" in
          create) [[ "$6" == --output ]]; printf evidence > "$7" ;;
          verify) [[ "$6" == --evidence && -s "$7" ]] ;;
          *) exit 93 ;;
        esac ;;
      *) exit 94 ;;
    esac ;;
  *) exit 95 ;;
esac
"""


class ReleaseDmgBuildTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="release test ")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.script = self.root / "scripts" / SCRIPT.name
        self.script.parent.mkdir()
        shutil.copyfile(SCRIPT, self.script)
        self.assertNotRegex(self.script.read_text(), r"/(?:hdiutil|codesign|ditto|python3|uname)\b")
        self.release = self.root / "target/macos-release/26.6.3-29"
        self.app = self.release / "RadishLex Installer.app"
        self.app.mkdir(parents=True)
        self.carrier = self.release / "RadishLex-26.6.3-29.dmg"
        self.evidence = self.release / "CommunityReleaseEvidence.json"
        self.trace = self.root / "trace"
        self.trace.touch()
        self.bin = self.root / "bin"
        self.bin.mkdir()
        for tool in ("dirname", "mktemp", "mkdir", "mv", "rm", "rmdir"):
            (self.bin / tool).symlink_to(shutil.which(tool, path="/usr/bin:/bin"))
        for tool in ("uname", "ditto", "python3", "hdiutil", "codesign"):
            path = self.bin / tool
            path.write_text(MOCK)
            path.chmod(0o700)

    def invoke(self, failure="", *, success=False):
        result = subprocess.run(
            ["/bin/bash", self.script], cwd=self.root, timeout=10, capture_output=True,
            env=dict(PATH=self.bin, TRACE=self.trace, RELEASE=self.release, APP=self.app,
                     DMG=self.carrier, EVIDENCE=self.evidence, FAIL=failure),
            stdin=subprocess.DEVNULL,
        )
        expected = 0 if success else (65 if failure in STEPS else 2)
        self.assertEqual(result.returncode, expected, result.stderr)
        return self.trace.read_text().splitlines()

    def test_publish_only_after_image_check_and_clean_only_on_success(self):
        self.assertEqual(self.invoke(success=True), STEPS)
        self.assertEqual(self.carrier.read_bytes(), b"synthetic")
        self.assertEqual(self.evidence.read_bytes(), b"evidence")
        self.assertEqual(list(self.release.glob(".release-dmg.*")), [])

    def assert_interrupted(self, failure):
        steps = STEPS[:STEPS.index(failure) + 1]
        self.assertEqual(self.invoke(failure), steps)
        staging, = self.release.glob(".release-dmg.*")
        source = staging / "source" / self.app.name
        self.assertTrue(source.is_dir())
        published = failure.startswith("evidence-")
        self.assertEqual(self.carrier.exists(), published)
        self.assertEqual(self.evidence.exists(), failure == "evidence-verify")
        carrier = self.carrier if published else staging / self.carrier.name
        self.assertEqual(carrier.read_bytes(), b"synthetic")
        self.assertEqual(self.invoke(), steps)
        self.assertEqual(list(self.release.glob(".release-dmg.*")), [staging])
        self.assertTrue(source.is_dir())
        self.assertEqual(carrier.read_bytes(), b"synthetic")

    def test_failed_create_preserves_partial_image(self):
        self.assert_interrupted("create")

    def test_failed_verify_preserves_staging(self):
        self.assert_interrupted("verify")

    def test_uncertain_image_check_stops_publication_and_retry(self):
        self.assert_interrupted("image")

    def test_failed_evidence_creation_keeps_final_carrier_and_staging(self):
        self.assert_interrupted("evidence-create")

    def test_failed_evidence_verification_preserves_both_outputs(self):
        self.assert_interrupted("evidence-verify")

    def test_late_output_stops_before_overwrite_and_preserves_stage(self):
        self.assertEqual(self.invoke("late-output"), STEPS[:3])
        self.assertEqual(self.carrier.read_bytes(), b"preserved")
        staging, = self.release.glob(".release-dmg.*")
        self.assertEqual((staging / self.carrier.name).read_bytes(), b"synthetic")
        self.assertFalse(self.evidence.exists())

    def test_redirected_output_parent_is_rejected(self):
        parent = self.release.parent
        other = self.root / "other"
        parent.rename(other)
        parent.symlink_to(other, target_is_directory=True)
        self.assertEqual(self.invoke(success=False), [])
        self.assertEqual(list(self.release.iterdir()), [self.app])

    def test_existing_stage_is_not_reused(self):
        stage = self.release / ".release-dmg.previous"
        stage.mkdir()
        self.assertEqual(self.invoke(), [])
        self.assertTrue(stage.is_dir())

    def test_existing_files_and_dangling_links_block_build(self):
        for path in (self.carrier, self.evidence, self.release / ".release-dmg.previous"):
            with self.subTest(name=path.name):
                path.write_bytes(b"previous")
                self.assertEqual(self.invoke(), [])
                self.assertEqual(path.read_bytes(), b"previous")
                path.unlink()
                path.symlink_to("missing")
                self.assertEqual(self.invoke(), [])
                self.assertTrue(path.is_symlink())
                path.unlink()


if __name__ == "__main__":
    unittest.main()
