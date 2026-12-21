//! Guardian rate limiting (Issue #1052)

use soroban_sdk::{contractimpl, contracttype, symbol_short, Address, Env, Symbol};
use crate::vault::VaultContract;

const GUARDIAN_LIMITS_KEY: Symbol = symbol_short!("grd_lim");
const GUARDIAN_PAUSE_COUNT_KEY: Symbol = symbol_short!("grd_cnt");
const GUARDIAN_PAUSE_WINDOW_KEY: Symbol = symbol_short!("grd_win");

#[contracttype]
#[derive(Clone, Debug)]
pub struct GuardianLimits {
    pub max_pauses_per_period: u32,
    pub period_ledgers: u32,
    pub auto_expiry_ledgers: u32,
}

pub fn get_limits(env: &Env) -> Option<GuardianLimits> {
    env.storage().instance().get(&GUARDIAN_LIMITS_KEY)
}

pub fn get_pause_count(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&GUARDIAN_PAUSE_COUNT_KEY)
        .unwrap_or(0)
}

pub fn get_window_start(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&GUARDIAN_PAUSE_WINDOW_KEY)
        .unwrap_or(0)
}

#[contractimpl]
impl VaultContract {
    pub fn set_guardian_limits(
        env: Env,
        admin: Address,
        max_pauses_per_period: u32,
        period_ledgers: u32,
        auto_expiry_ledgers: u32,
    ) {
        admin.require_auth();
        
        let limits = GuardianLimits {
            max_pauses_per_period,
            period_ledgers,
            auto_expiry_ledgers,
        };
        
        env.storage().instance().set(&GUARDIAN_LIMITS_KEY, &limits);
    }

    pub fn can_guardian_pause(env: Env) -> bool {
        let limits = match get_limits(&env) {
            Some(l) => l,
            None => return true,
        };
        
        let current_ledger = env.ledger().sequence();
        let window_start = get_window_start(&env);
        let pause_count = get_pause_count(&env);
        
        if current_ledger > window_start + limits.period_ledgers {
            return true;
        }
        
        pause_count < limits.max_pauses_per_period
    }
}
