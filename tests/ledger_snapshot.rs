//! Regression checks replayed from a ledger snapshot of the deployed vault
//! (issue #1121).
//!
//! `scripts/export-ledger-snapshot.sh` writes `tests/snapshots/ledger/vault.json`
//! and `contract_id.txt`. `Env::from_ledger_snapshot_file` (soroban-sdk 29)
//! loads that ledger into a test environment, so these tests run against real
//! state instead of a synthetic fixture. Without a committed snapshot they
//! skip, so a fresh checkout still passes.

use soroban_sdk::{Address, Env};
use std::{fs, path::PathBuf};
use stellar_defi_vault::vault::VaultContractClient;

/// Largest snapshot allowed in the repository, in bytes.
const MAX_SNAPSHOT_BYTES: u64 = 5 * 1024 * 1024;

fn snapshot_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("snapshots")
        .join("ledger")
}

/// Builds the environment from the committed snapshot, or `None` if there is none.
fn snapshot_env() -> Option<(Env, Address)> {
    let dir = snapshot_dir();
    let file = dir.join("vault.json");
    if !file.exists() {
        eprintln!("no ledger snapshot at {}, skipping", file.display());
        return None;
    }
    let size = fs::metadata(&file).expect("snapshot metadata").len();
    assert!(
        size <= MAX_SNAPSHOT_BYTES,
        "snapshot is {size} bytes, over the {MAX_SNAPSHOT_BYTES} byte limit"
    );
    let id = fs::read_to_string(dir.join("contract_id.txt"))
        .expect("contract_id.txt must sit next to vault.json");

    let env = Env::from_ledger_snapshot_file(&file);
    env.mock_all_auths();
    let contract = Address::from_str(&env, id.trim());
    Some((env, contract))
}

#[test]
fn snapshot_vault_state_is_readable_and_stable() {
    let Some((env, contract)) = snapshot_env() else {
        return;
    };
    let vault = VaultContractClient::new(&env, &contract);

    let (total_shares, total_deposited) = vault.vault_state();
    assert!(total_shares >= 0, "total shares must not be negative");
    assert!(total_deposited >= 0, "total deposited must not be negative");
    assert_eq!((total_shares, total_deposited), vault.vault_state());
}

#[test]
fn snapshot_unstake_fee_is_a_valid_basis_point_value() {
    let Some((env, contract)) = snapshot_env() else {
        return;
    };
    let vault = VaultContractClient::new(&env, &contract);

    assert!(vault.get_unstake_fee_bps() <= 10_000);
}
