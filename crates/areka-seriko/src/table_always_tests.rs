//! 表が `always` を採る檻。
//!
//! 入力は `surfaces.txt` の本文そのもの（解析を経る実経路）で組む。

use areka_emo_compose::{EmoWorld, PartKey};
use dola::TimeSpan;
use dola::time::testing::ms;

use super::{AnimationTable, LapLength, LoopTrigger};
use crate::test_support::{table_and_logs, warns};

use crate::test_support::ANIMATED_PLAYBACK_SHELL as FIXTURE;

/// 間隔の語 1 つだけを差し替えた面 0（待ち 0・50・30）。
fn surface0_with(interval: &str) -> String {
    format!(
        "surface0\n{{\nanimation3.interval,{interval}\n\
         animation3.pattern1,overlay,11,50,0,0\n\
         animation3.pattern0,overlay,10,0,0,0\n\
         animation3.pattern2,overlay,-1,30,0,0\n}}\n"
    )
}

/// `always` の単独（小文字の完全一致）だけを、回数なし・周期＝待ちの合計で採る。コマは pattern の
/// 番号の昇順・サーフェスを指す（絵は指さない）。
#[test]
fn exact_always_is_adopted_with_period_and_no_laps() {
    let (table, logs) = table_and_logs(&surface0_with("always"));
    let anims = table.animations(0);
    assert_eq!(anims.len(), 1, "{logs:?}");
    assert_eq!(anims[0].id, 3);
    assert_eq!(
        anims[0].trigger,
        LoopTrigger::Always {
            lap: LapLength::Fixed(ms(80)),
            laps: None
        }
    );
    let frames: Vec<(i64, TimeSpan, Option<u32>)> = anims[0]
        .frames
        .iter()
        .map(|f| (f.surface_id, f.wait.min(), f.picture))
        .collect();
    assert_eq!(
        frames,
        vec![(10, ms(0), None), (11, ms(50), None), (-1, ms(30), None)]
    );
    assert!(
        warns(&logs).is_empty(),
        "採ったときは warn! を出さない: {logs:?}"
    );
    assert_eq!(table.part_animations(PartKey::Surface(0)), anims);
}

/// 大文字・ほかの語は採らず、元の綴りつきの `debug!` を残す。
/// `never` は呼ばれるだけとして採る（`table_calls_tests.rs`）。
#[test]
fn other_words_keep_the_debug_arm() {
    for word in ["Always", "yen-e"] {
        let (table, logs) = table_and_logs(&surface0_with(word));
        assert!(table.animations(0).is_empty(), "{word}: {logs:?}");
        assert!(!table.is_continuous(), "{word}");
        assert!(
            logs.iter()
                .any(|l| l.contains("level=DEBUG") && l.contains(&format!("vocab=\"{word}\""))),
            "{word} は元の綴りつきで debug! に残る: {logs:?}"
        );
        assert!(warns(&logs).is_empty(), "{word}: {logs:?}");
    }
}

/// 待ち時間の合計が 0 の `always` は採らず、サーフェスの番号・animation の番号・理由を `warn!` で
/// ちょうど 1 回出す。
#[test]
fn zero_total_always_is_not_adopted_and_warns_once() {
    let text = "surface7\n{\nanimation2.interval,always\n\
                animation2.pattern0,overlay,30,0,0,0\n\
                animation2.pattern1,overlay,31,0,0,0\n}\n";
    let (table, logs) = table_and_logs(text);
    assert!(table.animations(7).is_empty());
    assert!(!table.is_continuous());
    let w = warns(&logs);
    assert_eq!(w.len(), 1, "warn! はちょうど 1 回: {logs:?}");
    assert!(
        w[0].contains("surface_id=7") && w[0].contains("animation_id=2"),
        "サーフェスの番号と animation の番号が載る: {}",
        w[0]
    );
    assert!(w[0].contains("待ち時間の合計が 0"), "理由が載る: {}", w[0]);
}

/// コマが空の `always` は空の検査（`warn!`）に落ち、合計 0 の `warn!` は重ねない。
#[test]
fn empty_always_falls_to_the_empty_warn() {
    let (table, logs) = table_and_logs("surface7\n{\nanimation2.interval,always\n}\n");
    assert!(table.is_empty());
    let w = warns(&logs);
    assert_eq!(w.len(), 1, "{logs:?}");
    assert!(w[0].contains("コマ列が空のアニメは非採録"), "{}", w[0]);
}

