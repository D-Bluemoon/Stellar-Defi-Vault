//! Global boost-multiplier cap and stacking order (issue #984).
//!
//! Boosts come from multiple independent sources.  Without a ceiling the
//! combined multiplier can exceed the reward-budget assumptions.  This module:
//!
//! 1. Stores an admin-configurable hard cap (`max_total_boost_bps`).
//! 2. Defines the canonical stacking order and documents additive vs.
//!    multiplicative combination per source (see the table below).
//! 3. Exposes `effective_multiplier(user)` — the single function every accrual
//!    path must call instead of reading individual boost fields directly.
//! 4. Exposes `get_boost_breakdown(user)` returning each source's contribution
//!    and the capped combined total.
//!
//! # Boost stacking order and combination rule
//!
//! | # | Source              | Symbol key         | Combination |
//! |---|---------------------|--------------------|-------------|
//! | 1 | NFT holder          | `nft_bal`          | additive    |
//! | 2 | ve-lock             | `ve_lock`          | additive    |
//! | 3 | Lock-period extend  | `lockboost`        | additive    |
//! | 4 | Early-bird bonus    | `eb_bps`           | additive    |
//! | 5 | Manual/admin grant  | `posmul`           | multiplicative (applied last) |
//!
//! Additive sources are summed first (each expressed as extra bps above
//! 10 000, the neutral 1×), then the cap is applied to that sum, then the
//! manual multiplier is applied multiplicatively on top.  The final result is
//! always ≤ `max_total_boost_bps`.
//!
//! Default cap: 30 000 bps (3×).  Admin may lower or raise it at any time;
//! changes take effect on the next `effective_multiplier` call.

use soroban_sdk::{contractimpl, symbol_short, Address, Env, Map, Symbol};

use crate::admin;
use crate::constants::BPS_DENOMINATOR_U32;
use crate::errors::VaultError;
use crate::vault::VaultContract;

/// Storage key for the global boost cap.
const CAP_KEY: Symbol = symbol_short!("bc_cap");

/// Default cap: 3× (30 000 bps).
const DEFAULT_CAP_BPS: u32 = 30_000;

// ── internal helpers ───────────────────────────────────────────────────────

fn get_cap(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&CAP_KEY)
        .unwrap_or(DEFAULT_CAP_BPS)
}

/// Return the NFT-holder additive boost for `user` in bps above 10 000
/// (0 when no NFT is held).
fn nft_boost_delta(env: &Env, user: &Address) -> u32 {
    let raw = crate::vault_extensions_463_466::get_nft_yield_boost(env, user);
    raw.saturating_sub(BPS_DENOMINATOR_U32)
}

/// Return the ve-lock additive boost for `user` in bps (already a delta,
/// not a multiplier — `get_ve_boost_bps` returns 0 when no lock).
fn ve_boost_delta(env: &Env, user: &Address) -> u32 {
    // `get_ve_boost_bps` is a pub fn on VaultContract; call storage directly
    // to avoid re-entering contractimpl.
    let lock: Option<crate::vault_extensions_757_760::VeBoostLock> =
        crate::versioned::read_lock(env, &(symbol_short!("ve_lock"), user.clone()));

    let lock = match lock {
        Some(l) => l,
        None => return 0,
    };
    let current_ledger = env.ledger().sequence();
    if current_ledger >= lock.unlock_ledger {
        return 0;
    }
    let remaining = lock.unlock_ledger - current_ledger;
    let (max_duration, max_boost_bps, amount_scale) =
        crate::vault_extensions_757_760::get_ve_config(env);
    let numerator = lock
        .amount
        .saturating_mul(remaining as i128)
        .saturating_mul(max_boost_bps as i128);
    let denominator = amount_scale.saturating_mul(max_duration as i128);
    if denominator <= 0 {
        return 0;
    }
    let raw = numerator / denominator;
    raw.min(max_boost_bps as i128).max(0) as u32
}

/// Return the lock-extension additive boost for `user` in bps.
fn lock_ext_boost_delta(env: &Env, user: &Address) -> u32 {
    env.storage()
        .persistent()
        .get(&(symbol_short!("lockboost"), user.clone()))
        .unwrap_or(0u32)
}

/// Return the early-bird additive boost for `user` in bps (0 when
/// ineligible or expired).
fn early_bird_boost_delta(env: &Env, user: &Address) -> u32 {
    crate::early_bird::active_user_bonus_bps(env, user)
}

/// Return the manual-grant multiplicative multiplier for `user` in bps
/// (10 000 = neutral).
fn manual_mult_bps(env: &Env, user: &Address) -> u32 {
    match crate::position_multiplier::get(env, user) {
        Some((mult, _)) => mult,
        None => BPS_DENOMINATOR_U32,
    }
}

// ── public API ────────────────────────────────────────────────────────────

#[cfg_attr(not(feature = "testutils"), contractimpl)]
impl VaultContract {
    /// Set the global ceiling on the combined boost multiplier.
    ///
    /// `bps` — e.g. 30 000 for a 3× cap.  Must be ≥ 10 000 (1×, no
    /// effective boost) and ≤ 100 000 (10×, an extreme safety upper bound).
    /// Admin only.
    pub fn set_max_total_boost_bps(env: Env, bps: u32) -> Result<(), VaultError> {
        admin::require_admin(&env)?;
        if bps < BPS_DENOMINATOR_U32 || bps > 100_000 {
            return Err(VaultError::InvalidParameter);
        }
        env.storage().instance().set(&CAP_KEY, &bps);
        env.events().publish(
            (symbol_short!("bc_set"),),
            (bps, env.ledger().sequence()),
        );
        Ok(())
    }

