//! Issue #980 — Typed cross-contract client interfaces.
//!
//! All cross-contract calls should go through a `#[contractclient]`-generated
//! typed client rather than raw `invoke_contract` / `try_invoke_contract`.
//! This file defines the canonical interface traits for yield-protocol adapters,
//! oracle adapters, and strategy adapters.  Mocks that implement these traits
//! get a compile-time guarantee that their signatures stay in sync.

use soroban_sdk::{contractclient, Address, Env};

// ── Yield Protocol (deposit / withdraw) ──────────────────────────────────────

/// Interface for an external yield protocol that the vault can deploy funds to.
/// Used by `deploy_to_yield` and `withdraw_from_yield` in vault.rs.
#[contractclient(name = "YieldProtocolClient")]
pub trait YieldProtocol {
    /// Deposit `amount` tokens (already transferred to `protocol`) into the protocol.
    fn deposit(env: Env, from: Address, amount: i128);

    /// Withdraw `amount` tokens from the protocol back to the vault.
    /// Returns the actual amount returned (may differ due to slippage).
    fn withdraw(env: Env, token: Address, to: Address, amount: i128) -> i128;
}

// ── Oracle (price feed) ──────────────────────────────────────────────────────

/// Interface for an external price oracle.
/// Used by `check_trigger_condition` in vault.rs.
#[contractclient(name = "OracleAdapterClient")]
pub trait OracleAdapter {
    /// Return the current price for `asset_id` in the oracle's native unit.
    fn get_price(env: Env, asset_id: Address) -> i128;
}

// ── Strategy Adapter (issue #764) ────────────────────────────────────────────

/// Interface for an external strategy adapter used by the multi-strategy allocation system.
/// Used by `StrategyClient` in vault_extensions_761_764.rs.
#[contractclient(name = "StrategyAdapterClient")]
pub trait StrategyAdapterTrait {
    /// Deposit `amount` tokens into this strategy.
    fn deposit(env: Env, amount: i128);

    /// Withdraw `amount` tokens from this strategy.  Returns actual amount returned.
    fn withdraw(env: Env, amount: i128) -> i128;

    /// Return the total value of assets held by this strategy.
    fn total_assets(env: Env) -> i128;
}
