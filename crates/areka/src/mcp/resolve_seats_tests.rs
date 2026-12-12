//! 2 体以上が動いているときの宛先の解きと、2 体の World で宛先の席にだけ届くことの決定論テスト。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_kanade::{KanadeMsg, KanadeNotice};
use areka_mcp::tools::sakurascript::Args;
use areka_mcp::tools::{ToolCall, ToolRequest};
use areka_placement::seat::{GhostSeatIndex, GhostSeatNames};
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use bevy_ecs::world::World;
use log_capture_kit::capture;

use super::*;
use crate::mcp::{dispatch, install};

fn seats(n: usize) -> Vec<GhostSeatId> {
    let mut world = World::new();
    (0..n)
        .map(|_| {
            let names = GhostSeatNames {
                name: String::new(),
                sakura_name: String::new(),
            };
            GhostSeatIndex::allocate(&mut world, names).0
        })
        .collect()
}

fn ghost(seat: GhostSeatId, name: &str, sakura: &str, root: &str) -> ActiveGhost {
    ActiveGhost {
        seat,
        name: Some(name.to_string()),
        sakura_name: Some(sakura.to_string()),
        root: PathBuf::from(root),
    }
}

fn pair() -> Vec<ActiveGhost> {
    let s = seats(2);
    vec![
        ghost(s[0], "Pasta", "ぱすた", r"C:\areka\ghost\pasta"),
        ghost(s[1], "Emily/Phase4.5", "エミリ", r"C:\areka\ghost\emily4"),
    ]
}

#[test]
fn omitted_resolves_to_the_latest_seat() {
    let actives = pair();
    assert_eq!(resolve(&actives, None, Omitted::UseActive), Ok(&actives[1]));
}

#[test]
fn omitted_with_reject_still_refuses() {
    let actives = pair();
    assert_eq!(resolve(&actives, None, Omitted::Reject), Err(NOT_ACTIVE));
}

#[test]
fn name_sakura_name_and_path_reach_the_first_seat() {
    let actives = pair();
    for given in ["Pasta", "ぱすた", r"C:\areka\ghost\pasta"] {
        assert_eq!(
            resolve(&actives, Some(given), Omitted::UseActive),
            Ok(&actives[0]),
            "{given}"
        );
    }
}

#[test]
fn name_sakura_name_and_path_reach_the_second_seat() {
    let actives = pair();
    for given in ["emily/phase4.5", "エミリ", r"c:/areka/ghost/emily4/"] {
        assert_eq!(
            resolve(&actives, Some(given), Omitted::Reject),
            Ok(&actives[1]),
            "{given}"
        );
    }
}

#[test]
fn unmatched_name_cannot_find() {
    let actives = pair();
    assert_eq!(
        resolve(&actives, Some("Nobody"), Omitted::UseActive),
        Err(CANNOT_FIND)
    );
}

#[test]
fn same_name_twice_picks_the_earlier_seat_and_records_it() {
    let s = seats(2);
    let actives = vec![
        ghost(s[0], "Twin", "ふたご", r"C:\areka\ghost\twin_a"),
        ghost(s[1], "Twin", "ふたご", r"C:\areka\ghost\twin_b"),
    ];
    let (got, events) = capture(|| resolve(&actives, Some("Twin"), Omitted::UseActive).cloned());
    assert_eq!(got, Ok(actives[0].clone()));
    assert!(
        events
            .iter()
            .any(|e| e.field_str("event") == Some("mcp_ghost_name_ambiguous")),
        "重なりの記録が無い: {events:?}"
    );
}

#[test]
fn single_match_records_nothing_about_overlap() {
    let actives = pair();
    let (_, events) = capture(|| resolve(&actives, Some("Pasta"), Omitted::UseActive).cloned());
    assert!(
        !events
            .iter()
            .any(|e| e.field_str("event") == Some("mcp_ghost_name_ambiguous"))
    );
}

