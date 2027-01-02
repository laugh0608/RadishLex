#!/usr/bin/env python3
from __future__ import annotations

import json
import re
import sys
from datetime import date
from graphlib import CycleError, TopologicalSorter
from pathlib import Path
from urllib.parse import unquote

from doc_sync_routes import check_sync_routes
from repository_governance import check_markdown_links, markdown_anchors, markdown_targets


COLLABORATION_DOCS = {"AGENTS.md", "CLAUDE.md"}
CLAUDE_POINTER = "# Claude Code Entry\n\nSee @AGENTS.md\n"
ENTRY_DOCS = {
    "CODE_OF_CONDUCT.md",
    "CONTRIBUTING.md",
    "README.md",
    "SECURITY.md",
    "docs/README.md",
    "docs/status/current.md",
}
REFERENCE_PREFIXES = ("docs/reference/", "docs/archive/", "docs/third-party/", "docs/deprecated/")
ACTIVE_BYTE_BUDGET = 96 * 1024
TOPIC_PAGES = ("docs/status/current.md", "docs/topics.md")
DEVLOG_PREFIX = "docs/devlogs/"
ARCHITECTURE_MAP = "docs/architecture/architecture-map.html"
STANDARDS_DOC = "docs/STANDARDS.md"
VALID_FRONTMATTER_MAINTENANCE = {"frozen", "living", "normative"}
VALID_FRONTMATTER_STATUS = {"open", "partial", "done", "blocked", "closed"}
VALID_FRONTMATTER_PROJECT_LIFECYCLE = {"active", "maintenance", "paused", "frozen"}


def line_count(content: str) -> int:
    if not content:
        return 0
    count = len(content.split("\n"))
    if content.endswith("\n"):
        count -= 1
    return count


def doc_kind(relative_path: str) -> str:
    if relative_path in COLLABORATION_DOCS:
        return "collaboration"
    if relative_path in ENTRY_DOCS or relative_path.endswith("/README.md"):
        return "entry"
    if relative_path.startswith(DEVLOG_PREFIX):
        return "devlog"
    if relative_path.startswith(REFERENCE_PREFIXES):
        return "reference"
    return "active"


def iter_markdown_files(repo_root: Path) -> list[Path]:
    paths = [
        repo_root / "AGENTS.md",
        repo_root / "CLAUDE.md",
        repo_root / "CODE_OF_CONDUCT.md",
        repo_root / "CONTRIBUTING.md",
        repo_root / "README.md",
        repo_root / "SECURITY.md",
    ]
    docs_root = repo_root / "docs"
    if docs_root.is_dir():
        paths.extend(sorted(docs_root.rglob("*.md")))
    return [path for path in paths if path.is_file()]


def collaboration_docs_match(repo_root: Path) -> bool:
    agents_path = repo_root / "AGENTS.md"
    claude_path = repo_root / "CLAUDE.md"
    return (
        agents_path.is_file()
        and claude_path.is_file()
        and claude_path.read_bytes() == CLAUDE_POINTER.encode("utf-8")
    )


def check_architecture_map(repo_root: Path) -> None:
    repo_root = repo_root.resolve()
    page = repo_root / ARCHITECTURE_MAP
    html = page.read_text(encoding="utf-8")
    blocks = re.findall(r'<script type="application/json" id="map-data">(.*?)</script>', html, re.S)
    if len(blocks) != 1:
        raise ValueError("expected one embedded map-data block")
    data = json.loads(blocks[0])
    date.fromisoformat(data["reviewed"])
    nodes = {node["id"]: node for node in data["nodes"]}
    if len(nodes) != len(data["nodes"]) or data["focus"] not in nodes:
        raise ValueError("duplicate node ID or unknown focus node")
    roots = [node for node in nodes.values() if node["parent"] is None]
    if len(roots) != 1:
        raise ValueError("expected one root")

    sources = data["sources"]
    anchors: dict[Path, set[str]] = {}
    for key, source in sources.items():
        href = source["href"]
        path_part, _, fragment = href.partition("#")
        path = Path(unquote(path_part.partition("?")[0]))
        target = (page.parent / path).resolve()
        if not source["title"].strip() or path.is_absolute():
            raise ValueError(f"{key}: expected a title and a relative source link")
        if not target.is_relative_to(repo_root) or not target.is_file():
            raise ValueError(f"{key}: invalid repository source {href}")
        if fragment and target.suffix.lower() == ".md":
            if target not in anchors:
                anchors[target] = markdown_anchors(target.read_text(encoding="utf-8"))
            if unquote(fragment) not in anchors[target]:
                raise ValueError(f"{key}: invalid source anchor {href}")

    for node_id, node in nodes.items():
        has_description = all(node[field].strip() for field in ("title", "stage", "summary"))
        if not re.fullmatch(r"[a-z0-9-]+", node_id) or not has_description:
            raise ValueError(f"{node_id}: missing node identity or description")
        if node["status"] not in data["states"]:
            raise ValueError(f"{node_id}: unknown status {node['status']}")
        evidence = node["sources"]
        if not isinstance(evidence, list) or not evidence or set(evidence).difference(sources):
            raise ValueError(f"{node_id}: invalid evidence references")
        upstream = node["upstream"]
        if not isinstance(upstream, list) or len(upstream) != len(set(upstream)):
            raise ValueError(f"{node_id}: expected a list of distinct upstream IDs")
        if node_id in upstream or set(upstream).difference(nodes):
            raise ValueError(f"{node_id}: invalid upstream references")
        if "path" in node:
            path = Path(node["path"])
            target = (repo_root / path).resolve()
            if path.is_absolute() or not target.is_relative_to(repo_root) or not target.exists():
                raise ValueError(f"{node_id}: invalid implementation path {path}")
        seen = set()
        current = node_id
        while current is not None:
            if current in seen or current not in nodes:
                raise ValueError(f"{node_id}: cycle or missing parent at {current}")
            seen.add(current)
            current = nodes[current]["parent"]

    try:
        TopologicalSorter({k: v["upstream"] for k, v in nodes.items()}).prepare()
    except CycleError as exc:
        raise ValueError(f"upstream cycle: {exc.args[1]}") from exc


