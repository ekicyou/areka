//! `fn main` の据え付けと後始末・起動中の印のテスト。
//!
//! `main` は生きた `WinApp` を要するので、据え付け（[`install_boot_context`]・[`boot_first_ghost`]）と
//! `run()` の後に置き場と文脈から組むもの（[`after_run`]）を関数に括り出し、ここで踏む。
//! 起動中の印は、areka-session の `settle_session_mark` を本体の側から呼び、偽の SHIORI の土台で
//! 実際に起こして落とした一周で見る（判定の表は areka-session の `session_mark_tests.rs`）。
//! 降ろすのは必ず有界に行う。
//! 強制終了は「後始末（印の始末）を通さずに降ろす」で見立てる（印が残ることは消す経路を
//! 通らないことと同じ・実物の強制終了は実機サインオフ）。

use areka_session::ghost_seats_test_support::seat_slot_for_test;
use std::path::PathBuf;

use areka_kanade::{BootOrigin, KanadeStopCause, ShioriFaultKind};
use bevy_ecs::world::World;
use log_capture_kit::{capture, levels_of};
use temp_path_kit::TempPath;

use super::finish_after_run;
use super::{AfterRun, after_run, boot_first_ghost};
use super::{first_boot_origin, install_boot_context};
use crate::cli::parse::parse_boot_config_test_support::resolve_boot_from;
use crate::memory_test_support::save_scope;
use crate::sample_test_support::switch_rig;
use areka_interface::boot_context::{BootContext, ModulePolicy};
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::seat_current::{
    BalloonDecision, BalloonRoute, ConfigInputs, CurrentGhost, GhostDecision, GhostRoute,
};
use areka_placement::AuthorDpi;
use areka_runtime::app_exit::quit_app;
use areka_runtime::spine::RecordedCall;
use areka_session::alert::AlertScene;
use areka_session::boot_resolve::{
    DEFAULT_GHOST_FOLDER, read_last_ghost, read_session_mark, seed_session_mark,
};
use areka_session::ghost_session::{
    GhostBootInputsSource, GhostSession, StartupDescriptValues, boot_inputs,
};
use areka_session::ghost_switch_test_support::{BALLOON, FakeShiori, SwitchRig, standard_script};
use areka_session::session_end::test_support::fault;
use areka_session::session_mark::{
    MarkVerdict, Teardown, session_mark_verdict, settle_session_mark,
};

/// 降ろした結果で印を始末する（`fn main` と同じく取り出した名簿へ渡す）。
fn settle(after: &mut AfterRun, end: &Teardown) -> Option<MarkVerdict> {
    after
        .mark
        .as_ref()
        .map(|mark| settle_session_mark(mark, end, after.roster.as_mut()).0)
}

fn decision(route: GhostRoute, folder: Option<&str>) -> GhostDecision {
    GhostDecision {
        route,
        dir: PathBuf::from("root")
            .join("ghost")
            .join(folder.unwrap_or("argv")),
        folder: folder.map(str::to_owned),
    }
}

/// 根 `tmp`・今のゴースト `ghost`・置き場（`slot`）・最初の出所（`first`）を組んだ World。
fn world_with(
    tmp: &TempPath,
    ghost: GhostDecision,
    slot: Option<GhostSession>,
    first: Option<ExitOrigin>,
) -> World {
    let mut world = World::new();
    world.insert_resource(BootContext {
        roots: areka_ghost::BasewareRoots::single(tmp.path().to_path_buf()),
        roots_origin: areka_interface::boot_context::RootsOrigin::EnvVar,
        app_profile_dir: tmp.child("app-profile"),
        helper_dir: tmp.child("helper"),
        argv_session: ghost.route == GhostRoute::Argv,
        modules: ModulePolicy::Load,
        startup: CurrentGhost {
            cfg: ConfigInputs {
                ghost_root: ghost.dir.clone(),
                balloon_root: tmp.child("balloon").join("b"),
            },
            ghost,
            balloon: BalloonDecision {
                route: BalloonRoute::Default,
                dir: tmp.child("balloon").join("b"),
                folder: Some("b".to_owned()),
            },
        },
    });
    seat_slot_for_test(&mut world, slot);
    if let Some(first) = first {
        world.insert_resource(FirstExit(first));
    }
    world
}

