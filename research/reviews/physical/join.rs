use arrow::util::display::array_value_to_string;
use datafusion::{physical_plan::displayable, prelude::SessionContext};
use serde_json::{Value, json};

#[tokio::test]
async fn post_join_stats() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let ctx = SessionContext::new();
    let statements: Vec<Value> = serde_json::from_str(include_str!("circuit-input.json"))?;
    let mut failures = 0;
    for row in statements {
        let sql = row["sql"].as_str().unwrap().replace(
            "test_files/scratch/joins/",
            &format!("{}/", dir.path().display()),
        );
        let df = ctx.sql(&sql).await?;
        let Some(expected) = row["expected"].as_array() else {
            df.collect().await?;
            continue;
        };
        let plan = df.clone().create_physical_plan().await?;
        let plan = displayable(plan.as_ref()).indent(true).to_string();
        let batches = df.collect().await?;
        assert_eq!(batches.iter().map(|b| b.num_rows()).sum::<usize>(), 1);
        let batch = batches.iter().find(|b| b.num_rows() > 0).unwrap();
        let values = batch.columns().iter()
            .map(|c| array_value_to_string(c, 0))
            .collect::<Result<Vec<_>,_>>()?;
        eprintln!("CIRCUIT {}", json!({"sql":sql, "expected":expected, "output":values, "plan":plan}));
        failures += usize::from(json!(values) != row["expected"]);
    }
    assert_eq!(failures, 0, "query results disagree with the SQL regression suite");
    Ok(())
}
