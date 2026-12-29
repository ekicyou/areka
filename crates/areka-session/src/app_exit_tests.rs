//! `app_exit` の決定論テスト。

use super::*;
use areka_interface::exit::{fault_of, write_failure_of};
use areka_kanade::KanadeStopCause;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest;
use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::seat_windows::SeatWindowsForTest as _;

/// 全窓破棄の標的は `With<GhostWindowMarker>`: ゴースト窓だけを despawn し、
/// 無印の窓（`Window` だけを持つ entity）と無関係 entity は残す。
#[test]
fn despawn_app_windows_hits_ghost_windows_only() {
    let mut world = World::new();
    let ghost = world
        .spawn(GhostWindowMarker {
            seat: areka_placement::seat::GhostSeatId::FIRST,
        })
        .id();
    let ghost2 = world
        .spawn(GhostWindowMarker {
            seat: areka_placement::seat::GhostSeatId::FIRST,
        })
        .id();
    let plain_window = world.spawn(wintf::ecs::Window::default()).id();
    let other = world.spawn_empty().id();

    let count = despawn_app_windows(&mut world);

    assert_eq!(count, 2, "ゴースト窓の 2 entity を despawn すべき");
    assert!(world.get_entity(ghost).is_err());
    assert!(world.get_entity(ghost2).is_err());
    assert!(
        world.get_entity(plain_window).is_ok(),
        "印の無い窓は標的にしない"
    );
    assert!(world.get_entity(other).is_ok());
}

/// 標的なしの World では 0 を返し何も壊さない（冪等・no-op 安全）。
#[test]
fn despawn_app_windows_empty_world_is_noop() {
    let mut world = World::new();
    let other = world.spawn_empty().id();
    assert_eq!(despawn_app_windows(&mut world), 0);
    assert!(world.get_entity(other).is_ok());
}

