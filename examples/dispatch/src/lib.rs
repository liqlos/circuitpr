pub fn step(
    state: &::core::primitive::str,
    event: &::core::primitive::str,
) -> ::core::option::Option<&'static ::core::primitive::str> {
    match (state, event) {
        ("pending", "send:key=payment") => ::core::option::Option::Some("sent"),
        ("retry", "send:key=payment") => ::core::option::Option::Some("sent"),
        ("sent", "ack") => ::core::option::Option::Some("done"),
        ("sent", "timeout") => ::core::option::Option::Some("retry"),
        _ => ::core::option::Option::None,
    }
}
