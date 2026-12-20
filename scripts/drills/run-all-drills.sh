#!/usr/bin/env bash
# Orchestrates all five operational Testnet drills (issue #1062) and prints a
# drill-log reminder.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
. "$SCRIPT_DIR/common.sh"

drill_load_env

FORWARD_ARGS=()
RUN_UPGRADE=1
RUN_ROTATION=1
RUN_GUARDIAN=1

show_help() {
    cat <<'EOF'
Usage:
  scripts/drills/run-all-drills.sh [options]

Options:
  --contract-id ID      Vault contract ID (or $CONTRACT_ID)
  --identity NAME       Admin Stellar identity (or $IDENTITY)
  --new-admin NAME      New admin identity for Drill 3 (or $NEW_ADMIN_IDENTITY)
  --guardian NAME       Guardian identity for Drill 4 (or $GUARDIAN_IDENTITY)
  --prior-hash HEX      Prior Wasm hash for Drill 2 (or $PRIOR_WASM_HASH)
  --network NAME        Test network (default: testnet)
  --skip-upgrade        Skip Drill 2 (upgrade with rollback)
  --skip-rotation       Skip Drill 3 (admin key rotation)
  --skip-guardian       Skip Drill 4 (guardian activation)
  --dry-run             Pass --dry-run to all drill scripts
  -h, --help            Show this help
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --contract-id|--identity|--network)
            FORWARD_ARGS+=("$1" "${2:-}")
            if [ "$1" = "--contract-id" ]; then CONTRACT_ID="${2:-}"; fi
            if [ "$1" = "--identity" ]; then IDENTITY="${2:-}"; fi
            if [ "$1" = "--network" ]; then NETWORK="${2:-}"; fi
            shift 2
            ;;
        --new-admin) NEW_ADMIN_IDENTITY="${2:-}"; shift 2 ;;
        --guardian) GUARDIAN_IDENTITY="${2:-}"; shift 2 ;;
        --prior-hash) PRIOR_WASM_HASH="${2:-}"; shift 2 ;;
        --skip-upgrade) RUN_UPGRADE=0; shift ;;
        --skip-rotation) RUN_ROTATION=0; shift ;;
        --skip-guardian) RUN_GUARDIAN=0; shift ;;
        --dry-run) DRILL_DRY_RUN=1; FORWARD_ARGS+=("--dry-run"); shift ;;
        -h|--help) show_help; exit 0 ;;
        *) drill_err "Unknown argument: $1"; show_help; exit 1 ;;
    esac
done

export CONTRACT_ID="${CONTRACT_ID:-}"
export IDENTITY="${IDENTITY:-}"
export NETWORK="${NETWORK:-testnet}"
drill_require_config

SUITE_START=$(date -u +%Y-%m-%dT%H:%M:%SZ)
drill_log "Running Testnet operational drill suite at $SUITE_START"

"$SCRIPT_DIR/drill-pause-unpause.sh" "${FORWARD_ARGS[@]}"

if [ "$RUN_UPGRADE" -eq 1 ]; then
    UPG_ARGS=("${FORWARD_ARGS[@]}")
    if [ -n "${PRIOR_WASM_HASH:-}" ]; then
        UPG_ARGS+=(--prior-hash "$PRIOR_WASM_HASH")
    fi
    "$SCRIPT_DIR/drill-upgrade-rollback.sh" "${UPG_ARGS[@]}"
fi

if [ "$RUN_ROTATION" -eq 1 ]; then
    ROT_ARGS=("${FORWARD_ARGS[@]}")
    if [ -n "${NEW_ADMIN_IDENTITY:-}" ]; then
        ROT_ARGS+=(--new-admin "$NEW_ADMIN_IDENTITY")
    fi
    "$SCRIPT_DIR/drill-key-rotation.sh" "${ROT_ARGS[@]}"
fi

if [ "$RUN_GUARDIAN" -eq 1 ]; then
    GRD_ARGS=("${FORWARD_ARGS[@]}")
    if [ -n "${GUARDIAN_IDENTITY:-}" ]; then
        GRD_ARGS+=(--guardian "$GUARDIAN_IDENTITY")
    fi
    "$SCRIPT_DIR/drill-guardian-activation.sh" "${GRD_ARGS[@]}"
fi

"$SCRIPT_DIR/drill-restore-archived.sh" "${FORWARD_ARGS[@]}"

SUITE_END=$(date -u +%Y-%m-%dT%H:%M:%SZ)
drill_log "All selected operational drills completed ($SUITE_START -> $SUITE_END)."
drill_log "Record results using the Drill Log Template in docs/DRILLS.md."
