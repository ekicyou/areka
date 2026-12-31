//! 2 体の World で、片方の席の切り替え・読み直しがもう片方の席を変えないことと、席の名前の書き直しの兄弟テスト。
//!
//! A は切替の土台（[`SwitchRig`]）の最初の席、B は検査用の入口で起こした 2 つ目の席（どちらも偽の SHIORI）。

use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use areka_interface::seat_ghost::seat_ghost;
use std::path::Path;
use std::sync::mpsc;

use areka_interface::reload_in_flight::{
    DescriptParts, ReloadInFlight, ReloadOrigin, ReloadTarget,
};
use areka_interface::skin::SkinKind;
use areka_kanade::CloseReason;
use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, GhostSeatNames, in_seat_map, put_in_seat_map,
};
use areka_placement::seat_windows::seat_windows_epoch;
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::skin_switch::SkinSwitchInFlight;
use areka_runtime::spine::{Progress, RecordedCall, run_bounded_watching};
use log_capture_kit::capture;

use super::boot_event_tests::running_a;
use super::{GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch_with, switch_in_flight};
use crate::ghost_seat_extra::boot_extra_seat;
use crate::ghost_seats_pair_test_support::spawn_seat_windows_for_test;
use crate::ghost_seats_test_support::first_seat;
use crate::ghost_session::GhostSeats;
use crate::ghost_session::shell_balloon_switch_session_lap_test_support::kinds;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use crate::other_ghost_notice::changed_refs;
use crate::reload::{ReloadRequest, ReloadVerdict, request_reload};
use crate::seat_arrival::{ArrivalPending, GhostFace};
use crate::shell_balloon_switch::{
    SkinOrigin, SkinRequest, SkinSpec, SkinVerdict, request_skin_switch,
};
use areka_kanade::ChangeOrigin;

/// A の台本（shiori の読み直しの `OnDestroy` と、ghost の読み直しの `OnGhostChanged` に応える）。
fn a_script() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| {
        standard_script(r"\0A\e")
            .notify("OnDestroy", Ok(()))
            .get("OnGhostChanged", Ok(Some(r"\0A\e".to_owned())))
            .get("OnGhostChanging", Ok(None))
    }))
}

fn b_script() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| {
        standard_script(r"\0B\e")
            .get("OnOtherGhostChanged", Ok(None))
            .get("OnOtherGhostChanged", Ok(None))
    }))
}

fn booted(rig: &SwitchRig, folder: &str) -> bool {
    rig.calls(folder).last().is_some_and(|calls| {
        calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == "basewareversion"))
    })
}

/// A を定常に着かせ、B を 2 つ目の席として起こした足場。
fn pair() -> (SwitchRig, GhostSeatId, GhostSeatId) {
    let mut rig = running_a(vec![("A", a_script()), ("B", b_script())]);
    let a = first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(
        &mut rig.world,
        &b_dir,
        crate::ghost_session::GhostSeatOrigin::TestEntry,
    )
    .expect("B を起こす");
    assert!(rig.pump_until(|rig| booted(rig, "B")), "B が起きない");
    spawn_seat_windows_for_test(&mut rig.world, a, &[0, 1], "A");
    spawn_seat_windows_for_test(&mut rig.world, b, &[0, 1], "B");
    (rig, a, b)
}

/// B の台本（SHIORI の呼出列）・窓を閉じた回数・実行系が動いているか。
type SeatView = (Vec<Vec<String>>, Option<u64>, bool);

fn b_view(rig: &SwitchRig, b: GhostSeatId) -> SeatView {
    (
        rig.calls("B").iter().map(|c| kinds(c)).collect(),
        seat_windows_epoch(&rig.world, b),
        seat_ghost(&rig.world, b).is_some_and(|s| s.runtime().is_some()),
    )
}

/// `folder` の最後の起動が受けた `OnOtherGhostChanged` の Reference。
fn other_ghost_changed(rig: &SwitchRig, folder: &str) -> Vec<Vec<String>> {
    rig.calls(folder)
        .last()
        .into_iter()
        .flatten()
        .filter_map(|c| match c {
            RecordedCall::Get { id, references } if id == "OnOtherGhostChanged" => {
                Some(references.clone())
            }
            _ => None,
        })
        .collect()
}