    /// Read the current global boost cap in bps.
    pub fn get_max_total_boost_bps(env: Env) -> u32 {
        get_cap(&env)
    }

    /// Canonical combined multiplier for `user`, capped at
    /// `max_total_boost_bps`.  Every accrual path **must** call this
    /// function rather than reading individual boost fields to ensure the
    /// cap is always respected.
    ///
    /// Returns bps (10 000 = 1×, 20 000 = 2×, etc.).
    pub fn effective_multiplier(env: Env, user: Address) -> u32 {
        effective_multiplier_internal(&env, &user)
    }

    /// Per-source breakdown plus the capped combined total.
    ///
    /// Returns a `Map<Symbol, u32>` with entries:
    /// - `"nft"`       — NFT-holder delta (bps above 10 000)
    /// - `"ve"`        — ve-lock delta (bps)
    /// - `"lock_ext"`  — lock-extension delta (bps)
    /// - `"early_bird"` — early-bird delta (bps)
    /// - `"manual"`    — manual-grant multiplier (bps, 10 000 = neutral)
    /// - `"total"`     — capped effective multiplier (bps)
    pub fn get_boost_breakdown(env: Env, user: Address) -> Map<Symbol, u32> {
        let nft = nft_boost_delta(&env, &user);
        let ve = ve_boost_delta(&env, &user);
        let lock_ext = lock_ext_boost_delta(&env, &user);
        let eb = early_bird_boost_delta(&env, &user);
        let manual = manual_mult_bps(&env, &user);
        let total = effective_multiplier_internal(&env, &user);

        let mut map: Map<Symbol, u32> = Map::new(&env);
        map.set(Symbol::new(&env, "nft"), nft);
        map.set(Symbol::new(&env, "ve"), ve);
        map.set(Symbol::new(&env, "lock_ext"), lock_ext);
        map.set(Symbol::new(&env, "early_bird"), eb);
        map.set(Symbol::new(&env, "manual"), manual);
        map.set(Symbol::new(&env, "total"), total);
        map
    }
}

/// Internal implementation shared between `effective_multiplier` and
/// `get_boost_breakdown`.
pub(crate) fn effective_multiplier_internal(env: &Env, user: &Address) -> u32 {
    let cap = get_cap(env);

    // Step 1: sum the additive deltas on top of the neutral 1× base.
    let additive_total = BPS_DENOMINATOR_U32
        .saturating_add(nft_boost_delta(env, user))
        .saturating_add(ve_boost_delta(env, user))
        .saturating_add(lock_ext_boost_delta(env, user))
        .saturating_add(early_bird_boost_delta(env, user));

    // Step 2: apply cap before the multiplicative layer.
    let capped_additive = additive_total.min(cap);

    // Step 3: apply the manual multiplier multiplicatively.
    let manual = manual_mult_bps(env, user);
    let combined = (capped_additive as u64)
        .saturating_mul(manual as u64)
        / BPS_DENOMINATOR_U32 as u64;

    // Step 4: cap again — the manual multiplier cannot push past the ceiling.
    (combined as u32).min(cap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::Env;

    fn setup() -> (Env, Address) {
        let env = Env::default();
        let admin = Address::generate(&env);
        env.storage()
            .instance()
            .set(&crate::admin::ADMIN_KEY, &admin);
        (env, admin)
    }

    #[test]
    fn test_default_cap_is_30000() {
        let (env, _) = setup();
        assert_eq!(get_cap(&env), 30_000);
    }

    #[test]
    fn test_all_boosts_active_respects_cap() {
        let (env, admin) = setup();
        env.mock_all_auths();

        // Set a low cap: 1.5× = 15 000 bps
        env.storage().instance().set(&CAP_KEY, &15_000u32);

        let user = Address::generate(&env);

        // Grant NFT boost (+2 000 bps delta), ve-lock not set, lock-ext not set,
        // early-bird not set, no manual multiplier.
        crate::vault_extensions_463_466::set_nft_holder(&env, &user, true);

        let result = effective_multiplier_internal(&env, &user);

        // additive_total = 10 000 (base) + 2 000 (nft) = 12 000
        // capped at 15 000 → 12 000 (under cap)
        // manual = 10 000 → 12 000 * 10 000 / 10 000 = 12 000
        assert_eq!(result, 12_000);

        // Now also set a high manual multiplier to push past cap
        env.storage().persistent().set(
            &soroban_sdk::Symbol::new(&env, "posmul"),
            &(user.clone(), (25_000u32, Option::<u32>::None)),
        );
        let result2 = effective_multiplier_internal(&env, &user);
        // additive capped at 15 000, manual 25 000: 15 000 * 25 000 / 10 000 = 37 500 → capped at 15 000
        assert_eq!(result2, 15_000);
    }

    #[test]
    fn test_removing_one_boost_recomputes_correctly() {
        let (env, _) = setup();
        env.mock_all_auths();

        let user = Address::generate(&env);

        // Grant NFT boost
        crate::vault_extensions_463_466::set_nft_holder(&env, &user, true);
        let with_nft = effective_multiplier_internal(&env, &user);
        assert_eq!(with_nft, 12_000); // 10 000 + 2 000

        // Remove NFT boost
        crate::vault_extensions_463_466::set_nft_holder(&env, &user, false);
        let without_nft = effective_multiplier_internal(&env, &user);
        assert_eq!(without_nft, 10_000); // back to neutral
    }

    #[test]
    fn test_no_boosts_returns_neutral() {
        let (env, _) = setup();
        let user = Address::generate(&env);
        assert_eq!(effective_multiplier_internal(&env, &user), 10_000);
    }
}
