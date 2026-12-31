//! 13 種の書き込みが致命の机へ届く行列。
//!
//! 13 種を 1 つずつ書けなくし、失敗が机へ届くことを判定する。
//! - 投函の物（動いているゴーストの記憶の書き手を通る）: 本物の実行系を 1 体起こし（その書き手は
//!   致命の机の送り手つきで起きる）、書く置き場を普通のファイルに替えてから書き込みの場所を呼ぶ。
//!   反映の柵の後、机に届いていない（最初の出所が無い）ことを見てから汲み出しの系を 1 回回し、
//!   最初の出所が `MemoryWriteFailed` になることを判定する。
//! - 直の物（UI スレッドが置き場へ直に書く・App の範囲の記憶の名簿を含む）: 置き場を普通のファイルにして書き込みの場所を呼び、
//!   途中の物は最初の出所が `MemoryWriteFailed`、起動の時点は起動を止める口、後始末は告知を選ぶ口が
//!   失敗を返すことを判定する。
//!
//! 置き場の並びは、ゴーストが居る（投函）と居ない（直）の両方を踏む。判定した種類の集まりが
//! 表の 13 種と等しいことも判定する。根・検体はワークツリーの `target\` の下だけ。

use areka_ghost::prop_sink::{PROP_SET_CUE_NAME, PropSetCueSink};
use areka_kanade::{ChangeHandoff, KanadeNotice};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::consumer_ledger::test_support::carrier_cue;
use areka_session::ghost_seats_test_support::session_for_test;
use areka_sylphya::{PersistKey, PersistScope, SylphyaPublisher};
use dola::cue::CueSink;
use temp_path_kit::TempPath;

use crate::boot_first_ghost;
use crate::file_tree_test_support::{unwritable, writable};
use crate::memory_test_support::{publisher_of, routes};
use crate::sample_test_support::switch_rig;
use areka_interface::boot_context::BootContext;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::seat_current::{BalloonRoute, GhostRoute};
use areka_interface::switch_in_flight::{SwitchStage, WelcomeAttempt};
use areka_placement::AuthorDpi;
use areka_placement::persist::{char_pos_entries, persist_entries};
use areka_placement::resolver::PointPx;
use areka_runtime::last_skin::{record_last_balloon, record_last_shell};
use areka_session::boot_resolve::LastUsed;
use areka_session::boot_seam::insert_persist_wiring;
use areka_session::ghost_session::StartupDescriptValues;
use areka_session::ghost_switch::{on_notice, switch_to};
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use areka_session::session_end::test_support::reservation;
use areka_session::session_mark::{MarkInputs, Teardown, settle_session_mark};
use areka_session::write_failure::*;
use areka_sylphya::PersistFailure;
use bevy_ecs::prelude::*;

/// 13 種（アプリの記憶 6 種＋ゴーストごとの記憶 7 種）。
/// 読み取りだけの行列（`readonly_sites_tests.rs`）も同じ表を読む。
pub(crate) const KINDS: [&str; 13] = [
    "起動中の印を書く",
    "降ろした直後",
    "定常の印",
    "印を消す",
    "最後に使ったゴースト",
    "置き場の並び",
    "最後に使ったバルーン",
    "最後に使ったシェル",
    "最後のシェルだけ",
    "最後のバルーンだけ",
    "入れたバルーン",
    "窓の位置",
    "ゴーストのプロパティ",
];

/// 最初の出所の失敗の中身（`MemoryWriteFailed` でなければ `None`）。
fn first_failure(world: &World) -> Option<PersistFailure> {
    match world.get_resource::<FirstExit>().map(|f| &f.0) {
        Some(ExitOrigin::MemoryWriteFailed(failure)) => Some(failure.clone()),
        _ => None,
    }
}

/// 投函の物: 書き込みの場所を呼び、反映の柵の後に机の汲み出しを 1 回回して最初の出所を読む。
/// 汲み出しの前に最初の出所が在れば、場所が机を経ずに終わらせた（投函の道を通っていない）ので `None`。
fn posted(
    world: &mut World,
    publisher: &SylphyaPublisher,
    write: impl FnOnce(&mut World),
) -> Option<PersistFailure> {
    world.remove_resource::<FirstExit>();
    write(world);
    publisher.barrier().expect("記憶の書き手は生きている");
    if world.contains_resource::<FirstExit>() {
        return None;
    }
    drain_system(world);
    first_failure(world)
}

