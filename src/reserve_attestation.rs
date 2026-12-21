//! On-chain reserve attestations (issue #1040).
//!
//! `attest_reserves` snapshots the solvency report, stores a hash plus key
//! figures in a 30-entry ring buffer, and emits an event. Anyone may call it,
//! at most once per day.
//!
//! This records the contract's *internal counters versus its actual token
//! balance*. It is not an external audit.

use soroban_sdk::xdr::ToXdr;
use soroban_sdk::{
    contracterror, contractimpl, contracttype, symbol_short, Address, BytesN, Env, Symbol, Vec,
};

use crate::vault::{VaultContract, VaultContractArgs, VaultContractClient};

const ATTESTATIONS_KEY: Symbol = symbol_short!("rsvatt");
const LAST_LEDGER_KEY: Symbol = symbol_short!("rsvlast");
/// Ring buffer capacity.
pub const MAX_ATTESTATIONS: u32 = 30;
/// Minimum ledgers between attestations (about one day at 5s ledgers).
pub const ATTEST_INTERVAL_LEDGERS: u32 = 17_280;

/// Errors for reserve attestations.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum AttestationError {
    /// An attestation was already recorded within the last day.
    RateLimited = 1,
}

/// One recorded reserve attestation.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct ReserveAttestation {
    /// Ledger sequence at attestation time.
    pub ledger: u32,
    /// Ledger close time (unix seconds).
    pub timestamp: u64,
    /// SHA-256 of the XDR-encoded solvency report.
    pub report_hash: BytesN<32>,
    /// Tokens held by the vault.
    pub token_balance: i128,
    /// Staked principal.
    pub total_principal: i128,
    /// `token_balance - (principal + accrued)`; negative is a deficit.
    pub surplus_or_deficit: i128,
}

#[contractimpl]
impl VaultContract {
    /// Records a reserve attestation. A deficit is still recorded.
    ///
    /// # Authorization
    /// `caller` must sign.
    ///
    /// # Errors
    /// - `RateLimited`: called again within `ATTEST_INTERVAL_LEDGERS`.
    pub fn attest_reserves(
        env: Env,
        caller: Address,
    ) -> Result<ReserveAttestation, AttestationError> {
        caller.require_auth();

        let now = env.ledger().sequence();
        let last: Option<u32> = env.storage().persistent().get(&LAST_LEDGER_KEY);
        if let Some(last) = last {
            if now < last.saturating_add(ATTEST_INTERVAL_LEDGERS) {
                return Err(AttestationError::RateLimited);
            }
        }

        let report = VaultContract::get_solvency_report(env.clone());
        let report_hash = env.crypto().sha256(&report.clone().to_xdr(&env)).to_bytes();
        let entry = ReserveAttestation {
            ledger: now,
            timestamp: env.ledger().timestamp(),
            report_hash,
            token_balance: report.token_balance,
            total_principal: report.total_principal,
            surplus_or_deficit: report.surplus_or_deficit,
        };

        let mut list: Vec<ReserveAttestation> = env
            .storage()
            .persistent()
            .get(&ATTESTATIONS_KEY)
            .unwrap_or_else(|| Vec::new(&env));
        if list.len() >= MAX_ATTESTATIONS {
            list.pop_front();
        }
        list.push_back(entry.clone());
        env.storage().persistent().set(&ATTESTATIONS_KEY, &list);
        env.storage().persistent().set(&LAST_LEDGER_KEY, &now);

        env.events()
            .publish((symbol_short!("reserves"), caller), (now, entry.surplus_or_deficit));
        Ok(entry)
    }

    /// Recorded attestations, oldest first (at most 30).
    pub fn get_attestations(env: Env) -> Vec<ReserveAttestation> {
        env.storage()
            .persistent()
            .get(&ATTESTATIONS_KEY)
            .unwrap_or_else(|| Vec::new(&env))
    }
}
