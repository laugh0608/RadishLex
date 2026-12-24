"""Compare documented sync routes with the current gofmt-formatted Go dispatcher."""

from __future__ import annotations

import re
from pathlib import Path


DOC = Path("docs/sync-server-api-storage.md")
API = Path("server/sync-server/internal/api")


def _documented_routes(markdown: str) -> tuple[set[str], set[str]]:
    """DTO examples must resolve, but cannot stand in for an API declaration."""
    section = ("\n" + markdown).partition("\n## HTTP API 边界\n")[2].split("\n## ", 1)[0]
    declared: set[str] = set()
    references: set[str] = set()
    for subsection in section.split("\n### "):
        target = references if subsection.startswith("Rust 客户端 DTO 映射\n") else declared
        for method, url in re.findall(r"`([A-Z]+) (/[^\s`]+)`", subsection):
            path = re.sub(r"\{[^/{}]+\}", "{}", url.partition("?")[0])
            target.add(f"{method} {path}")
    if not declared:
        raise ValueError(f"{DOC}: no route declarations in HTTP API 边界")
    return declared, references


def _go_routes(constants: str, source: str) -> set[str]:
    """Follow serveHTTP → domainRoute → handler guards or method switches."""
    prefix = re.search(r'^const PrefixV1 = "([^"]+)"', constants, re.M)
    functions = dict(
        re.findall(r"^func (?:\(h \*Handler\) )?(\w+)\([^\n]*\{\n(.*?)^\}", source, re.M | re.S)
    )
    serve = functions.get("serveHTTP", "")
    domain = functions.get("domainRoute", "")
    base = re.search(r'prefix := PrefixV1 \+ "([^"]+)"', domain)
    if not (prefix and base and "domainRoute(r.URL.Path)" in serve):
        raise ValueError("cannot identify PrefixV1 or domainRoute in the Go dispatcher")

    routes: set[str] = set()

    def add(handler: str, suffix: str) -> None:
        body = functions.get(handler, "")
        methods = re.findall(
            r"^\s*(?:if r\.Method != http\.Method(\w+) \{|case http\.Method(\w+):)",
            body, re.M,
        )
        if not methods or len(methods) != body.count("if r.Method ") + body.count("case http.Method"):
            raise ValueError(f"cannot identify HTTP methods for {handler}")
        for guard, case in methods:
            routes.add(f"{(guard or case).upper()} {prefix[1]}{suffix}")

    # Domain creation bypasses domainRoute.
    direct = re.findall(
        r'if r\.URL\.Path == PrefixV1\s*\+\s*"([^"]+)" \{(.*?)^\t\}', serve, re.M | re.S
    )
    if not direct or len(direct) != serve.count("if r.URL.Path "):
        raise ValueError("cannot identify direct paths in serveHTTP")
    for path, body in direct:
        call = re.search(r"h\.(handle\w+)\(", body)
        if not call:
            raise ValueError(f"missing direct handler for {path}")
        add(call[1], path)

    dispatch = dict(re.findall(r"case (\w+):\s+h\.(handle\w+)\(", serve))
    branches = re.findall(
        r"^\tif len\(parts\) == (\d+)([^\n]*) \{(.*?)^\t\}", domain, re.M | re.S
    )
    if not branches or len(branches) != domain.count("return route{kind:"):
        raise ValueError("cannot enumerate domainRoute branches")
    seen: set[str] = set()
    for count, condition, body in branches:
        kind = re.search(r"return route\{kind: (\w+),", body)
        if not kind or kind[1] not in dispatch:
            raise ValueError(f"missing route dispatch for len(parts) == {count}{condition}")
        seen.add(kind[1])
        # Literal comparisons fix segments. IDs, epochs and versions occupy the other slots.
        parts = ["{}"] * int(count)
        for index, literal in re.findall(r'parts\[(\d+)\] == "([^"]+)"', condition):
            if int(index) >= len(parts):
                raise ValueError(f"invalid segment index in {kind[1]}")
            parts[int(index)] = literal
        add(dispatch[kind[1]], base[1] + "/".join(parts))
    if seen != dispatch.keys():
        raise ValueError(f"unmatched route dispatch: {sorted(dispatch.keys() - seen)}")
    return routes


def check_sync_routes(repo_root: Path) -> list[str]:
    try:
        declared, references = _documented_routes((repo_root / DOC).read_text(encoding="utf-8"))
        api = repo_root / API
        implemented = _go_routes(
            (api / "errors.go").read_text(encoding="utf-8"),
            (api / "handler.go").read_text(encoding="utf-8"),
        )
    except (OSError, ValueError) as error:
        return [f"sync route check failed: {error}"]
    missing = implemented - declared
    stale = (declared | references) - implemented
    return [f"{DOC}: undocumented Go route: {route}" for route in sorted(missing)] + [
        f"{DOC}: no Go route for: {route}" for route in sorted(stale)
    ]
