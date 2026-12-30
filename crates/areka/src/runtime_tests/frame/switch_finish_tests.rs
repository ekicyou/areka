//! 差し替えの相の完了の段と後始末の決定論テスト。
//!
//! 置き換えの返信は、テストが持つ送り手から偽の値を流す（drain も GPU も回さない）。置き場の
//! ゴーストは kanade の送出端の代わりに観測用の線と、偽の置き場の口（`MemBackend`）へ書く本物の
//! 記憶の書き手を持つ。実行系と窓は無いので、実行系の今のシェルの書き換えと配置の入れ直しは
//! 縮退の記録（`skin_shell_dir_not_set`・`reseed_skipped`）になる（実物は統合テスト
//! `shell_balloon_switch_session_tests.rs` が偽の SHIORI で突き合わせる）。

use areka_interface::layer_notice::{LayerNotice, subscribe};
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::seat_windows::SeatStateForTest as _;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_session::ghost_seats_test_support::seat_for_test;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use areka_actor::{ReplySender, reply_channel};
use areka_emo_present::{PresentError, PresentOutcome, TargetId};
use areka_emo_text::actor::{ResolvedBalloonText, TextSlotBinding};
use areka_emo_text::place::TextPlace;
use areka_ghost::BasewareRoot;
use areka_kanade::{KanadeMsg, ShioriMethod};
use areka_sylphya::store::{MemBackend, StoreBackend};
use areka_sylphya::{
    PersistKey, PersistScope, ScopeRoots, SylphyaInit, SylphyaParts, load_scope, save_scope,
    spawn_sylphya,
};
use bevy_ecs::world::World;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;

use super::run_switch_phase;
use crate::session_tests::{count, events_named};
use areka_interface::boot_context::BootContext;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
use areka_interface::seat_current::{ConfigInputs, CurrentGhost};
use areka_placement::reseed::BalloonPlacementInputs;
use areka_placement::reseed::test_support as reseed_tests;
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::source::{DescriptSource, GhostTitles};
use areka_placement::sticky_group_ledger::{
    StickyGroup, StickyGroupLedger, StickySource, apply_set_sticky, seed_sticky_descript,
};
use areka_placement::zorder_group_ledger::GroupSource;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::frame::test_support::{headless_wiring_with, zero_clock};
use areka_runtime::shell_box_assets::ShellBoxAssets;
use areka_runtime::shell_cursor_assets::ShellCursorAssets;
use areka_runtime::skin_switch::{SkinSwitchInFlight, SkinSwitchStage, SwapFinish};
use areka_runtime::switch_assets::{SwapPayload, SwapSlot};
use areka_session::ghost_session::GhostSession;
use face_tests::new_balloon_definitions;
// 私有の欄は渡し口から読み書きする。
use areka_runtime::frame::wiring::test_support::{last_drain_mut, zorder_ledger};

// ---------------------------------------------------------------- 土台

struct Rig {
    world: World,
    wiring: RuntimeWiring,
    /// kanade の代わり（置き場のゴーストの送出端の受信端）。
    kanade: Receiver<KanadeMsg>,
    /// scope ごとの置き換えの返信の送り手（drain の代わり）。
    replies: Vec<(u32, Option<ReplySender<PresentOutcome>>)>,
    store: Arc<dyn StoreBackend>,
    roots: ScopeRoots,
    /// 記憶の書き手（`None`＝書き手が無いゴースト）。
    sylphya: Option<SylphyaParts>,
}

fn entry(key: PersistKey, value: &str) -> (PersistKey, String) {
    (key, value.to_owned())
}

/// 前から在る Ghost スコープの記憶（どちらの鍵も古い値）。
fn old_memory() -> Vec<(PersistKey, String)> {
    vec![
        entry(PersistKey::LastBalloon, "old-balloon"),
        entry(PersistKey::LastShell, "old-shell"),
    ]
}

fn shell_target() -> SkinCandidate {
    SkinCandidate {
        dir: PathBuf::from("skins/ghost/A/shell/summer"),
        folder: "summer".to_owned(),
        name: Some("夏服".to_owned()),
        hidden: false,
        shared: false,
    }
}

fn balloon_target() -> SkinCandidate {
    SkinCandidate {
        dir: PathBuf::from("skins/balloon/fluffy"),
        folder: "fluffy".to_owned(),
        name: Some("ふわふわ".to_owned()),
        hidden: false,
        shared: false,
    }
}

fn abs(dir: &Path) -> String {
    std::path::absolute(dir).unwrap().display().to_string()
}

