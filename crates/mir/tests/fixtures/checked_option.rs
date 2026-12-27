pub fn add_match(x: u8, y: u8) -> u8 {
    match x.checked_add(y) {
        Some(v) => v,
        None => 0,
    }
}

pub fn sub_if_let(x: u8, y: u8) -> u8 {
    if let Some(v) = x.checked_sub(y) {
        v
    } else {
        y - x
    }
}

pub fn mul_unwrap_or(x: u8, y: u8) -> u8 {
    x.checked_mul(y).unwrap_or(17)
}

pub fn signed_mul(x: i8, y: i8) -> i8 {
    x.checked_mul(y).unwrap_or(-7)
}

pub fn signed_add(x: i8, y: i8) -> i8 {
    match x.checked_add(y) {
        Some(v) => v,
        None => -7,
    }
}

pub fn signed_sub(x: i8, y: i8) -> i8 {
    if let Some(v) = x.checked_sub(y) {
        v
    } else {
        -7
    }
}
