use super::tests::{HEAD, motion, on, read, unreadable};
use super::*;

use KeyframeFault as F;

#[test]
fn missing_target_makes_the_definition_unusable() {
    let (body, faults) = read(&["time,1s", "frame,0%,nonsense"]);
    assert_eq!(body, BraceBody::Unusable(UnusableReason::NoTarget));
    assert_eq!(faults, [on(HEAD, F::Unusable(UnusableReason::NoTarget))]);
}

#[test]
fn unknown_target_makes_the_definition_unusable() {
    for target in ["target,opacity", "target", "target,"] {
        let (body, faults) = read(&[target, "time,1s", "frame,0%,nonsense"]);
        let reason = UnusableReason::UnknownTarget;
        assert_eq!(body, BraceBody::Unusable(reason), "{target}");
        assert_eq!(faults, [on(HEAD, F::Unusable(reason))], "{target}");
    }
}

#[test]
fn other_lines_of_an_unusable_definition_are_still_checked() {
    let (body, faults) = read(&[
        "target,opacity",
        "composition,add",
        "rate,0",
        "tiem,1s",
        "offset-path,ray(45deg)",
        "easing,nonsense",
    ]);
    let reason = UnusableReason::UnknownTarget;
    assert_eq!(body, BraceBody::Unusable(reason));
    assert_eq!(
        faults,
        [
            on("tiem,1s", F::UnknownLine),
            on(HEAD, F::Unusable(reason)),
            on("offset-path,ray(45deg)", F::UnknownLine),
            on(HEAD, F::TimeMissing),
            unreadable("rate,0", "100%"),
            unreadable("easing,nonsense", "ease"),
        ]
    );
}

#[test]
fn no_usable_point_makes_the_definition_unusable() {
    let reason = UnusableReason::NoPoints;
    let unusable = on(HEAD, F::Unusable(reason));
    for (points, mut faults) in [
        (&[][..], vec![]),
        (&["50%,-10"], vec![on("50%,-10", F::PointWithoutHead)]),
        (
            &["frame,50,1", "frame,0%,2"],
            vec![
                on("frame,50,1", F::PointUnreadable),
                on("frame,0%,2", F::PointUnreadable),
            ],
        ),
    ] {
        faults.push(unusable.clone());
        faults.push(on("option,shared", F::SharedNotInfinite));
        let rows = [&["target,alpha", "time,1s", "option,shared"], points].concat();
        assert_eq!(read(&rows), (BraceBody::Unusable(reason), faults));
    }
}

#[test]
fn not_yet_usable_target_is_recorded_once() {
    for target in ["target,offset-distance", "target,offset-distance-rotate"] {
        let (body, faults) = read(&[
            "offset-path,ray(45deg)",
            "offset-path,ray(90deg)",
            target,
            "rate,0",
            "composition,add",
            "frame,0%,nonsense",
        ]);
        let reason = UnusableReason::NotYetUsable;
        assert_eq!(body, BraceBody::Unusable(reason), "{target}");
        assert_eq!(faults, [on(HEAD, F::Unusable(reason))], "{target}");
    }
}

#[test]
fn last_of_repeated_lines_wins() {
    for (first, last) in [
        ("target,image", "target,alpha"),
        ("composition,add", "composition,replace"),
        ("time,1s", "TIME,2s"),
        ("rate,0", "rate,2"),
        ("delay,1s", "delay,2s"),
        ("iteration-count,2", "iteration-count,infinite"),
        ("iteration-delay,1s", "iteration-delay,2s"),
        ("fill-mode,both,1", "fill-mode,forwards"),
        ("easing,nonsense", "easing,linear"),
    ] {
        let mut rows = vec!["frame,0%,0", last];
        for base in ["target,alpha", "time,1s"] {
            if !last.to_ascii_lowercase().starts_with(&base[..5]) {
                rows.push(base);
            }
        }
        let (expected, faults) = motion(&rows);
        assert_eq!(faults, [], "{last}");
        rows.insert(0, first);
        assert_eq!(
            motion(&rows),
            (expected, vec![on(first, F::RepeatedLine)]),
            "{first}"
        );
    }
}

#[test]
fn repeated_option_lines_are_recorded_but_repeated_points_are_not() {
    let (def, faults) = motion(&[
        "target,alpha",
        "time,1s",
        "iteration-count,infinite",
        "option,shared",
        "frame,0%,0",
        "Option,shared",
        "frame,100%,1",
    ]);
    assert!(def.shared);
    assert_eq!(faults, [on("option,shared", F::RepeatedLine)]);
}

#[test]
fn unreadable_last_line_does_not_revive_the_earlier_one() {
    let (def, faults) = motion(&["target,alpha", "time,1s", "time,abc", "frame,0%,0"]);
    assert_eq!(def.time, TimeSpan::ZERO);
    assert_eq!(
        faults,
        [on("time,1s", F::RepeatedLine), unreadable("time,abc", "0")]
    );
}

#[test]
fn extra_fields_are_ignored_with_one_record_per_line() {
    let rows = [
        "target,alpha",
        "time,1s",
        "rate,2",
        "delay,1s",
        "iteration-count,2",
        "iteration-delay,1s",
        "fill-mode,both",
        "composition,replace",
        "frame,0%,0",
    ];
    let (expected, _) = motion(&rows);
    for at in 0..rows.len() - 1 {
        for extra in [" , 1,x", ","] {
            let row = format!("{}{extra}", rows[at]);
            let mut rows = rows;
            rows[at] = &row;
            assert_eq!(
                motion(&rows),
                (expected.clone(), vec![on(&row, F::ExtraFields)]),
                "{row}"
            );
        }
    }
}
