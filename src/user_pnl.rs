//! Track per-user lifetime flows for profit/loss reporting (Issue #1051)

use soroban_sdk::{contractimpl, contracttype, Address, Env, Symbol};
use crate::vault::VaultContract;

#[contracttype]
#[derive(Clone, Debug)]
pub struct UserPnl {
    pub total_deposited: i128,
    pub total_withdrawn: i128,
    pub total_rewards_claimed: i128,
}

fn get_user_pnl_key(user: &Address) -> (Symbol, Address) {
    (Symbol::new(&soroban_sdk::Env::default(), "pnl"), user.clone())
}

pub fn get_user_pnl(env: &Env, user: &Address) -> UserPnl {
    let key = (Symbol::new(env, "pnl"), user.clone());
    env.storage()
        .persistent()
        .get(&key)
        .unwrap_or(UserPnl {
            total_deposited: 0,
            total_withdrawn: 0,
            total_rewards_claimed: 0,
        })
}

pub fn set_user_pnl(env: &Env, user: &Address, pnl: &UserPnl) {
    let key = (Symbol::new(env, "pnl"), user.clone());
    env.storage().persistent().set(&key, pnl);
}

pub fn track_deposit(env: &Env, user: &Address, amount: i128) {
    let mut pnl = get_user_pnl(env, user);
    pnl.total_deposited += amount;
    set_user_pnl(env, user, &pnl);
}

pub fn track_withdrawal(env: &Env, user: &Address, amount: i128) {
    let mut pnl = get_user_pnl(env, user);
    pnl.total_withdrawn += amount;
    set_user_pnl(env, user, &pnl);
}

pub fn track_claim(env: &Env, user: &Address, amount: i128) {
    let mut pnl = get_user_pnl(env, user);
    pnl.total_rewards_claimed += amount;
    set_user_pnl(env, user, &pnl);
}

#[contractimpl]
impl VaultContract {
    pub fn get_user_pnl(env: Env, user: Address) -> UserPnl {
        crate::user_pnl::get_user_pnl(&env, &user)
    }
}
