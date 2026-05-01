use soroban_sdk::{auth, Address, Env, IntoVal, Symbol, Val, Vec};

/// NOTE: SEP-41 `transfer(from,to,amount)` requires auth from `from`.
/// For transfers *from the contract itself*, we authorize the token call as the current contract.

pub fn transfer_from_user_to_contract(env: &Env, token: &Address, from: &Address, amount: i128) {
    let to = env.current_contract_address();
    let client = soroban_sdk::token::Client::new(env, token);
    client.transfer(from, &to, &amount);
}

pub fn transfer_from_contract_to_user(env: &Env, token: &Address, to: &Address, amount: i128) {
    let from = env.current_contract_address();

    // Authorize the token transfer as this contract.
    // The exact auth structure is SDK-version dependent; this matches soroban-sdk v26 APIs.
    let fn_name = Symbol::new(env, "transfer");
    let args: Vec<Val> = Vec::from_array(
        env,
        [
            from.clone().into_val(env),
            to.clone().into_val(env),
            amount.into_val(env),
        ],
    );

    env.authorize_as_current_contract(Vec::from_array(
        env,
        [auth::InvokerContractAuthEntry::Contract(auth::SubContractInvocation {
            context: auth::ContractContext {
                contract: token.clone(),
                fn_name,
                args,
            },
            sub_invocations: Vec::new(env),
        })],
    ));

    let client = soroban_sdk::token::Client::new(env, token);
    client.transfer(&from, to, &amount);
}

pub fn balance_of_contract(env: &Env, token: &Address) -> i128 {
    let contract_addr = env.current_contract_address();
    let client = soroban_sdk::token::Client::new(env, token);
    client.balance(&contract_addr)
}
