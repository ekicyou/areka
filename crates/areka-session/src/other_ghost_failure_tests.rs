use super::*;

fn f(reason: FailureReason, name: &str) -> Failure {
    Failure {
        reason,
        name: name.to_owned(),
    }
}

#[test]
fn reason_of_covers_six_cases() {
    use OtherGhostOutcome::*;
    assert_eq!(reason_of(Ok(Delivered)), None);
    assert_eq!(
        reason_of(Ok(Declined { status: 204 })),
        Some(FailureReason::Status(204))
    );
    assert_eq!(reason_of(Ok(NotAccepted)), Some(FailureReason::NotFound));
    assert_eq!(reason_of(Ok(Failed)), Some(FailureReason::NotFound));
    assert_eq!(
        reason_of(Err(ReplyError::Dropped)),
        Some(FailureReason::NotFound)
    );
    assert_eq!(
        reason_of(Err(ReplyError::Timeout)),
        Some(FailureReason::NotFound)
    );
}

#[test]
fn wire_text() {
    assert_eq!(FailureReason::NotFound.wire(), "notfound");
    assert_eq!(FailureReason::Status(500).wire(), "500");
}

#[test]
fn missing_204_and_delivered_build_one_reference_list() {
    use OtherGhostOutcome::*;
    let refs: Vec<Arc<str>> = vec![Arc::from("r0")];
    let outcomes = [
        (Err(ReplyError::Dropped), "A"),
        (Ok(Declined { status: 204 }), "B"),
        (Ok(Delivered), "C"),
    ];
    let failures: Vec<Failure> = outcomes
        .into_iter()
        .filter_map(|(outcome, name)| reason_of(outcome).map(|reason| f(reason, name)))
        .collect();
    assert_eq!(failures.len(), 2);
    assert_eq!(
        failure_references("OnX", &refs, &failures),
        vec!["notfound\u{1}204", "A\u{1}B", "OnX", "r0"]
    );
}

#[test]
fn keeps_written_order() {
    let failures = [
        f(FailureReason::Status(500), "z"),
        f(FailureReason::NotFound, "a"),
        f(FailureReason::Status(400), "m"),
    ];
    let r = failure_references("OnX", &[], &failures);
    assert_eq!(r[0], "500\u{1}notfound\u{1}400");
    assert_eq!(r[1], "z\u{1}a\u{1}m");
    assert_eq!(r.len(), 3);
}

#[test]
fn does_not_truncate_long_references() {
    let long: Arc<str> = Arc::from("x".repeat(100_000));
    let refs = vec![long.clone(); 20];
    let r = failure_references("OnX", &refs, &[f(FailureReason::NotFound, "A")]);
    assert_eq!(r.len(), 23);
    assert!(r[3..].iter().all(|s| s.len() == 100_000));
}
