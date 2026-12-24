"""Offline comparisons only. Never query LaunchServices or dereference a listed URL."""
from __future__ import annotations

import json
import re
import stat
import unicodedata
from dataclasses import dataclass, replace
from pathlib import PurePosixPath

INPUT_METHOD = "org.radishlex.inputmethod.macos"
MANAGER = "dev.radishlex.radishlexManager"
CONTRACT = "org.radishlex.contract.imk"
# The observer emits this token for exactly one historical Manager URL.
ARCHIVE = "archived_39_url"


class Rejected(ValueError):
    """Diagnostics are categories, never observed paths or raw evidence."""


def require(ok: bool, category: str) -> None:
    if not ok:
        raise Rejected(category)


def unique_object(items: list[tuple[str, object]]) -> dict:
    result = {}
    for key, value in items:
        require(key not in result, "duplicate_key")
        result[key] = value
    return result


def check_path(path: str) -> None:
    require(
        isinstance(path, str) and path.isprintable() and "\\" not in path
        and path.startswith(("target/", "apps/")) and path.endswith(".app")
        and all(part not in ("", ".", "..") for part in path.split("/")),
        "repository_path",
    )


def check_distinct(paths: tuple[str, ...]) -> None:
    normalized = set()
    parents = {}
    for path in paths:
        check_path(path)
        key = unicodedata.normalize("NFD", path).casefold()
        require(key not in normalized, "ambiguous_path")
        normalized.add(key)
        parent = str(PurePosixPath(path).parent)
        alias = str(PurePosixPath(key).parent)
        require(parents.setdefault(alias, parent) == parent, "ambiguous_parent")
    for key in normalized:
        require(not any(str(p) in normalized for p in PurePosixPath(key).parents), "nested_bundle")


@dataclass(frozen=True)
class Listing:
    entries: tuple[str, ...]
    preferred: str | None


@dataclass(frozen=True)
class Registry:
    input_method: Listing
    manager: Listing
    contract: Listing | None


def location(item: dict, identifier: str) -> str:
    require(type(item) is dict, "location")
    if identifier == MANAGER and item == {"scope": ARCHIVE}:
        return ARCHIVE
    require(set(item) == {"scope", "relative"} and item["scope"] == "repository", "scope")
    check_path(item["relative"])
    return item["relative"]


def listing(value: dict, identifier: str) -> Listing:
    require(type(value) is dict and set(value) == {"id", "entries", "preferred"}, "listing")
    require(value["id"] == identifier and type(value["entries"]) is list, "identifier_or_entries")
    entries = tuple(location(item, identifier) for item in value["entries"])
    require(len(set(entries)) == len(entries), "duplicate_entry")
    preferred = value["preferred"]
    if preferred == {"scope": "unresolved"}:
        require(not entries, "unresolved_default")
        return Listing(entries, None)
    selected = location(preferred, identifier)
    require(selected in entries and selected != ARCHIVE, "invalid_default")
    return Listing(entries, selected)


def parse_registry(raw: bytes) -> Registry:
    """Read the two product queries and, where collected, the independent contract query."""
    require(type(raw) is bytes, "snapshot_bytes")
    try:
        data = json.loads(raw.decode("utf-8"), object_pairs_hook=unique_object)
    except Rejected:
        raise
    except (ValueError, RecursionError):
        raise Rejected("invalid_json") from None
    products = {"input_method", "manager"}
    require(type(data) is dict and set(data) in (products, products | {"contract"}), "queries")
    ime = listing(data["input_method"], INPUT_METHOD)
    manager = listing(data["manager"], MANAGER)
    contract = listing(data["contract"], CONTRACT) if "contract" in data else None
    paths = ime.entries + manager.entries + (contract.entries if contract else ())
    check_distinct(tuple(path for path in paths if path != ARCHIVE))
    return Registry(ime, manager, contract)


def compare_registry(expected: Registry, observed: Registry) -> None:
    # Membership, ordering and the single-URL result are independent observations.
    for name in ("input_method", "manager", "contract"):
        left, right = getattr(expected, name), getattr(observed, name)
        if left is None or right is None:
            require(left is right, "query_coverage")
            continue
        require(set(left.entries) == set(right.entries), name + "_membership")
        require(left.entries == right.entries, name + "_order")
        require(left.preferred == right.preferred, name + "_default")


@dataclass(frozen=True)
class Coverage:
    unlisted_inputs: frozenset[str]
    unlisted_managers: frozenset[str]
    shared_parents: frozenset[str]


def coverage(registry: Registry, inputs: tuple[str, ...], managers: tuple[str, ...]) -> Coverage:
    """Join independent inventories. Unlisted bundles remain in scope, even with equal bytes."""
    paths = inputs + managers + (registry.contract.entries if registry.contract else ())
    check_distinct(paths)
    visible = set(registry.input_method.entries)
    peers = set(registry.manager.entries) - {ARCHIVE}
    require(visible <= set(inputs) and peers <= set(managers), "unaccounted_url")
    input_parents = {str(PurePosixPath(p).parent) for p in inputs}
    manager_parents = {str(PurePosixPath(p).parent) for p in managers}
    return Coverage(
        frozenset(inputs) - visible,
        frozenset(managers) - peers,
        frozenset(input_parents & manager_parents),
    )


@dataclass(frozen=True)
class Bundle:
    """The root is a directory. Separate stable ancestor/ACL metadata from the sealed tree."""
    path: str
    identifier: str
    device: int
    inode: int
    owner: int
    group: int
    mode: int
    links: int
    metadata_sha256: str
    tree_sha256: str | None
    access_denied: bool = False


@dataclass(frozen=True)
class Sample:
    sequence: int
    uid: int
    control_ok: bool
    registry: bytes
    bundles: tuple[Bundle, ...]


