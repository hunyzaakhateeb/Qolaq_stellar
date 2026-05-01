#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, Address, Bytes, Env,
    Symbol,
};

mod token_helpers;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Admin,
    Token,
    Config,
    Member(Address),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    pub min_contribution_to_claim: i128,
    pub max_claim_bps: u32,
    pub claim_cooldown_ledgers: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Member {
    pub total_contributed: i128,
    pub last_claim_ledger: u32,
    pub claims_count: u32,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum QolaqError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    NotAdmin = 3,
    InvalidAmount = 4,
    InvalidBps = 5,
    NotMember = 6,
    NotEligible = 7,
    CooldownActive = 8,
    ClaimTooLarge = 9,
    InsufficientPoolBalance = 10,
}

fn read_admin(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .unwrap_or_else(|| panic_with_error!(env, QolaqError::NotInitialized))
}

fn read_token(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&DataKey::Token)
        .unwrap_or_else(|| panic_with_error!(env, QolaqError::NotInitialized))
}

fn read_config(env: &Env) -> Config {
    env.storage()
        .instance()
        .get(&DataKey::Config)
        .unwrap_or_else(|| panic_with_error!(env, QolaqError::NotInitialized))
}

fn write_member(env: &Env, member: &Address, data: &Member) {
    env.storage()
        .persistent()
        .set(&DataKey::Member(member.clone()), data);
}

fn read_member(env: &Env, member: &Address) -> Option<Member> {
    env.storage()
        .persistent()
        .get(&DataKey::Member(member.clone()))
}

#[contract]
pub struct QolaqPool;

#[contractimpl]
impl QolaqPool {
    pub fn init(
        env: Env,
        admin: Address,
        token: Address,
        min_contribution_to_claim: i128,
        max_claim_bps: u32,
        claim_cooldown_ledgers: u32,
    ) {
        if env.storage().instance().has(&DataKey::Admin) {
            panic_with_error!(&env, QolaqError::AlreadyInitialized);
        }

        if min_contribution_to_claim < 0 {
            panic_with_error!(&env, QolaqError::InvalidAmount);
        }
        if max_claim_bps == 0 || max_claim_bps > 10_000 {
            panic_with_error!(&env, QolaqError::InvalidBps);
        }

        admin.require_auth();

        let cfg = Config {
            min_contribution_to_claim,
            max_claim_bps,
            claim_cooldown_ledgers,
        };

        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::Config, &cfg);

        env.events().publish((Symbol::new(&env, "init"),), (admin, token, max_claim_bps));
    }

    pub fn update_config(
        env: Env,
        min_contribution_to_claim: i128,
        max_claim_bps: u32,
        claim_cooldown_ledgers: u32,
    ) {
        let admin = read_admin(&env);
        admin.require_auth();

        if min_contribution_to_claim < 0 {
            panic_with_error!(&env, QolaqError::InvalidAmount);
        }
        if max_claim_bps == 0 || max_claim_bps > 10_000 {
            panic_with_error!(&env, QolaqError::InvalidBps);
        }

        let cfg = Config {
            min_contribution_to_claim,
            max_claim_bps,
            claim_cooldown_ledgers,
        };
        env.storage().instance().set(&DataKey::Config, &cfg);
        env.events().publish((Symbol::new(&env, "config"),), cfg);
    }

    pub fn join(env: Env, member: Address) {
        member.require_auth();

        let existing = read_member(&env, &member);
        if existing.is_some() {
            return;
        }

        let m = Member {
            total_contributed: 0,
            last_claim_ledger: 0,
            claims_count: 0,
        };
        write_member(&env, &member, &m);
        env.events()
            .publish((Symbol::new(&env, "join"), member.clone()), ());
    }

    pub fn contribute(env: Env, from: Address, amount: i128) {
        if amount <= 0 {
            panic_with_error!(&env, QolaqError::InvalidAmount);
        }

        from.require_auth();

        // Auto-join if not already a member.
        let mut member = read_member(&env, &from).unwrap_or(Member {
            total_contributed: 0,
            last_claim_ledger: 0,
            claims_count: 0,
        });

        let token = read_token(&env);
        token_helpers::transfer_from_user_to_contract(&env, &token, &from, amount);

        member.total_contributed = member
            .total_contributed
            .checked_add(amount)
            .unwrap_or(i128::MAX);
        write_member(&env, &from, &member);

        env.events().publish(
            (Symbol::new(&env, "contribute"), from),
            (amount,),
        );
    }

    /// Automatically pays a claim if eligibility rules are met.
    pub fn claim(env: Env, to: Address, amount: i128, memo: Bytes) {
        if amount <= 0 {
            panic_with_error!(&env, QolaqError::InvalidAmount);
        }

        to.require_auth();

        let cfg = read_config(&env);
        let token = read_token(&env);

        let mut member = read_member(&env, &to).unwrap_or_else(|| {
            panic_with_error!(&env, QolaqError::NotMember);
        });

        if member.total_contributed < cfg.min_contribution_to_claim {
            panic_with_error!(&env, QolaqError::NotEligible);
        }

        let now = env.ledger().sequence();
        if cfg.claim_cooldown_ledgers > 0
            && member.last_claim_ledger > 0
            && now.saturating_sub(member.last_claim_ledger) < cfg.claim_cooldown_ledgers
        {
            panic_with_error!(&env, QolaqError::CooldownActive);
        }

        let pool_balance = token_helpers::balance_of_contract(&env, &token);
        if pool_balance < amount {
            panic_with_error!(&env, QolaqError::InsufficientPoolBalance);
        }

        let max_allowed = (pool_balance
            .saturating_mul(cfg.max_claim_bps as i128))
            / 10_000;

        if amount > max_allowed {
            panic_with_error!(&env, QolaqError::ClaimTooLarge);
        }

        token_helpers::transfer_from_contract_to_user(&env, &token, &to, amount);

        member.last_claim_ledger = now;
        member.claims_count = member.claims_count.saturating_add(1);
        write_member(&env, &to, &member);

        env.events().publish(
            (Symbol::new(&env, "claim_paid"), to),
            (amount, memo),
        );
    }

    // ---- Views ----

    pub fn get_admin(env: Env) -> Address {
        read_admin(&env)
    }

    pub fn get_token(env: Env) -> Address {
        read_token(&env)
    }

    pub fn get_config(env: Env) -> Config {
        read_config(&env)
    }

    pub fn get_member(env: Env, member: Address) -> Option<Member> {
        read_member(&env, &member)
    }

    pub fn get_pool_balance(env: Env) -> i128 {
        let token = read_token(&env);
        token_helpers::balance_of_contract(&env, &token)
    }
}

#[cfg(test)]
mod test;
