include!(env!("CIRCUIT_QUERY_ADAPTER"));

fn count(s: &str) -> Precision<usize> {
    if s == "?" { Precision::Absent }
    else if let Some(s) = s.strip_prefix('~') { Precision::Inexact(s.parse().unwrap()) }
    else { Precision::Exact(s.parse().unwrap()) }
}

fn main() {
    use std::io::BufRead;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<_> = line.split('\t').collect();
        let v = fields[0];
        let (value, ty) = if let Some(bits) = v.strip_prefix("f:") {
            (ScalarValue::Float64(Some(f64::from_bits(u64::from_str_radix(bits, 16).unwrap()))), DataType::Float64)
        } else if v == "nf" { (ScalarValue::Float64(None), DataType::Float64) }
        else if v == "ni" { (ScalarValue::Int64(None), DataType::Int64) }
        else { (ScalarValue::Int64(Some(v.parse().unwrap())), DataType::Int64) };
        let (precision, val) = match fields[1] {
            "?" => (0, value),
            "~" => (1, value),
            _ => (2, value),
        };
        let sum = match precision {
            0 => Precision::Absent, 1 => Precision::Inexact(val), _ => Precision::Exact(val),
        };
        let stats = Statistics {
            num_rows: count(fields[2]),
            column_statistics: vec![ColumnStatistics { sum_value: sum, null_count: count(fields[3]) }],
        };
        let exprs = [Expr::Column(Column(0))];
        let args = StatisticsArgs {
            is_distinct: fields[4] == "1", exprs: &exprs, statistics: &stats, return_type: &ty,
        };
        println!("{}", show(Sum.value_from_stats(&args)));
    }
}
