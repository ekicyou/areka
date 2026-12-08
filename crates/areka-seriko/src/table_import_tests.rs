//! 再生表で `import` の行を取り込んだ絵のコマの列へ広げる檻。
//!
//! seriko はアトラスに依存しないので、取り込んだ絵の表は欄 2 のパスから絵のコマの列を引く答えを手で組み、
//! [`EmoWorld::bind_imports_with`]（`bind_atlas` の取り込んだ絵の段と同じ規則）で解く。

use areka_emo_compose::import::ImportRest;
use areka_emo_compose::{EmoWorld, FirstFrameReason, ImportFrame, ImportKey, ImportSheet, PartKey};
use dola::TimeSpan;
use dola::time::testing::ms;
use log_capture_kit::{LineFormat, capture_lines};

use crate::test_support::at_rest::always_visible;
use crate::test_support::{count, picture_frame, warns};
use crate::timeline::AlwaysView;
use crate::{AnimationTable, FrameAct, LapLength, LoopFrame, LoopTrigger};

/// 動く絵（コマの絵 10・11・待ち 100・200）。
const ANIM: u32 = 10;
/// 1 枚だけの絵。
const STILL: u32 = 20;
/// 待ち 0 を含む動く絵（コマの絵 30・31・32・待ち 0・100・0）。
const ZERO: u32 = 30;

fn sheet_of(path: &str) -> Option<ImportSheet> {
    let (parent, delays_ms): (u32, &[u32]) = match path {
        "anim.png" => (ANIM, &[100, 200]),
        "still.png" => (STILL, &[0]),
        "zero.png" => (ZERO, &[0, 100, 0]),
        "gif.gif" | "broken.png" => (STILL, &[0]),
        _ => return None,
    };
    Some(ImportSheet {
        path: path.to_string(),
        frames: (0..delays_ms.len() as u32).map(|k| parent + k).collect(),
        delays_ms: delays_ms.to_vec(),
        original: (2, 2),
    })
}

/// 面 0 に `animations` の行を置いた世界（`import` の行は解いてある）。
fn world_of(animations: &str) -> EmoWorld {
    let text = format!("surface0\n{{\nelement0,overlay,body.png,0,0\n{animations}}}\n");
    let mut world = EmoWorld::build(&areka_parsers::shell::parse(&text));
    world.bind_imports_with(|path| {
        let reason = match path {
            "gif.gif" => Some(FirstFrameReason::AnimatedGif),
            "broken.png" => Some(FirstFrameReason::BrokenFrames),
            _ => None,
        };
        sheet_of(path).map(|s| (s, reason))
    });
    world
}

fn build(world: &EmoWorld) -> (AnimationTable, Vec<String>) {
    capture_lines(LineFormat::LevelTargetFields, || {
        AnimationTable::from_world(world)
    })
}

fn animation(table: &AnimationTable, id: u32) -> &crate::LoopAnimation {
    table
        .animations(0)
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("animation{id} が表に無い"))
}

fn surface(id: i64, wait: TimeSpan) -> LoopFrame {
    let mut f = crate::test_support::draw_frame(id, wait);
    f.method = areka_emo_compose::ComposeMethod::Overlay;
    f
}

fn always(period: TimeSpan) -> LoopTrigger {
    LoopTrigger::Always {
        lap: LapLength::Fixed(period),
        laps: None,
    }
}

/// 1 枚目は冒頭の待ち、k 枚目は k−1 枚目のコマの待ち、最後のコマの待ちは同じ絵の印のコマが持つ。
#[test]
fn every_frame_after_the_leading_wait_with_a_marker_for_the_last_delay() {
    let world =
        world_of("animation1.interval,random,2\nanimation1.pattern0,import,anim.png,50,3,5\n");
    let (table, _) = build(&world);
    assert_eq!(
        animation(&table, 1).frames,
        vec![
            picture_frame(10, ms(50), 3, 5),
            picture_frame(11, ms(100), 3, 5),
            picture_frame(11, ms(200), 3, 5),
        ]
    );
}

/// 1 枚だけの絵は冒頭の待ちの 1 コマ（最後の待ちが 0 なので印のコマは無い）。
#[test]
fn single_picture_is_one_frame_with_the_leading_wait() {
    let world =
        world_of("animation1.interval,random,2\nanimation1.pattern0,import,still.png,70,1,2\n");
    let (table, _) = build(&world);
    assert_eq!(
        animation(&table, 1).frames,
        vec![picture_frame(20, ms(70), 1, 2)]
    );
}