def parse_doc_frontmatter(content: str) -> dict[str, str] | None:
    if content.startswith("---\n"):
        rest = content[4:]
    elif content.startswith("---\r\n"):
        rest = content[5:]
    else:
        return None

    fields: dict[str, str] = {}
    closed = False
    for raw_line in rest.splitlines():
        if raw_line == "---":
            closed = True
            break
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#") or raw_line[0] in (" ", "\t"):
            continue
        if ":" not in raw_line:
            continue
        key, raw_value = raw_line.split(":", 1)
        key = key.strip()
        if not key:
            continue
        value = raw_value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in ("'", '"'):
            value = value[1:-1].strip()
        fields[key] = value
    return fields if closed else None


def check_doc_frontmatter(repo_root: Path) -> list[str]:
    errors: list[str] = []
    if not (repo_root / STANDARDS_DOC).is_file():
        errors.append(f"missing required document: {STANDARDS_DOC}")

    docs_root = repo_root / "docs"
    if not docs_root.is_dir():
        return errors

    for full_path in sorted(docs_root.rglob("*.md")):
        if not full_path.is_file():
            continue
        relative_path = full_path.relative_to(repo_root).as_posix()
        content = full_path.read_text(encoding="utf-8")
        fields = parse_doc_frontmatter(content)
        if fields is None:
            continue

        if "maintenance" in fields and fields["maintenance"] not in VALID_FRONTMATTER_MAINTENANCE:
            errors.append(
                f"invalid frontmatter maintenance in {relative_path}: {fields['maintenance']!r}"
            )

        status = fields.get("status")
        if status is not None and status not in VALID_FRONTMATTER_STATUS:
            errors.append(f"invalid frontmatter status in {relative_path}: {status!r}")

        needs_note = status in {"partial", "blocked"}
        if needs_note and not fields.get("statusNote"):
            errors.append(
                f"frontmatter status={status} in {relative_path} requires non-empty statusNote"
            )

        if "statusNote" in fields:
            if "status" not in fields:
                errors.append(f"frontmatter statusNote in {relative_path} requires status")
            if not fields["statusNote"] and not needs_note:
                errors.append(f"frontmatter statusNote in {relative_path} must be non-empty")

        if "authority" in fields and fields["authority"] != "reference":
            errors.append(
                f"invalid frontmatter authority in {relative_path}: {fields['authority']!r}"
            )

        lifecycle = fields.get("projectLifecycle")
        if lifecycle is not None and lifecycle not in VALID_FRONTMATTER_PROJECT_LIFECYCLE:
            errors.append(
                f"invalid frontmatter projectLifecycle in {relative_path}: {lifecycle!r}"
            )

        needs_lifecycle_note = lifecycle in {"paused", "frozen"}
        if needs_lifecycle_note and not fields.get("lifecycleNote"):
            errors.append(
                f"frontmatter projectLifecycle={lifecycle} in {relative_path} requires non-empty lifecycleNote"
            )

        if "lifecycleNote" in fields:
            if "projectLifecycle" not in fields:
                errors.append(
                    f"frontmatter lifecycleNote in {relative_path} requires projectLifecycle"
                )
            if not fields["lifecycleNote"] and not needs_lifecycle_note:
                errors.append(
                    f"frontmatter lifecycleNote in {relative_path} must be non-empty"
                )

    return errors


