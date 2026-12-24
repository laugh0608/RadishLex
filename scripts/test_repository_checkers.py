#!/usr/bin/env python3
from __future__ import annotations

import importlib.util
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import ModuleType


SCRIPTS_ROOT = Path(__file__).resolve().parent


def load_script_module(name: str, filename: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, SCRIPTS_ROOT / filename)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load checker module: {filename}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


check_docs = load_script_module("radishlex_check_docs", "check-docs.py")
check_text_files = load_script_module("radishlex_check_text_files", "check-text-files.py")


class CheckerFixture(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.repo_root = Path(self.temporary_directory.name)

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def write(self, relative_path: str, content: str = "# Fixture\n") -> None:
        path = self.repo_root / relative_path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")


class DocumentationCheckerTests(CheckerFixture):
    def test_architecture_map_requires_connected_nodes_and_local_evidence(self) -> None:
        self.write("docs/status/current.md")
        root = dict(id="root", parent=None, title="Root", stage="M0", summary="Fixture",
                    status="Planned", upstream=[], sources=["current"])
        child = dict(root, id="child", parent="root", upstream=["root"])
        data = dict(reviewed="2026-11-29", focus="root", states={"Planned": "Planned"},
                    sources={"current": {"title": "Current", "href": "../status/current.md"}})

        def write_map(nodes: list[dict]) -> None:
            self.write(check_docs.ARCHITECTURE_MAP,
                       '<script type="application/json" id="map-data">' +
                       json.dumps(dict(data, nodes=nodes)) + '</script>\n')

        write_map([root, child])
        check_docs.check_architecture_map(self.repo_root)
        for change in ({"id": "root"}, {"parent": "child"}, {"parent": "missing"},
                       {"upstream": ["missing"]}, {"sources": ["missing"]}, {"status": "Unknown"}):
            with self.subTest(change=change):
                write_map([root, dict(child, **change)])
                with self.assertRaises(ValueError):
                    check_docs.check_architecture_map(self.repo_root)

        write_map([dict(root, upstream=["child"]), child])
        with self.assertRaisesRegex(ValueError, "upstream cycle"):
            check_docs.check_architecture_map(self.repo_root)

        data["sources"]["current"]["href"] += "#%E8%BF%9B%E5%BA%A6"
        write_map([root, child])
        with self.assertRaisesRegex(ValueError, "invalid source anchor"):
            check_docs.check_architecture_map(self.repo_root)
        self.write("docs/status/current.md", "# 进度\n")
        check_docs.check_architecture_map(self.repo_root)
        (self.repo_root / "docs/status/current.md").unlink()
        with self.assertRaisesRegex(ValueError, "invalid repository source"):
            check_docs.check_architecture_map(self.repo_root)

    def test_execution_topics_compare_only_active_sections_by_file(self) -> None:
        heading = "## 当前执行专题\n"
        current = heading + "[first](../remediation/a.md#one) [again](../remediation/a.md#two)\n"
        index = heading + "[first](remediation/a.md)\n"
        self.write("docs/remediation/a.md", "---\nmaintenance: living\n---\n# One\n## Two\n")
        self.write("docs/status/current.md", current + "## 后续\n[next](../remediation/b.md)\n")
        self.write("docs/topics.md", index + "## 参考\n[old](archive/old.md)\n")
        self.assertEqual(check_docs.check_execution_topics(self.repo_root), [])

        self.write("docs/remediation/b.md", "---\nmaintenance: normative\n---\n")
        for page, text, missing in (
            ("docs/topics.md", index + "[new](remediation/b.md)", "docs/status/current.md"),
            ("docs/status/current.md", current + "[new](../remediation/b.md)", "docs/topics.md"),
        ):
            with self.subTest(page=page):
                previous = (self.repo_root / page).read_text(encoding="utf-8")
                self.write(page, text)
                self.assertEqual(check_docs.check_execution_topics(self.repo_root),
                                 [f"{missing}: missing execution topic b.md"])
                self.write(page, previous)

    def test_execution_topics_reject_retired_or_reference_material(self) -> None:
        heading = "## 当前执行专题\n"
        self.write("docs/status/current.md", heading + "[task](../remediation/task.md)\n")
        self.write("docs/topics.md", heading + "[task](remediation/task.md)\n")
        for field in ("status: closed", "status: done", "maintenance: frozen", "authority: reference"):
            with self.subTest(field=field):
                fields = field if field.startswith("maintenance:") else "maintenance: living\n" + field
                self.write("docs/remediation/task.md", f"---\n{fields}\n---\n")
                self.assertEqual(check_docs.check_execution_topics(self.repo_root),
                                 ["inactive execution topic: task.md"])
        self.write("docs/topics.md", heading + "[old](archive/task.md)\n")
        self.assertIn("reference or archive", check_docs.check_execution_topics(self.repo_root)[0])

    def test_execution_topics_require_sections_even_when_paused(self) -> None:
        self.assertEqual(len(check_docs.check_execution_topics(self.repo_root)), 2)
        for page in check_docs.TOPIC_PAGES:
            self.write(page, "## 当前执行专题\n暂无执行专题\n")
        self.assertEqual(check_docs.check_execution_topics(self.repo_root), [])
        self.write("docs/topics.md", "## 当前执行专题\n## 当前执行专题\n")
        self.assertIn("expected one", check_docs.check_execution_topics(self.repo_root)[0])

    def test_root_community_documents_are_entry_documents_and_are_scanned(self) -> None:
        root_documents = (
            "AGENTS.md",
            "CLAUDE.md",
            "CODE_OF_CONDUCT.md",
            "CONTRIBUTING.md",
            "README.md",
            "SECURITY.md",
        )
        for relative_path in root_documents:
            self.write(relative_path)
        self.write("docs/README.md")

        scanned = {
            path.relative_to(self.repo_root).as_posix()
            for path in check_docs.iter_markdown_files(self.repo_root)
        }

        self.assertTrue(set(root_documents).issubset(scanned))
        for relative_path in ("CODE_OF_CONDUCT.md", "CONTRIBUTING.md", "SECURITY.md"):
            self.assertEqual(check_docs.doc_kind(relative_path), "entry")

    def test_collaboration_documents_must_use_claude_pointer(self) -> None:
        self.write("AGENTS.md", "# Shared\n")
        self.write("CLAUDE.md", check_docs.CLAUDE_POINTER)

        self.assertTrue(check_docs.collaboration_docs_match(self.repo_root))

        self.write("CLAUDE.md", "# Shared\n")

        self.assertFalse(check_docs.collaboration_docs_match(self.repo_root))

    def test_doc_frontmatter_validates_controlled_values_and_standards_presence(self) -> None:
        self.assertEqual(
            check_docs.check_doc_frontmatter(self.repo_root),
            [f"missing required document: {check_docs.STANDARDS_DOC}"],
        )

        self.write("docs/STANDARDS.md", "---\nmaintenance: normative\n---\n# Standards\n")
        self.write("README.md", "---\nmaintenance: invalid\n---\n")
        self.write("docs/plain.md", "# Plain\n")
        self.write("docs/unclosed.md", "---\nmaintenance: invalid\n")
        self.write(
            "docs/valid.md",
            "---\nmaintenance: living\nstatus: partial\nstatusNote: waiting\nauthority: reference\n---\n",
        )
        self.assertEqual(check_docs.check_doc_frontmatter(self.repo_root), [])

        self.write(
            "docs/invalid.md",
            "---\nmaintenance: draft\nstatus: blocked\nauthority: custom\n---\n",
        )
        self.write("docs/orphan-note.md", '---\nstatusNote: ""\n---\n')
        self.write("docs/bad-status.md", "---\nstatus: wip\n---\n")

        errors = check_docs.check_doc_frontmatter(self.repo_root)
        self.assertEqual(len(errors), 6, errors)
        self.assertTrue(any("invalid frontmatter maintenance" in error for error in errors))
        self.assertTrue(any("invalid frontmatter status" in error for error in errors))
        self.assertTrue(any("status=blocked" in error for error in errors))
        self.assertTrue(any("invalid frontmatter authority" in error for error in errors))
        self.assertTrue(any("requires status" in error for error in errors))
        self.assertTrue(any("must be non-empty" in error for error in errors))


class TextCheckerTests(CheckerFixture):
    def test_repository_files_include_tracked_and_untracked_but_not_ignored_files(self) -> None:
        subprocess.run(
            ["git", "init", "--quiet"],
            cwd=self.repo_root,
            check=True,
            capture_output=True,
            text=True,
        )
        self.write(".gitignore", "ignored.md\n")
        self.write("tracked.md")
        self.write("untracked.md")
        self.write("ignored.md")
        subprocess.run(
            ["git", "add", ".gitignore", "tracked.md"],
            cwd=self.repo_root,
            check=True,
            capture_output=True,
            text=True,
        )

        paths = {
            path.as_posix()
            for path in check_text_files.repository_files(self.repo_root)
        }

        self.assertIn("tracked.md", paths)
        self.assertIn("untracked.md", paths)
        self.assertNotIn("ignored.md", paths)


if __name__ == "__main__":
    unittest.main()
