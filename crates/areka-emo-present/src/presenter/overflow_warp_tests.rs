//! 余白へはみ出した絵の画素を、画面の入れ物の全体を読み戻して確かめる（窓は出さない・GPU）。

use areka_emo_compose::{BindSet, Crop, Look, PathStep, PatternState, PicturePath};
use areka_parsers::shell::parse;
use bevy_ecs::system::SystemState;
use wintf::ecs::{SurfaceImage, SurfaceInsets, SurfaceReadback};

use super::super::test_support::{
    bake_world, gradient, make_world_with_gpu, mount_entities, paint_screen, pattern_overlay_at,
    set_window_dpi, show_with_ok, solid, spawn_window_with_dpi,
};
use super::*;

pub(super) const T: TargetId = TargetId(0);
/// 外形と同じ大きさに余白の分を足して描く、比べる相手。
const REFERENCE: TargetId = TargetId(1);
pub(super) const W: u32 = 16;
pub(super) const H: u32 = 12;
pub(super) const MARGIN: OverflowMargin = OverflowMargin {
    left: 5,
    top: 4,
    right: 6,
    bottom: 3,
};
const BIG: (u32, u32) = (W + 5 + 6, H + 4 + 3);
pub(super) const NONE: OverflowMargin = OverflowMargin {
    left: 0,
    top: 0,
    right: 0,
    bottom: 0,
};
const BLUE: [u8; 3] = [200, 40, 10];
const GREEN: [u8; 3] = [10, 160, 30];

/// 面 0: 外形 16×12 に地・element の絵・着せ替えのまとまり。面 1: 面 0 を余白の分だけ広げた外形に置き直したもの。
fn shell_text() -> String {
    let face = |id: u32, clear: &str, x: i64, y: i64| {
        format!(
            "surface{id}\n{{\nelement0,overlay,{clear},0,0\nelement1,overlay,ground.png,{x},{y}\n\
             element2,blend-multiply,pic.png,{},{}\nanimation5.interval,bind\n\
             animation5.pattern0,overlay,30,0,{},{}\n}}\n",
            x + 4,
            y + 3,
            x + 6,
            y + 4,
        )
    };
    let plain = |id: u32, rows: &str| {
        format!("surface{id}\n{{\nelement0,overlay,clear.png,0,0\n{rows}}}\n")
    };
    [
        "charset,UTF-8\n".to_owned(),
        face(0, "clear.png", 0, 0),
        face(1, "big.png", 5, 4),
        plain(
            2,
            "element1,overlay,ground.png,0,0\nelement2,reduce,box.png,4,3\n",
        ),
        plain(3, "element1,overlay,box.png,-3,-2\n"),
        plain(
            4,
            "element1,overlay,black.png,0,0\nelement2,blend-dither,half.png,-3,-2\n\
             element3,blend-dither,half.png,8,6\n",
        ),
        plain(
            5,
            "element1,overlay,ground.png,0,0\nelement2,reduce,box.png,-12,3\n",
        ),
        plain(
            6,
            "element1,overlay,ground.png,0,0\nanimation7.interval,random,2\n\
             animation7.pattern0,overlay,32,100,14,10\n",
        ),
        "surface30\n{\nelement0,overlay,a.png,0,0\nelement1,overlay,b.png,3,2\n}\n".to_owned(),
        "surface32\n{\nelement0,overlay,box.png,0,0\n}\n".to_owned(),
    ]
    .concat()
}

/// 読み戻した画面の入れ物（乗算済み BGRA）。
#[derive(PartialEq)]
pub(super) struct Image {
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) bytes: Vec<u8>,
}