def inventory(bundles: tuple[Bundle, ...], uid: int) -> dict[str, Bundle]:
    roots = {}
    identities = set()
    for root in bundles:
        check_path(root.path)
        require(root.identifier in (INPUT_METHOD, MANAGER), "bundle_id")
        numbers = (root.device, root.inode, root.owner, root.group, root.mode, root.links)
        require(all(type(n) is int and n >= 0 for n in numbers), "root_fields")
        identity = (root.device, root.inode)
        require(root.inode > 0 and identity not in identities, "root_alias")
        identities.add(identity)
        require(root.path not in roots, "duplicate_root")
        require(root.owner == uid and root.links >= 1, "owner_or_links")
        require(root.mode <= 0o177777 and stat.S_ISDIR(root.mode), "root_type")
        require(not root.mode & 0o7022, "directory_mode")
        require(type(root.access_denied) is bool, "access_result")
        if root.access_denied:
            require(root.mode == stat.S_IFDIR and root.tree_sha256 is None, "inaccessible_root")
        else:
            require(root.mode & 0o500 == 0o500, "unreadable_root")
            require(valid_digest(root.tree_sha256), "tree_digest")
        require(valid_digest(root.metadata_sha256), "metadata_digest")
        roots[root.path] = root
    return roots


def valid_digest(value: str | None) -> bool:
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value) is not None


def check_samples(samples: tuple[Sample, ...], uid: int, previous: int) -> None:
    require(len(samples) >= 2, "insufficient_samples")
    for sample in samples:
        require(type(sample.sequence) is int and sample.sequence == previous + 1, "sample_order")
        require(type(sample.uid) is int and sample.uid == uid > 0, "account")
        require(sample.control_ok is True, "control")
        previous = sample.sequence


def compare_samples(samples: tuple[Sample, ...], registry: Registry, roots: dict[str, Bundle]) -> None:
    for sample in samples:
        compare_registry(registry, parse_registry(sample.registry))
        require(inventory(sample.bundles, sample.uid) == roots, "inventory_drift")


def check_fresh_registration(samples: tuple[Sample, ...], *, expected_uid: int) -> None:
    """Compare observations before introducing an Installer into a new account.

    This checks only supplied registration and inventory samples. It does not
    establish TIS, process, target-directory or data-root absence.
    """
    require(type(expected_uid) is int and expected_uid > 0, "account")
    check_samples(samples, expected_uid, 0)
    registry = parse_registry(samples[0].registry)
    require(registry.contract is not None, "query_coverage")
    require(not registry.input_method.entries and not registry.manager.entries,
            "product_registration")
    compare_samples(samples, registry, {})


def baseline(
    samples: tuple[Sample, ...], frozen: tuple[Bundle, ...]
) -> tuple[Registry, dict[str, Bundle]]:
    require(bool(samples), "missing_baseline")
    first = samples[0]
    check_samples(samples, first.uid, 0)
    registry = parse_registry(first.registry)
    require(registry.contract is not None, "query_coverage")
    # Do not let two equally incomplete directory samples define their own inventory.
    roots = inventory(frozen, first.uid)
    require(all(not root.access_denied for root in roots.values()), "baseline_access")
    inputs = tuple(p for p, root in roots.items() if root.identifier == INPUT_METHOD)
    managers = tuple(p for p, root in roots.items() if root.identifier == MANAGER)
    coverage(registry, inputs, managers)
    require(bool(registry.input_method.entries) and bool(registry.manager.entries), "empty_baseline")
    compare_samples(samples, registry, roots)
    return registry, roots


def check_restoration(
    before: tuple[Sample, ...], restored: tuple[Sample, ...], *, frozen: tuple[Bundle, ...]
) -> None:
    """Also usable after a failed or interrupted trial. Never certifies isolation."""
    registry, roots = baseline(before, frozen)
    # The interruption itself may account for a gap, never gaps within the recovery series.
    require(bool(restored) and type(restored[0].sequence) is int, "missing_restoration")
    require(restored[0].sequence > before[-1].sequence, "sample_order")
    check_samples(restored, before[0].uid, restored[0].sequence - 1)
    compare_samples(restored, registry, roots)


def check_trial(
    before: tuple[Sample, ...],
    isolated: tuple[Sample, ...],
    restored: tuple[Sample, ...],
    *,
    frozen: tuple[Bundle, ...],
    candidate: Bundle,
    targets: tuple[str, ...],
    protected: tuple[str, ...],
) -> None:
    """Test the hypothetical loss of access at individual roots. No mutation or install decision."""
    registry, roots = baseline(before, frozen)
    inventory((candidate,), before[0].uid)
    require(candidate.identifier == INPUT_METHOD and roots.get(candidate.path) == candidate, "candidate")
    require(candidate.path not in registry.input_method.entries, "candidate_listed")
    check_distinct(targets)
    conflicts = {p for p, root in roots.items() if root.identifier == INPUT_METHOD} - {candidate.path}
    require(set(targets) == conflicts, "target_coverage")
    check_distinct(protected)
    require(set(protected) <= roots.keys(), "unknown_protected")
    require(not conflicts.intersection(protected), "protected_root")
    expected = roots.copy()
    for path in targets:
        # A permission change at a parent would also affect siblings such as Manager.
        require(path.startswith("target/") and ".app/" not in path.casefold(), "target_scope")
        expected[path] = replace(roots[path], mode=stat.S_IFDIR, access_denied=True, tree_sha256=None)

    check_samples(isolated, before[0].uid, before[-1].sequence)
    compare_samples(isolated, replace(registry, input_method=Listing((), None)), expected)
    check_samples(restored, before[0].uid, isolated[-1].sequence)
    compare_samples(restored, registry, roots)
