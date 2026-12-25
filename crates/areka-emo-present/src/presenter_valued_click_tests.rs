//! 大きさ・不透明度・後から当てた値を掛けて描いた絵の、全部の画素の答え（クリックが当たるか・当たりの名前）。
//!
//! 期待は、見えているはずの絵の矩形と、`collision*` に書いた矩形の 2 つから点ごとに決める。

use areka_emo_compose::{ComposeMode, Crop, Look, PathStep, PicturePath};
use areka_parsers::shell::parse;
use wintf::ecs::{InsetsPx, SurfaceInsets, hit_test};

use super::test_support::{
    bake_world, hit_generation, load_hit_shell, make_world_with_gpu, mount_entities, paint_screen,
    screen_point, show_ok, solid, spawn_window_with_dpi,
};
use super::*;

const T: TargetId = TargetId(0);
const W: u32 = 32;
const H: u32 = 20;
/// 左・上・右・下（右と下は含まない）。
type Rect = [u32; 4];
/// 8×6 の `box.png` を (8, 6) に置いた範囲。
const BOX: Rect = [8, 6, 16, 12];
/// 名前の範囲。`N` は [`BOX`] と同じ、`M` はその右下。
const NAMES: [(&str, Rect); 2] = [("N", BOX), ("M", [18, 10, 26, 18])];
/// 透けた地。
const CLEAR: &str = "overlay,clear.png,0,0";
/// 不透明な地。
const GROUND: &str = "overlay,ground.png,0,0";

fn within([l, t, r, b]: Rect, (x, y): (u32, u32)) -> bool {
    (l..r).contains(&x) && (t..b).contains(&y)
}

struct Stage {
    world: World,
    presenter: EmoPresenter,
    window: Entity,
    /// サーフェスの 1 画素が画面で占める画素の数（1 辺）。
    zoom: u32,
}

impl Stage {
    fn new(mode: ComposeMode, rows: &[&str]) -> Self {
        Self::zoomed(mode, rows, 1)
    }

    fn zoomed(mode: ComposeMode, rows: &[&str], zoom: u32) -> Self {
        let elements: String = (0..)
            .zip(rows)
            .map(|(i, row)| format!("element{i},{row}\n"))
            .collect();
        let [(n, [nl, nt, nr, nb]), (m, [ml, mt, mr, mb])] = NAMES;
        let shell = parse(&format!(
            "charset,UTF-8\nsurface0\n{{\n{elements}collision0,{nl},{nt},{nr},{nb},{n}\n\
             collisionex1,{m},rect,{ml},{mt},{mr},{mb}\n}}\n"
        ));
        let (mut emo_world, atlas) = bake_world(
            shell,
            vec![
                ("clear.png", W, H, vec![0; (W * H * 4) as usize]),
                ("ground.png", W, H, solid(W, H, [0, 90, 0])),
                ("box.png", 8, 6, solid(8, 6, [200, 0, 0])),
            ],
        );
        emo_world.set_compose_mode(mode);
        let mut world = make_world_with_gpu();
        let mut presenter = EmoPresenter::new();
        let window = spawn_window_with_dpi(&mut world, 96 * zoom as u16);
        presenter.attach_target(T, window, emo_world, atlas, 96);
        show_ok(&mut presenter, &mut world, T, 0);
        Self {
            world,
            presenter,
            window,
            zoom,
        }
    }

    /// 対象（根からの段）に値を当てる。組に無い対象の値は外れる。
    fn set(&mut self, looks: &[(&[PathStep], Look)]) {
        let looks = looks
            .iter()
            .map(|&(steps, look)| {
                let path = PicturePath {
                    root: 0,
                    steps: steps.to_vec(),
                };
                assert!(self.presenter.picture_size(T, &path).is_some(), "{path:?}");
                (path, look)
            })
            .collect();
        self.presenter
            .set_target_looks(&mut self.world, T, &looks)
            .expect("値を当てられる");
    }