/// 描かない行は冒頭の待ちを持つ働きのコマ（後の pattern定義の時刻をずらさない）。
#[test]
fn skipped_row_is_an_inert_frame_keeping_the_leading_wait() {
    let world = world_of(
        "animation1.interval,random,2\n\
         animation1.pattern0,import,missing.png,40,1,2\n\
         animation1.pattern1,overlay,5,30,0,0\n",
    );
    let (table, _) = build(&world);
    let frames = &animation(&table, 1).frames;
    assert_eq!(frames.len(), 2, "{frames:?}");
    assert_eq!(frames[0].act, FrameAct::Inert);
    assert_eq!(frames[0].picture, None);
    assert_eq!(frames[0].wait.min(), ms(40));
    assert_eq!(frames[1], surface(5, ms(30)));
}

/// ふつうの pattern定義と `import` は番号の順の 1 本の列になり、ほかの pattern定義は触らない。
#[test]
fn mixed_rows_make_one_sequence_in_pattern_order() {
    let world = world_of(
        "animation1.interval,always\n\
         animation1.pattern2,overlay,6,30,0,0\n\
         animation1.pattern1,import,anim.png,0,3,4\n\
         animation1.pattern0,overlay,5,100,0,0\n",
    );
    let (table, _) = build(&world);
    let a = animation(&table, 1);
    assert_eq!(
        a.frames,
        vec![
            surface(5, ms(100)),
            picture_frame(10, ms(0), 3, 4),
            picture_frame(11, ms(100), 3, 4),
            picture_frame(11, ms(200), 3, 4),
            surface(6, ms(30)),
        ]
    );
    assert_eq!(a.trigger, always(ms(430)));
}

/// 複数の `import` は 1 つずつ番号の順に広がる。
#[test]
fn several_imports_expand_one_after_another() {
    let world = world_of(
        "animation1.interval,random,2\n\
         animation1.pattern0,import,anim.png,10,0,0\n\
         animation1.pattern1,import,still.png,20,7,8\n",
    );
    let (table, _) = build(&world);
    assert_eq!(
        animation(&table, 1).frames,
        vec![
            picture_frame(10, ms(10), 0, 0),
            picture_frame(11, ms(100), 0, 0),
            picture_frame(11, ms(200), 0, 0),
            picture_frame(20, ms(20), 7, 8),
        ]
    );
}

/// `always` の 1 周は冒頭の待ちと全部のコマの待ち（最後のコマの待ちを含む）。
#[test]
fn always_period_is_the_leading_wait_plus_every_frame_delay() {
    let world =
        world_of("animation1.interval,always\nanimation1.pattern0,import,anim.png,50,0,0\n");
    let (table, _) = build(&world);
    assert_eq!(animation(&table, 1).trigger, always(ms(350)));
}

/// 待ち 0 のコマは 0 のまま（置き換えない）。最後のコマの待ちが 0 なら印のコマは無い。
#[test]
fn zero_delays_stay_zero() {
    let world = world_of("animation1.interval,always\nanimation1.pattern0,import,zero.png,0,0,0\n");
    let (table, _) = build(&world);
    let a = animation(&table, 1);
    assert_eq!(
        a.frames,
        vec![
            picture_frame(30, ms(0), 0, 0),
            picture_frame(31, ms(0), 0, 0),
            picture_frame(32, ms(100), 0, 0),
        ]
    );
    assert_eq!(a.trigger, always(ms(100)));
}

/// 冒頭の待ちが 0 の `import` だけの `always` は、広げた後の待ちの合計で採る（落とさない）。
#[test]
fn import_only_always_with_zero_leading_wait_is_adopted() {
    let world = world_of("animation1.interval,always\nanimation1.pattern0,import,anim.png,0,0,0\n");
    let (table, logs) = build(&world);
    assert_eq!(animation(&table, 1).trigger, always(ms(300)));
    assert!(warns(&logs).is_empty(), "{logs:#?}");
}

/// 広げた後も待ちの合計が 0 の `always` は、今と同じ `warn!` を 1 回出して採らない。
#[test]
fn import_always_still_zero_after_expansion_is_warned_once() {
    let world =
        world_of("animation1.interval,always\nanimation1.pattern0,import,still.png,0,0,0\n");
    let (table, logs) = build(&world);
    assert!(table.animations(0).is_empty());
    let w = warns(&logs);
    assert_eq!(w.len(), 1, "{logs:#?}");
    assert!(w[0].contains("待ち時間の合計が 0"), "{}", w[0]);
    assert!(w[0].contains("animation_id=1"), "{}", w[0]);
}