impl Image {
    pub(super) fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.w + x) * 4) as usize;
        self.bytes[i..i + 4].try_into().unwrap()
    }

    /// `rects`（左・上・右・下・色）を順に不透明で塗った絵。
    fn painted((w, h): (u32, u32), rects: &[([u32; 4], [u8; 3])]) -> Self {
        let bytes = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                rects
                    .iter()
                    .rev()
                    .find(|([l, t, r, b], _)| (*l..*r).contains(&x) && (*t..*b).contains(&y))
                    .map_or([0; 4], |(_, [b, g, r])| [*b, *g, *r, 255])
            })
            .collect();
        Self { w, h, bytes }
    }

    /// 透明でない画素の数を、条件に合う場所で数える。
    fn visible(&self, place: impl Fn(u32, u32) -> bool) -> usize {
        (0..self.h)
            .flat_map(|y| (0..self.w).map(move |x| (x, y)))
            .filter(|&(x, y)| place(x, y) && self.at(x, y)[3] != 0)
            .count()
    }
}

/// `got` の (x0, y0) から `want` の大きさを比べる。`skip` は見ない外周の画素の数、`slack` は画素ごとの許し。
pub(super) fn assert_near(
    what: &str,
    got: &Image,
    (x0, y0): (u32, u32),
    want: &Image,
    skip: u32,
    slack: impl Fn(u32, u32) -> u8,
) {
    for y in skip..want.h - skip {
        for x in skip..want.w - skip {
            let (g, w) = (got.at(x0 + x, y0 + y), want.at(x, y));
            assert!(
                g.iter().zip(w).all(|(g, w)| g.abs_diff(w) <= slack(x, y)),
                "{what} ({x}, {y}): 描いた {g:?}・期待 {w:?}"
            );
        }
    }
}

pub(super) fn assert_picture(what: &str, got: &Image, want: &Image, slack: u8) {
    assert_eq!((got.w, got.h), (want.w, want.h), "{what}: 大きさ");
    assert_near(what, got, (0, 0), want, 0, |_, _| slack);
}

pub(super) struct Stage {
    pub(super) world: World,
    pub(super) presenter: EmoPresenter,
    pub(super) windows: [Entity; 2],
}

impl Stage {
    pub(super) fn new() -> Self {
        let mut world = make_world_with_gpu();
        let mut presenter = EmoPresenter::new();
        let windows = [T, REFERENCE].map(|target| {
            let window = spawn_window_with_dpi(&mut world, 96);
            let half: Vec<u8> = [0, 0, 128, 128].repeat(48);
            let (emo, atlas) = bake_world(
                parse(&shell_text()),
                vec![
                    ("clear.png", W, H, vec![0; (W * H * 4) as usize]),
                    (
                        "big.png",
                        BIG.0,
                        BIG.1,
                        vec![0; (BIG.0 * BIG.1 * 4) as usize],
                    ),
                    ("ground.png", W, H, solid(W, H, GREEN)),
                    ("black.png", W, H, solid(W, H, [0; 3])),
                    ("box.png", 8, 6, solid(8, 6, BLUE)),
                    ("half.png", 8, 6, half),
                    ("pic.png", 8, 6, gradient(8, 6, 40)),
                    ("a.png", 4, 3, gradient(4, 3, 90)),
                    ("b.png", 4, 3, gradient(4, 3, 160)),
                ],
            );
            presenter.attach_target(target, window, emo, atlas, 96);
            window
        });
        Self {
            world,
            presenter,
            windows,
        }
    }

    fn show_frame(&mut self, target: TargetId, face: u32, frame: PatternState) {
        show_with_ok(
            &mut self.presenter,
            &mut self.world,
            target,
            face,
            BindSet::from_ids([5]),
            frame,
        );
    }

    pub(super) fn show(&mut self, target: TargetId, face: u32) {
        self.show_frame(target, face, PatternState::default());
    }

    pub(super) fn give(&mut self, m: OverflowMargin) {
        let used = self.presenter.set_target_overflow(&mut self.world, T, m);
        assert_eq!(used.unwrap(), m);
    }

    pub(super) fn look(&mut self, target: TargetId, face: u32, steps: &[PathStep], look: Look) {
        let path = PicturePath {
            root: face,
            steps: steps.to_vec(),
        };
        assert!(
            self.presenter.picture_size(target, &path).is_some(),
            "{path:?}"
        );
        self.presenter
            .set_target_looks(&mut self.world, target, &[(path, look)].into())
            .expect("値を当てられる");
    }

