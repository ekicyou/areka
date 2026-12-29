//! 切替の写しの決定論テスト。
//!
//! 写しの答えは受信端を自分で組んで送り、届く順をテストが決める（時刻・眠りに頼らない）。
//! 背景のスレッドを走らせる [`start`] の確かめは、受信端で答えを有界に待つ。切替先は
//! 起動入力の作り口の無い World で起こすので、起こす試みは `ghost_switch_boot_failed` で倒れ、
//! その `dir` 欄が「どのフォルダから起こしたか」を答える。根は `target\` の下に掘る。

use crate::ghost_seats_test_support::seat_for_test;
use crate::ghost_seats_test_support::session_for_test;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use std::fs;
use std::sync::mpsc;
use std::time::Duration;

use areka_ghost::{BasewareRoot, BasewareRoots};
use areka_kanade::{ChangeHandoff, ChangeOrigin};
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use wintf::AppExit;

use super::*;
use crate::boot_resolve::boot_resolve_tests::{count_event, events_named};
use crate::ghost_session::GhostSession;
use crate::ghost_switch::{
    GhostSpec, SwitchRequest, SwitchVerdict, accept_switch, request_ghost_switch,
};
use crate::readonly::ReadOnlyRun;
use areka_interface::switch_in_flight::{PrevGhost, SwitchTarget};

/// 書ける根 `user` と実行ファイルの隣の根 `exe`（同梱のゴースト `A`・`B`）。
struct Fixture {
    _tmp: TempPath,
    user: PathBuf,
    exe: PathBuf,
}

impl Fixture {
    fn new(label: &str) -> Self {
        let tmp = TempPath::under_target(label);
        let user = tmp.path().join("user");
        let exe = tmp.path().join("exe");
        fs::create_dir_all(&user).unwrap();
        for folder in ["A", "B"] {
            let master = exe.join("ghost").join(folder).join("ghost").join("master");
            fs::create_dir_all(&master).unwrap();
            fs::write(
                master.join("descript.txt"),
                format!("charset,UTF-8\nname,{folder}\n"),
            )
            .unwrap();
        }
        Self {
            _tmp: tmp,
            user,
            exe,
        }
    }

    fn roots(&self) -> BasewareRoots {
        BasewareRoots::new(vec![
            BasewareRoot::user_root(self.user.clone(), false),
            BasewareRoot::new(self.exe.clone()),
        ])
    }

    fn bundled(&self, folder: &str) -> PathBuf {
        self.exe.join("ghost").join(folder)
    }

    fn copied(&self, folder: &str) -> PathBuf {
        self.user.join("ghost").join(folder)
    }

    /// 今のゴースト `A` から `B` への切替の予約（送り出しの段・見込み `copy`）を据えた World。
    /// 起動入力の作り口は据えない（起こす試みは倒れて `dir` 欄を残す）。
    fn world(&self, copy: SwitchCopy) -> World {
        let mut world = World::new();
        world.insert_non_send(AppExit::new());
        let a = self.bundled("A");
        let mut ctx = crate::reload::test_support::boot_context_named(
            &self.user,
            &BasewareRoot::new(self.exe.clone()),
            "A",
            "X",
        );
        ctx.roots = self.roots();
        world.insert_resource(ctx);
        seat_for_test(&mut world, GhostSession::for_test(None, a.clone()));
        world.put_first_seat_map(SwitchInFlight {
            target: SwitchTarget {
                dir: self.bundled("B"),
                folder: "B".to_owned(),
                name: "B".to_owned(),
                sakura_name: None,
            },
            prev: PrevGhost {
                dir: a,
                name: Some("A".to_owned()),
                sakura_name: None,
                shell_folder: String::new(),
            },
            stage: SwitchStage::SendOff,
            boot_event: None,
            copy,
        });
        world
    }
}

fn handoff() -> ChangeHandoff {
    ChangeHandoff { script: None }
}

/// 最初に起こそうとしたフォルダ（`ghost_switch_boot_failed` の 1 件目の `dir` 欄）。
fn first_boot_dir(events: &[CapturedEvent]) -> Option<String> {
    events_named(events, "ghost_switch_boot_failed")
        .first()
        .and_then(|e| e.field("dir").map(str::to_owned))
}

fn shown(dir: &Path) -> Option<String> {
    Some(dir.display().to_string())
}

fn stage(world: &World) -> Option<SwitchStage> {
    world.first_seat_map::<SwitchInFlight>().map(|f| f.stage)
}

