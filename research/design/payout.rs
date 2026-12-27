fn quote(amount: u32) -> (u32, u32) {
    let fee = if amount < 15_000 {
        amount
    } else if amount < 5_000_000 {
        15_000
    } else {
        10_000
    };
    (fee, amount - fee)
}

fn changed_quote(amount: u32) -> (u32, u32) {
    let fee = if amount < 15_000 {
        amount
    } else if amount <= 5_000_000 {
        15_000
    } else {
        10_000
    };
    (fee, amount - fee)
}

fn table(amount: u32, changed: bool) -> (u32, u32) {
    let lower = if changed {
        amount <= 5_000_000
    } else {
        amount < 5_000_000
    };
    let tariff = if lower { 15_000 } else { 10_000 };
    let fee = amount.min(tariff);
    (fee, amount - fee)
}

fn main() {
    let mut differences = 0_u64;
    for amount in 0..=u32::MAX {
        let amount = std::hint::black_box(amount);
        let old = std::hint::black_box(quote(amount));
        let new = std::hint::black_box(changed_quote(amount));
        assert_eq!(old, table(amount, false));
        assert_eq!(new, table(amount, true));
        assert_eq!(old != new, amount == 5_000_000);
        differences += u64::from(old != new);
    }
    println!("Checked all u32 inputs; {differences} difference");
}
