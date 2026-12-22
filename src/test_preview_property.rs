#![cfg(test)]
//! Issue #1099: property test that previews match real execution.
//!
//! Rule: a preview is exact when no state changes between the preview call
//! and the real call in the same ledger. For random pool states this compares
//!
//! - `preview_deposit(amount)` with the shares `deposit` actually mints,
//! - `preview_redeem(shares)` with the tokens `unstake` actually returns, and
//! - `project_reward(user, current_ledger)` with what `claim` actually pays.
//!
//! A failing case prints its proptest seed and is saved under
//! `proptest-regressions/`, which replays it on later runs. Fees are left
//! disabled (the default) so the previews are expected to be exact.

extern crate std;

use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    token, Address, Env,
};

use crate::vault::{VaultContract, VaultContractClient};

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        failure_persistence: Some(std::boxed::Box::new(
            FileFailurePersistence::SourceParallel("proptest-regressions"),
        )),
        ..ProptestConfig::default()
    })]

    #[test]
    fn previews_match_real_execution(
        seed in 1_000i128..5_000_000,
        amount in 1_000i128..5_000_000,
        redeem_percent in 1i128..=100,
        yield_ledgers in 0u32..2_000,
        reward_rate_bps in 0u32..1_000,
    ) {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.sequence_number = 1_000;
            li.min_temp_entry_ttl = 10_000_000;
            li.min_persistent_entry_ttl = 10_000_000;
            li.max_entry_ttl = 10_000_000;
        });

        let admin = Address::generate(&env);
        let alice = Address::generate(&env);
        let bob = Address::generate(&env);
        let token_addr = env.register_stellar_asset_contract(admin.clone());
        let token_admin = token::StellarAssetClient::new(&env, &token_addr);
        let token = token::Client::new(&env, &token_addr);
        let vault_id = env.register_contract(None, VaultContract);
        let vault = VaultContractClient::new(&env, &vault_id);
        vault.initialize(&admin, &token_addr, &0_u32, &None, &None);

        token_admin.mint(&alice, &10_000_000);
        token_admin.mint(&bob, &10_000_000);
        token_admin.mint(&admin, &100_000_000);
        vault.deposit(&bob, &seed, &None);
        if reward_rate_bps > 0 {
            vault.set_reward_rate_bps(&reward_rate_bps);
            vault.fund_reward_pool(&admin, &50_000_000);
        }

        // preview_deposit == shares minted
        let expected_shares = vault.preview_deposit(&amount);
        let before = vault.shares_of(&alice);
        vault.deposit(&alice, &amount, &None);
        let minted = vault.shares_of(&alice) - before;
        prop_assert_eq!(minted, expected_shares, "preview_deposit({}) mismatch", amount);

        // project_reward == claim, after some ledgers pass
        env.ledger().with_mut(|li| li.sequence_number += yield_ledgers);
        let projected = vault.project_reward(&alice, &env.ledger().sequence());
        let claimed = vault.claim(&alice);
        prop_assert_eq!(claimed, projected, "project_reward mismatch after {} ledgers", yield_ledgers);

        // preview_redeem == tokens returned by unstake
        let shares = (vault.shares_of(&alice) * redeem_percent / 100).max(1);
        let expected_out = vault.preview_redeem(&shares);
        let balance_before = token.balance(&alice);
        let returned = vault.unstake(&alice, &shares);
        prop_assert_eq!(returned, expected_out, "preview_redeem({}) mismatch", shares);
        prop_assert_eq!(token.balance(&alice) - balance_before, expected_out);
    }
}
