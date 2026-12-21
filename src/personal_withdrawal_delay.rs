//! Personal withdrawal delay users set on themselves (Issue #1050)

use soroban_sdk::{contractimpl, contracttype, Address, Env, Symbol};
use crate::vault::VaultContract;

#[contracttype]
#[derive(Clone, Debug)]
pub struct WithdrawalRequest {
    pub amount: i128,
    pub requested_at: u32,
    pub delay_ledgers: u32,
}

fn get_delay_key(user: &Address) -> (Symbol, Address) {
    (Symbol::new(&soroban_sdk::Env::default(), "wd_delay"), user.clone())
}

fn get_request_key(user: &Address) -> (Symbol, Address) {
    (Symbol::new(&soroban_sdk::Env::default(), "wd_req"), user.clone())
}

pub fn get_personal_delay(env: &Env, user: &Address) -> u32 {
    let key = (Symbol::new(env, "wd_delay"), user.clone());
    env.storage().persistent().get(&key).unwrap_or(0)
}

pub fn set_personal_delay(env: &Env, user: &Address, delay: u32) {
    let key = (Symbol::new(env, "wd_delay"), user.clone());
    env.storage().persistent().set(&key, &delay);
}

pub fn get_withdrawal_request(env: &Env, user: &Address) -> Option<WithdrawalRequest> {
    let key = (Symbol::new(env, "wd_req"), user.clone());
    env.storage().persistent().get(&key)
}

pub fn set_withdrawal_request(env: &Env, user: &Address, request: &WithdrawalRequest) {
    let key = (Symbol::new(env, "wd_req"), user.clone());
    env.storage().persistent().set(&key, request);
}

pub fn clear_withdrawal_request(env: &Env, user: &Address) {
    let key = (Symbol::new(env, "wd_req"), user.clone());
    env.storage().persistent().remove(&key);
}

#[contractimpl]
impl VaultContract {
    pub fn set_personal_withdrawal_delay(env: Env, user: Address, delay_ledgers: u32) {
        user.require_auth();
        
        let current_delay = get_personal_delay(&env, &user);
        
        if delay_ledgers > current_delay {
            set_personal_delay(&env, &user, delay_ledgers);
        } else {
            let pending_delay_ledger = env.ledger().sequence() + current_delay;
            env.storage().persistent().set(
                &(Symbol::new(&env, "pnd_dly"), user.clone()),
                &(delay_ledgers, pending_delay_ledger),
            );
        }
    }

    pub fn request_withdrawal(env: Env, user: Address, amount: i128) {
        user.require_auth();
        
        let delay = get_personal_delay(&env, &user);
        if delay == 0 {
            return;
        }
        
        let request = WithdrawalRequest {
            amount,
            requested_at: env.ledger().sequence(),
            delay_ledgers: delay,
        };
        
        set_withdrawal_request(&env, &user, &request);
    }

    pub fn complete_withdrawal(env: Env, user: Address) -> i128 {
        user.require_auth();
        
        let request = match get_withdrawal_request(&env, &user) {
            Some(r) => r,
            None => return 0,
        };
        
        let current_ledger = env.ledger().sequence();
        if current_ledger < request.requested_at + request.delay_ledgers {
            return 0;
        }
        
        clear_withdrawal_request(&env, &user);
        request.amount
    }

    pub fn cancel_withdrawal(env: Env, user: Address) {
        user.require_auth();
        clear_withdrawal_request(&env, &user);
    }
}