/// 新しいシェルの後始末の残り（`seriko.zorder` は `1,0`）。
fn shell_finish() -> SwapFinish {
    SwapFinish::Shell {
        natives: Default::default(),
        source: DescriptSource {
            ghost_kv: BTreeMap::new(),
            shell_kv: [("seriko.zorder".to_owned(), "1,0".to_owned())].into(),
            shell_dir: shell_target().dir,
            titles: GhostTitles::from_scope_titles([(0, "s".to_string())]),
        },
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: BTreeMap::new(),
        },
        restored: Vec::new(),
        boxes: ShellBoxAssets::default(),
        cursors: ShellCursorAssets::default(),
        tooltips: Default::default(),
        declared: [0, 1].into(),
        shell_source: None,
    }
}

/// 新しいバルーンの後始末の残り（scope 0・1 の面ごとの定義の束と背景色）。
fn balloon_finish() -> SwapFinish {
    SwapFinish::Balloon {
        natives: Default::default(),
        scopes: [0, 1]
            .map(|scope| {
                (
                    scope,
                    new_balloon_definitions(scope),
                    (10, 20, 30),
                    Default::default(),
                )
            })
            .into(),
        author_dpi: 96,
    }
}

/// 起動の文脈（今のバルーンは argv で決まった `kaku`）。
fn boot_context() -> BootContext {
    let root = BasewareRoot::new(PathBuf::from("skins"));
    BootContext {
        roots: areka_ghost::BasewareRoots::single(root.dir().to_path_buf()),
        roots_origin: areka_interface::boot_context::RootsOrigin::EnvVar,
        app_profile_dir: PathBuf::from("skins/profile"),
        helper_dir: PathBuf::from("skins/helper"),
        argv_session: true,
        modules: areka_interface::boot_context::ModulePolicy::Load,
        startup: CurrentGhost {
            cfg: ConfigInputs {
                ghost_root: root.ghost_dir("A"),
                balloon_root: root.balloon_dir("kaku"),
            },
            ghost: GhostDecision {
                route: GhostRoute::Default,
                dir: root.ghost_dir("A"),
                folder: Some("A".to_owned()),
            },
            balloon: BalloonDecision {
                route: BalloonRoute::Argv,
                dir: root.balloon_dir("kaku"),
                folder: None,
            },
        },
    }
}

/// 頼んだ段（scope 0・1 の返信待ち）の印と、kanade・記憶の書き手の代わりを持つ置き場のゴースト。
fn rig(kind: SkinKind, with_memory: bool) -> Rig {
    let finish = match kind {
        SkinKind::Shell => shell_finish(),
        SkinKind::Balloon => balloon_finish(),
    };
    rig_on(World::new(), kind, with_memory, finish)
}

/// [`rig`] の土台を `world`（窓を組んだ World など）の上に、後始末の残り `finish` で組む。
fn rig_on(mut world: World, kind: SkinKind, with_memory: bool, finish: SwapFinish) -> Rig {
    areka_session::reload::test_support::receive_notices(&mut world);
    let store: Arc<dyn StoreBackend> = MemBackend::new();
    let roots = ScopeRoots {
        app: Some(PathBuf::from("/app")),
        ghost: Some(PathBuf::from("/g")),
        ..ScopeRoots::default()
    };
    save_scope(PersistScope::Ghost, &roots, &store, old_memory());
    let sylphya =
        with_memory.then(|| spawn_sylphya(SylphyaInit::new(roots.clone(), store.clone())));
    let (kanade_tx, kanade) = mpsc::channel();
    let mut session = GhostSession::for_test(Some(kanade_tx), PathBuf::from("skins/ghost/A"));
    if let Some(parts) = &sylphya {
        session = session.with_memory_publisher(parts.publisher.clone());
    }
    world.insert_resource(boot_context());
    seat_for_test(&mut world, session);

    let target = match kind {
        SkinKind::Shell => shell_target(),
        SkinKind::Balloon => balloon_target(),
    };
    let mut replies = Vec::new();
    let mut receivers = Vec::new();
    for scope in [0, 1] {
        let (tx, rx) = reply_channel::<PresentOutcome>();
        replies.push((scope, Some(tx)));
        receivers.push((scope, rx));
    }
    world.put_first_seat_map(SkinSwitchInFlight {
        kind,
        target,
        stage: SkinSwitchStage::Committed {
            epoch: 7,
            replies: receivers,
            kept: [0, 1].into(),
            finish,
            marked: None,
            committed_at: Instant::now(),
        },
    });
    Rig {
        world,
        wiring: headless_wiring_with(areka_actor::retained_channel().1, zero_clock()),
        kanade,
        replies,
        store,
        roots,
        sylphya,
    }
}

