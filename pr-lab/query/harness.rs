use std::any::Any;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DataType { Float64, Int64 }

#[derive(Clone, Debug)]
enum ScalarValue { Float64(Option<f64>), Int64(Option<i64>) }

impl PartialEq for ScalarValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Float64(a), Self::Float64(b)) =>
                a.map(f64::to_bits) == b.map(f64::to_bits),
            (Self::Int64(a), Self::Int64(b)) => a == b,
            _ => false,
        }
    }
}

impl ScalarValue {
    fn is_null(&self) -> bool {
        match self { Self::Float64(v) => v.is_none(), Self::Int64(v) => v.is_none() }
    }
    fn data_type(&self) -> DataType {
        match self { Self::Float64(_) => DataType::Float64, Self::Int64(_) => DataType::Int64 }
    }
    fn new_zero(t: &DataType) -> Result<Self, ()> {
        Ok(match t { DataType::Float64 => Self::Float64(Some(0.0)), DataType::Int64 => Self::Int64(Some(0)) })
    }
    fn normalize(self) -> Self {
        match self {
            Self::Float64(Some(v)) => Self::Float64(Some(normalize_float(v))),
            other => other,
        }
    }
    fn cast_to(&self, t: &DataType) -> Result<Self, ()> {
        if &self.data_type() == t { Ok(self.clone()) } else { Err(()) }
    }
}
fn normalize_float(v: f64) -> f64 {
    if v.to_bits() == (-0.0_f64).to_bits() { 0.0 } else { v }
}
impl TryFrom<&DataType> for ScalarValue {
    type Error = ();
    fn try_from(t: &DataType) -> Result<Self, ()> {
        Ok(match t { DataType::Float64 => Self::Float64(None), DataType::Int64 => Self::Int64(None) })
    }
}

#[derive(Clone, Copy)]
enum Precision<T> { Exact(T), Inexact(T), Absent }
impl Precision<ScalarValue> {
    fn cast_to_sum_type(&self) -> Self { self.clone() }
}
struct Column(usize);
impl Column { fn index(&self) -> usize { self.0 } }
struct CastExpr { input: Box<Expr>, ty: DataType }
impl CastExpr {
    fn expr(&self) -> &Expr { &self.input }
    fn cast_type(&self) -> &DataType { &self.ty }
}
enum Expr { Column(Column), Cast(CastExpr), Other }
impl Expr {
    fn downcast_ref<T: Any>(&self) -> Option<&T> {
        let value: &dyn Any = match self {
            Self::Column(c) => c, Self::Cast(c) => c, Self::Other => return None,
        };
        value.downcast_ref()
    }
}
struct ColumnStatistics { sum_value: Precision<ScalarValue>, null_count: Precision<usize> }
struct Statistics { num_rows: Precision<usize>, column_statistics: Vec<ColumnStatistics> }
struct StatisticsArgs<'a> {
    is_distinct: bool, exprs: &'a [Expr], statistics: &'a Statistics, return_type: &'a DataType,
}
struct Sum;
include!(env!("CIRCUIT_METHOD"));

fn show(value: Option<ScalarValue>) -> String {
    match value {
        None => "decline".into(),
        Some(ScalarValue::Float64(None)) => "null-f64".into(),
        Some(ScalarValue::Int64(None)) => "null-i64".into(),
        Some(ScalarValue::Float64(Some(x))) => format!("f64:{:016x}", x.to_bits()),
        Some(ScalarValue::Int64(Some(x))) => format!("i64:{x}"),
    }
}
fn main() {
    let inputs = [
        ("f+0", ScalarValue::Float64(Some(0.0)), DataType::Float64),
        ("f-0", ScalarValue::Float64(Some(-0.0)), DataType::Float64),
        ("f+2", ScalarValue::Float64(Some(2.0)), DataType::Float64),
        ("f-2", ScalarValue::Float64(Some(-2.0)), DataType::Float64),
        ("fNULL", ScalarValue::Float64(None), DataType::Float64),
        ("i0", ScalarValue::Int64(Some(0)), DataType::Int64),
        ("i2", ScalarValue::Int64(Some(2)), DataType::Int64),
    ];
    let counts = [("unknown", Precision::Absent), ("0", Precision::Exact(0)),
        ("1", Precision::Exact(1)), ("3", Precision::Exact(3)), ("approx", Precision::Inexact(3))];
    for (name, value, ty) in inputs {
        for (rows_name, rows) in counts {
            for (null_name, nulls) in counts {
                for distinct in [false, true] {
                    let stats = Statistics { num_rows: rows, column_statistics: vec![
                        ColumnStatistics { sum_value: Precision::Exact(value.clone()), null_count: nulls }
                    ] };
                    let exprs = [Expr::Column(Column(0))];
                    let args = StatisticsArgs { is_distinct: distinct, exprs: &exprs, statistics: &stats, return_type: &ty };
                    println!("{name}\t{rows_name}\t{null_name}\t{distinct}\t{}", show(Sum.value_from_stats(&args)));
                }
            }
        }
    }
    let stats = Statistics { num_rows: Precision::Absent, column_statistics: vec![
        ColumnStatistics { sum_value: Precision::Inexact(ScalarValue::Int64(Some(2))), null_count: Precision::Absent }
    ] };
    let exprs = [Expr::Column(Column(0))];
    let args = StatisticsArgs { is_distinct: false, exprs: &exprs, statistics: &stats, return_type: &DataType::Int64 };
    assert_eq!(show(Sum.value_from_stats(&args)), "decline");
    let stats = Statistics { num_rows: Precision::Absent, column_statistics: vec![
        ColumnStatistics { sum_value: Precision::Exact(ScalarValue::Int64(Some(2))), null_count: Precision::Absent }
    ] };
    let exprs = [Expr::Cast(CastExpr { input: Box::new(Expr::Column(Column(0))), ty: DataType::Float64 })];
    let args = StatisticsArgs { is_distinct: false, exprs: &exprs, statistics: &stats, return_type: &DataType::Float64 };
    assert_eq!(show(Sum.value_from_stats(&args)), "decline");
    let exprs = [Expr::Other];
    let args = StatisticsArgs { is_distinct: false, exprs: &exprs, statistics: &stats, return_type: &DataType::Int64 };
    assert_eq!(show(Sum.value_from_stats(&args)), "decline");
}
