use circuit::trace::{self, Event, Machine};
use circuit_prove::Status;
use std::time::{Duration, Instant};

fn machine(body: &str) -> Machine {
    trace::extract(
        &format!("async fn run() -> Result<(), Error> {{ {body} }}"),
        "run",
    )
    .unwrap()
}

fn compare(a: &Machine, b: &Machine) -> trace::Report {
    trace::compare(a, b, Instant::now().checked_add(Duration::from_secs(3)))
}

#[test]
fn no_repeated_call_on_pending_and_no_publish_on_residual() {
    let source = machine("if dirty { flush().await?; dirty = false; } Ok(())");
    let walk = |choices: &[&str]| {
        source
            .follow(&choices.iter().map(|s| s.to_string()).collect::<Vec<_>>())
            .unwrap()
    };
    let error = walk(&["yes", "pending", "pending", "ready", "residual"]);
    assert!(error.complete);
    assert_eq!(error.stop.text, "FromResidual");
    assert_eq!(
        error.steps.iter().filter(|s| s.text == "flush()").count(),
        1
    );
    assert!(!error.steps.iter().any(|s| s.kind == Event::Write));
    let success = walk(&["yes", "ready", "continue"]);
    assert!(success.complete);
    assert_eq!(success.steps.last().unwrap().text, "dirty = false");
    assert_eq!(walk(&["no"]).stop.text, "Ok(())");
    assert!(!walk(&["yes", "residual"]).complete);
    let bad = machine("if dirty { flush().await; dirty=false; } Ok(())");
    let r = compare(&source, &bad);
    assert_eq!(r.status, Status::Refuted);
    assert_eq!(
        r.path
            .iter()
            .map(|s| s.outcome.as_str())
            .collect::<Vec<_>>(),
        ["yes", "next", "ready"]
    );
    assert_eq!(r.before.unwrap().kind, Event::Try);
    assert_eq!(r.after.unwrap().kind, Event::Write);
}

#[test]
fn compares_outcomes_not_layout_or_state_numbers() {
    let a = machine("if ok {} else { fail()?; } Ok(())");
    let b = machine("if ok { Ok(()) } else { fail()?; Ok(()) }");
    assert_ne!(a.states.len(), b.states.len());
    assert_eq!(compare(&a, &b).status, Status::Proved);
    let mut conditional = machine("if ok { return Ok(()); } fail()?; Ok(())");
    let s = &mut conditional.states[0];
    let (yes, no) = (s.next["yes"], s.next["no"]);
    s.next.insert("no".into(), yes);
    s.next.insert("yes".into(), no);
    assert_eq!(compare(&a, &conditional).status, Status::Refuted);
    let error = machine("if ok { Ok(()) } else { fail()?; Err(other) }");
    let report = compare(&b, &error);
    assert_eq!(report.path[0].outcome, "no");
    assert_eq!(report.path.last().unwrap().outcome, "continue");
}

#[test]
fn unknown_paths_do_not_erase_known_differences_or_authorize_a_match() {
    let a = machine("if ok { a(); } else { hidden!(); } Ok(())");
    let b = machine("if ok { b(); } else { hidden!(); } Ok(())");
    assert_eq!(compare(&a, &a).status, Status::Open);
    let report = compare(&a, &b);
    assert_eq!(report.status, Status::Refuted);
    assert_eq!(report.path[0].outcome, "yes");
    for body in [
        "f(|| if x { a(); }); Ok(())",
        "consume(async { f().await? }).await?; Ok(())",
        "#[cfg(test)] do_it(); Ok(())",
        "unsafe { a() }; Ok(())",
        "match n { a if f() => g(), _=> h() }; Ok(())",
    ] {
        let m = machine(body);
        assert_eq!(compare(&m, &m).status, Status::Open, "{body}");
    }
    assert!(trace::extract("impl A{fn f(){}} impl B{fn f(){}}", "f").is_err());
    assert!(trace::extract("impl A{fn f(){}} impl A{fn f(){}}", "A::f").is_err());
    let mut invalid = machine("Ok(())");
    invalid.states[0].next.insert("next".into(), 99);
    assert!(invalid.follow(&[]).is_err());
    let x = machine("Ok(())");
    assert_eq!(
        trace::compare(&x, &x, Some(Instant::now())).status,
        Status::Open
    );
}

