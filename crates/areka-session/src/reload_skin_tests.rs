//! shell・balloon・descript の読み直しの列の決定論テスト。
//!
//! 置き場のゴーストは kanade の送出端と seriko の送り手だけを持つテスト用の組み立て（実行系が無いので
//! 今のシェルは分からず、シェルの段は始められない）。差し替えの相の合図（`skin_applied`・
//! `skin_phase_ended`）はここから直に呼ぶ（本番の出どころは `areka-runtime` の `frame/switch.rs`。
//! `skin_applied` は口の束（`areka-runtime` の `session_hooks.rs`。中身は `hooks.rs` が据える）を通り、
//! `skin_phase_ended` は知らせの受け手 `session_notices.rs` が呼ぶ）。名前と readme とシェルの段の実物は、偽の SHIORI で起こしたゴースト（`ghost_switch_test_support`）で突き合わせる。
//! 判定は集めてから 1 回。

use crate::ghost_seats_pair_test_support::spawn_seat_windows_for_test;
use crate::ghost_seats_test_support::{ghost_for_test, seat_for_test};
use areka_interface::reload_in_flight::{DescriptParts, skin_applied};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_user_data::profile_areka_root;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use areka_emo_compose::BindSet;
use areka_ghost::BasewareRoot;
use areka_kanade::KanadeMsg;
use areka_seriko::{
    BindResolver, MockSurfaceOutput, SerikoLoopConfig, SurfaceResolver, spawn_seriko,
};
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;
use tracing::Level;
use wintf::ecs::world::tick_waker::testing;

use super::*;
use crate::boot_resolve::boot_resolve_tests::{count_event, events_named};
use crate::ghost_session::GhostSession;
use crate::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use crate::readme::ReadmeWiring;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute};
use areka_runtime::layer_notice_drain::drain_layer_notices;

struct Rig {
    world: World,
    kanade: Receiver<KanadeMsg>,
    root: BasewareRoot,
    ghost: String,
    _temp: TempPath,
}

/// 起動の文脈（今のゴースト `A`・今のバルーン `kaku`）・置き場・結線・窓口の登録をそろえた World。
fn rig(label: &str) -> Rig {
    let temp = TempPath::under_target(label);
    let root = BasewareRoot::new(temp.path().to_path_buf());
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_resource(super::test_support::boot_context(temp.path(), &root));
    let (tx, kanade) = mpsc::channel();
    let seriko = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        areka_seriko::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    )
    .0;
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx), root.ghost_dir("A")).with_seriko_sink(seriko),
    );
    world.put_first_seat_map(areka_runtime::frame::shared_test_support::wiring().1);
    spawn_seat_windows_for_test(&mut world, GhostSeatId::FIRST, &[0, 1], "A");
    register(&mut world);
    let ghost = std::path::absolute(root.ghost_dir("A"))
        .unwrap()
        .display()
        .to_string();
    Rig {
        world,
        kanade,
        root,
        ghost,
        _temp: temp,
    }
}

fn req(target: ReloadTarget) -> ReloadRequest {
    ReloadRequest {
        target,
        origin: ReloadOrigin::Script,
        notes: DescriptNotes::default(),
    }
}

fn parts(ghost: bool, shell: bool, balloon: bool) -> ReloadTarget {
    ReloadTarget::Descript(DescriptParts {
        ghost,
        shell,
        balloon,
    })
}

/// 印の段の写し（列・applied・予約の鍵）。印が無い・別の段なら `None`。
fn skins(world: &World) -> Option<(Vec<SkinStep>, bool, Option<(SkinKind, PathBuf)>)> {
    match &world.first_seat_map::<ReloadInFlight>()?.stage {
        ReloadStage::Skins {
            queue,
            applied,
            reserved,
        } => Some((queue.iter().copied().collect(), *applied, reserved.clone())),
        _ => None,
    }
}

