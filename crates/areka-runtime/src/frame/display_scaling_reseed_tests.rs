//! 表示倍率の相の中で標準の位置を解き直す決定論テスト。
//!
//! 「その倍率で起動した相対の位置」は、相の後の窓の大きさ（材料 × 新しい描く倍率）から
//! シェルの差し替えと同じ道（`apply_shell_descript`）で標準の位置を解き直した値で比べる。

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, channel};

use areka_emo_present::presenter::NativeExtent;
use areka_emo_present::{DisplayZoom, ScaleRatio};
use areka_interface::skin::SkinKind;
use areka_parsers::balloon::{WindowPosition, WindowPositionRaw};
use areka_placement::display_scaling::{DisplayScaling, StandardSizes};
use areka_placement::follow::{OffsetBase, OffsetRescale, rescale_follow_offset};
use areka_placement::reseed::{BalloonPlacementInputs, apply_shell_descript};
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::resolver::PointPx;
use areka_placement::script_balloon::{
    ScriptAlign, ScriptBalloonPlacement, ScriptBalloonUnsettled, apply_script_balloon_align,
    resettle_script_balloons,
};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{SeatStateForTest, seat_windows};
use areka_placement::spawn::BalloonKeywordBase;
use bevy_ecs::entity::Entity;
use wintf::ecs::{DPI, SizeI, WindowDragging, WindowPos};

use super::super::display_scaling_test_support::FakeZoomPresenter;
use super::super::test_support::{FakeReports, FrameHarness, placement_basis, size_of};
use super::super::transition_test_support::{follow_of, settle_at};
use super::{standard_sizes_before, write_swapped_standard_sizes};
use crate::scaling_write::ScalingChange;
use crate::switch_assets::SwapNatives;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("25〜400")
}

fn to_150() -> Receiver<ScalingChange> {
    let (tx, rx) = channel();
    tx.send(ScalingChange::Shell(zoom(150)))
        .expect("受け口は生きている");
    rx
}

/// DPI 96・100% に落ち着いた、利用者が動かしたままの（起動の記憶の）2 スコープ。
fn settled(balloon_sync: bool) -> FrameHarness {
    let mut harness = FrameHarness::new();
    harness.world.put_first_seat_state(DisplayScaling {
        balloon_sync,
        ..DisplayScaling::default()
    });
    settle_at(&mut harness, &mut FakeReports::default(), 96);
    harness
}

fn basis_with(balloon: BalloonPlacementInputs) -> DefaultPlacementBasis {
    let mut basis = placement_basis(BTreeMap::new(), 2);
    basis.balloon = balloon;
    basis
}

fn no_keyword() -> BalloonPlacementInputs {
    placement_basis(BTreeMap::new(), 2).balloon
}

/// scope 0 のバルーンの `windowposition` の x が `center`（言葉で決めた位置）。
fn keyword_on_scope0() -> BalloonPlacementInputs {
    BalloonPlacementInputs {
        author_dpi: 96,
        windowpositions: [(
            0,
            (
                WindowPosition::new(None, None),
                WindowPositionRaw::new(Some("center".to_string()), None),
            ),
        )]
        .into(),
    }
}

/// 全スコープのバルーンを 100% の標準の位置に据えたハーネス（窓の今の大きさが材料）。
fn standard(balloon_sync: bool, balloon: BalloonPlacementInputs) -> FrameHarness {
    let mut harness = settled(balloon_sync);
    let basis = basis_with(balloon);
    harness.world.put_first_seat_state(basis);
    for scope in harness.scopes().to_vec() {
        for window in [harness.char_window(scope), harness.balloon_window(scope)] {
            let size = size_of(&harness.world, window).expect("窓の大きさ");
            harness.world.entity_mut(window).insert(NativeExtent {
                w: size.width as u32,
                h: size.height as u32,
            });
        }
    }
    resolve_standard_again(&mut harness);
    let _ = harness.drain_writes();
    harness
}