    pub(super) fn read(&mut self, target: TargetId) -> Image {
        paint_screen(&mut self.world);
        let (surface, _) = mount_entities(&self.presenter, target);
        let mut state = SystemState::<SurfaceReadback>::new(&mut self.world);
        match state
            .get(&self.world)
            .expect("SurfaceReadback")
            .read_all(surface)
        {
            SurfaceImage::Pixels {
                width,
                height,
                bytes,
            } => Image {
                w: width,
                h: height,
                bytes,
            },
            SurfaceImage::Unreadable => panic!("画面の入れ物が読めない"),
        }
    }

    fn margin_read(&mut self, m: OverflowMargin) -> Image {
        self.give(m);
        self.read(T)
    }

    /// 描画面に書いた物理の余白の左・上・右・下。
    fn written(&self) -> [u32; 4] {
        let (surface, _) = mount_entities(&self.presenter, T);
        let i = self.world.get::<SurfaceInsets>(surface).map(|i| i.0);
        let i = i.unwrap_or_default();
        [i.left, i.top, i.right, i.bottom].map(|v| v as u32)
    }
}

/// 対象の 3 種類。
pub(super) const TARGETS: [(&str, &[PathStep]); 3] = [
    ("element", &[PathStep::Element { number: 2, nth: 0 }]),
    ("まとまり", &[PathStep::Animation(5)]),
    ("全体", &[]),
];

/// 4 方向。外形から出るずれと、その側の余白の中かどうか。
pub(super) type Side = (
    &'static str,
    (f32, f32),
    fn(u32, u32, &Image, [u32; 4]) -> bool,
);
pub(super) const SIDES: [Side; 4] = [
    ("左", (-9.0, 0.0), |x, _, _, m| x < m[0]),
    ("上", (0.0, -7.0), |_, y, _, m| y < m[1]),
    ("右", (9.0, 0.0), |x, _, i, m| x >= i.w - m[2]),
    ("下", (0.0, 7.0), |_, y, i, m| y >= i.h - m[3]),
];

/// 値の 6 種類（ずれは 4 方向の分と重ねる）。2 つ目は傾くかどうか。
pub(super) fn values(steps: &[PathStep], translate: (f32, f32)) -> [(&'static str, bool, Look); 6] {
    let (w, h) = match steps.first() {
        Some(PathStep::Element { .. }) => (8.0, 6.0),
        Some(_) => (7.0, 5.0),
        None => (W as f32, H as f32),
    };
    let plain = Look {
        translate,
        ..Look::default()
    };
    let crop = Crop {
        left: 1.0,
        top: 1.0,
        right: w - 1.0,
        bottom: h - 1.0,
    };
    [
        ("ずれ", false, plain),
        (
            "倍率",
            false,
            Look {
                scale: (1.5, 1.5),
                ..plain
            },
        ),
        (
            "せん断",
            true,
            Look {
                skew: (20.0, 10.0),
                ..plain
            },
        ),
        (
            "回転",
            true,
            Look {
                rotate: 30.0,
                ..plain
            },
        ),
        (
            "不透明度",
            false,
            Look {
                opacity: 0.5,
                ..plain
            },
        ),
        (
            "切り抜き",
            false,
            Look {
                crop: Some(crop),
                ..plain
            },
        ),
    ]
}

/// 傾いたまとまりと全体は、作業用の絵を通して描く。
fn sheeted(steps: &[PathStep], tilted: bool) -> bool {
    tilted && !matches!(steps.first(), Some(PathStep::Element { .. }))
}

/// 画素の中心（表示の倍率 `k` で割る）が、せん断した矩形の縁から原寸 1.5 px 以内か。
fn near_tilted_edge(steps: &[PathStep], look: &Look, k: f32, x: u32, y: u32) -> bool {
    let (left, top, w, h) = if steps.is_empty() {
        (0.0, 0.0, W as f32, H as f32)
    } else {
        (6.0, 4.0, 7.0, 5.0)
    };
    let (tan_x, tan_y) = (
        look.skew.0.to_radians().tan(),
        look.skew.1.to_radians().tan(),
    );
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(sx, sy)| {
        let (dx, dy) = (sx * w / 2.0, sy * h / 2.0);
        (
            left + w / 2.0 + dx + tan_x * dy + look.translate.0,
            top + h / 2.0 + dy + tan_y * dx + look.translate.1,
        )
    });
    let (px, py) = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
    (0..4).any(|i| {
        let ((ax, ay), (bx, by)) = (corners[i], corners[(i + 1) % 4]);
        let (ex, ey) = (bx - ax, by - ay);
        let t = ((px - ax) * ex + (py - ay) * ey) / (ex * ex + ey * ey);
        let t = t.clamp(0.0, 1.0);
        (px - ax - t * ex).hypot(py - ay - t * ey) <= 1.5
    })
}

