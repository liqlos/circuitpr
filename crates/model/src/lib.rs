//! Shared wire format. A node contains ordered, eager let bindings with lazy branches.
//!
//! Scalar types: u8..u64, i8..i64, bool. Expressions use the following names:
//! identity, if, eq/ne/lt/le/gt/ge, and/or/not, bitand/bitor/bitxor/bitnot,
//! min/max, {add,sub,mul}_{exact,wrapping,saturating}, div/rem, unsigned div_ceil, neg_exact,
//! shl/shr, cast:TYPE, tuple, field:INDEX, call:NODE_ID.
//! Exact arithmetic requires representability. Rust overflow checks, division by
//! zero & signed division overflow are observable errors. If, and and or are lazy.
//! Calls take positional arguments, one result is a scalar and multiple form a tuple.
//! Every result refers to a previously evaluated binding or input by name.
//! Unit annotations are independent of the machine type. SourceSpan offsets are UTF-8
//! bytes [start, end); lines & columns shown to a user are one-based.
pub mod memory;
pub mod stack;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type FileMap = BTreeMap<String, String>;

/// Prefix for proposed scalar cutpoints. Consumers must establish equality
/// before treating corresponding values in two programs as interchangeable.
pub const CUT_PREFIX: &str = "__cut_";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    pub format: u32,
    pub entry: String,
    pub nodes: Vec<Node>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenarios: Vec<Scenario>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
    /// Human names for values, keyed by "node#port" or the shared port name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub terms: BTreeMap<String, String>,
}

impl Default for Schema {
    fn default() -> Self {
        Self {
            format: 6,
            entry: String::new(),
            nodes: Vec::new(),
            scenarios: Vec::new(),
            required: Vec::new(),
            terms: BTreeMap::new(),
        }
    }
}
impl Schema {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }
    pub fn entry_node(&self) -> Option<&Node> {
        self.node(&self.entry)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub inputs: Vec<Port>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<Port>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bindings: Vec<Binding>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub results: Vec<Output>,
    /// Additional comparisons derived from the named output ports.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub observe: BTreeMap<String, Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implementation: Option<Implementation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behavior: Option<serde_json::Value>,
    #[serde(
        default,
        deserialize_with = "deserialize_effects",
        skip_serializing_if = "Option::is_none"
    )]
    pub effects: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Explicitly resolved edit ambiguities, keyed by the affected rule.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub decisions: BTreeMap<String, String>,
}

fn deserialize_effects<'de, D>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    serde_json::Value::deserialize(deserializer).map(Some)
}

