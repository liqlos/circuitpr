//! One transaction in a batch. The remaining quota becomes the next input.
pub mod fees;
pub mod limits;
pub mod partner;

pub fn run(amount: u32, remaining: u32) -> (u32, u32, bool, u32) {
    let quote = fees::quote(amount);
    let fee = quote.0;
    let net = quote.1;
    let requested = partner::adjust(net);
    let accepted = limits::allows(requested, remaining);
    let sent = if accepted { requested } else { 0 };
    let left = remaining - sent;
    (fee, sent, accepted, left)
}
