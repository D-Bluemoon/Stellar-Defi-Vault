#!/usr/bin/env python3
"""Public API coverage gate (issue #1054).

Extracts every public function of the contract (from the contract spec JSON if
given, otherwise from `pub fn` items inside `#[contractimpl]` blocks in src/)
and checks that each is invoked in at least one test via the generated client
(`client.name(` / `.try_name(`). Fails listing untested functions.

Exceptions live in `.github/api-coverage-allowlist.txt`, one per line:
    function_name | owner | YYYY-MM-DD   (expiry date)
Expired entries are errors.
"""
import argparse, datetime, json, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def spec_functions(path):
    data = json.loads(pathlib.Path(path).read_text())
    entries = data if isinstance(data, list) else data.get("functions", data.get("spec", []))
    names = set()
    for e in entries:
        fn = e.get("function_v0") if isinstance(e, dict) and "function_v0" in e else e
        if isinstance(fn, dict) and "name" in fn and ("inputs" in fn or "outputs" in fn):
            names.add(fn["name"])
    return names


def source_functions(src):
    names = set()
    for f in sorted(src.rglob("*.rs")):
        text = f.read_text(errors="ignore")
        for m in re.finditer(r"#\[contractimpl[^\]]*\]\s*impl\b[^{]*\{", text):
            depth, i = 1, m.end()
            while i < len(text) and depth:
                depth += {"{": 1, "}": -1}.get(text[i], 0)
                i += 1
            block = text[m.end():i]
            names.update(re.findall(r"\bpub\s+fn\s+([a-z_][a-z0-9_]*)", block))
    names.discard("__constructor")
    return names


def test_text():
    parts = []
    for f in list((ROOT / "src").rglob("*.rs")) + list((ROOT / "tests").rglob("*.rs")):
        t = f.read_text(errors="ignore")
        if "#[cfg(test)]" in t or "#[test]" in t or "tests" in f.parts or f.name.startswith("test"):
            parts.append(t)
    return "\n".join(parts)


def load_allowlist(path, today):
    allowed, errors = set(), []
    if not path.exists():
        return allowed, errors
    for n, line in enumerate(path.read_text().splitlines(), 1):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        cols = [c.strip() for c in line.split("|")]
        if len(cols) != 3 or not all(cols):
            errors.append(f"{path.name}:{n}: expected 'function | owner | YYYY-MM-DD'")
            continue
        try:
            exp = datetime.date.fromisoformat(cols[2])
        except ValueError:
            errors.append(f"{path.name}:{n}: bad date {cols[2]!r}")
            continue
        if exp < today:
            errors.append(f"{path.name}:{n}: allowlist entry for {cols[0]} expired on {cols[2]} (owner {cols[1]})")
            continue
        allowed.add(cols[0])
    return allowed, errors


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--spec", help="contract spec JSON (optional)")
    ap.add_argument("--allowlist", default=str(ROOT / ".github" / "api-coverage-allowlist.txt"))
    a = ap.parse_args(argv)
    fns = spec_functions(a.spec) if a.spec else source_functions(ROOT / "src")
    if not fns:
        print("error: no public contract functions found", file=sys.stderr)
        return 2
    text = test_text()
    allowed, errors = load_allowlist(pathlib.Path(a.allowlist), datetime.date.today())
    missing = sorted(
        f for f in fns
        if f not in allowed and not re.search(r"\.(try_)?" + re.escape(f) + r"\s*\(", text)
    )
    for e in errors:
        print("ERROR", e, file=sys.stderr)
    if missing:
        print(f"{len(missing)} public function(s) have no test calling them via the client:", file=sys.stderr)
        for f in missing:
            print(f"  - {f}", file=sys.stderr)
        print("Add a test or an allowlist entry (see CONTRIBUTING.md).", file=sys.stderr)
    if missing or errors:
        return 1
    print(f"OK: all {len(fns)} public functions are exercised by tests ({len(allowed)} allowlisted).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
