//! 最上位のシェルの更新の決定論テスト。
//!
//! 窓口の対象の解決から本物のスレッド `update`（手続き・エンジン）までを通し、取得口だけを偽物にする。
//! 確かめること: 今のシェルと `updateother` の名前で最上位のシェルが更新される・配布物のシェルは
//! 書ける根の写しが更新され元が変わらない・`homeurl` の無いシェルは写さず飛ばす・エイリアスと重なる
//! シェル（ジャンクションの先・写し先・待つ間にできた物）は 1 バイトも書かずに断る・変わったシェルを
//! 使う席のうち、頼んだ席だけが写しで起き直り、ほかの席は記録だけになる（頼んだ席が途中で閉じても残る）。

use areka_session::ghost_session::ghost_seats::{
    store_session_for_test, take_seat_session_for_test,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use areka_ghost::{Aliases, BasewareRoot, BasewareRoots, ShellAlias};
use areka_kanade::online::OnlineCounter;
use areka_kanade::resources::ResourceOutcome;
use areka_kanade::{KanadeMsg, RaiseOutcome};
use areka_runtime::spine::{Progress, join_bounded, wait_recv};
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::*;
use crate::install::fetch_url_test_support::FakeFetch;
use crate::sample_test_support::switch_rig;
use crate::session_tests::{events_named, junction, tree, write_descript};
use crate::update::{SummaryKind, UpdateOrder};
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_placement::seat::SeatMapForTest as _;
use areka_session::ghost_seat_extra::boot_extra_seat;
use areka_session::ghost_seats_test_support::first_seat;
use areka_session::ghost_session::GhostSeatOrigin;
use areka_session::ghost_session::ghost_seats::unseat;
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, copy_tree, standard_script};

pub(crate) const HOMEURL: &str = "https://example.invalid/dress/";
/// 配る 1 ファイルとその本文・MD5。
pub(crate) const FILE: &str = "update-probe.txt";
const BODY: &[u8] = b"hello";
const BODY_MD5: &str = "5d41402abc4b2a76b9719d911017c592";

/// `<根>/shell/dress`（名前 `Dress`・更新先あり）。
fn put_dress(root: &Path) -> PathBuf {
    let dir = root.join("shell").join("dress");
    write_descript(&dir, &format!("name,Dress\r\nhomeurl,{HOMEURL}"));
    dir
}

/// ゴースト `emo` が最上位のシェル `shell` を使っている所。
fn wearing(roots: Vec<BasewareRoot>, ghost_dir: PathBuf, shell: &Path) -> Here {
    write_descript(&ghost_dir.join("ghost").join("master"), "name,Emo");
    Here {
        roots: BasewareRoots::new(roots),
        balloon_dir: ghost_dir.join("no-balloon"),
        ghost_dir,
        ghost_name: None,
        shell_dir: Some(shell.to_path_buf()),
    }
}

/// 書ける根 `user`・実行ファイルの隣 `exe` と、`exe` の `dress` を使うゴースト。
fn bundled(tmp: &TempPath) -> (PathBuf, PathBuf, Here) {
    let (user, exe) = (tmp.child("user"), tmp.child("exe"));
    std::fs::create_dir_all(&user).expect("書ける根");
    let shell = put_dress(&exe);
    let roots = vec![
        BasewareRoot::user_root(user.clone(), false),
        BasewareRoot::new(exe.clone()),
    ];
    let here = wearing(roots, user.join("ghost").join("emo"), &shell);
    (user, exe, here)
}

fn with_shell_alias(mut here: Here, dir: &Path) -> Here {
    here.roots = here.roots.clone().with_aliases(Aliases {
        shells: vec![ShellAlias {
            ghost: "other".to_owned(),
            dir: dir.to_path_buf(),
        }],
        ..Aliases::default()
    });
    here
}

fn current() -> RawUpdateRequest {
    RawUpdateRequest::Current(vec![TargetKind::Shell])
}

fn other(names: &[&str]) -> RawUpdateRequest {
    let named = |name: &&str| (TargetKind::Shell, (*name).to_owned());
    RawUpdateRequest::Other(names.iter().map(named).collect())
}