/// [`b_view`] から `OnOtherGhostChanged` を除いた形（届く時点は台詞の時計しだい）。
fn b_view_without_notice(rig: &SwitchRig, b: GhostSeatId) -> SeatView {
    let (calls, epoch, alive) = b_view(rig, b);
    let calls = calls
        .into_iter()
        .map(|boot| {
            boot.into_iter()
                .filter(|kind| !kind.contains("OnOtherGhostChanged"))
                .collect()
        })
        .collect();
    (calls, epoch, alive)
}

fn shell_of(rig: &SwitchRig, seat: GhostSeatId) -> String {
    seat_ghost(&rig.world, seat)
        .and_then(|s| s.current_shell_folder())
        .expect("今のシェル")
}

/// 席のセッションを取り出して有界に降ろす。
fn shut_down(rig: &mut SwitchRig, seat: GhostSeatId) -> bool {
    let Some(session) = take_seat_session_for_test(&mut rig.world, seat) else {
        return true;
    };
    let (session, _wiring) = session.into_sendable_for_test();
    let (tx, rx) = mpsc::channel();
    let probe = rig.progress_probe();
    run_bounded_watching(
        "席のゴーストを降ろす",
        Progress::Count(&probe),
        move || {
            let _ = tx.send(
                session
                    .into_inner()
                    .shutdown(CloseReason::User { scope: 0 })
                    .is_ok(),
            );
        },
    );
    rx.recv().unwrap_or(false)
}

fn shut_down_pair(rig: &mut SwitchRig, a: GhostSeatId, b: GhostSeatId) {
    let down = (shut_down(rig, b), shut_down(rig, a));
    assert_eq!(down, (true, true), "B・A を降ろせる");
}

fn reload(rig: &mut SwitchRig, seat: GhostSeatId, target: ReloadTarget) -> ReloadVerdict {
    request_reload(
        &mut rig.world,
        seat,
        ReloadRequest {
            target,
            origin: ReloadOrigin::Script,
            notes: DescriptNotes::default(),
        },
    )
}

/// A が 2 回目に起き、A の切替の予約と読み直しの印が下りた（定常到達）。
fn a_reloaded(rig: &SwitchRig, a: GhostSeatId) -> bool {
    rig.exit_requested()
        || (rig.calls("A").len() == 2
            && switch_in_flight(&rig.world, a).is_none()
            && in_seat_map::<ReloadInFlight>(&rig.world, a).is_none())
}

/// （判定・届いた・終了の指示）・A の窓を閉じた回数の前後・B の前後。
type ReloadWatch = (
    (ReloadVerdict, bool, bool),
    (Option<u64>, Option<u64>),
    (SeatView, SeatView),
);

/// A の `target` の読み直しを終わりまで回して見る。
fn reload_a_and_watch_b(target: ReloadTarget) -> ReloadWatch {
    let (mut rig, a, b) = pair();
    let b_before = b_view(&rig, b);
    let a_epoch = seat_windows_epoch(&rig.world, a);

    let (flow, events) = capture(|| {
        let verdict = reload(&mut rig, a, target);
        (verdict, rig.pump_talking_until(|rig| a_reloaded(rig, a)))
    });
    let exited = rig.exit_requested();
    let a_epoch_after = seat_windows_epoch(&rig.world, a);
    let b_after = b_view(&rig, b);
    shut_down_pair(&mut rig, a, b);
    assert!(
        flow.1,
        "A の読み直しが終わらない: {:?}",
        events.iter().map(|e| e.message()).collect::<Vec<_>>()
    );
    (
        (flow.0, flow.1, exited),
        (a_epoch, a_epoch_after),
        (b_before, b_after),
    )
}

/// A の `\![reload,shiori]` は A の実行系だけを組み直し、B の台本・窓・SHIORI に触れない。
#[test]
fn a_shiori_reload_leaves_b_alone() {
    let (flow, a_epochs, (b_before, b_after)) = reload_a_and_watch_b(ReloadTarget::Shiori);

    assert_eq!(flow, (ReloadVerdict::Accepted, true, false));
    assert_eq!(
        a_epochs.0, a_epochs.1,
        "shiori の読み直しは A の窓も閉じない"
    );
    assert_eq!(b_after, b_before, "B の台本・窓・SHIORI");
}

