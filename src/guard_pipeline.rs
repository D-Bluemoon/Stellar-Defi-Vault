//! Single pre-action guard pipeline with fixed, data-driven check order.

use crate::errors::VaultError;
use soroban_sdk::{Address, Env};

/// Context evaluated by the pre-action guard pipeline.
#[derive(Clone, Debug)]
pub struct ActionCtx {
    /// Acting account.
    pub user: Address,
    /// Action amount.
    pub amount: i128,
    /// Whether the vault is initialized.
    pub initialized: bool,
    /// Whether the vault is paused.
    pub paused: bool,
    /// Whether the actor is whitelisted / not blocked.
    pub whitelisted: bool,
    /// Whether the action amount is within limits.
    pub within_limit: bool,
}

type GuardFn = fn(&Env, &ActionCtx) -> Result<(), VaultError>;

fn guard_initialized(_env: &Env, ctx: &ActionCtx) -> Result<(), VaultError> {
    if !ctx.initialized {
        return Err(VaultError::NotInitialized);
    }
    Ok(())
}

fn guard_not_paused(_env: &Env, ctx: &ActionCtx) -> Result<(), VaultError> {
    if ctx.paused {
        return Err(VaultError::VaultPaused);
    }
    Ok(())
}

fn guard_nonzero_amount(_env: &Env, ctx: &ActionCtx) -> Result<(), VaultError> {
    if ctx.amount <= 0 {
        return Err(VaultError::ZeroAmount);
    }
    Ok(())
}

fn guard_whitelisted(_env: &Env, ctx: &ActionCtx) -> Result<(), VaultError> {
    if !ctx.whitelisted {
        return Err(VaultError::NotWhitelisted);
    }
    Ok(())
}

fn guard_within_limit(_env: &Env, ctx: &ActionCtx) -> Result<(), VaultError> {
    if !ctx.within_limit {
        return Err(VaultError::WithdrawalLimitExceeded);
    }
    Ok(())
}

const GUARDS: &[GuardFn] = &[
    guard_initialized,
    guard_not_paused,
    guard_nonzero_amount,
    guard_whitelisted,
    guard_within_limit,
];

/// Run all pre-action guards in fixed precedence order.
pub fn run_guards(env: &Env, ctx: &ActionCtx) -> Result<(), VaultError> {
    for guard in GUARDS {
        guard(env, ctx)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn earlier_guard_takes_precedence_over_later_guards() {
        let env = Env::default();
        let user = Address::generate(&env);

        let paused_and_zero = ActionCtx {
            user: user.clone(),
            amount: 0,
            initialized: true,
            paused: true,
            whitelisted: false,
            within_limit: false,
        };
        assert_eq!(run_guards(&env, &paused_and_zero), Err(VaultError::VaultPaused));

        let zero_and_unwhitelisted = ActionCtx {
            user,
            amount: 0,
            initialized: true,
            paused: false,
            whitelisted: false,
            within_limit: false,
        };
        assert_eq!(
            run_guards(&env, &zero_and_unwhitelisted),
            Err(VaultError::ZeroAmount)
        );
    }
}
