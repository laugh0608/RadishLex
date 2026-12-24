#!/usr/bin/env python3
from __future__ import annotations

import html
import re
from collections.abc import Iterator
from pathlib import Path
from urllib.parse import unquote


INLINE_MARKDOWN_LINK = re.compile(
    r"!?\[([^\]]*)\]\(([^)\s]+)(?:\s+['\"][^'\"]*['\"])?\)"
)
REFERENCE_MARKDOWN_LINK = re.compile(r"^\s{0,3}\[(?!\^)[^\]]+\]:\s*(\S+)")
REMOTE_LINK_PREFIXES = ("/", "http://", "https://", "mailto:")
FENCE = re.compile(r"^\s*(?:>\s*)*(`{3,}|~{3,})(.*)$")
CODE_SPAN = re.compile(r"(?<!`)(`+)(?!`).*?(?<!`)\1(?!`)")
EXPLICIT_ANCHOR = re.compile(r"""<a\b[^>]*?\s(?:id|name)\s*=\s*(["'])([^"']+)\1""", re.I)


def _relative(repo_root: Path, path: Path) -> str:
    full_path = path if path.is_absolute() else repo_root / path
    return full_path.relative_to(repo_root).as_posix()


def _markdown_lines(content: str) -> Iterator[str]:
    """Ignore fenced examples, including shorter fences nested inside them."""
    fence: str | None = None
    for line in content.splitlines():
        marker = FENCE.match(line)
        if marker and not (marker[1].startswith("`") and "`" in marker[2]):
            if fence is None:
                fence = marker[1]
            elif marker[1].startswith(fence) and not marker[2].strip():
                fence = None
            continue
        if fence is None:
            yield line


def markdown_anchors(content: str) -> set[str]:
    """Collect GitHub-style ATX heading slugs and explicit HTML anchors."""
    anchors: set[str] = set()
    headings: dict[str, int] = {}
    for line in _markdown_lines(content):
        for match in EXPLICIT_ANCHOR.finditer(CODE_SPAN.sub(" ", line)):
            anchors.add(html.unescape(match[2]))

        heading = re.match(r"^ {0,3}#{1,6}[ \t]+(.+)", line)
        if not heading:
            continue
        title = re.sub(r"[ \t]+#+$", "", heading[1].strip())
        title = INLINE_MARKDOWN_LINK.sub(r"\1", title)
        title = html.unescape(re.sub(r"<[^>]+>", "", title))
        base = re.sub(r"[^\w -]", "", title.lower()).replace(" ", "-")
        slug = base
        suffix = headings.get(base, 0)
        while slug in headings:
            suffix += 1
            slug = f"{base}-{suffix}"
        headings[base] = suffix
        headings[slug] = 0
    return anchors.union(headings)


def markdown_targets(content: str) -> list[str]:
    targets: list[str] = []
    for line in _markdown_lines(content):
        line = CODE_SPAN.sub(" ", line)
        targets.extend(match[2] for match in INLINE_MARKDOWN_LINK.finditer(line))
        reference = REFERENCE_MARKDOWN_LINK.match(line)
        if reference is not None:
            targets.append(reference.group(1))

    return targets


def check_markdown_links(repo_root: Path, paths: list[Path]) -> list[str]:
    errors: list[str] = []
    resolved_root = repo_root.resolve()
    anchors: dict[Path, set[str]] = {}

    for path in paths:
        full_path = path if path.is_absolute() else repo_root / path
        if not full_path.is_file() or full_path.suffix.lower() != ".md":
            continue

        relative_path = _relative(repo_root, path)
        try:
            content = full_path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue

        for raw_target in markdown_targets(content):
            href = raw_target.strip("<>")
            if not href or href.startswith(REMOTE_LINK_PREFIXES):
                continue
            path_part, _, fragment = href.partition("#")
            target = unquote(path_part.partition("?")[0])

            resolved = (full_path.parent / target if target else full_path).resolve()
            try:
                resolved.relative_to(resolved_root)
            except ValueError:
                errors.append(f"relative link escapes repository: {relative_path} -> {target}")
                continue
            if not resolved.exists():
                errors.append(f"broken relative link: {relative_path} -> {target}")
                continue
            if not fragment or resolved.suffix.lower() != ".md" or not resolved.is_file():
                continue
            if resolved not in anchors:
                try:
                    text = resolved.read_text(encoding="utf-8") if target else content
                except UnicodeDecodeError:
                    errors.append(f"invalid Markdown encoding: {relative_path} -> {href}")
                    continue
                anchors[resolved] = markdown_anchors(text)
            if unquote(fragment) not in anchors[resolved]:
                errors.append(f"broken Markdown anchor: {relative_path} -> {href}")

    return errors


def _require_phrases(repo_root: Path, relative_path: str, phrases: tuple[str, ...]) -> list[str]:
    path = repo_root / relative_path
    if not path.is_file():
        return [f"missing community governance file: {relative_path}"]

    content = path.read_text(encoding="utf-8")
    return [
        f"{relative_path} is missing governance contract: {phrase}"
        for phrase in phrases
        if phrase not in content
    ]


def check_community_governance(repo_root: Path) -> list[str]:
    contracts = {
        "README.md": (
            "[贡献指南](CONTRIBUTING.md)",
            "[社区行为准则](CODE_OF_CONDUCT.md)",
            "[安全策略](SECURITY.md)",
        ),
        "SECURITY.md": (
            "远程仓库已启用",
            "https://github.com/laugh0608/RadishLex/security/advisories/new",
        ),
        "CONTRIBUTING.md": (
            "Issue chooser",
            "[安全策略](SECURITY.md)",
            "[社区行为准则](CODE_OF_CONDUCT.md)",
        ),
        "CODE_OF_CONDUCT.md": ("[安全策略](SECURITY.md)",),
        ".github/ISSUE_TEMPLATE/config.yml": (
            "blank_issues_enabled: false",
            "https://github.com/laugh0608/RadishLex/security/policy",
        ),
        ".github/ISSUE_TEMPLATE/bug-report.yml": (
            "可利用的安全漏洞请使用仓库 Security 页面私下报告",
            "合成数据或脱敏聚合",
            "P0-P3",
        ),
        ".github/ISSUE_TEMPLATE/change-proposal.yml": (
            "安全漏洞请使用 SECURITY.md 中的私密渠道",
            "隐私、安全与数据生命周期",
            "静态、合成、实机、连续事务及人工证据",
        ),
    }

    errors: list[str] = []
    for relative_path, phrases in contracts.items():
        errors.extend(_require_phrases(repo_root, relative_path, phrases))
    return errors
