//! Irreversible expiries for selected administrator capabilities.

use soroban_sdk::{contracterror, contractimpl, contracttype, symbol_short, Address, Env, Symbol, Vec};

use crate::{
    admin,
    vault::{VaultContract, VaultContractClient},
};

const EXPIRY_KEY: Symbol = symbol_short!("pwr_exp");

/// A capability whose admin authority can be scheduled to expire.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdminPower {
    Economics,
    Treasury,
    Emergency,
    Upgrade,
    Governance,
    Access,
    Migration,
}

/// Errors for progressive-decentralization controls.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum PowerError {
    NotInitialized = 1,
    Unauthorized = 2,
    ConfirmationRequired = 3,
    PowerExpired = 4,
    ExpiryCannotBeExtended = 5,
}

fn expiry(env: &Env, power: AdminPower) -> Option<u32> {
    env.storage().instance().get(&(EXPIRY_KEY, power))
}

/// Enforces an optional expiry for a capability. Expiry is inclusive: the
/// capability is unavailable starting at `expires_at`.
pub fn require_power(env: &Env, power: AdminPower) {
    if expiry(env, power).is_some_and(|at| env.ledger().sequence() >= at) {
        soroban_sdk::panic_with_error!(env, PowerError::PowerExpired);
    }
}

#[contractimpl]
impl VaultContract {
    /// Irreversibly set or shorten an administrator power expiry.
    ///
    /// The explicit `confirm` flag must be `true`. Existing expiries can never
    /// be extended or removed.
    pub fn set_power_expiry(
        env: Env,
        admin_addr: Address,
        power: AdminPower,
        expires_at: u32,
        confirm: bool,
    ) -> Result<(), PowerError> {
        admin_addr.require_auth();
        let current = admin::get_admin(&env).map_err(|_| PowerError::NotInitialized)?;
        if current != admin_addr {
            return Err(PowerError::Unauthorized);
        }
        if !confirm {
            return Err(PowerError::ConfirmationRequired);
        }
        if expiry(&env, power).is_some_and(|old| expires_at > old) {
            return Err(PowerError::ExpiryCannotBeExtended);
        }
        env.storage()
            .instance()
            .set(&(EXPIRY_KEY, power), &expires_at);
        env.events().publish(
            (Symbol::new(&env, "power_expiry_set"),),
            (admin_addr, power, expires_at, env.ledger().sequence()),
        );
        Ok(())
    }

    /// Read the expiry of every administrator capability in stable order.
    pub fn get_power_schedule(env: Env) -> Vec<(AdminPower, Option<u32>)> {
        let powers = [
            AdminPower::Economics,
            AdminPower::Treasury,
            AdminPower::Emergency,
            AdminPower::Upgrade,
            AdminPower::Governance,
            AdminPower::Access,
            AdminPower::Migration,
        ];
        let mut schedule = Vec::new(&env);
        for power in powers {
            schedule.push_back((power, expiry(&env, power)));
        }
        schedule
    }
}