/// **despawn の呼出点そのもの**: 標的の一部が**ループ実行中に**
/// 破棄済みへ変わっても、`World::despawn` の `Could not despawn entity`（`bevy_ecs::world`
/// の `warn!`）を 1 件も出さず、正常終了系（`debug!`）として打ち切って**残りの標的を
/// 処理し切る**。
///
/// # 探針の作り方（不動点にしないために）
///
/// 「先に despawn しておく」では本条件は作れない——query は生存 entity しか返さないため
/// 標的リストにそもそも載らず、打ち切り経路へ入らない（＝不動点の檻になる）。標的が
/// **ループ中に**破棄済みへ変わる機構は bevy では連鎖 despawn ただ 1 つ（`Children` は
/// `LINKED_SPAWN` の関係対象＝親の despawn が子孫へ再帰する）ゆえ、標的同士を親子で
/// 吊るす。
///
/// ただし**2 段（親・子）では不動点になる**——`add_children` は先に子へ `ChildOf` を
/// 挿してから親へ `Children` を挿すので、子の archetype が先に生まれ、query は子を先に
/// 返す（子を先に消してから親を消す＝連鎖を踏まない）。そこで **root → mid → leaf の
/// 3 段**にする: archetype 生成順は `{marker,ChildOf}`（leaf）→ `{marker,Children}`
/// （root）→ `{marker,ChildOf,Children}`（mid）となり、処理順が **leaf → root → mid**
/// ＝ root の despawn が mid を連鎖破棄した**後**に mid が処理される。この順序前提は
/// テスト内で明示的に自己検査する（bevy 側の順序が変われば檻は緑のまま空虚化せず、
/// 前提 assert が赤くなって気づける）。
///
/// 本番ツリーの窓 entity 同士に現在この連鎖は**無い**（`spawn_ghost_windows` はキャラ窓・
/// バルーン窓を top-level で spawn し、リポジトリ内にカスタム関係型も無い）。それでも
/// 呼出点に存在確認が無いこと自体が構造的な穴であり、本檻はその穴を塞いだことを固定する——
/// 将来の到達に対する保険という位置づけである。
///
/// # 「警告ゼロ」を tracing 捕捉だけで主張してはならない（本檻の対照アームの理由）
///
/// `bevy_ecs` は **`log` クレート**の `warn!` を使う（`World::despawn` は
/// 失敗時に `warn!("{error}")`＋`false`）。本番プロセスでこの行が
/// `WARN bevy_ecs::world: Could not despawn entity` として見えるのは
/// `tracing_subscriber` が `log`→`tracing` ブリッジを張るからであって、
/// テストの捕捉ハーネス（[`capture`]＝素の thread-local dispatcher）には
/// **原理的に 1 件も届かない**。ゆえに「捕捉イベントに warn が無い」は bevy の警告に
/// 関しては**恒真**であり、それだけを根拠にすると檻が空虚化する。
///
/// そこで**対照アーム**を置く: 同じ探針 World で存在確認**無し**のループを走らせ、
/// `World::despawn` が `mid` に対して `false` を返すことを実測する。上記の実装から
/// `false` は「`Could not despawn entity` の警告を 1 件出した」と**同値**であり、
/// これが本檻の非空虚性の証明である。捕捉側の `warn` ゼロ主張は areka 自身の出力
/// （`enqueue`/`Arrangement` 等）に対してのみ意味を持つ。
#[test]
fn despawn_app_windows_skips_cascade_despawned_target_without_warning() {
    use log_capture_kit::{capture, expect_one};

    /// 探針 World: `root → mid → leaf` の連鎖 ＋ 連鎖に無関係な後続標的 `later`。
    /// 戻り値は `(world, root, mid, leaf, later)`。
    fn probe() -> (World, Entity, Entity, Entity, Entity) {
        let mut world = World::new();
        let root = world
            .spawn(GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            })
            .id();
        let mid = world
            .spawn(GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            })
            .id();
        let leaf = world
            .spawn(GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            })
            .id();
        world.entity_mut(root).add_children(&[mid]);
        world.entity_mut(mid).add_children(&[leaf]);
        // `later` は連鎖 3 体より後に生まれる archetype（キャラ窓の印を併せ持つゴースト窓）に置き、
        // 処理順で `mid` より後になるようにする（素の `GhostWindowMarker` だと最初の archetype
        // に入り先頭で処理され、「打ち切りは後続を止めない」の主張が空虚になる）。
        let later = world
            .spawn((
                GhostWindowMarker {
                    seat: areka_placement::seat::GhostSeatId::FIRST,
                },
                CharWindowMarker { scope: 0 },
            ))
            .id();
        (world, root, mid, leaf, later)
    }

    /// 本体と**同一の query**で標的を集める（順序前提と対照アームの両方が本体と
    /// 同じ列を見ていることを構造で保証する）。
    fn targets_of(world: &mut World) -> Vec<Entity> {
        world
            .query_filtered::<Entity, With<GhostWindowMarker>>()
            .iter(world)
            .collect()
    }

    // ── 対照アーム（非空虚性の証明）: 存在確認**無し**のループは無効 entity を叩く ──
    let (mut world, root, mid, leaf, later) = probe();
    let order = targets_of(&mut world);
    let at = |e: Entity| {
        order
            .iter()
            .position(|x| *x == e)
            .expect("標的として拾われている")
    };
    // 前提（探針が不動点でないことの自己検査）: 連鎖の親 `root` が子孫 `mid` より
    // **先に**処理され、`later` が `mid` より**後**であること。前者が崩れると連鎖破棄を
    // 踏まず、後者が崩れると「打ち切りは後続を止めない」の主張が空虚になる。
    assert!(
        at(root) < at(mid) && at(mid) < at(later),
        "探針前提: 処理順は root → mid → later を満たさねばならない（order={order:?}\
         ・root={root:?} mid={mid:?} leaf={leaf:?} later={later:?}）"
    );
    let failed: Vec<Entity> = order
        .iter()
        .filter(|e| !world.despawn(**e))
        .copied()
        .collect();
    assert_eq!(
        failed,
        vec![mid],
        "対照アーム: 存在確認が無ければ `mid` へ無効 despawn が飛ぶ\
         （＝`Could not despawn entity` の警告 1 件）。ここが空なら本檻は恒真の空虚檻である"
    );

    // ── 本体アーム: 同じ探針で、警告を出さず debug 1 行で打ち切り後続も処理し切る ──
    let (mut world, root, mid, leaf, later) = probe();
    let (count, events) = capture(|| despawn_app_windows(&mut world));

    assert_eq!(
        count, 4,
        "標的として拾った 4 体を報告する（掃除後は 4 体とも消える）"
    );
    assert!(world.get_entity(root).is_err());
    assert!(
        world.get_entity(mid).is_err(),
        "探針前提: root の despawn が mid へ連鎖している"
    );
    assert!(world.get_entity(leaf).is_err());
    assert!(
        world.get_entity(later).is_err(),
        "打ち切りは後続の標的を止めない"
    );
    // `tracing::Level` の Ord は ERROR < WARN < INFO < DEBUG < TRACE ゆえ
    // 「INFO より verbose」＝ debug/trace のみ、が静穏性の表現。
    // ここが見ているのは areka 自身の出力である（bevy の `log` 経由 warn は対照アーム担当）。
    assert!(
        events.iter().all(|e| e.level > tracing::Level::INFO),
        "破棄済み標的に対して警告以上のログが出ている: {events:?}"
    );
    let skipped = expect_one(&events, DESPAWNED_SKIP_TAG);
    assert_eq!(
        skipped.level,
        tracing::Level::DEBUG,
        "破棄済みの打ち切りは debug 水準（正常終了系）"
    );
    assert!(
        skipped.message().contains("[quit_app]"),
        "打ち切り行が自分の相を名乗っていない: {:?}",
        skipped.message()
    );
}