/// 列の途中の印を直に置く（相の合図の判定用）。
fn plant(world: &mut World, queue: &[SkinStep], applied: bool, reserved: (SkinKind, PathBuf)) {
    world.put_first_seat_map(ReloadInFlight {
        target: parts(false, true, true),
        origin: ReloadOrigin::Script,
        ghost: "planted".to_owned(),
        stage: ReloadStage::Skins {
            queue: queue.iter().copied().collect(),
            applied,
            reserved: Some(reserved),
        },
    });
}

/// kanade へ届いた待ちの依頼（`raise` の有無）の並び。
fn waits(rx: &Receiver<KanadeMsg>) -> Vec<bool> {
    rx.try_iter()
        .filter_map(|m| match m {
            KanadeMsg::AwaitTalkGap { raise, .. } => Some(raise.is_some()),
            _ => None,
        })
        .collect()
}

fn skin_in_flight(world: &World) -> Option<(SkinKind, PathBuf)> {
    world
        .first_seat_map::<SkinSwitchInFlight>()
        .map(|f| (f.kind, f.target.dir.clone()))
}

/// `reload_failed`／`reload_done` の (event, 水準, target, reason, ghost) の並び。
fn ends(events: &[CapturedEvent]) -> Vec<(String, Level, String, Option<String>, Option<String>)> {
    events
        .iter()
        .filter(|e| matches!(e.field_str("event"), Some("reload_failed" | "reload_done")))
        .map(|e| {
            (
                e.field_str("event").unwrap_or_default().to_owned(),
                e.level,
                e.target.clone(),
                e.field_str("reason").map(str::to_owned),
                e.field("ghost").map(str::to_owned),
            )
        })
        .collect()
}

fn failed_end(
    reason: &str,
    ghost: &str,
) -> (String, Level, String, Option<String>, Option<String>) {
    (
        "reload_failed".to_owned(),
        Level::ERROR,
        TARGET_ERROR.to_owned(),
        Some(reason.to_owned()),
        Some(ghost.to_owned()),
    )
}

fn write_descript(dir: &Path, body: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(
        dir.join("descript.txt"),
        format!("charset,UTF-8\r\n{body}\r\n"),
    )
    .unwrap();
}

/// 段の列は対象から組む（`ghost` は名前とシェル・重なった段は 1 度・この順）。
#[test]
fn steps_are_built_from_the_target() {
    use SkinStep::{Balloon, Names, Shell};
    let got: Vec<Vec<SkinStep>> = [
        ReloadTarget::Shell,
        ReloadTarget::Balloon,
        ReloadTarget::Descript(DescriptParts::ALL),
        parts(true, false, false),
        parts(true, true, false),
        parts(false, true, false),
        parts(false, false, true),
        parts(false, true, true),
        ReloadTarget::Ghost,
    ]
    .iter()
    .map(|t| skin_steps(t).into_iter().collect())
    .collect();
    assert_eq!(
        got,
        vec![
            vec![Shell],
            vec![Balloon],
            vec![Names, Shell, Balloon],
            vec![Names, Shell],
            vec![Names, Shell],
            vec![Shell],
            vec![Balloon],
            vec![Shell, Balloon],
            vec![],
        ]
    );
}

/// balloon の読み直し: 今のバルーンのフォルダを切替先に `raise` 無しの待ちを 1 件頼み、予約の鍵を印に
/// 控える。述語は鍵が合うときだけ真。
#[test]
fn balloon_reload_reserves_the_current_balloon() {
    let mut rig = rig("areka-reload-skin-balloon");
    let kaku = rig.root.balloon_dir("kaku");
    let verdict = request_reload(
        &mut rig.world,
        GhostSeatId::FIRST,
        req(ReloadTarget::Balloon),
    );
    let preds = (
        skin_is_reload(&rig.world, GhostSeatId::FIRST, SkinKind::Balloon, &kaku),
        skin_is_reload(
            &rig.world,
            GhostSeatId::FIRST,
            SkinKind::Balloon,
            Path::new("other"),
        ),
        skin_is_reload(&rig.world, GhostSeatId::FIRST, SkinKind::Shell, &kaku),
    );
    assert_eq!(
        (
            verdict,
            waits(&rig.kanade),
            skins(&rig.world),
            skin_in_flight(&rig.world),
            rig.world
                .first_seat_map::<SkinSwitchInFlight>()
                .map(|f| f.target.folder.clone()),
            preds,
        ),
        (
            ReloadVerdict::Accepted,
            vec![false],
            Some((vec![], false, Some((SkinKind::Balloon, kaku.clone())))),
            Some((SkinKind::Balloon, kaku)),
            Some("kaku".to_owned()),
            (true, false, false),
        )
    );
}

