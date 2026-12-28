#[inline(never)]
fn report(code: u8) {
    print!("{code} ");
}

#[inline(never)]
fn classify(x: bool) -> bool {
    if x {
        report(1);
        true
    } else {
        report(2);
        false
    }
}

#[inline(never)]
fn inspect(x: bool, n: usize) {
    if x { report(3); } else { report(4); }
    if classify(x) { report(5); } else { report(6); }
    if x { report(7); } else { report(8); }
    if classify(!x) { report(9); } else { report(10); }
    let mut items = Vec::with_capacity(n);
    for i in 0..n {
        report(11);
        items.push(i);
    }
    for _ in items {
        report(12);
    }
    report(13);
}

fn main() {
    for x in [false, true] {
        for n in 0..=4 {
            inspect(x, n);
            println!();
        }
    }
}