/// 純 `bind` の中の `import` は呼ばれた再生で描くコマに広がり、記録を出さない。
#[test]
fn import_in_pure_bind_expands_to_drawing_frames_without_logs() {
    let world = world_of(
        "animation2.interval,bind\n\
         animation2.pattern0,overlay,5,0,0,0\n\
         animation2.pattern1,import,anim.png,0,1,1\n",
    );
    let (table, logs) = build(&world);
    let a = animation(&table, 2);
    assert_eq!(a.trigger, LoopTrigger::CallOnly);
    assert_eq!(
        a.frames,
        vec![
            surface(5, ms(0)),
            picture_frame(10, ms(0), 1, 1),
            picture_frame(11, ms(100), 1, 1),
            picture_frame(11, ms(200), 1, 1),
        ]
    );
    assert!(warns(&logs).is_empty(), "{logs:#?}");
}

/// `import` の無いシェルの待ちの合計 0 の `always` は今の位置（8 語の検査の前）で落ち、呼び出しの相手が
/// 無いという記録も今のまま出る。
#[test]
fn shell_without_import_keeps_todays_logs() {
    let world = world_of(
        "animation1.interval,always\n\
         animation1.pattern0,overlay,5,0,0,0\n\
         animation2.interval,runonce\n\
         animation2.pattern0,start,1\n",
    );
    let (_, logs) = build(&world);
    let w = warns(&logs);
    assert_eq!(w.len(), 2, "{logs:#?}");
    assert_eq!(count(&logs, "待ち時間の合計が 0"), 1, "{logs:#?}");
    assert_eq!(count(&logs, "要件 5.1"), 1, "{logs:#?}");
}

/// 経過 0 に見えるもの（合成の答えと seriko の再生を同じ形にそろえる）。
#[derive(Debug, PartialEq, Eq)]
enum Shown {
    Nothing,
    Surface(i64),
    Picture(ImportFrame),
}

fn compose_rest(world: &EmoWorld, id: u32) -> Shown {
    let patterns = &world
        .surface(0)
        .unwrap()
        .animations
        .iter()
        .find(|a| a.id == id)
        .unwrap()
        .patterns;
    match world
        .import_table()
        .rest(0, id)
        .expect("import を含む always")
    {
        ImportRest::Nothing => Shown::Nothing,
        ImportRest::Pattern(i) => Shown::Surface(patterns[i].surface_id),
        ImportRest::Picture(f) => Shown::Picture(f),
    }
}

fn seriko_rest(table: &AnimationTable, id: u32) -> Shown {
    let a = animation(table, id);
    let LoopTrigger::Always {
        lap: LapLength::Fixed(period),
        laps,
    } = a.trigger
    else {
        panic!("always でない: {:?}", a.trigger);
    };
    match always_visible(&a.frames, period, laps, TimeSpan::ZERO) {
        None | Some(AlwaysView::Nothing) => Shown::Nothing,
        Some(AlwaysView::Frame(i)) => match &a.frames[i] {
            LoopFrame {
                picture: Some(picture),
                x,
                y,
                ..
            } => Shown::Picture(ImportFrame {
                picture: *picture,
                x: *x,
                y: *y,
            }),
            f => Shown::Surface(f.surface_id),
        },
    }
}

/// 合成が束縛のときに求める経過 0 の答えと、seriko の再生の経過 0 が同じものを指す。
#[test]
fn compose_rest_matches_seriko_at_elapsed_zero() {
    let world = world_of(
        "animation1.interval,always\n\
         animation1.pattern0,import,anim.png,100,0,0\n\
         animation2.interval,always\n\
         animation2.pattern0,import,anim.png,0,3,4\n\
         animation3.interval,always\n\
         animation3.pattern0,import,zero.png,0,0,0\n\
         animation4.interval,always\n\
         animation4.pattern0,overlay,5,0,0,0\n\
         animation4.pattern1,import,anim.png,0,1,2\n\
         animation5.interval,always\n\
         animation5.pattern0,import,still.png,0,0,0\n\
         animation5.pattern1,overlay,5,0,0,0\n\
         animation5.pattern2,overlay,6,100,0,0\n\
         animation6.interval,always\n\
         animation6.pattern0,overlay,5,0,0,0\n\
         animation6.pattern1,import,missing.png,0,0,0\n\
         animation6.pattern2,overlay,6,50,0,0\n",
    );
    let (table, _) = build(&world);
    let expected = [
        (1, Shown::Nothing),
        (
            2,
            Shown::Picture(ImportFrame {
                picture: 10,
                x: 3,
                y: 4,
            }),
        ),
        (
            3,
            Shown::Picture(ImportFrame {
                picture: 31,
                x: 0,
                y: 0,
            }),
        ),
        (
            4,
            Shown::Picture(ImportFrame {
                picture: 10,
                x: 1,
                y: 2,
            }),
        ),
        (5, Shown::Surface(5)),
        (6, Shown::Surface(5)),
    ];
    for (id, want) in expected {
        assert_eq!(compose_rest(&world, id), want, "合成 animation{id}");
        assert_eq!(seriko_rest(&table, id), want, "seriko animation{id}");
    }
}

