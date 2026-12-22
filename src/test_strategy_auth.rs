use soroban_sdk::auth::{ContractContext, InvokerContractAuthEntry, SubContractInvocation};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{contract, contractimpl, vec, Address, Env, IntoVal, Symbol};

#[contract]
pub struct MockStrategyAdapter;

#[contractimpl]
impl MockStrategyAdapter {
    pub fn deposit_on_behalf(env: Env, vault: Address, amount: i128) -> i128 {
        vault.require_auth();
        amount
    }
}

#[contract]
pub struct MockVaultInvoker;

#[contractimpl]
impl MockVaultInvoker {
    pub fn call_adapter(env: Env, adapter: Address, amount: i128, auth_amount: i128) -> i128 {
        let vault_addr = env.current_contract_address();
        env.authorize_as_current_contract(vec![
            &env,
            InvokerContractAuthEntry::Contract(SubContractInvocation {
                context: ContractContext {
                    contract: adapter.clone(),
                    fn_name: Symbol::new(&env, "deposit_on_behalf"),
                    args: (vault_addr.clone(), auth_amount).into_val(&env),
                },
                sub_invocations: vec![&env],
            }),
        ]);
        MockStrategyAdapterClient::new(&env, &adapter).deposit_on_behalf(&vault_addr, &amount)
    }
}

#[test]
fn authorize_as_current_contract_succeeds_with_exact_args() {
    let env = Env::default();
    let adapter_id = env.register_contract(None, MockStrategyAdapter);
    let vault_id = env.register_contract(None, MockVaultInvoker);
    let client = MockVaultInvokerClient::new(&env, &vault_id);

    assert_eq!(client.call_adapter(&adapter_id, &500, &500), 500);
}

#[test]
#[should_panic]
fn authorize_as_current_contract_fails_on_mismatched_args() {
    let env = Env::default();
    let adapter_id = env.register_contract(None, MockStrategyAdapter);
    let vault_id = env.register_contract(None, MockVaultInvoker);
    let client = MockVaultInvokerClient::new(&env, &vault_id);

    client.call_adapter(&adapter_id, &500, &400);
}
