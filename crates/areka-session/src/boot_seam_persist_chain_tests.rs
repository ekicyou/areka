//! 並べ直しから記憶までを通すテスト。
//!
//! 窓の一式と記憶の送り口は `areka_runtime::frame::persist_test_support`、最小のゴーストは
//! `boot_seam_persist_chain_test_support.rs` から取る。

use super::persist_chain_test_support::MinimalGhost;
use areka_placement::seat_windows::SeatStateForTest as _;
use areka_placement::spawn::GhostWindows;
use areka_runtime::frame::drain_resnap::test_support::{finalize_chain_once_with, resnap_with};
use areka_runtime::frame::persist_test_support::{
    PREP_SIZES, PersistStore, SHOWN_SIZES, persist_world, prep_placements, shown_sizes,
    spawn_shown, work_area_snapshot,
};
use areka_runtime::frame::test_support::{PerTargetSizes, pos_of, size_of};
use bevy_ecs::world::World;

use std::collections::HashMap;

use areka_emo_compose::ScaleRatio;
use areka_placement::chain_finalize::ChainFinalized;
use areka_placement::follow::{Anchored, move_window_to};
use areka_placement::persist::persist_entries;
use areka_placement::resolver::{Anchor, ScopePlacement};
use areka_runtime::app_exit::close_windows_for_restart;
use areka_runtime::move_cue::{apply_move_directive, parse_move_directive};
use areka_sylphya::{Axis, PersistKey};
use wintf::ecs::SizeI;
use wintf::ecs::window::drain_window_pos_commands;

/// 起動の準備の関数が返した配置から窓を作り、準備と違う幅の絵を出して置き直し、
/// 送り口を置いた World で並べ直しを回すと、`target\` の下の実物のファイルへ両方のスコープの
/// 位置が届く。
#[test]
fn support_wired_world_delivers_positions_to_store() {
    let ghost = MinimalGhost::plant("support-check");
    let store = PersistStore::real(&ghost.ghost_master());
    let (placements, restored, _) = crate::boot_seam::restore_merged_placements(
        ghost.root(),
        prep_placements(),
        &work_area_snapshot(),
    );
    assert!(restored.is_empty(), "前提: 記憶が無い");

    let mut world = persist_world();
    store.wire(&mut world);
    let shown = shown_sizes();
    let gw = spawn_shown(&mut world, &placements, &shown);
    for scope in [0, 1] {
        let char = gw.char_window(scope).expect("char 窓がある");
        let (w, h) = SHOWN_SIZES[scope];
        assert_ne!(
            w as i32, PREP_SIZES[scope].w,
            "前提: 準備と出ている幅が違う"
        );
        assert_eq!(
            size_of(&world, char),
            Some(SizeI::new(w as i32, h as i32)),
            "置き直しで出ている絵の大きさになる (scope={scope})"
        );
    }

    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );
    let saved = store.load();
    for scope in [0, 1] {
        for axis in [Axis::X, Axis::Y] {
            assert!(
                saved.contains_key(&PersistKey::WindowPos { scope, axis }),
                "スコープ {scope} の {axis:?} が記憶に届く: {saved:?}"
            );
        }
    }
    store.finish();
    // 実物のファイルは、起動の準備の関数が読む置き場と同じ（再起動のテストの前提）。
    let (_, restored, _) = crate::boot_seam::restore_merged_placements(
        ghost.root(),
        prep_placements(),
        &work_area_snapshot(),
    );
    assert_eq!(
        restored.into_keys().collect::<Vec<_>>(),
        vec![0, 1],
        "書いた記憶を起動の準備の関数が読み直せる"
    );
    // 窓へ届ける指令は捨てる（実 SetWindowPos を呼ばない）。
    let _residue = drain_window_pos_commands();
}

// ── 並べ直しから記憶まで ─────────────────────

/// 記憶にないはずの値（書かれたら必ず変わる目印）。
const SENTINEL: &str = "-7777";