/// 直の物（途中）: 書き込みの場所を呼び、最初の出所を読む。
fn direct(world: &mut World, write: impl FnOnce(&mut World)) -> Option<PersistFailure> {
    world.remove_resource::<FirstExit>();
    write(world);
    first_failure(world)
}

#[test]
fn every_write_kind_reaches_the_desk() {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    rig.wire_app_memory();
    rig.boot("A");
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
    writable(&app);
    writable(&ghost);
    let picked = TempPath::under_target("write-failure-sites-picked");
    let (present_root, absent_root) = (picked.child("present"), picked.child("absent"));
    std::fs::create_dir_all(&present_root).unwrap();
    std::fs::create_dir_all(&absent_root).unwrap();

    // (種類, 期待のスコープ, 期待の key, 机に届いた失敗)
    let mut judged: Vec<(&str, PersistScope, PersistKey, Option<PersistFailure>)> = Vec::new();
    let world = &mut rig.world;

    // --- 直（名簿が UI スレッドから置き場へ書く）: 定常到達は最後のゴーストと印を 1 回で書く ---
    unwritable(&app);
    routes(world, GhostRoute::Memory, BalloonRoute::Argv);
    world.put_first_seat_map(reservation(SwitchStage::Welcoming {
        attempt: WelcomeAttempt::Target,
    }));
    let got = direct(world, |w| {
        on_notice(w, GhostSeatId::FIRST, KanadeNotice::Steady)
    });
    judged.push((
        "最後に使ったゴースト",
        PersistScope::App,
        PersistKey::LastGhost,
        got.clone(),
    ));
    judged.push(("定常の印", PersistScope::App, PersistKey::LastRunning, got));

    // --- 投函（ゴーストの記憶の書き手を通る）: アプリの記憶 ---

    world.resource_mut::<BootContext>().roots_origin =
        areka_interface::boot_context::RootsOrigin::Default;
    let got = posted(world, &publisher, |w| {
        crate::roots::add_root(w, present_root.clone());
    });
    judged.push((
        "置き場の並び",
        PersistScope::App,
        PersistKey::BasewareRoots,
        got,
    ));
    writable(&app);

    // --- 投函: ゴーストごとの記憶 ---
    unwritable(&ghost);
    routes(world, GhostRoute::Argv, BalloonRoute::Memory);
    let got = posted(world, &publisher, |w| {
        let ctx = areka_session::ghost_seats_test_support::current_for_test(w).expect("席の決め");
        LastUsed {
            ghost: &ctx.ghost,
            balloon: &ctx.balloon,
            shell_folder: "master",
        }
        .record(&publisher);
    });
    judged.push((
        "最後に使ったバルーン",
        PersistScope::Ghost,
        PersistKey::LastBalloon,
        got,
    ));

    routes(world, GhostRoute::Argv, BalloonRoute::Argv);
    let got = posted(world, &publisher, |w| {
        let ctx = areka_session::ghost_seats_test_support::current_for_test(w).expect("席の決め");
        LastUsed {
            ghost: &ctx.ghost,
            balloon: &ctx.balloon,
            shell_folder: "master",
        }
        .record(&publisher);
    });
    judged.push((
        "最後に使ったシェル",
        PersistScope::Ghost,
        PersistKey::LastShell,
        got,
    ));

    let got = posted(world, &publisher, |_| {
        record_last_shell(&publisher, "master")
    });
    judged.push((
        "最後のシェルだけ",
        PersistScope::Ghost,
        PersistKey::LastShell,
        got,
    ));

    let got = posted(world, &publisher, |_| record_last_balloon(&publisher, "b"));
    judged.push((
        "最後のバルーンだけ",
        PersistScope::Ghost,
        PersistKey::LastBalloon,
        got,
    ));

    let got = posted(world, &publisher, |w| {
        crate::install::desk::remember_balloon(w, "b".to_owned());
    });
    judged.push((
        "入れたバルーン",
        PersistScope::Ghost,
        PersistKey::LastBalloon,
        got,
    ));

    let seat = areka_session::ghost_seats_test_support::first_seat(&*world)
        .expect("1 つの席が据わっている");
    insert_persist_wiring(world, seat, publisher.clone());
    let got = posted(world, &publisher, |w| {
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
    judged.push(("窓の位置", PersistScope::Ghost, window_x, got));

    let got = posted(world, &publisher, |_| {
        PropSetCueSink::new(publisher.clone()).emit(carrier_cue(
            PROP_SET_CUE_NAME,
            &[&PersistKey::BootCount.to_canonical_key(), "7"],
        ));
    });
    judged.push((
        "ゴーストのプロパティ",
        PersistScope::Ghost,
        PersistKey::BootCount,
        got,
    ));
    writable(&ghost);

    // 降ろす（書ける置き場で降ろし、降ろす途中の書き込みを机に残さない）。
    assert!(rig.shutdown(), "A を降ろせる");
    let world = &mut rig.world;
    drain_system(world);

    // --- 直（UI スレッドが置き場へ直に書く）: アプリの記憶 ---
    unwritable(&app);
    let got = direct(world, |w| crate::roots::add_root(w, absent_root.clone()));
    judged.push((
        "置き場の並び",
        PersistScope::App,
        PersistKey::BasewareRoots,
        got,
    ));

    world.put_first_seat_map(reservation(SwitchStage::SendOff));
    let got = direct(world, |w| {
        switch_to(w, GhostSeatId::FIRST, ChangeHandoff { script: None })
    });
    judged.push((
        "降ろした直後",
        PersistScope::App,
        PersistKey::LastGhost,
        got,
    ));

    // 印を消す: 本番と同じく World の名簿の終わりの書き込みを通り、後始末が失敗を受け、告知を選ぶ口が
    // 失敗を返す（終了コード 1）。印の在る記憶のファイルを読み取り専用にして書けなくする。
    writable(&app);
    areka_session::boot_resolve::seed_session_mark(&app, "A").expect("印を書く");
    let memory = app.join("sylphya.sqlite");
    let mut permissions = std::fs::metadata(&memory).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&memory, permissions.clone()).unwrap();
    let (verdict, failed) = settle_session_mark(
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
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "Windows のファイルの読み取り専用の属性を戻す"
    )]
    permissions.set_readonly(false);
    std::fs::set_permissions(&memory, permissions).unwrap();
    unwritable(&app);
    assert_eq!(verdict, areka_session::session_mark::MarkVerdict::Clear);
    let told = tell_at_close(None, failed.clone(), None, true);
    judged.push((
        "印を消す",
        PersistScope::App,
        PersistKey::LastRunning,
        failed.filter(|_| told.is_err()),
    ));

    // 起動中の印を書く: 起こす前に書けず、起動を止める口が失敗を返す。ゴーストは起こさない。
    // 新しいプロセスの名簿は空から始まる。
    world.remove_resource::<areka_session::seat_roster::SeatRoster>();
    let (cfg, ghost_decision, balloon_decision) = {
        let c = areka_session::ghost_seats_test_support::current_for_test(world).expect("席の決め");
        (c.cfg.clone(), c.ghost.clone(), c.balloon.clone())
    };
    let descript = StartupDescriptValues {
        scopes: vec![0, 1],
        author_dpi: AuthorDpi::DEFAULT,
        zorder_raw: None,
        default_surfaces: areka_placement::DefaultSurfaces::builtin(),
    };
    let boot = boot_first_ghost(
        world,
        &cfg,
        areka_kanade::BootOrigin::Plain,
        &descript,
        &ghost_decision,
        &balloon_decision,
    );
    let slot_empty = session_for_test(&world).is_none();
    let got = boot.err().filter(|failure| {
        stop_boot_with(failure.clone(), true).code() == crate::bindings::E_FAIL && slot_empty
    });
    judged.push((
        "起動中の印を書く",
        PersistScope::App,
        PersistKey::LastRunning,
        got,
    ));
    writable(&app);

    // 判定: どの種類も、期待のスコープと key の失敗が机に届いた。
    let missed: Vec<String> = judged
        .iter()
        .filter(|(_, scope, key, got)| {
            !got.as_ref()
                .is_some_and(|f| f.scope == *scope && f.keys.contains(key))
        })
        .map(|(kind, scope, key, got)| format!("{kind}（{scope:?}・{key:?}）: {got:?}"))
        .collect();
    assert!(missed.is_empty(), "机に届かなかった書き込み: {missed:#?}");

    // 判定した種類の集まりが表の 13 種と等しい（置き場の並びは居る・居ないの 2 回で 1 種）。
    let mut kinds: Vec<&str> = judged.iter().map(|(kind, ..)| *kind).collect();
    kinds.sort_unstable();
    kinds.dedup();
    let mut table = KINDS.to_vec();
    table.sort_unstable();
    assert_eq!(kinds, table, "判定した種類が表と合わない");
}
