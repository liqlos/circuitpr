use circuit_execute::{Outcome, outcome_difference, same_result_kind};
use circuit_model::Value;

#[test]
fn observable_outcome_comparison_has_one_definition() {
    let returned = |values| Outcome::Returned { values };
    assert!(same_result_kind(
        &returned(vec![Value::U8(1)]),
        &returned(vec![Value::U8(2)])
    ));
    assert!(!same_result_kind(
        &returned(vec![Value::Bool(true)]),
        &returned(vec![Value::Bool(false)])
    ));
    assert!(!same_result_kind(
        &returned(vec![]),
        &returned(vec![Value::U8(1)])
    ));
    let panic = |message: &str| Outcome::Panic {
        message: message.into(),
    };
    assert!(same_result_kind(&panic("same"), &panic("same")));
    assert!(!same_result_kind(&panic("left"), &panic("right")));
    assert!(!same_result_kind(
        &returned(vec![Value::U8(1)]),
        &Outcome::Open {
            message: "open".into(),
        }
    ));
}

#[test]
fn observable_difference_preserves_open_panic_and_tuple_behavior() {
    let returned = |values| Outcome::Returned { values };
    let panic = |message: &str| Outcome::Panic {
        message: message.into(),
    };
    let open = Outcome::Open {
        message: "open".into(),
    };
    assert_eq!(outcome_difference(&open, &returned(vec![])), None);
    assert_eq!(
        outcome_difference(&panic("left"), &panic("right")),
        Some(false)
    );
    assert_eq!(
        outcome_difference(&panic("left"), &returned(vec![Value::U8(1)])),
        Some(true)
    );
    assert_eq!(
        outcome_difference(
            &returned(vec![Value::Tuple(vec![Value::U8(1), Value::Bool(true)])]),
            &returned(vec![Value::U8(1), Value::Bool(true)])
        ),
        Some(false)
    );
    assert_eq!(
        outcome_difference(&returned(vec![Value::U8(1)]), &returned(vec![Value::U8(2)])),
        Some(true)
    );
}
