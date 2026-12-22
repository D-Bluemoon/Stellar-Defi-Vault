//! Grants with a mandatory lock (issue #1048).
//!
//! A funder deposits on behalf of a beneficiary. The granted shares cannot be
//! unstaked before `start + duration` (the beneficiary cannot shorten the
//! lock). If the grant is revocable, the funder can recover the *unvested*
//! part on a linear schedule; a non-revocable lock is final.
//!
//! Enforcement lives in `VaultContract::do_unstake_to`, so every exit path
//! (unstake, exit, withdraw_from, ...) respects it.

use soroban_sdk::{
    contracterror, contractimpl, contracttype, panic_with_error, symbol_short, Address, Env,
    Symbol,
};

use crate::balance;
use crate::errors::VaultError;
use crate::vault::{VaultContract, VaultContractArgs, VaultContractClient};

const GRANT_KEY: Symbol = symbol_short!("grant");

/// Errors for grant locks.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum GrantError {
    /// Zero duration.
    InvalidTerms = 1,
    /// The beneficiary already has a grant.
    GrantExists = 2,
    /// No grant for the beneficiary.
    NoGrant = 3,
    /// The grant is not revocable.
    NotRevocable = 4,
    /// Caller is not the grant's funder.
    Unauthorized = 5,
    /// The exit would dip into still-locked grant shares.
    GrantLocked = 6,
}

/// A locked grant.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    /// Who funded the grant.
    pub funder: Address,
    /// Shares granted and locked.
    pub shares: i128,
    /// Ledger the lock started.
    pub start_ledger: u32,
    /// Lock length in ledgers.
    pub duration: u32,
    /// Whether the funder may recover unvested shares.
    pub revocable: bool,
}

fn get_grant(env: &Env, beneficiary: &Address) -> Option<Grant> {
    env.storage().persistent().get(&(GRANT_KEY, beneficiary.clone()))
}

/// Shares still unvested at the current ledger (linear schedule).
fn unvested(env: &Env, g: &Grant) -> i128 {
    let elapsed = env.ledger().sequence().saturating_sub(g.start_ledger);
    if g.duration == 0 || elapsed >= g.duration {
        return 0;
    }
    g.shares * ((g.duration - elapsed) as i128) / (g.duration as i128)
}

/// Reverts with `GrantLocked` if unstaking `shares` would dip into locked grant shares.
pub fn require_unlocked(env: &Env, staker: &Address, shares: i128) {
    if let Some(g) = get_grant(env, staker) {
        let end = g.start_ledger.saturating_add(g.duration);
        if env.ledger().sequence() < end
            && balance::get_shares(env, staker).saturating_sub(shares) < g.shares
        {
            panic_with_error!(env, GrantError::GrantLocked);
        }
    }
}

#[contractimpl]
impl VaultContract {
    /// Deposits `amount` for `beneficiary` and locks the resulting shares for
    /// `lock_duration_ledgers`. Returns the shares granted.
    ///
    /// # Authorization
    /// `funder` must sign. Funding goes through the normal `stake_for` path, so
    /// pause, blocklist, whitelist and minimum checks apply.
    pub fn deposit_for_with_lock(
        env: Env,
        funder: Address,
        beneficiary: Address,
        amount: i128,
        lock_duration_ledgers: u32,
        revocable: bool,
    ) -> Result<i128, VaultError> {
        funder.require_auth();
        if lock_duration_ledgers == 0 {
            panic_with_error!(&env, GrantError::InvalidTerms);
        }
        if get_grant(&env, &beneficiary).is_some() {
            panic_with_error!(&env, GrantError::GrantExists);
        }

        // Fund through `stake_for` by acting as the beneficiary's delegate for
        // this call only; the previous delegate is restored afterwards.
        let previous = balance::get_delegate(&env, &beneficiary);
        balance::set_delegate(&env, &beneficiary, &funder);
        let shares = VaultContract::stake_for(env.clone(), funder.clone(), beneficiary.clone(), amount);
        match previous {
            Some(d) => balance::set_delegate(&env, &beneficiary, &d),
            None => balance::remove_delegate(&env, &beneficiary),
        }
        let shares = shares?;

        let grant = Grant {
            funder: funder.clone(),
            shares,
            start_ledger: env.ledger().sequence(),
            duration: lock_duration_ledgers,
            revocable,
        };
        env.storage().persistent().set(&(GRANT_KEY, beneficiary.clone()), &grant);
        env.events().publish(
            (symbol_short!("grant_new"), funder, beneficiary),
            (shares, lock_duration_ledgers, revocable),
        );
        Ok(shares)
    }

    /// Funder recovers the unvested part of a revocable grant. Returns the
    /// tokens paid to the funder.
    pub fn revoke_grant(env: Env, funder: Address, beneficiary: Address) -> Result<i128, VaultError> {
        funder.require_auth();
        let grant = get_grant(&env, &beneficiary).unwrap_or_else(|| panic_with_error!(&env, GrantError::NoGrant));
        if grant.funder != funder {
            panic_with_error!(&env, GrantError::Unauthorized);
        }
        if !grant.revocable {
            panic_with_error!(&env, GrantError::NotRevocable);
        }

        let unvested_shares = unvested(&env, &grant);
        // The grant ends here: whatever has vested is the beneficiary's, free.
        env.storage().persistent().remove(&(GRANT_KEY, beneficiary.clone()));

        let paid = if unvested_shares > 0 {
            VaultContract::do_unstake_to(&env, &beneficiary, unvested_shares, &funder)?
        } else {
            0
        };
        env.events()
            .publish((symbol_short!("grant_rev"), funder, beneficiary), (unvested_shares, paid));
        Ok(paid)
    }

    /// Read-only: the beneficiary's grant, if any.
    pub fn get_grant(env: Env, beneficiary: Address) -> Option<Grant> {
        get_grant(&env, &beneficiary)
    }
}