/// `folder` を 1 回起こした最後の記録に `basewareversion` まで届いたか（起動系列の終わり）。
fn booted(rig: &SwitchRig, folder: &str) -> bool {
    rig.calls(folder).last().is_some_and(|calls| {
        calls
            .iter()
            .any(|c| matches!(c, RecordedCall::Notify { id, .. } if id == "basewareversion"))
    })
}

/// `folder` を最後に起こした回の `OnBoot` の Reference6 以降（Ref6/7 が無ければ `None`）。
fn on_boot_tail(rig: &SwitchRig, folder: &str) -> Option<Vec<String>> {
    rig.calls(folder)
        .last()
        .and_then(|calls| {
            calls.iter().find_map(|c| match c {
                RecordedCall::Get { id, references } if id == "OnBoot" => {
                    Some(references.get(6..).map(<[String]>::to_vec))
                }
                _ => None,
            })
        })
        .flatten()
}

/// 土台の根の記憶の置き場（App スコープ）。
fn app_dir(rig: &SwitchRig) -> PathBuf {
    rig.root.dir().join("app-profile")
}

/// 目録の `folder` の descript の `name`（無ければフォルダ名）＝印に書かれるはずの名前。
fn name_of(rig: &SwitchRig, folder: &str) -> String {
    areka_ghost::catalog_roots::list_ghosts(&areka_ghost::catalog_roots::BasewareRoots::single(
        rig.root.dir().to_path_buf(),
    ))
    .into_iter()
    .find(|e| e.identity.folder == folder)
    .and_then(|e| e.identity.name)
    .unwrap_or_else(|| folder.to_owned())
}

/// `fn main` と同じ形で起動の文脈を据え（argv の旗も）、初回の起動として起こす。
fn first_boot(rig: &mut SwitchRig, ghost: GhostDecision, origin: BootOrigin, argv_session: bool) {
    first_boot_with(rig, ghost, origin, argv_session, ModulePolicy::Load);
}

/// [`first_boot`] の、SHIORI の読み方の指定も決める形。
fn first_boot_with(
    rig: &mut SwitchRig,
    ghost: GhostDecision,
    origin: BootOrigin,
    argv_session: bool,
    modules: ModulePolicy,
) {
    let cfg = ConfigInputs {
        ghost_root: ghost.dir.clone(),
        balloon_root: rig.root.balloon_dir(BALLOON),
    };
    let balloon = BalloonDecision {
        route: BalloonRoute::Companion,
        dir: cfg.balloon_root.clone(),
        folder: Some(BALLOON.to_owned()),
    };
    // 新しいプロセスの名簿は空から始まる。
    rig.world
        .remove_resource::<areka_session::seat_roster::SeatRoster>();
    rig.world.insert_resource(BootContext {
        roots: areka_ghost::BasewareRoots::single(rig.root.dir().to_path_buf()),
        roots_origin: areka_interface::boot_context::RootsOrigin::EnvVar,
        app_profile_dir: app_dir(rig),
        helper_dir: PathBuf::from("main_session_mark_tests/使わない/helper"),
        argv_session,
        modules,
        startup: CurrentGhost {
            cfg: cfg.clone(),
            ghost: ghost.clone(),
            balloon: balloon.clone(),
        },
    });
    boot_first_ghost(
        &mut rig.world,
        &cfg,
        origin,
        &StartupDescriptValues {
            scopes: vec![0, 1],
            author_dpi: AuthorDpi::DEFAULT,
            zorder_raw: None,
            default_surfaces: areka_placement::DefaultSurfaces::builtin(),
        },
        &ghost,
        &balloon,
    )
    .expect("印を書ける");
}

/// 起動の文脈の SHIORI の読み方の指定が、初回の起動入力へ届く。
#[test]
fn the_first_boot_uses_the_module_policy_of_the_boot_context() {
    let mut rig = rig_with(scripted_a());
    let seen = rig.record_modules();
    let ghost = GhostDecision {
        route: GhostRoute::Memory,
        dir: rig.root.ghost_dir("A"),
        folder: Some("A".to_owned()),
    };

    first_boot_with(
        &mut rig,
        ghost,
        BootOrigin::Plain,
        false,
        ModulePolicy::Skip,
    );
    let down = rig.shutdown();

    assert_eq!(
        (seen.borrow().clone(), down),
        (vec![ModulePolicy::Skip], true)
    );
}

