//! 合成シェルへの切り替えと `\![reload,shell]`: 借りた絵と着せ替えが表示まで届き、相手を探し直し、
//! 相手が欠けていても終わり、記憶とイベントは普通のシェルと同じであること。

use std::path::Path;

use areka_ghost::dispatcher::DispatcherMsg;
use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadTarget};
use areka_interface::skin::SkinKind;
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _};
use areka_placement::seat_windows::put_seat_state;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::frame::test_support::placement_basis;
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::target_map::shell_target;
use areka_talk::{StartTalk, TalkId};
use log_capture_kit::{CapturedEvent, capture};
use wintf::ecs::RectI;
use wintf::ecs::window::monitor::Monitor;

use super::shell_balloon_switch_session_lap_test_support::*;
use super::shell_balloon_switch_session_lap_tests::{
    lap_rig, last_shell, look_of, recorded_shells,
};
use crate::boot_resolve::boot_resolve_tests::count_event;
use crate::ghost_seats_test_support::session_for_test;
use crate::ghost_switch_test_support::{SwitchRig, standard_script};
use crate::reload::{ReloadRequest, ReloadVerdict, request_reload};
use crate::shell_balloon_switch::{
    SkinOrigin, SkinRequest, SkinSpec, SkinVerdict, request_skin_switch,
};

/// 検体の面 0 の絵と面 10 の絵の大きさ。
const TALL: (i32, i32) = (236, 462);
const SMALL: (i32, i32) = (140, 160);

fn write_shell(shells: &Path, folder: &str, surfaces: &str, descript: &str) {
    let dir = shells.join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    for (from, to) in [("surface0000", "tall"), ("surface0010", "small")] {
        let from = shells.join(SECOND).join(format!("{from}.png"));
        std::fs::copy(from, dir.join(format!("{to}.png"))).unwrap();
    }
    let surfaces = format!("charset,UTF-8\n{surfaces}");
    std::fs::write(dir.join("surfaces.txt"), surfaces).unwrap();
    let descript = format!("charset,UTF-8\nname,{folder}\n{descript}");
    std::fs::write(dir.join("descript.txt"), descript).unwrap();
}

fn surfaces(sakura: &str, kero: &str) -> String {
    [(0, sakura), (10, kero)]
        .map(|(id, picture)| format!("surface{id}\n{{\nelement0,overlay,{picture}.png,0,0\n}}\n"))
        .concat()
}

fn borrowing(lender: &str) -> String {
    format!(
        "sakura.surface.alias\n{{\n0,[{lender}:0]\n}}\nkero.surface.alias\n{{\n10,[{lender}:10]\n}}\n"
    )
}

fn worn_by_default(category: &str, parts: &[&str]) -> String {
    let rows = parts.iter().enumerate().map(|(at, part)| {
        let id = at + 1;
        format!("sakura.bindgroup{id}.name,{category},{part}\nsakura.bindgroup{id}.default,1\n")
    });
    rows.collect()
}

/// キャラクターの窓の大きさと、スコープ 0 に出している着せ替えの数。
type Shown = (Vec<Option<(i32, i32)>>, Option<usize>);

fn shown(lap: &LapRig) -> Shown {
    let wiring = lap.rig.world.first_seat_map::<RuntimeWiring>().unwrap();
    let binds = wiring.presenter().last_binds(shell_target(0));
    (
        look_of(&lap.rig, &lap.windows).sizes(),
        binds.map(|b| b.ids().len()),
    )
}

fn looks(sizes: [(i32, i32); 2], binds: usize) -> Shown {
    (sizes.map(Some).to_vec(), Some(binds))
}

fn change(lap: &mut LapRig, folder: &str) -> Vec<CapturedEvent> {
    let request = SkinRequest {
        kind: SkinKind::Shell,
        target: SkinSpec::Folder(folder.to_owned()),
        origin: SkinOrigin::Script { raise_event: false },
    };
    let (done, events) = capture(|| {
        let verdict = request_skin_switch(&mut lap.rig.world, GhostSeatId::FIRST, request);
        assert_eq!(verdict, SkinVerdict::Accepted);
        lap.frames_until(UNBOUNDED, idle)
    });
    assert!(done, "{folder} へ替わる");
    assert_eq!(count_event(&events, "skin_switch_done"), 1, "{events:?}");
    events
}