/// 作業用の絵は見せる範囲で大きさが変わり、せん断した縁のぼかしも変わる（24 は Intel Arc での実測から）。
fn edge_slack(steps: &[PathStep], look: Look, k: f32, base: u8) -> impl Fn(u32, u32) -> u8 {
    let skewed = sheeted(steps, look.skew != (0.0, 0.0));
    move |x, y| {
        if skewed && near_tilted_edge(steps, &look, k, x, y) {
            24
        } else {
            base
        }
    }
}

/// 全体の中心と切り抜きは外形の左上から数えるので、広げた面では余白の分だけ足す。
fn onto_reference(steps: &[PathStep], mut look: Look) -> Look {
    if steps.is_empty() {
        let (l, t) = (MARGIN.left as f32, MARGIN.top as f32);
        let (x, y) = look.center.unwrap_or((W as f32 / 2.0, H as f32 / 2.0));
        look.center = Some((x + l, y + t));
        if let Some(c) = &mut look.crop {
            (c.left, c.top, c.right, c.bottom) = (c.left + l, c.top + t, c.right + l, c.bottom + t);
        }
    }
    look
}

fn compare_with_a_wider_outline(through_sheet: bool) {
    let mut stage = Stage::new();
    stage.show(T, 0);
    stage.show(REFERENCE, 1);
    let sides = [MARGIN.left, MARGIN.top, MARGIN.right, MARGIN.bottom];
    for (target, steps) in TARGETS {
        for (side, translate, beyond) in SIDES {
            for (value, tilted, mut look) in values(steps, translate) {
                if sheeted(steps, tilted) != through_sheet {
                    continue;
                }
                if through_sheet {
                    // 縦横とも傾けると、逆行列の f32 の誤差で中の絵の縁が整数の画素から外れ、2 つの描き方で違う。
                    look.skew.1 = 0.0;
                }
                let what = format!("{target} {value} {side}");
                stage.look(T, 0, steps, look);
                stage.look(REFERENCE, 1, steps, onto_reference(steps, look));
                let want = stage.read(REFERENCE);
                assert_eq!((want.w, want.h), BIG);
                let seen = want.visible(|x, y| beyond(x, y, &want, sides));
                assert!(seen > 0, "{what}: 較正（余白に何も出ない）");
                assert_picture(&what, &stage.margin_read(MARGIN), &want, 1);

                // 余白 0 では入れ物が外形の大きさになり、外の画素は描かれない。
                let bare = stage.margin_read(NONE);
                assert_eq!((bare.w, bare.h), (W, H), "{what}");
                let slack = edge_slack(steps, look, 1.0, 1);
                assert_near(&what, &want, (MARGIN.left, MARGIN.top), &bare, 0, slack);
            }
        }
    }
}

#[test]
fn a_margin_shows_what_the_same_picture_shows_inside_a_wider_outline() {
    compare_with_a_wider_outline(false);
}

#[test]
fn a_group_rotated_or_skewed_along_one_axis_shows_the_same_as_inside_a_wider_outline() {
    compare_with_a_wider_outline(true);
}

