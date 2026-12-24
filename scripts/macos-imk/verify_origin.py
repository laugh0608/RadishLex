"""Read-only IMK acceptance check. The pinned inventory is external to the app."""
from __future__ import annotations

import argparse
import contextlib
import hashlib
import json
import os
import plistlib
import pwd
import re
import stat
import subprocess
import sys
import tempfile
from pathlib import Path
from xml.parsers.expat import ExpatError

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/macos-product"))
from product_manifest import ProductManifestError, ProductMetadata

DEVELOPMENT = "apple-development"
COMMUNITY = "community-adhoc-v1"
BUNDLE = "RadishLexInputMethod.app"
IDENTIFIER = "org.radishlex.inputmethod.macos"
MODE = IDENTIFIER + ".Pinyin"
REQUIRED = {
    "Info.plist",
    "MacOS/RadishLex",
    "Helpers/RadishLexUpgradeValidationHost",
    "Frameworks/libradishlex_ime_ffi.dylib",
    "Resources/RimeData.manifest.plist",
    "Resources/NativeLibraries.manifest.plist",
    "_CodeSignature/CodeResources",
}
HEX = re.compile("[0-9a-f]{64}")
DIR_FLAGS = os.O_RDONLY | os.O_NOFOLLOW | os.O_DIRECTORY


class Rejected(Exception):
    """Only fixed diagnostic categories may cross the CLI boundary."""


def require(condition: bool, category: str) -> None:
    if not condition:
        raise Rejected(category)


def safe_path(value: str) -> Path:
    parts = value.split("/")
    require(
        all(p not in ("", ".", "..") for p in parts)
        and "\\" not in value
        and value.isprintable(),
        "invalid_path",
    )
    return Path(*parts)


def target_path(value: str) -> Path:
    path = safe_path(value)
    require(len(path.parts) >= 2 and path.parts[0] == "target", "outside_target")
    return path


def parse_manifest(raw: bytes, pin: str) -> dict[str, str]:
    require(hashlib.sha256(raw).hexdigest() == pin, "manifest_digest")
    require(raw.endswith(b"\n"), "manifest_format")
    result = {}
    for line in raw[:-1].decode("utf-8").split("\n"):
        sha, sep, name = line.partition("  ")
        require(bool(sep and HEX.fullmatch(sha)), "manifest_format")
        safe_path(name)
        require(name not in result, "duplicate_file")
        result[name] = sha
    require(REQUIRED <= result.keys(), "incomplete_manifest")
    for name in result:
        require(all(str(p) not in result for p in Path(name).parents), "file_directory_conflict")
    return result


def node_id(s: os.stat_result) -> tuple[int, ...]:
    return (
        s.st_dev, s.st_ino, s.st_mode, s.st_uid, s.st_gid, s.st_nlink,
        s.st_size, s.st_mtime_ns, s.st_ctime_ns,
    )


def check_owner(s: os.stat_result) -> None:
    require(s.st_uid == os.geteuid() and not s.st_mode & 0o7022, "unsafe_owner_or_mode")


@contextlib.contextmanager
def directory(root: Path, relative: Path):
    """Walk from an authoritative root, never traverse an app or directory symlink."""
    with contextlib.ExitStack() as stack:
        require(root.is_absolute() and root.resolve(strict=True) == root, "root_alias")
        fd = os.open(root, DIR_FLAGS)
        stack.callback(os.close, fd)
        check_owner(os.fstat(fd))
        for part in relative.parts:
            fd = os.open(part, DIR_FLAGS, dir_fd=fd)
            stack.callback(os.close, fd)
            check_owner(os.fstat(fd))
        yield fd


def read_regular(fd: int, name: str, *, capture: bool = False) -> tuple[str, bytes]:
    info = os.stat(name, dir_fd=fd, follow_symlinks=False)
    require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1, "unsafe_file")
    check_owner(info)
    if capture:
        require(info.st_size <= 4 * 1024 * 1024, "metadata_size")
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    with os.fdopen(os.open(name, flags, dir_fd=fd), "rb") as handle:
        require(node_id(info) == node_id(os.fstat(handle.fileno())), "file_replaced")
        data = bytearray()
        sha = hashlib.sha256()
        for chunk in iter(lambda: handle.read(256 * 1024), b""):
            sha.update(chunk)
            if capture:
                require(len(data) + len(chunk) <= 4 * 1024 * 1024, "metadata_size")
                data.extend(chunk)
        require(node_id(info) == node_id(os.fstat(handle.fileno())), "file_changed")
        return sha.hexdigest(), bytes(data)


