use chunks::{sum_pairs, sum_scalar};

#[test]
fn empty_odd_even_and_wrapping_inputs() {
    for xs in [
        &[][..],
        &[15][..],
        &[1, 2][..],
        &[15, 255, 0, u32::MAX, 9][..],
    ] {
        let expected = xs.iter().fold(0u32, |acc, &x| acc.wrapping_add(x & 15));
        assert_eq!(sum_scalar(xs), expected);
        assert_eq!(sum_pairs(xs), expected);
    }
}