/// 窓の今の大きさから、シェルの差し替えと同じ道で全スコープの標準の位置を解き直す。
fn resolve_standard_again(harness: &mut FrameHarness) {
    let basis = harness
        .world
        .first_seat_state::<DefaultPlacementBasis>()
        .cloned()
        .expect("材料");
    let windows = seat_windows(&harness.world, SEAT).cloned().expect("席の窓");
    apply_shell_descript(
        &mut harness.world,
        &windows,
        &basis.source,
        &basis.balloon,
        &[],
    );
}

fn offsets(harness: &FrameHarness) -> Vec<PointPx> {
    harness
        .scopes()
        .iter()
        .map(|&scope| follow_of(harness, scope).offset())
        .collect()
}

fn run_150(harness: &mut FrameHarness) {
    let mut fake = FakeZoomPresenter::of(harness);
    harness.advance_frame();
    harness.run_display_scaling_phase(&mut fake, &to_150());
}

/// 表示倍率の相の後のずれが、その大きさで標準の位置を解いた値（150% で起動した値）と同じことを見る。
fn assert_same_as_booted_at_150(harness: &mut FrameHarness, before: &[PointPx]) {
    let after = offsets(harness);
    resolve_standard_again(harness);
    let booted = offsets(harness);
    assert_eq!(after, booted, "100% の時のずれ: {before:?}");
}

#[test]
fn standard_and_keyword_balloons_land_where_booting_at_150_puts_them() {
    for balloon_sync in [true, false] {
        let mut harness = standard(balloon_sync, keyword_on_scope0());
        let c0 = harness.char_window(0);
        assert!(
            harness.world.get::<BalloonKeywordBase>(c0).is_some(),
            "前提: scope 0 は言葉で決めた位置"
        );
        let before = offsets(&harness);

        run_150(&mut harness);

        assert!(
            harness.world.get::<BalloonKeywordBase>(c0).is_some(),
            "sync={balloon_sync}: 言葉で決めた位置の材料が使い切られた"
        );
        assert_same_as_booted_at_150(&mut harness, &before);
    }
}

#[test]
fn a_script_placed_balloon_lands_where_booting_at_150_puts_it() {
    for balloon_sync in [true, false] {
        let mut harness = standard(balloon_sync, no_keyword());
        assert!(apply_script_balloon_align(
            &mut harness.world,
            SEAT,
            1,
            ScriptAlign::Right,
            true
        ));
        let c1 = harness.char_window(1);
        let before = offsets(&harness);

        run_150(&mut harness);

        assert!(
            harness.world.get::<ScriptBalloonPlacement>(c1).is_some(),
            "台本の値は残る"
        );
        assert_same_as_booted_at_150(&mut harness, &before);
    }
}

/// 起動の時と今のずれを、キャラクターの窓の描く倍率の比 100% → 150% で付け直した値。
fn by_ratio(base_offset: PointPx, base_dpi: DPI) -> PointPx {
    let base = OffsetBase {
        offset: base_offset,
        dpi: Some(base_dpi),
        zoom: DisplayZoom::FULL,
    };
    match rescale_follow_offset(&base, base_dpi, zoom(150)) {
        OffsetRescale::Rescaled { offset, .. } => offset,
        other => panic!("100% → 150% は比で付け直す: {other:?}"),
    }
}

#[test]
fn a_balloon_the_user_moved_changes_only_by_the_ratio() {
    let mut harness = settled(false);
    harness.world.put_first_seat_state(basis_with(no_keyword()));
    let before = offsets(&harness);

    run_150(&mut harness);

    let dpi = DPI::from_dpi(96, 96);
    let expected: Vec<_> = before.iter().map(|&o| by_ratio(o, dpi)).collect();
    assert_eq!(offsets(&harness), expected);
}

#[test]
fn a_balloon_being_dragged_changes_only_by_the_ratio() {
    let mut harness = standard(false, no_keyword());
    let b1 = harness.balloon_window(1);
    harness.world.entity_mut(b1).insert(WindowDragging);
    let before = offsets(&harness);

    run_150(&mut harness);

    let after = offsets(&harness);
    assert_eq!(after[1], by_ratio(before[1], DPI::from_dpi(96, 96)));
    harness.world.entity_mut(b1).remove::<WindowDragging>();
    resolve_standard_again(&mut harness);
    let booted = offsets(&harness);
    assert_eq!(after[0], booted[0], "ドラッグしていないスコープは解き直す");
    assert_ne!(after[1], booted[1], "前提: 比だけと解き直しが見分けられる");
}

