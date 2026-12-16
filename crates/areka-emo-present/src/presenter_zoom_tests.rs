//! 表示倍率を渡す口と差し替えでの引き継ぎの檻（GPU）。
//!
//! | 檻 | 固定する性質 |
//! |---|---|
//! | 渡して描き直す | 絵の倍率・当たり判定・読み戻しの倍率が同じ値になる |
//! | 同じ絵の所をさわる | 倍率に関わらず同じ名前と同じ絵の上の座標 |
//! | 差し替え | 表示倍率が残り、最初の表示の記録は前の値を持たない（イベントにならない） |

use std::time::Duration;

use super::test_support::{
    attach_and_show_hit_target, build_target_assets, five_shapes_assets, make_world_with_gpu,
    name_at, paint_screen, show_ok, spawn_window_with_dpi,
};
use super::*;
use crate::scale::DisplayZoom;

const T: TargetId = TargetId(0);

fn zoom(percent: u16) -> DisplayZoom {
    DisplayZoom::new(percent).unwrap()
}

#[test]
fn zoom_applies_to_picture_hit_and_read_back_after_redraw() {
    let (mut world100, p100) = {
        let mut w = make_world_with_gpu();
        let mut p = EmoPresenter::new();
        let window = spawn_window_with_dpi(&mut w, 96);
        let (e, a) = five_shapes_assets();
        p.attach_target(T, window, e, a, 96);
        show_ok(&mut p, &mut w, T, 0);
        (w, p)
    };

    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 96);
    let (e, a) = five_shapes_assets();
    presenter.attach_target(T, window, e, a, 96);
    show_ok(&mut presenter, &mut world, T, 0);
    assert_eq!(presenter.target_zoom(T), Some(DisplayZoom::FULL));

    assert!(presenter.set_target_zoom(T, zoom(200)));
    assert!(
        !presenter.set_target_zoom(T, zoom(200)),
        "同じ値は変わらない"
    );
    assert_eq!(presenter.target_zoom(T), Some(zoom(200)));
    assert_eq!(
        presenter.applied_ratio(T),
        Some(ScaleRatio::ONE),
        "渡すだけでは描き直さない"
    );
    show_ok(&mut presenter, &mut world, T, 0);
    paint_screen(&mut world);

    let two = ScaleRatio::new(2, 1);
    assert_eq!(presenter.applied_ratio(T), two);
    assert_eq!(presenter.applied_scale(T), Some(2.0));
    for (sx, sy) in [(2, 2), (12, 8), (30, 4), (50, 10), (70, 12), (79, 15)] {
        let want = name_at(&mut world100, &p100, T, sx, sy).map(str::to_owned);
        let hit = presenter.hit_region_client(&world, T, 2 * sx, 2 * sy);
        assert_eq!(hit.surface_point, (sx, sy), "surface ({sx},{sy})");
        assert_eq!(hit.region.map(str::to_owned), want, "surface ({sx},{sy})");
    }
}

#[test]
fn set_zoom_on_unattached_target_is_refused() {
    let mut presenter = EmoPresenter::new();
    assert!(!presenter.set_target_zoom(T, zoom(50)));
    assert_eq!(presenter.target_zoom(T), None);
}

#[test]
fn replacement_keeps_zoom_and_first_show_record_has_no_before() {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    attach_and_show_hit_target(&mut presenter, &mut world, T, 96);
    presenter.set_target_zoom(T, zoom(200));
    show_ok(&mut presenter, &mut world, T, 1000);
    presenter.take_scale_changes();

    let (emo_world, atlas, _) = build_target_assets(3, 2, 0x52);
    let (tx, rx) = reply_channel::<PresentOutcome>();
    presenter.apply(
        &mut world,
        PresentCommand::ReplaceTarget {
            target: T,
            emo_world: Box::new(emo_world),
            atlas,
            author_dpi: 96,
            show: None,
            reply: Some(tx),
        },
    );
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(10)),
        Ok(Ok(()))
    ));
    assert_eq!(presenter.target_zoom(T), Some(zoom(200)));
    assert!(
        presenter.take_scale_changes().is_empty(),
        "差し替え自体は記録を出さない"
    );

    show_ok(&mut presenter, &mut world, T, 1000);
    assert_eq!(presenter.applied_ratio(T), ScaleRatio::new(2, 1));
    let changes = presenter.take_scale_changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].before, None,
        "起点は捨てるので前の無い記録が 1 件だけ"
    );
}