/// 写す要なし: 印の無い並び・書ける根の物・実行ファイルが並びに無い → `None`（スレッドを起こさない）。
#[test]
fn start_without_copy_need_is_none() {
    let f = Fixture::new("switch-copy-none");
    let plain = BasewareRoots::new(vec![BasewareRoot::new(f.exe.clone())]);
    let cases = [
        start(false, &plain, Some(&f.exe), &f.bundled("B")),
        start(false, &f.roots(), Some(&f.exe), &f.copied("B")),
        start(false, &f.roots(), None, &f.bundled("B")),
    ];
    assert!(
        cases.iter().all(|c| matches!(c, SwitchCopy::None)),
        "(印なし・書ける根の物・実行ファイルなし) はどれも None: {cases:?}"
    );
    assert!(!f.copied("B").exists(), "写していない");
}

/// 写す要あり: 背景のスレッドが写し、受信端に写しのフォルダが届く。
#[test]
fn start_copies_on_a_background_thread() {
    let f = Fixture::new("switch-copy-start");
    let SwitchCopy::Running(rx) = start(false, &f.roots(), Some(&f.exe), &f.bundled("B")) else {
        panic!("写し中の見込みになる");
    };
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(30)).unwrap(),
        f.copied("B")
    );
    assert!(
        f.copied("B")
            .join("ghost")
            .join("master")
            .join("descript.txt")
            .is_file(),
        "写しの中身が在る"
    );
}

/// 写す要なし → 切替先のフォルダ（同梱のまま）から起こす。
#[test]
fn no_copy_boots_from_the_target() {
    let f = Fixture::new("switch-copy-asis");
    let mut world = f.world(SwitchCopy::None);

    let ((), events) = capture(|| switch_to(&mut world, GhostSeatId::FIRST, handoff()));

    assert_eq!(
        first_boot_dir(&events),
        shown(&f.bundled("B")),
        "{events:?}"
    );
    assert_eq!(count_event(&events, "ghost_switch_copy_wait"), 0);
}

/// 止まる前に写し終えた: 取り出しの系の先頭の受け取りで `Done` になり、止まった時点でそのまま
/// 写しから起こす（写し待ちを経ない）。
#[test]
fn copied_before_stop_boots_from_the_copy() {
    let f = Fixture::new("switch-copy-before");
    let (tx, rx) = mpsc::channel();
    let mut world = f.world(SwitchCopy::Running(rx));
    tx.send(f.copied("B")).unwrap();

    poll(&mut world);
    let received = matches!(
        &world.first_seat_map::<SwitchInFlight>().expect("席の表に在る").copy,
        SwitchCopy::Done(d) if *d == f.copied("B")
    );
    let ((), events) = capture(|| switch_to(&mut world, GhostSeatId::FIRST, handoff()));

    assert!(received, "受け取りで写し終えたになる");
    assert_eq!(
        (
            count_event(&events, "ghost_switch_copy_wait"),
            first_boot_dir(&events)
        ),
        (0, shown(&f.copied("B"))),
        "(写し待ち・起こしたフォルダ): {events:?}"
    );
}

/// 止まった後に写し終えた: 止まった時点では段を「写し待ち」にして戻り（前のゴーストは降ろさない）、
/// その間の切替の要求は退け、受け取った時点で写しから起こす。
#[test]
fn copied_after_stop_waits_then_boots_from_the_copy() {
    let f = Fixture::new("switch-copy-after");
    let (tx, rx) = mpsc::channel();
    let mut world = f.world(SwitchCopy::Running(rx));

    let ((), stopped) = capture(|| switch_to(&mut world, GhostSeatId::FIRST, handoff()));
    let waiting = (
        stage(&world),
        count_event(&stopped, "ghost_switch_copy_wait"),
        count_event(&stopped, "ghost_switch_down_ms"),
        session_for_test(&world).is_some(),
    );
    poll(&mut world);
    let still = stage(&world);
    let verdict = request_ghost_switch(
        &mut world,
        GhostSeatId::FIRST,
        SwitchRequest {
            ghost: GhostSpec::Folder("A".to_owned()),
            raise_event: false,
            origin: ChangeOrigin::Automatic,
            boot_event: None,
        },
    );
    tx.send(f.copied("B")).unwrap();
    let ((), resumed) = capture(|| poll(&mut world));

    assert_eq!(
        waiting,
        (Some(SwitchStage::CopyWait), 1, 0, true),
        "(段・写し待ちの記録・降ろした・前のゴーストは置き場に居る): {stopped:?}"
    );
    assert_eq!(still, Some(SwitchStage::CopyWait), "答えが無い間は待つ");
    assert_eq!(verdict, SwitchVerdict::Busy, "写し待ちの間の要求は退ける");
    assert_eq!(
        (
            count_event(&resumed, "ghost_switch_down_ms"),
            first_boot_dir(&resumed)
        ),
        (1, shown(&f.copied("B"))),
        "(降ろした・起こしたフォルダ): {resumed:?}"
    );
}

