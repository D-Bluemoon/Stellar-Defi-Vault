//! Fee exemption list for integrator contracts (Issue #1053)

use soroban_sdk::{contractimpl, contracttype, symbol_short, Address, Env, Symbol, Vec};
use crate::vault::VaultContract;

const MAX_EXEMPT_ACCOUNTS: u32 = 10;
const FEE_EXEMPT_KEY: Symbol = symbol_short!("fee_exmt");

#[contracttype]
#[derive(Clone, Debug)]
pub struct FeeExemption {
    pub account: Address,
    pub expires_at: Option<u32>,
}

pub fn get_exemptions(env: &Env) -> Vec<FeeExemption> {
    env.storage()
        .instance()
        .get(&FEE_EXEMPT_KEY)
        .unwrap_or(Vec::new(env))
}

pub fn set_exemptions(env: &Env, exemptions: &Vec<FeeExemption>) {
    env.storage().instance().set(&FEE_EXEMPT_KEY, exemptions);
}

#[contractimpl]
impl VaultContract {
    pub fn set_fee_exempt(
        env: Env,
        admin: Address,
        account: Address,
        expires_at: Option<u32>,
    ) {
        admin.require_auth();
        
        let mut exemptions = get_exemptions(&env);
        if exemptions.len() >= MAX_EXEMPT_ACCOUNTS {
            return;
        }
        
        exemptions.push_back(FeeExemption {
            account,
            expires_at,
        });
        
        set_exemptions(&env, &exemptions);
    }

    pub fn is_fee_exempt(env: Env, account: Address) -> bool {
        let exemptions = get_exemptions(&env);
        let current_ledger = env.ledger().sequence();
        
        for exemption in exemptions.iter() {
            if exemption.account == account {
                if let Some(expiry) = exemption.expires_at {
                    return current_ledger < expiry;
                }
                return true;
            }
        }
        false
    }
}
