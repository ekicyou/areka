use std::num::NonZeroU32;

use areka_emo_compose::{FilmId, PartKey};
use dola::TimeSpan;

use super::*;
use crate::table::LapLength;
use crate::test_support::{capture_logs, scope};

fn talk() -> LoopTrigger {
    LoopTrigger::Talk {
        every: NonZeroU32::new(2).unwrap(),
    }
}

fn always() -> LoopTrigger {
    LoopTrigger::Always {
        lap: LapLength::Fixed(TimeSpan::from_millis(100)),
        laps: None,
    }
}

fn lottery() -> LoopTrigger {
    LoopTrigger::Random { k: 2 }
}

fn one(lines: Vec<String>) -> String {
    assert_eq!(lines.len(), 1, "{lines:#?}");
    lines.into_iter().next().unwrap()
}

fn assert_line(line: &str, level: &str, text: &str, fields: &[&str]) {
    assert!(line.starts_with(&format!("level={level} ")), "{line}");
    assert!(line.contains(&format!("message={text} ")), "{line}");
    for f in fields {
        assert!(line.contains(f), "{f} in {line}");
    }
}

const TOP: [&str; 3] = ["scope=\"0\"", "slot=Shell", "animation_id=7"];
const PART: [&str; 4] = [
    "scope=\"0\"",
    "slot=Balloon",
    "part=film:3",
    "animation_id=7",
];

fn top(cause: StopCause, trigger: Option<&LoopTrigger>) -> String {
    one(capture_logs(|| {
        log_top_stop(cause, &scope(), Slot::Shell, 7, trigger)
    }))
}

fn part(cause: StopCause, trigger: &LoopTrigger) -> String {
    one(capture_logs(|| {
        log_part_stop(
            cause,
            &scope(),
            Slot::Balloon,
            PartKey::Film(FilmId(3)),
            7,
            trigger,
        )
    }))
}

#[test]
fn top_texts_and_fields() {
    let cases = [
        (
            StopCause::SurfaceChanged,
            "seriko: loop 停止（面の切り替えで捨てた）",
        ),
        (StopCause::Hidden, "seriko: loop 停止（面を隠して捨てた）"),
        (
            StopCause::StageFace,
            "seriko: loop 停止（窓の知らせで面が替わって捨てた）",
        ),
        (
            StopCause::TableReplaced,
            "seriko: loop 停止（表の差し替えで捨てた）",
        ),
        (
            StopCause::NotInTable,
            "seriko: loop 停止（表に無い animation の再生を外した）",
        ),
    ];
    for (cause, text) in cases {
        assert_line(&top(cause, Some(&lottery())), "INFO", text, &TOP);
    }
}

#[test]
fn top_level_by_trigger() {
    let cases = [
        (
            StopCause::SurfaceChanged,
            "seriko: loop 停止（面の切り替えで捨てた）",
        ),
        (StopCause::Hidden, "seriko: loop 停止（面を隠して捨てた）"),
        (
            StopCause::StageFace,
            "seriko: loop 停止（窓の知らせで面が替わって捨てた）",
        ),
        (
            StopCause::TableReplaced,
            "seriko: loop 停止（表の差し替えで捨てた）",
        ),
    ];
    for (cause, text) in cases {
        assert_line(&top(cause, Some(&talk())), "DEBUG", text, &TOP);
        assert_line(&top(cause, Some(&always())), "DEBUG", text, &TOP);
        assert_line(&top(cause, Some(&LoopTrigger::Runonce)), "INFO", text, &TOP);
        assert_line(&top(cause, None), "INFO", text, &TOP);
    }
}

#[test]
fn top_not_in_table_is_info_even_for_talk() {
    let text = "seriko: loop 停止（表に無い animation の再生を外した）";
    assert_line(
        &top(StopCause::NotInTable, Some(&talk())),
        "INFO",
        text,
        &TOP,
    );
    assert_line(
        &top(StopCause::NotInTable, Some(&always())),
        "INFO",
        text,
        &TOP,
    );
}

