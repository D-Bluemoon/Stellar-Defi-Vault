# Stellar DeFi Vault Rust Client

No-std Soroban client crate for cross-contract integrations with the
Stellar DeFi Vault.

```rust
use stellar_defi_vault_client::VaultClient;

let client = VaultClient::new(&env, &vault);
let shares = client.shares_of(&user);
```

The crate version is tied to the contract `INTERFACE_VERSION` (`1.0.0`).