/// **OS の閉鎖要求（ゴースト窓）**: 送り口付きの World でスコープ 1 の
/// キャラ窓へ受け手を呼ぶと、メニューの「終了」と同じ `CloseReason::User { scope: 1 }` の
/// 終了要求が kanade へちょうど 1 件届き、窓は消えない（閉じるのは終了の握手の完了後）。
/// 対照アーム: 送り口の無い World（kanade 未結線の起動）では窓を閉じて終了を指示する。
///
/// 当たり判定は受け手が読まないので代役で足りる。
#[test]
fn ghost_os_close_sends_close_request_with_the_window_scope() {
    use areka_input::{MouseWiring, RegionSource};
    use areka_kanade::{CloseReason, KanadeMsg};
    use areka_placement::spawn::CharWindowMarker;
    use areka_runtime::hit_region::HitRegion;
    use std::sync::mpsc;

    fn no_hit(scope: u32, _x: i64, _y: i64) -> HitRegion {
        HitRegion {
            scope,
            region: None,
            surface_point: (0, 0),
        }
    }

    let (tx, rx) = mpsc::channel::<KanadeMsg>();
    let mut world = World::new();
    world.put_first_seat_map(MouseWiring::new(tx, RegionSource::Mock(no_hit)));
    world.insert_non_send(AppExit::new());
    let window = world
        .spawn((
            GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
            CharWindowMarker { scope: 1 },
        ))
        .id();

    on_ghost_os_close(&mut world, window);

    match rx.try_recv().expect("終了要求が 1 件届く") {
        KanadeMsg::CloseRequest {
            reason: CloseReason::User { scope },
        } => assert_eq!(scope, 1, "窓のスコープがそのまま載る"),
        _ => panic!("CloseRequest{{User}} を期待"),
    }
    assert!(rx.try_recv().is_err(), "終了要求はちょうど 1 件");
    assert!(
        world.get_entity(window).is_ok(),
        "窓は消さない（閉じるのは終了の握手の完了後）"
    );

    assert!(
        !world.non_send::<AppExit>().is_requested(),
        "結線済みでは受け手は終了を指示しない（指示は終了系列の完了後）"
    );

    // 対照アーム: 送り口の無い World（kanade 未結線の起動）では、別れの台詞を
    // 流す相手がいないので全窓を閉じて終了を指示する——標準の道具で閉じられるアプリのまま。
    let mut bare = World::new();
    bare.insert_non_send(AppExit::new());
    let window = bare
        .spawn((
            GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
            CharWindowMarker { scope: 1 },
        ))
        .id();
    on_ghost_os_close(&mut bare, window);
    assert!(bare.get_entity(window).is_err(), "未結線では窓を閉じる");
    assert!(
        bare.non_send::<AppExit>().is_requested(),
        "未結線では終了を指示する"
    );
}

fn connect_failed() -> areka_kanade::ShioriFault {
    areka_kanade::ShioriFault {
        kind: areka_kanade::ShioriFaultKind::ConnectFailed,
        reason: "helper に接続できない".to_string(),
    }
}

