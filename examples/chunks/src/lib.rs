//! Two implementations of a masked, wrapping sum over a slice.

pub fn sum_scalar(xs: &[u32]) -> u32 {
    let mut acc: u32 = 0;
    for chunk in xs.chunks(1) {
        let mut part: u32 = 0;
        for &x in chunk {
            part = part.wrapping_add(x & 15u32);
        }
        acc = acc.wrapping_add(part);
    }
    acc
}

pub fn sum_pairs(xs: &[u32]) -> u32 {
    let mut acc: u32 = 0;
    for chunk in xs.chunks(2) {
        let mut part: u32 = 0;
        for &x in chunk {
            part = part.wrapping_add(x & 15u32);
        }
        acc = acc.wrapping_add(part);
    }
    acc
}
