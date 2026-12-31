//! 差し替えの相の読み直しの分かれ目の決定論テスト。
//!
//! 土台は親（`switch_finish_tests.rs`）の頼んだ段の組み立てをそのまま使い、読み直しの窓口の印
//! （`ReloadInFlight` の `Skins` の段・列は空・予約は相の鍵）を直に置く。印が無いときの今までどおりの
//! 後始末は親のテストが固定している。判定は集めてから 1 回。

use std::collections::VecDeque;

use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadStage, ReloadTarget};
use areka_interface::seat_current::GhostSeatCurrent;
use areka_kanade::TalkGap;
use areka_placement::seat::GhostSeatIndex;

use super::*;

/// 窓口の印を置く（`reserved` は窓口自身が `accept_skin` で立てた予約の鍵）。
fn plant_reload(world: &mut World, kind: SkinKind, reserved: PathBuf) {
    world.put_first_seat_map(ReloadInFlight {
        target: match kind {
            SkinKind::Shell => ReloadTarget::Shell,
            SkinKind::Balloon => ReloadTarget::Balloon,
        },
        origin: ReloadOrigin::Script,
        ghost: "A".to_owned(),
        stage: ReloadStage::Skins {
            queue: VecDeque::new(),
            applied: false,
            reserved: Some((kind, reserved)),
        },
    });
}

fn target_dir(kind: SkinKind) -> PathBuf {
    match kind {
        SkinKind::Shell => shell_target().dir,
        SkinKind::Balloon => balloon_target().dir,
    }
}

/// `reload_done`／`reload_failed` の (event, reason) の並び。
fn ends(events: &[CapturedEvent]) -> Vec<(String, Option<String>)> {
    events
        .iter()
        .filter_map(|e| {
            let event = e.field_str("event")?;
            matches!(event, "reload_done" | "reload_failed")
                .then(|| (event.to_owned(), e.field_str("reason").map(str::to_owned)))
        })
        .collect()
}

fn done() -> Vec<(String, Option<String>)> {
    vec![("reload_done".to_owned(), None)]
}

fn failed(reason: &str) -> Vec<(String, Option<String>)> {
    vec![("reload_failed".to_owned(), Some(reason.to_owned()))]
}

/// 読み直しの差し替えが済んだら、記憶（`LastShell`・`LastBalloon`）も知らせ（`OnShellChanged`・
/// `OnBalloonChange`）もバルーンの決め方も替えず、相の終わりで `reload_done` を 1 件残して印を下ろす。
/// 差し替えの相の完了の記録はそのまま残る。
#[test]
fn reload_mark_skips_memory_and_events_and_ends_done() {
    let mut got = Vec::new();
    let mut want = Vec::new();
    for kind in [SkinKind::Shell, SkinKind::Balloon] {
        let mut rig = super::rig(kind, true);
        plant_reload(&mut rig.world, kind, target_dir(kind));
        answer(&mut rig, 0, Ok(()));
        answer(&mut rig, 1, Ok(()));
        let events = frame(&mut rig);
        let route = areka_session::ghost_seats_test_support::current_for_test(&rig.world)
            .map(|c| c.balloon.route);
        let seen = (
            ends(&events),
            count(&events, "skin_switch_done", Level::INFO),
            stage(&rig.world),
            rig.world.first_seat_map::<ReloadInFlight>().is_none(),
            raised(&rig),
            route,
        );
        got.push((kind, seen, memory(rig)));
        want.push((
            kind,
            (done(), 1, None, true, Vec::new(), Some(BalloonRoute::Argv)),
            old_memory(),
        ));
    }
    assert_eq!(
        got, want,
        "(種別, (窓口の終わり, 相の完了, 相の印, 窓口の印が消えた, kanade への便り, 決め方), 記憶)"
    );
}

