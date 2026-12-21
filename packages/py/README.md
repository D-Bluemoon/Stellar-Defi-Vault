# Stellar DeFi Vault Python Analytics

Typed RPC reads and pandas helpers for pool researchers and quants.

```python
from stellar_defi_vault import VaultClient

vault = VaultClient(
    rpc_url="https://soroban-testnet.stellar.org",
    contract_id="C...",
)
position = vault.position_of("G...")
pool = vault.pool_stats()
events = vault.events(start_ledger=100)
```

The package pins `stellar-sdk==17.0.2` and `pandas==2.2.3`.