/// 差し替えが済んだ相の終わりで列が空なら `reload_done` を 1 件残して印を下ろす。
#[test]
fn applied_phase_end_with_empty_queue_is_done() {
    let mut rig = rig("areka-reload-skin-done");
    let kaku = rig.root.balloon_dir("kaku");
    request_reload(
        &mut rig.world,
        GhostSeatId::FIRST,
        req(ReloadTarget::Balloon),
    );
    let (_, events) = capture(|| {
        skin_applied(&mut rig.world, GhostSeatId::FIRST);
        rig.world.take_first_seat_map::<SkinSwitchInFlight>();
        skin_phase_ended(&mut rig.world, GhostSeatId::FIRST, SkinKind::Balloon, &kaku);
    });
    assert_eq!(
        (
            ends(&events),
            events_named(&events, "reload_done")
                .first()
                .and_then(|e| e.field("target").map(str::to_owned)),
            events.iter().filter(|e| e.level <= Level::WARN).count(),
            rig.world.first_seat_map::<ReloadInFlight>().is_none(),
        ),
        (
            vec![(
                "reload_done".to_owned(),
                Level::INFO,
                "areka_session::reload".to_owned(),
                None,
                Some(rig.ghost.clone()),
            )],
            Some("Balloon".to_owned()),
            0,
            true,
        )
    );
}

/// 差し替えが済んだ相の終わりで列が残っていれば次の段を始める（終わりの記録はまだ無い）。
#[test]
fn applied_phase_end_starts_the_next_step() {
    let mut rig = rig("areka-reload-skin-next");
    let shell = rig.root.ghost_dir("A").join("shell").join("master");
    let kaku = rig.root.balloon_dir("kaku");
    plant(
        &mut rig.world,
        &[SkinStep::Balloon],
        false,
        (SkinKind::Shell, shell.clone()),
    );
    let (_, events) = capture(|| {
        skin_applied(&mut rig.world, GhostSeatId::FIRST);
        skin_phase_ended(&mut rig.world, GhostSeatId::FIRST, SkinKind::Shell, &shell);
    });
    assert_eq!(
        (
            ends(&events),
            waits(&rig.kanade),
            skins(&rig.world),
            skin_in_flight(&rig.world),
        ),
        (
            vec![],
            vec![false],
            Some((vec![], false, Some((SkinKind::Balloon, kaku.clone())))),
            Some((SkinKind::Balloon, kaku)),
        )
    );
}

/// 毎フレームの相の中で差し替えが終わっても、続きの段は同じ巡のうちに始まる
/// （相の間は席の表に結線が無いので、始めるのは相を抜けた後でなければならない）。
#[test]
fn the_next_step_starts_in_the_cycle_whose_frame_phase_ends() {
    let mut rig = rig("areka-reload-skin-next-in-frame");
    crate::hooks::install(&mut rig.world);
    test_support::receive_notices(&mut rig.world);
    let kaku = rig.root.balloon_dir("kaku");
    let shell = rig.root.ghost_dir("A").join("shell").join("master");
    plant(
        &mut rig.world,
        &[SkinStep::Balloon],
        true,
        (SkinKind::Shell, shell.clone()),
    );
    test_support::plant_skin_switch(&mut rig.world, SkinKind::Shell, &shell);
    let (_, events) = capture(|| {
        areka_runtime::frame::frame_system(&mut rig.world);
        drain_layer_notices(&mut rig.world);
    });
    assert_eq!(
        (
            ends(&events),
            waits(&rig.kanade),
            skin_in_flight(&rig.world)
        ),
        (vec![], vec![false], Some((SkinKind::Balloon, kaku)))
    );
}

