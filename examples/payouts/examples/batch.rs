fn main() {
    let mut remaining = 4_990_000;
    for amount in [5_000_000, 20_000] {
        let (fee, sent, accepted, left) = payouts::run(amount, remaining);
        println!("{amount}: fee={fee} sent={sent} accepted={accepted} left={left}");
        remaining = left;
    }
}
