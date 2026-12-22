#![cfg(test)]
//! Issue #1102: core calls on maximally populated state.
//!
//! Few-user tests miss budget and size problems, so this fills each bounded
//! structure to its documented limit and re-measures deposit, withdraw, claim
//! and exit against the committed baseline in `resource-cost-baseline.csv`.
//!
//! [`populate_to_limits`] is the helper. It fills:
//! - the depositor registry to `MAX_DEPOSITOR_SCAN` positions, and
//! - one user's stake history to `MAX_STAKE_HISTORY` entries.
//!
//! A breach names the structure that was populated and the operation.
//! This does not deploy a previous release Wasm; that needs a release artifact.

extern crate std;

use std::{format, string::String, vec::Vec};

use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    token, Address, Env,
};

use crate::{
    test_resource_costs::baseline_for,
    vault::{VaultContract, VaultContractClient, MAX_DEPOSITOR_SCAN, MAX_STAKE_HISTORY},
};

/// The populated structures, for failure messages.
const POPULATED: &str =
    "depositor registry (MAX_DEPOSITOR_SCAN positions) + stake history (MAX_STAKE_HISTORY entries)";

/// The baseline has rows for 1, 100 and 1000 depositors. The registry limit
/// sits below 1000, so the 1000-depositor row is the ceiling to hold it to.
const BASELINE_DEPOSITORS: u32 = 1000;

struct Populated<'a> {
    env: Env,
    vault: VaultContractClient<'a>,
    token_admin: token::StellarAssetClient<'a>,
    users: Vec<Address>,
}

/// Fills every bounded structure to its documented maximum.
fn populate_to_limits<'a>() -> Populated<'a> {
    let env = Env::default();
    env.mock_all_auths();
    // budget-ok: fixture construction is not charged to the measured calls.
    env.budget().reset_unlimited();
    env.ledger().with_mut(|ledger| {
        ledger.min_temp_entry_ttl = 10_000_000;
        ledger.min_persistent_entry_ttl = 10_000_000;
        ledger.max_entry_ttl = 10_000_000;
        ledger.sequence_number = 1_000;
    });

    let admin = Address::generate(&env);
    let token_id = env.register_stellar_asset_contract(admin.clone());
    let token_admin = token::StellarAssetClient::new(&env, &token_id);
    let vault_id = env.register_contract(None, VaultContract);
    let vault = VaultContractClient::new(&env, &vault_id);
    vault.initialize(&admin, &token_id, &0_u32, &None, &None);

    let mut users = Vec::new();
    for _ in 0..MAX_DEPOSITOR_SCAN {
        let user = Address::generate(&env);
        token_admin.mint(&user, &1_000);
        // budget-ok: seeding is not charged to the measured calls.
        env.budget().reset_unlimited();
        vault.stake(&user, &1_000);
        users.push(user);
    }

    // Fill one user's stake history past its cap.
    let busy = users[0].clone();
    token_admin.mint(&busy, &(MAX_STAKE_HISTORY as i128 + 1));
    for _ in 0..=MAX_STAKE_HISTORY {
        // budget-ok: seeding is not charged to the measured calls.
        env.budget().reset_unlimited();
        vault.stake(&busy, &1);
    }

    Populated {
        env,
        vault,
        token_admin,
        users,
    }
}

fn measure(env: &Env, call: impl FnOnce()) -> (u64, u64) {
    // budget-ok: collect a complete measurement, including over-limit regressions.
    env.budget().reset_unlimited();
    call();
    (
        env.budget().cpu_instruction_cost(),
        env.budget().memory_bytes_cost(),
    )
}

#[test]
fn core_calls_stay_within_baseline_on_fully_populated_state() {
    let p = populate_to_limits();
    let newcomer = Address::generate(&p.env);
    p.token_admin.mint(&newcomer, &1_000);
    let busy = &p.users[0];

    let operations: [(&str, (u64, u64)); 4] = [
        (
            "deposit",
            measure(&p.env, || {
                p.vault.deposit(&newcomer, &1_000, &None);
            }),
        ),
        (
            "withdraw",
            measure(&p.env, || {
                p.vault.withdraw(busy, &1);
            }),
        ),
        (
            "claim",
            measure(&p.env, || {
                p.vault.claim(busy);
            }),
        ),
        (
            "exit",
            measure(&p.env, || {
                p.vault.unstake_all(busy);
            }),
        ),
    ];

    let mut failures: Vec<String> = Vec::new();
    for (operation, (cpu, memory)) in operations {
        let (base_cpu, base_memory, tolerance) = baseline_for(operation, BASELINE_DEPOSITORS);
        let allowed_cpu = base_cpu + base_cpu * tolerance / 100;
        let allowed_memory = base_memory + base_memory * tolerance / 100;
        if cpu > allowed_cpu {
            failures.push(format!(
                "{operation} CPU {cpu} > {allowed_cpu} with populated {POPULATED}"
            ));
        }
        if memory > allowed_memory {
            failures.push(format!(
                "{operation} memory {memory} > {allowed_memory} with populated {POPULATED}"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "budget breaches:\n{}",
        failures.join("\n")
    );
}
