#!/usr/bin/env python3
"""Static check that every mutating contract entrypoint authorizes its caller (#1101).

Walks every `#[contractimpl]` block under `src/` and `contracts/`, and for each
`pub fn` decides:

* mutating: the body writes storage (`.set(`, `.remove(`, `.extend_ttl(`),
  publishes an event, moves tokens (`.transfer(`, `.mint(`, `.burn(`), or calls
  a known state-changing helper. Read-only functions (views) are skipped.
* authorized: the body calls `require_auth`, `require_auth_for_args`, or a
  helper whose name contains `require_admin`, `require_owner`, `require_role`,
  `require_guardian`, `require_keeper`, `require_upgrader`,
  `require_multisig_admin`, `only_admin`, `check_admin` or
  `authorize` (helpers that call `require_auth` themselves).

A mutating function with no authorization fails the check unless it is listed
in `docs/PERMISSIONLESS.md` (one `- \`path::fn\`` entry per line, with a reason).

Usage:
    python3 scripts/check_auth.py              # check, exit 1 on violations
    python3 scripts/check_auth.py --list       # print every unauthorized mutating fn
    python3 scripts/check_auth.py --root DIR   # scan another checkout (tests)
"""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

MUTATION = re.compile(
    r"\.(set|remove|extend_ttl|transfer|transfer_from|mint|burn|publish)\s*(::<[^>]*>)?\s*\("
    r"|\bevents\(\)"
)
AUTH = re.compile(
    r"require_auth(_for_args)?\s*\("
    r"|\b\w*(require_admin|require_owner|require_role|require_guardian|require_keeper"
    r"|require_upgrader|require_multisig_admin|only_admin|check_admin|authorize)\w*\s*\("
)
FN_HEAD = re.compile(r"\bpub\s+fn\s+(\w+)\s*(<[^>]*>)?\s*\(")
ALLOW_ENTRY = re.compile(r"^\s*[-*]\s*`([\w/.\-]+::\w+)`")


def strip_comments(src: str) -> str:
    src = re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), src, flags=re.S)
    return re.sub(r"//[^\n]*", "", src)


def match_brace(src: str, open_idx: int) -> int:
    depth = 0
    i = open_idx
    in_str = False
    while i < len(src):
        c = src[i]
        if in_str:
            if c == "\\":
                i += 2
                continue
            if c == '"':
                in_str = False
        elif c == '"':
            in_str = True
        elif c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return len(src) - 1


def test_ranges(src: str):
    """Spans of `#[cfg(test)]` / `#[cfg(any(test, ...))]` modules, which never ship."""
    for m in re.finditer(r"#\[cfg\((any\()?test\b[^\]]*\]\s*(pub(\([^)]*\))?\s+)?mod\s+\w+\s*\{", src):
        brace = m.end() - 1
        yield m.start(), match_brace(src, brace)


def contractimpl_blocks(src: str):
    skip = list(test_ranges(src))
    for m in re.finditer(r"#\[contractimpl[^\]]*\]", src):
        if any(a <= m.start() <= b for a, b in skip):
            continue
        brace = src.find("{", m.end())
        if brace < 0:
            continue
        yield brace, match_brace(src, brace)


def entrypoints(path: Path, root: Path):
    raw = path.read_text(encoding="utf-8", errors="replace")
    if "#[contractimpl" not in raw:
        return
    src = strip_comments(raw)
    rel = path.relative_to(root).as_posix()
    for start, end in contractimpl_blocks(src):
        block = src[start + 1 : end]
        for fm in FN_HEAD.finditer(block):
            body_open = block.find("{", fm.end())
            if body_open < 0:
                continue
            body_close = match_brace(block, body_open)
            body = block[body_open : body_close + 1]
            line = src.count("\n", 0, start + 1 + fm.start()) + 1
            yield rel, fm.group(1), line, body


def is_test_file(path: Path) -> bool:
    name = path.name
    return name.startswith("test") or "/tests/" in path.as_posix() or name in {"mock_token.rs"}


def load_allowlist(root: Path) -> set[str]:
    doc = root / "docs" / "PERMISSIONLESS.md"
    if not doc.exists():
        return set()
    return {m.group(1) for line in doc.read_text().splitlines() if (m := ALLOW_ENTRY.match(line))}


def scan(root: Path):
    out = []
    for base in ("src", "contracts"):
        d = root / base
        if not d.exists():
            continue
        for path in sorted(d.rglob("*.rs")):
            if is_test_file(path):
                continue
            for rel, name, line, body in entrypoints(path, root):
                if MUTATION.search(body) and not AUTH.search(body):
                    out.append((rel, name, line))
    return out


def main(argv=None) -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=Path(__file__).resolve().parent.parent, type=Path)
    ap.add_argument("--list", action="store_true")
    args = ap.parse_args(argv)
    root = args.root.resolve()

    found = scan(root)
    if args.list:
        for rel, name, line in found:
            print(f"- `{rel}::{name}`")
        return 0

    allow = load_allowlist(root)
    bad = [(r, n, l) for r, n, l in found if f"{r}::{n}" not in allow]
    seen = {f"{r}::{n}" for r, n, _ in found}
    stale = sorted(allow - seen)
    for rel, name, line in bad:
        print(f"{rel}:{line}: `{name}` mutates state but never authorizes a caller "
              f"(add require_auth, or list `{rel}::{name}` in docs/PERMISSIONLESS.md with a reason)")
    for entry in stale:
        print(f"docs/PERMISSIONLESS.md: `{entry}` is listed but is no longer an unauthorized mutating entrypoint; remove it")
    if bad or stale:
        print(f"\n{len(bad)} unauthorized mutating entrypoint(s), {len(stale)} stale allowlist entr(y/ies).")
        return 1
    print(f"OK: every mutating entrypoint authorizes its caller ({len(found)} allowlisted).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