/// 要求を解いて背景スレッドで 1 件回し、送られたイベントの名前と Reference を返す。`before_reply` は、
/// 照会（`resources`）とイベントに答える前に毎回呼ぶ。
fn update(
    here: &Here,
    raw: &RawUpdateRequest,
    exe_dir: Option<&Path>,
    mut before_reply: impl FnMut(&str),
) -> Vec<(String, Vec<String>)> {
    static UNOBSERVED: OnlineCounter = OnlineCounter::new();
    let (desk, asks) = waking_channel();
    let (jobs, handle) = spawn_worker(desk, Arc::default(), site().maker(), &UNOBSERVED);
    let (kanade, rx) = mpsc::channel();
    jobs.send(UpdateJob {
        order: UpdateOrder {
            targets: resolve(here, raw),
            reason: UpdateReason::Script,
            summary: SummaryKind::ResultEx,
            ghost_dir: here.ghost_dir.clone(),
            ghost_folder: Some("emo".to_owned()),
            seat: GhostSeatId::FIRST,
        },
        kanade,
        roots: here.roots.clone(),
        exe_dir: exe_dir.map(Path::to_path_buf),
        install_side: areka_session::package::InstallSide::Open,
    })
    .expect("仕事を渡す");
    drop(jobs);

    let events = answer_kanade(&rx, |id| {
        before_reply(id);
        RaiseOutcome::NoReply
    });
    join_bounded("update", handle).expect("スレッドは終わる");
    assert!(
        asks.try_iter().any(|ask| ask == DeskAsk::OrderDone),
        "依頼を終える"
    );
    events
}

/// 1 ファイルを配る更新先。
fn site() -> FakeFetch {
    let manifest = format!("{FILE}\x01{BODY_MD5}\r\n");
    FakeFetch::new()
        .serve(&format!("{HOMEURL}updates2.dau"), manifest.as_bytes())
        .serve(&format!("{HOMEURL}{FILE}"), BODY)
}

/// kanade の代わりに依頼が終わるまで答え、送られたイベントを返す。`reply_for` は照会（`resources`・
/// 答えは捨てる）とイベントの名前を受けて応えを決める。
pub(crate) fn answer_kanade(
    rx: &mpsc::Receiver<KanadeMsg>,
    mut reply_for: impl FnMut(&str) -> RaiseOutcome,
) -> Vec<(String, Vec<String>)> {
    let mut events = Vec::new();
    // 依頼が終わると口ごと送出端が落ちる。
    while let Ok(msg) = wait_recv("kanade への送出", Progress::Unknown, rx) {
        match msg {
            KanadeMsg::ResourceQuery { ids, reply } => {
                reply_for("resources");
                let answers = ids.into_iter().map(|id| (id, ResourceOutcome::NoContent));
                let _ = reply.send(answers.collect());
            }
            KanadeMsg::RaiseEvent {
                id,
                references,
                reply,
                ..
            } => {
                let outcome = reply_for(&id);
                events.push((id, references));
                if let Some(reply) = reply {
                    let _ = reply.send(outcome);
                }
            }
            _ => panic!("照会とイベントだけが届く"),
        }
    }
    events
}

fn ids(events: &[(String, Vec<String>)]) -> Vec<&str> {
    events.iter().map(|(id, _)| id.as_str()).collect()
}

/// 始まりのイベントが載せたフォルダ。
fn begun(events: &[(String, Vec<String>)]) -> Vec<PathBuf> {
    events
        .iter()
        .filter(|(id, _)| id == "OnUpdateOtherBegin")
        .map(|(_, references)| PathBuf::from(&references[1]))
        .collect()
}

fn placed(dir: &Path) -> bool {
    std::fs::read(dir.join(FILE)).is_ok_and(|bytes| bytes == BODY)
}

/// 断りの一周: 始まり → `readonly` の失敗 → 総括だけで、進捗のイベントは無い。
fn assert_refused(events: &[(String, Vec<String>)], what: &str) {
    assert_eq!(
        ids(events),
        [
            "OnUpdateOtherBegin",
            "OnUpdateOtherFailure",
            "OnUpdateResultEx"
        ],
        "{what}"
    );
    assert_eq!(events[1].1[0], "readonly", "{what}");
}

