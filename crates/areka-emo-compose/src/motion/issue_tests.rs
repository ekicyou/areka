use areka_emo_atlas::SetId;
use dola::{TimeSpan, runtime::KeyframeRejection};

use super::*;
use crate::keyframe::{Axes, ElementKey, KeyframeTarget, read_target};

const KINDS: [TargetKind; 4] = [
    TargetKind::Element,
    TargetKind::Animation,
    TargetKind::PlacedSurface,
    TargetKind::ShownSurface,
];

#[test]
fn every_cell_of_the_table_is_fixed() {
    use Acceptance::{NotYet, Unsupported as No, Yes};
    use Axes::{Both, X, Y};
    use KeyframeTarget as T;
    // 列は KINDS の順。
    let table = [
        (T::Translate(Both), [Yes, Yes, Yes, Yes]),
        (T::Translate(X), [Yes, Yes, Yes, Yes]),
        (T::Translate(Y), [Yes, Yes, Yes, Yes]),
        (T::Scaling(Both), [Yes, Yes, Yes, Yes]),
        (T::Scaling(X), [Yes, Yes, Yes, Yes]),
        (T::Scaling(Y), [Yes, Yes, Yes, Yes]),
        (T::Alpha, [Yes, Yes, Yes, Yes]),
        (T::Rotate, [Yes, Yes, Yes, No]),
        (T::Skew(Both), [Yes, Yes, Yes, No]),
        (T::Skew(X), [Yes, Yes, Yes, No]),
        (T::Skew(Y), [Yes, Yes, Yes, No]),
        (T::Clipping, [Yes, Yes, Yes, No]),
        (T::Image, [NotYet, No, NotYet, No]),
    ];
    for (target, expected) in table {
        for (kind, expected) in KINDS.into_iter().zip(expected) {
            assert_eq!(accepts(kind, &target), expected, "{kind:?} {target:?}");
        }
    }
}

fn issue(slot: Slot, fault: MotionFault) -> MotionIssue {
    MotionIssue {
        surface: 5,
        slot,
        keyframe: DefId {
            shell: Some(SetId(0)),
            name: "hop".into(),
        },
        fault,
        lent: None,
    }
}

#[test]
fn each_reason_has_its_own_wording() {
    let lap = TimeSpan::try_from_ticks(505_000).unwrap();
    let cases = [
        (
            MotionFault::Unsupported(KeyframeTarget::Skew(Axes::X)),
            "`skew-x` がこの相手では使えない値な",
        ),
        (
            MotionFault::NotYetUsable(KeyframeTarget::Image),
            "`image` がまだ使えない値（書き方は合っていて、対応していないだけ）な",
        ),
        (
            MotionFault::TooShortLap { lap },
            "終わらない動きなのに 1 回が 50.5ms で、100ms より短い",
        ),
        (
            MotionFault::Rejected("点に有限でない数がある".into()),
            "点に有限でない数があるため再生できない",
        ),
    ];
    for (fault, reason) in cases {
        assert_eq!(
            issue(Slot::Own, fault).message(),
            format!(
                "shell: サーフェス 5 のサーフェス自身の動き `hop` は{reason}ので、この動きを使いません"
            )
        );
    }
}

#[test]
fn the_slot_is_written_as_the_shell_writes_it() {
    let element = |nth| Slot::Element(ElementKey { number: 2, nth });
    for (slot, words) in [
        (element(0), "element2"),
        (element(1), "element2（同じ番号の 2 行目）"),
        (Slot::Animation(10), "animation10"),
    ] {
        let text = issue(slot, MotionFault::Unsupported(KeyframeTarget::Alpha)).message();
        assert!(
            text.starts_with(&format!(
                "shell: サーフェス 5 の{words}の動き `hop` は`alpha` "
            )),
            "{text}"
        );
    }
}

#[test]
fn a_borrowed_surface_is_written_with_the_lenders_folder_and_number() {
    let mut borrowed = issue(Slot::Own, MotionFault::Unsupported(KeyframeTarget::Rotate));
    borrowed.lent = Some(("相手のシェル".into(), 12));
    assert_eq!(
        borrowed.message(),
        "shell: 借りた `相手のシェル` のサーフェス 12 のサーフェス自身の動き `hop` は`rotate` がこの相手では使えない値なので、この動きを使いません"
    );
}

#[test]
fn only_definitions_written_by_a_lender_count_as_lent() {
    for (shell, lent) in [
        (None, false),
        (Some(SetId(0)), false),
        (Some(SetId(1)), true),
    ] {
        let id = DefId {
            shell,
            name: "hop".into(),
        };
        assert_eq!(id.is_lent(), lent, "{shell:?}");
    }
}

#[test]
fn every_value_name_is_the_one_the_shell_writes() {
    for name in [
        "translate",
        "translate-x",
        "translate-y",
        "scaling",
        "scaling-x",
        "scaling-y",
        "alpha",
        "rotate",
        "skew",
        "skew-x",
        "skew-y",
        "clipping",
        "image",
    ] {
        let (target, _) = read_target(&[name]).unwrap();
        assert_eq!(spelling(&target), name);
    }
}

#[test]
fn every_rejection_is_worded_in_plain_japanese() {
    use KeyframeRejection as R;
    let lap = TimeSpan::ZERO;
    for (rejection, expected) in [
        (R::MissingEdgePoint, "最初か最後の点が無い"),
        (R::OffsetOutOfRange, "点の割合が 0% から 100% の外にある"),
        (R::NotFinite, "点に有限でない数がある"),
        (
            R::IterationDelayInverted,
            "繰り返しの間の最小が最大より大きい",
        ),
        (R::RangeInverted, "値の下限が上限より大きい"),
        (R::MixedValueKinds, "点の値の種類が揃っていない"),
        (
            R::NotNumericVariable,
            "数を入れられない変数が相手になっている",
        ),
        (R::NotDiscreteVariable, "値の型が変数の型と合わない"),
        (R::TimeOutOfRange, "始まりか 1 回の時間が扱える範囲を越える"),
        (
            R::TooShortInfiniteLap { lap },
            "終わらない動きの 1 回が短すぎる",
        ),
        (
            R::NeverInterrupt { group_id: 1 },
            "割り込めない変化が再生中である",
        ),
    ] {
        assert_eq!(rejection_reason(rejection), expected);
    }
}