fn reload(lap: &mut LapRig) -> Vec<CapturedEvent> {
    let request = ReloadRequest {
        target: ReloadTarget::Shell,
        origin: ReloadOrigin::Script,
        notes: DescriptNotes::default(),
    };
    let (done, events) = capture(|| {
        let verdict = request_reload(&mut lap.rig.world, GhostSeatId::FIRST, request);
        assert_eq!(verdict, ReloadVerdict::Accepted);
        lap.frames_until(UNBOUNDED, |rig| {
            rig.world.first_seat_map::<ReloadInFlight>().is_none()
        })
    });
    assert!(done, "読み直しが終わる");
    assert_eq!(count_event(&events, "reload_done"), 1, "{events:?}");
    events
}

fn some_frames(lap: &mut LapRig) {
    let mut frames = 0;
    assert!(lap.frames_until(UNBOUNDED, |_| {
        frames += 1;
        frames > 10
    }));
}

fn play(lap: &mut LapRig, script: &str) {
    session_for_test(&lap.rig.world)
        .and_then(|session| session.dispatcher())
        .expect("配送が在る")
        .send(DispatcherMsg::StartParallel(StartTalk::new(
            TalkId(900),
            script,
        )))
        .expect("配送は生きている");
}

fn greeted() -> LapRig {
    let mut lap = lap_rig(|| {
        standard_script(r"\0\s[0]\1\s[10]\0A\e")
            .get("OnShellChanged", Ok(None))
            .get("OnShellChanged", Ok(None))
            .get("OnShellChanged", Ok(None))
    });
    let ended = |rig: &SwitchRig| {
        let wiring = rig.world.first_seat_map::<RuntimeWiring>();
        wiring.is_some_and(|w| w.talk_ends == 1)
    };
    assert!(lap.rig.wait_steady() && lap.frames_until(UNBOUNDED, ended));
    lap
}

/// 切り替えは借りた絵と既定の着せ替えを出す。相手の書き換えは `\![reload,shell]` で効き、それまでは効かない。
/// 最上位の `shell/` の相手を借りる別の合成シェルへ替えると、着せ替えの名前は新しい相手のものだけになる。
#[test]
fn a_composite_shell_is_switched_to_and_reloaded_with_the_tables_of_its_lenders() {
    let mut lap = greeted();
    let shells = lap.rig.root.ghost_dir("A").join("shell");
    let warm = worn_by_default("服", &["赤"]);
    write_shell(&shells, "warm", &surfaces("tall", "small"), &warm);
    let cold = worn_by_default("帽子", &["青", "白"]) + "sakura.bindoption0.group,帽子,multiple\n";
    write_shell(&shells, "cold", &surfaces("small", "tall"), &cold);
    let shared = lap.rig.root.dir().join("shell");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::rename(shells.join("cold"), shared.join("cold")).unwrap();
    write_shell(&shells, "first", &borrowing("warm"), "");
    write_shell(&shells, "other", &borrowing("cold"), "");

    let events = change(&mut lap, "first");
    assert_eq!(shown(&lap), looks([TALL, SMALL], 1));
    assert_eq!(recorded_shells(&events), [Some("first".to_owned())]);
    let changed = refs_of(&calls_a(&lap.rig), "OnShellChanged");
    let dir = std::path::absolute(shells.join("first")).unwrap();
    let dir = dir.display().to_string();
    assert_eq!(changed, [["first".to_owned(), "A".to_owned(), dir]]);

    write_shell(&shells, "warm", &surfaces("small", "tall"), "");
    some_frames(&mut lap);
    assert_eq!(shown(&lap), looks([TALL, SMALL], 1), "読み直すまで効かない");
    let events = reload(&mut lap);
    assert_eq!(shown(&lap), looks([SMALL, TALL], 0));
    assert_eq!(recorded_shells(&events), []);
    assert_eq!(refs_of(&calls_a(&lap.rig), "OnShellChanged").len(), 1);

    write_shell(&shells, "warm", &surfaces("tall", "small"), &warm);
    reload(&mut lap);
    assert_eq!(shown(&lap), looks([TALL, SMALL], 1));
    change(&mut lap, "other");
    assert_eq!(shown(&lap), looks([SMALL, TALL], 2));
    play(
        &mut lap,
        r"\![parallel]\0\![bind,服,赤,0]\![bind,帽子,青,0]\e",
    );
    let undressed = lap.frames_until(UNBOUNDED, |rig| {
        let wiring = rig.world.first_seat_map::<RuntimeWiring>().unwrap();
        let binds = wiring.presenter().last_binds(shell_target(0));
        binds.is_some_and(|b| b.ids().len() == 1)
    });
    assert!(undressed, "新しい相手の名前で外れる");
    assert_eq!(last_shell(&lap.rig), Some("other".to_owned()));
    assert!(lap.rig.shutdown());
}

