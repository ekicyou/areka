use crate::follow::OffsetBase;
use bevy_ecs::prelude::*;
use wintf::ecs::pointer::Phase;
use wintf::ecs::{Point, WindowPos};

use super::test_support::{
    SylphyaRig, drag_end_event_at, dragging_state, fake_handle, plant_minimal_ghost, position_of,
    rect, window_pos_at, window_pos_sized,
};
use super::{Anchored, BalloonFollow, MonitorSnapshot, on_char_drag_end};
use crate::resolver::Anchor;
use crate::resolver::PointPx;
use crate::resolver::SizePx;

// -------------------------------------------------------------------------
// on_balloon_drag_end: バルーン単独ドラッグ確定 offset の永続 write-through
//
// バルーン窓は move_window=true ゆえ wndproc が実窓位置を WindowPos.position へ
// 更新済み——DragEnd 時点の最終確定位置はこの WindowPos.position で読める
// （on_balloon_drag と同源）。on_balloon_drag_end は最終確定位置から
// offset = balloon_pos − char_pos を**再導出**（in-session BalloonFollow.offset は
// 使わない）し、その左上基準値を基準変換せずそのまま
// BalloonOffset entries として Ghost 永続スコープへ即時 write-through する。
// 実 publisher（`SylphyaRig::fake`）で barrier→load_scope し、保存値が
// 最終確定位置由来の persist 値に一致することを固定する。
// -------------------------------------------------------------------------

/// 保存フック: バルーン窓の DragEnd で、最終確定
/// 位置から**再導出**した左上基準の相対 offset が（基準変換なしで）scope の
/// BalloonOffset として Ghost 永続スコープへ write-through される。**in-session の
/// BalloonFollow.offset は SAVE に使わない**（DragEnd 最終確定位置から再導出）——
/// stale な offset を仕込んで弁別する。
#[test]
fn on_balloon_drag_end_persists_balloon_offset_for_scope() {
    use areka_sylphya::{Axis, PersistKey};

    use super::on_balloon_drag_end;
    use crate::spawn::BalloonWindowMarker;

    let rig = SylphyaRig::fake();

    let mut world = World::new();
    // UI スレッド常駐の保存投函口を挿入（persist_entries が引く NonSend リソース）。
    rig.wire(&mut world);

    // char 窓（Bottom・emo2 実寸）と、単独ドラッグで wndproc が最終確定位置へ移した
    // balloon 窓。値はいずれも 96 の倍数を避け、隠れた dpi/96 再スケールの檻とする。
    let char_size = SizePx { w: 434, h: 687 };
    let char_pos = Point { x: 1483, y: 733 };
    let final_balloon_pos = Point { x: 1071, y: 708 }; // wndproc の最終確定位置
    let anchor = Anchor::Bottom;

    // stale な in-session offset（SAVE に誤用したら弁別で落ちる檻の値）。
    let stale_offset = PointPx { x: 999, y: 888 };

    let balloon = world
        .spawn((
            fake_handle(0x2000),
            window_pos_at(final_balloon_pos.x, final_balloon_pos.y),
            BalloonWindowMarker { scope: 1 },
            crate::spawn::GhostWindowMarker {
                seat: crate::seat::GhostSeatId::FIRST,
            },
        ))
        .id();
    let char_w = world
        .spawn((
            fake_handle(0x1000),
            window_pos_sized(char_pos.x, char_pos.y, char_size.w, char_size.h),
            Anchored(anchor),
            BalloonFollow::new(balloon, OffsetBase::unpinned(stale_offset)),
        ))
        .id();

    // 期待 persist 値 = 最終確定位置から再導出した左上基準 offset そのもの
    // （保存基準＝ランタイム基準・アンカー辺基準変換なし）。
    let expected = PointPx {
        x: final_balloon_pos.x - char_pos.x, // 1071−1483 = −412
        y: final_balloon_pos.y - char_pos.y, // 708−733  = −25
    };
    assert_eq!(
        expected,
        PointPx { x: -412, y: -25 },
        "保存値は char 左上基準の生 offset（Bottom でも h/w を引かない）"
    );
    assert_ne!(
        expected, stale_offset,
        "檻の前提: 最終確定 offset は stale な in-session offset と異なる"
    );

    // DragEnd をバルーン窓へ配送（cursor 値は無関係＝最終確定位置は balloon 窓の
    // WindowPos.position を読む・move_window=true）。
    let ev = Phase::Bubble(drag_end_event_at(balloon, (0, 0)));
    assert!(!on_balloon_drag_end(&mut world, balloon, balloon, &ev));

    // キャラ窓は不動・BalloonFollow.offset（in-session 表現）は保存と同じ最終確定位置から
    // 出し直される（保存は stale な in-session offset を使わない）。
    assert_eq!(position_of(&world, char_w), char_pos);
    assert_eq!(
        world.get::<BalloonFollow>(char_w).unwrap().offset(),
        expected,
        "on_balloon_drag_end の後の in-session offset が保存値と違う"
    );

    // 別ハンドルの load_scope で scope1 の BalloonOffset を観測（実 IO 通過＝投函の証明）。
    let loaded = rig.saved();
    assert!(
        loaded.contains(&(
            PersistKey::BalloonOffset {
                scope: 1,
                axis: Axis::X
            },
            expected.x.to_string()
        )),
        "バルーン DragEnd の最終確定 offset X={} が scope1 の BalloonOffset として保存されていない: {loaded:?}",
        expected.x
    );
    assert!(
        loaded.contains(&(
            PersistKey::BalloonOffset {
                scope: 1,
                axis: Axis::Y
            },
            expected.y.to_string()
        )),
        "バルーン DragEnd の最終確定 offset Y={} が scope1 の BalloonOffset として保存されていない: {loaded:?}",
        expected.y
    );

    // 正典終了（アクター join）——テスト後始末（リーク回避・非本質）。
    rig.close();
}