/// 写しの失敗 → 元から: `copy_for_write` は失敗で元のフォルダを答え（書ける根に半端を残さない）、
/// 切替はそれを受け取って同梱のフォルダから起こす。答えずにスレッドが消えたときも元から（error）。
#[test]
fn copy_failure_boots_from_the_original() {
    let f = Fixture::new("switch-copy-fail");
    // 書ける根の `ghost` をファイルにして、写しの置き場を作れなくする。
    fs::write(f.user.join("ghost"), "not a folder").unwrap();
    let SwitchCopy::Running(rx) = start(false, &f.roots(), Some(&f.exe), &f.bundled("B")) else {
        panic!("写し中の見込みになる");
    };
    let answer = rx.recv_timeout(Duration::from_secs(30)).unwrap();

    let (tx, rx) = mpsc::channel();
    let mut world = f.world(SwitchCopy::Running(rx));
    tx.send(answer.clone()).unwrap();
    let ((), failed) = capture(|| switch_to(&mut world, GhostSeatId::FIRST, handoff()));

    let (tx, rx) = mpsc::channel::<PathBuf>();
    drop(tx);
    let mut lost_world = f.world(SwitchCopy::Running(rx));
    let ((), lost) = capture(|| switch_to(&mut lost_world, GhostSeatId::FIRST, handoff()));

    assert_eq!(answer, f.bundled("B"), "失敗は元のフォルダを答える");
    assert!(!f.copied("B").exists(), "半端な写しを残さない");
    assert_eq!(
        first_boot_dir(&failed),
        shown(&f.bundled("B")),
        "{failed:?}"
    );
    assert_eq!(
        (
            count_event(&lost, "ghost_switch_copy_lost"),
            first_boot_dir(&lost)
        ),
        (1, shown(&f.bundled("B"))),
        "{lost:?}"
    );
}

/// 読み取りだけの走り: 写す要があっても写さず、スレッドを起こさず
/// `Done(元のフォルダ)`。書ける根は何も変わらず（写しも `.copy-work` も無い）、`user_data_copy_withheld`
/// が 1 件・`user_data_copied` は 0 件。切替はそのまま同梱のフォルダから起こす。
#[test]
fn readonly_start_withholds_the_copy_and_boots_from_the_original() {
    let f = Fixture::new("switch-copy-readonly");
    let (copy, events) = capture(|| start(true, &f.roots(), Some(&f.exe), &f.bundled("B")));
    let done = matches!(&copy, SwitchCopy::Done(d) if *d == f.bundled("B"));
    let user_tree: Vec<_> = fs::read_dir(&f.user).unwrap().collect();

    let mut world = f.world(copy);
    let ((), switched) = capture(|| switch_to(&mut world, GhostSeatId::FIRST, handoff()));

    assert!(done, "写さずに元のフォルダで写し終えたになる");
    assert!(user_tree.is_empty(), "書ける根は空のまま: {user_tree:?}");
    assert_eq!(
        (
            count_event(&events, "user_data_copy_withheld"),
            count_event(&events, "user_data_copied")
        ),
        (1, 0),
        "(控えた・写した): {events:?}"
    );
    assert_eq!(
        (
            count_event(&switched, "ghost_switch_copy_wait"),
            first_boot_dir(&switched)
        ),
        (0, shown(&f.bundled("B"))),
        "(写し待ち・起こしたフォルダ): {switched:?}"
    );
}

/// 受理（`accept_switch`）は World の [`ReadOnlyRun`] を写しへ渡す: 在れば `Done(切替先)`、無ければ
/// `None`（このプロセスの実行ファイルのフォルダは並びに無いので、どちらも写す要は無い）。
#[test]
fn accept_switch_passes_the_readonly_mark_to_the_copy() {
    let f = Fixture::new("switch-copy-accept-readonly");
    let copy_of = |readonly: bool| {
        let mut world = f.world(SwitchCopy::None);
        world.take_first_seat_map::<SwitchInFlight>();
        let (tx, _rx) = mpsc::channel();
        seat_for_test(&mut world, GhostSession::for_test(Some(tx), f.bundled("A")));
        if readonly {
            world.insert_resource(ReadOnlyRun);
        }
        let target = SwitchTarget {
            dir: f.bundled("B"),
            folder: "B".to_owned(),
            name: "B".to_owned(),
            sakura_name: None,
        };
        let req = SwitchRequest {
            ghost: GhostSpec::Folder("B".to_owned()),
            raise_event: false,
            origin: ChangeOrigin::Automatic,
            boot_event: None,
        };
        let verdict = accept_switch(&mut world, GhostSeatId::FIRST, target, req);
        let copy = world
            .first_seat_map::<SwitchInFlight>()
            .map(|flight| format!("{:?}", flight.copy));
        (verdict, copy)
    };

    assert_eq!(
        copy_of(true),
        (
            SwitchVerdict::Accepted,
            Some(format!("{:?}", SwitchCopy::Done(f.bundled("B"))))
        )
    );
    assert_eq!(
        copy_of(false),
        (
            SwitchVerdict::Accepted,
            Some(format!("{:?}", SwitchCopy::None))
        )
    );
}