    /// 描いてから全部の画素を引き、`seen` の点だけが当たり、当たる点だけが書いた範囲の名前を答えることを確かめる。
    fn assert_answers(&mut self, what: &str, seen: impl Fn((u32, u32)) -> bool) {
        paint_screen(&mut self.world);
        let surface = self.presenter.targets[&T]
            .mount
            .as_ref()
            .expect("装着済み")
            .surface_entity();
        let zoom = self.zoom;
        for client in (0..H * zoom).flat_map(|y| (0..W * zoom).map(move |x| (x, y))) {
            let at = (client.0 / zoom, client.1 / zoom);
            let point = screen_point(&self.world, surface, client.0, client.1);
            let clicked = hit_test(&self.world, self.window, point).is_some();
            let (x, y) = (i64::from(client.0), i64::from(client.1));
            let name = self
                .presenter
                .hit_region_client(&self.world, T, x, y)
                .region;
            let covering = NAMES.iter().find(|(_, rect)| within(*rect, at));
            let want = (seen(at), covering.map(|n| n.0).filter(|_| seen(at)));
            assert_eq!((clicked, name), want, "{what}: {client:?}");
        }
    }
}

const BOX_ROW: &[PathStep] = &[PathStep::Element { number: 1, nth: 0 }];
const WHOLE: &[PathStep] = &[];

fn moved(x: f32, y: f32) -> Look {
    Look {
        translate: (x, y),
        ..Look::default()
    }
}

fn faded(opacity: f32) -> Look {
    Look {
        opacity,
        ..Look::default()
    }
}

fn scaled(x: f32, y: f32) -> Look {
    Look {
        scale: (x, y),
        ..Look::default()
    }
}

fn cropped([left, top, right, bottom]: [f32; 4]) -> Look {
    Look {
        crop: Some(Crop {
            left,
            top,
            right,
            bottom,
        }),
        ..Look::default()
    }
}

/// 描いたら絵が範囲を持たなくなる値。
fn emptied() -> [(&'static str, Look); 3] {
    [
        ("横の倍率 0", scaled(0.0, 1.0)),
        ("縦の倍率 0", scaled(1.0, 0.0)),
        ("空の切り抜き", cropped([3.0, 0.0, 3.0, 6.0])),
    ]
}

#[test]
fn a_written_alpha_is_hit_from_one_half_up() {
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        let left = "overlay,box.png,8,6,--alpha,127";
        let right = "overlay,box.png,18,10,--alpha,128";
        Stage::new(mode, &[CLEAR, left, right])
            .assert_answers(&format!("{mode:?}"), |at| within([18, 10, 26, 16], at));
    }
}

#[test]
fn an_invisible_picture_passes_clicks_but_not_through_the_picture_below() {
    let hidden = "overlay,box.png,8,6,--alpha,0";
    Stage::new(ComposeMode::U8, &[CLEAR, hidden]).assert_answers("透けた地", |_| false);
    let below = "overlay,box.png,12,8";
    Stage::new(ComposeMode::U8, &[CLEAR, below, hidden])
        .assert_answers("下の絵", |at| within([12, 8, 20, 14], at));
}

#[test]
fn a_place_erased_by_reduce_passes_clicks() {
    for (options, kept) in [
        ("", Some(BOX)),
        (",--alpha,128", Some(BOX)),
        (",--alpha,127", None),
        (",--alpha,0", None),
        (",--scaling,200%,200%", Some([8, 6, 24, 18])),
    ] {
        let row = format!("reduce,box.png,8,6{options}");
        Stage::new(ComposeMode::U8, &[GROUND, &row])
            .assert_answers(&row, |at| kept.is_some_and(|rect| within(rect, at)));
    }
}

#[test]
fn a_scaled_picture_is_hit_where_it_is_drawn_and_names_stay_where_written() {
    for (options, seen) in [
        ("200%,200%", Some([8, 6, 24, 18])),
        ("-200%,200%,--alpha,128", Some([8, 6, 24, 18])),
        ("200%,200%,--alpha,127", None),
        ("50%,50%", Some([8, 6, 12, 9])),
    ] {
        let row = format!("overlay,box.png,8,6,--scaling,{options}");
        Stage::new(ComposeMode::U8, &[CLEAR, &row])
            .assert_answers(&row, |at| seen.is_some_and(|rect| within(rect, at)));
    }
}

