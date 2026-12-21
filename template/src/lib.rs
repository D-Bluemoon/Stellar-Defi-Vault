#![no_std]

use soroban_sdk::{
    contract, contractimpl, Address, Env, String, Symbol,
};

#[contract]
pub struct PoolContract;

#[contractimpl]
impl PoolContract {
    pub fn __constructor(
        env: Env,
        admin: Address,
        token: Address,
        pool_name: String,
    ) {
        env.storage().instance().set(&Symbol::new(&env, "admin"), &admin);
        env.storage().instance().set(&Symbol::new(&env, "token"), &token);
        env.storage().instance().set(&Symbol::new(&env, "name"), &pool_name);
    }

    pub fn pool_name(env: Env) -> String {
        env.storage()
            .instance()
            .get(&Symbol::new(&env, "name"))
            .unwrap_or_else(|| String::from_str(&env, "{{pool_name}}"))
    }

    pub fn token(env: Env) -> Address {
        env.storage()
            .instance()
            .get(&Symbol::new(&env, "token"))
            .unwrap()
    }

    pub fn admin(env: Env) -> Address {
        env.storage()
            .instance()
            .get(&Symbol::new(&env, "admin"))
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn constructor_and_readers_store_pool_config() {
        let env = Env::default();
        let contract_id = env.register(PoolContract, ());
        let client = PoolContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let token = Address::generate(&env);
        let name = String::from_str(&env, "{{pool_name}}");

        client.__constructor(&admin, &token, &name);

        assert_eq!(client.pool_name(), name);
        assert_eq!(client.token(), token);
        assert_eq!(client.admin(), admin);
    }
}
