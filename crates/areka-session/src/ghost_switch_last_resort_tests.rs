//! 切替先にバルーンの候補が無いとき、切り替えの直前のバルーンで起こす兄弟テスト。
//!
//! 根はバルーンの無い足場（[`SwitchRig::without_balloons`]・ワークツリーの `target\` の下）。A を起こす
//! バルーンは検体の同梱バルーンから写し、写した木は消さない。

use areka_kanade::ChangeOrigin;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use log_capture_kit::{CapturedEvent, capture};
use sample_ghost_kit::SampleRoot;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::{GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch};
use crate::boot_resolve::boot_resolve_tests::count_event;
use crate::boot_resolve::{DEFAULT_GHOST_FOLDER, read_last_balloon};
use crate::ghost_switch_test_support::{BALLOON, FakeShiori, SwitchRig, standard_script};
use areka_interface::seat_current::{BalloonDecision, BalloonRoute};
use areka_interface::switch_in_flight::SwitchInFlight;

const A_INNER: &str = "a-inner";

fn scripted(on_boot: &'static str) -> FakeShiori {
    FakeShiori::Scripted(Box::new(move || {
        standard_script(on_boot).get("OnGhostChanged", Ok(Some(on_boot.to_owned())))
    }))
}

fn scripts(b: FakeShiori) -> Vec<(&'static str, FakeShiori)> {
    vec![
        ("A", scripted(r"\0A\e")),
        ("B", b),
        (DEFAULT_GHOST_FOLDER, scripted(r"\0emo2\e")),
    ]
}

/// バルーンの無い根で、`balloon` が返すバルーンを今のバルーンとして A を起こし定常に着かせる。
fn running_a(b: FakeShiori, balloon: impl FnOnce(&SwitchRig) -> BalloonDecision) -> SwitchRig {
    let mut rig = SwitchRig::without_balloons(scripts(b));
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    for folder in ["A", "B", DEFAULT_GHOST_FOLDER] {
        rig.plant_boot_record(folder);
    }
    let decision = balloon(&rig);
    rig.boot_with_balloon("A", decision);
    assert!(rig.wait_steady(), "A が定常に着く");
    rig
}

/// A の中に写したバルーン（経路は同梱）で A を起こす。
fn running_a_with_inner(b: FakeShiori) -> (SwitchRig, BalloonDecision) {
    let mut kept = None;
    let rig = running_a(b, |rig| {
        let dir = rig.add_ghost_balloon_copy("A", A_INNER, "Aの中のバルーン");
        let decision = BalloonDecision {
            route: BalloonRoute::Companion,
            dir,
            folder: Some(A_INNER.to_owned()),
        };
        kept = Some(decision.clone());
        decision
    });
    (rig, kept.expect("A のバルーン"))
}

/// B へ切り替え（知らせなし）、`settled` が起きて予約が下りるまで回す。降ろした後の今のバルーンと記録を返す。
fn switch_to_b(
    mut rig: SwitchRig,
    settled: &str,
) -> (BalloonDecision, Vec<CapturedEvent>, SwitchRig) {
    let (flow, events) = capture(|| {
        let verdict = request_ghost_switch(
            &mut rig.world,
            GhostSeatId::FIRST,
            SwitchRequest {
                ghost: GhostSpec::Folder("B".to_owned()),
                raise_event: false,
                origin: ChangeOrigin::Automatic,
                boot_event: None,
            },
        );
        let done = rig.pump_talking_until(|rig| {
            rig.exit_requested()
                || (rig.calls(settled).len() == 1
                    && rig.world.first_seat_map::<SwitchInFlight>().is_none())
        });
        (verdict, done)
    });
    let exited = rig.exit_requested();
    assert!(rig.shutdown(), "降ろせる");
    assert_eq!(flow, (SwitchVerdict::Accepted, true), "{events:?}");
    assert!(!exited, "終了しない: {events:?}");
    let balloon = crate::ghost_seats_test_support::current_for_test(&rig.world)
        .expect("席の決め")
        .balloon
        .clone();
    (balloon, events, rig)
}

fn resolved_routes(events: &[CapturedEvent]) -> Vec<(Option<String>, Option<String>)> {
    events
        .iter()
        .filter(|e| e.field_str("event") == Some("switch_balloon_resolved"))
        .map(|e| {
            (
                e.field("ghost").map(str::to_owned),
                e.field("route").map(str::to_owned),
            )
        })
        .collect()
}

