# {{pool_name}}

Generated with the Stellar DeFi Vault `template/` cargo-generate template.

## Generate

From the upstream repository:

```bash
cargo generate --git https://github.com/Rickyy1017/Stellar-Defi-Vault.git \
  --subfolder template --name {{crate_name}}
```

The prompts configure the pool name, token contract, and network.

## Local checks

```bash
python3 scripts/validate-config.py config/pool.toml
cargo test --features testutils
cargo build --target wasm32v1-none --release
```

## Deploy

Configure a Stellar CLI identity named `deployer`, then run:

```bash
IDENTITY=deployer bash scripts/deploy.sh
```

For mainnet, also set `CONFIRM_MAINNET=YES`.

## Keeping in sync with upstream

Generated repositories are snapshots, not automatic forks. Pin and review
upstream interface changes before upgrading:

1. Track the upstream tag or commit in a branch.
2. Diff upstream template files into this repository.
3. Keep `rust-toolchain.toml`, `Cargo.toml` dependency pins, config validation,
   deployment scripts, and CI in sync deliberately.
4. Run tests and WASM builds before merging upstream changes.

Do not copy secrets or private keys into generated files.
