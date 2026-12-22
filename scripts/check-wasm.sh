#!/usr/bin/env bash
# Validates the built contract Wasm itself, not just the source (#1104).
#
# Usage: scripts/check-wasm.sh [path/to/contract.wasm]
#   default: target/wasm32-unknown-unknown/release/stellar_defi_vault.wasm
#   (the optimized `--release --features vault-wasm` artifact CI ships)
#
# Env:
#   INTERFACE_SPEC  committed interface snapshot to derive the export allowlist
#                   from (default interface-spec/VaultContract.json, see
#                   docs/INTERFACE_SPEC.md). When that file is missing the spec
#                   is read from the Wasm's own contractspecv0 section with the
#                   stellar CLI, which still catches any export that is not a
#                   declared contract function.
#   WASM_TOOLS      wasm-tools binary (default: wasm-tools)
#
# What the Soroban host rejects
# -----------------------------
# Pinned SDK: soroban-sdk =29.0.1 (Cargo.toml). The host's wasmi engine config
# (soroban-env-host, `src/vm.rs`, `wasmi_config`) enables only the MVP plus
# `mutable-global` and `sign-extension`. It REJECTS modules that use:
#   * floating point: any f32/f64 type or instruction (`floats(false)`)
#   * saturating float-to-int conversions
#   * bulk memory (memory.copy / memory.fill / memory.init / data.drop)
#   * reference types (ref.*, table.get/set/grow/size/fill, externref/funcref values)
#   * multi-value (functions or blocks returning more than one value)
#   * SIMD (v128), threads/atomics, tail calls, extended-const, exceptions
# Imports must come from the host's env interface, whose modules are
# single-letter names ("a" address, "b" buf, "c" crypto, "d" call, "i" int,
# "l" ledger, "m" map, "v" vec, "x" context, "p" prng, ...).
# When bumping soroban-sdk, re-read `wasmi_config` for that env-host version
# and update the lists above and the checks below to match.
set -euo pipefail

WASM="${1:-target/wasm32-unknown-unknown/release/stellar_defi_vault.wasm}"
SPEC="${INTERFACE_SPEC:-interface-spec/VaultContract.json}"
WASM_TOOLS="${WASM_TOOLS:-wasm-tools}"

# Exports every Soroban contract carries besides its functions.
STATIC_EXPORTS="memory _ __data_end __heap_base"

die() { echo "check-wasm: $*" >&2; exit 2; }

[ -f "$WASM" ] || die "no Wasm at $WASM (build it with: cargo build --target wasm32-unknown-unknown --release --features vault-wasm)"
command -v "$WASM_TOOLS" >/dev/null 2>&1 || die "wasm-tools not found (cargo install --locked wasm-tools)"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

fail=0
report() { # title, file-with-offending-lines
    if [ -s "$2" ]; then
        echo "FAIL: $1"
        sed 's/^/    /' "$2"
        fail=1
    else
        echo "ok:   $1"
    fi
}

# 1. Structural validity.
if ! "$WASM_TOOLS" validate "$WASM" 2>"$tmp/validate"; then
    report "module validates" "$tmp/validate"
else
    echo "ok:   module validates"
fi

"$WASM_TOOLS" print "$WASM" > "$tmp/wat_full"
# Data segments are byte strings, not code: keep them out of the scans.
grep -vE '^[[:space:]]*\(data ' "$tmp/wat_full" > "$tmp/wat" || true

# 2. Disallowed instruction families.
grep -nE '(^|[ (])(f32|f64)(\.|[ )]|$)' "$tmp/wat" | head -50 > "$tmp/float" || true
report "no floating-point types or instructions" "$tmp/float"

grep -nE '^[[:space:]]*(memory\.(copy|fill|init)|data\.drop)\b' "$tmp/wat" | head -50 > "$tmp/bulk" || true
report "no bulk-memory instructions" "$tmp/bulk"

grep -nE '^[[:space:]]*(ref\.|table\.(get|set|grow|size|fill|copy|init)|elem\.drop)|\b(externref|v128|atomic|return_call)\b' "$tmp/wat" | head -50 > "$tmp/other" || true
report "no reference-types, SIMD, atomics or tail calls" "$tmp/other"

grep -nE '\(result [a-z0-9]+ [a-z0-9]+' "$tmp/wat" | head -50 > "$tmp/multi" || true
report "no multi-value results" "$tmp/multi"

# 3. Imports: host functions only.
grep -E '^[[:space:]]*\(import ' "$tmp/wat" > "$tmp/imports" || true
grep -vE '^[[:space:]]*\(import "[a-z]" "[^"]+" \(func ' "$tmp/imports" > "$tmp/bad_imports" || true
report "imports are host functions only ($(wc -l < "$tmp/imports" | tr -d ' ') imports)" "$tmp/bad_imports"

# 4. Exports: declared contract functions plus the fixed Soroban exports.
if [ -f "$SPEC" ]; then
    cp "$SPEC" "$tmp/spec.json"
    spec_src="$SPEC"
elif command -v stellar >/dev/null 2>&1; then
    stellar contract info interface --wasm "$WASM" --output json > "$tmp/spec.json"
    spec_src="the Wasm's own contractspecv0 (no $SPEC committed)"
else
    die "no $SPEC and no stellar CLI to read the spec from the Wasm"
fi
python3 - "$tmp/spec.json" > "$tmp/allowed" <<'PY'
import json, sys
def walk(node, in_fn=False):
    if isinstance(node, dict):
        for k, v in node.items():
            fn = in_fn or "function" in k.lower()
            if fn and k == "name" and isinstance(v, str):
                print(v)
            walk(v, fn)
    elif isinstance(node, list):
        for v in node:
            walk(v, in_fn)
walk(json.load(open(sys.argv[1])))
PY
for e in $STATIC_EXPORTS; do echo "$e"; done >> "$tmp/allowed"
sort -u "$tmp/allowed" -o "$tmp/allowed"
[ "$(wc -l < "$tmp/allowed")" -gt 4 ] || die "no contract functions found in $spec_src"

sed -nE 's/^[[:space:]]*\(export "([^"]+)".*/\1/p' "$tmp/wat" | sort -u > "$tmp/exports"
comm -23 "$tmp/exports" "$tmp/allowed" > "$tmp/bad_exports"
report "exports match the interface spec ($(wc -l < "$tmp/exports" | tr -d ' ') exports, allowlist from $spec_src)" "$tmp/bad_exports"

if [ "$fail" -ne 0 ]; then
    echo "check-wasm: $WASM contains items the Soroban host rejects or the interface does not declare (listed above)." >&2
    exit 1
fi
echo "check-wasm: $WASM OK"
