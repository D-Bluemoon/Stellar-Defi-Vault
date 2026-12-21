//! Top up a locked position (issue #1045).
//!
//! Policy: new shares inherit the position's existing unlock ledger. A top-up
//! never extends or resets the lock, so the unlock ledger is unchanged.
//!
//! The top-up goes through the normal `stake` path, so per-user caps, minimum
//! stake and boost accounting apply to the added amount exactly as for a stake.

use soroban_sdk::{contractimpl, Address, Env};

use crate::errors::VaultError;
use crate::storage::DataKey;
use crate::vault::{VaultContract, VaultContractArgs, VaultContractClient};

#[contractimpl]
impl VaultContract {
    /// Adds `amount` to `user`'s existing position without creating a second one.
    /// Positions are one per user, so `position_id` must be 0.
    ///
    /// # Authorization
    /// `user` must sign (enforced by `stake`).
    ///
    /// # Errors
    /// - `PositionNotFound`: no existing position, or `position_id != 0`.
    /// - Every `stake` error (caps, minimums, zero amount).
    pub fn top_up_locked_position(
        env: Env,
        user: Address,
        position_id: u32,
        amount: i128,
    ) -> Result<i128, VaultError> {
        if position_id != 0 {
            return Err(VaultError::PositionNotFound);
        }
        let key = DataKey::StakedAtLedger(user.clone());
        let unlock_anchor: u32 = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(VaultError::PositionNotFound)?;

        let shares = VaultContract::stake(env.clone(), user, amount)?;

        // New shares inherit the existing unlock ledger.
        env.storage().persistent().set(&key, &unlock_anchor);
        Ok(shares)
    }
}
