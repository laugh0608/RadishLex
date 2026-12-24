#!/usr/bin/env python3
from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from repository_governance import check_community_governance, check_markdown_links, markdown_anchors


class RepositoryFixture(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.repo_root = Path(self.temporary_directory.name)

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def write(self, relative_path: str, content: str) -> None:
        path = self.repo_root / relative_path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")


class MarkdownLinkTests(RepositoryFixture):
    def test_accepts_existing_remote_fragment_encoded_and_fenced_links(self) -> None:
        self.write("docs/target file.md", "# Target\n")
        self.write(
            "README.md",
            "\n".join(
                (
                    "# Local",
                    "[relative](docs/target%20file.md#target)",
                    "[remote](https://example.com/missing)",
                    "[fragment](#local)",
                    "```markdown",
                    "[example](missing-example.md)",
                    "```",
                    "",
                )
            ),
        )

        self.assertEqual(check_markdown_links(self.repo_root, [Path("README.md")]), [])

    def test_heading_slugs_and_explicit_anchors(self) -> None:
        text = (
            "# 1. 安装（`Linux_ARM64`） ###\n"
            "## [指南](guide.md)\n## 指南-1\n## 指南\n"
            "<a id=\"保留-A\"></a>\n<a name='legacy'></a>\n"
            "`<a id='example'></a>`\n"
            "<a data-id='unused'></a>\n"
            "```<a id='example'></a>```\n## End\n"
            "````markdown\n```\n# Ignored\n````\n"
            "~~~\n<a id='ignore'></a>\n~~~\n"
        )
        self.assertEqual(
            markdown_anchors(text),
            {"1-安装linux_arm64", "指南", "指南-1", "指南-2", "保留-A", "legacy", "end"},
        )

    def test_local_cross_page_and_encoded_fragments(self) -> None:
        self.write("docs/plan#1.md", "## 安装\n## 安装\n<a id='Old-A'></a>\n")
        self.write("docs/map.html", "<html></html>")
        self.write(
            "README.md",
            "# 入口\n[`本页`](#入口)\n"
            "[章节](docs/plan%231.md?view=full#%E5%AE%89%E8%A3%85-1)\n"
            "[old]: docs/plan%231.md#Old-A\n"
            "[other](docs/map.html#not-markdown)\n"
            "`[example](#missing)` ``[example](missing.md)``\n",
        )
        self.assertEqual(check_markdown_links(self.repo_root, [Path("README.md")]), [])

    def test_reports_missing_headings_including_reference_definitions(self) -> None:
        self.write("docs/guide.md", "# One\n~~~md\n## Two\n~~~\n")
        self.write(
            "README.md",
            "[missing](#入口)\n[example]: docs/guide.md#two\n"
            "[duplicate](docs/guide.md#one-1)\n",
        )
        self.assertEqual(
            check_markdown_links(self.repo_root, [Path("README.md")]),
            [
                "broken Markdown anchor: README.md -> #入口",
                "broken Markdown anchor: README.md -> docs/guide.md#two",
                "broken Markdown anchor: README.md -> docs/guide.md#one-1",
            ],
        )

    def test_reports_missing_reference_style_and_escaping_links(self) -> None:
        self.write(
            "docs/source.md",
            "[missing](missing.md)\n[escape]: ../../outside.md\n",
        )

        self.assertEqual(
            check_markdown_links(self.repo_root, [Path("docs/source.md")]),
            [
                "broken relative link: docs/source.md -> missing.md",
                "relative link escapes repository: docs/source.md -> ../../outside.md",
            ],
        )


class CommunityGovernanceTests(RepositoryFixture):
    def write_valid_contract(self) -> None:
        self.write(
            "README.md",
            "[贡献指南](CONTRIBUTING.md) [社区行为准则](CODE_OF_CONDUCT.md) "
            "[安全策略](SECURITY.md)\n",
        )
        self.write(
            "SECURITY.md",
            "远程仓库已启用\n"
            "https://github.com/laugh0608/RadishLex/security/advisories/new\n",
        )
        self.write(
            "CONTRIBUTING.md",
            "Issue chooser [安全策略](SECURITY.md) [社区行为准则](CODE_OF_CONDUCT.md)\n",
        )
        self.write("CODE_OF_CONDUCT.md", "[安全策略](SECURITY.md)\n")
        self.write(
            ".github/ISSUE_TEMPLATE/config.yml",
            "blank_issues_enabled: false\n"
            "https://github.com/laugh0608/RadishLex/security/policy\n",
        )
        self.write(
            ".github/ISSUE_TEMPLATE/bug-report.yml",
            "可利用的安全漏洞请使用仓库 Security 页面私下报告\n"
            "合成数据或脱敏聚合\nP0-P3\n",
        )
        self.write(
            ".github/ISSUE_TEMPLATE/change-proposal.yml",
            "安全漏洞请使用 SECURITY.md 中的私密渠道\n"
            "隐私、安全与数据生命周期\n"
            "静态、合成、实机、连续事务及人工证据\n",
        )

    def test_accepts_complete_contract(self) -> None:
        self.write_valid_contract()
        self.assertEqual(check_community_governance(self.repo_root), [])

    def test_reports_missing_entry_and_private_reporting_contract(self) -> None:
        self.write_valid_contract()
        self.write("README.md", "[贡献指南](CONTRIBUTING.md)\n")
        self.write(".github/ISSUE_TEMPLATE/config.yml", "blank_issues_enabled: true\n")

        errors = check_community_governance(self.repo_root)

        self.assertIn(
            "README.md is missing governance contract: [社区行为准则](CODE_OF_CONDUCT.md)",
            errors,
        )
        self.assertIn(
            ".github/ISSUE_TEMPLATE/config.yml is missing governance contract: "
            "blank_issues_enabled: false",
            errors,
        )
        self.assertIn(
            ".github/ISSUE_TEMPLATE/config.yml is missing governance contract: "
            "https://github.com/laugh0608/RadishLex/security/policy",
            errors,
        )


if __name__ == "__main__":
    unittest.main()