/// A の `\![reload,ghost]` は A の窓だけを閉じて起こし直し、B の台本・窓・SHIORI に触れない。
///
/// # 非空虚性
/// A の窓を閉じた回数が進むこと（閉じる道を通った）を同じテストで見る。
#[test]
fn a_ghost_reload_closes_only_a_windows_and_leaves_b_alone() {
    let (flow, a_epochs, (b_before, b_after)) = reload_a_and_watch_b(ReloadTarget::Ghost);

    assert_eq!(flow, (ReloadVerdict::Accepted, true, false));
    assert_ne!(a_epochs.0, a_epochs.1, "A の窓は閉じて作り直す");
    assert_eq!(b_after, b_before, "B の台本・窓・SHIORI");
}

/// 席の今のシェル・バルーンのフォルダ名。
fn current_skins(rig: &SwitchRig, seat: GhostSeatId) -> (String, String) {
    let shell = seat_ghost(&rig.world, seat)
        .and_then(|s| s.current_shell_folder())
        .expect("今のシェル");
    let balloon = crate::ghost_session::seat_current(&rig.world, seat)
        .and_then(|c| c.balloon.folder.clone())
        .expect("今のバルーン");
    (shell, balloon)
}

fn skin(rig: &mut SwitchRig, seat: GhostSeatId, kind: SkinKind, folder: &str) -> SkinVerdict {
    request_skin_switch(
        &mut rig.world,
        seat,
        SkinRequest {
            kind,
            target: SkinSpec::Folder(folder.to_owned()),
            origin: SkinOrigin::Script { raise_event: false },
        },
    )
}

fn skin_switching(rig: &SwitchRig, seat: GhostSeatId) -> bool {
    in_seat_map::<SkinSwitchInFlight>(&rig.world, seat).is_some()
}

/// A のシェルの切り替えは A の席にだけ印を立て、B の台本・窓・SHIORI に触れない。A の最中に B の
/// バルーンの切り替えは通り、A の 2 つ目の切り替えは A の印で断られる。
#[test]
fn a_shell_switch_leaves_b_alone_and_b_switch_goes_through_meanwhile() {
    let (mut rig, a, b) = pair();
    let (a_shell, a_balloon) = current_skins(&rig, a);
    let (_, b_balloon) = current_skins(&rig, b);
    let b_before = b_view(&rig, b);

    let a_verdict = skin(&mut rig, a, SkinKind::Shell, &a_shell);
    let b_after_a = b_view(&rig, b);
    let marks_after_a = (skin_switching(&rig, a), skin_switching(&rig, b));
    let b_verdict = skin(&mut rig, b, SkinKind::Balloon, &b_balloon);
    let a_again = skin(&mut rig, a, SkinKind::Balloon, &a_balloon);
    let marks = (skin_switching(&rig, a), skin_switching(&rig, b));
    shut_down_pair(&mut rig, a, b);

    assert_eq!(
        (a_verdict, marks_after_a, b_verdict, a_again, marks),
        (
            SkinVerdict::Accepted,
            (true, false),
            SkinVerdict::Accepted,
            SkinVerdict::Busy,
            (true, true),
        ),
        "A の受理・その後の印（A・B）・B の受理・A の 2 つ目・印（A・B）"
    );
    assert_eq!(b_after_a, b_before, "B の台本・窓・SHIORI");
}

/// B の席に求めたシェルの切り替えは B の席で始まり、A の台本・窓・印に触れない。
#[test]
fn shell_switch_requested_for_b_starts_on_b_only() {
    let (mut rig, a, b) = pair();
    let (b_shell, _) = current_skins(&rig, b);
    let a_view = |rig: &SwitchRig| {
        (
            rig.calls("A").iter().map(|c| kinds(c)).collect::<Vec<_>>(),
            seat_windows_epoch(&rig.world, a),
        )
    };
    let a_before = a_view(&rig);

    let verdict = skin(&mut rig, b, SkinKind::Shell, &b_shell);
    let marks = (skin_switching(&rig, a), skin_switching(&rig, b));
    let a_after = a_view(&rig);
    shut_down_pair(&mut rig, a, b);

    assert_eq!(
        (verdict, marks),
        (SkinVerdict::Accepted, (false, true)),
        "B の受理・印（A・B）"
    );
    assert_eq!(a_after, a_before, "A の台本・窓");
}

