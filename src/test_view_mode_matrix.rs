#![cfg(test)]
//! Issue #1098: view functions must keep working in every pool mode and with
//! optional features unconfigured.
//!
//! [`VIEWS`] is the registry. Each entry calls one view through its `try_`
//! client, so a revert shows up as a failed check instead of aborting the test.
//! Add new view functions to the registry to cover them in every mode. The
//! matrix runs every registered view in every `PoolMode` against a minimal
//! config (no oracle, strategies, governance, fees, or rewards set up).
//! `PoolMode` has no insolvent variant today, so there is no insolvent row.

extern crate std;

use std::{format, string::String, vec::Vec};

use soroban_sdk::{testutils::Address as _, token, Address, Env};

use crate::{
    storage::PauseReason,
    vault::{VaultContract, VaultContractClient},
    withdraw_only_mode::PoolMode,
};

type ViewCall = fn(&VaultContractClient<'_>, &Address, &Env) -> bool;

/// Registry of view functions: name and a call that returns `true` when the
/// view did not revert.
const VIEWS: &[(&str, ViewCall)] = &[
    ("get_pool_mode", |v, _, _| v.try_get_pool_mode().is_ok()),
    ("is_paused", |v, _, _| v.try_is_paused().is_ok()),
    ("get_version", |v, _, _| v.try_get_version().is_ok()),
    ("get_admin", |v, _, _| v.try_get_admin().is_ok()),
    ("get_stake_token", |v, _, _| v.try_get_stake_token().is_ok()),
    ("total_staked", |v, _, _| v.try_total_staked().is_ok()),
    ("shares_of", |v, u, _| v.try_shares_of(u).is_ok()),
    ("preview_deposit", |v, _, _| {
        v.try_preview_deposit(&1_000).is_ok()
    }),
    ("preview_redeem", |v, _, _| {
        v.try_preview_redeem(&1_000).is_ok()
    }),
    ("get_unstake_fee_quote", |v, u, _| {
        v.try_get_unstake_fee_quote(u, &1_000).is_ok()
    }),
    ("get_reward_pool_balance", |v, _, _| {
        v.try_get_reward_pool_balance().is_ok()
    }),
    ("get_apy", |v, _, _| v.try_get_apy().is_ok()),
    ("get_position_count", |v, u, _| {
        v.try_get_position_count(u).is_ok()
    }),
    ("get_position_age", |v, u, _| {
        v.try_get_position_age(u).is_ok()
    }),
    ("get_position_multiplier", |v, u, _| {
        v.try_get_position_multiplier(u).is_ok()
    }),
    ("get_guardian", |v, _, _| v.try_get_guardian().is_ok()),
    ("project_reward", |v, u, e| {
        v.try_project_reward(u, &e.ledger().sequence()).is_ok()
    }),
];

fn build(mode: &PoolMode) -> (Env, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    let token_addr = env.register_stellar_asset_contract(admin.clone());
    let token_admin = token::StellarAssetClient::new(&env, &token_addr);
    let vault_id = env.register_contract(None, VaultContract);
    let vault = VaultContractClient::new(&env, &vault_id);
    vault.initialize(&admin, &token_addr, &0_u32, &None, &None);

    token_admin.mint(&user, &1_000_000);
    vault.deposit(&user, &1_000_000, &None);

    match mode {
        PoolMode::Normal => {}
        PoolMode::Paused => vault.pause(
            &PauseReason::Other,
            &soroban_sdk::String::from_str(&env, "view matrix"),
        ),
        PoolMode::WithdrawOnly => vault.enter_withdraw_only_mode(&admin),
    }
    assert_eq!(vault.get_pool_mode(), *mode);
    (env, vault_id, user)
}

#[test]
fn every_view_works_in_every_pool_mode() {
    let mut failures: Vec<String> = Vec::new();
    for mode in [PoolMode::Normal, PoolMode::Paused, PoolMode::WithdrawOnly] {
        let (env, vault_id, user) = build(&mode);
        let vault = VaultContractClient::new(&env, &vault_id);
        for (name, call) in VIEWS {
            if !call(&vault, &user, &env) {
                failures.push(format!("{name} reverted in {mode:?} mode"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "view failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn every_view_works_for_a_user_with_no_position_on_a_minimal_config() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let token_addr = env.register_stellar_asset_contract(admin.clone());
    let vault_id = env.register_contract(None, VaultContract);
    let vault = VaultContractClient::new(&env, &vault_id);
    vault.initialize(&admin, &token_addr, &0_u32, &None, &None);
    let stranger = Address::generate(&env);

    let failures: Vec<String> = VIEWS
        .iter()
        .filter(|(_, call)| !call(&vault, &stranger, &env))
        .map(|(name, _)| format!("{name} reverted on a minimal config with no position"))
        .collect();
    assert!(
        failures.is_empty(),
        "view failures:\n{}",
        failures.join("\n")
    );
}
