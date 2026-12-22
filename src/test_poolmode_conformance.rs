#![cfg(test)]
//! Issue #1103: conformance test for the PoolMode model in `specs/poolmode.qnt`.
//!
//! Every `// TABLE paused withdrawOnly Action -> paused withdrawOnly` line in
//! the model is replayed against a real contract instance. The resulting
//! `get_pool_mode()` must match the mode the model predicts, so the model and
//! the contract cannot drift apart without this test failing.

extern crate std;

use std::{format, string::String, vec::Vec};

use soroban_sdk::{testutils::Address as _, Address, Env};

use crate::{
    storage::PauseReason,
    vault::{VaultContract, VaultContractClient},
    withdraw_only_mode::PoolMode,
};

const MODEL: &str = include_str!("../specs/poolmode.qnt");

fn mode_of(paused: bool, withdraw_only: bool) -> PoolMode {
    if paused {
        PoolMode::Paused
    } else if withdraw_only {
        PoolMode::WithdrawOnly
    } else {
        PoolMode::Normal
    }
}

fn parse_flag(word: &str) -> bool {
    match word {
        "true" => true,
        "false" => false,
        other => panic!("bad flag {other:?} in specs/poolmode.qnt TABLE"),
    }
}

/// Rows of the model's TABLE: (paused, withdraw_only, action, paused', withdraw_only').
fn model_table() -> Vec<(bool, bool, String, bool, bool)> {
    MODEL
        .lines()
        .filter_map(|line| line.trim().strip_prefix("// TABLE "))
        .filter(|rest| !rest.starts_with("paused "))
        .map(|rest| {
            let w: Vec<&str> = rest.split_whitespace().collect();
            assert_eq!(w.len(), 6, "bad TABLE line: {rest}");
            assert_eq!(w[3], "->", "bad TABLE line: {rest}");
            (
                parse_flag(w[0]),
                parse_flag(w[1]),
                String::from(w[2]),
                parse_flag(w[4]),
                parse_flag(w[5]),
            )
        })
        .collect()
}

fn new_vault_in_state<'a>(
    env: &'a Env,
    admin: &Address,
    paused: bool,
    withdraw_only: bool,
) -> VaultContractClient<'a> {
    let token = env.register_stellar_asset_contract(admin.clone());
    let vault_id = env.register_contract(None, VaultContract);
    let vault = VaultContractClient::new(env, &vault_id);
    vault.initialize(admin, &token, &0_u32, &None, &None);
    if withdraw_only {
        vault.enter_withdraw_only_mode(admin);
    }
    if paused {
        vault.pause(
            &PauseReason::Other,
            &soroban_sdk::String::from_str(env, "setup"),
        );
    }
    assert_eq!(vault.get_pool_mode(), mode_of(paused, withdraw_only));
    vault
}

#[test]
fn contract_transitions_match_the_model_table() {
    let table = model_table();
    assert_eq!(
        table.len(),
        20,
        "model TABLE must list 4 states x 5 actions"
    );

    let mut failures: Vec<String> = Vec::new();
    for (paused, withdraw_only, action, next_paused, next_withdraw_only) in table {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let guardian = Address::generate(&env);
        let vault = new_vault_in_state(&env, &admin, paused, withdraw_only);

        match action.as_str() {
            "AdminPause" => {
                let _ = vault.try_pause(
                    &PauseReason::Other,
                    &soroban_sdk::String::from_str(&env, "model"),
                );
            }
            "AdminUnpause" => {
                let _ = vault.try_unpause();
            }
            "AdminEnterWithdrawOnly" => {
                let _ = vault.try_enter_withdraw_only_mode(&admin);
            }
            "AdminExitWithdrawOnly" => {
                let _ = vault.try_exit_withdraw_only_mode(&admin);
            }
            "GuardianPause" => {
                vault.set_guardian(&guardian);
                let _ = vault
                    .try_guardian_pause(&guardian, &soroban_sdk::String::from_str(&env, "model"));
            }
            other => panic!("unknown action {other:?} in specs/poolmode.qnt TABLE"),
        }

        let expected = mode_of(next_paused, next_withdraw_only);
        let actual = vault.get_pool_mode();
        if actual != expected {
            failures.push(format!(
                "{action} from paused={paused} withdrawOnly={withdraw_only}: model says {expected:?}, contract is {actual:?}"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "model/contract mismatch:\n{}",
        failures.join("\n")
    );
}