impl Node {
    pub fn has_rule(&self) -> bool {
        !self.results.is_empty()
    }
    pub fn has_effects(&self) -> bool {
        self.effects.is_some()
    }
    pub fn symbol(&self) -> &str {
        self.implementation
            .as_ref()
            .map_or(&self.id, |i| i.symbol.as_str())
    }
    pub fn is_manual(&self) -> bool {
        self.implementation
            .as_ref()
            .is_some_and(|i| i.mode == Mode::Manual)
    }
    pub fn binding(&self, id: &str) -> Option<&Binding> {
        self.bindings.iter().find(|b| b.id == id)
    }
    pub fn callees(&self) -> Vec<&str> {
        fn collect<'a>(op: &'a str, args: &'a [Expr], c: &mut Vec<&'a str>) {
            if let Some(id) = op.strip_prefix("call:")
                && !c.contains(&id)
            {
                c.push(id);
            }
            for a in args {
                if let Expr::Op { op, args } = a {
                    collect(op, args, c);
                }
            }
        }
        let mut c = Vec::new();
        for b in &self.bindings {
            collect(&b.op, &b.args, &mut c);
        }
        c
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    pub id: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}
impl Port {
    pub fn new(id: impl Into<String>, ty: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ty: ty.into(),
            unit: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Output {
    #[serde(rename = "ref")]
    pub r#ref: String,
}
impl Output {
    pub fn new(id: impl Into<String>) -> Self {
        Self { r#ref: id.into() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Bound,
    Manual,
    Generated,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Implementation {
    pub mode: Mode,
    pub symbol: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub id: String,
    pub op: String,
    pub args: Vec<Expr>,
}
impl Binding {
    pub fn new(id: impl Into<String>, expr: Expr) -> Self {
        let id = id.into();
        if let Expr::Op { op, args } = expr {
            Self { id, op, args }
        } else {
            Self {
                id,
                op: "identity".into(),
                args: vec![expr],
            }
        }
    }
    pub fn expr(&self) -> Expr {
        Expr::Op {
            op: self.op.clone(),
            args: self.args.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Expr {
    Ref(String),
    Val(Value),
    Op { op: String, args: Vec<Expr> },
}
// Untagged deserialization would buffer every remaining subtree again
// at each level. Dispatch once by the first field and stream the arguments.
impl<'de> Deserialize<'de> for Expr {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{
            DeserializeSeed, Error, IgnoredAny, IntoDeserializer, MapAccess, Visitor,
            value::MapAccessDeserializer,
        };

        struct WithKey<M> {
            first: Option<String>,
            map: M,
        }
        impl<'de, M: MapAccess<'de>> MapAccess<'de> for WithKey<M> {
            type Error = M::Error;
            fn next_key_seed<K: DeserializeSeed<'de>>(
                &mut self,
                seed: K,
            ) -> Result<Option<K::Value>, M::Error> {
                match self.first.take() {
                    Some(key) => seed.deserialize(key.into_deserializer()).map(Some),
                    None => self.map.next_key_seed(seed),
                }
            }
            fn next_value_seed<V: DeserializeSeed<'de>>(
                &mut self,
                seed: V,
            ) -> Result<V::Value, M::Error> {
                self.map.next_value_seed(seed)
            }
        }

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Operation {
            op: String,
            args: Vec<Expr>,
        }
        struct Expression;
        impl<'de> Visitor<'de> for Expression {
            type Value = Expr;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a binding name, typed value or operation")
            }
            fn visit_str<E: Error>(self, name: &str) -> Result<Expr, E> {
                Ok(Expr::var(name))
            }
            fn visit_string<E: Error>(self, name: String) -> Result<Expr, E> {
                Ok(Expr::var(name))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Expr, A::Error> {
                let key = map
                    .next_key::<String>()?
                    .ok_or_else(|| A::Error::custom("empty expression"))?;
                let operation = matches!(key.as_str(), "op" | "args");
                let fields = MapAccessDeserializer::new(WithKey {
                    first: Some(key),
                    map: &mut map,
                });
                if operation {
                    let Operation { op, args } = Operation::deserialize(fields)?;
                    return Ok(Expr::Op { op, args });
                }
                let value = Value::deserialize(fields)?;
                if map.next_key::<IgnoredAny>()?.is_some() {
                    return Err(A::Error::custom("a literal needs exactly one type"));
                }
                Ok(Expr::Val(value))
            }
        }
        deserializer.deserialize_any(Expression)
    }
}

impl Expr {
    pub fn var(name: impl Into<String>) -> Self {
        Self::Ref(name.into())
    }
    pub fn op(op: impl Into<String>, args: impl Into<Vec<Expr>>) -> Self {
        Self::Op {
            op: op.into(),
            args: args.into(),
        }
    }
    pub fn u32(x: u32) -> Self {
        Self::Val(Value::U32(x))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Value {
    Bool(bool),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(#[serde(with = "decimal")] u64),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(#[serde(with = "decimal")] i64),
    Tuple(Vec<Value>),
}
// JSON numbers beyond 2^53-1 lose precision when edited in a browser.
mod decimal {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::{fmt::Display, str::FromStr};
    pub fn serialize<T: Display, S: Serializer>(x: &T, s: S) -> Result<S::Ok, S::Error> {
        x.to_string().serialize(s)
    }
    pub fn deserialize<'de, T: Deserialize<'de> + FromStr, D: Deserializer<'de>>(
        d: D,
    ) -> Result<T, D::Error>
    where
        T::Err: Display,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Number<T> {
            Integer(T),
            Text(String),
        }
        match Number::deserialize(d)? {
            Number::Integer(n) => Ok(n),
            Number::Text(text) => text.parse().map_err(serde::de::Error::custom),
        }
    }
}
impl Value {
    pub fn ty(&self) -> String {
        match self {
            Self::Bool(_) => "bool",
            Self::U8(_) => "u8",
            Self::U16(_) => "u16",
            Self::U32(_) => "u32",
            Self::U64(_) => "u64",
            Self::I8(_) => "i8",
            Self::I16(_) => "i16",
            Self::I32(_) => "i32",
            Self::I64(_) => "i64",
            Self::Tuple(xs) => {
                return format!(
                    "({})",
                    xs.iter().map(Self::ty).collect::<Vec<_>>().join(",")
                );
            }
        }
        .to_string()
    }
    pub fn as_int(&self) -> Option<i128> {
        match self {
            Self::Bool(_) | Self::Tuple(_) => None,
            Self::U8(x) => Some((*x).into()),
            Self::U16(x) => Some((*x).into()),
            Self::U32(x) => Some((*x).into()),
            Self::U64(x) => Some((*x).into()),
            Self::I8(x) => Some((*x).into()),
            Self::I16(x) => Some((*x).into()),
            Self::I32(x) => Some((*x).into()),
            Self::I64(x) => Some((*x).into()),
        }
    }
    pub fn integer(ty: &str, x: i128) -> Option<Self> {
        Some(match ty {
            "u8" => Self::U8(x.try_into().ok()?),
            "u16" => Self::U16(x.try_into().ok()?),
            "u32" => Self::U32(x.try_into().ok()?),
            "u64" => Self::U64(x.try_into().ok()?),
            "i8" => Self::I8(x.try_into().ok()?),
            "i16" => Self::I16(x.try_into().ok()?),
            "i32" => Self::I32(x.try_into().ok()?),
            "i64" => Self::I64(x.try_into().ok()?),
            _ => return None,
        })
    }
}

/// A sequence feeds a named output back to the corresponding input of the following row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub name: String,
    pub node: String,
    pub rows: Vec<BTreeMap<String, Value>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub feedback: BTreeMap<String, String>,
}

/// A by-value Rust argument with named primitive fields in declaration order.
/// Rustc prints the defining type, while an external caller may need a re-export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordArgument {
    pub index: usize,
    pub name: String,
    pub path: String,
    pub native_path: String,
    pub fields: Vec<Port>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub file: String,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub end_line: usize,
    pub column: usize,
}

#[test]
fn expression_wire_format_preserves_typed_literals_and_rejects_ambiguous_objects() {
    let expr = Expr::op(
        "if",
        [
            Expr::var("flag"),
            Expr::Val(Value::Tuple(vec![Value::Bool(true), Value::U64(u64::MAX)])),
            Expr::Val(Value::Tuple(vec![Value::Bool(false), Value::I64(i64::MIN)])),
        ],
    );
    let text = serde_json::to_string(&expr).unwrap();
    assert_eq!(serde_json::from_str::<Expr>(&text).unwrap(), expr);
    assert_eq!(
        serde_json::from_value::<Expr>(serde_json::to_value(&expr).unwrap()).unwrap(),
        expr
    );
    let reordered: Expr =
        serde_json::from_str(r#"{"args":["input",{"u8":1}],"op":"add_exact"}"#).unwrap();
    assert_eq!(
        reordered,
        Expr::op("add_exact", [Expr::var("input"), Expr::Val(Value::U8(1))])
    );
    for text in [
        r#"{}"#,
        r#"{"u8":1,"u8":2}"#,
        r#"{"u8":1,"bool":true}"#,
        r#"{"u8":256}"#,
        r#"{"op":"not","args":["x"],"foo":0}"#,
        r#"{"op":"not","args":[],"args":["x"]}"#,
        r#"{"args":[]}"#,
    ] {
        assert!(serde_json::from_str::<Expr>(text).is_err(), "{text}");
    }
}
