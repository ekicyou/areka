//! 表情の受け口が合図を受け取った場の判定の決定論テスト。
//!
//! 知らせ付きの合図（`emit_with`）を実のアクターの受け口へ送り、知らせの口に届いた検出点の並びで
//! 確かめる。事実は手で組む（[`SkinFacts::new`]）。

use super::test_support::*;
use super::*;
use crate::SkinFacts;
use crate::looper::tests::{always_fire, cfg};
use crate::output::MockSurfaceOutput;
use crate::table::AnimationTable;
use areka_emo_compose::SurfaceKeys;
use areka_sakura::strict::DetectionPoint;
use dola::cue::{ActorKey, CueFinding, CueProbe, CueSink};
use dola::time::testing::{at_ms, ms};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// スコープ 0 の絵は `shell`、バルーンは `balloon`、別名 `笑顔` は 3。
fn facts(shell: &[u32], balloon: &[u32]) -> SkinFacts {
    let ids = |v: &[u32]| v.iter().copied().collect::<BTreeSet<u32>>();
    SkinFacts::new(
        BTreeMap::from([("笑顔".to_string(), vec![3])]),
        BTreeMap::from([(0, ids(shell))]),
        BTreeMap::from([(0, ids(balloon))]),
    )
}

/// 届いた知らせを検出点の名前で控える口。
fn probe() -> (CueProbe, Arc<Mutex<Vec<&'static str>>>) {
    let got = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&got);
    let probe = CueProbe::new(move |f: CueFinding| sink.lock().unwrap().push(f.point));
    (probe, got)
}

fn spawn() -> (
    SerikoSink,
    areka_actor::ActorHandle,
    Arc<Mutex<Vec<DisplayCommand>>>,
) {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (sink, handle) = spawn_seriko(
        tiny_resolver(),
        crate::DefaultBinds::default(),
        BindResolver::empty(),
        cfg(AnimationTable::empty(), always_fire()),
        out,
    );
    (sink, handle, records)
}

fn names(points: &[DetectionPoint]) -> Vec<&'static str> {
    points.iter().map(|p| p.finding().point).collect()
}

/// 事実が無い（装着の前）ときは判定しないが、合図は届ける。
#[test]
fn no_facts_judges_nothing_and_still_delivers() {
    let (mut sink, handle, out) = spawn();
    let (probe, got) = probe();
    sink.emit_with(emote_cue(ms(0), "0", "-2"), &probe);
    sink.emit_with(
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "99".into() },
            ms(0),
        ),
        &probe,
    );
    sink.emit_with(emote_cue(ms(0), "0", "通常"), &probe);
    sink.close().unwrap();
    handle.join().unwrap();
    assert!(got.lock().unwrap().is_empty());
    assert!(
        out.lock()
            .unwrap()
            .iter()
            .any(|c| matches!(c, DisplayCommand::Show { .. })),
        "通常（2100）は表示される"
    );
}

/// `\s`・数の `\b` を表情の本体と同じ解決器で判定する。名前の形・非表示・絵の無いスコープは判定しない。
#[test]
fn judges_surface_and_numeric_balloon_by_facts() {
    let (mut sink, handle, _out) = spawn();
    sink.set_facts(facts(&[0, 3], &[0]));
    let (probe, got) = probe();
    for cue in [
        emote_cue(ms(0), "0", "笑顔"),  // 別名で在る
        emote_cue(ms(0), "0", "-1"),    // 非表示
        emote_cue(ms(0), "0", "-2"),    // 範囲外
        emote_cue(ms(0), "0", "99999"), // シェルに無い
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "0".into() },
            ms(0),
        ), // 在る
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "-1".into() },
            ms(0),
        ), // 非表示
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "-2".into() },
            ms(0),
        ), // 範囲外
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "99".into() },
            ms(0),
        ), // バルーンに無い
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface {
                key: "バルーン１".into(),
            },
            ms(0),
        ), // 名前の形（文字の層の持ち分）
        emote_cue(ms(0), "1", "-2"),    // スコープ 1 に絵が無い
        cue(
            ms(0),
            "1",
            CueCommand::BalloonSurface { key: "99".into() },
            ms(0),
        ), // スコープ 1 にバルーンが無い
    ] {
        sink.emit_with(cue, &probe);
    }
    sink.close().unwrap();
    handle.join().unwrap();
    assert_eq!(
        *got.lock().unwrap(),
        names(&[
            DetectionPoint::SurfaceUnresolved,
            DetectionPoint::SurfaceAbsent,
            DetectionPoint::BalloonInvalid,
            DetectionPoint::BalloonAbsent,
        ])
    );
}