/// 保存→復元 往復値等価の END-TO-END 統合檻。
///
/// 本番の置き場の口＋temp dir に置いた**最小解決可能ゴースト**へ、save 側（DragEnd 観測点
/// →`PersistWiring`→実アクター→記憶のファイル）と restore 側（`load_restored_state`
/// →`apply_restored_placements`）を実ファイルシステム越しに結線し、キャラ位置・バルーン
/// オフセットが値等価で往復すること、および同居する無関係 key（`BootCount`）が save で
/// 破壊されないことを決定論固定する。
///
/// これまでの follow.rs 檻は `MemBackend`（インメモリ）で「投函→load_scope」の
/// 送信端 FIFO を証明したが、本檻は**実 FS 書込＋mount 解決経由の実読出**で往復全体
/// （save→file→resolve→load→merge）を一本の檻に収める。
///
/// 檻の噛み方（往復が壊れたら落ちる）:
/// - char: save 側の bottom 吸着確定位置（1427, 513）が実ファイルへ書かれ、restore 側で
///   同一 work area の `project_restore` が恒等（既に下端一致・x 域内）ゆえ merge 後の
///   `char_pos` が確定位置と値等価に戻る。既定 char_pos(100,100) が漏れれば落ちる。
/// - balloon: DragEnd 最終確定位置から再導出した左上基準 offset(-412,-43) が**基準変換
///   なしで**そのままファイルへ書かれ（保存基準＝ランタイム基準＝char 左上・2026-07-31
///   実機裁定）、restore 側でもそのまま採用され `balloon_pos` が balloon 最終確定位置
///   (1015, 470)へ戻る。
/// - 事前に `persist_put` した無関係 key `BootCount="1"` が、char/balloon の DragEnd
///   save 後も `load_restored_state` に不変で残る（read-modify-write の無関係 key 温存）。
///
/// 座標は 96 の非倍数（1427・1015・470…）で隠れた dpi/96 再スケールの檻を兼ね、既定値
/// （100・0・96 系）と重ならない。
#[test]
fn round_trip_save_restore_value_equivalence_over_real_fs() {
    use areka_sylphya::{Axis, PersistKey, PersistScope};

    use super::super::persist::{apply_restored_placements, load_restored_state};
    use super::on_balloon_drag_end;
    use crate::resolver::ScopePlacement;
    use crate::spawn::{BalloonWindowMarker, CharWindowMarker};

    // --- fixture: 最小解決可能ゴースト（follow_test_support.rs の plant_minimal_ghost）---------
    // 永続ファイルは load_restored_state が読む場所と同一＝profile_areka_root(shiori.dir)。
    // shiori.dir は resolve が root/ghost/master へ解決する（persist_io_wiring_tests.rs の load_restored_state_reads_planted_sylphya_toml が証明）。
    let (_temp, root, profile_root) = plant_minimal_ghost("follow-round-trip-e2e-8-2");

    // --- save 側 sylphya（本番の置き場の口・実 FS 往復）------------------------------
    let rig = SylphyaRig::over_fs(profile_root);

    // 無関係 key を DragEnd save に**先立って**植える（read-modify-write の温存対象）。
    rig.parts.publisher.persist_put(
        PersistScope::Ghost,
        vec![(PersistKey::BootCount, "1".to_string())],
    );

    // --- headless World（char + balloon + PersistWiring）--------------------------
    let char_size = SizePx { w: 434, h: 687 };
    // work area 下端 1200 → bottom 吸着 y = 1200 − 687 = 513（save/restore 双方で同一）。
    let snapshot = MonitorSnapshot {
        work_areas: vec![rect(0, 0, 1920, 1200)],
    };

    let mut world = World::new();
    rig.wire(&mut world);
    world.insert_resource(MonitorSnapshot {
        work_areas: snapshot.work_areas.clone(),
    });

    // balloon 窓（scope1）: 単独ドラッグ確定後の最終位置は後段で明示設定する。
    let balloon = world
        .spawn((
            fake_handle(0x2000),
            window_pos_at(500, 500),
            BalloonWindowMarker { scope: 1 },
            crate::spawn::GhostWindowMarker {
                seat: crate::seat::GhostSeatId::FIRST,
            },
        ))
        .id();
    // char 窓（scope1・Bottom）: DraggingState + cursor から mapped=(1427, 513) が確定。
    let stale_offset = PointPx { x: 999, y: 888 };
    let char_w = world
        .spawn((
            fake_handle(0x1000),
            window_pos_sized(1200, 600, char_size.w, char_size.h),
            Anchored(Anchor::Bottom),
            CharWindowMarker { scope: 1 },
            crate::spawn::GhostWindowMarker {
                seat: crate::seat::GhostSeatId::FIRST,
            },
            BalloonFollow::new(balloon, OffsetBase::unpinned(stale_offset)),
            dragging_state((1250, 500), (1300, 550)),
        ))
        .id();

    // --- char DragEnd（保存）: cursor(1477,313) → raw(1427,263) → Bottom mapped(1427,513) ---
    let char_ev = Phase::Bubble(drag_end_event_at(char_w, (1477, 313)));
    assert!(!on_char_drag_end(&mut world, char_w, char_w, &char_ev));
    let char_final = position_of(&world, char_w); // Point（WindowPos 通貨）
    assert_eq!(
        char_final,
        Point { x: 1427, y: 513 },
        "char DragEnd 確定位置（bottom 吸着・96 非倍数）"
    );
    // ScopePlacement は PointPx 通貨ゆえ比較用に写す（値は同一）。
    let char_final_px = PointPx {
        x: char_final.x,
        y: char_final.y,
    };

    // --- balloon 単独ドラッグ確定位置を wndproc が置いたものとして明示設定 -----------
    // （on_char_drag_end の follow_balloon が stale offset で動かした後の、ユーザーの
    //   独立バルーンドラッグの最終確定位置。on_balloon_drag_end は WindowPos.position を読む。）
    let balloon_final = Point { x: 1015, y: 470 };
    world.get_mut::<WindowPos>(balloon).unwrap().position = Some(balloon_final);
    let balloon_final_px = PointPx {
        x: balloon_final.x,
        y: balloon_final.y,
    };

    // --- balloon DragEnd（保存）: 最終確定位置から左上基準 offset を再導出しそのまま保存 ---
    let balloon_ev = Phase::Bubble(drag_end_event_at(balloon, (0, 0)));
    assert!(!on_balloon_drag_end(
        &mut world,
        balloon,
        balloon,
        &balloon_ev
    ));

    // 期待 persist＝左上基準 offset そのもの（保存基準＝ランタイム基準・変換なし）。
    let expected_offset_tl = PointPx {
        x: balloon_final.x - char_final.x, // 1015−1427 = −412
        y: balloon_final.y - char_final.y, // 470−513  = −43
    };
    let expected_persist = expected_offset_tl;
    assert_eq!(
        expected_persist,
        PointPx { x: -412, y: -43 },
        "保存値は char 左上基準の生 offset（Bottom でも char_size を混ぜない）"
    );

    // 実アクターと同一 roots・本番の置き場の口で読み戻し、保存 entries を直接確認（往復の中間証拠）。
    // 保存 x は**原点＝下端中央**基準（左上 1427 ＋ w/2=217 → 1644）。
    let loaded = rig.saved();
    assert!(
        loaded.contains(&(
            PersistKey::WindowPos {
                scope: 1,
                axis: Axis::X
            },
            "1644".to_string()
        )) && loaded.contains(&(
            PersistKey::WindowPos {
                scope: 1,
                axis: Axis::Y
            },
            "513".to_string()
        )),
        "char 確定位置が実 FS へ書かれていない: {loaded:?}"
    );
    assert!(
        loaded.contains(&(
            PersistKey::BalloonOffset {
                scope: 1,
                axis: Axis::X
            },
            expected_persist.x.to_string()
        )) && loaded.contains(&(
            PersistKey::BalloonOffset {
                scope: 1,
                axis: Axis::Y
            },
            expected_persist.y.to_string()
        )),
        "balloon 左上基準 offset が実 FS へ書かれていない: {loaded:?}"
    );

    // --- restore 側: mount 解決経由で実ファイルを読み、merge へ流す ------------------
    let entries = load_restored_state(&root);

    // 無関係 key BootCount が DragEnd save 後も不変で残る（read-modify-write 温存）。
    assert!(
        entries.contains(&(PersistKey::BootCount, "1".to_string())),
        "同居する無関係 key BootCount が DragEnd save で破壊された（7.2）: {entries:?}"
    );

    // resolver 出力を模す合成 placement（既定は saved と別位置＝復元優先の証明）。
    let default_char_pos = PointPx { x: 100, y: 100 };
    let default_balloon_offset = PointPx { x: 7, y: 7 };
    let synthetic = ScopePlacement {
        scope: 1,
        char_pos: default_char_pos,
        char_size,
        balloon_pos: PointPx {
            x: default_char_pos.x + default_balloon_offset.x,
            y: default_char_pos.y + default_balloon_offset.y,
        },
        balloon_size: SizePx { w: 200, h: 300 },
        balloon_offset: default_balloon_offset,
        balloon_offset_base: OffsetBase::unpinned(default_balloon_offset),
        // 正典既定（有効）。本檻は limit の判定を対象にしない。
        balloon_limit: true,
        anchor: Anchor::Bottom,
        balloon_keyword_base: None,
    };
    // saved 位置を覆う work area ゆえ project_restore は恒等（既に下端一致・x 域内）。
    let out = apply_restored_placements(vec![synthetic], &entries, &snapshot);

    assert_eq!(out.len(), 1);
    // 復元 char_pos が DragEnd 確定位置と値等価（既定を上書き）。
    assert_eq!(
        out[0].char_pos, char_final_px,
        "復元 char_pos が DragEnd 確定位置と値等価でない（1.4/8.1）"
    );
    assert_ne!(
        out[0].char_pos, default_char_pos,
        "復元が既定位置を漏らしている"
    );
    // 復元 balloon offset（左上基準）が DragEnd 由来 offset と値等価。
    assert_eq!(
        out[0].balloon_offset, expected_offset_tl,
        "復元 balloon offset が DragEnd 由来 offset と値等価でない（2.2/2.3/8.1）"
    );
    // 復元 balloon_pos が balloon DragEnd 最終確定位置と値等価。
    assert_eq!(
        out[0].balloon_pos, balloon_final_px,
        "復元 balloon_pos が balloon DragEnd 最終確定位置と値等価でない（2.3/8.1）"
    );
    // 事後条件: 寸法・anchor は不変。
    assert_eq!(out[0].char_size, char_size);
    assert_eq!(out[0].anchor, Anchor::Bottom);

    // 正典終了（アクター join）——temp dir は `_temp` の Drop が片付ける。
    rig.close();
}