def load_inventory(path: Path, pin: str) -> dict[str, str]:
    with directory(ROOT, path.parent) as fd:
        _, data = read_regular(fd, path.name, capture=True)
    return parse_manifest(data, pin)


def check_info(data: bytes, metadata: ProductMetadata) -> None:
    try:
        info = plistlib.loads(data)
    except (ValueError, TypeError, plistlib.InvalidFileException, ExpatError) as error:
        raise Rejected("invalid_plist") from error
    require(isinstance(info, dict), "invalid_plist")
    fields = {
        "CFBundleIdentifier": IDENTIFIER,
        "CFBundleExecutable": "RadishLex",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": metadata.product_version,
        "CFBundleVersion": metadata.build_number,
        "InputMethodConnectionName": IDENTIFIER + "_Connection",
        "RadishLexRimeSchema": "radishlex_pinyin",
    }
    require(metadata.input_method_bundle_id == IDENTIFIER, "product_identifier")
    require(all(info.get(k) == v for k, v in fields.items()), "bundle_metadata")
    modes = info.get("ComponentInputModeDict")
    require(isinstance(modes, dict), "mode_metadata")
    entries = modes.get("tsInputModeListKey")
    require(
        isinstance(entries, dict) and list(entries) == [MODE]
        and modes.get("tsVisibleInputModeOrderedArrayKey") == [MODE],
        "mode_metadata",
    )


def inventory_bundle(
    root: Path, path: Path, expected: dict[str, str], metadata: ProductMetadata,
) -> str:
    """Match the entire tree, retaining file identity as well as the signed bytes."""
    files = {"Contents/" + name: sha for name, sha in expected.items()}
    folders = {str(parent) for name in files for parent in Path(name).parents}
    identities = {}

    def walk(fd: int, prefix: Path) -> None:
        info = os.fstat(fd)
        check_owner(info)
        identities[str(prefix)] = node_id(info)
        for name in sorted(os.listdir(fd)):
            child = prefix / name
            key = str(child)
            before = os.stat(name, dir_fd=fd, follow_symlinks=False)
            if stat.S_ISDIR(before.st_mode):
                require(key in folders, "extra_directory")
                nested = os.open(name, DIR_FLAGS, dir_fd=fd)
                try:
                    require(node_id(before) == node_id(os.fstat(nested)), "directory_replaced")
                    walk(nested, child)
                finally:
                    os.close(nested)
            else:
                require(key in files, "extra_file")
                digest, data = read_regular(fd, name, capture=key == "Contents/Info.plist")
                require(digest == files[key], "file_digest")
                if key == "Contents/MacOS/RadishLex":
                    require(bool(before.st_mode & stat.S_IXUSR), "not_executable")
                if key == "Contents/Info.plist":
                    check_info(data, metadata)
                identities[key] = node_id(before)
            after = os.stat(name, dir_fd=fd, follow_symlinks=False)
            require(node_id(before) == node_id(after), "node_changed")
        require(node_id(info) == node_id(os.fstat(fd)), "directory_changed")

    with directory(root, path) as fd:
        walk(fd, Path("."))
    require(identities.keys() == files.keys() | folders, "missing_entry")
    return hashlib.sha256(json.dumps(identities, sort_keys=True).encode()).hexdigest()


def compile_reader(output: Path) -> None:
    tools = ROOT / "platforms/macos-imk/Tools"
    result = subprocess.run(
        [
            "xcrun", "--sdk", "macosx", "clang", "-fobjc-arc", "-fno-modules",
            "-mmacosx-version-min=13.0", "-Wall", "-Wextra", "-Werror",
            tools / "imk_origin.m", tools / "imk_origin_main.m",
            "-framework", "AppKit", "-framework", "Carbon", "-framework", "Security",
            "-o", output,
        ],
        stdin=subprocess.DEVNULL, timeout=45, env={**os.environ, "TMPDIR": str(output.parent)},
    )
    require(result.returncode == 0, "reader_build")


