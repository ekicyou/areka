//! 13 種の書き込みを読み取りだけで踏む行列。
//!
//! 書けないときの告知の行列（`write_failure_sites_tests.rs`）と同じ表 [`KINDS`] を読み、検体の根に
//! 試験の取っ手（[`WithholdGuard::under`]）を立てて、13 種の書き込みの場所を 1 つずつ呼ぶ。
//! どの種類も、次の 3 つを判定する。
//! - 記憶のファイルの中身と置き場の木が、呼ぶ前と同じ
//! - 保存の口（`load_scope`・`fs_backend`）から期待の値が読み返せる
//! - 致命の机に何も届かない（最初の出所が無い）
//!
//! 判定した種類の集まりが表と等しいことも判定する（1 種でも抜けたら赤）。ふつうの起動で書くことは、
//! 同じ表を使う `every_write_kind_reaches_the_desk` が判定する。プロセスに 1 つの旗は立てない
//! （取っ手だけで控える・構造の試験が固める）。根はワークツリーの `target\` の下だけ。

use areka_ghost::prop_sink::{PROP_SET_CUE_NAME, PropSetCueSink};
use areka_kanade::{ChangeHandoff, KanadeNotice};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::consumer_ledger::test_support::carrier_cue;
use areka_sylphya::persist::withhold::WithholdGuard;
use areka_sylphya::{PersistKey, PersistScope, SylphyaPublisher};
use bevy_ecs::prelude::*;
use dola::cue::CueSink;
use temp_path_kit::TempPath;

use super::write_failure_sites_tests::KINDS;
use crate::boot_first_ghost;
use crate::file_tree_test_support::tree;
use crate::memory_test_support::{publisher_of, read_back, routes};
use crate::sample_test_support::switch_rig;
use areka_interface::boot_context::BootContext;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::seat_current::{BalloonRoute, GhostRoute};
use areka_interface::switch_in_flight::{SwitchInFlight, SwitchStage, WelcomeAttempt};
use areka_placement::AuthorDpi;
use areka_placement::persist::{char_pos_entries, persist_entries};
use areka_placement::resolver::PointPx;
use areka_runtime::last_skin::{record_last_balloon, record_last_shell};
use areka_session::boot_resolve::{DEFAULT_GHOST_FOLDER, LastUsed, running_folder};
use areka_session::boot_seam::insert_persist_wiring;
use areka_session::ghost_session::StartupDescriptValues;
use areka_session::ghost_switch::{on_notice, switch_to};
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use areka_session::session_mark::{MarkInputs, Teardown, settle_session_mark};
use areka_session::write_failure::drain_system;

/// 書き込みの場所を呼び、記憶の書き手の反映の柵と机の汲み出しを 1 回回して、机に届いたか
/// （最初の出所が在るか）を返す。
fn reached_desk(
    world: &mut World,
    publisher: Option<&SylphyaPublisher>,
    write: impl FnOnce(&mut World),
) -> bool {
    write(world);
    if let Some(publisher) = publisher {
        publisher.barrier().expect("記憶の書き手は生きている");
    }
    drain_system(world);
    world.contains_resource::<FirstExit>()
}

/// 切替の予約（切替先 B は実際に起こすので、根の下の本物のフォルダを指す）。
fn reservation(rig: &SwitchRig, stage: SwitchStage) -> SwitchInFlight {
    let mut r = areka_session::session_end::test_support::reservation(stage);
    r.target.dir = rig.root.ghost_dir("B");
    r.prev.dir = rig.root.ghost_dir("A");
    r
}

