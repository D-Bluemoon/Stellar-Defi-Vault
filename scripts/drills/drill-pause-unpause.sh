#!/usr/bin/env bash
# Drill 1: Emergency pause and unpause on Testnet (target <= 5 minutes / 300s).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
. "$SCRIPT_DIR/common.sh"

drill_load_env

CONTRACT_ID="${CONTRACT_ID:-}"
IDENTITY="${IDENTITY:-}"
NETWORK="${NETWORK:-testnet}"
REASON="${REASON:-SecurityIncident}"
MESSAGE="${MESSAGE:-drill-pause-unpause}"
TARGET_SECONDS=300

show_help() {
    cat <<'EOF'
Usage:
  scripts/drills/drill-pause-unpause.sh [options]

Options:
  --contract-id ID    Vault contract ID (or $CONTRACT_ID)
  --identity NAME     Admin Stellar identity (or $IDENTITY)
  --network NAME      Test network (default: testnet)
  --reason NAME       PauseReason variant (default: SecurityIncident)
  --message TEXT      Pause message <= 100 bytes (default: drill-pause-unpause)
  --dry-run           Print commands without submitting transactions
  -h, --help          Show this help
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --contract-id) CONTRACT_ID="${2:-}"; shift 2 ;;
        --identity) IDENTITY="${2:-}"; shift 2 ;;
        --network) NETWORK="${2:-}"; shift 2 ;;
        --reason) REASON="${2:-}"; shift 2 ;;
        --message) MESSAGE="${2:-}"; shift 2 ;;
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
drill_log "Starting Drill 1: Emergency Pause & Unpause on $NETWORK ($CONTRACT_ID)"

drill_log "Step 1: Verify baseline unpaused state"
BEFORE=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- is_paused)
drill_log "Baseline is_paused: ${BEFORE:-<dry-run>}"

drill_log "Step 2: Execute emergency pause (reason=$REASON)"
drill_exec_stellar contract invoke     --id "$CONTRACT_ID"     --source "$IDENTITY"     --network "$NETWORK"     --     pause     --reason "$REASON"     --message "$MESSAGE"

drill_log "Step 3: Confirm paused state and pause metadata"
AFTER_PAUSE=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- is_paused)
drill_log "Post-pause is_paused: ${AFTER_PAUSE:-<dry-run>}"
if [ "$DRILL_DRY_RUN" -eq 0 ] && [ "$AFTER_PAUSE" != "true" ]; then
    drill_err "Expected is_paused() == true after pause, got: $AFTER_PAUSE"
    exit 1
fi
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- get_pause_info

drill_log "Step 4: Verify deposit limit reports 0 while paused"
IDENTITY_ADDR=$(drill_resolve_address "$IDENTITY")
drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- max_deposit --user "$IDENTITY_ADDR"

drill_log "Step 5: Resume vault via unpause()"
drill_exec_stellar contract invoke     --id "$CONTRACT_ID"     --source "$IDENTITY"     --network "$NETWORK"     --     unpause

AFTER_UNPAUSE=$(drill_exec_stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --send=no -- is_paused)
drill_log "Post-unpause is_paused: ${AFTER_UNPAUSE:-<dry-run>}"
if [ "$DRILL_DRY_RUN" -eq 0 ] && [ "$AFTER_UNPAUSE" != "false" ]; then
    drill_err "Expected is_paused() == false after unpause, got: $AFTER_UNPAUSE"
    exit 1
fi

drill_finish_timer "Drill 1 (Emergency Pause & Unpause)" "$TARGET_SECONDS"