/// B の台本の `\![change,balloon,…]` は B の席で切り替えを始め、A の席に印を立てない。
#[test]
fn script_balloon_change_on_b_starts_on_b_only() {
    let b_boot = FakeShiori::Scripted(Box::new(|| {
        standard_script(r"\0B\![change,balloon,ペアのバルーン]\e")
    }));
    let mut rig = running_a(vec![("A", a_script()), ("B", b_boot)]);
    rig.add_balloon_copy("pair-balloon", "ペアのバルーン");
    let a = first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(
        &mut rig.world,
        &b_dir,
        crate::ghost_session::GhostSeatOrigin::TestEntry,
    )
    .expect("B を起こす");
    spawn_seat_windows_for_test(&mut rig.world, b, &[0, 1], "B");

    let mut now = rig.frame_time();
    let started = rig.pump_input_until(|rig| {
        now = now + dola::TimeSpan::from_millis(100);
        if let Some(dispatcher) = seat_ghost(&rig.world, b).and_then(|s| s.dispatcher()) {
            let _ = dispatcher.send(areka_ghost::dispatcher::DispatcherMsg::Tick { now });
        }
        skin_switching(rig, a) || skin_switching(rig, b)
    });
    let marks = (skin_switching(&rig, a), skin_switching(&rig, b));
    shut_down_pair(&mut rig, a, b);

    assert!(started, "どの席でも切り替えが始まらない");
    assert_eq!(marks, (false, true), "印（A・B）");
}

/// A のバルーンの切り替えは B の台本・窓・SHIORI に触れず、A の最中に B の読み直しは始まる。
#[test]
fn a_balloon_switch_leaves_b_alone_and_b_reload_starts_meanwhile() {
    let (mut rig, a, b) = pair();
    let (_, a_balloon) = current_skins(&rig, a);
    let b_before = b_view(&rig, b);

    let a_verdict = skin(&mut rig, a, SkinKind::Balloon, &a_balloon);
    let b_after_a = b_view(&rig, b);
    let b_marked_after_a = skin_switching(&rig, b);
    let b_reload = reload(&mut rig, b, ReloadTarget::Balloon);
    let b_reloading = in_seat_map::<ReloadInFlight>(&rig.world, b).is_some();
    shut_down_pair(&mut rig, a, b);

    assert_eq!(
        (a_verdict, b_marked_after_a, b_reload, b_reloading),
        (SkinVerdict::Accepted, false, ReloadVerdict::Accepted, true),
        "A の受理・B の印・B の読み直しの判定・B の読み直しの印"
    );
    assert_eq!(b_after_a, b_before, "B の台本・窓・SHIORI");
}

fn seat_names(rig: &SwitchRig, seat: GhostSeatId) -> Option<(String, String)> {
    let entity = rig.world.resource::<GhostSeatIndex>().entity(seat)?;
    rig.world
        .get::<GhostSeatNames>(entity)
        .map(|n| (n.name.clone(), n.sakura_name.clone()))
}

/// ゴーストの切り替えは席の識別子を保ち、席の名前を切替先の名前へ書き直す。
#[test]
fn ghost_switch_keeps_the_seat_and_renames_it() {
    let a = FakeShiori::Scripted(Box::new(|| standard_script(r"\0A\![change,ghost,B]\e")));
    let b = FakeShiori::Scripted(Box::new(|| {
        standard_script(r"\0B\e").get("OnGhostChanged", Ok(None))
    }));
    let mut rig = running_a(vec![("A", a), ("B", b)]);
    let seat = first_seat(&rig.world).expect("A の席");
    let before = seat_names(&rig, seat);

    let switched = rig.pump_talking_until(|rig| {
        rig.exit_requested()
            || (!rig.calls("B").is_empty() && switch_in_flight(&rig.world, seat).is_none())
    });
    let observed = (
        switched,
        rig.exit_requested(),
        first_seat(&rig.world),
        seat_names(&rig, seat),
    );
    assert!(rig.shutdown());

    assert_eq!(before, Some(("A".to_owned(), "Aのさくら".to_owned())));
    assert_eq!(
        observed,
        (
            true,
            false,
            Some(seat),
            Some(("B".to_owned(), "Bのさくら".to_owned()))
        ),
        "届いた・終了の指示・席の識別子・席の名前"
    );
}

