#![cfg(test)]

extern crate std;

use soroban_sdk::{
    contract, contractimpl, contracttype,
    testutils::{Address as _, Ledger as _},
    token, Address, Env, Vec,
};

use crate::{
    storage::ProposableParam,
    vault::{VaultContract, VaultContractClient},
};

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum ActionKind {
    Deposit,
    Donate,
    Harvest,
    Vote,
    Claim,
    Exit,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
struct Action {
    kind: ActionKind,
    amount: i128,
    proposal_id: u32,
}

#[contract]
struct Attacker;

#[contractimpl]
impl Attacker {
    pub fn execute(
        env: Env,
        vault: Address,
        stake_token: Address,
        actions: Vec<Action>,
    ) -> Vec<bool> {
        let actor = env.current_contract_address();
        let client = VaultContractClient::new(&env, &vault);
        let token = token::Client::new(&env, &stake_token);
        let mut shares = 0_i128;
        let mut votes = Vec::new(&env);

        for action in actions.iter() {
            match action.kind {
                ActionKind::Deposit => {
                    shares += client.stake(&actor, &action.amount);
                }
                ActionKind::Donate => token.transfer(&actor, &vault, &action.amount),
                ActionKind::Harvest => {
                    let _ = client.harvest(&actor);
                }
                ActionKind::Vote => {
                    let result = client.try_vote(&actor, &action.proposal_id, &true);
                    votes.push_back(matches!(result, Ok(Ok(()))));
                }
                ActionKind::Claim => {
                    let _ = client.claim(&actor);
                }
                ActionKind::Exit => {
                    if shares > 0 {
                        let _ = client.unstake(&actor, &shares);
                        shares = 0;
                    }
                }
            }
        }

        votes
    }
}

fn action(kind: ActionKind, amount: i128, proposal_id: u32) -> Action {
    Action {
        kind,
        amount,
        proposal_id,
    }
}

struct Fixture<'a> {
    env: Env,
    vault_id: Address,
    vault: VaultContractClient<'a>,
    token_id: Address,
    token: token::Client<'a>,
    token_admin: token::StellarAssetClient<'a>,
    attacker_id: Address,
}

impl<'a> Fixture<'a> {
    fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|ledger| {
            ledger.sequence_number = 1_000;
            ledger.min_temp_entry_ttl = 10_000_000;
            ledger.min_persistent_entry_ttl = 10_000_000;
            ledger.max_entry_ttl = 10_000_000;
        });

        let admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract(admin.clone());
        let token = token::Client::new(&env, &token_id);
        let token_admin = token::StellarAssetClient::new(&env, &token_id);
        let vault_id = env.register_contract(None, VaultContract);
        let vault = VaultContractClient::new(&env, &vault_id);
        vault.initialize(&admin, &token_id, &0, &None, &None);
        let attacker_id = env.register_contract(None, Attacker);
        token_admin.mint(&attacker_id, &2_000);

        Self {
            env,
            vault_id,
            vault,
            token_id,
            token,
            token_admin,
            attacker_id,
        }
    }

    fn execute(&self, actions: &[Action]) -> Vec<bool> {
        let mut steps = Vec::new(&self.env);
        for step in actions {
            steps.push_back(step.clone());
        }
        AttackerClient::new(&self.env, &self.attacker_id).execute(
            &self.vault_id,
            &self.token_id,
            &steps,
        )
    }
}

#[test]
fn donation_and_harvest_composition_cannot_extract_donated_tokens() {
    let f = Fixture::new();
    let initial_balance = f.token.balance(&f.attacker_id);
    let actions = [
        action(ActionKind::Deposit, 1_000, 0),
        action(ActionKind::Donate, 100, 0),
        action(ActionKind::Harvest, 0, 0),
        action(ActionKind::Exit, 0, 0),
    ];

    f.execute(&actions);

    assert!(f.token.balance(&f.attacker_id) <= initial_balance);
    assert_eq!(f.vault.vault_state(), (0, 0));
    assert_eq!(f.token.balance(&f.vault_id), 100);
}

#[test]
fn a_same_ledger_deposit_cannot_vote_and_then_exit() {
    let f = Fixture::new();
    let voter = Address::generate(&f.env);
    f.token_admin.mint(&voter, &1_000);
    f.vault.stake(&voter, &1_000);
    f.env.ledger().with_mut(|ledger| ledger.sequence_number += 1);
    let proposal_id = f
        .vault
        .create_proposal(&voter, &ProposableParam::RewardRate, &100, &100);

    let actions = [
        action(ActionKind::Deposit, 1_000, 0),
        action(ActionKind::Vote, 0, proposal_id),
        action(ActionKind::Exit, 0, 0),
    ];
    let vote_results = f.execute(&actions);

    assert_eq!(vote_results, soroban_sdk::vec![&f.env, false]);
    assert_eq!(f.vault.get_proposal(&proposal_id).unwrap().votes_for, 0);
    assert_eq!(f.vault.shares_of(&f.attacker_id), 0);
}

#[test]
fn a_same_ledger_claim_and_exit_cannot_create_rewards() {
    let f = Fixture::new();
    let initial_balance = f.token.balance(&f.attacker_id);
    let actions = [
        action(ActionKind::Deposit, 1_000, 0),
        action(ActionKind::Claim, 0, 0),
        action(ActionKind::Exit, 0, 0),
    ];

    f.execute(&actions);

    assert_eq!(f.token.balance(&f.attacker_id), initial_balance);
    assert_eq!(f.vault.total_rewards_paid(), 0);
    assert_eq!(f.vault.shares_of(&f.attacker_id), 0);
}