/// 土台の根の `folder` を記憶の経路で決まったゴーストとして初回の起動で起こす。
fn first_boot_memory(rig: &mut SwitchRig, folder: &str) {
    let ghost = GhostDecision {
        route: GhostRoute::Memory,
        dir: rig.root.ghost_dir(folder),
        folder: Some(folder.to_owned()),
    };
    first_boot(rig, ghost, BootOrigin::Plain, false);
}

/// `run()` の後の後始末を `fn main` と同じ順で踏む: 置き場から取り出し → 降ろす → 印の始末。
/// 戻りは（降ろせたか・印の判定）。
fn after_run_and_settle(rig: &mut SwitchRig) -> (bool, Option<MarkVerdict>) {
    let mut after = after_run(&mut rig.world);
    let end = down(rig, &mut after);
    let verdict = settle(&mut after, &end);
    (end.unclean.is_empty(), verdict)
}

/// `run()` の後に取り出した単位を置き場へ戻して有界に降ろす（土台の `shutdown` を使う）。
/// 降ろせなければその席を席ごとの理由にする。
fn down(rig: &mut SwitchRig, after: &mut AfterRun) -> Teardown {
    let taken = after.seats.pop();
    let taken_seat = taken.as_ref().map(|s| s.seat);
    seat_slot_for_test(&mut rig.world, taken.map(|s| s.session));
    let down_ok = rig.shutdown();
    let down = Teardown {
        run_ok: true,
        unclean: taken_seat
            .filter(|_| !down_ok)
            .map(|seat| (seat, "down_failed"))
            .into_iter()
            .collect(),
    };
    // 次の初回の起動は新しいプロセスの起動の席に据えるので、降ろした席は残さない。
    if let Some(seat) = areka_session::ghost_seats_test_support::first_seat(&rig.world) {
        areka_placement::seat::forget_seat(&mut rig.world, seat);
    }
    down
}

/// 同じ根で次に起動した結果。
#[derive(Debug, PartialEq, Eq)]
struct NextBoot {
    /// 起動前の解決で決まった経路とフォルダ。
    route: GhostRoute,
    folder: Option<String>,
    /// 起動前の解決の 4 つ目（印の値）と、それから組んだ由来。
    found: Option<String>,
    origin: BootOrigin,
    /// 起こした直後の印（起こす前に書かれる）。
    mark_after_boot: Option<String>,
    /// 起きたゴーストの `OnBoot` の Reference6 以降。
    on_boot_tail: Option<Vec<String>>,
    /// 有界に降ろせた。
    down: bool,
}

/// 同じ根で次に起動する（`fn main` と同じ手順: 起動前の解決 → 文脈 → 初回の起動）。
fn next_boot(rig: &mut SwitchRig) -> NextBoot {
    let app = app_dir(rig);
    let (_, ghost, _, found, _, _) = resolve_boot_from(
        areka_session::roots::single_env(rig.root.dir().to_path_buf()),
        &["areka.exe".to_owned()],
        &app,
        |n| panic!("無作為の段へ届いてはならない（候補 {n}）"),
        |_, dir| Ok(dir.to_path_buf()),
    )
    .expect("決まる");
    rig.world.remove_resource::<FirstExit>();
    let folder = ghost
        .folder
        .clone()
        .expect("argv でないのでフォルダ名が在る");
    let origin = first_boot_origin(found.clone());
    first_boot(rig, ghost.clone(), origin.clone(), false);
    let mark_after_boot = read_session_mark(&app);
    let reached = rig.pump_until(|rig| booted(rig, &folder));
    let tail = reached.then(|| on_boot_tail(rig, &folder)).flatten();
    let down = rig.shutdown();
    NextBoot {
        route: ghost.route,
        folder: ghost.folder,
        found,
        origin,
        mark_after_boot,
        on_boot_tail: tail,
        down,
    }
}