/// 門 `is_continuous()`: 一番上の `random` だけの表は偽、`always` を 1 本採れば真。
#[test]
fn random_only_is_not_continuous_always_is() {
    let (random_only, _) = table_and_logs(&surface0_with("random,2"));
    assert!(!random_only.has_animated_parts());
    assert!(!random_only.is_continuous());

    let (always, _) = table_and_logs(&surface0_with("always"));
    assert!(!always.has_animated_parts(), "部品は無い");
    assert!(always.is_continuous(), "always を採ったので真");
}

/// 完了の姿: 検体の表に手書きの `always`（0・20）と、着せ替えが要る印の付いた `bind+always`（11）が載り、
/// 合計 0（10）は載らない。
/// 記録は表を作るときだけ、合計 0 の 1 件が 1 回。
#[test]
fn fixture_table_carries_hand_written_always() {
    let (table, logs) = table_and_logs(FIXTURE);
    let always_of = |s: u32| -> Vec<(u32, LoopTrigger, Vec<i64>)> {
        table
            .animations(s)
            .iter()
            .map(|a| {
                (
                    a.id,
                    a.trigger,
                    a.frames.iter().map(|f| f.surface_id).collect(),
                )
            })
            .collect()
    };
    let endless = |total| LoopTrigger::Always {
        lap: LapLength::Fixed(ms(total)),
        laps: None,
    };
    assert_eq!(always_of(0), vec![(0, endless(200), vec![30, 31])]);
    assert_eq!(always_of(20), vec![(0, endless(100), vec![30, 31])]);
    assert!(always_of(10).is_empty(), "合計 0 は採らない");
    assert_eq!(always_of(11), vec![(0, endless(200), vec![30, 31])]);
    let bound = |s: u32| table.animations(s)[0].needs_bind;
    assert!(bound(11) && !bound(0) && !bound(20));
    assert!(table.is_continuous());

    let w = warns(&logs);
    assert_eq!(w.len(), 1, "原因は合計 0 の 1 件だけ: {logs:?}");
    assert!(w[0].contains("surface_id=10") && w[0].contains("animation_id=0"));
}

/// 実物の emo2 の表: `always` を持たず、門 `is_continuous()` は `has_animated_parts`
/// （2110／2210 が自分のアニメーションを持つので真）と同じ値。
#[test]
fn emo2_table_is_continuous_through_animated_parts() {
    let path = crate::sample_test_support::emo2_root()
        .join("shell")
        .join("master")
        .join("surfaces.txt");
    let content = std::fs::read_to_string(&path).expect("emo2 surfaces.txt を読める");
    let world = EmoWorld::build(&areka_parsers::shell::parse(&content));
    let table = AnimationTable::from_world(&world);

    assert!(
        table.has_animated_parts(),
        "2110／2210 が自分のアニメーションを持つ"
    );
    assert_eq!(table.is_continuous(), table.has_animated_parts());
    for id in world.surface_ids() {
        assert!(
            table
                .animations(id)
                .iter()
                .all(|a| !matches!(a.trigger, LoopTrigger::Always { .. })),
            "emo2 の面 {id} に always は無い"
        );
    }
}

/// 範囲を持つ `always` は周ごとに選ぶ周で採る。最小の合計が 0 でも最大の合計が 0 より長ければ採る。
#[test]
fn ranged_always_is_adopted_as_paced_when_longest_lap_is_positive() {
    let text = "surface0\n{\n\
        animation3.interval,always\n\
        animation3.pattern0,overlay,10,0-50,0,0\n\
        animation3.pattern1,overlay,11,0,0,0\n}\n";
    let (table, logs) = table_and_logs(text);
    let anims = table.animations(0);
    assert_eq!(anims.len(), 1, "{logs:?}");
    assert_eq!(
        anims[0].trigger,
        LoopTrigger::Always {
            lap: LapLength::Paced,
            laps: None
        }
    );
    assert!(anims[0].has_range());
    assert!(warns(&logs).is_empty(), "{logs:?}");
}