#[test]
fn part_texts_and_fields() {
    let cases = [
        (
            StopCause::TableReplaced,
            "seriko: part 停止（表の差し替えで捨てた）",
        ),
        (
            StopCause::Unseen,
            "seriko: part 停止（見えなくなって捨てた）",
        ),
        (StopCause::Hidden, "seriko: part 停止（面を隠して捨てた）"),
        (
            StopCause::SurfaceChanged,
            "seriko: part 停止（面の切り替えで捨てた）",
        ),
        (
            StopCause::StageFace,
            "seriko: part 停止（窓の知らせで面が替わって捨てた）",
        ),
        (
            StopCause::NotInTable,
            "seriko: part 停止（表に無い animation の再生を外した）",
        ),
    ];
    for (cause, text) in cases {
        assert_line(&part(cause, &lottery()), "INFO", text, &PART);
    }
}

#[test]
fn part_surface_and_stage_face_level_by_trigger() {
    let cases = [
        (
            StopCause::SurfaceChanged,
            "seriko: part 停止（面の切り替えで捨てた）",
        ),
        (
            StopCause::StageFace,
            "seriko: part 停止（窓の知らせで面が替わって捨てた）",
        ),
    ];
    for (cause, text) in cases {
        assert_line(&part(cause, &talk()), "DEBUG", text, &PART);
        assert_line(&part(cause, &always()), "DEBUG", text, &PART);
        assert_line(&part(cause, &LoopTrigger::Runonce), "INFO", text, &PART);
    }
}

#[test]
fn part_not_in_table_is_info_even_for_talk() {
    let text = "seriko: part 停止（表に無い animation の再生を外した）";
    assert_line(&part(StopCause::NotInTable, &talk()), "INFO", text, &PART);
    assert_line(&part(StopCause::NotInTable, &always()), "INFO", text, &PART);
}

#[test]
fn part_level_by_trigger() {
    let replaced = "seriko: part 停止（表の差し替えで捨てた）";
    assert_line(
        &part(StopCause::TableReplaced, &talk()),
        "DEBUG",
        replaced,
        &PART,
    );
    assert_line(
        &part(StopCause::TableReplaced, &always()),
        "DEBUG",
        replaced,
        &PART,
    );
    assert_line(
        &part(StopCause::TableReplaced, &LoopTrigger::Runonce),
        "INFO",
        replaced,
        &PART,
    );
    let unseen = "seriko: part 停止（見えなくなって捨てた）";
    assert_line(&part(StopCause::Unseen, &talk()), "DEBUG", unseen, &PART);
    assert_line(&part(StopCause::Unseen, &always()), "INFO", unseen, &PART);
    let hidden = "seriko: part 停止（面を隠して捨てた）";
    assert_line(&part(StopCause::Hidden, &talk()), "DEBUG", hidden, &PART);
    assert_line(&part(StopCause::Hidden, &always()), "INFO", hidden, &PART);
}

#[test]
fn part_unshown_text_fields_and_level() {
    let text = "seriko: part 鳴らした再生を絵に出さずに捨てた";
    let unshown = |trigger: &LoopTrigger| {
        one(capture_logs(|| {
            log_part_unshown(
                &scope(),
                Slot::Balloon,
                PartKey::Film(FilmId(3)),
                7,
                trigger,
            )
        }))
    };
    assert_line(&unshown(&talk()), "DEBUG", text, &PART);
    assert_line(&unshown(&always()), "INFO", text, &PART);
    assert_line(&unshown(&lottery()), "INFO", text, &PART);
}

#[test]
fn part_label_forms() {
    let label = |key: PartKey| {
        one(capture_logs(|| {
            log_part_unshown(&scope(), Slot::Shell, key, 1, &lottery())
        }))
    };
    assert!(label(PartKey::Surface(5)).contains("part=5 "));
}
