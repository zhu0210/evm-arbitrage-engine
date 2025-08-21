use std::fmt::Display;

use alloy::primitives::{Address, U256, aliases::U112};
use rust_decimal::Decimal;

pub(crate) fn sort_pair(addr0: Address, addr1: Address) -> (Address, Address) {
    if addr0 < addr1 {
        (addr0, addr1)
    } else {
        (addr1, addr0)
    }
}

pub(crate) fn uint_to_decimal<T: Display>(input: T, decimals: u8) -> Decimal {
    let input_str = input.to_string();
    Decimal::from_str_exact(&input_str).unwrap() / Decimal::new(10i64.pow(decimals as u32), 0)
}

pub fn calculate_spot(
    reserve0: U112,
    reserve1: U112,
    reserve0_decimals: u8,
    reserve1_decimals: u8,
) -> Decimal {
    let reserve0_d = uint_to_decimal(reserve0, reserve0_decimals);
    let reserve1_d = uint_to_decimal(reserve1, reserve1_decimals);
    // todo: zero divisor?
    let spot_price = reserve1_d / reserve0_d;
    spot_price
}

pub(crate) fn get_amount_out_uniswap_v2(
    amount_in: U256,
    reserve_in: U256,
    reserve_out: U256,
) -> U256 {
    let amount_in_with_fee = amount_in * U256::from(997);
    let numerator = amount_in_with_fee * reserve_out;
    let denominator = reserve_in * U256::from(1000) + amount_in_with_fee;
    numerator / denominator
}
