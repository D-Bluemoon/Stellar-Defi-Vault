//! Streaming (drip) withdrawals (issue #1047).
//!
//! `start_drip_withdrawal` locks `shares` into a linear schedule over
//! `duration_ledgers`; `collect_drip` pays the portion released so far;
//! `cancel_drip` unlocks what has not been released.
//!
//! Each collection goes through the standard unstake path (`do_unstake_to`),
//! so the pool outflow cap, daily limit and fees apply at collection time,
//! priced at the then-current share price.
//!
//! Rewards: locked shares stay in the position and keep accruing; this module
//! does not exclude them. (The recommended no-rewards policy needs a change in
//! reward accrual and is left out of this minimal version.)

use soroban_sdk::{
    contracterror, contractimpl, contracttype, panic_with_error, symbol_short, Address, Env,
    Symbol,
};

use crate::balance;
use crate::errors::VaultError;
use crate::vault::{VaultContract, VaultContractArgs, VaultContractClient};

const DRIP_KEY: Symbol = symbol_short!("drip");

/// Errors for drip withdrawals.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum DripError {
    /// Zero shares or zero duration.
    InvalidTerms = 1,
    /// A drip is already running for this user.
    DripExists = 2,
    /// No drip for this user.
    NoDrip = 3,
    /// Not enough unlocked shares to start the drip.
    InsufficientShares = 4,
    /// The exit would dip into shares locked in a drip.
    SharesLocked = 5,
}

/// A running drip schedule.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Drip {
    /// Shares in the schedule when it started.
    pub total_shares: i128,
    /// Shares already released and paid out.
    pub collected_shares: i128,
    /// Ledger the schedule started.
    pub start_ledger: u32,
    /// Schedule length in ledgers.
    pub duration: u32,
}

fn get_drip(env: &Env, user: &Address) -> Option<Drip> {
    env.storage().persistent().get(&(DRIP_KEY, user.clone()))
}

fn released(env: &Env, d: &Drip) -> i128 {
    let elapsed = env.ledger().sequence().saturating_sub(d.start_ledger).min(d.duration);
    d.total_shares * (elapsed as i128) / (d.duration as i128)
}

/// Reverts with `SharesLocked` if unstaking `shares` would dip into shares still locked in a drip.
pub fn require_unlocked(env: &Env, staker: &Address, shares: i128) {
    if let Some(d) = get_drip(env, staker) {
        let locked = d.total_shares - d.collected_shares;
        if balance::get_shares(env, staker).saturating_sub(shares) < locked {
            panic_with_error!(env, DripError::SharesLocked);
        }
    }
}

#[contractimpl]
impl VaultContract {
    /// Locks `shares` into a linear release over `duration_ledgers`.
    pub fn start_drip_withdrawal(
        env: Env,
        user: Address,
        shares: i128,
        duration_ledgers: u32,
    ) -> Result<(), VaultError> {
        user.require_auth();
        if shares <= 0 || duration_ledgers == 0 {
            panic_with_error!(&env, DripError::InvalidTerms);
        }
        if get_drip(&env, &user).is_some() {
            panic_with_error!(&env, DripError::DripExists);
        }
        if balance::get_shares(&env, &user) < shares {
            panic_with_error!(&env, DripError::InsufficientShares);
        }
        let drip = Drip {
            total_shares: shares,
            collected_shares: 0,
            start_ledger: env.ledger().sequence(),
            duration: duration_ledgers,
        };
        env.storage().persistent().set(&(DRIP_KEY, user), &drip);
        Ok(())
    }

    /// Pays the portion released so far. Returns the tokens paid.
    pub fn collect_drip(env: Env, user: Address) -> Result<i128, VaultError> {
        user.require_auth();
        let mut drip = get_drip(&env, &user).unwrap_or_else(|| panic_with_error!(&env, DripError::NoDrip));
        let due = released(&env, &drip) - drip.collected_shares;
        if due <= 0 {
            return Ok(0);
        }
        // Unlock the due shares first so the unstake path lets them through.
        drip.collected_shares += due;
        if drip.collected_shares >= drip.total_shares {
            env.storage().persistent().remove(&(DRIP_KEY, user.clone()));
        } else {
            env.storage().persistent().set(&(DRIP_KEY, user.clone()), &drip);
        }
        VaultContract::do_unstake_to(&env, &user, due, &user)
    }

    /// Cancels the drip; unreleased shares become freely usable again.
    pub fn cancel_drip(env: Env, user: Address) -> Result<(), VaultError> {
        user.require_auth();
        if get_drip(&env, &user).is_none() {
            panic_with_error!(&env, DripError::NoDrip);
        }
        env.storage().persistent().remove(&(DRIP_KEY, user));
        Ok(())
    }

    /// Read-only: the user's drip schedule, if any.
    pub fn get_drip(env: Env, user: Address) -> Option<Drip> {
        get_drip(&env, &user)
    }
}
