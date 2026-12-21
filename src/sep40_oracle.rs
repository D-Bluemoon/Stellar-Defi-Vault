//! SEP-40 oracle consumer adapter (issue #1049).
//!
//! Consumer side of the Stellar oracle interface (`decimals`, `lastprice`,
//! `price`). Every read is checked for staleness and for an admin-set price
//! range, and normalized to 7 decimals.
//!
//! The interface below follows the SEP-40 text as commonly deployed. Confirm
//! it against the current SEP and the chosen provider's deployed contract
//! before pointing the vault at a live oracle.

use soroban_sdk::{
    contractclient, contracterror, contractimpl, contracttype, symbol_short, Address, Env, Symbol,
};

use crate::vault::{VaultContract, VaultContractArgs, VaultContractClient};

const CONFIG_KEY: Symbol = symbol_short!("s40cfg");
/// Prices are normalized to this many decimals.
pub const TARGET_DECIMALS: u32 = 7;

/// SEP-40 asset identifier.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum Asset {
    /// A Stellar asset contract.
    Stellar(Address),
    /// Any other asset, identified by symbol.
    Other(Symbol),
}

/// SEP-40 price record.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct PriceData {
    /// Price in the oracle's decimals.
    pub price: i128,
    /// Unix timestamp (seconds) of the price.
    pub timestamp: u64,
}

/// Consumer-side view of a SEP-40 oracle.
#[contractclient(name = "Sep40OracleClient")]
pub trait Sep40Oracle {
    /// Decimals of reported prices.
    fn decimals(env: Env) -> u32;
    /// Most recent price for `asset`.
    fn lastprice(env: Env, asset: Asset) -> Option<PriceData>;
    /// Price for `asset` at `timestamp`.
    fn price(env: Env, asset: Asset, timestamp: u64) -> Option<PriceData>;
}

/// Admin-set limits applied to every read.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Sep40Config {
    /// Oracle contract.
    pub oracle: Address,
    /// Maximum price age in seconds.
    pub max_age_secs: u64,
    /// Lowest accepted normalized price.
    pub min_price: i128,
    /// Highest accepted normalized price.
    pub max_price: i128,
}

/// Errors for the oracle adapter.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum OracleAdapterError {
    /// Caller is not the admin.
    Unauthorized = 1,
    /// No oracle configured.
    NotConfigured = 2,
    /// The oracle has no price for the asset.
    NoPrice = 3,
    /// The price is older than `max_age_secs`.
    StalePrice = 4,
    /// The normalized price is outside `[min_price, max_price]`.
    PriceOutOfRange = 5,
    /// Arithmetic overflow while normalizing decimals.
    Overflow = 6,
}

fn normalize(price: i128, decimals: u32) -> Result<i128, OracleAdapterError> {
    if decimals == TARGET_DECIMALS {
        Ok(price)
    } else if decimals < TARGET_DECIMALS {
        let factor = 10i128.checked_pow(TARGET_DECIMALS - decimals).ok_or(OracleAdapterError::Overflow)?;
        price.checked_mul(factor).ok_or(OracleAdapterError::Overflow)
    } else {
        let factor = 10i128.checked_pow(decimals - TARGET_DECIMALS).ok_or(OracleAdapterError::Overflow)?;
        Ok(price / factor)
    }
}

#[contractimpl]
impl VaultContract {
    /// Admin: sets the SEP-40 oracle and its staleness and range limits.
    pub fn set_sep40_config(
        env: Env,
        admin: Address,
        oracle: Address,
        max_age_secs: u64,
        min_price: i128,
        max_price: i128,
    ) -> Result<(), OracleAdapterError> {
        let stored = crate::admin::get_admin(&env).map_err(|_| OracleAdapterError::Unauthorized)?;
        if admin != stored {
            return Err(OracleAdapterError::Unauthorized);
        }
        admin.require_auth();
        env.storage().instance().set(
            &CONFIG_KEY,
            &Sep40Config {
                oracle,
                max_age_secs,
                min_price,
                max_price,
            },
        );
        Ok(())
    }

    /// Latest oracle price for `asset`, normalized to 7 decimals, after the
    /// staleness and range checks.
    pub fn get_sep40_price(env: Env, asset: Asset) -> Result<i128, OracleAdapterError> {
        let cfg: Sep40Config = env
            .storage()
            .instance()
            .get(&CONFIG_KEY)
            .ok_or(OracleAdapterError::NotConfigured)?;
        let client = Sep40OracleClient::new(&env, &cfg.oracle);

        let data = client.lastprice(&asset).ok_or(OracleAdapterError::NoPrice)?;
        let now = env.ledger().timestamp();
        if now.saturating_sub(data.timestamp) > cfg.max_age_secs {
            return Err(OracleAdapterError::StalePrice);
        }
        let price = normalize(data.price, client.decimals())?;
        if price < cfg.min_price || price > cfg.max_price {
            return Err(OracleAdapterError::PriceOutOfRange);
        }
        Ok(price)
    }
}

/// Mock oracle implementing the SEP-40 consumer interface, for tests.
#[cfg(test)]
pub mod mock {
    use super::{Asset, PriceData};
    use soroban_sdk::{contract, contractimpl, symbol_short, Env};

    /// Test oracle returning one configurable price for every asset.
    #[contract]
    pub struct MockSep40Oracle;

    #[contractimpl]
    impl MockSep40Oracle {
        /// Sets the price, timestamp and decimals returned by the mock.
        pub fn set_price(env: Env, price: i128, timestamp: u64, decimals: u32) {
            env.storage().instance().set(&symbol_short!("px"), &PriceData { price, timestamp });
            env.storage().instance().set(&symbol_short!("dec"), &decimals);
        }

        /// Decimals of reported prices.
        pub fn decimals(env: Env) -> u32 {
            env.storage().instance().get(&symbol_short!("dec")).unwrap_or(7)
        }

        /// Latest configured price.
        pub fn lastprice(env: Env, _asset: Asset) -> Option<PriceData> {
            env.storage().instance().get(&symbol_short!("px"))
        }

        /// Configured price when its timestamp matches.
        pub fn price(env: Env, _asset: Asset, timestamp: u64) -> Option<PriceData> {
            let p: Option<PriceData> = env.storage().instance().get(&symbol_short!("px"));
            p.filter(|d| d.timestamp == timestamp)
        }
    }
}
