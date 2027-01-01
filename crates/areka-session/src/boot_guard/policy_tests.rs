use super::*;

const SKIP: Plan = Plan::Skip;
const BOOT: Plan = Plan::TakeOrBoot;
const ASK: Plan = Plan::TakeOrAsk {
    boot_when_unanswered: false,
};
const ASK_THEN_BOOT: Plan = Plan::TakeOrAsk {
    boot_when_unanswered: true,
};

#[test]
fn plan_for_every_combination() {
    // (readonly, bootunlock, standalone, 頼みの有無, 扱い)
    let table = [
        (false, false, false, false, ASK),
        (false, false, false, true, ASK),
        (false, false, true, false, BOOT),
        (false, false, true, true, BOOT),
        (false, true, false, false, BOOT),
        (false, true, false, true, ASK_THEN_BOOT),
        (false, true, true, false, BOOT),
        (false, true, true, true, BOOT),
        (true, false, false, false, SKIP),
        (true, false, false, true, SKIP),
        (true, false, true, false, SKIP),
        (true, false, true, true, SKIP),
        (true, true, false, false, SKIP),
        (true, true, false, true, SKIP),
        (true, true, true, false, SKIP),
        (true, true, true, true, SKIP),
    ];
    for (readonly, boot_unlock, standalone, has_payload, expected) in table {
        let words = GuardWords {
            boot_unlock,
            standalone,
        };
        assert_eq!(
            plan_for(readonly, words, has_payload),
            expected,
            "readonly={readonly} {words:?} has_payload={has_payload}"
        );
    }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn deadline_without_any_answer_is_ten_seconds() {
    let start = Instant::now();
    assert_eq!(Patience::new(start).deadline(), start + secs(10));
}

#[test]
fn deadline_is_capped_at_forty_seconds_while_closing_continues() {
    let start = Instant::now();
    let mut patience = Patience::new(start);
    for n in 0..=39 {
        patience.heard_closing(start + secs(n));
    }
    assert_eq!(patience.deadline(), start + secs(40));
}

#[test]
fn deadline_is_ten_seconds_after_the_last_closing_answer() {
    let start = Instant::now();
    let mut patience = Patience::new(start);
    patience.heard_closing(start + secs(5));
    assert_eq!(patience.deadline(), start + secs(15));
}

#[test]
fn deadline_for_a_late_closing_answer_stays_at_forty_seconds() {
    let start = Instant::now();
    let mut patience = Patience::new(start);
    patience.heard_closing(start + secs(35));
    assert_eq!(patience.deadline(), start + secs(40));
}