/// 差し替えが済まずに相が終わったら `reload_failed(skin_failed)` を残して止まる（残りの段は始めない）。
#[test]
fn phase_end_without_applied_fails_and_stops() {
    let mut rig = rig("areka-reload-skin-failed");
    let shell = rig.root.ghost_dir("A").join("shell").join("master");
    plant(
        &mut rig.world,
        &[SkinStep::Balloon],
        false,
        (SkinKind::Shell, shell.clone()),
    );
    let (_, events) =
        capture(|| skin_phase_ended(&mut rig.world, GhostSeatId::FIRST, SkinKind::Shell, &shell));
    assert_eq!(
        (
            ends(&events),
            waits(&rig.kanade),
            rig.world.first_seat_map::<ReloadInFlight>().is_none(),
            skin_in_flight(&rig.world),
        ),
        (
            vec![failed_end("skin_failed", "planted")],
            vec![],
            true,
            None
        )
    );
}

/// 他人の予約（鍵が合わない相）では述語は偽で、その相の終わりで `reload_failed(overtaken)` を残して
/// 印を下ろす。段の間に他人の予約が在れば上書きせずに同じく `overtaken`。
#[test]
fn foreign_reservation_is_false_and_ends_as_overtaken() {
    let mut rig = rig("areka-reload-skin-foreign");
    let kaku = rig.root.balloon_dir("kaku");
    let other = rig.root.balloon_dir("other");
    plant(
        &mut rig.world,
        &[],
        false,
        (SkinKind::Balloon, kaku.clone()),
    );
    let is_reload = skin_is_reload(&rig.world, GhostSeatId::FIRST, SkinKind::Balloon, &other);
    let (_, foreign) = capture(|| {
        skin_phase_ended(
            &mut rig.world,
            GhostSeatId::FIRST,
            SkinKind::Balloon,
            &other,
        )
    });
    let first_mark_gone = rig.world.first_seat_map::<ReloadInFlight>().is_none();

    // 段の間: 次の段を始めようとしたら他人の予約が既に在る。
    plant(
        &mut rig.world,
        &[SkinStep::Balloon],
        true,
        (SkinKind::Shell, kaku.clone()),
    );
    super::test_support::plant_skin_switch(&mut rig.world, SkinKind::Balloon, &other);
    let (_, between) =
        capture(|| skin_phase_ended(&mut rig.world, GhostSeatId::FIRST, SkinKind::Shell, &kaku));

    assert_eq!(
        (
            is_reload,
            ends(&foreign),
            first_mark_gone,
            ends(&between),
            rig.world.first_seat_map::<ReloadInFlight>().is_none(),
            skin_in_flight(&rig.world),
            waits(&rig.kanade),
        ),
        (
            false,
            vec![failed_end("overtaken", "planted")],
            true,
            vec![failed_end("overtaken", "planted")],
            true,
            Some((SkinKind::Balloon, other)),
            vec![],
        )
    );
}