/// 1 フレームぶん差し替えの相と相の後の知らせの取り出しを回し、出た記録を返す。
fn frame(rig: &mut Rig) -> Vec<CapturedEvent> {
    capture(|| {
        run_switch_phase(&mut rig.wiring, GhostSeatId::FIRST, &mut rig.world);
        drain_layer_notices(&mut rig.world);
    })
    .1
}

/// scope の置き換えの返信を送る（drain が `ReplaceTarget` を適用した結果の代わり）。
fn answer(rig: &mut Rig, scope: u32, outcome: PresentOutcome) {
    let slot = rig.replies.iter_mut().find(|r| r.0 == scope).unwrap();
    slot.1.take().unwrap().send(outcome).unwrap();
}

/// scope の置き換えの返信の送り手を落とす（drain が返さずに捨てた形）。
fn drop_reply(rig: &mut Rig, scope: u32) {
    let slot = rig.replies.iter_mut().find(|r| r.0 == scope).unwrap();
    drop(slot.1.take());
}

/// 進行中の印の段（`None`＝印が無い）。
fn stage(world: &World) -> Option<&'static str> {
    world
        .first_seat_map::<SkinSwitchInFlight>()
        .map(|m| match m.stage {
            SkinSwitchStage::Waiting { .. } => "waiting",
            SkinSwitchStage::Committed { .. } => "committed",
        })
}

/// kanade へ届いた汎用の入口の便り (id, Reference, GET か, 返信端なしか)。それ以外は印だけ。
fn raised(rig: &Rig) -> Vec<(String, Vec<String>, bool, bool)> {
    rig.kanade
        .try_iter()
        .map(|msg| match msg {
            KanadeMsg::RaiseEvent {
                id,
                references,
                method,
                reply,
            } => (id, references, method == ShioriMethod::Get, reply.is_none()),
            _ => (
                "（汎用の入口でない便り）".to_owned(),
                Vec::new(),
                false,
                false,
            ),
        })
        .collect()
}

/// 記憶の書き手を閉じ、Ghost スコープの記憶を読み戻す（書き手が無ければ置き場をそのまま読む）。
fn memory(rig: Rig) -> Vec<(PersistKey, String)> {
    if let Some(parts) = rig.sylphya {
        drop(rig.world);
        parts.publisher.barrier().expect("barrier");
        parts.publisher.close();
        areka_runtime::spine::join_bounded("sylphya", parts.handle).expect("sylphya が終わる");
    }
    load_scope(PersistScope::Ghost, &rig.roots, &rig.store)
}

/// `skin_*`・`last_*` の記録の (event, 水準, stage)。
fn records(events: &[CapturedEvent]) -> Vec<(String, Level, Option<String>)> {
    events
        .iter()
        .filter_map(|e| {
            let event = e.field_str("event")?;
            (event.starts_with("skin_") || event.starts_with("last_")).then(|| {
                (
                    event.to_owned(),
                    e.level,
                    e.field_str("stage").map(str::to_owned),
                )
            })
        })
        .collect()
}

fn rec(event: &str, level: Level, stage: Option<&str>) -> (String, Level, Option<String>) {
    (event.to_owned(), level, stage.map(str::to_owned))
}

fn attach_failure() -> PresentOutcome {
    Err(PresentError::TargetNotAttached(TargetId(2)))
}

/// 差し替えの相が終わったフレームでだけ、終えた相の種類とフォルダが 1 回知らされる。
#[test]
fn the_frame_that_ends_the_phase_tells_it_once() {
    let mut rig = rig(SkinKind::Shell, false);
    let notices = subscribe(&mut rig.world);
    frame(&mut rig);
    assert_eq!(notices.try_iter().count(), 0, "返信を待つ間は知らせない");

    drop_reply(&mut rig, 0);
    frame(&mut rig);
    frame(&mut rig);
    let told: Vec<_> = notices.try_iter().collect();
    let [LayerNotice::SkinPhaseEnded { seat, kind, dir }] = &told[..] else {
        panic!("知らせは 1 件: {told:?}");
    };
    assert_eq!(
        (*seat, *kind, dir),
        (GhostSeatId::FIRST, SkinKind::Shell, &shell_target().dir)
    );
}

// ---------------------------------------------------------------- 失敗と待ち

