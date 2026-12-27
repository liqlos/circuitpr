#[allow(dead_code)]
mod before {
    include!(concat!(env!("CIRCUIT_STATE_GENERATED"), "/before.rs"));
}
#[allow(dead_code)]
mod after {
    include!(concat!(env!("CIRCUIT_STATE_GENERATED"), "/after.rs"));
}

use std::io::{self, BufRead, Write};

fn window<const N: usize>(length: usize, version: &str, actions: &str) -> String {
    macro_rules! observe {
        ($it:expr, $length:expr) => {{
            let mut it = $it;
            let mut position = 0;
            let mut observation = String::from("null");
            for action in actions.split(',').filter(|s| !s.is_empty()) {
                match action {
                    "next" => {
                        let item = it.next();
                        if item.is_some() {
                            position += 1;
                        }
                        observation = item.map_or("null".into(), |v| format!("{v:?}"));
                    }
                    "length" => {
                        let actual = it.clone().count();
                        let (lower, upper, reported) = $length(&it);
                        let valid = lower <= actual && upper.is_none_or(|u| actual <= u)
                            && reported.is_none_or(|r| r == actual);
                        let upper = upper.map_or("null".into(), |v| v.to_string());
                        let reported = reported.map_or("null".into(), |v| v.to_string());
                        observation = format!(
                            "{{\"actual\":{actual},\"lower\":{lower},\"upper\":{upper},\"reported\":{reported},\"valid\":{valid}}}"
                        );
                    }
                    _ => panic!("unknown action"),
                }
            }
            format!("{{\"key\":{position},\"observation\":{observation}}}")
        }};
    }
    if version == "before" {
        let bounds = |it: &before::CircularArrayWindows<std::ops::Range<usize>, N>| {
            let n = it.len();
            (n, Some(n), Some(n))
        };
        observe!(before::circular_array_windows::<_, N>(0..length), bounds)
    } else {
        let bounds = |it: &after::CircularArrayWindows<std::ops::Range<usize>, N>| {
            let (lower, upper) = it.size_hint();
            (lower, upper, None::<usize>)
        };
        observe!(after::circular_array_windows::<_, N>(0..length), bounds)
    }
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line?;
        let mut fields = line.splitn(4, ' ');
        let len = fields.next().unwrap().parse().unwrap();
        let width: usize = fields.next().unwrap().parse().unwrap();
        let version = fields.next().unwrap();
        let actions = fields.next().unwrap_or("");
        let result = match width {
            1 => window::<1>(len, version, actions),
            2 => window::<2>(len, version, actions),
            3 => window::<3>(len, version, actions),
            4 => window::<4>(len, version, actions),
            5 => window::<5>(len, version, actions),
            6 => window::<6>(len, version, actions),
            _ => panic!("unsupported width"),
        };
        writeln!(out, "{result}")?;
        out.flush()?;
    }
    Ok(())
}
