use circuit_loops::{Addition, Options, Reduction, check, generate};

fn main() -> anyhow::Result<()> {
    let scalar = Reduction {
        input_bits: 32,
        accumulator_bits: 32,
        inner_bits: 32,
        chunk: 1,
        mask: 15,
        addition: Addition::Wrapping,
        tail: true,
    };
    let mut pairs = scalar.clone();
    pairs.chunk = 2;
    let options = Options::default();
    println!("Generated Rust:\n{}", generate(&pairs, "sum_pairs")?);
    println!("Pairs: {:?}", check(&scalar, &pairs, &options).status);
    pairs.tail = false;
    let report = check(&scalar, &pairs, &options);
    println!(
        "Dropped tail: {:?}, witness {:?}, outputs {:?}",
        report.status, report.witness, report.outputs
    );
    Ok(())
}