/// `\![reload,descript,ghost]` は読み直した descript の名前で席の名前を書き直す。
#[test]
fn descript_reload_rewrites_the_seat_names() {
    let mut rig = running_a(vec![("A", a_script())]);
    let seat = first_seat(&rig.world).expect("A の席");
    let root = seat_ghost(&rig.world, seat)
        .map(|s| s.ghost_dir().to_path_buf())
        .expect("A のフォルダ");
    rename_in_descript(&root, "A2");

    let verdict = reload(
        &mut rig,
        seat,
        ReloadTarget::Descript(DescriptParts {
            ghost: true,
            shell: false,
            balloon: false,
        }),
    );
    let names = seat_names(&rig, seat);
    assert!(rig.shutdown());

    assert_eq!(
        (verdict, names),
        (
            ReloadVerdict::Accepted,
            Some(("A2".to_owned(), "A2のさくら".to_owned()))
        )
    );
}

fn rename_in_descript(root: &Path, name: &str) {
    let path = root.join("ghost").join("master").join("descript.txt");
    let text = std::fs::read_to_string(&path).expect("descript は UTF-8");
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with("name,") {
                format!("name,{name}")
            } else if line.starts_with("sakura.name,") {
                format!("sakura.name,{name}のさくら")
            } else {
                line.to_owned()
            }
        })
        .collect();
    std::fs::write(&path, lines.join("\r\n")).expect("descript を書き換える");
}

fn c_script() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| {
        standard_script(r"\0C\e").get("OnGhostChanged", Ok(None))
    }))
}

/// 目録に C を足し、A を定常に、B を 2 つ目の席として起こした足場。
fn trio() -> (SwitchRig, GhostSeatId, GhostSeatId) {
    let mut rig = running_a(vec![
        ("A", a_script()),
        ("B", b_script()),
        ("C", c_script()),
    ]);
    rig.add_ghost_copy("C");
    rig.plant_boot_record("C");
    let a = first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(
        &mut rig.world,
        &b_dir,
        crate::ghost_session::GhostSeatOrigin::TestEntry,
    )
    .expect("B を起こす");
    assert!(rig.pump_until(|rig| booted(rig, "B")), "B が起きない");
    (rig, a, b)
}

/// A の席の切替の要求（乱数は `pick`）と、そのときの記録。
fn switch_a(
    rig: &mut SwitchRig,
    a: GhostSeatId,
    ghost: GhostSpec,
    origin: ChangeOrigin,
    pick: impl FnOnce(usize) -> usize,
) -> (SwitchVerdict, Vec<log_capture_kit::CapturedEvent>) {
    capture(|| {
        request_ghost_switch_with(
            &mut rig.world,
            a,
            SwitchRequest {
                ghost,
                raise_event: true,
                origin,
                boot_event: None,
            },
            pick,
            &mut None,
            &mut areka_ghost::catalog_roots::list_ghosts,
        )
    })
}

/// A の席が切替を終えるまで回し、A の席の名前を返す。
fn finish_switch(rig: &mut SwitchRig, a: GhostSeatId) -> Option<(String, String)> {
    let switched = rig.pump_talking_until(|rig| {
        rig.exit_requested()
            || (!rig.calls("C").is_empty() && switch_in_flight(&rig.world, a).is_none())
    });
    assert!(switched && !rig.exit_requested(), "A の席が C へ切り替わる");
    seat_names(rig, a)
}

/// 2 体が動いている間も、台本からもメニューからも A の席だけを切り替え、B を止めない。
#[test]
fn ghost_switch_goes_through_on_one_seat_while_two_seats_run() {
    for origin in [ChangeOrigin::Automatic, ChangeOrigin::Manual] {
        let (mut rig, a, b) = trio();
        let b_before = b_view_without_notice(&rig, b);

        let (verdict, _) = switch_a(
            &mut rig,
            a,
            GhostSpec::Folder("C".to_owned()),
            origin,
            |_| 0,
        );
        let names = finish_switch(&mut rig, a);
        let observed = (
            verdict,
            names,
            first_seat(&rig.world),
            b_view_without_notice(&rig, b) == b_before,
        );
        shut_down_pair(&mut rig, a, b);

        assert_eq!(
            observed,
            (
                SwitchVerdict::Accepted,
                Some(("C".to_owned(), "Cのさくら".to_owned())),
                Some(a),
                true,
            ),
            "{origin:?}: 判定・A の席の名前・A の席の識別子・B が変わらない"
        );
    }
}