/// 後始末の順: 層の付け替え → 読み直しかの判定 → 記憶の投函 → 知らせ。
///
/// どの段も記録を残すように、実行系の無い席から今の決めを外し、kanade の受信端を落として回す。
/// 読み直しなら、シェルは層の付け替えの後で止まり、バルーンは付け替えの前で止まる。
#[test]
fn finish_swaps_the_layer_then_posts_memory_then_raises() {
    const STEPS: [&str; 5] = [
        "skin_shell_dir_not_set",
        "skin_current_balloon_not_set",
        "last_shell_recorded",
        "last_balloon_recorded",
        "skin_switch_event_not_sent",
    ];
    let mut got = Vec::new();
    for kind in [SkinKind::Shell, SkinKind::Balloon] {
        for reload in [false, true] {
            let mut rig = super::rig(kind, true);
            if reload {
                plant_reload(&mut rig.world, kind, target_dir(kind));
            }
            let entity = rig
                .world
                .resource::<GhostSeatIndex>()
                .entity(GhostSeatId::FIRST)
                .unwrap();
            rig.world.entity_mut(entity).remove::<GhostSeatCurrent>();
            rig.kanade = mpsc::channel().1;
            answer(&mut rig, 0, Ok(()));
            answer(&mut rig, 1, Ok(()));
            let events = frame(&mut rig);
            let steps: Vec<&str> = events
                .iter()
                .filter_map(|e| e.field_str("event"))
                .filter_map(|event| STEPS.into_iter().find(|step| *step == event))
                .collect();
            got.push((kind, reload, steps));
            memory(rig);
        }
    }
    assert_eq!(
        got,
        [
            (
                SkinKind::Shell,
                false,
                vec![
                    "skin_shell_dir_not_set",
                    "last_shell_recorded",
                    "skin_switch_event_not_sent",
                ],
            ),
            (SkinKind::Shell, true, vec!["skin_shell_dir_not_set"]),
            (
                SkinKind::Balloon,
                false,
                vec![
                    "skin_current_balloon_not_set",
                    "last_balloon_recorded",
                    "skin_switch_event_not_sent",
                ],
            ),
            (SkinKind::Balloon, true, vec![]),
        ],
        "(種別, 読み直しか, 段の並び)"
    );
}

/// 差し替えが済まずに相が終わったら（頼んだ段の失敗・待ちの段の中止）、元のまま記憶も知らせも 0 で、
/// 窓口は `reload_failed(skin_failed)` を 1 度だけ残して印を下ろす。
#[test]
fn phase_end_without_swap_fails_the_reload_once() {
    let mut got = Vec::new();
    let mut want = Vec::new();
    for kind in [SkinKind::Shell, SkinKind::Balloon] {
        // 頼んだ段で置き換えが失敗した。
        let mut rig = super::rig(kind, true);
        plant_reload(&mut rig.world, kind, target_dir(kind));
        answer(&mut rig, 0, Ok(()));
        answer(&mut rig, 1, attach_failure());
        let events = frame(&mut rig);
        let seen = (ends(&events), raised(&rig));
        got.push((kind, "attach", seen, memory(rig)));
        want.push((
            kind,
            "attach",
            (failed("skin_failed"), Vec::new()),
            old_memory(),
        ));

        // 待ちの段で利用者が台詞を中断した。
        let mut rig = super::rig(kind, true);
        plant_reload(&mut rig.world, kind, target_dir(kind));
        let (gap_tx, gap) = reply_channel::<TalkGap>();
        let (_build_tx, build) = mpsc::channel();
        gap_tx.send(TalkGap::CancelledByUser).unwrap();
        rig.world.put_first_seat_map(SkinSwitchInFlight {
            kind,
            target: match kind {
                SkinKind::Shell => shell_target(),
                SkinKind::Balloon => balloon_target(),
            },
            stage: SkinSwitchStage::Waiting {
                gap: Some(gap),
                gap_result: None,
                build,
                built: None,
            },
        });
        let mut events = frame(&mut rig);
        // 印が下りた後の次のフレームは何も告げない（1 度だけ）。
        events.extend(frame(&mut rig));
        let seen = (ends(&events), raised(&rig));
        got.push((kind, "cancel", seen, memory(rig)));
        want.push((
            kind,
            "cancel",
            (failed("skin_failed"), Vec::new()),
            old_memory(),
        ));
    }
    assert_eq!(
        got, want,
        "(種別, 場面, (窓口の終わり, kanade への便り), 記憶)"
    );
}

