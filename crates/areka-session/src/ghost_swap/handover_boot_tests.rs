//! 起きていない相手への切り替えと「呼ぶ」が、相手を隠れたまま起こしてから表示を替えることのテスト。

use std::path::PathBuf;
use std::sync::mpsc;

use areka_ghost::Admission;
use areka_kanade::talk::{StartKind, TalkId};
use areka_placement::seat::{in_seat_map, put_in_seat_map};
use areka_runtime::spine::RecordedCall;
use log_capture_kit::capture;

use super::super::director::tests::{clock, on_with, play_out, tick};
use super::super::enter_tests::{board, boot_extra, named, until_idle};
use super::super::gate::tests::{admit_at, some, start};
use super::super::operation_tests::{ghost, rig, run, settled};
use super::super::{displayed_seat, seats, toggle};
use super::tests::{ask, call_for, folder, refusals};
use super::*;
use crate::boot_resolve::{read_last_ghost, read_session_mark};
use crate::ghost_call::{CallGap, CallInFlight, CallPurpose, CallTarget, CallerFace};
use crate::ghost_call_progress::advance;
use crate::ghost_session::{GhostSeatOrigin, ghost_seats::seat_origin};
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig};
use crate::seat_closing::stop_tests::finish;
use crate::seat_closing::{SeatClosing, begin_app_ending, request_close};
use crate::switch_copy::SwitchCopy;

const CAUSES: [SwitchCause; 2] = [SwitchCause::GhostSwitch, SwitchCause::GhostCall];

/// A・B を起こして A を表示中にした足場。C は目録に在るが起きていない。
fn sleeping(c: FakeShiori) -> (SwitchRig, GhostSeatId, GhostSeatId) {
    let mut rig = rig(vec![("A", ghost("", &[])), ("B", ghost("", &[])), ("C", c)]);
    rig.add_ghost_copy("C");
    rig.plant_boot_record("C");
    rig.boot("A");
    let a = GhostSeatId::FIRST;
    let b = boot_extra(&mut rig, "B");
    assert!(settled(&mut rig, &[a, b]));
    assert!(toggle(&mut rig.world, a));
    (rig, a, b)
}

/// 入口が `switched`（切り替え）か「呼ぶ」の受け付けを答えたことを確かめる。
fn request(rig: &mut SwitchRig, seat: GhostSeatId, cause: SwitchCause, switched: SwitchVerdict) {
    match cause {
        SwitchCause::GhostSwitch => {
            assert_eq!(ask(&mut rig.world, seat, folder("C")), switched);
        }
        _ => {
            let called = call_for(&mut rig.world, seat, folder("C"));
            assert_eq!(called, CallVerdict::Accepted);
        }
    }
}

/// 受けたイベントの名前のうち、起動・切り替え・「呼ぶ」・周りへの知らせに当たるもの。
fn told(rig: &SwitchRig, folder: &str) -> Vec<String> {
    let calls = rig.calls(folder).concat().into_iter();
    calls
        .map(|call| match call {
            RecordedCall::Get { id, .. } | RecordedCall::Notify { id, .. } => id,
            RecordedCall::Unload => "unload".to_owned(),
        })
        .filter(|id| {
            id == "unload"
                || ["OnBoot", "OnGhostC", "OnOtherGhost"]
                    .iter()
                    .any(|head| id.starts_with(head))
        })
        .collect()
}