/// 写し待ちの段の席 1 へ「終了」を届け、写しの答えを渡して `poll` を回す。`extra` なら席の表へもう 1 席を足す。
/// 返すのは（World・止まった後の段・送った終了の数・`poll` の記録）。
fn close_during_copy_wait(
    f: &Fixture,
    extra: bool,
) -> (World, Option<SwitchStage>, usize, Vec<CapturedEvent>) {
    let (tx, rx) = mpsc::channel();
    let mut world = f.world(SwitchCopy::Running(rx));
    crate::ghost_session::ghost_seats::install(&mut world);
    if extra {
        areka_placement::seat::GhostSeatIndex::allocate(
            &mut world,
            areka_placement::seat::GhostSeatNames {
                name: "C".to_owned(),
                sakura_name: "C".to_owned(),
            },
        );
    }
    let (mouse_tx, mouse_rx) = mpsc::channel();
    world.put_first_seat_map(areka_input::MouseWiring::new(
        mouse_tx,
        areka_input::RegionSource::Mock(|scope, _, _| areka_runtime::hit_region::HitRegion {
            scope,
            region: None,
            surface_point: (0, 0),
        }),
    ));

    crate::ghost_switch::on_ghost_stopped(
        &mut world,
        GhostSeatId::FIRST,
        areka_kanade::KanadeStopped {
            cause: areka_kanade::KanadeStopCause::CloseSilent,
            handoff: Some(handoff()),
            closing_script: None,
        },
    );
    let waiting = stage(&world);
    crate::seat_closing::request_close(&mut world, GhostSeatId::FIRST, 0);
    let sent = mouse_rx.try_iter().count();
    tx.send(f.copied("B")).unwrap();
    let ((), resumed) = capture(|| poll(&mut world));
    (world, waiting, sent, resumed)
}

/// 写し待ちの間に届いた「終了」: 写しが終わっても切替先を起こさず、切替を捨てて止まりとして扱う
/// （1 席ならアプリを終え、止まりかけの印を残さない）。
#[test]
fn a_close_during_the_copy_wait_drops_the_switch_and_ends_the_app() {
    let f = Fixture::new("switch-copy-close");
    let (world, waiting, sent, resumed) = close_during_copy_wait(&f, false);

    let first_exit = world
        .get_resource::<areka_interface::exit::FirstExit>()
        .map(|e| format!("{:?}", e.0));
    assert_eq!(
        (
            waiting,
            sent,
            first_boot_dir(&resumed),
            count_event(&resumed, "switch_dropped_for_close"),
            stage(&world),
            crate::seat_closing::is_closing(&world, GhostSeatId::FIRST),
            first_exit,
        ),
        (
            Some(SwitchStage::CopyWait),
            1,
            None,
            1,
            None,
            false,
            Some(format!(
                "{:?}",
                areka_interface::exit::ExitOrigin::KanadeStopped(
                    areka_kanade::KanadeStopCause::CloseSilent
                )
            )),
        ),
        "(段・送った終了・起こしたフォルダ・切替を捨てた記録・予約・止まりかけ・最初の出所): {resumed:?}"
    );
}

/// 2 席で写し待ちの席へ届いた「終了」: 切替先を起こさずその席だけを降ろし、もう 1 席とアプリは残る。
#[test]
fn a_close_during_the_copy_wait_with_two_seats_takes_down_only_that_seat() {
    let f = Fixture::new("switch-copy-close-two");
    let (world, waiting, sent, resumed) = close_during_copy_wait(&f, true);

    let seats: Vec<GhostSeatId> = world
        .get_resource::<areka_placement::seat::GhostSeatIndex>()
        .map(|index| index.in_boot_order().collect())
        .unwrap_or_default();
    assert_eq!(
        (
            waiting,
            sent,
            first_boot_dir(&resumed),
            count_event(&resumed, "switch_dropped_for_close"),
            count_event(&resumed, "seat_unseated"),
            count_event(&resumed, "app_exit"),
            stage(&world),
            crate::seat_closing::is_closing(&world, GhostSeatId::FIRST),
            seats.contains(&GhostSeatId::FIRST),
            seats.len(),
            world.contains_resource::<areka_interface::exit::FirstExit>(),
        ),
        (
            Some(SwitchStage::CopyWait),
            1,
            None,
            1,
            1,
            0,
            None,
            false,
            false,
            1,
            false,
        ),
        "(段・送った終了・起こしたフォルダ・切替を捨てた記録・降ろした席・アプリの終わり・予約・止まりかけ・         席 1 が残る・残った席の数・最初の出所): {resumed:?}"
    );
}