/// 実機サインオフ再現檻（多窓・2 スコープ・Bottom）: DragEnd 時に `DraggingState` を
/// 失った char でも位置が保存され、相対追従のバルーンが復元でずれないことを決定論で固定する。
///
/// # 背景（実機 emo2 `sylphya.toml` の観測異常）
///
/// 4 窓（scope0/1 の char+balloon）を各々ドラッグしたにもかかわらず `[window.1]` のみ保存され
/// `[window.0]` が欠落（一方 `[balloon-offset.0/1]` は両方保存）。復元時 scope0(むらさき) char が
/// resolver 既定へスナップし、相対追従のバルーン（位置の単一真実源はキャラ窓）が既定
/// char へ引きずられて位置がずれた。
///
/// # 再現する根本経路（root cause）
///
/// `on_char_drag_end` が保存位置を `policy_mapped_position`（＝`DraggingState` からの
/// 生座標再導出）だけに依存すると、`DraggingState` 不在なら**保存を skip** してしまう（今は
/// `WindowPos.position` で補う）。非 Free char は連続 `on_char_drag` が既に最終位置へ動かし済みで `WindowPos.position` が
/// 最終確定位置を保持している。dispatch が DragEnd 前に `DraggingState` を落とすと（多窓時に
/// observed・実 flow の穴）、char は動いたのに位置が保存されない——一方 `on_balloon_drag_end` は
/// char の `WindowPos.position` を読んで offset を保存するため balloon-offset だけが残り、実機の
/// 観測状態（`[window.0]` 欠落・`[balloon-offset.0]` 残存）に一致する。
///
/// # 檻の噛み方
///
/// - scope0 char: `DraggingState` **無し**・`WindowPos.position` は連続ドラッグが置いた最終位置。
///   保存 skip なら `[window.0]` 欠落 → 復元で char が既定へ落ち、balloon が既定 char へ
///   追従してずれる。`WindowPos.position` を最終位置として保存するので、復元で char/balloon とも
///   最終確定位置へ戻る。
/// - scope1 char: `DraggingState` **有り**（正常経路の対照）。常に保存・復元される。
///
/// 座標は 96 の非倍数を用い（隠れた dpi/96 再スケールの副次檻）、scope 間・既定値と重ねない。
#[test]
fn dragged_char_persists_even_without_dragging_state_at_dragend() {
    use areka_sylphya::{Axis, PersistKey};

    use super::super::persist::{apply_restored_placements, load_restored_state};
    use super::on_balloon_drag_end;
    use crate::resolver::ScopePlacement;
    use crate::spawn::{BalloonWindowMarker, CharWindowMarker};

    // --- fixture: 最小解決可能ゴースト（往復の檻と同型）------------------------
    let (_temp, root, profile_root) = plant_minimal_ghost("follow-dragend-no-dragging-state-repro");

    // --- save 側 sylphya（本番の置き場の口・実 FS 往復）------------------------------
    let rig = SylphyaRig::over_fs(profile_root);

    // work area 下端 1200・単一モニタ。両スコープの Bottom 吸着 y を確定する。
    let snapshot = MonitorSnapshot {
        work_areas: vec![rect(0, 0, 1920, 1200)],
    };
    let mut world = World::new();
    rig.wire(&mut world);
    world.insert_resource(MonitorSnapshot {
        work_areas: snapshot.work_areas.clone(),
    });

    // scope0（むらさき）: char_size(434,687)→ bottom 吸着 y = 1200−687 = 513。
    let s0_size = SizePx { w: 434, h: 687 };
    let s0_char_final = Point { x: 1427, y: 513 };
    let s0_balloon_final = Point { x: 1289, y: 529 };
    // scope1（エモ）: char_size(400,600)→ bottom 吸着 y = 1200−600 = 600。
    let s1_size = SizePx { w: 400, h: 600 };
    let s1_char_final = Point { x: 811, y: 600 };
    let s1_balloon_final = Point { x: 985, y: 727 };

    // scope0 char: DraggingState **無し**（DragEnd 前に dispatch が落とした穴）。連続ドラッグが
    // 既に最終位置へ動かし済みとして WindowPos.position を最終確定位置で spawn する。
    let s0_balloon = world
        .spawn((
            fake_handle(0x2000),
            window_pos_at(500, 500),
            BalloonWindowMarker { scope: 0 },
            crate::spawn::GhostWindowMarker {
                seat: crate::seat::GhostSeatId::FIRST,
            },
        ))
        .id();
    let s0_char = world
        .spawn((
            fake_handle(0x1000),
            window_pos_sized(s0_char_final.x, s0_char_final.y, s0_size.w, s0_size.h),
            Anchored(Anchor::Bottom),
            CharWindowMarker { scope: 0 },
            crate::spawn::GhostWindowMarker {
                seat: crate::seat::GhostSeatId::FIRST,
            },
            BalloonFollow::new(s0_balloon, OffsetBase::unpinned(PointPx { x: 111, y: 222 })),
            // ここに dragging_state を**付けない**のが本檻の肝。
        ))
        .id();
    // scope1 char: DraggingState **有り**（正常経路の対照）。raw.x=811（cursor==drag_start）。
    let s1_balloon = world
        .spawn((
            fake_handle(0x4000),
            window_pos_at(700, 700),
            BalloonWindowMarker { scope: 1 },
            crate::spawn::GhostWindowMarker {
                seat: crate::seat::GhostSeatId::FIRST,
            },
        ))
        .id();
    let s1_char = world
        .spawn((
            fake_handle(0x3000),
            window_pos_sized(800, 650, s1_size.w, s1_size.h),
            Anchored(Anchor::Bottom),
            CharWindowMarker { scope: 1 },
            crate::spawn::GhostWindowMarker {
                seat: crate::seat::GhostSeatId::FIRST,
            },
            BalloonFollow::new(s1_balloon, OffsetBase::unpinned(PointPx { x: 333, y: 444 })),
            dragging_state((s1_char_final.x, 650), (1000, 1000)),
        ))
        .id();

    // --- 実機と同じ順序で 4 回ドラッグ確定（char0 → char1 → balloon0 → balloon1）---
    // char0 DragEnd: DraggingState 不在。WindowPos.position(1427,513) を最終位置に採る。
    assert!(!on_char_drag_end(
        &mut world,
        s0_char,
        s0_char,
        &Phase::Bubble(drag_end_event_at(s0_char, (1000, 1000))),
    ));
    assert_eq!(
        position_of(&world, s0_char),
        s0_char_final,
        "scope0 char は連続ドラッグ最終位置を保持（DragEnd は位置を変えない）"
    );
    // char1 DragEnd: raw(811,650)→Bottom mapped(811,600)。
    assert!(!on_char_drag_end(
        &mut world,
        s1_char,
        s1_char,
        &Phase::Bubble(drag_end_event_at(s1_char, (1000, 1000))),
    ));
    assert_eq!(
        position_of(&world, s1_char),
        s1_char_final,
        "scope1 char DragEnd 確定位置（bottom 吸着・DraggingState 経路）"
    );

    // balloon の最終確定位置を wndproc が置いたものとして明示設定（move_window=true 相当）。
    world.get_mut::<WindowPos>(s0_balloon).unwrap().position = Some(s0_balloon_final);
    world.get_mut::<WindowPos>(s1_balloon).unwrap().position = Some(s1_balloon_final);
    // balloon0 DragEnd（保存）: char0 の WindowPos.position(1427,513) 基準に offset を保存。
    assert!(!on_balloon_drag_end(
        &mut world,
        s0_balloon,
        s0_balloon,
        &Phase::Bubble(drag_end_event_at(s0_balloon, (0, 0))),
    ));
    // balloon1 DragEnd（保存）。
    assert!(!on_balloon_drag_end(
        &mut world,
        s1_balloon,
        s1_balloon,
        &Phase::Bubble(drag_end_event_at(s1_balloon, (0, 0))),
    ));

    // 実 FS を直接読み、両スコープの WindowPos が保存されていることを中間確認する
    // （実機で欠落した [window.0] がここで存在すべき）。
    // 保存 x は**原点＝下端中央**基準（左上 ＋ char_w/2）。
    let loaded = rig.saved();
    for (scope, cf, cw) in [(0u32, s0_char_final, 434), (1u32, s1_char_final, 400)] {
        assert!(
            loaded.contains(&(
                PersistKey::WindowPos {
                    scope,
                    axis: Axis::X
                },
                (cf.x + cw / 2).to_string()
            )) && loaded.contains(&(
                PersistKey::WindowPos {
                    scope,
                    axis: Axis::Y
                },
                cf.y.to_string()
            )),
            "scope{scope} の char 位置 ({},{}) が実 FS へ保存されていない（実機 [window.{scope}] 欠落再現）: {loaded:?}",
            cf.x,
            cf.y
        );
    }

    // --- restore: mount 解決経由で読み、両スコープの合成 placement を merge ----------
    let entries = load_restored_state(&root);
    let synth = |scope: usize, size: SizePx| ScopePlacement {
        scope,
        char_pos: PointPx { x: 100, y: 100 }, // 既定（saved と別位置＝復元優先の証明）
        char_size: size,
        balloon_pos: PointPx { x: 107, y: 107 },
        balloon_size: SizePx { w: 200, h: 300 },
        balloon_offset: PointPx { x: 7, y: 7 },
        balloon_offset_base: OffsetBase::unpinned(PointPx { x: 7, y: 7 }),
        // 正典既定（有効）。本檻は limit の判定を対象にしない。
        balloon_limit: true,
        anchor: Anchor::Bottom,
        balloon_keyword_base: None,
    };
    let out = apply_restored_placements(
        vec![synth(0, s0_size), synth(1, s1_size)],
        &entries,
        &snapshot,
    );
    assert_eq!(out.len(), 2);

    // 期待復元値（両スコープとも saved char + balloon 最終確定位置へ戻る）。
    for (p, cf, bf, size) in [
        (&out[0], s0_char_final, s0_balloon_final, s0_size),
        (&out[1], s1_char_final, s1_balloon_final, s1_size),
    ] {
        let cf_px = PointPx { x: cf.x, y: cf.y };
        let bf_px = PointPx { x: bf.x, y: bf.y };
        assert_eq!(
            p.char_pos, cf_px,
            "復元 char_pos が DragEnd 確定位置と値等価でない（scope{}）",
            p.scope
        );
        assert_ne!(
            p.char_pos,
            PointPx { x: 100, y: 100 },
            "復元 char_pos が既定へ落ちている（scope{} の window 保存欠落）",
            p.scope
        );
        // balloon 往復健全性（純関数側は persist_restore_tests.rs で証明済み・ここは結線の確認）。
        // 保存基準＝ランタイム基準（char 左上）ゆえ、保存値は生 offset そのもの。
        let offset_tl = PointPx {
            x: bf.x - cf.x,
            y: bf.y - cf.y,
        };
        assert!(
            loaded.contains(&(
                PersistKey::BalloonOffset {
                    scope: p.scope as u32,
                    axis: Axis::X
                },
                offset_tl.x.to_string()
            )) && loaded.contains(&(
                PersistKey::BalloonOffset {
                    scope: p.scope as u32,
                    axis: Axis::Y
                },
                offset_tl.y.to_string()
            )),
            "scope{} の balloon offset が char 左上基準の生値で保存されていない（size={size:?}）: {loaded:?}",
            p.scope
        );
        assert_eq!(
            p.balloon_offset, offset_tl,
            "復元 balloon offset が左上基準の生 offset と値等価でない（scope{}）",
            p.scope
        );
        assert_eq!(
            p.balloon_pos, bf_px,
            "復元 balloon_pos が balloon DragEnd 最終確定位置と値等価でない（scope{}）",
            p.scope
        );
    }

    rig.close();
}

