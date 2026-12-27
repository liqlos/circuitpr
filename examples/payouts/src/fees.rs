/// Amounts are in minor units. The fee cannot exceed the amount.
pub fn quote(amount: u32) -> (u32, u32) {
    let fee = if amount < 15_000 {
        amount
    } else if amount < 5_000_000 {
        15_000
    } else {
        10_000
    };
    (fee, amount - fee)
}