/// 起動の準備の関数を通した配置（記憶なし）で窓を作り、出ている絵の大きさで置き直した World。
/// 記憶の送り口は `store` のもの。
fn booted(store: &PersistStore, shown: &PerTargetSizes) -> (World, GhostWindows, MinimalGhost) {
    let ghost = MinimalGhost::plant("persist");
    let mut world = persist_world();
    store.wire(&mut world);
    let gw = spawn_shown(&mut world, &unremembered_placements(&ghost), shown);
    (world, gw, ghost)
}

/// 起動の準備の関数（`crate::boot_seam::restore_merged_placements`）が返した配置。記憶が無いことを確かめる。
fn unremembered_placements(ghost: &MinimalGhost) -> Vec<ScopePlacement> {
    let (placements, restored, _) = crate::boot_seam::restore_merged_placements(
        ghost.root(),
        prep_placements(),
        &work_area_snapshot(),
    );
    assert!(restored.is_empty(), "前提: 記憶が無い");
    placements
}

/// スコープの位置の記憶（x・y）。
fn saved_pos(saved: &HashMap<PersistKey, String>, scope: u32) -> (Option<&str>, Option<&str>) {
    let get = |axis| {
        saved
            .get(&PersistKey::WindowPos { scope, axis })
            .map(String::as_str)
    };
    (get(Axis::X), get(Axis::Y))
}

/// 窓の今の位置と出ている絵の幅から、記憶に書かれるべき値（下端の中央の x・上端の y）を出す。
fn expected_saved(world: &World, gw: &GhostWindows, scope: usize) -> (String, String) {
    let pos = pos_of(world, gw.char_window(scope).unwrap()).expect("位置がある");
    let w = SHOWN_SIZES[scope].0 as i32;
    ((pos.x + w / 2).to_string(), pos.y.to_string())
}

/// 両方のスコープが、窓の今の位置で書かれていること。
fn assert_both_written(saved: &HashMap<PersistKey, String>, world: &World, gw: &GhostWindows) {
    for scope in [0, 1] {
        let (x, y) = expected_saved(world, gw, scope);
        assert_eq!(
            saved_pos(saved, scope as u32),
            (Some(x.as_str()), Some(y.as_str())),
            "スコープ {scope} は窓の今の位置で書かれる: {saved:?}"
        );
    }
}

/// 位置の記憶を目印で上書きする（本番の送り口 `persist_entries` を通す）。
fn seed_sentinels(world: &World, scopes: &[u32]) {
    let entries = scopes
        .iter()
        .flat_map(|&scope| {
            [Axis::X, Axis::Y]
                .map(|axis| (PersistKey::WindowPos { scope, axis }, SENTINEL.to_string()))
        })
        .collect();
    persist_entries(world, areka_placement::seat::GhostSeatId::FIRST, entries);
}

/// 記憶なしの 2 スコープで並べ直しを回すと、両方の位置が書かれ、相方の値は
/// 並べ直した後の位置（下端の中央の x）。
#[test]
fn finalize_writes_both_scopes_with_partner_after_rearrangement() {
    let store = PersistStore::fake();
    let shown = shown_sizes();
    let (mut world, gw, _ghost) = booted(&store, &shown);
    let char1 = gw.char_window(1).unwrap();
    let before = pos_of(&world, char1).expect("相方の位置");

    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );

    let body = pos_of(&world, gw.char_window(0).unwrap()).expect("本体の位置");
    let partner = pos_of(&world, char1).expect("相方の位置");
    assert_ne!(before.x, partner.x, "前提: 相方は並べ直しで動く");
    assert_eq!(
        partner.x + SHOWN_SIZES[1].0 as i32,
        body.x,
        "前提: 相方は本体の左に隙間なく並ぶ"
    );
    assert_both_written(&store.load(), &world, &gw);
    let _residue = drain_window_pos_commands();
}