/// 切替先がほかの席で動いていれば、台本からもメニューからも断って理由つきで 1 行だけ記録し、何も送らない。
#[test]
fn ghost_switch_to_a_ghost_running_in_another_seat_is_refused() {
    for (origin, ghost) in [
        (ChangeOrigin::Automatic, GhostSpec::Name("B".to_owned())),
        (ChangeOrigin::Manual, GhostSpec::Folder("B".to_owned())),
    ] {
        let (mut rig, a, b) = pair();
        let a_calls = rig.calls("A").len();
        let b_before = b_view(&rig, b);

        let (verdict, events) = switch_a(&mut rig, a, ghost, origin, |_| 0);
        let refused: Vec<_> = events
            .iter()
            .filter(|e| e.field_str("event") == Some("ghost_switch_refused"))
            .map(|e| {
                (
                    e.field("seat").map(str::to_owned),
                    e.field("other_seat").map(str::to_owned),
                    e.field_str("reason").map(str::to_owned),
                )
            })
            .collect();
        let observed = (
            verdict,
            refused,
            switch_in_flight(&rig.world, a).is_some(),
            rig.calls("A").len() == a_calls,
            seat_names(&rig, a),
            b_view(&rig, b) == b_before,
        );
        shut_down_pair(&mut rig, a, b);

        assert_eq!(
            observed,
            (
                SwitchVerdict::RunningInOtherSeat { seat: b },
                vec![(
                    Some(a.to_string()),
                    Some(b.to_string()),
                    Some("running_in_other_seat".to_owned())
                )],
                false,
                true,
                Some(("A".to_owned(), "Aのさくら".to_owned())),
                true,
            ),
            "{origin:?}: 判定・記録（席・ほかの席・理由）・予約・A へ何も送らない・A の名前・B が変わらない"
        );
    }
}

/// ほかの席の B が目録の B と別の場所の写しから起きていても、フォルダ名が同じなので同じゴーストとして断る。
#[test]
fn ghost_switch_to_a_copy_running_elsewhere_is_refused_by_folder_name() {
    let mut rig = running_a(vec![("A", a_script()), ("B", b_script())]);
    let a = first_seat(&rig.world).expect("A の席");
    let catalog_b = rig.root.ghost_dir("B");
    let copy_b = catalog_b
        .parent()
        .and_then(Path::parent)
        .expect("根")
        .join("copy")
        .join("B");
    crate::ghost_switch_test_support::copy_tree(&catalog_b, &copy_b, None);
    let b = boot_extra_seat(
        &mut rig.world,
        &copy_b,
        crate::ghost_session::GhostSeatOrigin::TestEntry,
    )
    .expect("写しの B を起こす");
    assert!(rig.pump_until(|rig| booted(rig, "B")), "B が起きない");

    let (verdict, _) = switch_a(
        &mut rig,
        a,
        GhostSpec::Folder("B".to_owned()),
        ChangeOrigin::Manual,
        |_| 0,
    );
    let pending = switch_in_flight(&rig.world, a).is_some();
    if !pending {
        shut_down_pair(&mut rig, a, b);
    }

    assert_eq!(
        (verdict, pending),
        (SwitchVerdict::RunningInOtherSeat { seat: b }, false),
        "判定・予約"
    );
}

/// `random` はほかの席で動いているゴーストを候補から外す（乱数が先頭を引いても B を選ばない）。
#[test]
fn random_skips_a_ghost_running_in_another_seat() {
    let (mut rig, a, b) = trio();

    let (verdict, events) = switch_a(
        &mut rig,
        a,
        GhostSpec::Name("random".to_owned()),
        ChangeOrigin::Automatic,
        |_| 0,
    );
    let resolved: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("ghost_switch_resolved"))
        .map(|e| e.field("to").map(str::to_owned))
        .collect();
    let names = finish_switch(&mut rig, a);
    shut_down_pair(&mut rig, a, b);

    assert_eq!(
        (verdict, resolved, names),
        (
            SwitchVerdict::Accepted,
            vec![Some("C".to_owned())],
            Some(("C".to_owned(), "Cのさくら".to_owned()))
        ),
        "判定・解いた先・A の席の名前"
    );
}