/// 印が在る次の起動の期待: 既定が選ばれ、落ちた名前が `fallen`、起こすと印が既定のフォルダになり、
/// 既定の `OnBoot` に Ref6＝halt・Ref7＝`fallen` が載る。
fn expected_halted_next(fallen: &str) -> NextBoot {
    NextBoot {
        route: GhostRoute::Default,
        folder: Some(DEFAULT_GHOST_FOLDER.to_owned()),
        found: Some(fallen.to_owned()),
        origin: BootOrigin::Halted {
            ghost_name: fallen.to_owned(),
        },
        mark_after_boot: Some(DEFAULT_GHOST_FOLDER.to_owned()),
        on_boot_tail: Some(vec!["halt".to_owned(), fallen.to_owned()]),
        down: true,
    }
}

/// A と既定ゴーストの 2 体の土台（既定は起動記録つき＝次の起動で `OnBoot` を直接送る）。
fn rig_with(a: FakeShiori) -> SwitchRig {
    let rig = switch_rig(vec![
        ("A", a),
        (
            DEFAULT_GHOST_FOLDER,
            FakeShiori::Scripted(Box::new(|| standard_script("\\0emo2\\e"))),
        ),
    ]);
    rig.plant_boot_record(DEFAULT_GHOST_FOLDER);
    rig
}

fn scripted_a() -> FakeShiori {
    FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e")))
}

// ---------------------------------------------------------------------------
// 据え付け
// ---------------------------------------------------------------------------

/// 据え付けのあと World に起動の文脈と起動入力の組み方が 1 つずつ在り、組んだ起動入力は本番のもの
/// （helper の結線・渡した由来・文脈の記憶の置き場）になる。
#[test]
fn install_puts_context_and_one_production_source() {
    let tmp = TempPath::new("mark-install");
    let mut world = World::new();
    let ctx = world_with(&tmp, decision(GhostRoute::Memory, Some("A")), None, None)
        .remove_resource::<BootContext>()
        .expect("文脈");
    install_boot_context(&mut world, ctx);

    let has_context = world.contains_resource::<BootContext>();
    let has_source = world.contains_non_send::<GhostBootInputsSource>();
    let cfg = ConfigInputs {
        ghost_root: tmp.child("ghost").join("B"),
        balloon_root: tmp.child("balloon").join("b"),
    };
    let inputs = boot_inputs(
        &world,
        &cfg,
        BootOrigin::Halted {
            ghost_name: "A".to_owned(),
        },
    );
    let helper_wired = matches!(
        &inputs.wiring.shiori,
        areka_ghost::ShioriWiring::Helper { helper_dir } if *helper_dir == tmp.child("helper")
    );
    let origin = inputs.wiring.boot_origin.clone();
    let roots = (inputs.wiring.ghost_root.clone(), inputs.helper_dir.clone());
    let app_profile_dir = inputs.wiring.app_profile_dir.clone();

    assert_eq!(
        (
            has_context,
            has_source,
            helper_wired,
            origin,
            roots,
            app_profile_dir,
        ),
        (
            true,
            true,
            true,
            BootOrigin::Halted {
                ghost_name: "A".to_owned()
            },
            (cfg.ghost_root.clone(), tmp.child("helper")),
            Some(tmp.child("app-profile")),
        ),
        "据え付けから本番の起動入力が組めない（文脈・組み方・helper の結線・由来・根と helper・記憶の置き場）"
    );
}

/// 印の値が在れば初回の起動の由来は「前回落ちた」、無ければ「ふつう」。
#[test]
fn first_boot_origin_follows_session_mark() {
    assert_eq!(
        (
            first_boot_origin(Some("A".to_owned())),
            first_boot_origin(None)
        ),
        (
            BootOrigin::Halted {
                ghost_name: "A".to_owned()
            },
            BootOrigin::Plain
        )
    );
}

// ---------------------------------------------------------------------------
// 印の一周（偽の SHIORI の土台で実際に起こして落とす）
// ---------------------------------------------------------------------------

