#!/usr/bin/env python3
import plistlib
import xml.etree.ElementTree as ET
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parents[2]


def require_order(text: str, markers: list[str], label: str) -> None:
    positions = []
    for marker in markers:
        position = text.find(marker)
        if position < 0:
            raise SystemExit(f"{label} is missing startup marker: {marker}")
        positions.append(position)
    if positions != sorted(positions) or len(set(positions)) != len(positions):
        raise SystemExit(f"{label} startup gates are not strictly ordered")


def require_markers(text: str, markers: list[str], label: str) -> None:
    for marker in markers:
        if marker not in text:
            raise SystemExit(f"{label} is missing fail-closed marker: {marker}")


def check_main_window_outlet(runner: Path) -> None:
    info = plistlib.loads((runner / "Info.plist").read_bytes())
    if info.get("NSMainNibFile") != "MainMenu":
        raise SystemExit("Manager main nib changed")
    objects = ET.parse(runner / "Base.lproj/MainMenu.xib").findall("./objects/*")
    for owner, prop, target in (
        ("NSApplication", "delegate", "AppDelegate"),
        ("AppDelegate", "mainFlutterWindow", "MainFlutterWindow"),
    ):
        sources = [obj for obj in objects if obj.get("customClass") == owner]
        targets = [obj for obj in objects if obj.get("customClass") == target]
        if len(sources) != 1 or len(targets) != 1 or not targets[0].get("id"):
            raise SystemExit(f"Manager requires a single {owner} and {target}")
        outlets = sources[0].findall(f"./connections/outlet[@property='{prop}']")
        if [item.get("destination") for item in outlets] != [targets[0].get("id")]:
            raise SystemExit(f"Manager main nib has an invalid {prop} outlet")


def swift_block(source: str, opening: str, indentation: int) -> str:
    # Limit each marker check to its own Swift block, including nested guards.
    _, begin, rest = source.partition(opening)
    body, end, _ = rest.partition("\n" + " " * indentation + "}")
    if not begin or not end:
        raise SystemExit(f"Manager startup block not found: {opening}")
    return body


def check_manager(runner: Path) -> str:
    check_main_window_outlet(runner)
    sources = {}
    for path in runner.rglob("*.swift"):
        lines = path.read_text(encoding="utf-8").splitlines()
        sources[path] = "\n".join(line for line in lines if not line.lstrip().startswith("//"))
    manager = sources[runner / "AppDelegate.swift"]
    window = sources[runner / "MainFlutterWindow.swift"]
    # AppKit awakens the main nib before applicationWillFinishLaunching.
    awake = swift_block(window, "override func awakeFromNib() {", 2)
    if awake.split() != "_ = umask(0o077) super.awakeFromNib()".split():
        raise SystemExit("Manager main nib must not start Flutter or other business logic")

    launch = swift_block(manager, "override func applicationWillFinishLaunching(", 2)
    normal_branch = (
        "guard RadishLexAppleP256ProductSmoke.isRequested(arguments: CommandLine.arguments) else {"
    )
    smoke_exit = "exit(result.passed ? EXIT_SUCCESS : EXIT_FAILURE)"
    require_order(
        launch,
        [
            "if RadishLexAppleSecureEnclaveKeyAgreementProductSmoke.isRequested(",
            smoke_exit,
            normal_branch,
            "let result = RadishLexAppleP256ProductSmoke.run(",
        ],
        "Manager smoke dispatch",
    )
    if not launch.rstrip().endswith(smoke_exit):
        raise SystemExit("Manager P-256 smoke must exit without launching Flutter")

    normal = " ".join(swift_block(launch, normal_branch, 4).split())
    install_check = "guard installGate.installAllowed else {"
    data_check = "guard dataGate.dataAllowed else {"
    window_check = (
        "guard let window = mainFlutterWindow as? MainFlutterWindow, window.startFlutter() else {"
    )
    require_order(
        normal,
        [
            "let installGate = RadishLexProductInstallStartupGate.inspect()",
            install_check,
            "let dataGate = RadishLexProductUpgradeStartupGate.inspect()",
            data_check,
            window_check,
            "super.applicationWillFinishLaunching(notification)",
            "return",
        ],
        "Manager",
    )
    for check in (install_check, data_check, window_check):
        failure = normal.partition(check)[2].partition("}")[0]
        if not failure.rstrip().endswith("exit(EXIT_FAILURE)"):
            raise SystemExit(f"Manager must stop on failure of {check}")

    start = swift_block(window, "func startFlutter() -> Bool {", 2)
    construction = [
        "FlutterViewController(",
        "self.contentViewController = flutterViewController",
        "RegisterGeneratedPlugins(",
        "RadishLexManagerRuntimeBridge(",
    ]
    require_order(
        start,
        [
            "guard !hasStartedFlutter, contentViewController == nil else { return false }",
            "hasStartedFlutter = true",
            *construction,
            "return true",
        ],
        "Manager window",
    )
    # Count Swift's explicit Type.init(...) and Type(...) spellings alike.
    all_swift = "".join("".join(source.split()) for source in sources.values())
    all_swift = all_swift.replace(".init(", "(")
    for marker in construction:
        if all_swift.count(marker.replace(" ", "")) != 1:
            raise SystemExit(f"Manager requires one gated startup site for {marker}")
    # One declaration and one call, including unqualified calls from the window.
    if all_swift.count("startFlutter(") != 2 or "FlutterEngine(" in all_swift:
        raise SystemExit("Manager must not start Flutter outside the gated launch path")

    for decision, states in (("installAllowed", "[10, 11, 14]"), ("dataAllowed", "[9, 10, 12]")):
        require_markers(
            swift_block(manager, f"var {decision}: Bool {{", 2),
            [
                "guard version == 1 && errorCode == 0 else { return false }",
                f"return {states}.contains(receiptState)",
            ],
            f"Manager {decision}",
        )
    return normal + start


def main() -> None:
    manager_startup = check_manager(REPO_ROOT / "apps/radishlex-manager/macos/Runner")
    input_method = (
        REPO_ROOT / "platforms/macos-imk/Sources/main.m"
    ).read_text(encoding="utf-8")
    require_order(
        input_method,
        [
            "radishlex_product_install_startup_gate(",
            "radishlex_product_upgrade_startup_gate(",
            "[[IMKServer alloc] initWithName:",
            "[[NSApplication sharedApplication] run]",
        ],
        "InputMethod",
    )
    require_markers(
        input_method,
        [
            "installGateResult.error_code == RADISHLEX_STARTUP_GATE_ERROR_NONE",
            "RADISHLEX_INSTALL_RECEIPT_STATE_ABORTED_PRESERVED",
            "RADISHLEX_INSTALL_RECEIPT_STATE_ROLLED_BACK",
            "dataGateResult.error_code == RADISHLEX_STARTUP_GATE_ERROR_NONE",
            "RADISHLEX_UPGRADE_RECEIPT_STATE_ABORTED_PRESERVED",
            "RADISHLEX_UPGRADE_RECEIPT_STATE_ROLLED_BACK",
        ],
        "InputMethod",
    )

    input_method_startup = input_method[
        input_method.find("radishlex_product_install_startup_gate(") : input_method.find(
            "[[IMKServer alloc] initWithName:"
        )
    ]
    startup_sources = manager_startup + input_method_startup
    for forbidden in ("getenv(", "ProcessInfo.processInfo.environment", "UserDefaults"):
        if forbidden in startup_sources:
            raise SystemExit(f"startup gate source contains forbidden identity input: {forbidden}")


if __name__ == "__main__":
    main()
