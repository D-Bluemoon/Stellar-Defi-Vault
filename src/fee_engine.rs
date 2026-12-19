//! Single fee engine with ordered modifiers and `[0, MAX_FEE_BPS]` bounds.

use crate::fee_change_notice::MAX_FEE_BPS;
use crate::vault::{VaultContract, VaultContractClient};
use soroban_sdk::{contractimpl, contracttype, vec, Address, Env, Symbol, Vec};

/// Category of fee charged by the vault.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeeKind {
    /// Fee on deposit.
    Deposit = 0,
    /// Fee on unstake / withdrawal.
    Unstake = 1,
    /// Fee on claimed rewards.
    Reward = 2,
}

/// Ordered fee calculation breakdown returned by `compute_fee` and `get_fee_quote`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeBreakdown {
    /// Base fee in basis points.
    pub base: u32,
    /// Ordered list of modifier names applied.
    pub modifiers_applied: Vec<Symbol>,
    /// Final clamped fee in basis points (`0..=MAX_FEE_BPS`).
    pub final_bps: u32,
}

/// Configuration for ordered fee modifiers.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeModifiers {
    /// Base fee in basis points.
    pub base_bps: u32,
    /// Loyalty discount in basis points (subtracted).
    pub loyalty_discount_bps: u32,
    /// Fee holiday active (forces fee to 0).
    pub fee_holiday: bool,
    /// Rage-quit surcharge in basis points (added).
    pub rage_quit_surcharge_bps: u32,
}

/// Compute fee breakdown in fixed order:
/// 1. Base fee (`base_bps`)
/// 2. Fee holiday (zeroes if active)
/// 3. Loyalty discount (subtracted, floored at 0)
/// 4. Rage-quit surcharge (added, capped at `MAX_FEE_BPS`)
pub fn compute_fee_with_modifiers(
    env: &Env,
    _kind: FeeKind,
    _user: &Address,
    _amount: i128,
    mods: &FeeModifiers,
) -> FeeBreakdown {
    let mut current: i64 = mods.base_bps as i64;
    let mut applied = vec![env];

    if mods.fee_holiday {
        current = 0;
        applied.push_back(Symbol::new(env, "fee_holiday"));
    } else if mods.loyalty_discount_bps > 0 {
        current = (current - mods.loyalty_discount_bps as i64).max(0);
        applied.push_back(Symbol::new(env, "loyalty_discount"));
    }

    if mods.rage_quit_surcharge_bps > 0 {
        current = current + mods.rage_quit_surcharge_bps as i64;
        applied.push_back(Symbol::new(env, "rage_quit_surcharge"));
    }

    let clamped = current.clamp(0, MAX_FEE_BPS as i64) as u32;
    FeeBreakdown {
        base: mods.base_bps,
        modifiers_applied: applied,
        final_bps: clamped,
    }
}

/// Compute the fee breakdown for a user and fee kind using stored defaults.
pub fn compute_fee(env: &Env, kind: FeeKind, user: &Address, amount: i128) -> FeeBreakdown {
    let base_bps = match kind {
        FeeKind::Deposit => 0,
        FeeKind::Unstake => 50,
        FeeKind::Reward => 100,
    };
    compute_fee_with_modifiers(
        env,
        kind,
        user,
        amount,
        &FeeModifiers {
            base_bps,
            loyalty_discount_bps: 0,
            fee_holiday: false,
            rage_quit_surcharge_bps: 0,
        },
    )
}

#[contractimpl]
impl VaultContract {
    /// Expose fee breakdown quote to UIs.
    pub fn get_fee_quote(
        env: Env,
        user: Address,
        kind: FeeKind,
        amount: i128,
    ) -> FeeBreakdown {
        compute_fee(&env, kind, &user, amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn fee_modifiers_apply_in_order_and_clamp() {
        let env = Env::default();
        let user = Address::generate(&env);

        let b = compute_fee_with_modifiers(
            &env,
            FeeKind::Unstake,
            &user,
            1_000,
            &FeeModifiers {
                base_bps: 500,
                loyalty_discount_bps: 200,
                fee_holiday: false,
                rage_quit_surcharge_bps: 5_000,
            },
        );
        assert_eq!(b.base, 500);
        assert_eq!(b.final_bps, MAX_FEE_BPS);
        assert_eq!(b.modifiers_applied.len(), 2);
    }
}
