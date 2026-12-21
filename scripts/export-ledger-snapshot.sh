#!/usr/bin/env bash
# Exports a ledger snapshot of the deployed vault for tests/ledger_snapshot.rs
# (issue #1121).
#
#   CONTRACT_ID=C... NETWORK=testnet ./scripts/export-ledger-snapshot.sh
#
# Set LEDGER to pin a ledger instead of the latest archived one.
set -euo pipefail

: "${CONTRACT_ID:?set CONTRACT_ID to the deployed vault contract id}"
NETWORK="${NETWORK:-testnet}"
MAX_BYTES="${MAX_SNAPSHOT_BYTES:-5242880}"
OUT_DIR="$(cd "$(dirname "$0")/.." && pwd)/tests/snapshots/ledger"

mkdir -p "$OUT_DIR"
stellar snapshot create \
  --address "$CONTRACT_ID" \
  --network "$NETWORK" \
  ${LEDGER:+--ledger "$LEDGER"} \
  --output json \
  --out "$OUT_DIR/vault.json"
printf '%s\n' "$CONTRACT_ID" > "$OUT_DIR/contract_id.txt"

size="$(wc -c < "$OUT_DIR/vault.json")"
if [ "$size" -gt "$MAX_BYTES" ]; then
  echo "Snapshot is $size bytes, over the $MAX_BYTES byte limit. Not keeping it." >&2
  rm -f "$OUT_DIR/vault.json" "$OUT_DIR/contract_id.txt"
  exit 1
fi
echo "Wrote $OUT_DIR/vault.json ($size bytes)"