/// 置き換えの返信のどれかが失敗か送り手の脱落なら `error!(skin_switch_failed, stage=attach)` 1 件で
/// 印を消し、記憶・通知（kanade への便り）は 0。
#[test]
fn reply_failure_records_one_error_and_writes_nothing() {
    type Poke = fn(&mut Rig);
    let pokes: [(&str, Poke); 2] = [
        ("失敗の返信", |r| {
            answer(r, 0, Ok(()));
            answer(r, 1, attach_failure());
        }),
        ("送り手が落ちた", |r| {
            drop_reply(r, 0);
            answer(r, 1, Ok(()));
        }),
    ];
    let mut got = Vec::new();
    let mut want = Vec::new();
    for kind in [SkinKind::Shell, SkinKind::Balloon] {
        for (label, poke) in pokes {
            let mut rig = rig(kind, true);
            poke(&mut rig);
            let events = frame(&mut rig);
            let seen = (records(&events), stage(&rig.world), raised(&rig));
            got.push((kind, label, seen, memory(rig)));
            want.push((
                kind,
                label,
                (
                    vec![rec("skin_switch_failed", Level::ERROR, Some("attach"))],
                    None,
                    Vec::new(),
                ),
                old_memory(),
            ));
        }
    }
    assert_eq!(
        got, want,
        "(種別, 場面, (skin_*／last_* の記録, 印, kanade への便り), 記憶)"
    );
}

/// 表示の橋渡しの代わりに置き場を持ち、起動の結線（`PreparedRuntime::finish`）と同じ形で結線状態へ渡す。
/// 返り値を落とすと、seriko のアクターと一緒に橋渡しが消えた形になる。
fn wire_bridge_slot(wiring: &mut RuntimeWiring) -> SwapSlot {
    let bridge = SwapSlot::default();
    wiring.swap_slot = Arc::downgrade(&bridge);
    bridge
}

/// 頼んだ段で seriko（表示の橋渡し）が合図を出す前に倒れたら、荷物と返信の送り手は橋渡しと一緒に
/// 消え、`error!(skin_switch_failed, stage=attach)` 1 件で印を消す（記憶・通知 0）。結線状態が
/// 荷物を生かし続けると印が残り、以後の切替がずっと断られる。
#[test]
fn bridge_gone_while_committed_fails_attach_and_clears_the_marker() {
    let mut got = Vec::new();
    let mut want = Vec::new();
    for kind in [SkinKind::Shell, SkinKind::Balloon] {
        let mut rig = rig(kind, true);
        let bridge = wire_bridge_slot(&mut rig.wiring);
        let replies = rig
            .replies
            .iter_mut()
            .map(|(scope, tx)| (*scope, tx.take().unwrap()))
            .collect();
        *bridge.lock().unwrap() = Some(SwapPayload {
            epoch: 7,
            targets: Vec::new(),
            replies,
        });
        drop(bridge);
        let events = frame(&mut rig);
        let seen = (records(&events), stage(&rig.world), raised(&rig));
        got.push((kind, seen, memory(rig)));
        want.push((
            kind,
            (
                vec![rec("skin_switch_failed", Level::ERROR, Some("attach"))],
                None,
                Vec::new(),
            ),
            old_memory(),
        ));
    }
    assert_eq!(
        got, want,
        "(種別, (skin_*／last_* の記録, 印, kanade への便り), 記憶)"
    );
}

/// 返信が一部しか届かないフレームは待ち続ける（記録・便り 0）。残りが届いたフレームで後始末する。
#[test]
fn partial_replies_keep_waiting_until_all_arrive() {
    let mut rig = rig(SkinKind::Balloon, true);
    answer(&mut rig, 0, Ok(()));
    let first = frame(&mut rig);
    let first_seen = (records(&first), stage(&rig.world), raised(&rig).len());
    answer(&mut rig, 1, Ok(()));
    let second = frame(&mut rig);
    let second_seen = (
        count(&second, "skin_switch_done", Level::INFO),
        stage(&rig.world),
        raised(&rig).len(),
    );
    assert_eq!(
        (first_seen, second_seen),
        ((Vec::new(), Some("committed"), 0), (1, None, 1)),
        "((記録, 印, 便り), (完了の記録, 印, 便り))"
    );
}

// ---------------------------------------------------------------- 後始末