/// 根にも B の中にもバルーンが無いと、B は A が使っていた A の中のバルーンで経路 `Kept` で起き、
/// 最後の段の警告が 1 件、B の記憶にバルーンは書かれない。
///
/// # 非空虚性
/// 最後の段が無ければ段 `balloon` で落ちて既定のゴーストへ戻り（既定も候補 0 で致命）赤。
/// 今のバルーンを記憶に書けば B の `read_last_balloon` が `Some` で赤。
#[test]
fn switching_to_a_ghost_without_balloons_keeps_the_balloon_in_use() {
    let (rig, kept) = running_a_with_inner(scripted(r"\0B\e"));

    let (balloon, events, rig) = switch_to_b(rig, "B");

    assert_eq!(
        (balloon.route, &balloon.dir, balloon.folder.as_deref()),
        (BalloonRoute::Kept, &kept.dir, Some(A_INNER)),
        "{events:?}"
    );
    assert_eq!(
        resolved_routes(&events),
        vec![(Some("B".to_owned()), Some("Kept".to_owned()))],
        "{events:?}"
    );
    assert_eq!(
        count_event(&events, "last_resort_balloon_used"),
        1,
        "{events:?}"
    );
    assert_eq!(read_last_balloon(&rig.root.ghost_dir("B")), None);
}

/// 起動の行で渡したバルーン（根の置き場の外・経路 `Argv`・フォルダ名なし）で動いていたなら、それを
/// 経路 `Kept` で使う。
///
/// # 非空虚性
/// 最後の段が無ければ段 `balloon` で落ちて赤。フォルダ名を作って載せると `folder` が `Some` で赤。
#[test]
fn switching_keeps_a_balloon_given_on_the_command_line() {
    let outside = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let argv_dir = outside
        .balloon(BALLOON)
        .expect("同梱バルーン")
        .to_path_buf();
    let given = argv_dir.clone();
    let rig = running_a(scripted(r"\0B\e"), move |_| BalloonDecision {
        route: BalloonRoute::Argv,
        dir: given,
        folder: None,
    });

    let (balloon, events, _rig) = switch_to_b(rig, "B");

    assert_eq!(
        (balloon.route, &balloon.dir, balloon.folder.as_deref()),
        (BalloonRoute::Kept, &argv_dir, None),
        "{events:?}"
    );
    drop(outside);
}

/// 切替先が起動で落ちて既定のゴーストへ戻すときも、既定のゴーストは切り替えを始める前の A の
/// バルーンで経路 `Kept` で起き、致命にならない。
///
/// # 非空虚性
/// 最後の段が無ければ既定のゴーストも候補 0 で段 `balloon` に落ちて致命（終了）で赤。
#[test]
fn falling_back_to_the_default_ghost_keeps_the_balloon_from_before_the_switch() {
    let (rig, kept) = running_a_with_inner(FakeShiori::WiringFail);

    let (balloon, events, _rig) = switch_to_b(rig, DEFAULT_GHOST_FOLDER);

    assert_eq!(
        (balloon.route, &balloon.dir),
        (BalloonRoute::Kept, &kept.dir),
        "{events:?}"
    );
    assert_eq!(
        resolved_routes(&events),
        vec![
            (Some("B".to_owned()), Some("Kept".to_owned())),
            (
                Some(DEFAULT_GHOST_FOLDER.to_owned()),
                Some("Kept".to_owned())
            ),
        ],
        "{events:?}"
    );
    assert_eq!(count_event(&events, "ghost_switch_fatal"), 0, "{events:?}");
}

/// 今のバルーンのフォルダに descript.txt が無ければ、段 `balloon` の失敗が 1 件で `detail` に理由が載り、
/// 続いて既定のゴーストが中の同梱のバルーンで起きる。
///
/// # 非空虚性
/// 最後の段が無ければ `detail` は置き場の列だけで理由が無く赤。descript.txt を確かめずに `Kept` で
/// 返すと B が起きて既定のゴーストへ戻らず赤。
#[test]
fn a_kept_balloon_folder_that_is_gone_fails_the_balloon_stage_with_the_reason() {
    let (mut rig, _) = running_a_with_inner(scripted(r"\0B\e"));
    // 動いている A の窓が握るファイルは消さず、文脈の場所だけを差し替える。
    let gone = rig.root.dir().join("no-balloon-here");
    crate::ghost_seats_test_support::current_for_test_mut(&mut rig.world)
        .expect("席の決め")
        .0
        .balloon
        .dir = gone.clone();
    let companion = rig.add_ghost_balloon_copy(DEFAULT_GHOST_FOLDER, BALLOON, "emo2の同梱");

    let (balloon, events, _rig) = switch_to_b(rig, DEFAULT_GHOST_FOLDER);

    let failed: Vec<&CapturedEvent> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_switch_boot_failed"))
        .collect();
    assert_eq!(failed.len(), 1, "{events:?}");
    assert_eq!(failed[0].field_str("stage"), Some("balloon"), "{failed:?}");
    let detail = failed[0].field("detail").unwrap_or_default();
    assert!(
        detail.contains("kept_balloon_missing") && detail.contains(&gone.display().to_string()),
        "{failed:?}"
    );
    assert_eq!(
        (balloon.route, &balloon.dir),
        (BalloonRoute::Companion, &companion),
        "{events:?}"
    );
}