/// descript の `ghost`: descript.txt が読めなければ値を保って `reload_descript_read_failed` を
/// （ファイルとゴースト名つきで）1 件残し列を続ける（ここでは次のシェルの段が今のシェルを知らずに
/// `no_context` で止まる）。読めても実行系が無く名前を替えられなければ `names_failed`。
#[test]
fn names_step_read_failure_keeps_going_and_no_runtime_fails() {
    let mut rig = rig("areka-reload-skin-names");
    let (_, unread) = capture(|| {
        request_reload(
            &mut rig.world,
            GhostSeatId::FIRST,
            req(parts(true, false, false)),
        )
    });
    let read_failed: Vec<_> = events_named(&unread, "reload_descript_read_failed")
        .into_iter()
        .map(|e| {
            (
                e.level,
                e.target.clone(),
                e.field("ghost").map(str::to_owned),
                e.field("file").map(str::to_owned),
            )
        })
        .collect();

    write_descript(
        &rig.root.ghost_dir("A").join("ghost").join("master"),
        "name,A",
    );
    write_descript(
        &rig.root.ghost_dir("A").join("shell").join("master"),
        "name,通常",
    );
    let (_, readable) = capture(|| {
        request_reload(
            &mut rig.world,
            GhostSeatId::FIRST,
            req(parts(true, false, false)),
        )
    });

    let file = rig
        .root
        .ghost_dir("A")
        .join("ghost")
        .join("master")
        .join("descript.txt")
        .display()
        .to_string();
    assert_eq!(
        (
            read_failed,
            ends(&unread),
            ends(&readable),
            rig.world.first_seat_map::<ReloadInFlight>().is_none(),
            waits(&rig.kanade),
        ),
        (
            vec![(
                Level::ERROR,
                TARGET_ERROR.to_owned(),
                Some(rig.ghost.clone()),
                Some(file)
            )],
            vec![failed_end("no_context", &rig.ghost)],
            vec![failed_end("names_failed", &rig.ghost)],
            true,
            vec![],
        )
    );
}

/// 偽の SHIORI で起こしたゴーストで descript（`ghost`）を読み直す: 名前と readme の置き場が書き換えた
/// descript.txt の値に替わり、続くシェルの段が実行系のマウントの今のシェルを切替先に予約する。
#[test]
fn descript_ghost_replaces_names_and_readme_then_reserves_the_current_shell() {
    let mut rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    rig.boot("A");
    spawn_seat_windows_for_test(&mut rig.world, GhostSeatId::FIRST, &[0, 1], "A");
    let steady = rig.wait_steady();
    let ghost_root = rig.root.ghost_dir("A");
    let descript = ghost_root.join("ghost").join("master").join("descript.txt");
    let text = std::fs::read_to_string(&descript).unwrap();
    let rewritten: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with("sakura.name,") {
                "sakura.name,読み直したさくら".to_owned()
            } else {
                line.to_owned()
            }
        })
        .chain(["readme,readme-reloaded.txt".to_owned()])
        .collect();
    std::fs::write(&descript, rewritten.join("\r\n")).unwrap();

    let verdict = request_reload(
        &mut rig.world,
        GhostSeatId::FIRST,
        req(parts(true, false, false)),
    );
    let ghost = ghost_for_test(&rig.world).unwrap();
    let sakura = ghost.names().and_then(|n| n.sakura_name.clone());
    let shell_dir = ghost.runtime().map(|r| r.mount().shell.dir.clone());
    let readme = rig
        .world
        .first_seat_map::<ReadmeWiring>()
        .map(|w| w.path().to_path_buf());
    let marked = skins(&rig.world);
    let reserved = skin_in_flight(&rig.world);
    rig.world.take_first_seat_map::<ReloadInFlight>();
    let shutdown_ok = rig.shutdown();

    let shell_dir = shell_dir.expect("実行系のマウントにシェルが在る");
    assert_eq!(
        (
            steady,
            verdict,
            sakura,
            readme,
            marked,
            reserved,
            shutdown_ok
        ),
        (
            true,
            ReloadVerdict::Accepted,
            Some("読み直したさくら".to_owned()),
            Some(ghost_root.join("readme-reloaded.txt")),
            Some((vec![], false, Some((SkinKind::Shell, shell_dir.clone())))),
            Some((SkinKind::Shell, shell_dir)),
            true,
        ),
        "(定常, 判定, さくらの名前, readme の置き場, 印の段, 予約, 降ろせた)"
    );
}