/// シェル: `OnShellChanged`（Ref0＝新しいシェルの名前・Ref1＝ゴーストの名前・Ref2＝新しいシェルの
/// 絶対パス）を GET・返信なしで 1 件、`LastShell` だけを書き（`LastBalloon` は不変）、重なりの基底を
/// 新しいシェルの `seriko.zorder` へ置き直し、`info!(skin_switch_done)` 1 件で印を消す。今の
/// バルーンは触らない。
#[test]
fn shell_success_raises_on_shell_changed_and_records_only_last_shell() {
    let mut rig = rig(SkinKind::Shell, true);
    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    let events = frame(&mut rig);
    let base: Vec<GroupSource> = zorder_ledger(&rig.wiring)
        .groups()
        .iter()
        .map(|g| g.source)
        .collect();
    let balloon = areka_session::ghost_seats_test_support::current_for_test(&rig.world)
        .expect("席の決め")
        .balloon
        .clone();
    let seen = (
        raised(&rig),
        count(&events, "skin_switch_done", Level::INFO),
        count(&events, "last_shell_recorded", Level::INFO),
        count(&events, "skin_switch_failed", Level::ERROR),
        stage(&rig.world),
        base,
        balloon,
    );
    assert_eq!(
        (seen, memory(rig)),
        (
            (
                vec![(
                    "OnShellChanged".to_owned(),
                    vec!["夏服".to_owned(), "A".to_owned(), abs(&shell_target().dir)],
                    true,
                    true,
                )],
                1,
                1,
                0,
                None,
                vec![GroupSource::Descript],
                boot_context().startup.balloon,
            ),
            vec![
                entry(PersistKey::LastBalloon, "old-balloon"),
                entry(PersistKey::LastShell, "summer"),
            ],
        ),
        "((便り, 完了, LastShell の記録, 失敗, 印, 重なりの基底, 今のバルーン), 記憶)"
    );
}

/// バルーン: `OnBalloonChange`（Ref0＝名前・Ref1＝絶対パス）を GET・返信なしで 1 件、`LastBalloon`
/// だけを書き（argv で起きたプロセスでも・`LastShell` は不変）、今のバルーンを記憶の経路の新しい
/// バルーンにし、scope ごとの文字の模型を替えて `info!(skin_switch_done)` 1 件で印を消す。
#[test]
fn balloon_success_raises_on_balloon_change_and_records_only_last_balloon() {
    let mut rig = rig(SkinKind::Balloon, true);
    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    let events = frame(&mut rig);
    let seen = (
        raised(&rig),
        count(&events, "skin_switch_done", Level::INFO),
        count(&events, "last_balloon_recorded", Level::INFO),
        count(&events, "skin_switch_failed", Level::ERROR),
        stage(&rig.world),
        rig.wiring.balloon_model_scopes(),
        areka_session::ghost_seats_test_support::current_for_test(&rig.world)
            .expect("席の決め")
            .balloon
            .clone(),
    );
    assert_eq!(
        (seen, memory(rig)),
        (
            (
                vec![(
                    "OnBalloonChange".to_owned(),
                    vec!["ふわふわ".to_owned(), abs(&balloon_target().dir)],
                    true,
                    true,
                )],
                1,
                1,
                0,
                None,
                vec![0, 1],
                BalloonDecision {
                    route: BalloonRoute::Memory,
                    dir: balloon_target().dir,
                    folder: Some("fluffy".to_owned()),
                },
            ),
            vec![
                entry(PersistKey::LastBalloon, "fluffy"),
                entry(PersistKey::LastShell, "old-shell"),
            ],
        ),
        "((便り, 完了, LastBalloon の記録, 失敗, 印, 文字の模型の scope, 今のバルーン), 記憶)"
    );
}

/// 記憶の書き手が無ければ `warn!(skin_memory_not_recorded)` 1 件で、切替は成功として扱う
/// （通知 1 件・完了 1 件・印を消す）。
#[test]
fn missing_memory_writer_warns_and_still_succeeds() {
    let mut got = Vec::new();
    for kind in [SkinKind::Shell, SkinKind::Balloon] {
        let mut rig = rig(kind, false);
        answer(&mut rig, 0, Ok(()));
        answer(&mut rig, 1, Ok(()));
        let events = frame(&mut rig);
        got.push((
            count(&events, "skin_memory_not_recorded", Level::WARN),
            count(&events, "skin_switch_done", Level::INFO),
            raised(&rig).len(),
            stage(&rig.world),
            memory(rig),
        ));
    }
    assert_eq!(
        got,
        vec![(1, 1, 1, None, old_memory()); 2],
        "(記憶なしの警告, 完了, 便り, 印, 記憶)（シェル・バルーン）"
    );
}

/// `swap_ms` は、返信のそろったフレームの drain の時間（置き換えの適用を含む上限）と後始末の
/// 時間の和。drain の時間を 50 ms と置けば、記録は 50 ms 以上になる。
#[test]
fn swap_ms_includes_the_drain_of_the_completing_frame() {
    let mut got = Vec::new();
    for kind in [SkinKind::Shell, SkinKind::Balloon] {
        let mut rig = rig(kind, false);
        *last_drain_mut(&mut rig.wiring) = Duration::from_millis(50);
        answer(&mut rig, 0, Ok(()));
        answer(&mut rig, 1, Ok(()));
        let events = frame(&mut rig);
        let swap_ms = events_named(&events, "skin_switch_done")
            .first()
            .and_then(|e| e.field("swap_ms"))
            .and_then(|v| v.parse::<f64>().ok());
        got.push((kind, swap_ms.is_some_and(|ms| ms >= 50.0), swap_ms));
    }
    assert!(
        got.iter().all(|g| g.1),
        "(種別, drain の時間を含むか, swap_ms): {got:?}"
    );
}