/// 1 種の判定の記録（種類, 期待のスコープ, 期待の key, 期待の値）。
type Expect = (&'static str, PersistScope, PersistKey, String);

#[test]
fn every_write_kind_is_withheld_under_the_guard() {
    let script = || FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e")));
    let mut rig = switch_rig(vec![("A", script()), ("B", script())]);
    rig.wire_app_memory();
    // 切替先 B の窓の準備が閉包を投函する先（取り出しの系は回さないので走らない）。
    rig.world
        .insert_resource(wintf::ecs::widget::bitmap_source::WintfTaskPool::with_threads(1));
    rig.boot("A");
    let root = rig.root.dir().to_path_buf();
    let app = rig.app_dir();
    let ghost = rig
        .root
        .ghost_dir("A")
        .join("ghost")
        .join("master")
        .join("profile")
        .join("areka");
    let publisher = publisher_of(&rig.world);
    publisher.barrier().expect("起動の書き込みが済む");
    let picked = TempPath::under_target("readonly-sites-picked");
    let (present_root, absent_root) = (picked.child("present"), picked.child("absent"));
    std::fs::create_dir_all(&present_root).unwrap();
    std::fs::create_dir_all(&absent_root).unwrap();

    let _guard = WithholdGuard::under(&root);
    let before = tree(&root);

    let mut judged: Vec<&str> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    let mut judge = |kind: &'static str, desk: bool, expect: Expect| {
        let (_, scope, key, value) = &expect;
        // 印を消すは空の値を書き、読み返しでは鍵が無い形になる（無い＝空として比べる）。
        let got = read_back(&app, &ghost, *scope, *key).unwrap_or_default();
        if desk {
            failed.push(format!("{kind}: 致命の机に届いた"));
        }
        if tree(&root) != before {
            failed.push(format!("{kind}: 根の木が変わった"));
        }
        if got != *value {
            failed.push(format!(
                "{kind}（{scope:?}・{key:?}）: 読み返し {got:?} ≠ 期待 {value:?}"
            ));
        }
        judged.push(kind);
    };
    let welcoming = reservation(
        &rig,
        SwitchStage::Welcoming {
            attempt: WelcomeAttempt::Target,
        },
    );
    let send_off = reservation(&rig, SwitchStage::SendOff);
    let world = &mut rig.world;
    let ctx_ghost_folder = |w: &World| {
        areka_session::ghost_seats_test_support::current_for_test(w)
            .expect("席の決め")
            .ghost
            .folder
            .clone()
            .expect("記憶で決まったゴーストのフォルダ")
    };
    let last_used = |w: &mut World| {
        let ctx = areka_session::ghost_seats_test_support::current_for_test(w).expect("席の決め");
        LastUsed {
            ghost: &ctx.ghost,
            balloon: &ctx.balloon,
            shell_folder: "master",
        }
        .record(&publisher);
    };

    // 最後に使ったもの（ゴースト・バルーン・シェル）は起動が書いた値と同じ値を書くので、先に別の値で
    // 塗ってから書き戻させる（塗らないと、書かなかったときも読み返しが合ってしまう）。
    let paint = |w: &mut World, scope: PersistScope, key: PersistKey| {
        let desk = reached_desk(w, Some(&publisher), |_| {
            publisher.persist_put(scope, vec![(key, "painted".to_owned())]);
        });
        assert!(!desk, "塗りの書き込みが机に届いた: {key:?}");
        assert_eq!(
            read_back(&app, &ghost, scope, key).as_deref(),
            Some("painted")
        );
    };

    // --- 直（名簿が UI スレッドから置き場へ書く）: 定常到達は最後のゴーストと印を 1 回で書く ---
    routes(world, GhostRoute::Memory, BalloonRoute::Argv);
    paint(world, PersistScope::App, PersistKey::LastGhost);
    world.put_first_seat_map(welcoming);
    let desk = reached_desk(world, Some(&publisher), |w| {
        on_notice(w, GhostSeatId::FIRST, KanadeNotice::Steady)
    });
    let kind = "最後に使ったゴースト";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::App,
            PersistKey::LastGhost,
            ctx_ghost_folder(world),
        ),
    );
    let kind = "定常の印";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::App,
            PersistKey::LastRunning,
            ctx_ghost_folder(world),
        ),
    );

    world.resource_mut::<BootContext>().roots_origin =
        areka_interface::boot_context::RootsOrigin::Default;
    let desk = reached_desk(world, Some(&publisher), |w| {
        crate::roots::add_root(w, present_root.clone());
    });
    let encoded = |w: &World| {
        areka_session::roots::encode_memory(
            &w.resource::<BootContext>().roots,
            areka_session::roots::user_root::exe_dir().as_deref(),
        )
    };
    let kind = "置き場の並び";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::App,
            PersistKey::BasewareRoots,
            encoded(world),
        ),
    );

    // --- 投函: ゴーストごとの記憶 ---
    routes(world, GhostRoute::Argv, BalloonRoute::Memory);
    let balloon = areka_session::ghost_seats_test_support::current_for_test(&world)
        .expect("席の決め")
        .balloon
        .folder
        .clone()
        .expect("記憶で決まったバルーンのフォルダ");
    paint(world, PersistScope::Ghost, PersistKey::LastBalloon);
    let desk = reached_desk(world, Some(&publisher), last_used);
    let kind = "最後に使ったバルーン";
    judge(
        kind,
        desk,
        (kind, PersistScope::Ghost, PersistKey::LastBalloon, balloon),
    );

    paint(world, PersistScope::Ghost, PersistKey::LastShell);
    routes(world, GhostRoute::Argv, BalloonRoute::Argv);
    let desk = reached_desk(world, Some(&publisher), last_used);
    let kind = "最後に使ったシェル";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::Ghost,
            PersistKey::LastShell,
            "master".to_owned(),
        ),
    );

    let desk = reached_desk(world, Some(&publisher), |_| {
        record_last_shell(&publisher, "shell-only")
    });
    let kind = "最後のシェルだけ";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::Ghost,
            PersistKey::LastShell,
            "shell-only".to_owned(),
        ),
    );

    let desk = reached_desk(world, Some(&publisher), |_| {
        record_last_balloon(&publisher, "balloon-only")
    });
    let kind = "最後のバルーンだけ";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::Ghost,
            PersistKey::LastBalloon,
            "balloon-only".to_owned(),
        ),
    );

    let desk = reached_desk(world, Some(&publisher), |w| {
        crate::install::desk::remember_balloon(w, "installed".to_owned());
    });
    let kind = "入れたバルーン";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::Ghost,
            PersistKey::LastBalloon,
            "installed".to_owned(),
        ),
    );

    let seat = areka_session::ghost_seats_test_support::first_seat(&*world)
        .expect("1 つの席が据わっている");
    insert_persist_wiring(world, seat, publisher.clone());
    let desk = reached_desk(world, Some(&publisher), |w| {
        persist_entries(
            w,
            areka_placement::seat::GhostSeatId::FIRST,
            char_pos_entries(0, PointPx { x: 10, y: 20 }),
        );
    });
    let window_x = PersistKey::WindowPos {
        scope: 0,
        axis: areka_sylphya::Axis::X,
    };
    let kind = "窓の位置";
    judge(
        kind,
        desk,
        (kind, PersistScope::Ghost, window_x, "10".to_owned()),
    );

    let desk = reached_desk(world, Some(&publisher), |_| {
        PropSetCueSink::new(publisher.clone()).emit(carrier_cue(
            PROP_SET_CUE_NAME,
            &[&PersistKey::BootCount.to_canonical_key(), "7"],
        ));
    });
    let kind = "ゴーストのプロパティ";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::Ghost,
            PersistKey::BootCount,
            "7".to_owned(),
        ),
    );

    // 降ろす（取っ手の下のまま）。
    assert!(rig.shutdown(), "A を降ろせる");
    let world = &mut rig.world;
    drain_system(world);

    // --- 直（UI スレッドが置き場へ直に書く）: アプリの記憶 ---
    let desk = reached_desk(world, None, |w| {
        crate::roots::add_root(w, absent_root.clone())
    });
    let kind = "置き場の並び";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::App,
            PersistKey::BasewareRoots,
            encoded(world),
        ),
    );

    // 降ろした直後: 最後のゴースト＝既定・印＝切替先を書き、切替先 B を起こす。
    world.put_first_seat_map(send_off);
    let desk = reached_desk(world, None, |w| {
        switch_to(w, GhostSeatId::FIRST, ChangeHandoff { script: None })
    });
    let kind = "降ろした直後";
    judge(
        kind,
        desk,
        (
            kind,
            PersistScope::App,
            PersistKey::LastGhost,
            DEFAULT_GHOST_FOLDER.to_owned(),
        ),
    );
    let ghost_after_drop = read_back(&app, &ghost, PersistScope::App, PersistKey::LastRunning);
    assert_eq!(ghost_after_drop.as_deref(), Some("B"), "印は切替先");
    assert!(rig.shutdown(), "B を降ろせる");
    let world = &mut rig.world;
    drain_system(world);

    // 印を消す: 本番と同じく World の名簿の終わりの書き込みを通り、後始末が失敗を返さない（告知を選ぶ口も Ok）。
    let (verdict, clear_failed) = settle_session_mark(
        &MarkInputs {
            app_profile_dir: app.clone(),
            argv_session: false,
            first: Some(ExitOrigin::Escape),
            logsink_fallback: false,
        },
        &Teardown {
            run_ok: true,
            unclean: Vec::new(),
        },
        world
            .get_resource_mut::<areka_session::seat_roster::SeatRoster>()
            .as_deref_mut(),
    );
    assert_eq!(verdict, areka_session::session_mark::MarkVerdict::Clear);
    let told = areka_session::write_failure::tell_at_close(None, clear_failed.clone(), None, true);
    let kind = "印を消す";
    judge(
        kind,
        clear_failed.is_some() || told.is_err(),
        (
            kind,
            PersistScope::App,
            PersistKey::LastRunning,
            String::new(),
        ),
    );

    // 起動中の印を書く: 起動を止めずにゴーストを起こす。
    let (cfg, ghost_decision, balloon_decision) = {
        let c =
            areka_session::ghost_seats_test_support::current_for_test(&world).expect("席の決め");
        (c.cfg.clone(), c.ghost.clone(), c.balloon.clone())
    };
    let descript = StartupDescriptValues {
        scopes: vec![0, 1],
        author_dpi: AuthorDpi::DEFAULT,
        zorder_raw: None,
        default_surfaces: areka_placement::DefaultSurfaces::builtin(),
    };
    // 新しいプロセスの名簿は空から始まる。
    world.remove_resource::<areka_session::seat_roster::SeatRoster>();
    let mut boot = Ok(areka_placement::seat::GhostSeatId::FIRST);
    let desk = reached_desk(world, None, |w| {
        boot = boot_first_ghost(
            w,
            &cfg,
            areka_kanade::BootOrigin::Plain,
            &descript,
            &ghost_decision,
            &balloon_decision,
        );
    });
    let kind = "起動中の印を書く";
    judge(
        kind,
        desk || boot.is_err(),
        (
            kind,
            PersistScope::App,
            PersistKey::LastRunning,
            running_folder(&ghost_decision),
        ),
    );
    assert!(rig.shutdown(), "起こしたゴーストを降ろせる");

    assert!(
        failed.is_empty(),
        "読み取りだけで守れなかった書き込み: {failed:#?}"
    );
    // 判定した種類の集まりが表の 13 種と等しい（置き場の並びは居る・居ないの 2 回で 1 種）。
    judged.sort_unstable();
    judged.dedup();
    let mut table = KINDS.to_vec();
    table.sort_unstable();
    assert_eq!(judged, table, "判定した種類が表と合わない");
}
