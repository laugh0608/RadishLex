#!/usr/bin/env python3
from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from doc_sync_routes import API, DOC, check_sync_routes


HANDLER = API / "handler.go"
ROOT = Path(__file__).resolve().parents[1]


class SyncRouteTests(unittest.TestCase):
    """Mutate copies of the two sources of truth, without a second route catalogue."""

    def setUp(self) -> None:
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        for file in (DOC, API / "errors.go", HANDLER):
            target = self.root / file
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes((ROOT / file).read_bytes())

    def replace(self, file: Path, before: str, after: str) -> None:
        path = self.root / file
        source = path.read_text(encoding="utf-8")
        self.assertIn(before, source)
        path.write_text(source.replace(before, after, 1), encoding="utf-8")

    def test_current_contract(self) -> None:
        self.assertEqual(check_sync_routes(self.root), [])

    def test_path_parameters_and_queries_do_not_change_routes(self) -> None:
        self.replace(DOC, "{key_epoch}?wrapping_key_id=...", "{epoch}")
        self.assertEqual(check_sync_routes(self.root), [])

    def test_documented_method_change_reports_both_directions(self) -> None:
        self.replace(DOC, "`POST /api/v1/domains`", "`GET /api/v1/domains`")
        self.assertEqual(check_sync_routes(self.root), [
            f"{DOC}: undocumented Go route: POST /api/v1/domains",
            f"{DOC}: no Go route for: GET /api/v1/domains",
        ])

    def test_go_literal_path_change_reports_both_directions(self) -> None:
        self.replace(HANDLER, 'parts[1] == "state"', 'parts[1] == "status"')
        self.assertEqual(check_sync_routes(self.root), [
            f"{DOC}: undocumented Go route: GET /api/v1/domains/{{}}/status",
            f"{DOC}: no Go route for: GET /api/v1/domains/{{}}/state",
        ])

    def test_method_switch_keeps_both_verbs(self) -> None:
        self.replace(HANDLER, "case http.MethodPost:", "case http.MethodPut:")
        self.assertEqual(check_sync_routes(self.root), [
            f"{DOC}: undocumented Go route: PUT /api/v1/domains/{{}}/join-requests",
            f"{DOC}: no Go route for: POST /api/v1/domains/{{}}/join-requests",
        ])

    def test_dto_reference_cannot_replace_missing_declaration(self) -> None:
        self.replace(DOC, "`GET /api/v1/domains/{domain_id}/objects`", "")
        self.assertEqual(check_sync_routes(self.root), [
            f"{DOC}: undocumented Go route: GET /api/v1/domains/{{}}/objects",
        ])

    def test_matching_changes_on_both_sides_are_accepted(self) -> None:
        self.replace(HANDLER, 'parts[1] == "state"', 'parts[1] == "status"')
        self.replace(DOC, "/domains/{domain_id}/state`", "/domains/{domain_id}/status`")
        self.assertEqual(check_sync_routes(self.root), [])

    def test_stale_dto_reference(self) -> None:
        self.replace(DOC, "调用 `GET /api/v1/domains/{domain_id}/objects`",
                     "调用 `GET /api/v1/domains/{domain_id}/legacy`")
        self.assertEqual(check_sync_routes(self.root), [
            f"{DOC}: no Go route for: GET /api/v1/domains/{{}}/legacy",
        ])

    def test_stale_documented_endpoint(self) -> None:
        self.replace(DOC, "### 同步域", "### 同步域\n\n`POST /api/v1/domains/{id}/heartbeat`")
        self.assertEqual(check_sync_routes(self.root), [
            f"{DOC}: no Go route for: POST /api/v1/domains/{{}}/heartbeat",
        ])

    def test_missing_dispatch_and_unrecognised_guard_fail_closed(self) -> None:
        for before, after in (
            ("case domainStateRoute:", "case unknownRoute:"),
            ("if r.Method != http.MethodGet {", 'if r.Method != "GET" {'),
        ):
            with self.subTest(before=before):
                self.replace(HANDLER, before, after)
                self.assertIn("sync route check failed", check_sync_routes(self.root)[0])
                self.replace(HANDLER, after, before)

    def test_empty_sources_are_errors(self) -> None:
        for file in (HANDLER, API / "errors.go", DOC):
            with self.subTest(file=file):
                (self.root / file).write_bytes(b"")
                self.assertIn("sync route check failed", check_sync_routes(self.root)[0])
                (self.root / file).write_bytes((ROOT / file).read_bytes())


if __name__ == "__main__":
    unittest.main()