/// 揃え方は新しいシェルから読み直す: 起動のシェルが下端揃え（bottom）で、新しい
/// シェルが上端揃え（top）なら、後始末の後のキャラ窓は今の窓寸のまま作業領域の上端へ揃う
/// （窓寸が変わらないフレームでも、後段の再スナップを待たずに置き直す）。
#[test]
fn shell_finish_moves_char_windows_to_the_new_alignment() {
    let (world, windows) = reseed_tests::booted_world(96);
    let before = reseed_tests::char_positions(&world, &windows);
    let finish = SwapFinish::Shell {
        natives: Default::default(),
        source: reseed_tests::new_shell(&[("seriko.alignmenttodesktop", "top")]),
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: BTreeMap::new(),
        },
        restored: Vec::new(),
        boxes: ShellBoxAssets::default(),
        cursors: ShellCursorAssets::default(),
        tooltips: Default::default(),
        declared: [0, 1].into(),
        shell_source: None,
    };
    let mut rig = rig_on(world, SkinKind::Shell, false, finish);
    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    frame(&mut rig);
    let after = reseed_tests::char_positions(&rig.world, &windows);
    let tops: Vec<i32> = after.iter().map(|p| p.y).collect();
    let xs = (
        before.iter().map(|p| p.x).collect::<Vec<_>>(),
        after.iter().map(|p| p.x).collect::<Vec<_>>(),
    );
    assert_eq!(
        (tops, xs.0 == xs.1, stage(&rig.world)),
        (vec![0, 0], true, None),
        "(キャラ窓の上端, 横位置は保つか, 印) 起動の位置={before:?}"
    );
}

/// 並べ直しの材料は新しいシェルの descript の値へ替わる:
/// 起動のシェルの値（重なりの宣言なし）が、後始末の後は
/// 新しいシェルの値（`seriko.zorder` は `1,0`）と走っているバルーンの配置の値になる
/// （起動の準備と同じ形）。
#[test]
fn shell_finish_replaces_the_default_placement_basis() {
    let mut rig = rig(SkinKind::Shell, false);
    let SwapFinish::Shell {
        source, balloon, ..
    } = shell_finish()
    else {
        unreachable!("shell_finish はシェルの後始末")
    };
    let old = DefaultPlacementBasis {
        shiori_kv: Default::default(),
        source: DescriptSource {
            shell_kv: BTreeMap::new(),
            ..source.clone()
        },
        balloon: balloon.clone(),
    };
    rig.world.put_first_seat_state(old.clone());
    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    frame(&mut rig);
    let new = DefaultPlacementBasis {
        source,
        balloon,
        shiori_kv: Default::default(),
    };
    assert_ne!(new, old, "前提: 新旧の材料は違う");
    assert_eq!(
        rig.world.first_seat_state::<DefaultPlacementBasis>(),
        Some(&new),
        "材料は新しいシェルの値"
    );
}

/// 切り替えの後始末は材料の SHIORI の写像を残し、SHIORI の値のためには窓を動かさない。
#[test]
fn shell_finish_keeps_the_shiori_layer_and_does_not_move_windows() {
    let (world, windows) = reseed_tests::booted_world(96);
    let SwapFinish::Shell {
        source, balloon, ..
    } = shell_finish()
    else {
        unreachable!("shell_finish はシェルの後始末")
    };
    let shiori_kv: BTreeMap<String, String> =
        [("sakura.defaultx".to_owned(), "1000".to_owned())].into();
    let mut rig = rig_on(world, SkinKind::Shell, false, shell_finish());
    rig.world.put_first_seat_state(DefaultPlacementBasis {
        source: source.clone(),
        balloon: balloon.clone(),
        shiori_kv: shiori_kv.clone(),
    });
    let before = reseed_tests::char_positions(&rig.world, &windows);
    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    frame(&mut rig);
    assert_eq!(
        rig.world
            .first_seat_state::<DefaultPlacementBasis>()
            .map(|b| &b.shiori_kv),
        Some(&shiori_kv),
        "SHIORI の写像は残る"
    );
    assert_eq!(
        reseed_tests::char_positions(&rig.world, &windows),
        before,
        "窓は解き直されない"
    );
}

