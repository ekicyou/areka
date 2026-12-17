//! 表示倍率を渡す口と差し替えでの引き継ぎの檻（GPU）。
//!
//! | 檻 | 固定する性質 |
//! |---|---|
//! | 渡して描き直す | 絵の倍率・当たり判定・読み戻しの倍率が同じ値になる |
//! | 同じ絵の所をさわる | 倍率に関わらず同じ名前と同じ絵の上の座標 |
//! | 差し替え | 表示倍率が残り、最初の表示の記録は前の値を持たない（イベントにならない） |
//! | 見えていない間の大きさ | 窓の大きさだけが変わり、表示も倍率の記録も変わらない |
//! | 大きさを確かめ直す | 先に合わせた大きさを答え、差し替えでも残り、表示の成立で消える |
//! | 先に合わせた後の表示 | 前の大きさとして先に合わせた大きさと比べ、窓の大きさの要求を出す |

use std::time::Duration;

use super::test_support::{
    attach_and_show_hit_target, build_target_assets, five_shapes_assets, hide_ok,
    make_world_with_gpu, name_at, paint_screen, set_window_dpi, show_ok, spawn_window_with_dpi,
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

fn shown_then_hidden(world: &mut World, presenter: &mut EmoPresenter, dpi: u16) -> Entity {
    let window = spawn_window_with_dpi(world, dpi);
    let (e, a, _) = build_target_assets(6, 5, 0x71);
    presenter.attach_target(T, window, e, a, 96);
    show_ok(presenter, world, T, 1000);
    presenter.take_pending_resize(T);
    presenter.take_scale_changes();
    hide_ok(presenter, world, T);
    window
}

#[test]
fn hidden_resize_changes_window_size_only_and_stays_hidden() {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = shown_then_hidden(&mut world, &mut presenter, 96);
    assert_eq!(
        world.get::<NativeExtent>(window),
        Some(&NativeExtent { w: 6, h: 5 }),
        "表示の成立で窓に元の大きさが載る"
    );

    presenter.set_target_zoom(T, zoom(200));
    assert_eq!(presenter.resize_hidden(&world, T), Some((12, 10)));

    assert_eq!(presenter.target_visible(T), Some(false), "見えないまま");
    assert_eq!(presenter.applied_ratio(T), Some(ScaleRatio::ONE));
    assert!(presenter.take_scale_changes().is_empty());
    assert_eq!(presenter.take_pending_resize(T), None);
}

#[test]
fn hidden_resize_refuses_visible_target() {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 96);
    let (e, a, _) = build_target_assets(6, 5, 0x71);
    presenter.attach_target(T, window, e, a, 96);
    show_ok(&mut presenter, &mut world, T, 1000);
    presenter.set_target_zoom(T, zoom(200));
    assert_eq!(presenter.resize_hidden(&world, T), None);
    assert_eq!(presenter.target_physical_size(T), Some((6, 5)));
}

#[test]
fn hidden_resize_without_native_extent_answers_none() {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = spawn_window_with_dpi(&mut world, 96);
    let (e, a, _) = build_target_assets(6, 5, 0x73);
    presenter.attach_target(T, window, e, a, 96);
    presenter.set_target_zoom(T, zoom(200));
    assert_eq!(presenter.resize_hidden(&world, T), None);
}

#[test]
fn rechecked_size_after_hidden_resize_does_not_revert() {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    shown_then_hidden(&mut world, &mut presenter, 96);
    presenter.set_target_zoom(T, zoom(200));
    presenter.resize_hidden(&world, T);
    assert_eq!(presenter.target_physical_size(T), Some((12, 10)));

    let (emo_world, atlas, _) = build_target_assets(6, 5, 0x52);
    presenter.apply(
        &mut world,
        PresentCommand::ReplaceTarget {
            target: T,
            emo_world: Box::new(emo_world),
            atlas,
            author_dpi: 96,
            show: None,
            reply: None,
        },
    );
    assert_eq!(
        presenter.target_physical_size(T),
        Some((12, 10)),
        "差し替えでも先に合わせた大きさが残る"
    );

    presenter.set_target_zoom(T, zoom(100));
    show_ok(&mut presenter, &mut world, T, 1000);
    assert_eq!(
        presenter.target_physical_size(T),
        Some((6, 5)),
        "表示の成立で控えは消え、表示した大きさを答える"
    );
}

#[test]
fn show_after_hidden_resize_compares_with_resized_window() {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = shown_then_hidden(&mut world, &mut presenter, 192);
    assert_eq!(presenter.target_physical_size(T), Some((12, 10)));

    presenter.set_target_zoom(T, zoom(200));
    assert_eq!(presenter.resize_hidden(&world, T), Some((24, 20)));

    set_window_dpi(&mut world, window, 96);
    show_ok(&mut presenter, &mut world, T, 1000);
    assert_eq!(presenter.applied_ratio(T), ScaleRatio::new(2, 1));
    assert_eq!(
        presenter.take_pending_resize(T),
        Some((12, 10)),
        "窓は先に 24x20 へ合わせてあるので、元の 12x10 と同じでも要求を出す"
    );
}