/// 窓口の印があっても予約の鍵が違う（他人の切替）なら今までどおり記憶と知らせを出し、窓口は
/// `reload_failed(overtaken)` で印を下ろす。
#[test]
fn foreign_phase_keeps_the_normal_finish_and_overtakes_the_reload() {
    let mut rig = rig(SkinKind::Shell, true);
    plant_reload(
        &mut rig.world,
        SkinKind::Shell,
        PathBuf::from("skins/ghost/A/shell/other"),
    );
    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    let events = frame(&mut rig);
    let seen = (
        ends(&events),
        raised(&rig).into_iter().map(|r| r.0).collect::<Vec<_>>(),
    );
    let memory = memory(rig);
    assert_eq!(
        (
            seen,
            memory
                .iter()
                .any(|(k, v)| *k == PersistKey::LastShell && v == "summer")
        ),
        (
            (failed("overtaken"), vec!["OnShellChanged".to_owned()]),
            true
        ),
        "((窓口の終わり, kanade への便り), LastShell が新しいシェル)"
    );
}

/// シェルの読み直しも、SET した定義を前に渡した取っ手ごと tooltipブレスの内容へ戻す。
#[test]
fn shell_reload_returns_the_tooltips_to_the_shell_through_the_same_handle() {
    let mut finish = shell_finish();
    let SwapFinish::Shell { tooltips, .. } = &mut finish else {
        unreachable!("shell_finish はシェルの残り")
    };
    tooltips.set_by_name(0, "Head", "written").unwrap();
    let mut rig = rig_on(World::new(), SkinKind::Shell, false, finish);
    plant_reload(&mut rig.world, SkinKind::Shell, shell_target().dir);
    let table = rig.wiring.property_tables().shell_tooltips;
    table.set_by_name(0, "Head", "set").unwrap();
    table.set_by_name(0, "Added", "set").unwrap();

    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    let events = frame(&mut rig);

    assert_eq!(
        (
            ends(&events),
            table.count(0),
            table.by_name(0, "Head").map(|e| e.text)
        ),
        (done(), 1, Some("written".to_owned())),
        "(窓口の終わり, 件数, Head の文字)"
    );
}

/// シェルの切り替えに失敗したら、SET した定義も前のシェルの定義もそのまま残る。
#[test]
fn a_failed_shell_switch_leaves_the_tooltips_as_they_were() {
    let mut finish = shell_finish();
    let SwapFinish::Shell { tooltips, .. } = &mut finish else {
        unreachable!("shell_finish はシェルの残り")
    };
    tooltips.set_by_name(0, "Next", "next shell").unwrap();
    let mut rig = rig_on(World::new(), SkinKind::Shell, false, finish);
    let table = rig.wiring.property_tables().shell_tooltips;
    table.set_by_name(0, "Head", "written").unwrap();
    table.set_by_name(0, "Added", "set").unwrap();

    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, attach_failure());
    let events = frame(&mut rig);

    let row = |at| table.by_index(0, at).map(|e| (e.name, e.text));
    let entry = |name: &str, text: &str| Some((name.to_owned(), text.to_owned()));
    assert_eq!(
        (
            count(&events, "skin_switch_failed", Level::ERROR),
            stage(&rig.world),
            [row(0), row(1), row(2)]
        ),
        (
            1,
            None,
            [entry("Head", "written"), entry("Added", "set"), None]
        ),
        "(失敗の記録, 相の印, 定義リスト)"
    );
}
