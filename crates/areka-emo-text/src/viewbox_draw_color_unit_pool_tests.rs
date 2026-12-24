//! 要る寸より大きい絵・使い直した続きの絵・切り出した字の絵の画素を、ちょうどの寸の新しい絵と比べる使い捨ての測り（実 GPU）。

use super::ink::{
    HOME, PLAIN, canvas_size, flips, ink_box, list_bounds, nudged, origin_at, outward, pieces,
    switches, turned_of,
};
use super::probes::{Axis, by_position, mode_name};
use super::*;

use std::collections::BTreeMap;

use crate::bindings::{
    D2D_POINT_2U, D2D_RECT_U, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_INTERPOLATION_MODE_LINEAR,
};
use crate::viewbox::PxRect;
use crate::viewbox_draw::pose::put_still;

/// 前の中身の代わりに塗っておく色。
const DIRT: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.9,
    g: 0.2,
    b: 0.6,
    a: 1.0,
};

#[derive(Default)]
struct Count {
    n: usize,
    differ: usize,
    pixels: usize,
    most: u8,
}

type Counts = BTreeMap<String, Count>;

fn note(
    counts: &mut Counts,
    key: String,
    (a, b): (&[u8], &[u8]),
    mode: ComposeMode,
    size: (u32, u32),
) {
    let (px, most) = by_position((a, b), mode, size, Axis::X, &[0])[0];
    let c = counts.entry(key).or_default();
    c.n += 1;
    c.differ += usize::from(px > 0);
    c.pixels += px;
    c.most = c.most.max(most);
}

fn report(counts: &Counts, started: std::time::Instant) {
    for (key, c) in counts {
        eprintln!(
            "{key}: n={} differ={} px={} max={}",
            c.n, c.differ, c.pixels, c.most
        );
    }
    eprintln!("elapsed: {:?}", started.elapsed());
}