/// 記憶の形は descript の向きで選ぶ:
/// descript は下吸着で台本が揃えない置き方へ変えた（`by_script`）幅 200 の窓を (100,300) で
/// 離すと、記憶は下端中央の x=200 になる（今の向き `Free` の形なら左上の 100）。
#[test]
fn char_drag_end_persists_in_descript_form_not_current_anchor() {
    use areka_sylphya::{Axis, PersistKey};

    use super::AnchorSource;
    use crate::spawn::CharWindowMarker;

    let rig = SylphyaRig::fake();
    let mut world = World::new();
    rig.wire(&mut world);
    let window = world
        .spawn((
            fake_handle(0x1000),
            window_pos_sized(100, 300, 200, 300),
            Anchored(Anchor::Free),
            AnchorSource {
                descript: Anchor::Bottom,
                by_script: true,
            },
            CharWindowMarker { scope: 0 },
            crate::spawn::GhostWindowMarker {
                seat: crate::seat::GhostSeatId::FIRST,
            },
            dragging_state((100, 300), (0, 0)),
        ))
        .id();

    let ev = Phase::Bubble(drag_end_event_at(window, (0, 0)));
    assert!(!on_char_drag_end(&mut world, window, window, &ev));

    assert_eq!(position_of(&world, window), Point { x: 100, y: 300 });
    let loaded = rig.saved();
    let key = |axis| PersistKey::WindowPos { scope: 0, axis };
    assert!(
        loaded.contains(&(key(Axis::X), "200".to_string())),
        "記憶の x が descript の向き（下端中央）の形でない: {loaded:?}"
    );
    assert!(
        loaded.contains(&(key(Axis::Y), "300".to_string())),
        "{loaded:?}"
    );
    rig.close();
}