/// 同じ World でもう一度回しても書かない（1 度だけ）。1 回目の後に記憶を目印で
/// 上書きしておき、2 回目が書けば目印が消えることで見分ける。
#[test]
fn finalize_writes_only_once_per_window_set() {
    let store = PersistStore::fake();
    let shown = shown_sizes();
    let (mut world, _gw, _ghost) = booted(&store, &shown);
    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );
    seed_sentinels(&world, &[0, 1]);
    let before = store.load();
    assert_eq!(
        saved_pos(&before, 1),
        (Some(SENTINEL), Some(SENTINEL)),
        "前提: 記憶に目印が入っている"
    );

    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );

    assert_eq!(store.load(), before, "2 度目は記憶を変えない");
    let _residue = drain_window_pos_commands();
}

/// 相方の絵が出ていないまま何フレーム回しても、並べ終えないので記憶は
/// 空のまま。最後に相方の絵を出すと書かれる（送り口がつながっているので、空には意味がある）。
#[test]
fn nothing_is_written_until_partner_is_shown() {
    let store = PersistStore::fake();
    let partner_hidden = PerTargetSizes::new([(0, Some(SHOWN_SIZES[0])), (1, None)]);
    let (mut world, gw, _ghost) = booted(&store, &partner_hidden);

    // 毎フレームの処理と同じく、置き直し → 並べ直しの順で回す。
    for _ in 0..30 {
        resnap_with(
            &partner_hidden,
            areka_placement::seat::GhostSeatId::FIRST,
            &mut world,
        );
        finalize_chain_once_with(
            &partner_hidden,
            areka_placement::seat::GhostSeatId::FIRST,
            &mut world,
        );
    }
    assert!(
        world.first_seat_state::<ChainFinalized>().is_none(),
        "前提: 並べ終えていない"
    );
    assert!(store.load().is_empty(), "並べ終える前は何も書かない");

    let shown = shown_sizes();
    resnap_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );
    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );
    assert_both_written(&store.load(), &world, &gw);
    let _residue = drain_window_pos_commands();
}

/// 並べ終える前に、記憶に位置が無い相方を SHIORI の移動の指示と同じ口
/// （`move_window_to`）で動かすと、相方は書かれず本体だけ書かれる。相方の記憶には目印を
/// 入れておき、書けば目印が消えることで見分ける。
#[test]
fn partner_moved_by_shiori_before_finalize_is_not_written() {
    let store = PersistStore::fake();
    let shown = shown_sizes();
    let (mut world, gw, _ghost) = booted(&store, &shown);
    seed_sentinels(&world, &[1]);
    let before = store.load();
    assert_eq!(
        saved_pos(&before, 1),
        (Some(SENTINEL), Some(SENTINEL)),
        "前提: 相方の記憶に目印が入っている"
    );
    let char1 = gw.char_window(1).unwrap();
    let start = pos_of(&world, char1).expect("相方の位置");
    assert!(
        move_window_to(&mut world, char1, start.x - 77, start.y - 33),
        "前提: 移動の指示が窓へ届く"
    );
    let moved = pos_of(&world, char1);

    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );

    assert_eq!(
        pos_of(&world, char1),
        moved,
        "前提: 並べ直しは動かされた相方を動かさない"
    );
    let saved = store.load();
    assert_eq!(
        saved_pos(&saved, 1),
        (Some(SENTINEL), Some(SENTINEL)),
        "相方は書かない"
    );
    let (x, y) = expected_saved(&world, &gw, 0);
    assert_eq!(
        saved_pos(&saved, 0),
        (Some(x.as_str()), Some(y.as_str())),
        "本体は書かれる: {saved:?}"
    );
    let _residue = drain_window_pos_commands();
}