#[test]
fn cycles_and_joined_branches_are_checked_once_per_pair() {
    let body = format!(
        "for item in items {{ {} }} Ok(())",
        (0..80)
            .map(|i| format!("if cond{i} {{ a().await?; }} else {{ b(); }}"))
            .collect::<String>()
    );
    let m = machine(&body);
    let r = compare(&m, &m);
    assert_eq!(r.status, Status::Proved);
    assert_eq!(r.explored, m.states.len());
    let other = machine(&body.replace("cond79 { a()", "cond79 { changed()"));
    let r = compare(&m, &other);
    assert_eq!(r.status, Status::Refuted);
    assert_eq!(r.path[1].outcome, "item");
    let guard = machine("if gate && read()? { write(); } Ok(())");
    let skip = guard.follow(&["no".into()]).unwrap();
    assert!(skip.complete);
    assert_eq!(skip.steps.len(), 1);
}

#[test]
fn an_independent_spec_can_be_checked_without_importing_the_code() {
    let contract: Machine = serde_json::from_str(
        r#"{"states":[
      {"kind":"action","text":"save()","next":{"next":1}},
      {"kind":"await","text":"await","next":{"pending":1,"ready":2}},
      {"kind":"try","text":"?","next":{"continue":3,"residual":4}},
      {"kind":"write","text":"dirty = false","next":{"next":5}},
      {"kind":"return","text":"FromResidual"},
      {"kind":"return","text":"Ok(())"}]}"#,
    )
    .unwrap();
    let good = machine("save().await?; dirty=false; Ok(())");
    let bad = machine("dirty=false; save().await?; Ok(())");
    assert_eq!(compare(&contract, &good).status, Status::Proved);
    let difference = compare(&contract, &bad);
    assert_eq!(difference.status, Status::Refuted);
    assert_eq!(difference.after.unwrap().kind, Event::Write);
}

#[test]
fn attribute_scope_and_rewriting_are_separate() {
    let plain = "pub fn f(){ save(); }";
    let extract = |s| trace::extract(s, "f").unwrap();
    let wrapped = extract("#![macro_use] pub fn f(){ save(); }");
    assert_eq!(compare(&wrapped, &extract(plain)).status, Status::Proved);
    let guarded = extract(
        "#![cfg_attr(not(test), no_std)] #[cfg_attr(feature=\"u\",cfg_attr(test,allow(dead_code)))] pub fn f(){ save(); }",
    );
    assert_eq!(compare(&guarded, &guarded).status, Status::Proved);
    assert_eq!(compare(&guarded, &wrapped).status, Status::Open);
    for s in [
        "#![macro_use] pub fn f(){ save!(); }",
        "#[cfg_attr(feature=\"u\",cfg_attr(test,replace_body))] pub fn f(){ save(); }",
        "#[tokio::test] async fn f(){ save(); }",
    ] {
        let m = extract(s);
        assert_eq!(compare(&m, &m).status, Status::Open);
    }
}

#[test]
fn a_residual_inside_an_argument_skips_later_arguments_and_the_call() {
    let m = machine("consume(f().await?); Ok(())");
    assert_eq!(compare(&m, &m).status, Status::Proved);
    let m = machine("get().await?.call::<u32>(first(), f().await?, last()); Ok(())");
    let walk = |choices: &[&str]| {
        m.follow(&choices.iter().map(|s| s.to_string()).collect::<Vec<_>>())
            .unwrap()
    };
    let failed = walk(&["ready", "continue", "pending", "ready", "residual"]);
    assert_eq!(failed.stop.text, "FromResidual");
    let actions = |w: &trace::Walk| {
        w.steps
            .iter()
            .filter(|s| s.kind == Event::Action)
            .map(|s| s.text.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(actions(&failed), ["get()", "first()", "f()"]);
    let success = walk(&["ready", "continue", "ready", "continue"]);
    let steps = actions(&success);
    assert_eq!(steps[..4], ["get()", "first()", "f()", "last()"]);
    assert!(steps[4].contains("call") && steps[4].contains("u32"));
    let early = walk(&["ready", "residual"]);
    assert_eq!(actions(&early), ["get()"]);
    let changed = machine("get().await?.call::<i32>(first(), f().await?, last()); Ok(())");
    assert_eq!(compare(&m, &changed).status, Status::Refuted);
    let deferred = machine("consume(f().await?, || work()); Ok(())");
    assert_eq!(compare(&deferred, &deferred).status, Status::Open);
    let exit = deferred
        .follow(&["ready".into(), "residual".into()])
        .unwrap();
    assert!(exit.complete);
    assert_eq!(exit.stop.text, "FromResidual");
}
