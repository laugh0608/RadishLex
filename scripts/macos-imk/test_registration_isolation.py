"""Synthetic registration and permission observations. No system, bundle or file operations."""
from __future__ import annotations

import itertools
import json
import stat
import sys
import unittest
from dataclasses import replace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import registration_isolation as isolation

OLD = "target/native/Old.app"
ADHOC = "target/product/Components/Input.app"
COPY = "target/copy/Components/Input.app"
HIDDEN = "target/unlisted/Input.app"
SIGNED = "target/signed/Input.app"
PEER = "target/product/Components/Manager.app"
DEFAULT = "apps/manager/Release/Manager.app"
DEMO = "target/contract/Contract.app"
TARGETS = (OLD, ADHOC, COPY, HIDDEN)
VISIBLE = (OLD, ADHOC, COPY)
MANAGERS = (DEFAULT, isolation.ARCHIVE, PEER)


def location(path: str) -> dict:
    if path == isolation.ARCHIVE:
        return {"scope": path}
    return {"scope": "repository", "relative": path}


def listing(identifier: str, entries: tuple[str, ...]) -> dict:
    return {
        "id": identifier,
        "entries": [location(path) for path in entries],
        "preferred": location(entries[0]) if entries else {"scope": "unresolved"},
    }


def snapshot(inputs=VISIBLE, managers=MANAGERS, contract=()) -> bytes:
    return json.dumps({
        "input_method": listing(isolation.INPUT_METHOD, inputs),
        "manager": listing(isolation.MANAGER, managers),
        "contract": listing(isolation.CONTRACT, contract),
    }).encode()


def alternate(raw: bytes, query: str, **changes) -> bytes:
    values = json.loads(raw)
    values[query].update(changes)
    return json.dumps(values).encode()


def bundle(number: int, path: str) -> isolation.Bundle:
    # Equal tree hashes for two different directories must not collapse their identity.
    content = 2 if path == COPY else number
    return isolation.Bundle(
        path, isolation.MANAGER if path in MANAGERS else isolation.INPUT_METHOD,
        3, number, 501, 20, stat.S_IFDIR | 0o755, 3, "a" * 64, f"{content:064x}",
    )


def changed(sample: isolation.Sample, original: str, **changes) -> isolation.Sample:
    assert sum(b.path == original for b in sample.bundles) == 1
    return replace(sample, bundles=tuple(
        replace(b, **changes) if b.path == original else b for b in sample.bundles
    ))


class FreshRegistrationTests(unittest.TestCase):
    def setUp(self):
        self.first = isolation.Sample(1, 501, True, snapshot((), ()), ())
        self.second = replace(self.first, sequence=2)

    def test_empty_registration_does_not_relax_existing_account_rules(self):
        pair = (self.first, self.second)
        isolation.check_fresh_registration(pair, expected_uid=501)
        with self.assertRaisesRegex(isolation.Rejected, "empty_baseline"):
            isolation.baseline(pair, ())

    def test_product_or_unlisted_inventory_in_either_sample_stops(self):
        for change in (
            {"registry": snapshot((OLD,), ())}, {"registry": snapshot((), MANAGERS)},
            {"bundles": (bundle(7, HIDDEN),)},
            {"registry": alternate(snapshot((), ()), "manager", preferred=location(DEFAULT))},
        ):
            for pair in ((replace(self.first, **change), self.second),
                         (self.first, replace(self.second, **change))):
                with self.subTest(change=change), self.assertRaises(isolation.Rejected):
                    isolation.check_fresh_registration(pair, expected_uid=501)

    def test_missing_control_account_or_order_cannot_qualify_as_empty(self):
        for pair in ((), (self.first,), (self.first, self.first),
                     (self.first, replace(self.second, control_ok=False)),
                     (self.first, replace(self.second, uid=502))):
            with self.assertRaises(isolation.Rejected):
                isolation.check_fresh_registration(pair, expected_uid=501)
        for uid in (502, 501.0, True):
            with self.assertRaises(isolation.Rejected):
                isolation.check_fresh_registration((self.first, self.second), expected_uid=uid)

    def test_contract_query_is_independent_and_must_be_stable(self):
        contract = snapshot((), (), (DEMO,))
        first = replace(self.first, registry=contract)
        isolation.check_fresh_registration((first, replace(self.second, registry=contract)),
                                          expected_uid=501)
        with self.assertRaises(isolation.Rejected):
            isolation.check_fresh_registration((first, self.second), expected_uid=501)
        values = json.loads(self.first.registry)
        del values["contract"]
        with self.assertRaisesRegex(isolation.Rejected, "query_coverage"):
            isolation.check_fresh_registration(
                (replace(first, registry=json.dumps(values).encode()), self.second), expected_uid=501
            )