fn child_key(animation: u32, position: usize) -> PartKey {
    PartKey::Import(ImportKey {
        surface: 0,
        animation,
        position,
    })
}

/// 着せ替えの中の行の子は、展開と同じ列（位置は着せ替えの段が持つので 0）の終わりなしの `always`。
#[test]
fn child_frames_are_the_expansion_frames_at_the_origin() {
    let world = world_of(
        "animation2.interval,bind
         animation2.pattern0,overlay,5,0,0,0
         animation2.pattern1,import,anim.png,50,3,4
",
    );
    let (table, logs) = build(&world);
    let expanded: Vec<LoopFrame> = animation(&table, 2).frames[1..]
        .iter()
        .map(|f| LoopFrame {
            x: 0,
            y: 0,
            ..f.clone()
        })
        .collect();
    let children = table.part_animations(child_key(2, 1));
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].id, 0);
    assert_eq!(children[0].frames, expanded);
    assert_eq!(children[0].trigger, always(ms(350)));
    assert!(table.has_animated_parts());
    assert!(table.is_continuous());
    assert!(warns(&logs).is_empty(), "{logs:#?}");
}

/// 待ちの合計が 0 の子（止まった絵）は行を作らず、記録もしない。
#[test]
fn child_with_zero_period_is_not_built() {
    let world = world_of(
        "animation2.interval,bind
         animation2.pattern0,import,still.png,0,0,0
",
    );
    let (table, logs) = build(&world);
    assert!(table.part_animations(child_key(2, 0)).is_empty());
    assert!(!table.has_animated_parts());
    assert!(warns(&logs).is_empty(), "{logs:#?}");
}

/// 記録の要る行は 1 件 1 行（面・animation・pattern・パス・理由）。1 枚だけの絵は出さない。
#[test]
fn each_issue_is_one_warn_line_and_single_picture_is_silent() {
    let world = world_of(
        "animation1.interval,random,2
         animation1.pattern0,import,,10,0,0
         animation1.pattern1,import,missing.png,10,0,0
         animation1.pattern2,import,gif.gif,10,0,0
         animation1.pattern3,import,broken.png,10,0,0
         animation1.pattern4,import,still.png,10,0,0
",
    );
    let (_, logs) = build(&world);
    let w = warns(&logs);
    assert_eq!(w.len(), 4, "{logs:#?}");
    for (line, (pattern, path, reason)) in w.iter().zip([
        (0, "", "EmptyName"),
        (1, "missing.png", "NotBaked"),
        (2, "gif.gif", "AnimatedGif"),
        (3, "broken.png", "BrokenFrames"),
    ]) {
        for field in [
            "surface_id=0".to_string(),
            "animation_id=1".to_string(),
            format!("pattern={pattern}"),
            format!("path=\"{path}\""),
            reason.to_string(),
        ] {
            assert!(line.contains(&field), "{field} が無い: {line}");
        }
    }
    assert_eq!(count(&logs, "still.png"), 0, "{logs:#?}");
}

/// 着せ替えの中の行も記録は 1 回だけ（展開と子の表で 2 度出さない）。作り直せばまた 1 回。
#[test]
fn issue_in_dress_up_is_logged_once_per_build() {
    let world = world_of(
        "animation2.interval,bind
         animation2.pattern0,import,gif.gif,10,0,0
",
    );
    for _ in 0..2 {
        let (table, logs) = build(&world);
        let _ = table.part_animations(child_key(2, 0));
        assert_eq!(count(&logs, "gif.gif"), 1, "{logs:#?}");
    }
}
