#![no_std]
use soroban_sdk::{contract, contractimpl, Address, Env};

#[contract]
pub struct Token;

#[contractimpl]
impl Token {
    pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
        let balance: i128 = env.storage().persistent().get(&from).unwrap();
        if balance < amount {
            panic!("insufficient balance");
        }
        env.storage().persistent().set(&to, &amount);
    }

    pub fn admin(env: Env) -> Address {
        env.storage().instance().get(&0u32).expect("not initialized")
    }

    pub fn upgrade(_env: Env) {
        todo!()
    }

    pub fn migrate(_env: Env) {
        unimplemented!()
    }

    pub fn raw(_env: Env, ptr: *const u8) -> u8 {
        unsafe { *ptr }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ignored() {
        None::<u8>.unwrap();
    }
}