/// 利用者が動かしたバルーンに着地の前に台本が向きを右にし、`zoom` の後に `landed` の大きさで着地したずれ。
fn landed_offset(change: Option<DisplayZoom>, landed: (i32, i32)) -> PointPx {
    let mut harness = settled(true);
    harness.world.put_first_seat_state(basis_with(no_keyword()));
    let c0 = harness.char_window(0);
    assert!(apply_script_balloon_align(
        &mut harness.world,
        SEAT,
        0,
        ScriptAlign::Right,
        false
    ));
    assert!(
        harness.world.get::<ScriptBalloonUnsettled>(c0).is_some(),
        "前提: 着地の前"
    );
    if let Some(zoom) = change {
        let mut fake = FakeZoomPresenter::of(&harness);
        let (tx, rx) = channel();
        tx.send(ScalingChange::Shell(zoom)).expect("受け口");
        harness.advance_frame();
        harness.run_display_scaling_phase(&mut fake, &rx);
    }
    harness.world.get_mut::<WindowPos>(c0).expect("窓").size = Some(SizeI {
        width: landed.0,
        height: landed.1,
    });
    resettle_script_balloons(&mut harness.world, SEAT, &|s| s == 0);
    follow_of(&harness, 0).offset()
}

#[test]
fn a_script_balloon_before_landing_takes_the_new_zoom_position_after_landing() {
    let at_100 = landed_offset(None, (600, 700));
    let at_150 = landed_offset(Some(zoom(150)), (900, 1050));

    assert_eq!(
        at_150,
        by_ratio(at_100, DPI::from_dpi(96, 96)),
        "100% で着地した位置: {at_100:?}"
    );
}

fn set_size(harness: &mut FrameHarness, window: Entity, (w, h): (u32, u32)) {
    harness.world.get_mut::<WindowPos>(window).expect("窓").size =
        Some(SizeI::new(w as i32, h as i32));
}

/// 差し替えの装着が出した 100% の絵（窓の元の大きさと大きさ）を、今の大きさより `grow` だけ大きくする。
fn show_grown(harness: &mut FrameHarness, window: Entity, grow: (u32, u32)) -> NativeExtent {
    let size = size_of(&harness.world, window).expect("窓の大きさ");
    let native = NativeExtent {
        w: size.width as u32 + grow.0,
        h: size.height as u32 + grow.1,
    };
    harness.world.entity_mut(window).insert(native);
    set_size(harness, window, (native.w, native.h));
    native
}

/// 差し替えた窓を、差し替えた絵の採寸の大きさで `scale` の倍率に起動した大きさにして解いたずれ。
fn booted_with(
    harness: &mut FrameHarness,
    measured: &[(Entity, NativeExtent)],
    scale: ScaleRatio,
) -> Vec<PointPx> {
    for &(window, native) in measured {
        set_size(harness, window, scale.scaled_extent(native.w, native.h));
    }
    resolve_standard_again(harness);
    offsets(harness)
}

#[test]
fn after_swapping_to_a_larger_balloon_with_the_same_windowposition_150_lands_where_booting_puts_it()
{
    for balloon_sync in [true, false] {
        let mut harness = standard(balloon_sync, no_keyword());
        let before = standard_sizes_before(&harness.world, SEAT);
        let mut natives = SwapNatives::new();
        let mut measured = Vec::new();
        for scope in harness.scopes().to_vec() {
            let window = harness.balloon_window(scope);
            let native = show_grown(&mut harness, window, (60, 40));
            natives.insert(scope, native);
            measured.push((window, native));
        }
        write_swapped_standard_sizes(
            &mut harness.world,
            SEAT,
            SkinKind::Balloon,
            &before,
            &natives,
        );

        run_150(&mut harness);

        let after = offsets(&harness);
        let balloon_scale = if balloon_sync { (3, 2) } else { (1, 1) };
        let scale = ScaleRatio::new(balloon_scale.0, balloon_scale.1).expect("0 でない");
        assert_eq!(
            after,
            booted_with(&mut harness, &measured, scale),
            "sync={balloon_sync}"
        );
    }
}