def only_process() -> int:
    result = subprocess.run(
        ["/usr/bin/pgrep", "-x", "-u", str(os.getuid()), "RadishLex"],
        capture_output=True, timeout=5,
    )
    if result.returncode == 1 and not result.stdout and not result.stderr:
        raise Rejected("no_process")
    require(result.returncode == 0 and not result.stderr, "process_query")
    ids = result.stdout.splitlines()
    require(len(ids) == 1, "ambiguous_process")
    require(ids[0].isdigit() and 1 < int(ids[0]) <= 2**31 - 1, "process_query")
    return int(ids[0])


def console_home() -> Path:
    uid = os.getuid()
    require(uid == os.geteuid() != 0 and os.stat("/dev/console").st_uid == uid, "console_user")
    return Path(pwd.getpwuid(uid).pw_dir)


def build_managed_reader() -> Path:
    result = subprocess.run(
        [ROOT / "scripts/run-low-impact.sh", "cargo", "build", "--offline", "--locked",
         "--quiet", "--message-format=json", "--target-dir", ROOT / "target",
         "-p", "radishlex-macos-product-install",
         "--example", "community_origin"],
        cwd=ROOT, stdin=subprocess.DEVNULL, capture_output=True, timeout=180,
    )
    require(result.returncode == 0, "managed_reader_build")
    binary = ROOT / "target/debug/examples/community_origin"
    # A cross-target Cargo configuration may leave an older host binary in
    # place. Only accept the exact example reported by this build.
    outputs = []
    for line in result.stdout.splitlines():
        message = json.loads(line)
        require(isinstance(message, dict), "managed_reader_build")
        target = message.get("target")
        if (message.get("reason") == "compiler-artifact" and isinstance(target, dict)
                and target.get("kind") == ["example"] and target.get("name") == binary.name):
            outputs.append(message.get("executable"))
    require(outputs == [str(binary)] and binary.is_file()
            and binary.resolve(strict=True) == binary and os.access(binary, os.X_OK),
            "managed_reader")
    return binary


def managed_receipt(binary: Path, home: Path, pin: str) -> str:
    result = subprocess.run(
        [binary, home, str(os.getuid()), pin],
        stdin=subprocess.DEVNULL, capture_output=True, timeout=60,
    )
    require(result.returncode == 0 and not result.stderr
            and bool(re.fullmatch(rb"[0-9a-f]{64}\n", result.stdout)), "managed_installation")
    return result.stdout[:-1].decode("ascii")


def read_native(reader: Path, bundle: Path, cdhash: str, pid: int | None,
                mode: str = DEVELOPMENT) -> bytes:
    require(mode in (DEVELOPMENT, COMMUNITY), "signature_mode")
    extra = [COMMUNITY] if mode == COMMUNITY else []
    result = subprocess.run(
        [reader, str(bundle), cdhash, str(pid or 0), *extra],
        capture_output=True, timeout=30, stdin=subprocess.DEVNULL,
    )
    if result.returncode:
        reasons = {
            10: "static_signature", 11: "process_identity", 12: "dynamic_signature",
            13: "input_source", 14: "foreground_client", 15: "session_changed",
        }
        raise Rejected(reasons.get(result.returncode, "native_check"))
    # Do not echo diagnostics or any observed process identifiers.
    require(not result.stderr, "native_diagnostic")
    if pid is None:
        require(result.stdout == b"static\n", "static_result")
    else:
        require(bool(re.fullmatch(rb"live [1-9][0-9]* [0-9]+ [1-9][0-9]*\n", result.stdout)),
                "live_result")
    return result.stdout


