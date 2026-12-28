use super::*;
use circuit_model::{Binding, Node, Output, Port};

fn chain(depth: usize) -> Schema {
    let mut node = Node {
        id: "f".into(),
        kind: "pure".into(),
        inputs: vec![Port::new("x", "u16")],
        ..Node::default()
    };
    let mut prev = "x".to_owned();
    for i in 0..depth {
        let id = format!("v{i}");
        let value = Expr::op("add_exact", [Expr::var(&prev), Expr::var(&prev)]);
        node.bindings.push(Binding::new(&id, value));
        prev = id;
    }
    node.results.push(Output::new(&prev));
    Schema {
        entry: "f".into(),
        nodes: vec![node],
        ..Schema::default()
    }
}

#[test]
#[ignore = "diagnostic measurement"]
fn measure_shared_chain() {
    for depth in [2, 4, 6, 8, 10, 12, 16, 24] {
        let schema = chain(depth);
        let mut translation = Translation {
            stack: HashSet::new(),
            deadline: Instant::now() + Duration::from_secs(5),
            cancel: None,
            definitions: vec![],
            names: HashMap::new(),
            calls: HashMap::new(),
            arithmetic: HashMap::new(),
        };
        let start = Instant::now();
        let result = eval_node(
            &schema,
            "f",
            vec![atom(Ty::Int(false, 16), "x0".into())],
            &mut translation,
        );
        eprintln!(
            "depth={depth} elapsed_us={} result={}",
            start.elapsed().as_micros(),
            match result {
                Ok(t) => format!(
                    "value_bytes={} validity_bytes={} definitions={} definition_bytes={}",
                    t.text.len(),
                    t.ok.len(),
                    translation.definitions.len(),
                    translation
                        .definitions
                        .iter()
                        .map(|(a, b, c)| a.len() + b.len() + c.len())
                        .sum::<usize>()
                ),
                Err(e) => e,
            }
        );
    }
}

fn inputs() -> Vec<Port> {
    vec![
        Port::new("x", "u8"),
        Port::new("y", "u8"),
        Port::new("flag", "bool"),
    ]
}

fn node(id: &str, inputs: Vec<Port>, bindings: Vec<Binding>, results: &[&str]) -> Node {
    Node {
        id: id.into(),
        kind: "pure".into(),
        inputs,
        bindings,
        results: results.iter().map(|s| Output::new(*s)).collect(),
        ..Node::default()
    }
}

fn sample(callee_args: [&str; 2]) -> Schema {
    let inc = node(
        "inc",
        vec![Port::new("n", "u8")],
        vec![Binding::new(
            "r",
            Expr::op("add_exact", [Expr::var("n"), Expr::Val(Value::U8(1))]),
        )],
        &["r"],
    );
    let f = node(
        "f",
        inputs(),
        vec![
            Binding::new(
                "a",
                Expr::op(
                    "if",
                    [
                        Expr::var("flag"),
                        Expr::op("call:inc", [Expr::var(callee_args[0])]),
                        Expr::var("x"),
                    ],
                ),
            ),
            Binding::new("b", Expr::op("call:inc", [Expr::var(callee_args[1])])),
            Binding::new("c", Expr::op("call:inc", [Expr::var(callee_args[1])])),
        ],
        &["a", "b", "c"],
    );
    Schema {
        entry: "f".into(),
        nodes: vec![f, inc],
        ..Schema::default()
    }
}

fn have_solver() -> bool {
    let solver = std::env::var("CIRCUIT_Z3").unwrap_or_else(|_| "z3".into());
    let found = Command::new(solver)
        .arg("-version")
        .output()
        .is_ok_and(|r| r.status.success());
    assert!(found || std::env::var_os("CIRCUIT_REQUIRE_Z3").is_none());
    found
}

