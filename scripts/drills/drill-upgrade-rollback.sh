#!/usr/bin/env bash
# Drill 2: Upgrade with rollback via the upgrade test fixture and Testnet (target <= 15 minutes / 900s).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
. "$SCRIPT_DIR/common.sh"

drill_load_env

CONTRACT_ID="${CONTRACT_ID:-}"
IDENTITY="${IDENTITY:-}"
UPGRADER_IDENTITY="${UPGRADER_IDENTITY:-}"
NETWORK="${NETWORK:-testnet}"
NEW_WASM_PATH="${NEW_WASM_PATH:-target/wasm32-unknown-unknown/release/stellar_defi_vault.wasm}"
PRIOR_WASM_HASH="${PRIOR_WASM_HASH:-}"
SKIP_CARGO="${SKIP_CARGO:-0}"
TARGET_SECONDS=900

show_help() {
    cat <<'EOF'
Usage:
  scripts/drills/drill-upgrade-rollback.sh [options]

Options:
  --contract-id ID       Vault contract ID (or $CONTRACT_ID)
  --identity NAME        Admin Stellar identity (or $IDENTITY)
  --upgrader NAME        Upgrader Stellar identity when upgrade queue is enabled
  --network NAME         Test network (default: testnet)
  --new-wasm PATH        Path to candidate .wasm artifact
  --prior-hash HEX       32-byte hex Wasm hash to roll back to (required for live rollback)
  --skip-cargo           Skip local cargo test fixture checks
  --dry-run              Print commands without submitting transactions
  -h, --help             Show this help
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --contract-id) CONTRACT_ID="${2:-}"; shift 2 ;;
        --identity) IDENTITY="${2:-}"; shift 2 ;;
        --upgrader) UPGRADER_IDENTITY="${2:-}"; shift 2 ;;
        --network) NETWORK="${2:-}"; shift 2 ;;
        --new-wasm) NEW_WASM_PATH="${2:-}"; shift 2 ;;
        --prior-hash) PRIOR_WASM_HASH="${2:-}"; shift 2 ;;
        --skip-cargo) SKIP_CARGO=1; shift ;;
        --dry-run) DRILL_DRY_RUN=1; shift ;;
        -h|--help) show_help; exit 0 ;;
        *) drill_err "Unknown argument: $1"; show_help; exit 1 ;;
    esac
done

export CONTRACT_ID IDENTITY NETWORK
drill_require_config
if [ "$DRILL_DRY_RUN" -eq 0 ]; then
    drill_require_stellar
fi

drill_start_timer
drill_log "Starting Drill 2: Upgrade with Rollback on $NETWORK ($CONTRACT_ID)"

if [ "$SKIP_CARGO" -eq 0 ]; then
    drill_log "Step 1: Run local upgrade test fixture (src/test_issues_770_upgrade.rs) and storage layout check"
    if [ "$DRILL_DRY_RUN" -eq 1 ]; then
        printf '[dry-run] cargo test --features testutils test_issues_770_upgrade\n'
        printf '[dry-run] cargo test --features testutils test_storage_layout\n'
    else
        cargo test --features testutils test_issues_770_upgrade
        cargo test --features testutils test_storage_layout
    fi
else
    drill_log "Step 1: Skipping local cargo fixture checks (--skip-cargo)"
fi

drill_log "Step 2: Capture pre-upgrade state and role configuration"
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- vault_state
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_admin
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_version
UPGRADER_ON_CHAIN=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_upgrader || true)
drill_log "Configured on-chain upgrader: ${UPGRADER_ON_CHAIN:-null}"

if [ -z "$PRIOR_WASM_HASH" ]; then
    drill_err "--prior-hash (or PRIOR_WASM_HASH) is required so rollback targets an explicit reviewed Wasm hash."
    exit 1
fi

if [ "$DRILL_DRY_RUN" -eq 0 ] && [ ! -f "$NEW_WASM_PATH" ]; then
    drill_err "Candidate Wasm file not found at: $NEW_WASM_PATH"
    exit 1
fi

drill_log "Step 3: Install candidate Wasm onto $NETWORK"
if [ "$DRILL_DRY_RUN" -eq 1 ]; then
    drill_exec_stellar contract install --wasm "$NEW_WASM_PATH" --source "$IDENTITY" --network "$NETWORK"
    NEW_WASM_HASH="0000000000000000000000000000000000000000000000000000000000000000"
else
    NEW_WASM_HASH=$(stellar contract install --wasm "$NEW_WASM_PATH" --source "$IDENTITY" --network "$NETWORK")
fi
drill_log "Candidate Wasm hash: $NEW_WASM_HASH"
drill_log "Rollback Wasm hash:  $PRIOR_WASM_HASH"

if [ -n "$UPGRADER_IDENTITY" ] || { [ -n "$UPGRADER_ON_CHAIN" ] && [ "$UPGRADER_ON_CHAIN" != "null" ]; }; then
    UPG_ID="${UPGRADER_IDENTITY:-$IDENTITY}"
    UPG_ADDR=$(drill_resolve_address "$UPG_ID")
    drill_log "Step 4 (Queued path): Queue upgrade and exercise cancel_upgrade rollback"
    drill_exec_stellar contract invoke         --id "$CONTRACT_ID"         --source "$UPG_ID"         --network "$NETWORK"         --         queue_upgrade         --upgrader "$UPG_ADDR"         --wasm_hash "$NEW_WASM_HASH"

    drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$UPG_ID" --network "$NETWORK" --send=no -- get_pending_upgrade

    drill_exec_stellar contract invoke         --id "$CONTRACT_ID"         --source "$UPG_ID"         --network "$NETWORK"         --         cancel_upgrade         --caller "$UPG_ADDR"

    drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$UPG_ID" --network "$NETWORK" --send=no -- get_pending_upgrade
else
    ADMIN_ADDR=$(drill_resolve_address "$IDENTITY")
    drill_log "Step 4 (Direct admin path): Upgrade to candidate Wasm then roll back to PRIOR_WASM_HASH"
    drill_exec_stellar contract invoke         --id "$CONTRACT_ID"         --source "$IDENTITY"         --network "$NETWORK"         --         upgrade_wasm         --admin "$ADMIN_ADDR"         --new_wasm_hash "$NEW_WASM_HASH"

    drill_log "Verify state post-upgrade before rollback"
    drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- vault_state

    drill_log "Execute rollback via upgrade_wasm -> $PRIOR_WASM_HASH"
    drill_exec_stellar contract invoke         --id "$CONTRACT_ID"         --source "$IDENTITY"         --network "$NETWORK"         --         upgrade_wasm         --admin "$ADMIN_ADDR"         --new_wasm_hash "$PRIOR_WASM_HASH"
fi

drill_log "Step 5: Post-rollback state and invariant verification"
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- vault_state
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_admin
if [ "$DRILL_DRY_RUN" -eq 1 ]; then
    printf '[dry-run] npx tsx scripts/invariant-sweep.ts --contract-id %q\n' "$CONTRACT_ID"
elif command -v npx >/dev/null 2>&1; then
    npx tsx scripts/invariant-sweep.ts --contract-id "$CONTRACT_ID"
else
    drill_log "Warning: npx not found; run 'npx tsx scripts/invariant-sweep.ts --contract-id $CONTRACT_ID' manually."
fi

drill_finish_timer "Drill 2 (Upgrade with Rollback)" "$TARGET_SECONDS"