/// 差し替えの前に配った合図は古い事実で、後に配った合図は新しい事実で判定する。
#[test]
fn replace_swaps_facts_between_cues() {
    let (mut sink, handle, _out) = spawn();
    sink.set_facts(facts(&[0], &[0]));
    let (probe, got) = probe();
    sink.emit_with(emote_cue(ms(0), "0", "5"), &probe); // 古いシェルに 5 は無い
    sink.emit_with(
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "2".into() },
            ms(0),
        ),
        &probe,
    ); // 古いバルーンに 2 は無い
    let old = facts(&[0], &[0]);
    let shell_ids = BTreeMap::from([(0, BTreeSet::from([0, 5]))]);
    assert!(sink.send_replace(
        SerikoReplace::Shell {
            epoch: 1,
            at: at_ms(0),
            resolver: tiny_resolver(),
            static_binds: crate::DefaultBinds::default(),
            bind_resolver: BindResolver::empty(),
            shell_table: AnimationTable::empty(),
            fallback: crate::ShellSurfaceFallback::default(),
            text_routing: crate::TextRouting::default(),
            naming_defaults: NamingDefaults::default(),
            keep: super::test_support::keep_both(),
        },
        old.with_shells(SurfaceKeys::default(), shell_ids),
    ));
    sink.emit_with(emote_cue(ms(0), "0", "5"), &probe); // 新しいシェルに 5 は在る
    sink.emit_with(emote_cue(ms(0), "0", "笑顔"), &probe); // 新しい別名表に笑顔は無い
    sink.emit_with(
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "2".into() },
            ms(0),
        ),
        &probe,
    ); // バルーンは前のまま
    let shell_now = SkinFacts::new(
        BTreeMap::new(),
        BTreeMap::from([(0, BTreeSet::from([0, 5]))]),
        BTreeMap::from([(0, BTreeSet::from([0]))]),
    );
    assert!(sink.send_replace(
        SerikoReplace::Balloon {
            epoch: 2,
            at: at_ms(0),
            balloon_tables: BTreeMap::from([(ActorKey::from("0"), AnimationTable::empty())]),
            keep: super::test_support::keep_both(),
        },
        shell_now.with_balloons(BTreeMap::from([(0, BTreeSet::from([0, 2]))])),
    ));
    sink.emit_with(
        cue(
            ms(0),
            "0",
            CueCommand::BalloonSurface { key: "2".into() },
            ms(0),
        ),
        &probe,
    ); // 新しいバルーンに 2 は在る
    sink.emit_with(emote_cue(ms(0), "0", "5"), &probe); // シェルは前のまま
    sink.close().unwrap();
    handle.join().unwrap();
    assert_eq!(
        *got.lock().unwrap(),
        names(&[
            DetectionPoint::SurfaceAbsent,
            DetectionPoint::BalloonAbsent,
            DetectionPoint::SurfaceUnresolved,
            DetectionPoint::BalloonAbsent,
        ])
    );
}

/// 解いた面の合図は別名 `10,[2110]` を通らずその番号の面を出し、strict は無い面を `SurfaceAbsent` と
/// 判定する（解けないは起きない）。台本の `\s[10]` は同じ表で 2110 になる。
#[test]
fn shown_surface_cue_skips_the_alias_and_is_judged_by_its_number() {
    let mut keys = SurfaceKeys::default();
    keys.insert(
        areka_parsers::shell::AliasOwner::Character(0),
        "10".into(),
        vec![2110],
    );
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        SurfaceResolver::from_keys(keys.clone()),
        crate::DefaultBinds::default(),
        BindResolver::empty(),
        cfg(AnimationTable::empty(), always_fire()),
        out,
    );
    sink.set_facts(SkinFacts::from_keys(
        keys,
        BTreeMap::from([(0, BTreeSet::from([10, 2110]))]),
        BTreeMap::new(),
    ));
    let (probe, got) = probe();
    let shown = |id| cue(ms(0), "0", CueCommand::ShowSurface { id }, ms(0));
    sink.emit_with(shown(10), &probe);
    sink.emit_with(emote_cue(ms(0), "0", "10"), &probe);
    sink.emit_with(shown(99999), &probe);
    sink.close().unwrap();
    handle.join().unwrap();
    assert_eq!(
        *got.lock().unwrap(),
        names(&[DetectionPoint::SurfaceAbsent])
    );
    let ids: Vec<u32> = records
        .lock()
        .unwrap()
        .iter()
        .filter_map(|c| match c {
            DisplayCommand::Show { surface_id, .. } => Some(*surface_id),
            _ => None,
        })
        .collect();
    assert_eq!(
        ids,
        vec![10, 2110, 99999],
        "判定は知らせるだけで合図は届ける"
    );
}
