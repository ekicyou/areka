//! 当たり判定の入口が、子から持ち込んだ領域の列で判定することの檻
//!
//! 入れ子の検体（`areka-emo-compose/tests/fixtures/surface-nesting/`）の親 B（surface1）は自分の
//! 領域を持たず、子 10 を (90,50) に置く。子 10 の Head（0,0〜20,10）と Eye（5,0〜15,10・後ろ＝手前）は
//! 親の (90,50)〜(110,60) と (95,50)〜(105,60) へ持ち込まれる。転記のままの列（`SurfaceMaster.collisions`）
//! で判定していれば、親 B ではどの点も `None` になる。
//!
//! 親 A（surface0）は Eye が親の Head の下に隠れるので点の確かめには使わない。
//! 実 GPU の World で親 B を実際に表示して判定する。

use super::super::test_support::{
    attach_and_show, bake_world, gradient, load_hit_shell, make_world_with_gpu, paint_screen,
    show_ok, spawn_window_with_dpi, straight_image,
};
use super::super::{EmoPresenter, ScaleRatio, TargetId, World};

use areka_parsers::shell::parse;

const FIXTURE: &str =
    include_str!("../../areka-emo-compose/tests/fixtures/surface-nesting/surfaces.txt");

/// 検体の親 B（surface1）を実 GPU の World で表示して画面へ描き、窓の DPI から実適用 k を得た presenter。
fn presenter_showing_parent_b(dpi: u16) -> (World, EmoPresenter) {
    let mut world = make_world_with_gpu();
    let window = spawn_window_with_dpi(&mut world, dpi);
    let images = [
        ("body.png", 100, 200),
        ("eye.png", 20, 10),
        ("eye_closed.png", 20, 10),
        ("part.png", 10, 10),
        ("mouth.png", 16, 8),
        ("mouth_open.png", 16, 8),
        ("surface2.png", 100, 200),
        ("surface11.png", 12, 12),
    ]
    .into_iter()
    .map(|(name, w, h)| (name, w, h, gradient(w, h, 0x33)))
    .collect();
    let (emo_world, atlas) = bake_world(parse(FIXTURE), images);
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(TargetId(0), window, emo_world, atlas, 96);
    show_ok(&mut presenter, &mut world, TargetId(0), 1);
    paint_screen(&mut world);
    (world, presenter)
}

/// 拡大率 1: 窓の座標＝サーフェスの座標。子の Eye・Head が子を置いた位置で引ける。
#[test]
fn client_hit_returns_child_region_names_at_scale_1() {
    let (world, presenter) = presenter_showing_parent_b(96);
    for (x, y, want) in [
        (100, 55, Some("Eye")), // Eye と Head の重なり（Eye が後ろ＝手前）
        (92, 55, Some("Head")), // Head だけ
        (5, 5, None),           // 親 B は自分の領域を持たない
    ] {
        let hit = presenter.hit_region_client(&world, TargetId(0), x, y);
        assert_eq!(hit.region, want, "client=({x},{y})");
        assert_eq!(hit.surface_point, (x, y), "k=1 は素通し");
    }
}

/// 拡大率 2: 窓の座標を ÷2 してから持ち込み済みの列で判定する。
/// 期待値は定数（縮約は画素中心逆写像 `floor((2v+1)/4)`: 200→100・110→55・184→92・10→5）。
#[test]
fn client_hit_returns_child_region_names_at_scale_2() {
    let k2 = ScaleRatio::new(2, 1).expect("2/1 は構築可能");
    let (world, presenter) = presenter_showing_parent_b(192);
    assert_eq!(presenter.applied_ratio(TargetId(0)), Some(k2));
    for (cx, cy, want, point) in [
        (200, 110, Some("Eye"), (100, 55)),
        (184, 110, Some("Head"), (92, 55)),
        (10, 10, None, (5, 5)),
    ] {
        let hit = presenter.hit_region_client(&world, TargetId(0), cx, cy);
        assert_eq!(hit.region, want, "client=({cx},{cy})");
        assert_eq!(hit.surface_point, point, "client=({cx},{cy})");
    }
}

/// 非対称のマスク（上の 1 行と左の 1 列）と矩形を持つ 8×8 の面 1 を、面 0 が
/// 横 3 倍・縦 2 倍で 1 つは (10,4) に、1 つは上下左右を裏返して (40,4) に置く。
/// 画面の全画素を引き、置き先の内側と外側を辺ごとに確かめる。
#[test]
fn stretched_and_mirrored_nested_regions_hit_to_the_pixel() {
    let mask = straight_image(4, 4, |x, y| {
        if x == 0 || y == 0 {
            [0, 0, 255, 255]
        } else {
            [255, 0, 0, 255]
        }
    });
    let body = "element0,overlay,surface0.png,0,0\n\
        element1,overlay,1,10,4,--scaling,300%,200%\n\
        element2,overlay,1,40,4,--scaling,-300%,-200%\n}\nsurface1\n{\n\
        element0,overlay,part.png,0,0\n\
        collisionex0,G,region,mask.png,255,0,0\n\
        collision1,5,5,7,8,R\n";
    let (emo_world, atlas) = load_hit_shell(
        body,
        (80, 24, gradient(80, 24, 0x15)),
        vec![
            ("part.png", straight_image(8, 8, |_, _| [9, 9, 9, 255])),
            ("mask.png", mask),
        ],
    );
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    attach_and_show(
        &mut presenter,
        &mut world,
        TargetId(0),
        (emo_world, atlas),
        0,
        96,
    );
    paint_screen(&mut world);

    // (名前, x の範囲, y の範囲)。
    let parts = [
        ("G", 10..22, 4..6),
        ("G", 10..13, 4..12),
        ("R", 25..31, 14..20),
        ("G", 52..64, 18..20),
        ("G", 61..64, 12..20),
        ("R", 43..49, 4..10),
    ];
    for y in 0..24 {
        for x in 0..80 {
            let want = parts
                .iter()
                .find(|(_, xs, ys)| xs.contains(&x) && ys.contains(&y))
                .map(|p| p.0);
            let hit = presenter.hit_region_client(&world, TargetId(0), x, y);
            assert_eq!(hit.region, want, "client=({x},{y})");
        }
    }
}
