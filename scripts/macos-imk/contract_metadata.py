#!/usr/bin/env python3
"""Render the demo IMK identity in memory before writing any bundle metadata."""
from __future__ import annotations

import plistlib
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RESOURCES = ROOT / "platforms/macos-imk/Resources"
sys.path.insert(0, str(ROOT / "scripts/macos-product"))
from product_manifest import ProductMetadata

IDENTIFIER = "org.radishlex.contract.imk"
MODE = IDENTIFIER + ".Pinyin"
EXECUTABLE = "RadishLexIMKContract"
LABELS = {
    "zh-Hans": ("萝卜词核合同验证", "萝卜词核拼音合同验证"),
    "en": ("RadishLex IMK Contract", "RadishLex Pinyin Contract"),
}


def render_info(template: bytes, product: ProductMetadata) -> bytes:
    info = plistlib.loads(template)
    native = product.input_method_bundle_id
    native_mode = native + ".Pinyin"
    modes = info["ComponentInputModeDict"]
    entries = modes["tsInputModeListKey"]
    if (
        native != "org.radishlex.inputmethod.macos"
        or info["CFBundleIdentifier"] != native
        or info["CFBundleExecutable"] != "RadishLex"
        or info["InputMethodConnectionName"] != native + "_Connection"
        or list(entries) != [native_mode]
        or entries[native_mode]["TISInputSourceID"] != native_mode
        or modes["tsVisibleInputModeOrderedArrayKey"] != [native_mode]
    ):
        raise ValueError("unexpected native IMK identity in template")

    mode = entries.pop(native_mode)
    mode["TISInputSourceID"] = MODE
    entries[MODE] = mode
    modes["tsVisibleInputModeOrderedArrayKey"] = [MODE]
    info.update(
        CFBundleIdentifier=IDENTIFIER,
        CFBundleName=EXECUTABLE,
        CFBundleDisplayName=LABELS["zh-Hans"][0],
        CFBundleExecutable=EXECUTABLE,
        CFBundleShortVersionString=product.product_version,
        CFBundleVersion=product.build_number,
        InputMethodConnectionName=IDENTIFIER + "_Connection",
        RadishLexRimeSchema="contract.demo",
    )
    data = plistlib.dumps(info, sort_keys=False)
    if native.encode() in data or b"__RADISHLEX_" in data:
        raise ValueError("unexpected native identity or unresolved template field")
    return data


def write_metadata(contents: Path) -> None:
    data = render_info((RESOURCES / "Info.plist.in").read_bytes(), ProductMetadata.load())
    for language, (display, pinyin) in LABELS.items():
        directory = contents / "Resources" / f"{language}.lproj"
        directory.mkdir()
        # Copy only the shared UI strings. Never stage the product's InfoPlist.strings.
        shutil.copyfile(
            RESOURCES / directory.name / "Localizable.strings", directory / "Localizable.strings"
        )
        (directory / "InfoPlist.strings").write_text(
            f'"CFBundleDisplayName" = "{display}";\n'
            f'"CFBundleName" = "{EXECUTABLE}";\n'
            f'"{IDENTIFIER}" = "{display}";\n'
            f'"{MODE}" = "{pinyin}";\n',
            encoding="utf-8",
        )
    with (contents / "Info.plist").open("xb") as stream:
        stream.write(data)


if __name__ == "__main__":
    write_metadata(ROOT / "target/macos-imk/contract" / f"{EXECUTABLE}.app/Contents")