def check_execution_topics(repo_root: Path) -> list[str]:
    """Compare only the designated sections. Dependency links elsewhere are not tasks."""
    repo_root = repo_root.resolve()
    errors: list[str] = []
    topics: dict[str, set[Path]] = {}
    for relative in TOPIC_PAGES:
        page = repo_root / relative
        if not page.is_file():
            errors.append(f"missing topic page: {relative}")
            continue
        sections = re.split(r"^## 当前执行专题[ \t]*$", page.read_text(encoding="utf-8"), flags=re.M)
        if len(sections) != 2:
            errors.append(f"{relative}: expected one 当前执行专题 section")
            continue
        section = re.split(r"^#{1,2} ", sections[1], maxsplit=1, flags=re.M)[0]
        entries = topics[relative] = set()
        for href in markdown_targets(section):
            path = unquote(href.strip("<>").partition("#")[0].partition("?")[0])
            if not path or ":" in path:
                continue
            target = (page.parent / path).resolve()
            if not target.is_relative_to(repo_root):
                errors.append(f"{relative}: invalid topic path: {href}")
                continue
            name = target.relative_to(repo_root).as_posix()
            if name.startswith(REFERENCE_PREFIXES):
                errors.append(f"{relative}: reference or archive in execution list: {name}")
            if name.startswith("docs/remediation/"):
                entries.add(target)
        if not entries and "暂无执行专题" not in section:
            errors.append(f"{relative}: no remediation links in 当前执行专题")

    if len(topics) == 2:
        current, index = (topics[key] for key in TOPIC_PAGES)
        for path in sorted(current ^ index):
            missing = TOPIC_PAGES[1] if path in current else TOPIC_PAGES[0]
            errors.append(f"{missing}: missing execution topic {path.name}")
    for path in sorted(set().union(*topics.values())):
        if not path.is_file() or path.suffix != ".md":
            errors.append(f"invalid execution topic: {path.name}")
            continue
        fields = parse_doc_frontmatter(path.read_text(encoding="utf-8")) or {}
        if (fields.get("maintenance") not in {"living", "normative"}
                or fields.get("status") in {"done", "closed"} or fields.get("authority") == "reference"):
            errors.append(f"inactive execution topic: {path.name}")
    return errors


def main() -> int:
    repo_root = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parents[1]
    errors: list[str] = []
    warnings: list[str] = []

    if not collaboration_docs_match(repo_root):
        errors.append("CLAUDE.md must match the @AGENTS.md pointer template")

    try:
        check_architecture_map(repo_root)
    except (OSError, ValueError, KeyError, TypeError, AttributeError) as exc:
        errors.append(f"{ARCHITECTURE_MAP}: {exc}")

    errors.extend(check_doc_frontmatter(repo_root))
    errors.extend(check_execution_topics(repo_root))
    errors.extend(check_sync_routes(repo_root))
    documents = iter_markdown_files(repo_root)
    errors.extend(check_markdown_links(repo_root, documents))

    for full_path in documents:
        relative_path = full_path.relative_to(repo_root).as_posix()
        content = full_path.read_text(encoding="utf-8")
        lines = line_count(content)
        chars = len(content)
        kind = doc_kind(relative_path)

        if kind == "collaboration":
            if chars > 8000:
                errors.append(f"{relative_path}: collaboration doc has {chars} chars, over 8000 hard limit")
            elif chars > 7000:
                warnings.append(f"{relative_path}: collaboration doc has {chars} chars, over 7000 target budget")
        elif kind == "entry":
            if lines > 180:
                errors.append(f"{relative_path}: entry document has {lines} lines, over 180 line hard limit")
            elif chars > 10000:
                warnings.append(f"{relative_path}: entry document has {chars} chars, over 10000 char target budget")
        elif kind == "active":
            if full_path.stat().st_size > ACTIVE_BYTE_BUDGET:
                warnings.append(f"{relative_path}: active document over 96 KiB target budget")
            if lines > 800:
                errors.append(f"{relative_path}: active document has {lines} lines, over 800 line hard limit")
            elif lines > 500:
                warnings.append(f"{relative_path}: active document has {lines} lines, over 500 line target budget")
        elif kind in {"devlog", "reference"}:
            if lines > 1200:
                warnings.append(f"{relative_path}: {kind} document has {lines} lines; consider splitting or indexing it")

    if warnings:
        print("Documentation budget warnings:", file=sys.stderr)
        for warning in warnings:
            print(warning, file=sys.stderr)

    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        return 1

    if warnings:
        print("Documentation budget check passed with warnings.")
    else:
        print("Documentation budget check passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