fn compare_with_the_bare_outline(through_sheet: bool) {
    let mut stage = Stage::new();
    stage.show(T, 0);
    for dpi in [96, 120, 144, 192] {
        set_window_dpi(&mut stage.world, stage.windows[0], dpi);
        stage.show(T, 0);
        for (target, steps) in TARGETS {
            for (side, translate, beyond) in SIDES {
                for (value, tilted, look) in values(steps, translate) {
                    if sheeted(steps, tilted) != through_sheet {
                        continue;
                    }
                    let what = format!("{dpi} {target} {value} {side}");
                    stage.look(T, 0, steps, look);
                    let bare = stage.margin_read(NONE);
                    let wide = stage.margin_read(MARGIN);
                    let m = stage.written();
                    assert_eq!(
                        (wide.w, wide.h),
                        (bare.w + m[0] + m[2], bare.h + m[1] + m[3]),
                        "{what}"
                    );
                    let seen = wide.visible(|x, y| beyond(x, y, &wide, m));
                    assert!(seen > 0, "{what}: 余白に何も出ない");
                    // 広げて描くと縁の画素に外の画素が混ざる。傾けた絵は丸めで 1 ずれる。
                    let skip = u32::from(dpi != 96);
                    let base = u8::from(tilted && (through_sheet || dpi >= 144));
                    let slack = edge_slack(steps, look, dpi as f32 / 96.0, base);
                    assert_near(&what, &wide, (m[0], m[1]), &bare, skip, slack);
                }
            }
        }
    }
}

#[test]
fn the_outline_stays_the_same_at_every_display_scale() {
    compare_with_the_bare_outline(false);
}

#[test]
fn the_outline_of_a_tilted_group_changes_only_along_its_skewed_edge_at_every_display_scale() {
    compare_with_the_bare_outline(true);
}

#[test]
fn a_mirrored_surface_takes_its_margin_to_the_other_side() {
    let mut stage = Stage::new();
    stage.show(T, 0);
    let look = Look {
        translate: (-9.0, -7.0),
        ..Look::default()
    };
    stage.look(T, 0, TARGETS[0].1, look);
    let plain = stage.margin_read(MARGIN);
    assert!(plain.visible(|x, y| x < MARGIN.left && y < MARGIN.top) > 0);
    let [l, t, r, b] = [MARGIN.left, MARGIN.top, MARGIN.right, MARGIN.bottom];
    for (percent, sides, flip) in [
        ((-100.0, 100.0), [r, t, l, b], (true, false)),
        ((100.0, -100.0), [l, b, r, t], (false, true)),
        ((-100.0, -100.0), [r, b, l, t], (true, true)),
    ] {
        let tag = TagScale::from_percent(percent.0, percent.1).unwrap();
        stage.presenter.set_target_tag_scale(T, tag);
        stage.show(T, 0);
        let got = stage.read(T);
        assert_eq!(stage.written(), sides, "{percent:?}");
        let bytes = (0..plain.h)
            .flat_map(|y| (0..plain.w).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                let x = if flip.0 { plain.w - 1 - x } else { x };
                let y = if flip.1 { plain.h - 1 - y } else { y };
                plain.at(x, y)
            })
            .collect();
        let want = Image {
            w: plain.w,
            h: plain.h,
            bytes,
        };
        assert_picture(&format!("{percent:?}"), &got, &want, 1);
    }
}

