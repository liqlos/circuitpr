pub fn step(
    state: &::core::primitive::str,
    event: &::core::primitive::str,
) -> ::core::option::Option<&'static ::core::primitive::str> {
    match (state, event) {
        ("pending", "send:key=stable") => ::core::option::Option::Some("sent"),
        ("sent", "ack") => ::core::option::Option::Some("done"),
        _ => ::core::option::Option::None,
    }
}
