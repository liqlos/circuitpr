use circuit_effects::{PaymentOptions, payment, payment_bound};

fn main() -> anyhow::Result<()> {
    for (name, shared_key, expire_between_sends, lose_response) in [
        ("attempt keys", false, false, false),
        ("shared key", true, false, false),
        ("expired key", true, true, false),
        ("lost response", true, false, true),
    ] {
        let model = payment(PaymentOptions {
            shared_key,
            expire_between_sends,
            lose_response,
        });
        let result = payment_bound(&model, 3, 1, 100_000)?;
        println!("{name}: {}", serde_json::to_string(&result)?);
    }
    Ok(())
}
