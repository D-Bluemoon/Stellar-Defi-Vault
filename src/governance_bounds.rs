//! Immutable outer governance bounds that can only be tightened.

use soroban_sdk::{contracterror, contractimpl, contracttype, symbol_short, Address, Env, Symbol};

use crate::{
    admin,
    balance,
    errors::VaultError,
    vault::{VaultContract, VaultContractClient},
};

const BOUNDS_KEY: Symbol = symbol_short!("gov_bound");

/// Upper limits for the vault's most sensitive economic parameters.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bounds {
    pub max_fee_bps: u32,
    pub max_reward_rate_bps: u32,
    pub max_pool_cap_change: i128,
}

impl Bounds {
    /// Baseline limits used by the legacy initializer.
    pub fn protocol_defaults() -> Self {
        Self {
            max_fee_bps: crate::fee_change_notice::MAX_FEE_BPS,
            max_reward_rate_bps: balance::MAX_RATE_BPS,
            max_pool_cap_change: i128::MAX,
        }
    }
}

/// Errors for immutable governance bounds.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum BoundsError {
    NotInitialized = 1,
    Unauthorized = 2,
    BoundsLoosened = 3,
    InvalidBounds = 4,
}

/// Read the stored bounds, falling back only for legacy instances initialized
/// before this feature was introduced.
pub fn get(env: &Env) -> Bounds {
    env.storage()
        .instance()
        .get(&BOUNDS_KEY)
        .unwrap_or_else(Bounds::protocol_defaults)
}

/// Persist deployment-time bounds.
pub fn initialize(env: &Env, bounds: &Bounds) -> Result<(), BoundsError> {
    if bounds.max_fee_bps > crate::fee_change_notice::MAX_FEE_BPS
        || bounds.max_reward_rate_bps > balance::MAX_RATE_BPS
        || bounds.max_pool_cap_change < 0
    {
        return Err(BoundsError::InvalidBounds);
    }
    env.storage().instance().set(&BOUNDS_KEY, bounds);
    Ok(())
}

/// Require a fee, reward rate, or cap adjustment to remain within deployment
/// bounds. The cap delta is measured from the current configured cap.
pub fn check_pool_cap_change(env: &Env, new_cap: i128) -> Result<(), BoundsError> {
    if new_cap < 0 {
        return Err(BoundsError::InvalidBounds);
    }
    let old_cap = balance::get_pool_cap(env);
    let delta = new_cap.saturating_sub(old_cap).saturating_abs();
    if delta > get(env).max_pool_cap_change {
        return Err(BoundsError::InvalidBounds);
    }
    Ok(())
}

pub(crate) fn tighten(env: &Env, new_bounds: &Bounds) -> Result<(), BoundsError> {
    let current = get(env);
    if new_bounds.max_fee_bps > current.max_fee_bps
        || new_bounds.max_reward_rate_bps > current.max_reward_rate_bps
        || new_bounds.max_pool_cap_change > current.max_pool_cap_change
    {
        return Err(BoundsError::BoundsLoosened);
    }
    if new_bounds.max_fee_bps > crate::fee_change_notice::MAX_FEE_BPS
        || new_bounds.max_reward_rate_bps > balance::MAX_RATE_BPS
        || new_bounds.max_pool_cap_change < 0
    {
        return Err(BoundsError::InvalidBounds);
    }
    env.storage().instance().set(&BOUNDS_KEY, new_bounds);
    env.events().publish(
        (Symbol::new(env, "bounds_tight"),),
        (
            new_bounds.max_fee_bps,
            new_bounds.max_reward_rate_bps,
            new_bounds.max_pool_cap_change,
        ),
    );
    Ok(())
}

#[contractimpl]
impl VaultContract {
    /// Set a pool cap without changing it by more than the deployment bound.
    pub fn set_pool_cap(env: Env, cap: i128) -> Result<(), VaultError> {
        admin::require_admin(&env)?;
        crate::progressive_decentralization::require_power(
            &env,
            crate::progressive_decentralization::AdminPower::Economics,
        );
        check_pool_cap_change(&env, cap).map_err(|_| VaultError::PoolCapReached)?;
        balance::set_pool_cap(&env, cap);
        Ok(())
    }

    /// Read the deployment's immutable governance bounds.
    pub fn get_bounds(env: Env) -> Bounds {
        get(&env)
    }

    /// Tighten, but never loosen, any deployment-time bound.
    pub fn tighten_bounds(
        env: Env,
        admin_addr: Address,
        new_bounds: Bounds,
    ) -> Result<(), BoundsError> {
        admin_addr.require_auth();
        if admin::get_admin(&env).map_err(|_| BoundsError::NotInitialized)? != admin_addr {
            return Err(BoundsError::Unauthorized);
        }
        tighten(&env, &new_bounds)
    }
}
