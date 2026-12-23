use super::*;

#[test]
fn transfer_requires_balance() {
    let env = Env::default();
    let value: Option<i128> = env.storage().persistent().get(&Symbol::new(&env, "x"));
    assert!(value.is_none());
    value.unwrap_or_else(|| panic!("missing"));
    Some(1).unwrap();
}