#[test]
fn the_current_and_the_named_top_shell_are_updated() {
    for raw in [current(), other(&["Dress"])] {
        let tmp = TempPath::under_target("update-shared-shell");
        let shell = put_dress(tmp.path());
        let roots = vec![BasewareRoot::new(tmp.path().to_path_buf())];
        let here = wearing(roots, tmp.child("ghost").join("emo"), &shell);

        let events = update(&here, &raw, None, |_| {});

        assert_eq!(begun(&events), [shell.as_path()], "{raw:?}");
        assert!(
            ids(&events).contains(&"OnUpdateOtherComplete"),
            "{events:?}"
        );
        assert!(placed(&shell), "{raw:?}");
    }
}

#[test]
fn updateother_takes_the_shell_inside_the_ghost_before_the_top_one() {
    let tmp = TempPath::under_target("update-shared-shell-order");
    let shell = put_dress(tmp.path());
    let roots = vec![BasewareRoot::new(tmp.path().to_path_buf())];
    let here = wearing(roots, tmp.child("ghost").join("emo"), &shell);
    let inner = here.ghost_dir.join("shell").join("zzz");
    write_descript(&inner, &format!("name,Dress\r\nhomeurl,{HOMEURL}"));

    let events = update(&here, &other(&["Dress"]), None, |_| {});

    assert_eq!(begun(&events), [inner.as_path()]);
    assert!(placed(&inner) && !placed(&shell));
}

#[test]
fn a_bundled_top_shell_is_copied_and_only_the_copy_is_updated() {
    for raw in [current(), other(&["Dress"])] {
        let tmp = TempPath::under_target("update-shared-shell-copy");
        let (user, exe, here) = bundled(&tmp);
        let before = tree(&exe);

        let events = update(&here, &raw, Some(&exe), |_| {});

        let copy = user.join("shell").join("dress");
        assert_eq!(begun(&events), [copy.as_path()], "{raw:?}");
        assert!(placed(&copy), "{raw:?}");
        assert!(copy.join("descript.txt").is_file(), "元の中身も写る");
        assert_eq!(tree(&exe), before, "{raw:?}");
    }
}

#[test]
fn a_top_shell_without_homeurl_is_skipped_and_not_copied() {
    for raw in [current(), other(&["Dress"])] {
        let tmp = TempPath::under_target("update-shared-shell-no-homeurl");
        let (user, exe, here) = bundled(&tmp);
        write_descript(&exe.join("shell").join("dress"), "name,Dress");
        let before = tree(&exe);

        let events = update(&here, &raw, Some(&exe), |_| {});

        assert!(events.is_empty(), "{raw:?}: {events:?}");
        assert!(!user.join("shell").exists(), "{raw:?}");
        assert_eq!(tree(&exe), before);
    }
}

/// `<根>/shell/dress` がエイリアスのフォルダを指すジャンクションなら、書くとエイリアスの先が変わる。
#[test]
fn a_top_shell_that_is_a_junction_to_an_alias_is_refused_unwritten() {
    for raw in [current(), other(&["Dress"])] {
        let tmp = TempPath::under_target("update-shared-shell-junction");
        let dev = put_dress(&tmp.child("work"));
        let link = tmp.child("root").join("shell").join("dress");
        junction(&link, &dev);
        let roots = vec![BasewareRoot::new(tmp.child("root"))];
        let here = wearing(roots, tmp.child("root").join("ghost").join("emo"), &link);
        let here = with_shell_alias(here, &dev);
        let before = tree(&dev);

        let events = update(&here, &raw, None, |_| {});

        assert_refused(&events, &format!("{raw:?}"));
        assert_eq!(tree(&dev), before, "{raw:?}");
    }
}

#[test]
fn a_bundled_top_shell_whose_copy_would_land_in_an_alias_is_refused_unwritten() {
    let tmp = TempPath::under_target("update-shared-shell-copy-alias");
    let (user, exe, here) = bundled(&tmp);
    let dev = tmp.child("dev");
    write_descript(&dev, "name,Dev");
    junction(&user.join("shell"), &dev);
    let here = with_shell_alias(here, &dev);
    let before = (tree(&dev), tree(&exe));

    let events = update(&here, &current(), Some(&exe), |_| {});

    assert_refused(&events, "写し先");
    assert_eq!((tree(&dev), tree(&exe)), before);
}

