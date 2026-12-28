// External client: only public APIs and the policy version enter the oracle.
use serde_core::{ser::SerializeMap, Serialize, Serializer};
use serde_json::value::to_raw_value;
use serde_json::{to_string, to_value, Number, Value};
use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering};

static FAILED: AtomicUsize = AtomicUsize::new(0);
static CHECKED: AtomicUsize = AtomicUsize::new(0);

fn compare(label: &str, path: &str, got: impl Display, want: &str) {
    CHECKED.fetch_add(1, Ordering::Relaxed);
    if got.to_string() != want {
        FAILED.fetch_add(1, Ordering::Relaxed);
        println!("{label} {path}: {got} expected {want}");
    }
}

struct Pair<T>(T, bool);
impl<T: Serialize> Serialize for Pair<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(Some(1))?;
        if self.1 {
            map.serialize_key(&self.0)?;
            map.serialize_value(&true)?;
        } else {
            map.serialize_entry(&self.0, &true)?;
        }
        map.end()
    }
}

fn exercise<T: Serialize + Copy + Into<Value>>(label: &str, x: T, want: &str, key: Option<&str>) {
    compare(label, "wire", to_string(&x).unwrap(), want);
    let tree = if label == "f32/finite" && !cfg!(feature = "prec") {
        "0.10000000149011612"
    } else {
        want
    };
    compare(label, "tree", to_value(x).unwrap(), tree);
    compare(label, "direct", Into::<Value>::into(x), tree);
    compare(label, "macro", serde_json::json!(x), tree);
    compare(label, "raw", to_raw_value(&x).unwrap().get(), want);
    compare(
        label,
        "vector",
        String::from_utf8(serde_json::to_vec(&[x, x]).unwrap()).unwrap(),
        &format!("[{want},{want}]"),
    );
    compare(
        label,
        "nested",
        to_value([Some(x)]).unwrap(),
        &format!("[{tree}]"),
    );
    let mut bytes = vec![];
    serde_json::to_writer_pretty(&mut bytes, &x).unwrap();
    compare(label, "writer", String::from_utf8(bytes).unwrap(), want);
    for split in [false, true] {
        let map = Pair(x, split);
        let wire = to_string(&map).unwrap_or_else(|e| e.to_string());
        let tree = to_value(&map)
            .map(|v| v.to_string())
            .unwrap_or_else(|e| e.to_string());
        let expected = key
            .map(|k| format!("{{\"{k}\":true}}"))
            .unwrap_or_else(|| "float key must be finite (got NaN or +/-inf)".into());
        compare(
            label,
            if split { "wire_split" } else { "wire_entry" },
            wire,
            &expected,
        );
        compare(
            label,
            if split { "tree_split" } else { "tree_entry" },
            tree,
            &expected,
        );
    }
}

fn main() {
    let stage = std::env::args().nth(1).unwrap().parse::<u8>().unwrap();
    let values = cfg!(feature = "v");
    let keys = cfg!(feature = "k");
    for (kind, x) in [
        ("nan", f64::NAN),
        ("negative_nan", -f64::NAN),
        ("inf", f64::INFINITY),
        ("-inf", f64::NEG_INFINITY),
    ] {
        let tag = if x.is_nan() {
            "NaN"
        } else if x > 0.0 {
            if stage >= 4 {
                "+Inf"
            } else {
                "Infinity"
            }
        } else if stage >= 4 {
            "-Inf"
        } else {
            "-Infinity"
        };
        let key = if keys && (!x.is_nan() || stage >= 4 && values) {
            Some(tag)
        } else {
            None
        };
        let val = if !values || stage == 5 && x.is_nan() {
            "null".to_string()
        } else if stage == 5 && x == f64::INFINITY {
            "\"Infinity\"".to_string()
        } else {
            format!("\"{tag}\"")
        };
        exercise(&format!("f32/{kind}"), x as f32, &val, key);
        exercise(&format!("f64/{kind}"), x, &val, key);
        compare(kind, "number", Number::from_f64(x).is_none(), "true");
    }
    for s in ["+Inf", "-Inf", "Infinity", "NaN", "-Infinity"] {
        compare(
            s,
            "unquoted",
            serde_json::from_str::<Value>(s).is_err(),
            "true",
        );
        compare(
            s,
            "quoted",
            serde_json::from_str::<Value>(&format!("\"{s}\""))
                .unwrap()
                .is_string(),
            "true",
        );
    }
    exercise("f32/finite", 0.1f32, "0.1", Some("0.1"));
    exercise("f64/finite", -1.25f64, "-1.25", Some("-1.25"));
    exercise("f32/zero", -0f32, "-0.0", Some("-0.0"));
    exercise("f64/zero", 0f64, "0.0", Some("0.0"));
    println!(
        "{} {}",
        CHECKED.load(Ordering::Relaxed),
        FAILED.load(Ordering::Relaxed)
    );
}
