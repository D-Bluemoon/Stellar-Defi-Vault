#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"

python3 scripts/validate-config.py config/pool.toml

if ! command -v stellar >/dev/null 2>&1; then
  echo "stellar CLI is required" >&2
  exit 1
fi

NETWORK="{{network}}"
TOKEN_ID="{{token}}"
POOL_NAME="{{pool_name}}"
IDENTITY="${IDENTITY:-deployer}"

if [ "$NETWORK" = "mainnet" ] && [ "${CONFIRM_MAINNET:-}" != "YES" ]; then
  echo "Set CONFIRM_MAINNET=YES to deploy to mainnet" >&2
  exit 1
fi

stellar keys address "$IDENTITY" >/dev/null 2>&1 || {
  echo "Identity $IDENTITY is not configured" >&2
  exit 1
}

ADMIN_ADDRESS=$(stellar keys address "$IDENTITY")
cargo generate-lockfile
stellar contract build --optimize

WASM=$(find target/wasm32v1-none/release -maxdepth 1 -name '*.wasm' -type f -print -quit)
if [ -z "$WASM" ]; then
  echo "Built WASM artifact not found" >&2
  exit 1
fi
CONTRACT_ID=$(stellar contract deploy \
  --wasm "$WASM" \
  --source "$IDENTITY" \
  --network "$NETWORK" \
  -- \
  --admin "$ADMIN_ADDRESS" \
  --token "$TOKEN_ID" \
  --pool_name "$POOL_NAME")

echo "Deployed $POOL_NAME: $CONTRACT_ID"