/// シェルの切り替えは descript の組だけを新しいシェルの `seriko.sticky-window` へ取り替え、台本の組は
/// 保つ。起動の descript の組 `{0,1}` は、値の無い
/// シェルへ替えると消える。台本の組 `{0,1}` は残り、新しいシェルの重なる組 `0,1` は作られずに記録される。
#[test]
fn shell_finish_replaces_only_the_descript_sticky_group() {
    let finish = |sticky: Option<&str>| SwapFinish::Shell {
        natives: Default::default(),
        source: reseed_tests::new_shell(
            &sticky
                .map(|v| vec![("seriko.sticky-window", v)])
                .unwrap_or_default(),
        ),
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: BTreeMap::new(),
        },
        restored: Vec::new(),
        boxes: ShellBoxAssets::default(),
        cursors: ShellCursorAssets::default(),
        tooltips: Default::default(),
        declared: [0, 1].into(),
        shell_source: None,
    };
    let run = |setup: &dyn Fn(&mut World), sticky: Option<&str>| {
        let (mut world, _windows) = reseed_tests::booted_world(96);
        setup(&mut world);
        let mut rig = rig_on(world, SkinKind::Shell, false, finish(sticky));
        answer(&mut rig, 0, Ok(()));
        answer(&mut rig, 1, Ok(()));
        let events = frame(&mut rig);
        let groups = rig
            .world
            .first_seat_state::<StickyGroupLedger>()
            .unwrap()
            .groups()
            .to_vec();
        (groups, events)
    };

    let (groups, events) = run(
        &|w| seed_sticky_descript(w, GhostSeatId::FIRST, Some("0,1")),
        None,
    );
    assert_eq!(
        groups,
        Vec::new(),
        "descript の組は新しいシェルの値（無し）へ"
    );
    assert_eq!(
        count(&events, "sticky_groups", Level::INFO),
        1,
        "{events:?}"
    );

    let script = |w: &mut World| {
        seed_sticky_descript(w, GhostSeatId::FIRST, None);
        assert!(apply_set_sticky(
            w,
            GhostSeatId::FIRST,
            &["0".to_owned(), "1".to_owned()]
        ));
    };
    let (groups, events) = run(&script, Some("0,1"));
    assert_eq!(
        groups,
        vec![StickyGroup {
            members: [0, 1].into(),
            source: StickySource::Script,
        }],
        "台本の組は残り、重なる descript の組は作られない"
    );
    assert_eq!(
        count(&events, "sticky_group_rejected", Level::WARN),
        1,
        "{events:?}"
    );
}

/// お座りの当て直しは新しいシェルの組で組の子かを見る: 前のシェルだけで子だった窓は座り、
/// 新しいシェルで子になる窓は座らない。
#[test]
fn shell_finish_seats_descript_osuwari_by_the_new_sticky_groups() {
    use areka_placement::follow::{MonitorDpiEntry, MonitorDpiTable, OsuwariSeat};
    use areka_placement::resolver::RectPx;
    let run = |old: Option<&str>, new: &[(&str, &str)]| {
        let (mut world, windows) = reseed_tests::booted_world(96);
        let bounds = RectPx {
            left: 0,
            top: 0,
            right: 3840,
            bottom: 2160,
        };
        let entry = MonitorDpiEntry {
            bounds,
            dpi: 96,
            handle: 1,
            is_primary: true,
        };
        world.insert_resource(MonitorDpiTable {
            entries: vec![entry],
        });
        seed_sticky_descript(&mut world, GhostSeatId::FIRST, old);
        let mut extra = vec![("kero.seriko.alignmenttodesktop", "osuwari")];
        extra.extend_from_slice(new);
        let mut finish = shell_finish();
        if let SwapFinish::Shell { source, .. } = &mut finish {
            *source = reseed_tests::new_shell(&extra);
        }
        let mut rig = rig_on(world, SkinKind::Shell, false, finish);
        answer(&mut rig, 0, Ok(()));
        answer(&mut rig, 1, Ok(()));
        frame(&mut rig);
        let c1 = windows.char_window(1).unwrap();
        rig.world
            .get::<OsuwariSeat>(c1)
            .map(|s| s.last_placed.is_some())
    };

    assert_eq!(
        run(Some("0,1"), &[]),
        Some(true),
        "前のシェルの組の子は座る"
    );
    assert_eq!(
        run(None, &[("seriko.sticky-window", "0,1")]),
        Some(false),
        "新しいシェルの組の子は座らない"
    );
}

