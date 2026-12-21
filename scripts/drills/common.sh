#!/usr/bin/env bash
# Shared helpers for operational testnet drills (issue #1062).
# Enforces a strict non-mainnet allowlist and supports --dry-run timing checks.
set -euo pipefail

MAINNET_PASSPHRASE="Public Global Stellar Network ; September 2015"
DRILL_START_EPOCH=0
DRILL_DRY_RUN=0

drill_log() {
    printf '[%s] %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*"
}

drill_err() {
    printf 'Error: %s\n' "$*" >&2
}

drill_load_env() {
    if [ -f .env ]; then
        set -a
        # shellcheck disable=SC1091
        . ./.env
        set +a
    fi
}

drill_require_stellar() {
    if ! command -v stellar >/dev/null 2>&1; then
        drill_err "stellar CLI is not installed or not on PATH."
        drill_err "Install with: cargo install --locked stellar-cli"
        exit 1
    fi
}

drill_enforce_testnet() {
    local net="${1:-${NETWORK:-testnet}}"
    local net_lc
    net_lc=$(printf '%s' "$net" | tr '[:upper:]' '[:lower:]')

    case "$net_lc" in
        testnet|futurenet|local|standalone) ;;
        *)
            drill_err "Refusing to run drill against network '$net'."
            drill_err "Only testnet, futurenet, local, or standalone are permitted."
            exit 1
            ;;
    esac

    if [ -n "${STELLAR_NETWORK_PASSPHRASE:-}" ] && [ "$STELLAR_NETWORK_PASSPHRASE" = "$MAINNET_PASSPHRASE" ]; then
        drill_err "Refusing to run drill: STELLAR_NETWORK_PASSPHRASE points to Stellar Mainnet."
        exit 1
    fi
    if [ -n "${NETWORK_PASSPHRASE:-}" ] && [ "$NETWORK_PASSPHRASE" = "$MAINNET_PASSPHRASE" ]; then
        drill_err "Refusing to run drill: NETWORK_PASSPHRASE points to Stellar Mainnet."
        exit 1
    fi
}

drill_require_config() {
    local contract_id="${CONTRACT_ID:-}"
    local identity="${IDENTITY:-}"
    local network="${NETWORK:-testnet}"

    drill_enforce_testnet "$network"

    if [ -z "$contract_id" ]; then
        drill_err "CONTRACT_ID is required (pass --contract-id or set CONTRACT_ID)."
        exit 1
    fi
    if [ -z "$identity" ]; then
        drill_err "IDENTITY is required (pass --identity or set IDENTITY)."
        exit 1
    fi
}

drill_start_timer() {
    DRILL_START_EPOCH=$(date +%s)
}

drill_finish_timer() {
    local label="$1"
    local target_seconds="$2"
    local end_epoch
    end_epoch=$(date +%s)
    local elapsed=$((end_epoch - DRILL_START_EPOCH))

    if [ "$elapsed" -le "$target_seconds" ]; then
        drill_log "PASS: $label completed in ${elapsed}s (target <= ${target_seconds}s)."
    else
        drill_log "WARN: $label took ${elapsed}s, exceeding target of ${target_seconds}s."
    fi
}

drill_exec_stellar() {
    if [ "$DRILL_DRY_RUN" -eq 1 ]; then
        printf '[dry-run] stellar'
        printf ' %q' "$@"
        printf '\n'
        return 0
    fi
    stellar "$@"
}

drill_resolve_address() {
    local id_name="$1"
    if [ "$DRILL_DRY_RUN" -eq 1 ]; then
        if command -v stellar >/dev/null 2>&1 && stellar keys address "$id_name" >/dev/null 2>&1; then
            stellar keys address "$id_name"
        else
            printf 'GDRYRUN_%s_ADDRESS' "$(printf '%s' "$id_name" | tr '[:lower:]-' '[:upper:]_')"
        fi
        return 0
    fi
    stellar keys address "$id_name"
}
