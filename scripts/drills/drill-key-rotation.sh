#!/usr/bin/env bash
# Drill 3: Two-step admin key rotation on Testnet (target <= 10 minutes / 600s).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
. "$SCRIPT_DIR/common.sh"

drill_load_env

CONTRACT_ID="${CONTRACT_ID:-}"
IDENTITY="${IDENTITY:-}"
NEW_ADMIN_IDENTITY="${NEW_ADMIN_IDENTITY:-}"
NETWORK="${NETWORK:-testnet}"
ROTATE_BACK="${ROTATE_BACK:-1}"
TARGET_SECONDS=600

show_help() {
    cat <<'EOF'
Usage:
  scripts/drills/drill-key-rotation.sh [options]

Options:
  --contract-id ID      Vault contract ID (or $CONTRACT_ID)
  --identity NAME       Current admin Stellar identity (or $IDENTITY)
  --new-admin NAME      New admin Stellar identity (or $NEW_ADMIN_IDENTITY)
  --network NAME        Test network (default: testnet)
  --no-rotate-back      Keep NEW_ADMIN_IDENTITY as admin after drill
  --dry-run             Print commands without submitting transactions
  -h, --help            Show this help
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --contract-id) CONTRACT_ID="${2:-}"; shift 2 ;;
        --identity) IDENTITY="${2:-}"; shift 2 ;;
        --new-admin) NEW_ADMIN_IDENTITY="${2:-}"; shift 2 ;;
        --network) NETWORK="${2:-}"; shift 2 ;;
        --no-rotate-back) ROTATE_BACK=0; shift ;;
        --dry-run) DRILL_DRY_RUN=1; shift ;;
        -h|--help) show_help; exit 0 ;;
        *) drill_err "Unknown argument: $1"; show_help; exit 1 ;;
    esac
done

export CONTRACT_ID IDENTITY NETWORK
drill_require_config
if [ -z "$NEW_ADMIN_IDENTITY" ]; then
    drill_err "--new-admin (or NEW_ADMIN_IDENTITY) is required."
    exit 1
fi
if [ "$DRILL_DRY_RUN" -eq 0 ]; then
    drill_require_stellar
fi

drill_start_timer
drill_log "Starting Drill 3: Two-Step Admin Key Rotation on $NETWORK ($CONTRACT_ID)"

OLD_ADMIN_ADDR=$(drill_resolve_address "$IDENTITY")
NEW_ADMIN_ADDR=$(drill_resolve_address "$NEW_ADMIN_IDENTITY")

if [ "$OLD_ADMIN_ADDR" = "$NEW_ADMIN_ADDR" ]; then
    drill_err "Current admin and new admin addresses are identical ($OLD_ADMIN_ADDR)."
    exit 1
fi

drill_log "Step 1: Verify current admin and pending admin"
CURRENT_ADMIN=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_admin)
drill_log "Current get_admin: ${CURRENT_ADMIN:-<dry-run>}"
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_pending_admin

drill_log "Step 2: Propose new admin ($NEW_ADMIN_IDENTITY -> $NEW_ADMIN_ADDR)"
drill_exec_stellar contract invoke     --id "$CONTRACT_ID"     --source "$IDENTITY"     --network "$NETWORK"     --     propose_admin     --admin "$OLD_ADMIN_ADDR"     --new_admin "$NEW_ADMIN_ADDR"

drill_log "Step 3: Verify get_pending_admin() reflects proposal"
PENDING=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_pending_admin)
drill_log "Pending admin: ${PENDING:-<dry-run>}"

drill_log "Step 4: Accept admin role from $NEW_ADMIN_IDENTITY"
drill_exec_stellar contract invoke     --id "$CONTRACT_ID"     --source "$NEW_ADMIN_IDENTITY"     --network "$NETWORK"     --     accept_admin     --new_admin "$NEW_ADMIN_ADDR"

drill_log "Step 5: Verify get_admin() == $NEW_ADMIN_ADDR and pending admin is cleared"
UPDATED_ADMIN=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$NEW_ADMIN_IDENTITY" --network "$NETWORK" --send=no -- get_admin)
drill_log "Updated get_admin: ${UPDATED_ADMIN:-<dry-run>}"
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$NEW_ADMIN_IDENTITY" --network "$NETWORK" --send=no -- get_pending_admin

if [ "$ROTATE_BACK" -eq 1 ]; then
    drill_log "Step 6: Rotate back to original Testnet admin ($IDENTITY) to preserve baseline"
    drill_exec_stellar contract invoke         --id "$CONTRACT_ID"         --source "$NEW_ADMIN_IDENTITY"         --network "$NETWORK"         --         propose_admin         --admin "$NEW_ADMIN_ADDR"         --new_admin "$OLD_ADMIN_ADDR"

    drill_exec_stellar contract invoke         --id "$CONTRACT_ID"         --source "$IDENTITY"         --network "$NETWORK"         --         accept_admin         --new_admin "$OLD_ADMIN_ADDR"

    RESTORED_ADMIN=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_admin)
    drill_log "Restored get_admin: ${RESTORED_ADMIN:-<dry-run>}"
fi

drill_finish_timer "Drill 3 (Admin Key Rotation)" "$TARGET_SECONDS"