/// **判定の表**: 失敗の中身を返すのは「kanade の停止で原因が
/// Fault」と「既定ゴーストへ戻せなかった」の
/// 2 行だけ。他の停止原因 4 値・強制退避・smoke の自動終了・OS の閉鎖要求・OS のセッションの
/// 終了の 8 行は何も返さない（告知なし・終了コード 0）。
#[test]
fn fault_of_returns_the_fault_only_for_fault_origins() {
    let fault = connect_failed();
    let rows: [(ExitOrigin, Option<&areka_kanade::ShioriFault>); 10] = [
        (ExitOrigin::KanadeStopped(KanadeStopCause::Quit), None),
        (ExitOrigin::KanadeStopped(KanadeStopCause::Forced), None),
        (
            ExitOrigin::KanadeStopped(KanadeStopCause::CloseSilent),
            None,
        ),
        (
            ExitOrigin::KanadeStopped(KanadeStopCause::DeadlineExceeded),
            None,
        ),
        (
            ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault.clone())),
            Some(&fault),
        ),
        (ExitOrigin::Escape, None),
        (ExitOrigin::Smoke, None),
        (ExitOrigin::OsClose, None),
        (ExitOrigin::GhostFallbackFailed(fault.clone()), Some(&fault)),
        (ExitOrigin::SessionEnd, None),
    ];
    for (origin, expected) in &rows {
        assert_eq!(fault_of(origin), *expected, "出所 {origin:?} の判定");
    }
}

fn memory_write_failed() -> areka_sylphya::PersistFailure {
    areka_sylphya::PersistFailure {
        scope: areka_sylphya::PersistScope::App,
        dir: None,
        keys: vec![areka_sylphya::PersistKey::LastRunning],
        cause: areka_sylphya::PersistFailureCause::NoRoot,
    }
}

/// **記憶の書き込みの失敗**: 記憶を書けなかった出所は SHIORI の告知を選ばず
/// （`fault_of` は `None`）、`write_failure_of` だけが中身を返す。他の 10 行は `None`。
#[test]
fn write_failure_of_returns_the_failure_only_for_memory_write_failed() {
    let failure = memory_write_failed();
    let origin = ExitOrigin::MemoryWriteFailed(failure.clone());
    assert_eq!(write_failure_of(&origin), Some(&failure));
    assert_eq!(fault_of(&origin), None);
    let fault = connect_failed();
    let others = [
        ExitOrigin::KanadeStopped(KanadeStopCause::Quit),
        ExitOrigin::KanadeStopped(KanadeStopCause::Forced),
        ExitOrigin::KanadeStopped(KanadeStopCause::CloseSilent),
        ExitOrigin::KanadeStopped(KanadeStopCause::DeadlineExceeded),
        ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault.clone())),
        ExitOrigin::Escape,
        ExitOrigin::Smoke,
        ExitOrigin::OsClose,
        ExitOrigin::GhostFallbackFailed(fault),
        ExitOrigin::SessionEnd,
    ];
    for origin in &others {
        assert_eq!(write_failure_of(origin), None, "出所 {origin:?} の判定");
    }
}

/// **最初が勝つ**: `quit_app` を 2 度呼んでも `FirstExit` は
/// 最初の出所のまま。2 度目は debug の `app_exit_again` がちょうど 1 件で、上書きはしない。
/// 最初の `app_exit` の出所には失敗の種類と理由が載る。
/// 対照アーム: 受け口（`AppExit`）の無い World でも最初の出所は残す。
#[test]
fn quit_app_keeps_the_first_origin_and_logs_the_second_as_again() {
    use log_capture_kit::capture;

    let first = ExitOrigin::KanadeStopped(KanadeStopCause::Fault(connect_failed()));
    let mut world = World::new();
    world.insert_non_send(AppExit::new());

    let (_, events) = capture(|| {
        quit_app(&mut world, first.clone());
        quit_app(&mut world, ExitOrigin::Escape);
    });

    assert_eq!(
        world.resource::<FirstExit>().0,
        first,
        "2 度目の出所で上書きしない"
    );
    let events_named = crate::boot_resolve::boot_resolve_tests::events_named;
    let again = events_named(&events, "app_exit_again");
    assert_eq!(again.len(), 1, "app_exit_again はちょうど 1 件: {events:?}");
    assert_eq!(again[0].level, tracing::Level::DEBUG);
    assert!(
        again[0]
            .field("origin")
            .is_some_and(|o| o.contains("Escape")),
        "app_exit_again は 2 度目の出所を名乗る: {:?}",
        again[0]
    );
    let exit = *events_named(&events, "app_exit")
        .first()
        .expect("app_exit の記録");
    let origin = exit.field("origin").expect("origin 欄");
    assert!(
        origin.contains("ConnectFailed") && origin.contains("helper に接続できない"),
        "app_exit の出所に種類と理由が載る: {origin}"
    );

    let mut bare = World::new();
    quit_app(&mut bare, ExitOrigin::Smoke);
    assert_eq!(
        bare.resource::<FirstExit>().0,
        ExitOrigin::Smoke,
        "受け口の有無に依らず最初の出所を残す"
    );
}