/// 並べ終える前に、記憶に位置が無い相方を `\![move]`（基準は自分・Y だけ
/// 動かす・時間 0）で**縦にだけ**動かすと、x は既定のままでも台本が置いた窓なので並べ直しは
/// 相方を動かさず、相方は書かれず本体だけ書かれる（台本の y は既定の位置に入らない）。
/// 相方の記憶には目印を入れておき、書けば目印が消えることで見分ける。
#[test]
fn partner_moved_only_vertically_by_shiori_before_finalize_is_not_written() {
    let store = PersistStore::fake();
    let shown = shown_sizes();
    let (mut world, gw, _ghost) = booted(&store, &shown);
    seed_sentinels(&world, &[1]);
    let char1 = gw.char_window(1).unwrap();
    // 下端の吸い付きは縦の移動を下端へ戻すので、吸い付きなしにして縦にだけ動かす。
    world.entity_mut(char1).insert(Anchored(Anchor::Free));
    let start = pos_of(&world, char1).expect("相方の位置");
    let tokens = ["--base=me", "--Y=-33", "--time=0"].map(String::from);
    assert!(
        apply_move_directive(
            &mut world,
            areka_placement::seat::GhostSeatId::FIRST,
            &parse_move_directive(1, &tokens).directive,
            ScaleRatio::ONE
        ),
        "前提: 移動の指示が窓へ届く"
    );
    assert_eq!(
        pos_of(&world, char1).map(|p| (p.x, p.y)),
        Some((start.x, start.y - 33)),
        "前提: 縦にだけ動く"
    );

    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );

    let partner = pos_of(&world, char1).expect("相方の位置");
    assert_eq!(
        (partner.x, partner.y),
        (start.x, start.y - 33),
        "並べ直しは台本が置いた相方をそこから動かさない"
    );
    let saved = store.load();
    assert_eq!(
        saved_pos(&saved, 1),
        (Some(SENTINEL), Some(SENTINEL)),
        "相方は書かない: {saved:?}"
    );
    let (x, y) = expected_saved(&world, &gw, 0);
    assert_eq!(
        saved_pos(&saved, 0),
        (Some(x.as_str()), Some(y.as_str())),
        "本体は書かれる: {saved:?}"
    );
    let _residue = drain_window_pos_commands();
}

/// 並べ終える前に、記憶に位置が無い相方を `\![move]`（基準は自分・
/// 動かす量 0・時間 0）で**ちょうど既定の位置へ**置くと、位置は既定と同じでも台本が置いた窓
/// （印 `ScriptPlaced`）なので書かれず、本体だけ書かれる。相方の記憶には目印を入れておき、
/// 書けば目印が消えることで見分ける。
#[test]
fn partner_placed_exactly_on_default_by_shiori_before_finalize_is_not_written() {
    let store = PersistStore::fake();
    let shown = shown_sizes();
    let (mut world, gw, _ghost) = booted(&store, &shown);
    seed_sentinels(&world, &[1]);
    let char1 = gw.char_window(1).unwrap();
    world.entity_mut(char1).insert(Anchored(Anchor::Free));
    let start = pos_of(&world, char1).expect("相方の位置");
    let tokens = ["--base=me", "--X=0", "--Y=0", "--time=0"].map(String::from);
    assert!(
        apply_move_directive(
            &mut world,
            areka_placement::seat::GhostSeatId::FIRST,
            &parse_move_directive(1, &tokens).directive,
            ScaleRatio::ONE
        ),
        "前提: 移動の指示が窓へ届く"
    );
    assert_eq!(pos_of(&world, char1), Some(start), "前提: 既定の位置のまま");

    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );

    let saved = store.load();
    assert_eq!(
        saved_pos(&saved, 1),
        (Some(SENTINEL), Some(SENTINEL)),
        "台本が既定へ置いた相方は書かない: {saved:?}"
    );
    let (x, y) = expected_saved(&world, &gw, 0);
    assert_eq!(
        saved_pos(&saved, 0),
        (Some(x.as_str()), Some(y.as_str())),
        "本体は書かれる: {saved:?}"
    );
    let _residue = drain_window_pos_commands();
}