/// シェルのエイリアスで動いているゴーストの descript の読み直しは、同じエイリアスのフォルダを
/// シェルにして読み、名前を替える。
///
/// # 非空虚性
/// 欄をフォルダ名のまま渡すと、ゴースト内の `shell/dev` が無くて読めず `reload_descript_read_failed`
/// が残り名前が替わらないので赤。
#[test]
fn descript_reload_reads_with_the_shell_alias_folder() {
    let mut rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    rig.boot("A");
    spawn_seat_windows_for_test(&mut rig.world, GhostSeatId::FIRST, &[0, 1], "A");
    let steady = rig.wait_steady();
    let ghost_root = rig.root.ghost_dir("A");
    let tmp = TempPath::under_target("areka-reload-skin-shell-alias");
    let alias = tmp.path().join("work").join("dev");
    crate::ghost_switch_test_support::copy_tree(
        &ghost_root.join("shell").join("master"),
        &alias,
        None,
    );
    {
        let mut ctx = rig
            .world
            .get_resource_mut::<areka_interface::boot_context::BootContext>()
            .expect("起動の文脈");
        ctx.roots = ctx.roots.clone().with_aliases(areka_ghost::Aliases {
            shells: vec![areka_ghost::ShellAlias {
                ghost: "A".to_owned(),
                dir: alias.clone(),
            }],
            ..areka_ghost::Aliases::default()
        });
    }
    let moved = crate::ghost_seats_test_support::ghost_for_test_mut(&mut rig.world)
        .is_some_and(|s| s.set_shell_dir(alias.clone(), profile_areka_root(&alias)));
    let descript = ghost_root.join("ghost").join("master").join("descript.txt");
    let text = std::fs::read_to_string(&descript).unwrap();
    let rewritten: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with("sakura.name,") {
                "sakura.name,読み直したさくら".to_owned()
            } else {
                line.to_owned()
            }
        })
        .collect();
    std::fs::write(&descript, rewritten.join("\r\n")).unwrap();

    let (verdict, events) = capture(|| {
        request_reload(
            &mut rig.world,
            GhostSeatId::FIRST,
            req(parts(true, false, false)),
        )
    });
    let sakura =
        ghost_for_test(&rig.world).and_then(|s| s.names().and_then(|n| n.sakura_name.clone()));
    let reserved = skin_in_flight(&rig.world);
    rig.world.take_first_seat_map::<ReloadInFlight>();
    let shutdown_ok = rig.shutdown();

    assert_eq!(
        (
            steady,
            moved,
            verdict,
            count_event(&events, "reload_descript_read_failed"),
            sakura,
            reserved,
            shutdown_ok
        ),
        (
            true,
            true,
            ReloadVerdict::Accepted,
            0,
            Some("読み直したさくら".to_owned()),
            Some((SkinKind::Shell, alias)),
            true,
        ),
        "(定常, エイリアスへ移せた, 判定, 読めなかった数, さくらの名前, 予約, 降ろせた)"
    );
}

/// ゴーストの中のバルーン（`<ゴースト>\balloon\<名>`）を使っているときの balloon の読み直し（`\![reload,balloon]`・
/// MCP の読み直しと同じ窓口）は、同じ場所とフォルダ名で予約し、根の同じ名前へ組み直さない。
///
/// # 非空虚性
/// 今のバルーンをフォルダ名から根で組み直すと、予約の鍵と切替先が `balloon\inner` になって赤。
#[test]
fn balloon_reload_keeps_the_ghost_inner_balloon_in_place() {
    let mut rig = rig("areka-reload-skin-ghost-inner-balloon");
    let inner = rig.root.ghost_dir("A").join("balloon").join("inner");
    crate::ghost_seats_test_support::current_for_test_mut(&mut rig.world)
        .expect("席の決め")
        .0
        .balloon = BalloonDecision {
        route: BalloonRoute::Memory,
        dir: inner.clone(),
        folder: Some("inner".to_owned()),
    };
    let verdict = request_reload(
        &mut rig.world,
        GhostSeatId::FIRST,
        req(ReloadTarget::Balloon),
    );
    assert_eq!(
        (
            verdict,
            skin_in_flight(&rig.world),
            rig.world
                .first_seat_map::<SkinSwitchInFlight>()
                .map(|f| (f.target.dir.clone(), f.target.folder.clone())),
            skin_is_reload(&rig.world, GhostSeatId::FIRST, SkinKind::Balloon, &inner),
            skin_is_reload(
                &rig.world,
                GhostSeatId::FIRST,
                SkinKind::Balloon,
                &rig.root.balloon_dir("inner")
            ),
        ),
        (
            ReloadVerdict::Accepted,
            Some((SkinKind::Balloon, inner.clone())),
            Some((inner, "inner".to_owned())),
            true,
            false,
        )
    );
}

