//! Cumulative share-price oracle (issue #1041).
//!
//! Spot share price can be moved within a ledger by donations or large
//! actions. This keeps a cumulative accumulator (price x elapsed ledgers) in a
//! bounded ring buffer so integrators can read a time-weighted price.
//!
//! Observations are recorded by `record_price_observation` (permissionless).
//! `observe` and `get_twap` are read-only.

use soroban_sdk::{contracterror, contractimpl, contracttype, symbol_short, Env, Symbol, Vec};

use crate::vault::{VaultContract, VaultContractArgs, VaultContractClient};

const OBS_KEY: Symbol = symbol_short!("twapobs");
const PRICE_KEY: Symbol = symbol_short!("twapprc");
/// Ring buffer capacity.
pub const MAX_OBSERVATIONS: u32 = 64;
/// Price scale: 1.0 = 10_000_000.
pub const PRICE_SCALE: i128 = 10_000_000;

/// Errors for the price oracle.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum TwapError {
    /// The window reaches further back than the stored history.
    WindowTooLong = 1,
    /// The window is zero.
    ZeroWindow = 2,
}

/// One accumulator checkpoint.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct PriceObservation {
    /// Sum of price x elapsed ledgers up to `ledger`.
    pub cumulative: i128,
    /// Ledger of this checkpoint.
    pub ledger: u32,
}

fn spot_price(env: &Env) -> i128 {
    let shares = crate::balance::get_total_shares(env);
    if shares <= 0 {
        return PRICE_SCALE;
    }
    crate::balance::get_total_deposited(env)
        .saturating_mul(PRICE_SCALE)
        .checked_div(shares)
        .unwrap_or(PRICE_SCALE)
}

fn observations(env: &Env) -> Vec<PriceObservation> {
    env.storage()
        .persistent()
        .get(&OBS_KEY)
        .unwrap_or_else(|| Vec::new(env))
}

/// Accumulator value at the current ledger, from the last checkpoint and price.
fn cumulative_now(env: &Env, last: &PriceObservation) -> i128 {
    let price: i128 = env.storage().persistent().get(&PRICE_KEY).unwrap_or(PRICE_SCALE);
    let elapsed = env.ledger().sequence().saturating_sub(last.ledger) as i128;
    last.cumulative.saturating_add(price.saturating_mul(elapsed))
}

#[contractimpl]
impl VaultContract {
    /// Permissionless: checkpoints the accumulator and stores the new spot price.
    pub fn record_price_observation(env: Env) {
        let now = env.ledger().sequence();
        let mut list = observations(&env);
        let cumulative = match list.last() {
            Some(last) => cumulative_now(&env, &last),
            None => 0,
        };
        if list.last().map(|l| l.ledger) == Some(now) {
            list.pop_back();
        }
        if list.len() >= MAX_OBSERVATIONS {
            list.pop_front();
        }
        list.push_back(PriceObservation {
            cumulative,
            ledger: now,
        });
        env.storage().persistent().set(&OBS_KEY, &list);
        env.storage().persistent().set(&PRICE_KEY, &spot_price(&env));
    }

    /// Current `(cumulative, ledger)`; `(0, current ledger)` before any observation.
    pub fn observe(env: Env) -> (i128, u32) {
        match observations(&env).last() {
            Some(last) => (cumulative_now(&env, &last), env.ledger().sequence()),
            None => (0, env.ledger().sequence()),
        }
    }

    /// Time-weighted average share price over the last `window_ledgers`.
    ///
    /// # Errors
    /// - `ZeroWindow`: `window_ledgers` is 0.
    /// - `WindowTooLong`: no stored observation is old enough.
    pub fn get_twap(env: Env, window_ledgers: u32) -> Result<i128, TwapError> {
        if window_ledgers == 0 {
            return Err(TwapError::ZeroWindow);
        }
        let list = observations(&env);
        let last = list.last().ok_or(TwapError::WindowTooLong)?;
        let now = env.ledger().sequence();
        let target = now.checked_sub(window_ledgers).ok_or(TwapError::WindowTooLong)?;

        let mut start: Option<PriceObservation> = None;
        for obs in list.iter() {
            if obs.ledger <= target {
                start = Some(obs);
            }
        }
        let start = start.ok_or(TwapError::WindowTooLong)?;
        let elapsed = (now - start.ledger) as i128;
        Ok(cumulative_now(&env, &last).saturating_sub(start.cumulative) / elapsed)
    }
}