/// 交代モードの間の特別な名前は、ほかの席で動いている（隠れている）ゴーストも候補に入れる。
#[test]
fn special_names_include_hidden_ghosts_while_swapping() {
    let (mut rig, a, b) = trio();
    crate::ghost_swap::enter_for_test(&mut rig.world, a);
    super::record_last_installed(&mut rig.world, "B".to_owned());

    let answers = ["random", "sequential", "lastinstalled"].map(|name| {
        let name = GhostSpec::Name(name.to_owned());
        let (verdict, events) = switch_a(&mut rig, a, name, ChangeOrigin::Automatic, |_| 0);
        let resolved = events
            .iter()
            .find(|e| e.field_str("event") == Some("ghost_switch_resolved"))
            .and_then(|e| e.field("to").map(str::to_owned));
        (verdict, resolved)
    });
    shut_down_pair(&mut rig, a, b);

    let hidden = (SwitchVerdict::DisplaySwitched, Some("B".to_owned()));
    assert_eq!(answers, [hidden.clone(), hidden.clone(), hidden]);
}

/// 交代モードの間でも、止まりかけの隠れたゴーストは特別な名前の候補に入らない。
#[test]
fn special_names_leave_out_a_closing_hidden_ghost_while_swapping() {
    let answers = ["random", "sequential", "lastinstalled"].map(|name| {
        let (mut rig, a, b) = trio();
        crate::ghost_swap::enter_for_test(&mut rig.world, a);
        crate::ghost_swap::mark_closing(&rig.world, b);
        super::record_last_installed(&mut rig.world, "B".to_owned());
        let name = GhostSpec::Name(name.to_owned());
        let (verdict, events) = switch_a(&mut rig, a, name, ChangeOrigin::Automatic, |_| 0);
        let resolved = events
            .iter()
            .find(|e| e.field_str("event") == Some("ghost_switch_resolved"))
            .and_then(|e| e.field("to").map(str::to_owned));
        if let Some(c) = crate::ghost_session::seat_running(&rig.world, "C", None) {
            assert!(shut_down(&mut rig, c), "C を降ろせる");
        }
        shut_down_pair(&mut rig, a, b);
        (verdict, resolved)
    });

    let to_c = (SwitchVerdict::DisplaySwitched, Some("C".to_owned()));
    assert_eq!(answers[..2], [to_c.clone(), to_c]);
    assert_eq!(answers[2], (SwitchVerdict::NotFound, None));
}

/// B を降ろすと B の席の受信端に残った知らせだけを B の席の行で汲み、A の席の受信端の知らせは残る。
#[test]
fn taking_b_down_drains_only_b_notices() {
    use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
    use areka_kanade::KanadeNotice;
    use bevy_ecs::world::World;

    let mut world = World::new();
    let mut seat = |name: &str| {
        let (kanade, _kanade_rx) = mpsc::channel();
        let (notice_tx, notices) = mpsc::channel();
        let id = add_seat_for_test(
            &mut world,
            SeatFixture {
                name: name.to_owned(),
                sakura_name: String::new(),
                ghost_dir: Path::new("ghosts").join(name),
                kanade,
                notices,
                scopes: vec![0],
            },
        );
        notice_tx.send(KanadeNotice::Steady).unwrap();
        id
    };
    let (a, b) = (seat("A"), seat("B"));

    let ((), events) = capture(|| super::take_down(&mut world, b));

    let drained: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("seat_notices_discarded"))
        .map(|e| e.field("seat").unwrap_or_default().to_owned())
        .collect();
    let a_left = world
        .non_send::<GhostSeats>()
        .get(a)
        .expect("A の席")
        .notices()
        .try_iter()
        .count();
    assert_eq!(
        (drained, a_left),
        (vec![b.to_string()], 1),
        "汲んだ行の席・A に残る知らせの数"
    );
}