#[test]
fn a_resting_picture_beyond_the_outline_shows_only_on_sides_with_a_margin() {
    let mut stage = Stage::new();
    // 左上へはみ出した element定義の絵。
    stage.show(T, 3);
    let bare = Image::painted((W, H), &[([0, 0, 5, 4], BLUE)]);
    assert_picture("余白 0", &stage.read(T), &bare, 0);
    let left = OverflowMargin { left: 5, ..NONE };
    let want = Image::painted((W + 5, H), &[([2, 0, 10, 4], BLUE)]);
    assert_picture("左だけ", &stage.margin_read(left), &want, 0);
    let top = OverflowMargin { top: 4, ..NONE };
    let want = Image::painted((W, H + 4), &[([0, 2, 5, 8], BLUE)]);
    assert_picture("上だけ", &stage.margin_read(top), &want, 0);

    // 外形に数えないコマの、右と下へはみ出した絵。
    stage.give(NONE);
    stage.show_frame(T, 6, pattern_overlay_at(7, 32, 14, 10));
    let bare = Image::painted((W, H), &[([0, 0, W, H], GREEN), ([14, 10, W, H], BLUE)]);
    assert_picture("コマ 余白 0", &stage.read(T), &bare, 0);
    let right = OverflowMargin { right: 6, ..NONE };
    let want = Image::painted(
        (W + 6, H),
        &[([0, 0, W, H], GREEN), ([14, 10, 22, H], BLUE)],
    );
    assert_picture("右だけ", &stage.margin_read(right), &want, 0);
    let bottom = OverflowMargin { bottom: 3, ..NONE };
    let want = Image::painted(
        (W, H + 3),
        &[([0, 0, W, H], GREEN), ([14, 10, W, 15], BLUE)],
    );
    assert_picture("下だけ", &stage.margin_read(bottom), &want, 0);
}

#[test]
fn an_erasing_picture_erases_while_one_pixel_of_it_is_within_the_margin() {
    let mut stage = Stage::new();
    stage.show(T, 2);
    stage.give(MARGIN);
    let [l, t, r, b] = [MARGIN.left, MARGIN.top, MARGIN.right, MARGIN.bottom];
    let size = (W + l + r, H + t + b);
    let ground = Image::painted(size, &[([l, t, l + W, t + H], GREEN)]);
    let empty = Image::painted(size, &[]);
    // 8×6 の絵（外形の (4, 3)）が、見せる範囲に 1 画素だけ残るずれ。
    for (side, (x, y), (dx, dy)) in [
        ("左", (-16.0, 0.0), (-1.0, 0.0)),
        ("上", (0.0, -12.0), (0.0, -1.0)),
        ("右", (17.0, 0.0), (1.0, 0.0)),
        ("下", (0.0, 11.0), (0.0, 1.0)),
    ] {
        for (translate, want) in [((x, y), &empty), ((x + dx, y + dy), &ground)] {
            let look = Look {
                translate,
                ..Look::default()
            };
            stage.look(T, 2, TARGETS[0].1, look);
            assert_picture(&format!("{side} {translate:?}"), &stage.read(T), want, 0);
        }
    }
}

#[test]
fn dithered_dots_inside_the_outline_do_not_move_with_the_margin() {
    let mut stage = Stage::new();
    for (dpi, skip, slack) in [(96, 0, 0), (120, 1, 1)] {
        set_window_dpi(&mut stage.world, stage.windows[0], dpi);
        stage.show(T, 4);
        let out = Look {
            translate: (5.0, 4.0),
            ..Look::default()
        };
        stage.look(T, 4, &[PathStep::Element { number: 3, nth: 0 }], out);
        let bare = stage.margin_read(NONE);
        let wide = stage.margin_read(MARGIN);
        let m = stage.written();
        assert_eq!(
            (wide.w, wide.h),
            (bare.w + m[0] + m[2], bare.h + m[1] + m[3])
        );
        // 左上の絵が覆う所は、点と下の黒の両方が在る。
        let red = |dot: bool| {
            (1..4)
                .flat_map(|y| (1..5).map(move |x| (x, y)))
                .filter(|&(x, y)| (bare.at(x, y)[2] > 128) == dot)
                .count()
        };
        assert!(red(true) > 0 && red(false) > 0, "{dpi}: 点になっていない");
        for place in [
            wide.visible(|x, _| x < m[0]),
            wide.visible(|_, y| y < m[1]),
            wide.visible(|x, _| x >= wide.w - m[2]),
            wide.visible(|_, y| y >= wide.h - m[3]),
        ] {
            assert!(place > 0, "{dpi}: 余白に何も出ない");
        }
        assert_near(
            &format!("{dpi}"),
            &wide,
            (m[0], m[1]),
            &bare,
            skip,
            |_, _| slack,
        );
    }
}