/// 値を替えるたびに同じ点を引き直すので、前の絵の控えが答えれば赤になる。
#[test]
fn a_changed_picture_is_hit_where_it_is_now_and_not_where_it_was() {
    let turned = Look {
        rotate: 90.0,
        ..Look::default()
    };
    let cases: [(&str, &[PathStep], Look, Rect); 7] = [
        ("元と重なるずれ", BOX_ROW, moved(4.0, 2.0), [12, 8, 20, 14]),
        ("別の名前の上", BOX_ROW, moved(10.0, 4.0), [18, 10, 26, 16]),
        ("名前の無い所", BOX_ROW, moved(-8.0, -6.0), [0, 0, 8, 6]),
        ("外形の端", BOX_ROW, moved(20.0, 0.0), [28, 6, 32, 12]),
        ("倍率", BOX_ROW, scaled(2.0, 2.0), [4, 3, 20, 15]),
        ("回転", BOX_ROW, turned, [9, 5, 15, 13]),
        ("全体のずれ", WHOLE, moved(4.0, 2.0), [12, 8, 20, 14]),
    ];
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        let mut stage = Stage::new(mode, &[CLEAR, "overlay,box.png,8,6"]);
        stage.assert_answers("値の前", |at| within(BOX, at));
        let painted = hit_generation(&stage.presenter, T);
        for (what, steps, look, seen) in cases {
            stage.set(&[(steps, look)]);
            stage.assert_answers(&format!("{mode:?} {what}"), |at| within(seen, at));
        }
        stage.set(&[(BOX_ROW, cropped([2.0, 1.0, 5.0, 4.0]))]);
        stage.assert_answers("切り抜き", |at| within([10, 7, 13, 10], at));
        stage.set(&[]);
        stage.assert_answers("値を外した後", |at| within(BOX, at));
        assert_eq!(hit_generation(&stage.presenter, T), painted);
    }
}

#[test]
fn a_changed_picture_is_hit_where_it_is_on_a_doubled_screen() {
    let cases: [(&str, &[PathStep], Look, Rect); 4] = [
        ("ずれ", BOX_ROW, moved(10.0, 4.0), [18, 10, 26, 16]),
        ("倍率", BOX_ROW, scaled(2.0, 2.0), [4, 3, 20, 15]),
        (
            "切り抜き",
            BOX_ROW,
            cropped([2.0, 1.0, 5.0, 4.0]),
            [10, 7, 13, 10],
        ),
        ("全体のずれ", WHOLE, moved(4.0, 2.0), [12, 8, 20, 14]),
    ];
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        let mut stage = Stage::zoomed(mode, &[CLEAR, "overlay,box.png,8,6"], 2);
        stage.assert_answers("値の前", |at| within(BOX, at));
        for (what, steps, look, seen) in cases {
            stage.set(&[(steps, look)]);
            stage.assert_answers(&format!("{mode:?} {what}"), |at| within(seen, at));
        }
    }
}

#[test]
fn an_opacity_put_later_is_hit_from_one_half_up() {
    for mode in [ComposeMode::U8, ComposeMode::F16] {
        let mut stage = Stage::new(mode, &[CLEAR, "overlay,box.png,8,6"]);
        for steps in [BOX_ROW, WHOLE] {
            for (level, hit) in [(128.0, true), (127.0, false), (255.0, true), (0.0, false)] {
                stage.set(&[(steps, faded(level / 255.0))]);
                stage.assert_answers(&format!("{mode:?} {steps:?} {level}"), |at| {
                    hit && within(BOX, at)
                });
            }
        }
    }
}

