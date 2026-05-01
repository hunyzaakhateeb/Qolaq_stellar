use super::*;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{contract, contractimpl, contracttype, Address, Bytes, Env, MuxedAddress};

#[contracttype]
#[derive(Clone)]
enum TokenKey {
    Balance(Address),
}

#[contract]
struct MockToken;

#[contractimpl]
impl MockToken {
    pub fn mint(env: Env, to: Address, amount: i128) {
        let k = TokenKey::Balance(to.clone());
        let cur: i128 = env.storage().persistent().get(&k).unwrap_or(0);
        env.storage().persistent().set(&k, &(cur + amount));
    }

    pub fn balance(env: Env, id: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&TokenKey::Balance(id))
            .unwrap_or(0)
    }

    pub fn transfer(env: Env, from: Address, to: MuxedAddress, amount: i128) {
        if amount <= 0 {
            panic!("invalid amount");
        }
        from.require_auth();

        let to_addr = to.address();

        let from_k = TokenKey::Balance(from.clone());
        let to_k = TokenKey::Balance(to_addr);

        let from_bal: i128 = env.storage().persistent().get(&from_k).unwrap_or(0);
        if from_bal < amount {
            panic!("insufficient balance");
        }
        let to_bal: i128 = env.storage().persistent().get(&to_k).unwrap_or(0);

        env.storage().persistent().set(&from_k, &(from_bal - amount));
        env.storage().persistent().set(&to_k, &(to_bal + amount));
    }
}

#[test]
fn join_contribute_claim_happy_path() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = soroban_sdk::Address::generate(&env);

    // Mock SEP-41-ish token.
    let token_id = env.register(MockToken, ());
    let token = MockTokenClient::new(&env, &token_id);

    // Create user and mint some tokens.
    let user = soroban_sdk::Address::generate(&env);
    token.mint(&user, &10_000);

    // Deploy pool contract.
    let pool_id = env.register(QolaqPool, ());
    let pool = QolaqPoolClient::new(&env, &pool_id);

    pool.init(&admin, &token_id, &1_000, &2_000, &0); // min=1000, max=20%, no cooldown

    pool.join(&user);
    pool.contribute(&user, &5_000);

    // Pool balance is 5000, max claim is 20% => 1000.
    let memo: Bytes = Bytes::from_slice(&env, b"er visit");
    pool.claim(&user, &1_000, &memo);

    let member = pool.get_member(&user).unwrap();
    assert_eq!(member.claims_count, 1);
}

#[test]
#[should_panic]
fn claim_rejected_if_too_large() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = soroban_sdk::Address::generate(&env);

    let token_id = env.register(MockToken, ());
    let token = MockTokenClient::new(&env, &token_id);

    let user = soroban_sdk::Address::generate(&env);
    token.mint(&user, &10_000);

    let pool_id = env.register(QolaqPool, ());
    let pool = QolaqPoolClient::new(&env, &pool_id);

    pool.init(&admin, &token_id, &1_000, &2_000, &0);
    pool.contribute(&user, &5_000);

    let memo: Bytes = Bytes::from_slice(&env, b"too big");
    pool.claim(&user, &2_000, &memo); // >20% of 5000
}