/// 起きていない相手は、表示中のゴーストを出したまま隠れて起き、トークの切れ目で起動の台詞と一緒に出る。
/// 前のゴーストは降りずに隠れる。切り替えの道は「呼ぶ」のイベントを 1 つも送らない。
#[test]
fn sleeping_ghost_boots_hidden_and_takes_the_display_with_its_boot_script() {
    // B は名簿に載らない検査用の入口で起きている。
    const LINEUP: &str = "A|C";
    for cause in CAUSES {
        let (mut rig, a, b) = sleeping(ghost(r"\0hello\e", &[]));
        admit_at(&rig.world, a, &start(90, "A", StartKind::Replacing));

        request(&mut rig, a, cause, SwitchVerdict::DisplaySwitched);
        let booted = run(&mut rig, |rig| {
            seat_running(&rig.world, "C", None).is_some()
        });
        assert!(booted, "{cause:?}");
        let c = seat_running(&rig.world, "C", None).expect("C の席");
        let held = rig.wait_for(|| {
            let board = board(&rig.world);
            board
                .key_at(c)
                .is_some_and(|key| board.held_by(key).is_some())
        });
        tick(&mut rig.world);
        let during = (displayed_seat(&rig.world), is_hidden(&rig.world, c));

        {
            let mut board = board(&rig.world);
            let key = board.key_at(a).expect("結んだ鍵");
            assert!(board.ended(key, TalkId(90), dola::now()));
        }
        let events = tick(&mut rig.world);
        let after = (displayed_seat(&rig.world), is_hidden(&rig.world, a));
        let played = play_out(&rig, c);
        let spread = run(&mut rig, |rig| {
            told(rig, "B").contains(&"OnOtherGhostBooted".to_owned())
                && read_last_ghost(&rig.app_dir()).as_deref() == Some(LINEUP)
        });
        // 知らせは席ごとの kanade へ送られる。状態の答えを待てば、全部の席の SHIORI へ届いている。
        assert!([a, b, c].iter().all(|&seat| until_idle(&rig, seat)));
        let remembered = [read_last_ghost, read_session_mark].map(|read| read(&rig.app_dir()));
        let told = ["A", "B", "C"].map(|folder| told(&rig, folder));
        let left = seats(&rig.world);
        let origin = seat_origin(&rig.world, c);
        finish(&mut rig);

        assert!(held && played, "{cause:?}");
        assert_eq!(
            during,
            (Some(a), true),
            "{cause:?}: 起きるまで A が出たまま"
        );
        assert_eq!(after, (Some(c), true), "{cause:?}");
        assert_eq!(left, [a, b, c]);
        assert_eq!(
            named(
                &events,
                "ghost_swap_switched",
                ["from_seat", "to_seat", "cause"]
            ),
            [some([
                &a.to_string(),
                &c.to_string(),
                &format!("{cause:?}")
            ])]
        );
        assert_eq!(
            named(&events, "ghost_swap_released", ["seat"]),
            [some([&c.to_string()])]
        );
        assert!(
            spread,
            "{cause:?}: 周りへの知らせ {told:?}・最後に使ったゴースト {remembered:?}"
        );
        assert_eq!(
            remembered.each_ref().map(Option::as_deref),
            [Some(LINEUP); 2],
            "{cause:?}: 最後に使ったゴーストと起動中の印の並び"
        );
        let (a_told, c_told, want_origin): (&[&str], &[&str], _) = match cause {
            SwitchCause::GhostSwitch => (
                &["OnBoot", "OnOtherGhostBooted"],
                &["OnBoot"],
                GhostSeatOrigin::Startup,
            ),
            _ => (
                &["OnBoot", "OnGhostCalling", "OnGhostCallComplete"],
                &["OnGhostCalled", "OnBoot"],
                GhostSeatOrigin::Called,
            ),
        };
        assert_eq!(told[0], a_told, "{cause:?}");
        assert_eq!(told[1], ["OnBoot", "OnOtherGhostBooted"], "{cause:?}");
        assert_eq!(told[2], c_told, "{cause:?}");
        assert_eq!(origin, Some(want_origin));
    }
}

/// 起こせなければ席も増えず表示も替わらず、表示中のゴーストは話し続けられる。
#[test]
fn failed_boot_leaves_the_display_and_the_ghost_alone() {
    for cause in CAUSES {
        let (mut rig, a, b) = sleeping(FakeShiori::WiringFail);

        let (failed, events) = capture(|| {
            request(&mut rig, a, cause, SwitchVerdict::BootFailed);
            run(&mut rig, |rig| {
                in_seat_map::<CallInFlight>(&rig.world, a).is_none()
            })
        });
        tick(&mut rig.world);
        let left = (displayed_seat(&rig.world), seats(&rig.world));
        let (talks, _) = admit_at(&rig.world, a, &start(90, "A", StartKind::WhenIdle));
        assert!(until_idle(&rig, a));
        let a_told = told(&rig, "A");
        finish(&mut rig);

        assert!(failed, "{cause:?}");
        assert_eq!(left, (Some(a), vec![a, b]), "{cause:?}");
        assert_eq!(talks, Admission::Pass);
        assert!(
            !a_told
                .iter()
                .any(|id| id == "unload" || id.starts_with("OnGhostChang"))
        );
        assert_eq!(
            named(&events, "ghost_call_failed", ["caller", "reason"]),
            [some([&a.to_string(), "boot_failed"])],
            "{cause:?}"
        );
        assert_eq!(
            named(&events, "extra_seat_boot_failed", ["reason"]).len(),
            1
        );
    }
}

