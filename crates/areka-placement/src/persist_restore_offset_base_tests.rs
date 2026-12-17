//! 復元経路が運ぶ**基準対**の檻。
//!
//! 固定する主張は、**保存値が無い腕は素通し**——配置式が出した基準対（`Some(採寸 DPI)`）を
//! そのまま運ぶ——ことである（片軸だけの保存値も採用されないので同じ腕に入る）。
//!
//! 対になる**保存値を採用した腕は未係留**（基準値は保存値と bit 同一・基準 DPI は `None`）は、
//! `balloon_offset_persist_roundtrip_tests.rs` の `a_saved_offset_survives_the_save_restore_roundtrip_bit_for_bit`
//! がアンカー 5 腕すべてで持つ。保存値は「どの表示 DPI で書かれたか」を記録していない
//! ため、基準 DPI を発明して係留すると復元先の DPI 次第で保存値を二重に拡大してしまう。未係留は
//! 「情報が無い」ことの正直な表現であり、最初の観測で値を変えずに係留される。
//!
//! あわせて、保存値の採否の優先順位が基準対を足しても動かないことを、同じ入力の
//! `balloon_offset` で突き合わせる。「補正を焼き付けない」規約は起動時の関門を
//! 通す `balloon_offset_persist_roundtrip_tests.rs` の
//! `the_restore_never_bakes_a_correction_into_the_saved_offset` が持つ（ここは関門を通さない）。

use super::*;
use crate::follow::OffsetBase;
use areka_emo_present::DisplayZoom;
use log_capture_kit::ExpectField;
use wintf::ecs::DPI;

use super::balloon_offset_persist_roundtrip_tests::{MEASURE_DPI, pinned_placement};
use super::restore_tests::bo;

fn empty_snapshot() -> MonitorSnapshot {
    MonitorSnapshot { work_areas: vec![] }
}

/// 保存値が無い腕は配置式が出した基準対（`Some(採寸 DPI)`）をそのまま運ぶ。
#[test]
fn restored_default_arm_carries_placement_base_unchanged() {
    let default_offset = PointPx { x: -50, y: 10 };
    let placements = vec![pinned_placement(0, Anchor::Free, default_offset)];

    let out = apply_restored_placements(placements, &[], &empty_snapshot());

    assert_eq!(
        out[0].balloon_offset_base,
        OffsetBase {
            offset: default_offset,
            dpi: Some(MEASURE_DPI),
            zoom: DisplayZoom::FULL,
        },
        "保存値が無い腕は配置式の基準対を素通しする（未係留へ落とさない）"
    );
    assert_eq!(
        out[0].balloon_offset, default_offset,
        "保存値が無ければ配置式の既定 offset を保持する（優先順位は不変）"
    );
}

/// 片軸だけの保存値は採用されない——offset も基準対も配置式の既定のままである
/// （既存の受理規約＝両軸そろったときのみ採用を、基準対の腕も同じ境界で共有する）。
#[test]
fn restored_single_axis_saved_value_keeps_placement_base() {
    let default_offset = PointPx { x: -50, y: 10 };
    let placements = vec![pinned_placement(0, Anchor::Free, default_offset)];
    let entries = vec![bo(0, Axis::X, "-512")];

    let out = apply_restored_placements(placements, &entries, &empty_snapshot());

    assert_eq!(
        out[0].balloon_offset_base,
        OffsetBase {
            offset: default_offset,
            dpi: Some(MEASURE_DPI),
            zoom: DisplayZoom::FULL,
        },
        "片軸のみの保存値では採用腕へ入らない＝基準対も既定のまま"
    );
    assert_eq!(out[0].balloon_offset, default_offset);
}

const REMEMBERED: PointPx = PointPx { x: -200, y: -40 };

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).expect("範囲の内の％")
}

fn remembered_entries(zoom_value: Option<&str>) -> Vec<(PersistKey, String)> {
    let mut entries = vec![bo(0, Axis::X, "-200"), bo(0, Axis::Y, "-40")];
    if let Some(v) = zoom_value {
        entries.push((PersistKey::BalloonOffsetZoom { scope: 0 }, v.to_string()));
    }
    entries
}

/// 起動の配置（採寸の DPI と席の表示倍率を刻んだ標準の基準）に記憶を重ねる。
fn restore_at(dpi: u16, current: DisplayZoom, zoom_value: Option<&str>) -> ScopePlacement {
    restore_on_base_dpi(Some(DPI::from_dpi(dpi, dpi)), current, zoom_value)
}

fn restore_on_base_dpi(
    dpi: Option<DPI>,
    current: DisplayZoom,
    zoom_value: Option<&str>,
) -> ScopePlacement {
    let mut p = pinned_placement(0, Anchor::Free, PointPx { x: -50, y: 10 });
    p.balloon_offset_base = OffsetBase {
        dpi,
        ..p.balloon_offset_base
    }
    .with_zoom(current);
    apply_restored_placements(vec![p], &remembered_entries(zoom_value), &empty_snapshot())
        .pop()
        .expect("1 スコープ")
}