/// 起動系列の途中で A が落ちる（接続に失敗）→ 印＝A が残る（最後のゴーストは A のままでも読まれない）
/// → 同じ根の次の起動で既定が選ばれ、落ちた名前が A、起こすと印が既定のフォルダになり、
/// 既定の `OnBoot` に Ref6＝halt・Ref7＝A が載る。告知と終了コード 1 も出る。
#[test]
fn boot_fault_keeps_mark_and_next_boot_is_default_with_halt() {
    let mut rig = rig_with(FakeShiori::ConnectFail);
    let app = app_dir(&rig);
    let mark_before = read_session_mark(&app);
    first_boot_memory(&mut rig, "A");
    let mark_at_boot = read_session_mark(&app);
    let exited = rig.pump_until(SwitchRig::exit_requested);

    let mut after = after_run(&mut rig.world);
    let scene_ghost = match &after.scene {
        Some(AlertScene::ShioriFault { ghost_name, .. }) => ghost_name.clone(),
        _ => None,
    };
    let fault_flag = after.fault;
    let end_a = down(&mut rig, &mut after);
    let down_a = end_a.unclean.is_empty();
    let verdict = settle(&mut after, &end_a);
    let mark_kept = read_session_mark(&app);
    save_scope(&app, "A");
    let last_before_next = read_last_ghost(&app);
    let next = next_boot(&mut rig);

    assert_eq!(
        (
            mark_before,
            mark_at_boot,
            exited,
            scene_ghost,
            fault_flag,
            down_a,
            verdict,
            mark_kept,
            last_before_next
        ),
        (
            None,
            Some("A".to_owned()),
            true,
            Some("A".to_owned()),
            true,
            true,
            Some(MarkVerdict::Keep("fault")),
            Some("A".to_owned()),
            Some("A".to_owned()),
        ),
        "起動系列の途中の失敗で印が残らない（起こす前・起こした直後・終了の指示・告知の名前・\
         終了コード 1・降ろせた・判定・残った印・最後のゴースト）"
    );
    assert_eq!(next, expected_halted_next("A"), "次の起動");
}

/// 定常に入ったあとの失敗でも印が残り、次の起動は既定＋Ref6/7（起動系列の途中かどうかは見ない）。
#[test]
fn fault_after_steady_keeps_mark() {
    let mut rig = rig_with(scripted_a());
    first_boot_memory(&mut rig, "A");
    let reached = rig.pump_until(|rig| booted(rig, "A"));
    // 定常のあとに SHIORI の失敗で止まった（予約の無い停止通知が終了を指示する形）。
    quit_app(
        &mut rig.world,
        ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault(ShioriFaultKind::Disconnected))),
    );
    let settled = after_run_and_settle(&mut rig);
    save_scope(&app_dir(&rig), "A");
    let next = next_boot(&mut rig);

    assert_eq!(
        (reached, settled),
        (true, (true, Some(MarkVerdict::Keep("fault")))),
        "定常のあとの失敗で印が残らない（届いた・降ろせた・判定）"
    );
    assert_eq!(next, expected_halted_next("A"), "次の起動");
}

/// 後始末を通さずに捨てた（強制終了の見立て）: 印は書いたまま残り、次の起動は既定＋Ref6/7。
#[test]
fn dropped_without_cleanup_keeps_mark() {
    let mut rig = rig_with(scripted_a());
    first_boot_memory(&mut rig, "A");
    let reached = rig.pump_until(|rig| booted(rig, "A"));
    // 印の始末を通さずに降ろすだけ（強制終了では後始末が走らない）。
    let down_a = rig.shutdown();
    save_scope(&app_dir(&rig), "A");
    let next = next_boot(&mut rig);

    assert_eq!((reached, down_a), (true, true), "届いた・降ろせた");
    assert_eq!(next, expected_halted_next("A"), "次の起動");
}

