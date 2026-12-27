#[allow(dead_code)]
mod before {
    include!(concat!(
        env!("CIRCUIT_SEQUENCES_GENERATED"),
        "/uutils-before.rs"
    ));
}
#[allow(dead_code)]
mod after {
    include!(concat!(
        env!("CIRCUIT_SEQUENCES_GENERATED"),
        "/uutils-after.rs"
    ));
}
#[allow(dead_code)]
mod windows_before {
    include!(concat!(
        env!("CIRCUIT_SEQUENCES_GENERATED"),
        "/itertools-before.rs"
    ));
}
#[allow(dead_code)]
mod windows_after {
    include!(concat!(
        env!("CIRCUIT_SEQUENCES_GENERATED"),
        "/itertools-after.rs"
    ));
}

fn options(value: Option<usize>) -> String {
    value.map_or_else(|| "null".into(), |n| n.to_string())
}
fn run_windows<const N: usize>(len: usize) {
    let mut old = windows_before::circular_array_windows::<_, N>(0..len);
    let mut new = windows_after::circular_array_windows::<_, N>(0..len);
    let old_windows = old.clone().collect::<Vec<_>>();
    let new_windows = new.clone().collect::<Vec<_>>();
    let old_initial = old.len();
    let hint_initial = new.size_hint();
    let _ = old.next();
    let _ = new.next();
    let old_after = old.len();
    let actual_after = old.clone().count();
    let new_after = new.clone().count();
    let hint_after = new.size_hint();
    println!(
        r#"{{"case":"windows","length":{len},"width":{N},"before":{{"initial_len":{old_initial},"after_first_len":{old_after},"actual_remaining":{actual_after},"windows":{old_windows:?}}},"after":{{"initial_hint":[{},{}],"after_first_hint":[{},{}],"actual_remaining":{new_after},"windows":{new_windows:?}}}}}"#,
        hint_initial.0,
        options(hint_initial.1),
        hint_after.0,
        options(hint_after.1)
    );
}
fn quote(s: &str) -> String {
    assert!(s.is_ascii());
    format!("{s:?}")
}
fn run_pr(args: &[&str]) {
    let input = args.iter().map(|s| quote(s)).collect::<Vec<_>>().join(",");
    let old = std::panic::catch_unwind(|| before::transform(args));
    let new = std::panic::catch_unwind(|| after::transform(args));
    let show = |r: std::thread::Result<(Vec<String>, Option<String>, Option<String>)>| match r {
        Ok((args, column, page)) => format!(
            r#"{{"args":{args:?},"column":{},"page":{}}}"#,
            column.as_deref().map_or_else(|| "null".into(), quote),
            page.as_deref().map_or_else(|| "null".into(), quote)
        ),
        Err(_) => r#"{"panic":true}"#.into(),
    };
    println!(
        r#"{{"case":"pr","input":[{input}],"before":{},"after":{}}}"#,
        show(old),
        show(new)
    );
}
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for len in 0..=6 {
        run_windows::<1>(len);
        run_windows::<2>(len);
        run_windows::<3>(len);
        run_windows::<4>(len);
        run_windows::<5>(len);
        run_windows::<6>(len);
    }
    for attached in [None, Some("-n=3"), Some("-n=5")] {
        for flag in [None, Some("-t")] {
            for bare in [false, true] {
                for file in ["file.txt", "other.txt"] {
                    let mut args = Vec::new();
                    args.extend(attached);
                    args.extend(flag);
                    if bare {
                        args.push("-n");
                    }
                    args.push(file);
                    run_pr(&args);
                }
            }
        }
    }
    for args in [
        vec!["-n=3", "-t", "-n", "file.txt"],
        vec!["-h", "-n=3", "-t", "file.txt"],
        vec!["-t", "--", "-n=3"],
        vec!["-n", "-t", "file.txt"],
    ] {
        run_pr(&args);
    }
}