/// kanade が落ちた後（受信端の drop）: shiori・ghost・balloon を 1 回ずつ要求すると、どれも
/// `reload_failed` を 1 件だけ残して印 `ReloadInFlight` を残さず、4 回目の要求は断られない
/// （印が残ると以後の読み直しが全部 `reload_in_flight` で断られる）。
/// `accept_skin` の送り損ねの道を通すため、実行系の要らないバルーンで回す。
#[test]
fn reload_requests_after_kanade_died_fail_once_and_leave_no_mark() {
    let mut rig = rig("areka-reload-kanade-died");
    drop(std::mem::replace(&mut rig.kanade, mpsc::channel().1));
    let mut got = Vec::new();
    for target in [
        ReloadTarget::Shiori,
        ReloadTarget::Ghost,
        ReloadTarget::Balloon,
    ] {
        let (_, events) =
            capture(|| request_reload(&mut rig.world, GhostSeatId::FIRST, req(target)));
        let failed: Vec<_> = ends(&events)
            .into_iter()
            .filter(|e| e.0 == "reload_failed")
            .map(|e| e.3.unwrap_or_default())
            .collect();
        got.push((
            failed,
            rig.world.first_seat_map::<ReloadInFlight>().is_some(),
        ));
    }
    let (_, events) = capture(|| {
        request_reload(
            &mut rig.world,
            GhostSeatId::FIRST,
            req(ReloadTarget::Shiori),
        )
    });
    let fourth_refused = count_event(&events, "reload_refused");
    assert_eq!(
        (got, fourth_refused),
        (
            vec![
                (vec!["kanade_gone".to_owned()], false),
                (vec!["not_accepted".to_owned()], false),
                (vec!["kanade_gone".to_owned()], false),
            ],
            0,
        ),
        "(要求ごとの (reload_failed の理由, 印が残る), 4 回目の reload_refused の数)"
    );
}

/// 窓の無い席のバルーンの読み直しは、切替の断りの理由（窓の表が無い）どおり `no_context` で閉じる。
#[test]
fn a_skin_reload_on_a_seat_without_windows_fails_as_no_context() {
    let mut rig = rig("areka-reload-no-windows");
    areka_placement::seat_windows::remove_seat_state::<areka_placement::spawn::GhostWindows>(
        &mut rig.world,
        GhostSeatId::FIRST,
    );
    let (_, events) = capture(|| {
        request_reload(
            &mut rig.world,
            GhostSeatId::FIRST,
            req(ReloadTarget::Balloon),
        )
    });
    assert_eq!(
        (
            ends(&events),
            rig.world.first_seat_map::<ReloadInFlight>().is_none()
        ),
        (vec![failed_end("no_context", &rig.ghost)], true)
    );
}

/// 今のシェルの読み直しも、受けた時点で次の刻みを起こす。
#[test]
fn a_shell_reload_wakes_the_tick() {
    let mut rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    rig.boot("A");
    spawn_seat_windows_for_test(&mut rig.world, GhostSeatId::FIRST, &[0, 1], "A");
    let steady = rig.wait_steady();

    let lock = testing::lock();
    testing::clear();
    let verdict = request_reload(&mut rig.world, GhostSeatId::FIRST, req(ReloadTarget::Shell));
    let woken = testing::woken();
    drop(lock);
    let reserved = skin_in_flight(&rig.world).map(|(kind, _)| kind);
    rig.world.take_first_seat_map::<ReloadInFlight>();
    let shutdown_ok = rig.shutdown();

    assert_eq!(
        (steady, verdict, woken, reserved, shutdown_ok),
        (
            true,
            ReloadVerdict::Accepted,
            true,
            Some(SkinKind::Shell),
            true
        ),
        "(定常, 判定, 起きたか, 予約, 降ろせた)"
    );
}