/// 印はフォルダ名で残り、次の起動はそのフォルダの descript の `name` を `session_mark_found` と
/// 既定の `OnBoot` の Ref7 に載せる（フォルダ名と名前が違うゴーストで見る）。
#[test]
fn mark_folder_turns_into_descript_name_on_next_boot() {
    const A_NAME: &str = "エー";
    let mut rig = rig_with(scripted_a());
    let descript = rig
        .root
        .ghost_dir("A")
        .join("ghost")
        .join("master")
        .join("descript.txt");
    let text = std::fs::read_to_string(&descript).expect("descript.txt は UTF-8");
    let renamed: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with("name,") {
                format!("name,{A_NAME}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    std::fs::write(&descript, renamed.join("\r\n")).expect("descript.txt を書き換える");
    seed_session_mark(&app_dir(&rig), "A").expect("印を書く");

    let (next, events) = capture(|| next_boot(&mut rig));
    let found: Vec<Option<String>> = log_capture_kit::events_named(&events, "session_mark_found")
        .into_iter()
        .map(|e| e.field("ghost").map(str::to_owned))
        .collect();

    assert_eq!(
        found,
        vec![Some(A_NAME.to_owned())],
        "session_mark_found の名前"
    );
    assert_eq!(next, expected_halted_next(A_NAME), "次の起動");
}

/// 既定ゴースト自身の失敗: 印＝既定の名前が残り、次も既定で落ちた名前は既定の名前。
#[test]
fn default_ghost_fault_keeps_its_own_name() {
    let mut rig = switch_rig(vec![(DEFAULT_GHOST_FOLDER, FakeShiori::ConnectFail)]);
    let app = app_dir(&rig);
    let default_name = name_of(&rig, DEFAULT_GHOST_FOLDER);
    let ghost = GhostDecision {
        route: GhostRoute::Default,
        dir: rig.root.ghost_dir(DEFAULT_GHOST_FOLDER),
        folder: Some(DEFAULT_GHOST_FOLDER.to_owned()),
    };
    first_boot(&mut rig, ghost, BootOrigin::Plain, false);
    let exited = rig.pump_until(SwitchRig::exit_requested);
    let settled = after_run_and_settle(&mut rig);
    let (_, next, _, found, _, _) = resolve_boot_from(
        areka_session::roots::single_env(rig.root.dir().to_path_buf()),
        &["areka.exe".to_owned()],
        &app,
        |n| panic!("無作為の段へ届いてはならない（候補 {n}）"),
        |_, dir| Ok(dir.to_path_buf()),
    )
    .expect("決まる");

    assert_eq!(
        (exited, settled, next.route, next.folder, found),
        (
            true,
            (true, Some(MarkVerdict::Keep("fault"))),
            GhostRoute::Default,
            Some(DEFAULT_GHOST_FOLDER.to_owned()),
            Some(default_name),
        ),
        "既定ゴースト自身の失敗の次の起動が崩れた（終了の指示・降ろせた・判定・経路・フォルダ・落ちた名前）"
    );
}

/// きれいな終わり（メニューの「終了」相当）: 降ろした後に印が消え、次の起動は記憶どおりで由来はふつう。
#[test]
fn clean_exit_clears_mark_and_next_boot_follows_memory() {
    let mut rig = rig_with(scripted_a());
    first_boot_memory(&mut rig, "A");
    let reached = rig.pump_until(|rig| booted(rig, "A"));
    quit_app(
        &mut rig.world,
        ExitOrigin::KanadeStopped(KanadeStopCause::Quit),
    );
    let settled = after_run_and_settle(&mut rig);
    let app = app_dir(&rig);
    let mark_after_exit = read_session_mark(&app);
    save_scope(&app, "A");
    let next = next_boot(&mut rig);

    assert_eq!(
        (reached, settled, mark_after_exit),
        (true, (true, Some(MarkVerdict::Clear)), None),
        "きれいな終わりで印が消えない（届いた・降ろせた・判定・印）"
    );
    assert_eq!(
        next,
        NextBoot {
            route: GhostRoute::Memory,
            folder: Some("A".to_owned()),
            found: None,
            origin: BootOrigin::Plain,
            mark_after_boot: Some("A".to_owned()),
            on_boot_tail: None,
            down: true,
        },
        "次の起動"
    );
}

/// argv で始まったプロセス: 印を読まず書かず消さない（前から在った印がそのまま残る）。
#[test]
fn argv_session_neither_reads_writes_nor_clears_mark() {
    let mut rig = rig_with(FakeShiori::ConnectFail);
    let app = app_dir(&rig);
    seed_session_mark(&app, "前の印").expect("起動中の印を書けない");
    let argv_dir = rig.root.ghost_dir("A");
    let found = resolve_boot_from(
        areka_session::roots::single_env(rig.root.dir().to_path_buf()),
        &["areka.exe".to_owned(), argv_dir.display().to_string()],
        &app,
        |n| panic!("無作為の段へ届いてはならない（候補 {n}）"),
        |_, dir| Ok(dir.to_path_buf()),
    )
    .expect("argv で決まる")
    .3;
    let ghost = GhostDecision {
        route: GhostRoute::Argv,
        dir: argv_dir,
        folder: None,
    };
    first_boot(&mut rig, ghost, BootOrigin::Plain, true);
    let mark_at_boot = read_session_mark(&app);
    let exited = rig.pump_until(SwitchRig::exit_requested);
    let settled = after_run_and_settle(&mut rig);

    assert_eq!(
        (
            found,
            mark_at_boot,
            exited,
            settled,
            read_session_mark(&app)
        ),
        (
            None,
            Some("前の印".to_owned()),
            true,
            (true, Some(MarkVerdict::Untouched)),
            Some("前の印".to_owned()),
        ),
        "argv の起動が印に触れた（解決の戻り・起こした直後・終了の指示・降ろせた＋判定・後始末の後）"
    );
}

#[path = "main_session_mark_fallback_tests.rs"]
mod fallback;
#[path = "main_ghost_swap_memory_tests.rs"]
mod ghost_swap_memory;
#[path = "main_session_mark_write_tests.rs"]
mod write;

// ---------------------------------------------------------------------------
// 告知と終了コード（切替の途中の致命・失敗でない終了）
// ---------------------------------------------------------------------------

/// 切替の途中の致命（既定へ戻せなかった）: 告知は起こそうとしていた既定ゴーストの名前と場所で
/// 組み（置き場は空・文脈の今のゴーストは最後に起きた A のまま）、印は残す（`switch_fatal`）。
#[test]
fn switch_fatal_names_the_default_ghost_and_keeps_mark() {
    let tmp = TempPath::new("mark-fatal");
    let mut world = world_with(
        &tmp,
        decision(GhostRoute::Switched, Some("A")),
        None,
        Some(ExitOrigin::GhostFallbackFailed(fault(
            ShioriFaultKind::Internal,
        ))),
    );
    let after = after_run(&mut world);
    let expected_root =
        std::path::absolute(tmp.child("ghost").join(DEFAULT_GHOST_FOLDER)).expect("絶対パス");
    let scene = after.scene.map(|s| match s {
        AlertScene::ShioriFault {
            ghost_name,
            ghost_root,
            ..
        } => (ghost_name, ghost_root),
        other => panic!("SHIORI の失敗の場面でない: {other:?}"),
    });
    let verdict = after.mark.as_ref().map(|mark| {
        session_mark_verdict(
            mark.first.as_ref(),
            mark.argv_session,
            mark.logsink_fallback,
            true,
        )
    });
    assert_eq!(
        (after.seats.is_empty(), scene, verdict, after.fault),
        (
            true,
            Some((Some(DEFAULT_GHOST_FOLDER.to_owned()), expected_root)),
            Some(MarkVerdict::Keep("switch_fatal")),
            true
        ),
        "致命の告知が既定ゴーストを指さないか印を消す（置き場・告知・判定・終了コード 1）"
    );
}

/// Fault 以外の終了（smoke・メニューの終了・出所なし）は告知が無く終了コード 0 のまま。
/// 印の材料は文脈の置き場と最初の出所を運ぶ。
#[test]
fn non_fault_exit_keeps_exit_code_zero() {
    let tmp = TempPath::new("mark-non-fault");
    let mut outcomes = Vec::new();
    for first in [
        Some(ExitOrigin::Smoke),
        Some(ExitOrigin::KanadeStopped(KanadeStopCause::Quit)),
        None,
    ] {
        let ghost = decision(GhostRoute::Memory, Some("A"));
        let mut world = world_with(
            &tmp,
            ghost.clone(),
            Some(GhostSession::for_test(None, ghost.dir.clone())),
            first.clone(),
        );
        let after = after_run(&mut world);
        let code_zero = finish_after_run(Ok(()), after.fault, || Ok(())).is_ok();
        let mark = after
            .mark
            .map(|m| (m.app_profile_dir, m.argv_session, m.first));
        outcomes.push((
            !after.seats.is_empty(),
            after.scene.is_none(),
            mark,
            code_zero,
        ));
    }
    let app = tmp.child("app-profile");
    assert_eq!(
        outcomes,
        vec![
            (
                true,
                true,
                Some((app.clone(), false, Some(ExitOrigin::Smoke))),
                true
            ),
            (
                true,
                true,
                Some((
                    app.clone(),
                    false,
                    Some(ExitOrigin::KanadeStopped(KanadeStopCause::Quit))
                )),
                true
            ),
            (true, true, Some((app, false, None)), true),
        ],
        "Fault 以外の終了が変わった（置き場の単位・告知なし・印の材料・終了コード 0）"
    );
}