/// ゴーストの切り替えの閉じ方（`close_windows_for_restart`）で閉じ、記憶の
/// 送り口を別の保存先へ差し替えて窓を作り直すと、並べ直しがもう 1 度書き、書かれるのは
/// 差し替えた後の保存先だけ。前の保存先には目印を入れておき、書けば目印が消えることで見分ける。
#[test]
fn restart_writes_once_more_to_the_new_store_only() {
    let first = PersistStore::fake();
    let shown = shown_sizes();
    let (mut world, _gw, ghost) = booted(&first, &shown);
    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );
    seed_sentinels(&world, &[0, 1]);
    let first_before = first.load();
    assert_eq!(
        saved_pos(&first_before, 0),
        (Some(SENTINEL), Some(SENTINEL)),
        "前提: 前の保存先に目印が入っている"
    );

    let _ = close_windows_for_restart(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    let second = PersistStore::fake();
    second.wire(&mut world);
    let gw2 = spawn_shown(&mut world, &unremembered_placements(&ghost), &shown);
    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );

    assert_eq!(first.load(), first_before, "前の保存先は変わらない");
    assert_both_written(&second.load(), &world, &gw2);
    let _residue = drain_window_pos_commands();
}

/// 書き込みを失敗させても印 `ChainFinalized` は置かれ、記憶は前の
/// まま、次のフレームの処理（置き直し → 並べ直し）が続く。最後に窓を作り直して並べ終え、
/// 書き込みが届くことで、失敗のあとも書き手が止まっていないことを確かめる。
///
/// 「次のフレーム」は `resnap_with` → `finalize_chain_once_with` の 2 段で回す。毎フレームの処理
/// `frame_system` は本物の表示側（`RuntimeWiring`）が無いと最初で戻るのでテストから回せず、
/// その中の置き直しと並べ直しはこの 2 つへ委ねている（`resnap_shell_targets`・`finalize_chain_once`）。
#[test]
fn failed_write_keeps_marker_and_next_frame_continues() {
    let store = PersistStore::fake();
    let shown = shown_sizes();
    let (mut world, gw, ghost) = booted(&store, &shown);
    let offset_key = PersistKey::BalloonOffset {
        scope: 0,
        axis: Axis::X,
    };
    persist_entries(
        &world,
        areka_placement::seat::GhostSeatId::FIRST,
        vec![(offset_key, "12".to_string())],
    );
    let before = store.load();
    assert_eq!(before.len(), 1, "前提: 記憶に中身がある: {before:?}");

    store.fail_next_commit();
    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );

    assert!(
        world.first_seat_state::<ChainFinalized>().is_some(),
        "書き込みが失敗しても印は置かれる"
    );
    assert_eq!(store.load(), before, "失敗した書き込みは記憶を変えない");

    // 次のフレーム: 本体の絵の大きさが変わる → 置き直しが窓へ届き、並べ直しは走らない。
    let grown = (SHOWN_SIZES[0].0 + 14, SHOWN_SIZES[0].1);
    let next = PerTargetSizes::new([(0, Some(grown)), (1, Some(SHOWN_SIZES[1]))]);
    resnap_with(&next, areka_placement::seat::GhostSeatId::FIRST, &mut world);
    finalize_chain_once_with(&next, areka_placement::seat::GhostSeatId::FIRST, &mut world);
    assert_eq!(
        size_of(&world, gw.char_window(0).unwrap()),
        Some(SizeI::new(grown.0 as i32, grown.1 as i32)),
        "次のフレームの置き直しが窓へ届く"
    );
    assert_eq!(store.load(), before, "印のあとのフレームは書かない");

    // 窓を作り直して並べ終えると、書き込みが届く（書き手は止まっていない）。
    let _ = close_windows_for_restart(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    let gw2 = spawn_shown(&mut world, &unremembered_placements(&ghost), &shown);
    finalize_chain_once_with(
        &shown,
        areka_placement::seat::GhostSeatId::FIRST,
        &mut world,
    );
    let saved = store.load();
    assert_both_written(&saved, &world, &gw2);
    assert_eq!(
        saved.get(&offset_key).map(String::as_str),
        Some("12"),
        "ほかの記憶は残る"
    );
    let _residue = drain_window_pos_commands();
}
