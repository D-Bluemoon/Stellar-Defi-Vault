//! Pool-wide rolling outflow cap (issue #1042).
//!
//! The circuit breaker limits one transaction and the daily limit is per user.
//! This caps total outflow across all users in a rolling window, so a
//! coordinated drain is slowed however it is split.
//!
//! `unstake` is covered. `emergency_withdraw` and withdraw-only mode are
//! exempt on purpose: they are the escape hatches and must never be blocked.
//! Counters live in temporary storage, so they expire with the window.
//!
//! Tradeoff: during a rush this slows exits for everyone, not just the
//! largest withdrawer. Pick `bps_of_tvl` and the window accordingly.

use soroban_sdk::{
    contracterror, contractimpl, contracttype, panic_with_error, symbol_short, Address, Env,
    Symbol,
};

use crate::vault::{VaultContract, VaultContractArgs, VaultContractClient};

const CONFIG_KEY: Symbol = symbol_short!("outcfg");
const WINDOW_KEY: Symbol = symbol_short!("outwin");
const BPS: i128 = 10_000;

/// Errors for the pool outflow cap.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum PoolOutflowError {
    /// Caller is not the admin.
    Unauthorized = 1,
    /// `bps_of_tvl` is above 10_000.
    InvalidBps = 2,
    /// The rolling window's total outflow would exceed the cap.
    PoolOutflowCapReached = 3,
}

/// Cap terms: share of TVL allowed out per window.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct PoolOutflowConfig {
    /// Cap as basis points of TVL; 0 disables.
    pub bps_of_tvl: u32,
    /// Window length in ledgers.
    pub window_ledgers: u32,
}

/// Running total for the current window.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct OutflowWindow {
    /// First ledger of this window.
    pub start_ledger: u32,
    /// TVL when the window opened (cap base).
    pub tvl_at_start: i128,
    /// Outflow recorded so far.
    pub total_out: i128,
}

fn config(env: &Env) -> Option<PoolOutflowConfig> {
    env.storage().instance().get(&CONFIG_KEY)
}

fn current_window(env: &Env, cfg: &PoolOutflowConfig) -> OutflowWindow {
    let now = env.ledger().sequence();
    let stored: Option<OutflowWindow> = env.storage().temporary().get(&WINDOW_KEY);
    match stored {
        Some(w) if now < w.start_ledger.saturating_add(cfg.window_ledgers) => w,
        _ => OutflowWindow {
            start_ledger: now,
            tvl_at_start: crate::balance::get_total_deposited(env),
            total_out: 0,
        },
    }
}

fn cap_of(cfg: &PoolOutflowConfig, w: &OutflowWindow) -> i128 {
    w.tvl_at_start
        .saturating_mul(cfg.bps_of_tvl as i128)
        .checked_div(BPS)
        .unwrap_or(0)
}

/// Records `amount` against the window; reverts with `PoolOutflowCapReached`
/// once the window total would exceed the cap. No-op when disabled.
pub fn enforce_and_record(env: &Env, amount: i128) {
    let cfg = match config(env) {
        Some(c) if c.bps_of_tvl > 0 && c.window_ledgers > 0 => c,
        _ => return,
    };
    let mut w = current_window(env, &cfg);
    let total = w.total_out.saturating_add(amount);
    if total > cap_of(&cfg, &w) {
        panic_with_error!(env, PoolOutflowError::PoolOutflowCapReached);
    }
    w.total_out = total;
    env.storage().temporary().set(&WINDOW_KEY, &w);
    env.storage()
        .temporary()
        .extend_ttl(&WINDOW_KEY, cfg.window_ledgers, cfg.window_ledgers);
}

#[contractimpl]
impl VaultContract {
    /// Admin: sets the pool-wide rolling outflow cap. `bps_of_tvl = 0` disables it.
    pub fn set_pool_outflow_cap(
        env: Env,
        admin: Address,
        bps_of_tvl: u32,
        window_ledgers: u32,
    ) -> Result<(), PoolOutflowError> {
        let stored = crate::admin::get_admin(&env).map_err(|_| PoolOutflowError::Unauthorized)?;
        if admin != stored {
            return Err(PoolOutflowError::Unauthorized);
        }
        admin.require_auth();
        if bps_of_tvl as i128 > BPS {
            return Err(PoolOutflowError::InvalidBps);
        }
        env.storage().instance().set(
            &CONFIG_KEY,
            &PoolOutflowConfig {
                bps_of_tvl,
                window_ledgers,
            },
        );
        env.storage().temporary().remove(&WINDOW_KEY);
        Ok(())
    }

    /// Outflow still allowed in the current window; `i128::MAX` when disabled.
    pub fn get_remaining_outflow(env: Env) -> i128 {
        match config(&env) {
            Some(c) if c.bps_of_tvl > 0 && c.window_ledgers > 0 => {
                let w = current_window(&env, &c);
                (cap_of(&c, &w) - w.total_out).max(0)
            }
            _ => i128::MAX,
        }
    }
}