/// 要求を解いた後、照会の答えや前の対象の更新を待つ間に、シェルのフォルダがエイリアスを指す
/// ジャンクションに替わる。
#[test]
fn a_junction_to_an_alias_made_while_waiting_is_still_refused() {
    for swap_at in ["resources", "OnUpdateOtherComplete"] {
        let tmp = TempPath::under_target("update-shared-shell-late-junction");
        let root = tmp.child("root");
        let first = root.join("shell").join("hat");
        write_descript(&first, &format!("name,Hat\r\nhomeurl,{HOMEURL}"));
        let shell = put_dress(&root);
        let dev = put_dress(&tmp.child("work"));
        let roots = vec![BasewareRoot::new(root.clone())];
        let here = wearing(roots, root.join("ghost").join("emo"), &shell);
        let here = with_shell_alias(here, &dev);
        let before = tree(&dev);

        let mut swapped = false;
        let events = update(&here, &other(&["Hat", "Dress"]), None, |id| {
            if id == swap_at && !std::mem::replace(&mut swapped, true) {
                std::fs::remove_dir_all(&shell).expect("元のシェルを除ける");
                junction(&shell, &dev);
            }
        });

        assert!(swapped && placed(&first), "{swap_at}: 前の対象は更新する");
        let at = events
            .iter()
            .rposition(|(id, _)| id == "OnUpdateOtherBegin")
            .expect("2 つ目の始まり");
        assert_eq!(begun(&events)[1], shell);
        assert_eq!(events[at + 1].0, "OnUpdateOtherFailure", "{swap_at}");
        assert_eq!(events[at + 1].1[0], "readonly", "{swap_at}");
        assert_eq!(tree(&dev), before, "{swap_at}");
    }
}

/// 配布物の `dress` を A と B が使っている所（書ける根 `user` が先の根）。席 A・B と `dress` を返す。
fn two_seats_in_the_bundled_dress(user: &Path) -> (SwitchRig, GhostSeatId, GhostSeatId, PathBuf) {
    let ghost = |text: &'static str| {
        FakeShiori::Scripted(Box::new(move || {
            standard_script(text).get("OnUpdateResult", Ok(None))
        }))
    };
    let mut rig = switch_rig(vec![("A", ghost("\\0A\\e")), ("B", ghost("\\0B\\e"))]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    rig.boot("A");
    assert!(rig.wait_steady());
    let a = first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry).expect("B の席");

    let dress = rig.root.shell_store().join("dress");
    let master = rig.root.ghost_dir("A").join("shell").join("master");
    copy_tree(&master, &dress, None);
    let descript = dress.join("descript.txt");
    let mut text = std::fs::read(&descript).expect("descript.txt");
    text.extend_from_slice(format!("\r\nhomeurl,{HOMEURL}\r\n").as_bytes());
    std::fs::write(&descript, text).expect("更新先を足す");

    rig.world.resource_mut::<BootContext>().roots = BasewareRoots::new(vec![
        BasewareRoot::user_root(user.to_path_buf(), false),
        rig.root.clone(),
    ]);
    let memory = user.join("shell-memory");
    let mut seats = rig.world.non_send_mut::<GhostSeats>();
    for seat in [a, b] {
        let session = seats.get_mut(seat).expect("席のゴースト");
        assert!(session.set_shell_dir(dress.clone(), memory.clone()));
    }
    (rig, a, b, dress)
}

/// 席 `seat` の今のシェルの更新を窓口から背景スレッドへ渡し、kanade の代わりの受信端を返す。
pub(crate) fn order_current_shell(
    rig: &mut SwitchRig,
    seat: GhostSeatId,
) -> mpsc::Receiver<KanadeMsg> {
    let (kanade, rx) = mpsc::channel();
    let job = UpdateJob {
        order: UpdateOrder {
            targets: resolve_targets(&rig.world, seat, &current()),
            reason: UpdateReason::Script,
            summary: SummaryKind::Result,
            ghost_dir: rig.root.ghost_dir("A"),
            ghost_folder: Some("A".to_owned()),
            seat,
        },
        kanade,
        roots: rig.world.resource::<BootContext>().roots.clone(),
        exe_dir: Some(rig.root.dir().to_path_buf()),
        install_side: areka_session::package::InstallSide::Open,
    };
    rig.world.non_send_mut::<UpdateDesk>().new_fetch = site().maker();
    assert_eq!(hand_over(&mut rig.world, job), SubmitVerdict::Started);
    rx
}