/// 要る寸より大きい絵の寸。
fn larger((w, h): (u32, u32)) -> [(&'static str, (u32, u32)); 4] {
    [
        ("+1", (w + 1, h + 1)),
        (
            "32 multiple",
            (w.next_multiple_of(32), h.next_multiple_of(32)),
        ),
        ("+200,+50", (w + 200, h + 50)),
        ("*2", (w * 2, h * 2)),
    ]
}

impl Bench {
    /// 前の中身の残った絵。
    fn dirty(&self, format: DXGI_FORMAT, size: (u32, u32)) -> ID2D1Bitmap1 {
        let bitmap = self.target(format, size);
        // SAFETY: 1 回の BeginDraw/EndDraw の間だけ塗り、的を外す。
        unsafe {
            self.dc.SetTarget(&bitmap);
            self.dc.BeginDraw();
            self.dc.Clear(Some(&DIRT));
            self.dc.EndDraw(None, None).ok().expect("EndDraw");
            self.dc.SetTarget(None::<&ID2D1Image>);
        }
        bitmap
    }

    /// `put` の置き方を命令の列に記録し、それを透明な的へ描いた画素。
    fn replayed(&self, mode: ComposeMode, size: (u32, u32), put: impl FnOnce()) -> Vec<u8> {
        prepare_dc(&self.dc, mode);
        // SAFETY: 1 回の BeginDraw/EndDraw の間だけ、生きている命令の列へ記録し、的を外して閉じる。
        let list = unsafe {
            let list = self.dc.CreateCommandList().expect("命令の列");
            self.dc.SetTarget(&list);
            self.dc.BeginDraw();
            self.dc.SetTransform(&Matrix3x2::identity());
            put();
            self.dc.EndDraw(None, None).ok().expect("EndDraw");
            self.dc.SetTarget(None::<&ID2D1Image>);
            list.Close().ok().expect("Close");
            list
        };
        let shown = self.target(intermediate_format(mode), size);
        self.paint_on(mode, &shown, Matrix3x2::identity(), |_| {
            // SAFETY: 描いている最中の DC へ、閉じた命令の列を描く。
            unsafe {
                self.dc.DrawImage(
                    &list,
                    None,
                    None,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
            }
        });
        self.read(mode, &shown, size)
    }
}

pub(super) fn whole_of((w, h): (u32, u32)) -> PxRect {
    PxRect {
        left: 0,
        top: 0,
        right: w as i32,
        bottom: h as i32,
    }
}

fn rect_f(r: PxRect) -> RectF {
    RectF {
        left: r.left as f32,
        top: r.top as f32,
        right: r.right as f32,
        bottom: r.bottom as f32,
    }
}

/// 切り替わりの両側と 1/8 刻みの、行の原点。
fn origins(world: &Matrix3x2, vertical: bool, shot: impl Fn(Vector2) -> Vec<u8>) -> Vec<Vector2> {
    let start = origin_at((20.0, 20.0), world);
    let axis = if vertical { Axis::Y } else { Axis::X };
    let spot = |v: f32| match axis {
        Axis::Y => Vector2 { x: start.x, y: v },
        _ => Vector2 { x: v, y: start.y },
    };
    let from = if vertical { start.y } else { start.x };
    let pixel = 1.0 / world.m11;
    let mut out: Vec<_> = switches(from, pixel, |v| shot(spot(v)))
        .into_iter()
        .flat_map(|v| [-1, 0].map(|ulps| nudged(spot(v), axis, ulps)))
        .collect();
    assert!(!out.is_empty(), "絵が切り替わる原点が在る");
    out.extend((0..8).map(|i| {
        let f = i as f32 / 8.0 * pixel;
        Vector2 {
            x: start.x + f,
            y: start.y + f,
        }
    }));
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    D2d,
    Receiver,
}

fn draw_row(b: &Bench, p: &Painter, layout: &IDWriteTextLayout, at: Vector2, by: By) {
    let color = p.canvas().expect("的").color;
    match by {
        // SAFETY: 描いている最中の DC へ、生きている行と筆で描く。
        By::D2d => unsafe {
            let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
            b.dc.DrawTextLayout(at, layout, &p.brush, options)
        },
        By::Receiver => draw_layout_as(
            &b.dc, &b.factory, &p.row, layout, at, &p.brush, p.world, color,
        )
        .expect("描く"),
    }
}

/// 要る寸より大きい、前の中身の残った絵を消して行を描き、要る所だけを置いた画素を、ちょうどの寸の新しい絵と比べる。
#[test]
#[ignore = "real GPU, long"]
fn rows_drawn_on_larger_reused_pictures_show_the_same_pixels() {
    let b = Bench::real_gpu();
    let started = std::time::Instant::now();
    let mut counts = Counts::new();
    let texts = [
        ("MS Gothic", "あ\u{1f600}漢\u{1f34e}g"),
        ("Yu Gothic UI", "あいう漢g"),
        (EMOJI_FONT, EMOJI),
    ];
    for (font, text) in texts {
        b.require_font(font);
        for vertical in [false, true] {
            let layout = b.layout(text, (font, false, false), vertical);
            for k in SCALES {
                let world = scaled(k, (-1.0, 1.0));
                let (long, wide) = ((190.0 * k) as u32 + 30, (45.0 * k) as u32 + 30);
                let size = if vertical { (wide, long) } else { (long, wide) };
                let spots = origins(&world, vertical, |at| {
                    b.frame(ComposeMode::U8, size, world, |p| {
                        draw_row(&b, p, &layout, at, By::D2d)
                    })
                });
                for mode in MODES {
                    let format = intermediate_format(mode);
                    let show = |picture: &ID2D1Bitmap1| {
                        let tile = whole_of(size);
                        b.replayed(mode, size, || {
                            put_still(&b.context, tile, tile, picture, 1.0)
                        })
                    };
                    let held = larger(size).map(|(how, s)| (how, b.dirty(format, s)));
                    for by in [By::D2d, By::Receiver] {
                        for (i, at) in spots.iter().enumerate() {
                            let exact = b.target(format, size);
                            b.paint_on(mode, &exact, world, |p| draw_row(&b, p, &layout, *at, by));
                            let want = show(&exact);
                            assert!(want.iter().any(|v| *v != 0), "墨が出る");
                            for (how, picture) in &held {
                                b.paint_on(mode, picture, world, |p| {
                                    draw_row(&b, p, &layout, *at, by)
                                });
                                let got = show(picture);
                                let key = format!("{} {by:?} {how}", mode_name(mode));
                                note(&mut counts, key, (&want, &got), mode, size);
                            }
                            if i == 0 {
                                let picture = &held[2].1;
                                b.paint_on(mode, picture, world, |p| {
                                    // SAFETY: 描いている最中の DC の的を塗る（消し忘れの代わり）。
                                    unsafe { b.dc.Clear(Some(&DIRT)) };
                                    draw_row(&b, p, &layout, *at, by)
                                });
                                let got = show(picture);
                                assert!(got != want, "消し忘れが見つかる");
                            }
                        }
                    }
                }
            }
        }
    }
    report(&counts, started);
}

/// 続きの絵の持ち方。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Art {
    /// 続きごとに、行の絵と同じ寸の新しい絵を作る（今の手順）。
    Fresh,
    /// 1 枚を消して使い直す。
    Reused,
    /// 消さずに使い直す（較正）。
    Uncleared,
}

/// 開いている続きの絵の `within` の範囲だけを、ガンマを外して行の絵へ重ねて閉じる。
fn close_within(p: &Painter, within: Option<(u32, u32)>) {
    let Some(art) = p.canvas().expect("的").art.take() else {
        return;
    };
    let rect = within.map(|(w, h)| D2D_RECT_F {
        left: 0.0,
        top: 0.0,
        right: w as f32,
        bottom: h as f32,
    });
    let dc: &ID2D1DeviceContext = &p.dc;
    let source: &ID2D1Image = &art;
    // SAFETY: 描いている最中の DC の的を行の絵へ戻し、生きている効果の出力を 1:1 に描く。
    unsafe {
        p.dc.SetTarget(&p.row);
        p.dc.SetTransform(&Matrix3x2::identity());
        let image = degamma_image(dc, source).expect("ガンマを外す");
        p.dc.DrawImage(
            image.as_interface::<ID2D1Image>(),
            None,
            rect.as_ref().map(|r| r as *const _),
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            D2D1_COMPOSITE_MODE_SOURCE_OVER,
        );
        p.dc.SetTransform(&p.world);
    }
}

/// `F16` の行を、続きの絵 `held` の持ち方を変えて描く（`placed` なら色つきの走りは焼いた絵を置く）。
fn art_row(
    b: &Bench,
    (row, size, world): (&ID2D1Bitmap1, (u32, u32), Matrix3x2),
    runs: &[(Vector2, Unit, bool)],
    home: Vector2,
    (art, held, within): (Art, &ID2D1Bitmap1, Option<(u32, u32)>),
    placed: bool,
) {
    b.paint_on(ComposeMode::F16, row, world, |p| {
        for (i, (at, unit, color)) in runs.iter().enumerate() {
            let at = *at + home;
            if !color {
                if art != Art::Fresh {
                    close_within(p, within);
                }
                draw_now(p, unit, at);
                continue;
            }
            if art != Art::Fresh && p.canvas().expect("的").art.is_none() {
                // SAFETY: 描いている最中の DC の的を、行の絵へ重ね終えた生きている絵へ替える。
                unsafe {
                    p.dc.SetTarget(held);
                    if art == Art::Reused || i == 0 {
                        p.dc.Clear(None);
                    }
                }
                p.canvas().expect("的").art = Some(held.clone());
            }
            if placed {
                let turned = turned_of(p, unit, at);
                let baked = b.bake(p, (unit, at), &turned, (0, 0), size);
                b.place(p, &baked, split(device(&turned, at)).0);
            } else {
                draw_now(p, unit, at);
            }
        }
        if art != Art::Fresh {
            close_within(p, within);
        }
    });
}

/// 1 回の描きの中で閉じた続きの絵を消して使い直した `F16` の行を、続きごとに新しい絵を作る行と比べる。
#[test]
#[ignore = "real GPU, long"]
fn an_art_picture_reused_within_one_draw_shows_the_same_pixels() {
    let b = Bench::real_gpu();
    let started = std::time::Instant::now();
    let mut counts = Counts::new();
    let mode = ComposeMode::F16;
    let format = DXGI_FORMAT_B8G8R8A8_UNORM;
    for font in ["MS Gothic", "Yu Gothic UI"] {
        b.require_font(font);
        for vertical in [false, true] {
            let text = "\u{1f600}あ\u{1f34e}g\u{1f308}\u{1f600}い\u{1f600}";
            let runs: Vec<_> = b
                .runs(text, (font, false, false), vertical)
                .into_iter()
                .map(|(at, unit)| {
                    let color = pieces(&b, &unit)[0].color;
                    (at, unit, color)
                })
                .collect();
            let turns = runs.windows(2).filter(|w| w[1].2 && !w[0].2).count();
            assert_eq!(turns, 3, "続きの絵を 3 回使い直す");
            for k in SCALES {
                let world = scaled(k, (-1.0, 1.0));
                let (long, wide) = ((260.0 * k) as u32 + 30, (45.0 * k) as u32 + 30);
                let size = if vertical { (wide, long) } else { (long, wide) };
                let spots = origins(&world, vertical, |at| {
                    b.frame(ComposeMode::U8, size, world, |p| {
                        for (from, unit, color) in &runs {
                            if *color {
                                draw_now(p, unit, *from + at);
                            }
                        }
                    })
                });
                let row = b.target(intermediate_format(mode), size);
                let exact = b.dirty(format, size);
                let big = larger(size).map(|(how, s)| (how, b.dirty(format, s)));
                for home in spots {
                    for placed in [false, true] {
                        let shot = |art, held: &ID2D1Bitmap1, within| {
                            let to = (&row, size, world);
                            art_row(&b, to, &runs, home, (art, held, within), placed);
                            b.read(mode, &row, size)
                        };
                        let want = shot(Art::Fresh, &exact, None);
                        assert!(colored(&want, size, mode) > 200, "色つきで出る");
                        let mut check = |how: &str, got: Vec<u8>| {
                            let key = format!("F16 placed={placed} {how}");
                            note(&mut counts, key, (&want, &got), mode, size);
                        };
                        check("same size", shot(Art::Reused, &exact, None));
                        for (how, held) in &big {
                            check(&format!("{how} whole"), shot(Art::Reused, held, None));
                            check(
                                &format!("{how} within"),
                                shot(Art::Reused, held, Some(size)),
                            );
                        }
                        check("not cleared", shot(Art::Uncleared, &exact, None));
                    }
                }
            }
        }
    }
    report(&counts, started);
    for (key, c) in &counts {
        if key.ends_with("not cleared") {
            assert_eq!(c.differ, c.n, "消し忘れはどの位置でも見つかる");
        }
    }
}

/// 焼いた絵からインクの所を切り出す方法。
#[derive(Clone, Copy, Debug)]
pub(super) enum Cut {
    /// 小さな絵を的にして、焼いた絵の一部を 1:1 で描く。
    Drawn,
    /// 焼いたすぐ後に `CopyFromBitmap` で写す。
    Copied,
    /// 焼いた命令を `Flush` で GPU へ出してから `CopyFromBitmap` で写す。
    Flushed,
    /// 焼いた描きを `EndDraw` で終えてから `CopyFromBitmap` で写す。
    Ended,
}

/// `ID2D1RenderTarget::Flush` を vtable の番号で呼ぶ（crate の束縛はこの欄を呼べる形で持たない）。
fn flush(dc: &ID2D1DeviceContext) {
    const SLOT: usize = 42;
    type Flush = unsafe extern "system" fn(*mut core::ffi::c_void, *mut u64, *mut u64) -> HRESULT;
    let this = dc.as_raw();
    // SAFETY: `ID2D1DeviceContext` の vtable は `ID2D1RenderTarget` の並びで始まり、`SLOT` 番はこの型の `Flush` である。
    // 2 つの出は null を渡してよい。
    let done = unsafe {
        let table = *this.cast::<*const Flush>();
        (*table.add(SLOT))(this, std::ptr::null_mut(), std::ptr::null_mut())
    };
    done.ok().expect("Flush");
}

pub(super) fn cut_out(b: &Bench, p: &Painter, baked: &Baked, ink: PxRect, cut: Cut) -> Baked {
    let size = ((ink.right - ink.left) as u32, (ink.bottom - ink.top) as u32);
    let picture = b.target(DXGI_FORMAT_B8G8R8A8_UNORM, size);
    match cut {
        Cut::Drawn => {
            let art = p.canvas().expect("的").art.clone();
            // SAFETY: 描いている最中の DC の的を生きている絵へ替え、描いた後に元の的と変換へ戻す。
            unsafe {
                b.dc.SetTarget(&picture);
                b.dc.Clear(None);
                b.dc.SetTransform(&Matrix3x2::identity());
                b.context.draw_bitmap(
                    D2D1Bitmap1::from_ref(&baked.picture),
                    Some(&rect_f(whole_of(size))),
                    1.0,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    Some(&rect_f(ink)),
                );
                b.dc.SetTarget(art.as_ref().unwrap_or(&p.row));
                b.dc.SetTransform(&p.world);
            }
        }
        Cut::Copied | Cut::Flushed | Cut::Ended => {
            if matches!(cut, Cut::Flushed) {
                flush(&b.dc);
            }
            if matches!(cut, Cut::Ended) {
                // SAFETY: 描いている最中の描きを終え、同じ的のまま始め直す。
                unsafe {
                    b.dc.EndDraw(None, None).ok().expect("EndDraw");
                    b.dc.BeginDraw();
                }
            }
            let from = D2D_RECT_U {
                left: ink.left as u32,
                top: ink.top as u32,
                right: ink.right as u32,
                bottom: ink.bottom as u32,
            };
            let to = D2D_POINT_2U { x: 0, y: 0 };
            // SAFETY: 同じ装置の生きている絵の間で写す。値は呼び出しの間生きている。
            unsafe { picture.CopyFromBitmap(Some(&to), &baked.picture, Some(&from)) }
                .ok()
                .expect("写し");
        }
    }
    Baked {
        picture,
        from: (baked.from.0 + ink.left, baked.from.1 + ink.top),
    }
}

/// 行の絵の寸か、それより大きい使い直しの絵へ焼き、測ったインクの所を切り出して置いた画素を、直の描きと比べる。
#[test]
#[ignore = "real GPU, long"]
fn pictures_cut_to_their_ink_show_the_same_pixels() {
    let b = Bench::real_gpu();
    let started = std::time::Instant::now();
    let mut counts = Counts::new();
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    for (name, text) in [("faces", EMOJI), ("family", family)] {
        for vertical in [false, true] {
            let run = b.runs(text, PLAIN, vertical).swap_remove(0).1;
            let units = [run.clone(), run.glyph(0).0, run.glyph(1).0, run.glyph(2).0];
            for (n, unit) in units.iter().enumerate() {
                let what = if n == 0 { "run" } else { "glyph" };
                for k in SCALES {
                    let world = scaled(k, (-1.0, 1.0));
                    let size = canvas_size(&run, k, vertical);
                    let mut spots: Vec<_> = [Axis::X, Axis::Y]
                        .into_iter()
                        .flat_map(|axis| {
                            flips(&b, (size, world), unit, axis)
                                .into_iter()
                                .flat_map(move |f| [-1, 0].map(|u| nudged(f, axis, u)))
                        })
                        .collect();
                    assert!(!spots.is_empty(), "絵が切り替わる原点が在る");
                    spots.extend((0..8).map(|i| {
                        let f = HOME + i as f32 / 8.0;
                        origin_at((f, f), &world)
                    }));
                    for at in spots {
                        for mode in MODES {
                            let want = b.frame(mode, size, world, |p| draw_now(p, unit, at));
                            let mut edges = [0i32; 4];
                            let mut shot = |grow: (u32, u32), cut, trim: i32| {
                                b.frame(mode, size, world, |p| {
                                    let turned = turned_of(p, unit, at);
                                    let rect = outward(&list_bounds(&b, p, unit, at, &turned));
                                    let mut ink = rect.intersect(whole_of(size)).expect("墨の所");
                                    edges = [ink.left, ink.top, ink.right, ink.bottom];
                                    if trim > 0 {
                                        // 測った矩形は本当のインクより広いので、本当のインクの右の縁を 1 画素欠く。
                                        ink.right = trim;
                                    }
                                    let big = (size.0 + grow.0, size.1 + grow.1);
                                    let baked = b.bake(p, (unit, at), &turned, (0, 0), big);
                                    let small = cut_out(&b, p, &baked, ink, cut);
                                    b.place(p, &small, split(device(&turned, at)).0);
                                })
                            };
                            for grow in [(0, 0), (200, 50)] {
                                for cut in [Cut::Drawn, Cut::Copied, Cut::Flushed, Cut::Ended] {
                                    let got = shot(grow, cut, 0);
                                    let key = format!(
                                        "{} {name} {what} v={vertical} {cut:?} grow={grow:?} blank={}",
                                        mode_name(mode),
                                        got.iter().all(|v| *v == 0)
                                    );
                                    note(&mut counts, key, (&want, &got), mode, size);
                                }
                            }
                            let ink = ink_box(&want, size, mode).expect("墨が出る");
                            let short = shot((0, 0), Cut::Drawn, ink.right - 1);
                            assert!(short != want, "1 画素足りない切り出しが見つかる");
                            assert!(edges[2] > ink.right - 1);
                        }
                    }
                }
            }
        }
    }
    report(&counts, started);
}

/// 行の絵の区切り 1 つ（的の中の矩形と、その寸以上の絵）。
type Tile = (PxRect, ID2D1Bitmap1);

/// 製品の `viewbox_draw_pose.rs` の `posed` と同じ決め方の変形と補間。
fn posed(tilt: f32, (dx, dy): (f32, f32), center: Vector2) -> (Matrix3x2, i32) {
    if tilt == 0.0 {
        let whole = Matrix3x2::translation(dx.round(), dy.round());
        return (whole, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR);
    }
    let turned = Matrix3x2::rotation_around(tilt, center) * Matrix3x2::translation(dx, dy);
    (turned, D2D1_INTERPOLATION_MODE_LINEAR)
}

/// 動いている字の置き方と同じ呼び出しで、`cell` の所を `turn` で運び、補間 `how` で置く。
fn put_moving(
    b: &Bench,
    tiles: &[Tile],
    cell: PxRect,
    (turn, how): &(Matrix3x2, i32),
    opacity: f32,
) {
    // SAFETY: 描いている最中の DC の変換と縁の描き方を替え、終わりに戻す。
    unsafe {
        if tiles.len() > 1 {
            b.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
        }
        b.dc.SetTransform(turn);
        for (tile, picture) in tiles {
            let Some(at) = cell.intersect(*tile) else {
                continue;
            };
            b.context.draw_bitmap(
                D2D1Bitmap1::from_ref(picture),
                Some(&rect_f(at)),
                opacity,
                *how,
                Some(&rect_f(at.translate(-tile.left, -tile.top))),
            );
        }
        b.dc.SetTransform(&Matrix3x2::identity());
        b.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }
}

/// 動いている字を、大きい絵の一部から製品と同じ変形と補間で置いた画素を、ちょうどの寸の絵から置いた画素と比べる。
#[test]
#[ignore = "real GPU, long"]
fn tilted_glyphs_from_larger_pictures_show_the_same_pixels() {
    let b = Bench::real_gpu();
    let started = std::time::Instant::now();
    let mut counts = Counts::new();
    b.require_font("MS Gothic");
    let frame = (300, 300);
    for (name, text) in [("emoji", "\u{1f600}"), ("mono", "漢")] {
        for vertical in [false, true] {
            let (from, unit) = b
                .runs(text, ("MS Gothic", false, false), vertical)
                .swap_remove(0);
            for k in SCALES {
                // 絵の寸。字の全部が入る寸と、字の右と下が絵の縁で切れる寸。
                let span = (EM * k * 1.7).ceil() as u32 + 8;
                let tight = (EM * k * 0.8).ceil() as u32 + 8;
                for (edge, side) in [("ink inside", span), ("ink cut", tight)] {
                    let size = (side, side);
                    let whole = whole_of(size);
                    let middle = side as i32 / 2;
                    let halves = [
                        PxRect {
                            right: middle,
                            ..whole
                        },
                        PxRect {
                            left: middle,
                            ..whole
                        },
                    ];
                    for tiles in [&[whole][..], &halves[..]] {
                        for mode in MODES {
                            let format = intermediate_format(mode);
                            // `grow` だけ大きい絵へ、区切りごとに字を描く。
                            let bake = |grow: (u32, u32), used: bool, dirt: bool| -> Vec<Tile> {
                                let baked = tiles.iter().map(|tile| {
                                    let extent = (
                                        (tile.right - tile.left) as u32 + grow.0,
                                        (tile.bottom - tile.top) as u32 + grow.1,
                                    );
                                    let picture = match used {
                                        true => b.dirty(format, extent),
                                        false => b.target(format, extent),
                                    };
                                    let world = scaled(k, (-tile.left as f32, -tile.top as f32));
                                    // 縦書きの走りの原点は字の左上でなく、行の箱の中ほどに在る。
                                    let at = Vector2 {
                                        x: from.x - if vertical { 8.0 } else { 0.0 } + 4.3 / k,
                                        y: from.y + 4.6 / k,
                                    };
                                    b.paint_on(mode, &picture, world, |p| {
                                        draw_now(p, &unit, at);
                                        if dirt {
                                            p.to_row().expect("続きを閉じる");
                                            spill(&b, tile, extent);
                                        }
                                    });
                                    (*tile, picture)
                                });
                                baked.collect()
                            };
                            let exact = bake((0, 0), false, false);
                            let grown = [
                                ("same size", (0, 0)),
                                ("+1", (1, 1)),
                                ("+200,+50", (200, 50)),
                            ]
                            .map(|(how, grow)| (how, bake(grow, true, false)));
                            let spilled = bake((40, 40), true, true);
                            let off: Vec<Tile> = exact
                                .iter()
                                .map(|(tile, picture)| (tile.translate(1, 0), picture.clone()))
                                .collect();
                            for tilt in [0.0, -30.0, 0.5, 3.5, 45.0, 90.0] {
                                for (dx, dy) in [(0.0, 0.0), (3.3, -2.7), (0.5, 0.5)] {
                                    for opacity in [1.0, 0.5] {
                                        let half = side as f32 / 2.0;
                                        let center = Vector2 { x: half, y: half };
                                        let turn = posed(tilt, (110.0 + dx, 110.0 + dy), center);
                                        let show = |tiles: &[Tile]| {
                                            b.replayed(mode, frame, || {
                                                put_moving(&b, tiles, whole, &turn, opacity)
                                            })
                                        };
                                        let want = show(&exact);
                                        assert!(want.iter().any(|v| *v != 0), "墨が出る");
                                        let mut check = |how: &str, got: Vec<u8>| {
                                            let key = format!(
                                                "{} {name} tilted={} tiles={} {edge} {how}",
                                                mode_name(mode),
                                                tilt != 0.0,
                                                tiles.len()
                                            );
                                            note(&mut counts, key, (&want, &got), mode, frame);
                                        };
                                        for (how, tiles) in &grown {
                                            check(how, show(tiles));
                                        }
                                        check("colored outside", show(&spilled));
                                        check("one pixel off", show(&off));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    report(&counts, started);
}

/// 区切りの矩形の外を、絵の縁まで塗る。
fn spill(b: &Bench, tile: &PxRect, extent: (u32, u32)) {
    let (w, h) = (
        (tile.right - tile.left) as f32,
        (tile.bottom - tile.top) as f32,
    );
    let color = ColorF {
        r: DIRT.r,
        g: DIRT.g,
        b: DIRT.b,
        a: DIRT.a,
    };
    let brush = b.context.create_solid_color_brush(&color).expect("筆");
    let brush = brush.as_interface::<ID2D1SolidColorBrush>();
    let (right, bottom) = (extent.0 as f32, extent.1 as f32);
    for (left, top) in [(w, 0.0), (0.0, h)] {
        let rect = D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        };
        // SAFETY: 描いている最中の DC へ、生きている筆で矩形を塗る。
        unsafe {
            b.dc.SetTransform(&Matrix3x2::identity());
            b.dc.FillRectangle(&rect, brush);
        }
    }
}
