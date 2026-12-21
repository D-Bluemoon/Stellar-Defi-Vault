#!/usr/bin/env bash
# Drill 5: Restoring archived entries and verifying TTL maintenance (target <= 10 minutes / 600s).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
. "$SCRIPT_DIR/common.sh"

drill_load_env

CONTRACT_ID="${CONTRACT_ID:-}"
IDENTITY="${IDENTITY:-}"
USER_ADDRESS="${USER_ADDRESS:-}"
KEY_XDR="${KEY_XDR:-}"
NETWORK="${NETWORK:-testnet}"
SKIP_CARGO="${SKIP_CARGO:-0}"
TARGET_SECONDS=600

show_help() {
    cat <<'EOF'
Usage:
  scripts/drills/drill-restore-archived.sh [options]

Options:
  --contract-id ID     Vault contract ID (or $CONTRACT_ID)
  --identity NAME      Caller Stellar identity (or $IDENTITY)
  --user ADDRESS       Target staker G... address for bump_user_entries (default: $IDENTITY address)
  --key-xdr BASE64     Optional composite LedgerKey::ContractData XDR for persistent restore
  --network NAME       Test network (default: testnet)
  --skip-cargo         Skip local cargo test archival fixture check
  --dry-run            Print commands without submitting transactions
  -h, --help           Show this help
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --contract-id) CONTRACT_ID="${2:-}"; shift 2 ;;
        --identity) IDENTITY="${2:-}"; shift 2 ;;
        --user) USER_ADDRESS="${2:-}"; shift 2 ;;
        --key-xdr) KEY_XDR="${2:-}"; shift 2 ;;
        --network) NETWORK="${2:-}"; shift 2 ;;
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
drill_log "Starting Drill 5: Restoring Archived Entries on $NETWORK ($CONTRACT_ID)"

if [ "$SKIP_CARGO" -eq 0 ]; then
    drill_log "Step 1: Run local archival semantics fixture (src/test_restore_archived_entries.rs)"
    if [ "$DRILL_DRY_RUN" -eq 1 ]; then
        printf '[dry-run] cargo test --features testutils test_restore_archived_entries\n'
    else
        cargo test --features testutils test_restore_archived_entries
    fi
else
    drill_log "Step 1: Skipping local cargo fixture check (--skip-cargo)"
fi

CALLER_ADDR=$(drill_resolve_address "$IDENTITY")
if [ -z "$USER_ADDRESS" ]; then
    USER_ADDRESS="$CALLER_ADDR"
fi

drill_log "Step 2: Read configured TTL thresholds and run preventive TTL bumps"
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_ttl_extension_threshold
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_user_ttl_extension_threshold
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_user_ttl_extension_target

drill_exec_stellar contract invoke     --id "$CONTRACT_ID"     --source "$IDENTITY"     --network "$NETWORK"     --     extend_contract_ttl     --caller "$CALLER_ADDR"

drill_exec_stellar contract invoke     --id "$CONTRACT_ID"     --source "$IDENTITY"     --network "$NETWORK"     --     bump_user_entries     --user "$USER_ADDRESS"

drill_log "Step 3: Exercise instance restore via stellar contract restore"
drill_exec_stellar contract restore     --id "$CONTRACT_ID"     --source "$IDENTITY"     --network "$NETWORK"

if [ -n "$KEY_XDR" ]; then
    drill_log "Step 4: Read & explicitly restore composite persistent entry (--key-xdr)"
    drill_exec_stellar contract read         --id "$CONTRACT_ID"         --key-xdr "$KEY_XDR"         --durability persistent         --output json || true

    drill_exec_stellar contract restore         --id "$CONTRACT_ID"         --source "$IDENTITY"         --network "$NETWORK"         --durability persistent         --key-xdr "$KEY_XDR"

    drill_exec_stellar contract read         --id "$CONTRACT_ID"         --key-xdr "$KEY_XDR"         --durability persistent         --output json
else
    drill_log "Step 4: No --key-xdr supplied; verifying user position getters directly"
fi

drill_log "Step 5: Verify user position and reward getters succeed after restore/bump"
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- staked_amount --user "$USER_ADDRESS"
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- calc_pending_reward --user "$USER_ADDRESS"

drill_finish_timer "Drill 5 (Restoring Archived Entries)" "$TARGET_SECONDS"