fn replay(smt: &str) -> String {
    let solver = std::env::var("CIRCUIT_Z3").unwrap_or_else(|_| "z3".into());
    let mut child = Command::new(solver)
        .args(["-in", "-smt2"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(smt.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn shared_calls_keep_arguments_tuple_results_and_panic_conditions() {
    if !have_solver() {
        return;
    }
    let opt = Options {
        intervals: false,
        ..Options::default()
    };
    let original = sample(["x", "y"]);
    let same = compare(&original, &original, &opt);
    assert_eq!(same.status, Status::Proved);
    assert_eq!(same.safety.left, Status::Refuted);
    assert_eq!(same.safety.right, Status::Refuted);
    assert_eq!(replay(&same.smt).lines().next(), Some("unsat"));

    let changed = compare(&original, &sample(["y", "x"]), &opt);
    assert_eq!(changed.status, Status::Refuted);
    assert_eq!(replay(&changed.smt).lines().next(), Some("sat"));
    assert!(changed.witness.is_some());
}

#[test]
fn long_reused_values_have_linear_smt_and_replay() {
    if !have_solver() {
        return;
    }
    let schema = chain(32);
    let opt = Options {
        intervals: false,
        ..Options::default()
    };
    let report = compare(&schema, &schema, &opt);
    assert_eq!(report.status, Status::Proved);
    assert_eq!(report.safety.left, Status::Refuted);
    assert!(report.smt.len() < 32_000, "{} bytes", report.smt.len());
    assert_eq!(replay(&report.smt).lines().next(), Some("unsat"));
}

#[test]
fn translation_crosses_former_size_and_depth_boundaries() {
    if !have_solver() {
        return;
    }
    let mut schema = chain(24);
    let f = &mut schema.nodes[0];
    // More than the former 8192-expression preflight limit.
    for i in 0..8300 {
        f.bindings
            .push(Binding::new(format!("unused{i}"), Expr::var("x")));
    }
    let mut expression = Expr::var("x");
    for _ in 0..256 {
        expression = Expr::op("identity", [expression]);
    }
    f.bindings.push(Binding::new("deep", expression));
    f.results = vec![Output::new("deep")];
    let options = Options {
        intervals: false,
        ..Options::default()
    };
    let report = compare(&schema, &schema, &options);
    assert_eq!(report.status, Status::Proved, "{}", report.reason);

    let mut nodes = Vec::new();
    for i in 0..80 {
        let body = if i == 79 {
            Expr::var("x")
        } else {
            Expr::op(format!("call:f{}", i + 1), [Expr::var("x")])
        };
        nodes.push(node(
            &format!("f{i}"),
            vec![Port::new("x", "u8")],
            vec![Binding::new("r", body)],
            &["r"],
        ));
    }
    let calls = Schema {
        entry: "f0".into(),
        nodes,
        ..Schema::default()
    };
    let report = compare(&calls, &calls, &options);
    assert_eq!(report.status, Status::Proved, "{}", report.reason);
}

#[test]
fn region_search_can_certify_more_than_sixteen_boxes() {
    if !have_solver() {
        return;
    }
    let options = Options {
        timeout: Duration::from_secs(60),
        ..Options::default()
    };
    let mut schema = chain(0);
    for i in 0..17 {
        schema.nodes[0]
            .bindings
            .push(Binding::new(format!("c{i}"), Expr::Val(Value::U8(2 * i))));
    }
    let mut session = Session {
        solver: None,
        options: &options,
        deadline: Instant::now() + options.timeout,
        queries: 0,
        vars: vec![
            ("x".into(), Ty::Int(false, 8)),
            ("y".into(), Ty::Int(false, 8)),
        ],
        cache: HashMap::new(),
        definitions: vec![],
    };
    let xs = (0..17)
        .map(|i| format!("(= x0 (_ bv{} 8))", 2 * i))
        .collect::<Vec<_>>()
        .join(" ");
    let diff = format!("(and (= x1 (_ bv0 8)) (or {xs}))");
    let first = BTreeMap::from([("x".into(), Value::U8(0)), ("y".into(), Value::U8(0))]);
    let (boxes, complete) = regions(&mut session, &diff, &first, [&schema, &schema]);
    assert!(complete, "queries={}", session.queries);
    assert_eq!(boxes.len(), 17);
}

#[test]
fn shared_equivalent_calls_match_exhaustive() {
    if !have_solver() {
        return;
    }
    let inc = node(
        "inc",
        vec![Port::new("n", "u8")],
        vec![Binding::new(
            "r",
            Expr::op("add_exact", [Expr::var("n"), Expr::Val(Value::U8(1))]),
        )],
        &["r"],
    );
    let repeated = node(
        "f",
        vec![Port::new("x", "u8")],
        vec![
            Binding::new("a", Expr::op("call:inc", [Expr::var("x")])),
            Binding::new("b", Expr::op("call:inc", [Expr::var("x")])),
        ],
        &["a", "b"],
    );
    let shared = node(
        "f",
        vec![Port::new("x", "u8")],
        vec![Binding::new("d", Expr::op("call:inc", [Expr::var("x")]))],
        &["d", "d"],
    );
    let schema = |entry| Schema {
        entry: "f".into(),
        nodes: vec![entry, inc.clone()],
        ..Schema::default()
    };
    let repeated_schema = schema(repeated);
    let shared_schema = schema(shared);
    let options = Options {
        intervals: false,
        ..Options::default()
    };
    let report = compare(&repeated_schema, &shared_schema, &options);
    assert_eq!(report.status, Status::Proved, "{}", report.reason);
    assert_eq!(replay(&report.smt).lines().next(), Some("unsat"));
    let mut panics = 0;
    for x in 0..=u8::MAX {
        let inputs = BTreeMap::from([("x".into(), Value::U8(x))]);
        let left = circuit_execute::execute(&repeated_schema, "f", &inputs, &Default::default());
        let right = circuit_execute::execute(&shared_schema, "f", &inputs, &Default::default());
        match (left.outcome, right.outcome) {
            (
                circuit_execute::Outcome::Returned { values: a },
                circuit_execute::Outcome::Returned { values: b },
            ) => assert_eq!(a, b, "input {x}"),
            (circuit_execute::Outcome::Panic { .. }, circuit_execute::Outcome::Panic { .. }) => {
                panics += 1
            }
            (a, b) => panic!("outcomes differ at {x}: {a:?} versus {b:?}"),
        }
    }
    assert_eq!(panics, 1);
    let mut changed = shared_schema.clone();
    changed.nodes[0].bindings.push(Binding::new(
        "changed",
        Expr::op("add_exact", [Expr::var("d"), Expr::Val(Value::U8(1))]),
    ));
    changed.nodes[0].results = vec![Output::new("d"), Output::new("changed")];
    let changed_schema = schema(changed.nodes[0].clone());
    let changed_report = compare(&repeated_schema, &changed_schema, &options);
    assert_eq!(changed_report.status, Status::Refuted);
    assert_eq!(replay(&changed_report.smt).lines().next(), Some("sat"));
    let witness = changed_report.witness.expect("missing counterexample");
    let inputs = BTreeMap::from([("x".into(), witness["x"].clone())]);
    let left = circuit_execute::execute(&repeated_schema, "f", &inputs, &Default::default());
    let right = circuit_execute::execute(&changed_schema, "f", &inputs, &Default::default());
    let different = match (left.outcome, right.outcome) {
        (
            circuit_execute::Outcome::Returned { values: a },
            circuit_execute::Outcome::Returned { values: b },
        ) => a != b,
        (circuit_execute::Outcome::Panic { .. }, circuit_execute::Outcome::Panic { .. }) => false,
        _ => true,
    };
    assert!(different, "witness {:?}", witness);
}