def verify(args: argparse.Namespace, reader: Path, metadata: ProductMetadata) -> str:
    pin, cdhash = args.manifest_sha256, args.cdhash
    require(bool(HEX.fullmatch(pin) and re.fullmatch("[0-9a-f]{40}", cdhash)), "invalid_pin")
    require(args.after is None or HEX.fullmatch(args.after) is not None, "invalid_session")
    require(os.getuid() == os.geteuid() != 0, "user")
    manifest = target_path(args.manifest)
    require(manifest.suffix == ".sha256", "manifest_path")
    expected = load_inventory(manifest, pin)
    community = args.signature_mode == COMMUNITY
    extra = [COMMUNITY] if community else []
    managed = None
    receipt = None
    if args.candidate is not None:
        root, relative = ROOT, target_path(args.candidate)
        require(relative.name == BUNDLE, "bundle_name")
        pid = None
    else:
        if community:
            managed = build_managed_reader()
        root = console_home()
        if managed is not None:
            receipt = managed_receipt(managed, root, args.product_manifest_sha256)
        relative = Path("Library/Input Methods") / BUNDLE
        pid = only_process()
    fingerprint = inventory_bundle(root, relative, expected, metadata)
    observation = read_native(reader, root / relative, cdhash, pid, *extra)
    require(inventory_bundle(root, relative, expected, metadata) == fingerprint, "bundle_changed")
    require(load_inventory(manifest, pin) == expected, "manifest_changed")
    if pid is None:
        return "candidate=verified live=not_checked"
    if managed is not None:
        require(managed_receipt(managed, root, args.product_manifest_sha256) == receipt,
                "managed_installation_changed")
    require(only_process() == pid, "process_changed")
    require(read_native(reader, root / relative, cdhash, pid, *extra) == observation, "session_changed")
    require(console_home() == root, "console_user")
    prefix = f"{COMMUNITY}:{args.product_manifest_sha256}:{receipt}:" if community else ""
    token = hashlib.sha256(
        f"{prefix}{pin}:{cdhash}:{fingerprint}:{pid}:".encode() + observation
    ).hexdigest()
    if args.after is not None:
        require(args.after == token, "session_changed")
        return "origin=matched phase=after same_session=1"
    return f"origin=matched phase=before session={token}"


class Parser(argparse.ArgumentParser):
    def error(self, message: str) -> None:
        raise Rejected("arguments")


def arguments(argv: list[str]) -> argparse.Namespace:
    options = [value.split("=", 1)[0] for value in argv if value.startswith("--")]
    require(len(options) == len(set(options)), "arguments")
    parser = Parser(prog="verify-macos-imk-origin.sh", allow_abbrev=False)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--candidate", metavar="TARGET_APP", help="只核对仓库 target 下的冻结包")
    mode.add_argument("--before", action="store_true", help="合成输入前核对并生成会话摘要")
    mode.add_argument("--after", metavar="SESSION", help="合成输入后复核同一会话")
    parser.add_argument("--manifest", required=True, help="target 下相对 Contents 的完整 SHA-256 清单")
    parser.add_argument("--manifest-sha256", required=True, help="独立冻结的清单 SHA-256")
    parser.add_argument("--cdhash", required=True, help="冻结签名候选的 CDHash")
    parser.add_argument("--signature-mode", choices=(DEVELOPMENT, COMMUNITY), default=DEVELOPMENT)
    parser.add_argument("--product-manifest-sha256", help="受管装配独立留存的 ProductManifest.json 摘要")
    args = parser.parse_args(argv)
    if args.signature_mode == COMMUNITY and args.candidate is None:
        require(bool(HEX.fullmatch(args.product_manifest_sha256 or "")), "product_pin")
    else:
        require(args.product_manifest_sha256 is None, "unexpected_product_pin")
    return args


def main(argv: list[str]) -> int:
    try:
        args = arguments(argv)
        require(sys.platform == "darwin", "macos_required")
        metadata = ProductMetadata.load()
        target = ROOT / "target"
        target.mkdir(mode=0o755, exist_ok=True)
        with directory(ROOT, Path("target")):
            with tempfile.TemporaryDirectory(prefix="imk-origin.", dir=target) as temp:
                reader = Path(temp) / "imk-origin"
                compile_reader(reader)
                outcome = verify(args, reader, metadata)
    except Rejected as error:
        print(f"origin=unverified reason={error}", file=sys.stderr)
        return 1
    except (OSError, UnicodeError, ValueError, KeyError, subprocess.SubprocessError, ProductManifestError):
        print("origin=unverified reason=inspection_failed", file=sys.stderr)
        return 1
    print(outcome)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