/// 寸が未確定の印（`CW_USEDEFAULT`）の Bottom の窓を (100,300) で離すと、寸が無いのと同じく
/// 記憶の x は左上の 100 のまま。
#[test]
fn char_drag_end_with_sentinel_size_persists_top_left_x() {
    use crate::bindings::CW_USEDEFAULT;
    use areka_sylphya::{Axis, PersistKey};

    use crate::spawn::CharWindowMarker;

    let rig = SylphyaRig::fake();
    let mut world = World::new();
    rig.wire(&mut world);
    let window = world
        .spawn((
            fake_handle(0x1000),
            window_pos_sized(100, 300, CW_USEDEFAULT, CW_USEDEFAULT),
            Anchored(Anchor::Bottom),
            CharWindowMarker { scope: 0 },
            crate::spawn::GhostWindowMarker {
                seat: crate::seat::GhostSeatId::FIRST,
            },
            dragging_state((100, 300), (0, 0)),
        ))
        .id();

    let ev = Phase::Bubble(drag_end_event_at(window, (0, 0)));
    assert!(!on_char_drag_end(&mut world, window, window, &ev));

    let loaded = rig.saved();
    let key = |axis| PersistKey::WindowPos { scope: 0, axis };
    assert!(
        loaded.contains(&(key(Axis::X), "100".to_string())),
        "記憶の x が左上のままでない: {loaded:?}"
    );
    rig.close();
}

