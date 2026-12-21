//! Auto-renewing locks with an opt-out (issue #1046).
//!
//! A user can enable auto-renew. When the lock expires, the user has an exit
//! window (`window_ledgers`, default one day) in which exits work normally.
//! Only after the window has passed can `renew_lock` (callable by a keeper)
//! start a new term. Disabling auto-renew stops renewals.
//!
//! The exit window is the consumer protection: without it a user could be
//! trapped by inattention.

use soroban_sdk::{contracterror, contractimpl, symbol_short, Address, Env, Symbol};

use crate::balance;
use crate::storage::DataKey;
use crate::vault::{VaultContract, VaultContractArgs, VaultContractClient};

const ENABLED_KEY: Symbol = symbol_short!("arenew");
const WINDOW_KEY: Symbol = symbol_short!("arwin");
/// Default exit window: about one day at 5s ledgers.
pub const DEFAULT_WINDOW_LEDGERS: u32 = 17_280;

/// Errors for auto-renew.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum AutoRenewError {
    /// Caller is not the admin.
    Unauthorized = 1,
    /// Positions are one per user; `position_id` must be 0.
    PositionNotFound = 2,
    /// The user has not enabled auto-renew.
    NotEnabled = 3,
    /// The current term has not expired yet.
    NotExpired = 4,
    /// Expired, but the user's exit window is still open.
    ExitWindowOpen = 5,
}

fn window(env: &Env) -> u32 {
    env.storage().instance().get(&WINDOW_KEY).unwrap_or(DEFAULT_WINDOW_LEDGERS)
}

#[contractimpl]
impl VaultContract {
    /// Admin: sets the exit window length in ledgers.
    pub fn set_renew_window(env: Env, admin: Address, window_ledgers: u32) -> Result<(), AutoRenewError> {
        let stored = crate::admin::get_admin(&env).map_err(|_| AutoRenewError::Unauthorized)?;
        if admin != stored {
            return Err(AutoRenewError::Unauthorized);
        }
        admin.require_auth();
        env.storage().instance().set(&WINDOW_KEY, &window_ledgers);
        Ok(())
    }

    /// Enables or disables auto-renew for `user`'s position (`position_id` must be 0).
    pub fn set_auto_renew(
        env: Env,
        user: Address,
        position_id: u32,
        enabled: bool,
    ) -> Result<(), AutoRenewError> {
        user.require_auth();
        if position_id != 0 {
            return Err(AutoRenewError::PositionNotFound);
        }
        if enabled {
            env.storage().persistent().set(&(ENABLED_KEY, user), &true);
        } else {
            env.storage().persistent().remove(&(ENABLED_KEY, user));
        }
        Ok(())
    }

    /// Starts a new lock term once the term has expired and the exit window has
    /// passed. Callable by anyone (e.g. a keeper). Returns the new term's start ledger.
    pub fn renew_lock(env: Env, user: Address) -> Result<u32, AutoRenewError> {
        let enabled: bool = env.storage().persistent().get(&(ENABLED_KEY, user.clone())).unwrap_or(false);
        if !enabled {
            return Err(AutoRenewError::NotEnabled);
        }
        let key = DataKey::StakedAtLedger(user.clone());
        let started: u32 = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(AutoRenewError::PositionNotFound)?;
        if balance::get_shares(&env, &user) <= 0 {
            return Err(AutoRenewError::PositionNotFound);
        }

        let now = env.ledger().sequence();
        let expiry = started.saturating_add(balance::get_lock_period(&env));
        if now < expiry {
            return Err(AutoRenewError::NotExpired);
        }
        if now < expiry.saturating_add(window(&env)) {
            return Err(AutoRenewError::ExitWindowOpen);
        }

        env.storage().persistent().set(&key, &now);
        env.events().publish((symbol_short!("lockrenew"), user), now);
        Ok(now)
    }

    /// Read-only: whether `user` has auto-renew enabled.
    pub fn is_auto_renew(env: Env, user: Address) -> bool {
        env.storage().persistent().get(&(ENABLED_KEY, user)).unwrap_or(false)
    }
}