/// 相手が無くても、相手の絵が読めなくても、切り替えと読み直しは終わる。自前の絵が読めなければ、替えずに
/// 今のシェルのまま続ける。
#[test]
fn a_composite_shell_is_switched_to_and_reloaded_without_its_lender() {
    let mut lap = greeted();
    let shells = lap.rig.root.ghost_dir("A").join("shell");
    let own = "surface0\n{\nelement0,overlay,tall.png,0,0\n}\n";
    let kero = "kero.surface.alias\n{\n10,[lender:10]\n}\n";
    write_shell(&shells, "combo", &format!("{own}{kero}"), "");

    change(&mut lap, "combo");
    assert_eq!(shown(&lap).0[0], Some(TALL));
    reload(&mut lap);

    write_shell(&shells, "lender", &surfaces("tall", "small"), "");
    std::fs::write(shells.join("lender").join("small.png"), b"not a png").unwrap();
    reload(&mut lap);
    assert_ne!(shown(&lap).0[1], Some(SMALL));

    write_shell(&shells, "lender", &surfaces("tall", "small"), "");
    reload(&mut lap);
    play(&mut lap, r"\![parallel]\1\s[10]\e");
    let windows = lap.windows.clone();
    let borrowed = |rig: &SwitchRig| look_of(rig, &windows).sizes()[1] == Some(SMALL);
    assert!(lap.frames_until(UNBOUNDED, borrowed));

    write_shell(&shells, "torn", &format!("{own}{kero}"), "");
    std::fs::write(shells.join("torn").join("tall.png"), b"not a png").unwrap();
    let request = SkinRequest {
        kind: SkinKind::Shell,
        target: SkinSpec::Folder("torn".to_owned()),
        origin: SkinOrigin::Script { raise_event: false },
    };
    let (_, events) = capture(|| {
        request_skin_switch(&mut lap.rig.world, GhostSeatId::FIRST, request);
        assert!(lap.frames_until(UNBOUNDED, idle));
    });
    assert_eq!(count_event(&events, "skin_switch_failed"), 1, "{events:?}");
    assert_eq!(current_shell(&lap.rig).as_deref(), Some("combo"));
    assert!(lap.rig.shutdown());
}

/// `\p[2]` を流し、3 人目に出た面の番号と絵の大きさを返す。
fn name_the_third(lap: &mut LapRig) -> (u32, (u32, u32)) {
    let shown = |rig: &SwitchRig| {
        let wiring = rig.world.first_seat_map::<RuntimeWiring>().unwrap();
        let (id, picture) = wiring.presenter().last_shown(shell_target(2))?;
        picture.map(|p| (id, (p.width(), p.height())))
    };
    assert_eq!(shown(&lap.rig), None, "3 人目はまだ居ない");
    play(lap, r"\![parallel]\p[2]\e");
    assert!(lap.frames_until(UNBOUNDED, |rig| shown(rig).is_some()));
    shown(&lap.rig).unwrap()
}

/// 名指しで出す面は、差し替えるたびに今のシェルの物になる。合成でないシェルへ替えれば今と同じ番号に戻る。
#[test]
fn naming_a_scope_after_a_switch_shows_the_first_surface_of_the_new_shell() {
    let mut lap = greeted();
    let rect = RectI {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    lap.rig.world.spawn(Monitor {
        handle: 1,
        bounds: rect,
        work_area: rect,
        dpi: 96,
        is_primary: true,
    });
    let basis = placement_basis(Default::default(), 2);
    put_seat_state(&mut lap.rig.world, GhostSeatId::FIRST, basis);
    let shells = lap.rig.root.ghost_dir("A").join("shell");
    let own = surfaces("tall", "small");
    write_shell(&shells, "plain", &own, "");
    let third = |from: &str| format!("char2.surface.alias\n{{\n10,[plain:{from}]\n}}\n");
    write_shell(&shells, "tall", &(borrowing("plain") + &third("0")), "");
    write_shell(&shells, "small", &(borrowing("plain") + &third("10")), "");

    for (folder, (w, h)) in [("tall", TALL), ("small", SMALL)] {
        change(&mut lap, folder);
        let (id, size) = name_the_third(&mut lap);
        assert_eq!(size, (w as u32, h as u32), "{folder}");
        assert_ne!(id, 10, "{folder}: 借りた面");
    }
    change(&mut lap, "plain");
    let (id, size) = name_the_third(&mut lap);
    assert_eq!((id, size), (10, (SMALL.0 as u32, SMALL.1 as u32)));
    assert!(lap.rig.shutdown());
}