/// 席 `from` に、C の写しを待つ途中の控えを置く。戻りへ送ると写しが終わる。
fn copying(world: &mut World, from: GhostSeatId, purpose: CallPurpose, dir: PathBuf) -> Copying {
    let (copied, answer) = mpsc::channel();
    let flight = CallInFlight {
        purpose,
        target: CallTarget {
            dir: dir.clone(),
            folder: "C".into(),
            name: "C".into(),
            sakura_name: None,
        },
        caller: CallerFace {
            folder: "A".into(),
            name: "A".into(),
            sakura_name: String::new(),
            dir: "ghost/A".into(),
        },
        origin: ChangeOrigin::Manual,
        gap: CallGap::NotRaised,
        copy: SwitchCopy::Running(answer),
    };
    put_in_seat_map(world, from, flight);
    Copying { copied, dir }
}

struct Copying {
    copied: mpsc::Sender<PathBuf>,
    dir: PathBuf,
}

impl Copying {
    fn done(self) {
        self.copied.send(self.dir).expect("控えが待っている");
    }
}

/// 写しを待つ間に、モードを切る・表示中が替わる・求めた席が終わる・全員の終了に入ると、切り替え先を起こさずに
/// 理由を記録する。何も起きなければ待ち続ける。
#[test]
fn losing_the_display_while_copying_cancels_the_switch() {
    type Interrupt = fn(&mut World, GhostSeatId, GhostSeatId);
    let interrupts: [(Option<&str>, Interrupt); 5] = [
        (None, |_, _, _| {}),
        (Some("mode_left"), |world, a, _| {
            assert!(!toggle(world, a));
        }),
        (Some("not_displayed"), |world, a, b| {
            assert!(!toggle(world, a));
            assert!(toggle(world, b));
        }),
        (Some("closing"), |world, a, _| request_close(world, a, 0)),
        (Some("closing"), |world, _, _| begin_app_ending(world)),
    ];
    for (reason, interrupt) in interrupts {
        let (mut world, [a, b]) = on_with(&clock(), ["A", "B"]);
        world.init_resource::<SeatClosing>();
        let copy = copying(&mut world, a.id, CallPurpose::GhostSwap, "ghost/C".into());
        interrupt(&mut world, a.id, b.id);
        let _unfinished = if reason.is_some() {
            copy.done();
            None
        } else {
            Some(copy)
        };

        let (ended, events) = capture(|| advance(&mut world, a.id));

        assert_eq!(ended, reason.map(Err));
        let waiting = in_seat_map::<CallInFlight>(&world, a.id).is_some();
        assert_eq!(waiting, reason.is_none());
        let cancelled = named(&events, "ghost_call_cancelled", ["caller", "reason"]);
        let want = reason.map(|reason| some([&a.id.to_string(), reason]));
        assert_eq!(cancelled, Vec::from_iter(want));
        assert_eq!(seats(&world), [a.id, b.id]);
    }
}

/// 呼ぶ手順の途中でモードを切れば、呼ばれたゴーストは今までどおり並んで出る。表示中が別の席へ替わっていれば
/// 隠れたまま起き、表示は替わらずに断りが記録される。
#[test]
fn called_ghost_still_boots_after_the_display_moved_on() {
    for moved in [false, true] {
        let (mut rig, a, b) = sleeping(ghost("", &[]));
        let dir = rig.root.ghost_dir("C");
        let copy = copying(&mut rig.world, a, CallPurpose::Call, dir);
        assert!(!toggle(&mut rig.world, a));
        if moved {
            assert!(toggle(&mut rig.world, b));
        }
        copy.done();

        let (booted, events) = capture(|| advance(&mut rig.world, a));
        tick(&mut rig.world);
        let displayed = displayed_seat(&rig.world);
        let c = seat_running(&rig.world, "C", None).expect("C の席");
        let hidden = is_hidden(&rig.world, c);
        finish(&mut rig);

        assert_eq!(booted, Some(Ok(c)));
        assert_eq!((displayed, hidden), (moved.then_some(b), moved));
        let refused = some([&a.to_string(), "A", "GhostCall", "not_displayed"]);
        assert_eq!(refusals(&events), Vec::from_iter(moved.then_some(refused)));
    }
}

/// 起こす途中に重ねた切り替えは、先の控えを置き換えずに断る。
#[test]
fn switch_while_another_ghost_is_being_booted_is_busy() {
    let (mut rig, a, _) = sleeping(ghost("", &[]));
    let dir = rig.root.ghost_dir("C");
    let copy = copying(&mut rig.world, a, CallPurpose::GhostSwap, dir);

    let (verdict, events) = capture(|| ask(&mut rig.world, a, folder("C")));
    copy.done();
    let booted = advance(&mut rig.world, a);
    finish(&mut rig);

    assert_eq!(verdict, SwitchVerdict::Busy);
    let busy = named(&events, "ghost_switch_busy", ["seat", "reason"]);
    assert_eq!(busy, [some([&a.to_string(), "call_in_flight"])]);
    assert!(matches!(booted, Some(Ok(_))), "先の控えで起きる");
}