/// 測ったときの表示倍率の鍵が無い記憶は、今と同じ位置（覚えた量そのまま）に出る。
#[test]
fn remembered_offset_without_zoom_key_comes_back_unchanged() {
    let out = restore_at(96, DisplayZoom::FULL, None);

    assert_eq!(out.balloon_offset, REMEMBERED);
    assert_eq!(out.balloon_offset_base, OffsetBase::unpinned(REMEMBERED));
}

/// 100% で覚えた −200 は、150% の起動で −300 に出る。基準は覚えた量・DPI なし・覚えた％のまま。
#[test]
fn offset_remembered_at_100_comes_back_at_150_scaled() {
    let out = restore_at(96, zoom(150), Some("100"));

    assert_eq!(out.balloon_offset, PointPx { x: -300, y: -60 });
    assert_eq!(
        out.balloon_pos,
        PointPx {
            x: out.char_pos.x - 300,
            y: out.char_pos.y - 60,
        }
    );
    assert_eq!(out.balloon_offset_base, OffsetBase::unpinned(REMEMBERED));
}

/// DPI 96 の 400% で覚えたずれは、DPI 192 の起動（合計の上限で下げて描く）でも変わらない。
/// 覚えたのが下げる前の％なので、最初の観測でも動かない。
#[test]
fn offset_remembered_at_400_on_dpi_96_is_kept_on_dpi_192() {
    let out = restore_at(192, zoom(400), Some("400"));

    assert_eq!(out.balloon_offset, REMEMBERED);
    assert_eq!(
        out.balloon_offset_base,
        OffsetBase::unpinned(REMEMBERED).with_zoom(zoom(400))
    );
    match crate::follow::rescale_follow_offset(
        &out.balloon_offset_base,
        DPI::from_dpi(192, 192),
        zoom(400),
    ) {
        crate::follow::OffsetRescale::Anchored { offset, .. } => assert_eq!(offset, REMEMBERED),
        other => panic!("未係留の基準は係留される: {other:?}"),
    }
}

/// 読めない表示倍率は `persist_value_unusable` の警告を残して 100% とする。
#[test]
fn unreadable_remembered_zoom_warns_and_counts_as_100() {
    let (out, events) = log_capture_kit::capture(|| restore_at(96, zoom(150), Some("abc")));

    assert_eq!(out.balloon_offset, PointPx { x: -300, y: -60 });
    assert_eq!(out.balloon_offset_base, OffsetBase::unpinned(REMEMBERED));
    let warned: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .collect();
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].field_str("event"), Some("persist_value_unusable"));
    assert_eq!(
        warned[0].expect_field("key"),
        "areka.balloon.offset.scope(0).scaling"
    );
}

/// 起動で作る追従は、基準（覚えた量）と今の描く倍率に直したずれの両方を持つ。
#[test]
fn spawned_follow_carries_both_the_remembered_base_and_the_current_offset() {
    let p = restore_at(96, zoom(150), Some("100"));
    let mut world = bevy_ecs::world::World::new();
    let titles = crate::source::GhostTitles::from_scope_titles([(0, "a".to_string())]);

    let windows = crate::test_support::spawn_first_seat_windows(&mut world, &[p], &titles);

    let follow = world
        .get::<crate::follow::BalloonFollow>(windows.char_window(0).unwrap())
        .unwrap();
    assert_eq!(follow.offset(), PointPx { x: -300, y: -60 });
    assert_eq!(follow.base(), OffsetBase::unpinned(REMEMBERED));
}

fn restore_warnings(
    events: &[log_capture_kit::CapturedEvent],
) -> Vec<&log_capture_kit::CapturedEvent> {
    events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .collect()
}

/// 標準の基準に DPI が無い起動では、覚えた量のまま戻し、理由を 1 行の警告に残す。
#[test]
fn remembered_offset_without_standard_base_dpi_is_kept_and_warned() {
    let (out, events) =
        log_capture_kit::capture(|| restore_on_base_dpi(None, zoom(150), Some("100")));

    assert_eq!(out.balloon_offset, REMEMBERED);
    let warned = restore_warnings(&events);
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].target, "areka::persist::restore");
    assert_eq!(warned[0].field_str("reason"), Some("base_dpi_missing"));
}

/// 今の DPI が 0 で描く倍率の比を組めない起動でも、覚えた量のまま戻し、理由を 1 行の警告に残す。
#[test]
fn remembered_offset_on_zero_current_dpi_is_kept_and_warned() {
    let (out, events) = log_capture_kit::capture(|| {
        restore_on_base_dpi(Some(DPI::from_dpi(0, 0)), zoom(150), Some("100"))
    });

    assert_eq!(out.balloon_offset, REMEMBERED);
    let warned = restore_warnings(&events);
    assert_eq!(warned.len(), 1, "{events:?}");
    assert_eq!(warned[0].target, "areka::persist::restore");
    assert_eq!(warned[0].field("reason"), Some("ZeroCurrentDpi"));
}