class QueryTests(unittest.TestCase):
    def test_historical_pair_stays_distinct_from_three_queries(self):
        data = json.loads(snapshot())
        del data["contract"]
        old = isolation.parse_registry(json.dumps(data).encode())
        self.assertIsNone(old.contract)
        with self.assertRaisesRegex(isolation.Rejected, "query_coverage"):
            isolation.compare_registry(old, isolation.parse_registry(snapshot()))

    def test_disk_coverage_includes_unlisted_copies_and_shared_parent(self):
        result = isolation.coverage(
            isolation.parse_registry(snapshot()), TARGETS + (SIGNED,), (PEER, DEFAULT)
        )
        self.assertEqual(result.unlisted_inputs, {HIDDEN, SIGNED})
        self.assertEqual(result.unlisted_managers, set())
        self.assertEqual(result.shared_parents, {"target/product/Components"})

    def test_known_archive_url_is_only_an_opaque_manager_entry(self):
        registry = isolation.parse_registry(snapshot())
        self.assertEqual(registry.manager.entries[1], isolation.ARCHIVE)
        for raw in (
            snapshot(inputs=(OLD, isolation.ARCHIVE)),
            snapshot(managers=(isolation.ARCHIVE, PEER)),
            snapshot(managers=(DEFAULT, isolation.ARCHIVE, isolation.ARCHIVE)),
            alternate(snapshot(), "manager", entries=[{"scope": isolation.ARCHIVE, "relative": PEER}]),
        ):
            with self.assertRaises(isolation.Rejected):
                isolation.parse_registry(raw)

    def test_malformed_and_ambiguous_query_evidence(self):
        bad = (
            b"\xff", b"{}", b"[]", b'{"input_method":{},"input_method":{}}',
            snapshot().replace(b'"scope":', b'"scope":"unknown","scope":', 1),
            snapshot() + b"{}", snapshot(inputs=(OLD, OLD)), snapshot(inputs=(DEFAULT,)),
            snapshot(contract=(OLD,)), snapshot(inputs=(OLD, "target/native/old.app")),
            alternate(snapshot(), "manager", id=isolation.INPUT_METHOD),
            alternate(snapshot(), "input_method", entries=None),
            alternate(snapshot(), "input_method", preferred={"scope": "unresolved"}),
            alternate(snapshot(), "manager", preferred=location(DEMO)),
            alternate(snapshot(), "contract", preferred=location(DEMO)),
            alternate(snapshot(), "manager", unknown={}),
        )
        for i, raw in enumerate(bad):
            with self.subTest(i=i), self.assertRaises(isolation.Rejected):
                isolation.parse_registry(raw)

    def test_unsafe_or_unknown_urls_fail_closed(self):
        for scope in ("trash", "unknown", "user_slot", "system_slot", "other_archive_url", "unsafe"):
            raw = alternate(snapshot(), "input_method", entries=[{"scope": scope}])
            with self.assertRaisesRegex(isolation.Rejected, "scope"):
                isolation.parse_registry(raw)
        for name in (
            "/target/a.app", "target/../a.app", "target/./a.app", "target//a.app",
            "target/unsafe\\a.app", "target/\na.app", "Library/a.app", "target/Components",
        ):
            with self.subTest(name=name), self.assertRaisesRegex(isolation.Rejected, "repository_path"):
                isolation.parse_registry(snapshot(inputs=(name,)))

    def test_unknown_disk_or_url_identity(self):
        for inputs in (VISIBLE[:-1], VISIBLE + (OLD,), VISIBLE + (OLD + "/inner.app",),
                       VISIBLE + ("target/NATIVE/Extra.app",),
                       VISIBLE + ("target/é.app", "target/e\u0301.app")):
            with self.assertRaises(isolation.Rejected):
                isolation.coverage(isolation.parse_registry(snapshot()), inputs, (PEER, DEFAULT))
        with self.assertRaisesRegex(isolation.Rejected, "unaccounted_url"):
            isolation.coverage(isolation.parse_registry(snapshot()), TARGETS, (PEER,))

    def test_equal_32_count_and_same_default_can_hide_a_substitution(self):
        paths = tuple(f"target/sample{i}/Input.app" for i in range(32))
        replaced = paths[:1] + (HIDDEN,) + paths[1:-1]
        baseline = isolation.parse_registry(snapshot(inputs=paths))
        shifted = isolation.parse_registry(snapshot(inputs=replaced))
        self.assertEqual(baseline.input_method.preferred, shifted.input_method.preferred)
        self.assertEqual(len(shifted.input_method.entries), 32)
        with self.assertRaisesRegex(isolation.Rejected, "input_method_membership"):
            isolation.compare_registry(baseline, shifted)