/// 2 体の World に偽の kanade を持つ席を据え、宛先の値の列とそれぞれの受け端を返す。
pub(in crate::mcp) fn two_seat_world() -> (World, Vec<ActiveGhost>, Vec<mpsc::Receiver<KanadeMsg>>)
{
    let mut world = World::new();
    let (_inbox_tx, inbox_rx) = mpsc::channel();
    install(&mut world, inbox_rx);
    let mut actives = Vec::new();
    let mut kanades = Vec::new();
    for (name, sakura, root) in [
        ("Pasta", "ぱすた", r"C:\areka\ghost\pasta"),
        ("Emily/Phase4.5", "エミリ", r"C:\areka\ghost\emily4"),
    ] {
        let (kanade, kanade_rx) = mpsc::channel();
        let (_notice_tx, notices) = mpsc::channel::<KanadeNotice>();
        let seat = add_seat_for_test(
            &mut world,
            SeatFixture {
                name: name.to_string(),
                sakura_name: sakura.to_string(),
                ghost_dir: PathBuf::from(root),
                kanade,
                notices,
                scopes: vec![0, 1],
            },
        );
        actives.push(ghost(seat, name, sakura, root));
        kanades.push(kanade_rx);
    }
    (world, actives, kanades)
}

fn send_script(world: &mut World, actives: &[ActiveGhost], ghost_name: Option<&str>) {
    let args = Args {
        script: r"\0hello\e".to_string(),
        ghost_name: ghost_name.map(str::to_string),
        strict: None,
    };
    let (request, _pending) = ToolRequest::new(ToolCall::Sakurascript(args));
    dispatch(world, actives, request);
}

fn got_script(rx: &mpsc::Receiver<KanadeMsg>) -> bool {
    matches!(rx.try_recv(), Ok(KanadeMsg::SstpSend { .. }))
}

#[test]
fn script_reaches_only_the_named_seat() {
    let (mut world, actives, kanades) = two_seat_world();
    send_script(&mut world, &actives, Some("ぱすた"));
    assert!(got_script(&kanades[0]));
    assert!(kanades[1].try_recv().is_err());
}

#[test]
fn omitted_script_reaches_only_the_latest_seat() {
    let (mut world, actives, kanades) = two_seat_world();
    send_script(&mut world, &actives, None);
    assert!(kanades[0].try_recv().is_err());
    assert!(got_script(&kanades[1]));
}

/// 2 体のうち片方だけが忙しくても、宛先の席の答えに `scriptbusy` は混ざらない（問い合わせは宛先の席にだけ届く）。
#[test]
fn status_answer_of_a_seat_ignores_the_other_seat_being_busy() {
    let (mut world, actives, kanades) = two_seat_world();
    let (req, pending) =
        ToolRequest::new(ToolCall::GetStatus(areka_mcp::tools::get_status::Args {
            ghost_name: Some("ぱすた".to_string()),
        }));
    dispatch(&mut world, &actives, req);
    assert!(kanades[1].try_recv().is_err(), "もう一方の席へは届かない");
    let Ok(KanadeMsg::StatusQuery { reply }) = kanades[0].try_recv() else {
        panic!("宛先の席へ問い合わせが届くはず");
    };
    reply
        .send(areka_kanade::StatusQueryReply {
            status: areka_kanade::ExecutionStatus::derive(
                &areka_kanade::ExecutionSnapshot::INACTIVE,
            ),
            script_busy: false,
        })
        .expect("返信端は生きている");
    crate::mcp::drain(&mut world);
    let answered = pending
        .try_answer()
        .ok()
        .flatten()
        .expect("答えが届いている");
    assert_eq!(
        answered.outcome.content,
        vec![areka_mcp::ToolContent::Text(String::new())]
    );
}

fn script_targets(
    world: &mut World,
    actives: &[ActiveGhost],
    kanades: &[mpsc::Receiver<KanadeMsg>],
) -> Vec<bool> {
    send_script(world, actives, None);
    kanades.iter().map(got_script).collect()
}