#[test]
fn a_picture_that_vanished_leaves_the_answer_to_what_is_below() {
    let below = [12, 8, 20, 14];
    let rows = [CLEAR, "overlay,box.png,8,6", "overlay,box.png,12,8"];
    let mut stage = Stage::new(ComposeMode::U8, &rows);
    let top: &[PathStep] = &[PathStep::Element { number: 2, nth: 0 }];
    for (what, look) in emptied().into_iter().chain([("透過度 0", faded(0.0))]) {
        stage.set(&[]);
        stage.assert_answers("値の前", |at| within(BOX, at) || within(below, at));
        stage.set(&[(top, look)]);
        stage.assert_answers(what, |at| within(BOX, at));
        stage.set(&[(top, look), (BOX_ROW, look)]);
        stage.assert_answers(what, |_| false);
        stage.set(&[(WHOLE, look)]);
        stage.assert_answers(what, |_| false);
    }
}

/// 透けた `replace` は今在る範囲の下を消し、範囲の無い `replace` は何も消さない。`reduce` はどちらでも下の全部を消す。
#[test]
fn a_vanished_picture_passes_clicks_only_where_its_method_erases() {
    let mut replace = Stage::new(ComposeMode::U8, &[GROUND, "replace,box.png,8,6"]);
    let mut reduce = Stage::new(ComposeMode::U8, &[GROUND, "reduce,box.png,8,6"]);
    let gone = Look {
        opacity: 0.0,
        ..moved(10.0, 4.0)
    };
    for (what, look, hole) in [
        ("透過度 0", faded(0.0), Some(BOX)),
        ("動いて透過度 0", gone, Some([18, 10, 26, 16])),
    ]
    .into_iter()
    .chain(emptied().map(|(what, look)| (what, look, None)))
    {
        replace.set(&[(BOX_ROW, look)]);
        replace.assert_answers(what, |at| !hole.is_some_and(|rect| within(rect, at)));
        reduce.set(&[]);
        reduce.assert_answers("値の前", |at| within(BOX, at));
        reduce.set(&[(BOX_ROW, look)]);
        reduce.assert_answers(what, |_| false);
    }
}