class ReplayTests(unittest.TestCase):
    def setUp(self):
        roots = tuple(bundle(i, path) for i, path in enumerate(TARGETS + (PEER, DEFAULT, SIGNED), 1))
        self.frozen = roots
        start = isolation.Sample(1, 501, True, snapshot(), roots)
        self.before = (start, replace(start, sequence=2, bundles=roots[::-1]))
        limited = replace(start, sequence=3, registry=snapshot(inputs=()))
        for name in TARGETS:
            limited = changed(limited, name, mode=stat.S_IFDIR, tree_sha256=None, access_denied=True)
        self.isolated = (limited, replace(limited, sequence=4))
        self.restored = (replace(start, sequence=5), replace(start, sequence=6))
        self.candidate = roots[-1]

    def trial(self, **overrides):
        args = dict(before=self.before, isolated=self.isolated, restored=self.restored, frozen=self.frozen,
                    candidate=self.candidate, targets=TARGETS, protected=(SIGNED, PEER, DEFAULT))
        isolation.check_trial(**{**args, **overrides})

    def test_complete_synthetic_trial_and_separate_restoration(self):
        self.trial()
        isolation.check_restoration(self.before, self.restored, frozen=self.frozen)

    def test_consistently_missing_unlisted_copy_fails_against_frozen_inventory(self):
        def omit(sample):
            return replace(sample, bundles=tuple(b for b in sample.bundles if b.path != HIDDEN))

        before = tuple(map(omit, self.before))
        restored = tuple(map(omit, self.restored))
        with self.assertRaisesRegex(isolation.Rejected, "inventory_drift"):
            isolation.check_restoration(before, restored, frozen=self.frozen)
        with self.assertRaisesRegex(isolation.Rejected, "inventory_drift"):
            self.trial(before=before, restored=restored, targets=VISIBLE)

    def test_nested_packaged_input_is_not_a_standalone_target(self):
        path = "target/Installer.app/Contents/Payload/Input.app"
        samples = tuple(changed(s, HIDDEN, path=path) for s in self.before)
        with self.assertRaisesRegex(isolation.Rejected, "target_scope"):
            self.trial(before=samples, frozen=samples[0].bundles, targets=VISIBLE + (path,))

    def test_path_selection_is_exhaustive_and_never_targets_an_ancestor(self):
        for wrong in (
            VISIBLE, TARGETS[:-2] + (HIDDEN,), TARGETS + (OLD,), TARGETS + (SIGNED,),
            TARGETS + (PEER,), TARGETS + ("target/product/Components",), TARGETS + (DEMO,),
            TARGETS + (isolation.ARCHIVE,),
        ):
            with self.subTest(targets=wrong), self.assertRaises(isolation.Rejected):
                self.trial(targets=wrong)
        with self.assertRaisesRegex(isolation.Rejected, "protected_root"):
            self.trial(protected=(HIDDEN,))
        with self.assertRaisesRegex(isolation.Rejected, "unknown_protected"):
            self.trial(protected=("target/unknown.app",))

    def test_candidate_pin_cannot_be_replaced_or_assumed_invisible(self):
        with self.assertRaisesRegex(isolation.Rejected, "candidate"):
            self.trial(candidate=replace(self.candidate, tree_sha256="c" * 64))
        listed = tuple(replace(s, registry=snapshot(inputs=VISIBLE + (SIGNED,))) for s in self.before)
        with self.assertRaisesRegex(isolation.Rejected, "candidate_listed"):
            self.trial(before=listed)

    def test_all_partial_isolation_and_recovery_combinations(self):
        # Even if the public queries show exactly what was expected in both phases,
        # a single missed transition at an unlisted or same-content copy must fail.
        def combinations(phase):
            for flags in itertools.product((False, True), repeat=len(TARGETS)):
                denied = {p for p, flag in zip(TARGETS, flags) if flag}
                roots = tuple(
                    replace(root, mode=stat.S_IFDIR, tree_sha256=None, access_denied=True)
                    if root.path in denied else root
                    for root in self.frozen
                )
                yield denied, tuple(replace(s, bundles=roots) for s in phase)

        for blocked, during in combinations(self.isolated):
            for remaining, after in combinations(self.restored):
                with self.subTest(blocked=blocked, remaining=remaining):
                    if blocked == set(TARGETS) and not remaining:
                        self.trial(isolated=during, restored=after)
                    else:
                        with self.assertRaises(isolation.Rejected):
                            self.trial(isolated=during, restored=after)

    def test_missing_failed_or_replayed_observations(self):
        for key, phase in (("before", self.before), ("isolated", self.isolated), ("restored", self.restored)):
            a, b = phase
            for wrong in ((), (a,), (a, a), (b, a), (a, replace(b, control_ok=False)),
                          (replace(a, uid=0), b), (a, replace(b, uid=502))):
                with self.subTest(phase=key), self.assertRaises(isolation.Rejected):
                    self.trial(**{key: wrong})
        with self.assertRaisesRegex(isolation.Rejected, "sample_order"):
            self.trial(restored=(replace(self.restored[0], sequence=4), self.restored[1]))
        with self.assertRaisesRegex(isolation.Rejected, "sample_order"):
            self.trial(restored=(self.restored[0], replace(self.restored[1], sequence=7)))

    def test_stale_listing_backfill_or_visible_candidate_blocks_isolation(self):
        for entries in (VISIBLE, (OLD,), (HIDDEN,), (SIGNED,), ("target/new/Input.app",)):
            a, b = self.isolated
            with self.assertRaisesRegex(isolation.Rejected, "input_method_membership"):
                self.trial(isolated=(replace(a, registry=snapshot(inputs=entries)), b))

    def test_no_inferred_access_loss_from_mode_or_listing(self):
        a, b = self.isolated
        for change in ({"access_denied": False}, {"tree_sha256": "f" * 64},
                       {"mode": stat.S_IFDIR | 0o755}, {"inode": 888}):
            with self.assertRaises(isolation.Rejected):
                self.trial(isolated=(changed(a, HIDDEN, **change), b))
        with self.assertRaisesRegex(isolation.Rejected, "inventory_drift"):
            self.trial(isolated=(replace(a, bundles=self.before[0].bundles), b))

    def test_sibling_manager_and_source_are_protected_during_isolation(self):
        a, b = self.isolated
        for path in (PEER, DEFAULT, SIGNED):
            altered = changed(a, path, mode=stat.S_IFDIR, tree_sha256=None, access_denied=True)
            with self.assertRaisesRegex(isolation.Rejected, "inventory_drift"):
                self.trial(isolated=(altered, b))
        for raw in (snapshot(inputs=(), managers=(DEFAULT, PEER)), snapshot(inputs=(), contract=(DEMO,))):
            with self.assertRaisesRegex(isolation.Rejected, "membership"):
                self.trial(isolated=(a, replace(b, registry=raw)))

    def test_every_order_and_independent_default_matters(self):
        for name, paths in (("input_method", VISIBLE), ("manager", MANAGERS)):
            for entries in itertools.permutations(paths):
                for selected in paths:
                    if entries == paths and selected == paths[0]:
                        continue
                    raw = alternate(snapshot(), name, entries=[location(p) for p in entries],
                                    preferred=location(selected))
                    a, b = self.restored
                    with self.subTest(name=name, entries=entries, selected=selected):
                        with self.assertRaises(isolation.Rejected):
                            self.trial(restored=(a, replace(b, registry=raw)))

    def test_recovery_checks_each_root_and_unlisted_content(self):
        a, b = self.restored
        for path in (OLD, HIDDEN, COPY, PEER, SIGNED):
            for field, value in (
                ("device", 4), ("inode", 999), ("owner", 502), ("group", 30), ("links", 5),
                ("mode", stat.S_IFDIR | 0o700), ("tree_sha256", "f" * 64),
                ("metadata_sha256", "1" * 64), ("identifier", isolation.CONTRACT),
            ):
                with self.subTest(path=path, field=field), self.assertRaises(isolation.Rejected):
                    altered = changed(a, path, **{field: value})
                    isolation.check_restoration(self.before, (altered, b), frozen=self.frozen)

    def test_incomplete_or_unsafe_baseline_cannot_validate_itself(self):
        for field, value in (
            ("owner", 502), ("group", -1), ("inode", 1), ("inode", 0), ("device", True),
            ("mode", stat.S_IFLNK | 0o755), ("mode", stat.S_IFDIR | 0o777), ("links", 0),
            ("tree_sha256", None), ("metadata_sha256", "bad"), ("access_denied", None),
        ):
            before = tuple(changed(s, HIDDEN, **{field: value}) for s in self.before)
            with self.subTest(field=field), self.assertRaises(isolation.Rejected):
                restored = tuple(replace(s, sequence=s.sequence + 4) for s in before)
                isolation.check_restoration(before, restored, frozen=before[0].bundles)

    def test_partial_recovery_then_late_success_never_erases_failure(self):
        a, b = self.restored
        partial = changed(a, OLD, mode=stat.S_IFDIR, tree_sha256=None, access_denied=True)
        for failed in (partial, replace(a, bundles=a.bundles[:-1]),
                       replace(a, registry=snapshot(inputs=VISIBLE[:-1]))):
            with self.assertRaises(isolation.Rejected):
                isolation.check_restoration(self.before, (failed, b), frozen=self.frozen)
            with self.assertRaises(isolation.Rejected):
                self.trial(restored=(failed, b))

    def test_interruption_can_be_assessed_without_claiming_isolation(self):
        with self.assertRaisesRegex(isolation.Rejected, "insufficient_samples"):
            self.trial(isolated=self.isolated[:1])
        isolation.check_restoration(self.before, self.restored, frozen=self.frozen)


if __name__ == "__main__":
    unittest.main()