/// 交代モードが入の間、省いた宛先は表示中の席で、替われば新しい席になる。
#[test]
fn omitted_script_follows_the_displayed_seat_while_swapping() {
    let (mut world, actives, kanades) = two_seat_world();
    areka_session::ghost_swap::install(&mut world);
    let (first, last) = (actives[0].seat, actives[1].seat);

    areka_session::ghost_swap::enter_for_test(&mut world, first);
    let on_first = script_targets(&mut world, &actives, &kanades);
    areka_session::ghost_swap::enter_for_test(&mut world, last);
    let on_last = script_targets(&mut world, &actives, &kanades);

    assert_eq!(
        (on_first, on_last),
        (vec![true, false], vec![false, true]),
        "(表示中が先の席の宛先, 替わった後の宛先)"
    );
}

/// 交代モードを切った後は、省いた宛先が普通のモードと同じ最も後の席へ戻る。
#[test]
fn omitted_script_returns_to_the_latest_seat_after_swapping_is_turned_off() {
    let (mut world, actives, kanades) = two_seat_world();
    areka_session::ghost_swap::install(&mut world);
    let first = actives[0].seat;
    areka_session::ghost_swap::enter_for_test(&mut world, first);
    assert!(!areka_session::ghost_swap::toggle(&mut world, first));

    let got = script_targets(&mut world, &actives, &kanades);

    assert_eq!(got, vec![false, true]);
}

/// 表示中の席が起動中の一覧に無ければ、省いた宛先は今までと同じ最も後の席。
#[test]
fn omitted_script_falls_back_to_the_latest_when_the_displayed_seat_is_not_listed() {
    let (mut world, actives, kanades) = two_seat_world();
    areka_session::ghost_swap::install(&mut world);
    areka_session::ghost_swap::enter_for_test(&mut world, actives[0].seat);

    let got = script_targets(&mut world, &actives[1..], &kanades);

    assert_eq!(got, vec![false, true]);
}

/// 実際に起こした 2 体の World では、起動中のゴーストは A・B の 2 件が起きた順に、それぞれの席と根で並ぶ。
/// 交代モードに入って B が隠れても変わらない。
#[test]
fn active_lists_both_running_seats_in_boot_order() {
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
    let script =
        |on_boot: &'static str| FakeShiori::Scripted(Box::new(move || standard_script(on_boot)));
    let mut rig = crate::sample_test_support::switch_rig(vec![
        ("A", script(r"\0A\e")),
        ("B", script(r"\0B\e")),
    ]);
    rig.world
        .insert_resource(wintf::ecs::widget::bitmap_source::WintfTaskPool::new());
    let booted = |rig: &areka_session::ghost_switch_test_support::SwitchRig, folder: &str| {
        rig.calls(folder).last().is_some_and(|calls| {
            calls.iter().any(|c| {
                matches!(c, areka_runtime::spine::RecordedCall::Notify { id, .. } if id == "basewareversion")
            })
        })
    };
    rig.boot("A");
    assert!(rig.pump_until(|rig| booted(rig, "A")), "A が起きない");
    let a = areka_session::ghost_seats_test_support::first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = areka_session::ghost_seat_extra::boot_extra_seat(
        &mut rig.world,
        &b_dir,
        areka_session::ghost_session::GhostSeatOrigin::TestEntry,
    )
    .expect("B を起こす");
    assert!(rig.pump_until(|rig| booted(rig, "B")), "B が起きない");

    let list = |world: &World| -> Vec<_> {
        active(world)
            .into_iter()
            .map(|g| (g.seat, g.root))
            .collect()
    };
    let listed = list(&rig.world);
    let entered = areka_session::ghost_swap::toggle(&mut rig.world, a);
    let displayed = areka_session::ghost_swap::displayed_seat(&rig.world);
    let listed_while_on = list(&rig.world);
    let down = [b, a].map(|seat| shut_down(&mut rig, seat));

    let root = |dir: PathBuf| std::path::absolute(&dir).unwrap_or(dir);
    let both = vec![(a, root(rig.root.ghost_dir("A"))), (b, root(b_dir))];
    assert_eq!(
        (listed, entered, displayed, listed_while_on, down),
        (both.clone(), true, Some(a), both, [true, true]),
        "起動中のゴースト（席・根）・交代モードに入ったか・表示中の席・入の間の起動中のゴースト・降りたか（B・A）"
    );
}

