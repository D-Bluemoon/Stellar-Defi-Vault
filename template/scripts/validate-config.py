from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path


def main() -> int:
    path = Path(sys.argv[1] if len(sys.argv) > 1 else "config/pool.toml")
    with path.open("rb") as handle:
        config = tomllib.load(handle)

    errors: list[str] = []
    network = config.get("network", {})
    contract = config.get("contract", {})

    if network.get("name") not in {"testnet", "mainnet"}:
        errors.append("network.name must be testnet or mainnet")
    if not str(network.get("rpc_url", "")).startswith("https://"):
        errors.append("network.rpc_url must use HTTPS")
    if not network.get("network_passphrase"):
        errors.append("network.network_passphrase is required")

    if not contract.get("pool_name"):
        errors.append("contract.pool_name is required")
    token = str(contract.get("token_address", ""))
    if not re.fullmatch(r"C[A-Z2-7]{55}", token):
        errors.append("contract.token_address must be a valid Soroban contract address")

    if errors:
        print(f"Invalid {path}:")
        for error in errors:
            print(f"  - {error}")
        return 1

    print(f"Valid {path}: {contract['pool_name']} on {network['name']}")
    return 0


raise SystemExit(main())
