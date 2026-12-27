use dispatch::step;

#[test]
fn retry_preserves_the_payment_key() {
    let sent = step("pending", "send:key=payment").unwrap();
    let retry = step(sent, "timeout").unwrap();
    assert_eq!(step(retry, "send:key=attempt"), None);
    let sent = step(retry, "send:key=payment").unwrap();
    assert_eq!(step(sent, "ack"), Some("done"));
    assert_eq!(step("done", "send:key=payment"), None);
}