/// **起こし直しは終了を指示しない**: 起こし直しのために全窓を閉じても終了は指示しない。
///
/// ゴースト窓 3 枚＋印の無い entity 1 つ＋受け口（`AppExit`）の World で
/// `close_windows_for_restart` を呼び、⑴ ゴースト窓 0 枚 ⑵ 印の無い entity は残る
/// ⑶ 終了の指示は立っていない ⑷ 閉じた枚数 3 ⑸ 記録は `windows_closed_for_restart`（info）で
/// `app_exit` は出ない、を集めてから 1 回で判定する（面ごとに止めると赤が 1 面しか見えない）。
#[test]
fn close_windows_for_restart_closes_all_windows_without_requesting_exit() {
    use log_capture_kit::capture;

    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    for _ in 0..3 {
        world.spawn(GhostWindowMarker {
            seat: areka_placement::seat::GhostSeatId::FIRST,
        });
    }
    let other = world.spawn_empty().id();

    let (closed, events) = capture(|| {
        close_windows_for_restart(&mut world, areka_placement::seat::GhostSeatId::FIRST).closed()
    });

    let windows_left = world
        .query_filtered::<Entity, With<GhostWindowMarker>>()
        .iter(&world)
        .count();
    let restart_logged_at_info =
        crate::session_end::test_support::levels_of(&events, "windows_closed_for_restart")
            == [tracing::Level::INFO];
    let app_exit_logged =
        crate::boot_resolve::boot_resolve_tests::count_event(&events, "app_exit") > 0;
    assert_eq!(
        (
            windows_left,
            world.get_entity(other).is_ok(),
            world.non_send::<AppExit>().is_requested(),
            closed,
            restart_logged_at_info,
            app_exit_logged,
        ),
        (0, true, false, 3, true, false),
        "(残った窓, 印の無い entity が残る, 終了の指示, 閉じた枚数, 起こし直しの info, app_exit の記録): {events:?}"
    );
}

/// スコープ 0 の配置（キャラ窓とバルーン窓を 1 枚ずつ生やす値）。
pub(super) fn scope0_placement() -> areka_placement::resolver::ScopePlacement {
    use areka_placement::follow::OffsetBase;
    use areka_placement::resolver::{Anchor, PointPx, ScopePlacement, SizePx};

    ScopePlacement {
        scope: 0,
        char_pos: PointPx { x: 100, y: 100 },
        char_size: SizePx { w: 200, h: 300 },
        balloon_pos: PointPx { x: 320, y: 100 },
        balloon_size: SizePx { w: 180, h: 120 },
        balloon_offset: PointPx { x: 220, y: 0 },
        balloon_offset_base: OffsetBase::unpinned(PointPx { x: 220, y: 0 }),
        balloon_limit: false,
        anchor: Anchor::Bottom,
        balloon_keyword_base: None,
    }
}

/// 起こし直しのために全窓を閉じたら、
/// 窓の束（`GhostWindows` 資源）も外す（消した窓の `Entity` を装着の相のゲートに見せない）。
/// 終了の指示は出さない。
///
/// 窓は本番と同じ `spawn_ghost_windows` で生やす（窓の印と `GhostWindows` 資源が揃う）。
/// 前提として閉じる前に資源が在ることを確かめる（無い World では判定が空になる）。
#[test]
fn close_windows_for_restart_removes_ghost_windows_resource() {
    use areka_placement::source::GhostTitles;

    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    areka_placement::test_support::spawn_first_seat_windows(
        &mut world,
        &[scope0_placement()],
        &GhostTitles::from_scope_titles([(0, "scope-0".to_string())]),
    );
    assert!(
        world.has_first_seat_windows(),
        "前提: 閉じる前は窓の束が在る"
    );

    let closed =
        close_windows_for_restart(&mut world, areka_placement::seat::GhostSeatId::FIRST).closed();

    let windows_left = world
        .query_filtered::<Entity, With<GhostWindowMarker>>()
        .iter(&world)
        .count();
    assert_eq!(
        (
            closed,
            windows_left,
            world.has_first_seat_windows(),
            world.non_send::<AppExit>().is_requested(),
        ),
        (2, 0, false, false),
        "(閉じた枚数, 残った窓, 窓の束が在る, 終了の指示)"
    );
}