/// バルーンのドラッグの終わりは、ずれの縦横と同じ束に、席の表示倍率（合計の上限で下げる前の％）を書く。
#[test]
fn on_balloon_drag_end_persists_the_seat_zoom_with_the_offset() {
    use areka_emo_present::DisplayZoom;
    use areka_sylphya::{Axis, PersistKey};

    use super::on_balloon_drag_end;
    use crate::display_scaling::DisplayScaling;
    use crate::seat::{GhostSeatId, GhostSeatIndex};
    use crate::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};

    let rig = SylphyaRig::fake();
    let mut world = World::new();
    rig.wire(&mut world);
    let seat = crate::test_support::ensure_first_seat(&mut world);
    let seat_entity = world.resource::<GhostSeatIndex>().entity(seat).unwrap();
    world.entity_mut(seat_entity).insert(DisplayScaling {
        shell: DisplayZoom::new(400).expect("範囲の内の％"),
        ..DisplayScaling::default()
    });

    let balloon = world
        .spawn((
            fake_handle(0x2000),
            window_pos_at(1071, 708),
            BalloonWindowMarker { scope: 1 },
            GhostWindowMarker {
                seat: GhostSeatId::FIRST,
            },
        ))
        .id();
    world.spawn((
        fake_handle(0x1000),
        window_pos_sized(1483, 733, 434, 687),
        Anchored(Anchor::Bottom),
        BalloonFollow::new(balloon, OffsetBase::unpinned(PointPx { x: 1, y: 2 })),
        CharWindowMarker { scope: 1 },
        GhostWindowMarker {
            seat: GhostSeatId::FIRST,
        },
    ));

    let ev = Phase::Bubble(drag_end_event_at(balloon, (0, 0)));
    assert!(!on_balloon_drag_end(&mut world, balloon, balloon, &ev));

    let loaded = rig.saved();
    for (key, value) in [
        (
            PersistKey::BalloonOffset {
                scope: 1,
                axis: Axis::X,
            },
            "-412",
        ),
        (
            PersistKey::BalloonOffset {
                scope: 1,
                axis: Axis::Y,
            },
            "-25",
        ),
        (PersistKey::BalloonOffsetZoom { scope: 1 }, "400"),
    ] {
        assert!(
            loaded.contains(&(key, value.to_string())),
            "{key:?}={value} が記憶に無い: {loaded:?}"
        );
    }
    assert_eq!(rig.commit_count(), 1, "1 つの束で書く");
    rig.close();
}