#[test]
fn after_swapping_to_a_larger_shell_150_lands_where_booting_with_its_default_face_puts_it() {
    // 言葉で決めた位置（中央）はキャラクターの幅で決まる。
    for balloon_sync in [true, false] {
        let mut harness = standard(balloon_sync, keyword_on_scope0());
        let before = standard_sizes_before(&harness.world, SEAT);
        let mut natives = SwapNatives::new();
        let mut measured = Vec::new();
        for scope in harness.scopes().to_vec() {
            let window = harness.char_window(scope);
            let size = size_of(&harness.world, window).expect("窓の大きさ");
            // 既定の面は、差し替えの時に出ている面より大きい。
            let default_face = NativeExtent {
                w: size.width as u32 + 60,
                h: size.height as u32 + 80,
            };
            show_grown(&mut harness, window, (20, 30));
            natives.insert(scope, default_face);
            measured.push((window, default_face));
        }
        // シェルの差し替えの後始末は、出ている面の大きさで標準の位置を解き直す。
        resolve_standard_again(&mut harness);
        let at_swap = offsets(&harness);
        write_swapped_standard_sizes(&mut harness.world, SEAT, SkinKind::Shell, &before, &natives);
        assert_eq!(offsets(&harness), at_swap, "差し替えた時点の位置は変えない");

        run_150(&mut harness);

        let after = offsets(&harness);
        let scale = ScaleRatio::new(3, 2).expect("0 でない");
        assert_eq!(
            after,
            booted_with(&mut harness, &measured, scale),
            "sync={balloon_sync}"
        );
    }
}

#[test]
fn a_scope_the_swap_could_not_measure_takes_the_window_native_size() {
    let mut harness = standard(true, no_keyword());
    let before = standard_sizes_before(&harness.world, SEAT);
    let (c0, c1) = (harness.char_window(0), harness.char_window(1));
    let shown = show_grown(&mut harness, c1, (20, 30));
    let measured = NativeExtent { w: 500, h: 600 };
    let natives = SwapNatives::from([(0, measured)]);

    write_swapped_standard_sizes(&mut harness.world, SEAT, SkinKind::Shell, &before, &natives);

    let char_of = |window| harness.world.get::<StandardSizes>(window).map(|s| s.char);
    assert_eq!(char_of(c0), Some(measured));
    assert_eq!(char_of(c1), Some(shown));
    assert_eq!(
        harness.world.get::<StandardSizes>(c1).map(|s| s.balloon),
        before.get(&1).map(|s| s.balloon),
        "差し替えていない側は前の材料のまま"
    );
}

#[test]
fn the_side_not_swapped_returns_to_its_material_from_before_the_swap() {
    for kind in [SkinKind::Shell, SkinKind::Balloon] {
        let mut harness = standard(true, no_keyword());
        let pre = StandardSizes {
            char: NativeExtent { w: 111, h: 222 },
            balloon: NativeExtent { w: 333, h: 444 },
        };
        for scope in harness.scopes().to_vec() {
            let c = harness.char_window(scope);
            harness.world.entity_mut(c).insert(pre);
        }
        let before = standard_sizes_before(&harness.world, SEAT);
        // 後始末の解き直しは、窓の今の大きさを材料に書く。
        resolve_standard_again(&mut harness);
        let measured = NativeExtent { w: 500, h: 600 };
        let natives = SwapNatives::from([(0, measured), (1, measured)]);

        write_swapped_standard_sizes(&mut harness.world, SEAT, kind, &before, &natives);

        for scope in harness.scopes().to_vec() {
            let sizes = harness
                .world
                .get::<StandardSizes>(harness.char_window(scope))
                .copied()
                .expect("材料");
            let expected = match kind {
                SkinKind::Shell => StandardSizes {
                    char: measured,
                    ..pre
                },
                SkinKind::Balloon => StandardSizes {
                    balloon: measured,
                    ..pre
                },
            };
            assert_eq!(sizes, expected, "{kind:?} scope {scope}");
        }
    }
}
