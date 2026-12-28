use circuit_loops::{Addition, Options, Reduction, Status, check};

#[test]
fn saturating_aligned_reduction_is_proved_and_matches_native() {
    let options = Options::default();
    if std::process::Command::new(&options.solver)
        .arg("-version")
        .output()
        .is_err()
    {
        return;
    }
    let a = Reduction {
        input_bits: 8,
        accumulator_bits: 8,
        inner_bits: 8,
        chunk: 1,
        mask: 255,
        addition: Addition::Saturating,
        tail: true,
    };
    let mut b = a.clone();
    b.chunk = 3;
    let report = check(&a, &b, &options);
    assert!(matches!(report.status, Status::Proved), "{}", report.reason);
    for len in 0..=5 {
        for encoded in 0..3u64.pow(len) {
            let mut n = encoded;
            let values = (0..len)
                .map(|_| {
                    let value = n % 3;
                    n /= 3;
                    value
                })
                .collect::<Vec<_>>();
            assert_eq!(a.evaluate(&values).unwrap(), b.evaluate(&values).unwrap());
        }
    }
}