/// 切り替えで降ろした席は 2 つの表から消え、kanade と seriko の送り手が落ちる。
#[test]
fn take_down_drops_both_senders() {
    use crate::ghost_seats_test_support::watched_seriko;
    use crate::ghost_session::{GhostSession, ghost_seats::store_session_for_test};

    let mut world = bevy_ecs::world::World::new();
    let (kanade_tx, kanade) = mpsc::channel();
    let (sink, seriko) = watched_seriko();
    let session = GhostSession::for_test(Some(kanade_tx), Path::new("ghosts").join("A"))
        .with_seriko_sink(sink);
    store_session_for_test(&mut world, GhostSeatId::FIRST, session);

    super::take_down(&mut world, GhostSeatId::FIRST);

    assert!(seat_ghost(&world, GhostSeatId::FIRST).is_none());
    assert!(
        world
            .non_send::<GhostSeats>()
            .get(GhostSeatId::FIRST)
            .is_none()
    );
    assert!(matches!(
        kanade.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
    assert!(seriko.disconnected());
}

/// A の席が切り替わったら、C が起動の台詞を終えた後に B へ `OnOtherGhostChanged` を 1 回だけ送る（C には送らない）。
#[test]
fn a_ghost_switch_tells_the_other_seat_once_the_boot_talk_ends() {
    let (mut rig, a, b) = trio();
    let a_shell = shell_of(&rig, a);

    let (verdict, _) = switch_a(
        &mut rig,
        a,
        GhostSpec::Folder("C".to_owned()),
        ChangeOrigin::Automatic,
        |_| 0,
    );
    finish_switch(&mut rig, a);
    let told = rig.pump_talking_until(|rig| {
        rig.exit_requested() || !other_ghost_changed(rig, "B").is_empty()
    });
    let c_shell = shell_of(&rig, a);
    let observed = (
        verdict,
        told,
        other_ghost_changed(&rig, "B"),
        other_ghost_changed(&rig, "C"),
        in_seat_map::<ArrivalPending>(&rig.world, a).is_none(),
    );
    shut_down_pair(&mut rig, a, b);

    let face = |folder: &str, shell: &str| GhostFace {
        sakura_name: format!("{folder}のさくら"),
        name: folder.to_owned(),
        shell_folder: shell.to_owned(),
    };
    let refs = changed_refs(
        &face("A", &a_shell),
        None,
        &face("C", &c_shell),
        Some(r"\0C\e"),
    );
    assert_eq!(
        observed,
        (SwitchVerdict::Accepted, true, vec![refs], vec![], true),
        "(受理, 届いた, B へ 1 回, C へは送らない, 控えを使い切った)"
    );
}

/// 起動の台詞を終える前に残った切り替わりの控えは、読み直しの起動で捨て、周りへ知らせない。
#[test]
fn a_reload_drops_a_changed_record_left_from_an_unfinished_boot_talk() {
    let plant = |rig: &mut SwitchRig, a: GhostSeatId| {
        put_in_seat_map(
            &mut rig.world,
            a,
            ArrivalPending::Changed {
                prev: GhostFace {
                    sakura_name: "P".to_owned(),
                    name: "P".to_owned(),
                    shell_folder: String::new(),
                },
                script: None,
            },
        );
    };
    for target in [ReloadTarget::Ghost, ReloadTarget::Shiori] {
        let (mut rig, a, b) = pair();
        // A 自身の起動の台詞の終わりを先に使い切らせる（読み直しの前に届く知らせを読み直しの起動と取り違えない）。
        plant(&mut rig, a);
        assert!(
            rig.pump_talking_until(|rig| !other_ghost_changed(rig, "B").is_empty()),
            "{target:?}: A の起動の台詞が終わらない"
        );
        plant(&mut rig, a);

        let (flow, events) = capture(|| {
            let verdict = reload(&mut rig, a, target.clone());
            let done = rig.pump_talking_until(|rig| {
                a_reloaded(rig, a) && in_seat_map::<ArrivalPending>(&rig.world, a).is_none()
            });
            (verdict, done)
        });
        let sent = events
            .iter()
            .filter(|e| e.field_str("event") == Some("other_ghost_notice_sent"))
            .count();
        shut_down_pair(&mut rig, a, b);
        assert_eq!(
            (flow, sent),
            ((ReloadVerdict::Accepted, true), 0),
            "{target:?}: (受理・控えが無くなる, 周りへ送った数)"
        );
    }
}
