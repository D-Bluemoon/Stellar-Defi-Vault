#!/usr/bin/env bash
# Drill 4: Guardian activation & separation-of-duties drill on Testnet (target <= 5 minutes / 300s).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
. "$SCRIPT_DIR/common.sh"

drill_load_env

CONTRACT_ID="${CONTRACT_ID:-}"
IDENTITY="${IDENTITY:-}"
GUARDIAN_IDENTITY="${GUARDIAN_IDENTITY:-}"
NETWORK="${NETWORK:-testnet}"
MESSAGE="${MESSAGE:-drill-guardian-activation}"
TARGET_SECONDS=300

show_help() {
    cat <<'EOF'
Usage:
  scripts/drills/drill-guardian-activation.sh [options]

Options:
  --contract-id ID     Vault contract ID (or $CONTRACT_ID)
  --identity NAME      Admin Stellar identity (or $IDENTITY)
  --guardian NAME      Guardian Stellar identity (or $GUARDIAN_IDENTITY)
  --network NAME       Test network (default: testnet)
  --message TEXT       Pause message <= 100 bytes
  --dry-run            Print commands without submitting transactions
  -h, --help           Show this help
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --contract-id) CONTRACT_ID="${2:-}"; shift 2 ;;
        --identity) IDENTITY="${2:-}"; shift 2 ;;
        --guardian) GUARDIAN_IDENTITY="${2:-}"; shift 2 ;;
        --network) NETWORK="${2:-}"; shift 2 ;;
        --message) MESSAGE="${2:-}"; shift 2 ;;
        --dry-run) DRILL_DRY_RUN=1; shift ;;
        -h|--help) show_help; exit 0 ;;
        *) drill_err "Unknown argument: $1"; show_help; exit 1 ;;
    esac
done

export CONTRACT_ID IDENTITY NETWORK
drill_require_config
if [ -z "$GUARDIAN_IDENTITY" ]; then
    drill_err "--guardian (or GUARDIAN_IDENTITY) is required."
    exit 1
fi
if [ "$DRILL_DRY_RUN" -eq 0 ]; then
    drill_require_stellar
fi

drill_start_timer
drill_log "Starting Drill 4: Guardian Activation on $NETWORK ($CONTRACT_ID)"

GUARDIAN_ADDR=$(drill_resolve_address "$GUARDIAN_IDENTITY")
ADMIN_ADDR=$(drill_resolve_address "$IDENTITY")

drill_log "Step 1: Register guardian ($GUARDIAN_IDENTITY -> $GUARDIAN_ADDR) and verify is_guardian()"
drill_exec_stellar contract invoke     --id "$CONTRACT_ID"     --source "$IDENTITY"     --network "$NETWORK"     --     set_guardian     --guardian "$GUARDIAN_ADDR"

IS_GRD=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- is_guardian --user "$GUARDIAN_ADDR")
drill_log "is_guardian($GUARDIAN_ADDR): ${IS_GRD:-<dry-run>}"
if [ "$DRILL_DRY_RUN" -eq 0 ] && [ "$IS_GRD" != "true" ]; then
    drill_err "Expected is_guardian() == true, got: $IS_GRD"
    exit 1
fi

drill_log "Step 2: Activate guardian_pause() as $GUARDIAN_IDENTITY"
drill_exec_stellar contract invoke     --id "$CONTRACT_ID"     --source "$GUARDIAN_IDENTITY"     --network "$NETWORK"     --     guardian_pause     --guardian "$GUARDIAN_ADDR"     --message "$MESSAGE"

PAUSED_STATE=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- is_paused)
drill_log "Post-guardian_pause is_paused: ${PAUSED_STATE:-<dry-run>}"
if [ "$DRILL_DRY_RUN" -eq 0 ] && [ "$PAUSED_STATE" != "true" ]; then
    drill_err "Expected is_paused() == true after guardian_pause, got: $PAUSED_STATE"
    exit 1
fi

if [ "$GUARDIAN_ADDR" != "$ADMIN_ADDR" ]; then
    drill_log "Step 3: Confirm guardian cannot unilaterally unpause (simulation must fail)"
    if [ "$DRILL_DRY_RUN" -eq 1 ]; then
        printf '[dry-run] Expect failure: stellar contract invoke --id %q --source %q --network %q --send=no -- unpause\n' "$CONTRACT_ID" "$GUARDIAN_IDENTITY" "$NETWORK"
    elif stellar contract invoke --id "$CONTRACT_ID" --source "$GUARDIAN_IDENTITY" --network "$NETWORK" --send=no -- unpause >/dev/null 2>&1; then
        drill_err "Unexpected success: non-admin guardian should not be able to unpause."
        exit 1
    else
        drill_log "Verified: non-admin guardian cannot call unpause()."
    fi
fi

drill_log "Step 4: Admin resumes operations via unpause()"
drill_exec_stellar contract invoke     --id "$CONTRACT_ID"     --source "$IDENTITY"     --network "$NETWORK"     --     unpause

FINAL_PAUSED=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- is_paused)
drill_log "Final is_paused: ${FINAL_PAUSED:-<dry-run>}"
if [ "$DRILL_DRY_RUN" -eq 0 ] && [ "$FINAL_PAUSED" != "false" ]; then
    drill_err "Expected is_paused() == false after admin unpause, got: $FINAL_PAUSED"
    exit 1
fi

drill_finish_timer "Drill 4 (Guardian Activation)" "$TARGET_SECONDS"