fn worn(rig: &SwitchRig, seat: GhostSeatId) -> Option<PathBuf> {
    let session = rig.world.non_send::<GhostSeats>().get(seat)?;
    session.runtime().map(|r| r.mount().shell.dir.clone())
}

/// `shared_shell_changed` は、`copy` の更新について席 `seat` の 1 件だけ。
fn assert_only_logged(events: &[CapturedEvent], seat: GhostSeatId, copy: &Path) {
    let logged = events_named(events, "shared_shell_changed");
    assert_eq!(logged.len(), 1, "{events:?}");
    assert_eq!(logged[0].field_str("cause"), Some("update"));
    assert_eq!(
        (logged[0].field("seat"), logged[0].field("dir")),
        (
            Some(seat.to_string().as_str()),
            Some(copy.display().to_string().as_str())
        )
    );
}

fn order_finished(rig: &SwitchRig) -> bool {
    rig.world.non_send::<UpdateDesk>().stage == Stage::Idle
}

#[test]
fn only_the_asking_seat_reloads_on_the_copy_and_the_other_seat_is_logged() {
    let user = TempPath::under_target("update-shared-shell-seats");
    let (mut rig, a, b, dress) = two_seats_in_the_bundled_dress(user.path());
    let copy = user.path().join("shell").join("dress");

    let (reloaded, events) = capture(|| {
        let kanade = order_current_shell(&mut rig, a);
        answer_kanade(&kanade, |_| RaiseOutcome::NoReply);
        rig.pump_talking_until(|rig| {
            rig.exit_requested()
                || (order_finished(rig)
                    && rig.calls("A").len() == 2
                    && rig.world.first_seat_map::<SwitchInFlight>().is_none())
        })
    });
    let boots = ["A", "B"].map(|folder| rig.calls(folder).len());
    let shells = [a, b].map(|seat| worn(&rig, seat));
    let exited = rig.exit_requested();
    assert!(rig.shutdown());
    let session = take_seat_session_for_test(&mut rig.world, b).expect("B のゴースト");
    store_session_for_test(&mut rig.world, a, session);
    assert!(rig.shutdown());

    assert!(reloaded && !exited, "{events:?}");
    assert_eq!(boots, [2, 1], "起き直すのは A だけ");
    assert_eq!(shells, [Some(copy.clone()), Some(dress)]);
    assert!(placed(&copy));
    assert_only_logged(&events, b, &copy);
}

/// 書き終えた後に頼んだ席が閉じると、依頼は途中でやめて読み直しも頼まない。
#[test]
fn the_change_is_logged_even_when_the_asking_seat_closes_after_the_write() {
    let user = TempPath::under_target("update-shared-shell-closed");
    let (mut rig, a, b, _) = two_seats_in_the_bundled_dress(user.path());
    let copy = user.path().join("shell").join("dress");

    let mut closed = None;
    let (finished, events) = capture(|| {
        let kanade = order_current_shell(&mut rig, a);
        answer_kanade(&kanade, |id| {
            if id != "OnUpdateOtherComplete" {
                return RaiseOutcome::NoReply;
            }
            assert!(placed(&copy), "書いた後");
            closed = unseat(&mut rig.world, a);
            RaiseOutcome::NotSteady
        });
        rig.pump_input_until(order_finished)
    });
    let boots = ["A", "B"].map(|folder| rig.calls(folder).len());
    assert!(rig.shutdown());
    let session = closed.expect("A を降ろした");
    store_session_for_test(&mut rig.world, b, session);
    assert!(rig.shutdown());

    assert!(finished);
    assert_eq!(boots, [1, 1], "だれも起き直さない");
    assert_eq!(events_named(&events, "update_abandoned").len(), 1);
    assert_only_logged(&events, b, &copy);
}