/// シェルの切り替えは動かせない指定の descript の段だけを新しいシェルの値へ取り替え、台本の lock は
/// 保つ。起動の descript の段 `{0}` は新しいシェルの
/// `kero.balloon.dontmove,1` の `{1}` へ替わり、スコープ 1 の台本の lock は残る。
#[test]
fn shell_finish_replaces_only_the_descript_balloon_lock() {
    use areka_placement::balloon_lock::{
        BalloonLockLedger, HoldReason, apply_script_balloon_lock, hold_reason, seed_balloon_lock,
    };

    let (mut world, _windows) = reseed_tests::booted_world(96);
    seed_balloon_lock(&mut world, GhostSeatId::FIRST, &[0].into());
    apply_script_balloon_lock(&mut world, GhostSeatId::FIRST, 1, true);
    let finish = SwapFinish::Shell {
        natives: Default::default(),
        source: reseed_tests::new_shell(&[("kero.balloon.dontmove", "1")]),
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: BTreeMap::new(),
        },
        restored: Vec::new(),
        boxes: ShellBoxAssets::default(),
        cursors: ShellCursorAssets::default(),
        tooltips: Default::default(),
        declared: [0, 1].into(),
        shell_source: None,
    };
    let mut rig = rig_on(world, SkinKind::Shell, false, finish);
    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    frame(&mut rig);

    let ledger = rig.world.first_seat_state::<BalloonLockLedger>().unwrap();
    assert_eq!(
        (hold_reason(ledger, 0), hold_reason(ledger, 1)),
        (
            None,
            Some(HoldReason {
                descript: true,
                script: true
            })
        ),
        "(スコープ 0, スコープ 1)"
    );
}

/// バルーンの切替の後、普通のバルーンの警告の名前の欄は新しいバルーンのフォルダ名になる。
/// 前のバルーンの名前（ここでは `kaku`）が残らない。
#[test]
fn balloon_switch_renames_the_balloon_warning_field() {
    let mut rig = rig(SkinKind::Balloon, false);
    rig.wiring
        .runtime()
        .borrow_mut()
        .set_balloon_label(&ActorKey::from("0"), "kaku".to_owned());
    answer(&mut rig, 0, Ok(()));
    answer(&mut rig, 1, Ok(()));
    frame(&mut rig);

    // 範囲外の `origin.x` を持つ定義で登録し直して警告を出させる（再追従と同じ口）。
    let coarse = areka_parsers::balloon::parse_str("origin.x,9999\r\n", None);
    let slot = rig.world.spawn_empty().id();
    let (_, events) = capture(|| {
        rig.wiring.runtime().borrow_mut().register_actor(
            ActorKey::from("0"),
            TextSlotBinding::new(slot, slot, 1.0, (200, 100), (200, 100)),
            ResolvedBalloonText::resolve(&coarse, (200, 100)),
        );
    });
    let names: Vec<Option<&str>> = events
        .iter()
        .filter(|e| e.level == Level::WARN)
        .map(|e| e.field_str("balloon"))
        .collect();
    assert_eq!(
        names,
        vec![Some("fluffy")],
        "警告の名前の欄は新しいバルーンのフォルダ名（前の名前 kaku が残らない）"
    );
}

/// 切り替えの分け方は、スコープごとの面の事実と名前の値を後始末の組へ運ぶ。
#[test]
fn balloon_split_carries_each_scope_props_into_the_finish() {
    let areka_runtime::switch_assets::SwapBuilt::Balloon {
        mut assets,
        natives,
    } = super::tests::balloon_built()
    else {
        unreachable!("balloon_built はバルーンの資産")
    };
    let names = Arc::new(areka_runtime::balloon_props::BalloonNames {
        name: "海辺".to_owned(),
        ..Default::default()
    });
    for b in &mut assets.balloons {
        b.props.facts.image_count = b.scope + 7;
        b.props.names = Arc::clone(&names);
    }
    let built = areka_runtime::switch_assets::SwapBuilt::Balloon { assets, natives };
    let (_, _, finish) = super::split(built, 1, dola::time::testing::at_ms(1_000));
    let SwapFinish::Balloon { scopes, .. } = finish else {
        unreachable!("バルーンの後始末")
    };
    let got: Vec<_> = scopes
        .iter()
        .map(|(scope, _, _, props)| (*scope, props.facts.image_count, props.names.name.as_str()))
        .collect();
    assert_eq!(got, vec![(0, 7, "海辺"), (1, 8, "海辺")]);
}

#[path = "switch_finish_box_tests.rs"]
mod box_tests;
#[path = "switch_cursor_tests.rs"]
mod cursor_tests;
#[path = "switch_finish_face_tests.rs"]
mod face_tests;
#[path = "switch_finish_props_tests.rs"]
mod props_tests;
#[path = "switch_reload_tests.rs"]
mod reload_tests;
#[path = "switch_stay_on_top_tests.rs"]
mod stay_on_top_tests;