/// 外形の外では、名前の範囲が書いてあっても名前は無く座標だけを答え、内側の答えは余白で変わらない。
#[test]
fn a_picture_beyond_the_outline_is_hit_without_a_name() {
    const W: u32 = 12;
    const H: u32 = 8;
    // 原寸の幅。4 辺とも違い、長いほうの一辺（12）を越えないので減らされない。
    const MARGIN: OverflowMargin = OverflowMargin {
        left: 11,
        top: 9,
        right: 7,
        bottom: 10,
    };
    let look = |alpha: f32| Look {
        translate: (-4.0, 3.0),
        opacity: alpha / 255.0,
        ..Look::default()
    };
    let everywhere = "collisionex0,N,rect,-40,-40,80,80\n";
    for (dpi, percent, alpha) in [
        (96, (100.0, 100.0), 128.0),
        (96, (100.0, 100.0), 127.0),
        (96, (-100.0, 100.0), 128.0),
        // 拡大すると縁の画素が半端に覆われて薄くなるので、不透明な絵で見る。
        (192, (100.0, 100.0), 255.0),
        (120, (100.0, 100.0), 255.0),
        (192, (-100.0, -100.0), 255.0),
    ] {
        let what = format!("{dpi} {percent:?} {alpha}");
        let face = (W, H, solid(W, H, [0, 90, 0]));
        let (emo, atlas) = load_hit_shell(everywhere, face, Vec::new());
        let mut world = make_world_with_gpu();
        let mut presenter = EmoPresenter::new();
        let window = spawn_window_with_dpi(&mut world, dpi);
        presenter.attach_target(T, window, emo, atlas, 96);
        presenter.set_target_tag_scale(T, TagScale::from_percent(percent.0, percent.1).unwrap());
        show_ok(&mut presenter, &mut world, T, 0);
        let whole = PicturePath {
            root: 0,
            steps: Vec::new(),
        };
        presenter
            .set_target_looks(&mut world, T, &[(whole, look(alpha))].into())
            .expect("値を当てられる");
        paint_screen(&mut world);

        let surface = mount_entities(&presenter, T).0;
        let origin = screen_point(&world, surface, 0, 0);
        let (w, h) = presenter.target_physical_size(T).expect("表示中");
        let (w, h) = (i64::from(w), i64::from(h));
        let give = |presenter: &mut EmoPresenter, world: &mut World, margin| {
            let used = presenter.set_target_overflow(world, T, margin);
            assert_eq!(used.expect("余白を渡せる"), margin, "{what}");
            paint_screen(world);
        };
        // 画面の物理の幅は倍率と裏返しで変わるので、描画面に書かれた値を読む。
        give(&mut presenter, &mut world, MARGIN);
        let InsetsPx {
            left,
            top,
            right,
            bottom,
        } = world.get::<SurfaceInsets>(surface).expect("余白の部品").0;
        let [left, top, right, bottom] = [left, top, right, bottom].map(i64::from);
        give(&mut presenter, &mut world, OverflowMargin::default());

        // 答えが変わりうる列と行は、境とその 1 つ手前だけ。境は余白の端・外形の端・ずらした絵の端。
        let lines = |borders: [i64; 8], range: std::ops::Range<i64>| {
            let mut out: Vec<i64> = borders.iter().flat_map(|&b| [b - 1, b]).collect();
            out.sort_unstable();
            out.dedup();
            out.retain(|v| range.contains(v));
            out
        };
        let (kx, ky) = (
            |n: i64| (n * w).div_euclid(12),
            |n: i64| (n * h).div_euclid(8),
        );
        let xs = lines(
            [-left, 0, w, w + right, kx(-4), kx(8), kx(4), kx(16)],
            -(left + 3)..w + right + 3,
        );
        let ys = lines(
            [-top, 0, h, h + bottom, ky(3), ky(11), ky(-3), ky(5)],
            -(top + 3)..h + bottom + 3,
        );
        let answers = |presenter: &EmoPresenter, world: &World| {
            let mut out = Vec::new();
            for &y in &ys {
                for &x in &xs {
                    let point = wintf::ecs::PointF::new(origin.x + x as f32, origin.y + y as f32);
                    let hit = presenter.hit_region_client(world, T, x, y);
                    let name = hit.region.map(str::to_owned);
                    let clicked = hit_test(world, window, point).is_some();
                    out.push(((x, y), clicked, name, hit.surface_point));
                }
            }
            out
        };
        let plain = answers(&presenter, &world);
        give(&mut presenter, &mut world, MARGIN);
        let wide = answers(&presenter, &world);

        let mut beyond = 0;
        for (before, after) in plain.iter().zip(&wide) {
            let ((x, y), clicked, name, (sx, sy)) = after;
            assert_eq!((*sx, *sy), before.3, "{what}: 座標は余白で変わらない");
            if (0..w).contains(x) && (0..h).contains(y) {
                assert_eq!(after, before, "{what}: 内側");
                assert_eq!(name.is_some(), *clicked, "{what}: ({x}, {y})");
                continue;
            }
            assert!(!before.1 && before.2.is_none(), "{what}: 余白の前");
            assert_eq!(*name, None, "{what}: 外の ({x}, {y})");
            let native = (0..i64::from(W)).contains(sx) && (0..i64::from(H)).contains(sy);
            assert!(!native, "{what}: ({x}, {y}) → ({sx}, {sy})");
            let shown = (-left..w + right).contains(x) && (-top..h + bottom).contains(y);
            // 125% ではずらした絵の縁が画素の途中に載るので、点ごとの期待は整数倍だけで見る。
            if dpi != 120 {
                let moved =
                    (0..i64::from(W)).contains(&(sx + 4)) && (0..i64::from(H)).contains(&(sy - 3));
                let want = shown && moved && alpha >= 128.0;
                assert_eq!(*clicked, want, "{what}: ({x}, {y})");
            }
            beyond += u32::from(*clicked);
        }
        assert_eq!(beyond > 0, alpha >= 128.0, "{what}: 較正 {beyond}");
    }
}