/// 起こし直しのために全窓を閉じたら、窓の組の帳簿と
/// ドラッグの控えも外す（次の一式は起動と同じく descript の組から始まる）。
#[test]
fn close_windows_for_restart_removes_sticky_ledger_and_drag_session() {
    use areka_placement::follow::{CharDragSession, begin_char_drag};
    use areka_placement::source::GhostTitles;

    use areka_placement::sticky_group_ledger::{StickyGroupLedger, seed_sticky_descript};

    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    let windows = areka_placement::test_support::spawn_first_seat_windows(
        &mut world,
        &[scope0_placement()],
        &GhostTitles::from_scope_titles([(0, "scope-0".to_string())]),
    );
    seed_sticky_descript(&mut world, GhostSeatId::FIRST, Some("0,1"));
    begin_char_drag(
        &mut world,
        windows.char_window(0).expect("scope 0 のキャラ窓"),
    );
    assert_eq!(
        (
            world.first_seat_state::<StickyGroupLedger>().is_some(),
            world.contains_resource::<CharDragSession>(),
        ),
        (true, true),
        "前提: 閉じる前は帳簿と控えが在る"
    );

    let _closed = close_windows_for_restart(&mut world, areka_placement::seat::GhostSeatId::FIRST);

    assert_eq!(
        (
            world.first_seat_state::<StickyGroupLedger>().is_some(),
            world.contains_resource::<CharDragSession>(),
        ),
        (false, false),
        "(帳簿が在る, ドラッグの控えが在る)"
    );
}

/// 起こし直しで動かせない指定の帳簿が無くなる: 窓を閉じて起こし直す所が
/// descript の段も台本の lock も外す（次に起きた窓の組は起動で据え直す）。
#[test]
fn close_windows_for_restart_removes_the_balloon_lock_ledger() {
    use areka_placement::balloon_lock::{
        BalloonLockLedger, apply_script_balloon_lock, seed_balloon_lock,
    };

    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    areka_placement::test_support::ensure_first_seat(&mut world);
    seed_balloon_lock(&mut world, GhostSeatId::FIRST, &[0].into());
    apply_script_balloon_lock(&mut world, GhostSeatId::FIRST, 1, true);
    assert!(
        world.first_seat_state::<BalloonLockLedger>().is_some(),
        "前提: 閉じる前は帳簿が在る"
    );

    let _closed = close_windows_for_restart(&mut world, areka_placement::seat::GhostSeatId::FIRST);

    assert!(
        world.first_seat_state::<BalloonLockLedger>().is_none(),
        "起こし直しの後も帳簿が残っている"
    );
}

/// HWND が付いたゴースト窓へ、OS の閉鎖要求の
/// 受け手と並べて OS のセッションの終了の受け手も差す（系は増やさない）。印の無い窓には差さない。
#[test]
fn attach_os_close_request_puts_both_receivers_on_ghost_windows() {
    use bevy_ecs::system::RunSystemOnce;
    use wintf::ecs::window::OnSessionEnd;

    let mut world = World::new();
    let handle = || WindowHandle::from_raw(0x5e55 as *mut _);
    let ghost = world
        .spawn((
            GhostWindowMarker {
                seat: areka_placement::seat::GhostSeatId::FIRST,
            },
            handle(),
        ))
        .id();
    let plain = world.spawn(handle()).id();
    world
        .run_system_once(attach_os_close_request)
        .expect("系を 1 回回せる");

    let receivers = |e: Entity| {
        (
            world.get::<OnCloseRequest>(e).is_some_and(|c| {
                std::ptr::fn_addr_eq(c.0, on_ghost_os_close as fn(&mut World, Entity))
            }),
            world.get::<OnSessionEnd>(e).is_some_and(|c| {
                std::ptr::fn_addr_eq(
                    c.0,
                    crate::session_end::on_os_session_end as fn(&mut World, Entity),
                )
            }),
        )
    };
    assert_eq!(
        (receivers(ghost), receivers(plain)),
        ((true, true), (false, false)),
        "ゴースト窓に 2 つの受け手が差さらない（閉鎖要求・セッションの終了）／印の無い窓に差さった"
    );
}