/// 呼び出しで起きた席も、ほかの席と同じく起動中のゴーストの一覧に起きた順で並び、名前で宛先に解ける。
#[test]
fn a_called_seat_is_listed_and_resolved_like_any_other_seat() {
    use areka_session::ghost_call::{CallRequest, CallVerdict, request_ghost_call};
    use areka_session::ghost_switch::GhostSpec;
    use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
    let script = |on_boot: &'static str| {
        FakeShiori::Scripted(Box::new(move || {
            standard_script(on_boot)
                .get("OnGhostCalled", Ok(None))
                .get("OnGhostCallComplete", Ok(None))
        }))
    };
    let mut rig = crate::sample_test_support::switch_rig(vec![
        ("A", script(r"\0A\e")),
        ("B", script(r"\0B\e")),
    ]);
    rig.world
        .insert_resource(wintf::ecs::widget::bitmap_source::WintfTaskPool::new());
    rig.plant_boot_record("B");
    let booted = |rig: &areka_session::ghost_switch_test_support::SwitchRig, folder: &str| {
        rig.calls(folder).last().is_some_and(|calls| {
            calls.iter().any(|c| {
                matches!(c, areka_runtime::spine::RecordedCall::Notify { id, .. } if id == "basewareversion")
            })
        })
    };
    rig.boot("A");
    assert!(rig.pump_until(|rig| booted(rig, "A")), "A が起きない");
    let a = areka_session::ghost_seats_test_support::first_seat(&rig.world).expect("A の席");
    let verdict = request_ghost_call(
        &mut rig.world,
        a,
        CallRequest {
            ghost: GhostSpec::Folder("B".to_owned()),
            raise_event: false,
            origin: areka_kanade::ChangeOrigin::Automatic,
        },
    );
    let CallVerdict::Booted(b) = verdict else {
        panic!("呼び出しが同じ系の中で起きない: {verdict:?}");
    };
    assert!(rig.pump_until(|rig| booted(rig, "B")), "B が起きない");
    let called_root = rig.calls("B").last().is_some_and(|calls| {
        calls.iter().any(|c| {
            matches!(c, areka_runtime::spine::RecordedCall::Get { id, .. } if id == "OnGhostCalled")
        })
    });

    let actives = active(&rig.world);
    let listed: Vec<_> = actives.iter().map(|g| g.seat).collect();
    let by_name = resolve(&actives, Some("B"), Omitted::Reject).map(|g| g.seat);
    let omitted = resolve(&actives, None, Omitted::UseActive).map(|g| g.seat);
    let down = [b, a].map(|seat| shut_down(&mut rig, seat));

    assert_eq!(
        (called_root, listed, by_name, omitted, down),
        (true, vec![a, b], Ok(b), Ok(b), [true, true]),
        "(B が OnGhostCalled で起きた, 起動中のゴーストの席, 名前の宛先, 省いた宛先, 降りたか)"
    );
}

fn shut_down(
    rig: &mut areka_session::ghost_switch_test_support::SwitchRig,
    seat: GhostSeatId,
) -> bool {
    let Some(session) = rig
        .world
        .non_send_mut::<areka_session::ghost_session::GhostSeats>()
        .take(seat)
    else {
        return true;
    };
    let (session, _wiring) = session.into_sendable_for_test();
    let (tx, rx) = mpsc::channel();
    let probe = rig.progress_probe();
    areka_runtime::spine::run_bounded_watching(
        "席のゴーストを降ろす",
        areka_runtime::spine::Progress::Count(&probe),
        move || {
            let _ = tx.send(
                session
                    .into_inner()
                    .shutdown(areka_kanade::CloseReason::User { scope: 0 })
                    .is_ok(),
            );
        },
    );
    rx.recv().unwrap_or(false)
}
