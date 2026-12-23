#![no_std]
use soroban_sdk::{contract, contracterror, contractimpl, panic_with_error, Address, Env, Symbol};

#[contracterror]
#[derive(Copy, Clone)]
pub enum Error {
    Insufficient = 1,
}

#[contract]
pub struct Token;

#[contractimpl]
impl Token {
    pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
        from.require_auth();
        let balance = Self::balance(&env, &from);
        if balance < amount {
            panic_with_error!(&env, Error::Insufficient);
        }
        env.storage().persistent().set(&from, &(balance - amount));
        let to_balance = Self::balance(&env, &to);
        env.storage().persistent().set(&to, &(to_balance + amount));
    }

    pub fn version(_env: Env) -> Symbol {
        Symbol::new(&_env, "v1")
    }

    fn balance(env: &Env, id: &Address) -> i128 {
        env.storage().persistent().get(id).unwrap_or(0)
    }
}

#[cfg(test)]
mod test;
