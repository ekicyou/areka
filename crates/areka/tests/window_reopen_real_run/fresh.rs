//! 説明書の巻き・タブ・拡大率を変えて閉じ、開き直した窓が初めの見え方に戻るかを、写しの画素で比べる走り。

use std::thread::sleep;
use std::time::{Duration, Instant};

use image::RgbImage;
use real_run_kit::Run;

use crate::areka::{wait_boot_talk, with_areka};
use crate::bindings::{
    GW_HWNDPREV, GetWindow, GetWindowRect, HWND, IsWindowVisible, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, RECT, VK_ESCAPE, VK_RETURN,
};
use crate::common::{lines_with, per_monitor};
use crate::desktop::{Records, Win, foreground, park_cursor, tap, trial_point};
use crate::races::RELEASED;
use crate::ways::{Place, bring_front, class_of, click, in_front, open_readme, px, wait_released};
use crate::{FOLDER, OPEN_FOR, gate};

const VK_PAGE_DOWN: i32 = 34;
const VK_END: i32 = 35;
/// 巻きの動きが終わり、スクロールバーが消えるまで。
const SETTLE: Duration = Duration::from_secs(4);
/// ほかの窓が退き、続けて 2 枚が同じになるのを待つ上限。
const CLEAR: Duration = Duration::from_secs(60);
const CLEAR_POLL: Duration = Duration::from_secs(1);
const DWMWA_CLOAKED: u32 = 14;
/// 色の成分の差がこれより大きい画素を、違う画素と数える。
const INK: u8 = 8;
/// 同じ見え方と認める、違う画素の上限。
const SAME_PIXELS: usize = 100;
/// 別の見え方と認める、違う画素の下限（本文の 100 分の 1 の単位）。焦点の枠だけの違いは 1 に届かない。
const MOVED_PERCENT: usize = 2;

windows_core::link!("dwmapi.dll" "system" fn DwmGetWindowAttribute(hwnd: HWND, attribute: u32, value: *mut core::ffi::c_void, size: u32) -> windows_core::HRESULT);

/// 窓の写し。題名の帯（前面かどうかで色が変わる）と、角の丸みと外の枠（後ろが透ける）は入れない。
struct Look {
    whole: RgbImage,
    /// タブの列と下の端の行を除いた、本文の所。
    body: RgbImage,
}

/// 2 枚の写しの違う画素の数。大きさが違えば `None`。
fn changed(a: &RgbImage, b: &RgbImage) -> Option<usize> {
    (a.dimensions() == b.dimensions()).then(|| {
        a.pixels()
            .zip(b.pixels())
            .filter(|(a, b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > INK))
            .count()
    })
}

fn same(a: &RgbImage, b: &RgbImage) -> bool {
    changed(a, b).is_some_and(|count| count <= SAME_PIXELS)
}

fn moved(a: &RgbImage, b: &RgbImage) -> bool {
    let area = a.width() as usize * a.height() as usize;
    changed(a, b).is_some_and(|count| count * 100 >= area * MOVED_PERCENT)
}

pub fn fresh_run(name: &'static str) {
    let Some((rounds, _lock)) = gate(name) else {
        return;
    };
    // 窓の矩形と画面の写しの座標を、どちらも物理の画素にそろえる。
    per_monitor();
    let mut rec = Records::new(FOLDER, name);
    let does = "reopen the readme after a scroll, another tab and another zoom";
    let run = with_areka(&mut rec, does, rounds, |rec, child, _| {
        wait_boot_talk(&child.run)?;
        for round in 1..=rounds {
            reopen_once(rec, &mut child.run)
                .map_err(|reason| format!("round {round}: {reason}"))?;
        }
        Ok(())
    });
    match run {
        Ok(()) => {
            rec.add("result: passed, the reopened readme looks and scrolls as at first".into())
        }
        Err(reason) => {
            rec.add(format!("result: failed: {reason}"));
            panic!("{name}: {reason}");
        }
    }
}

fn reopen_once(rec: &mut Records, run: &mut Run) -> Result<(), String> {
    let window = open_readme(run, Place::Left)?;
    let clicked = foreground() != window.h as isize;
    bring_front(&window)?;
    rec.add(format!("way: first open, title bar clicked={clicked}"));
    let first = look(rec, "a-first", &window)?;

    key(&window, VK_PAGE_DOWN)?;
    let scrolled = look(rec, "b-scrolled", &window)?;
    differ(rec, "a-first b-scrolled", &first, &scrolled)?;

    let [left, top, _, bottom] = window.rect;
    press_at(&window, (left + px(&window, 276), top + px(&window, 56)))?;
    let tab = look(rec, "c-tab", &window)?;
    differ(rec, "a-first c-tab", &first, &tab)?;
    differ(rec, "b-scrolled c-tab", &scrolled, &tab)?;

    // 拡大率の一覧を開き、最後の項目（400%）を選ぶ。
    press_at(&window, (left + px(&window, 70), bottom - px(&window, 22)))?;
    key(&window, VK_END)?;
    key(&window, VK_RETURN)?;
    let zoomed = look(rec, "c-zoomed", &window)?;
    differ(rec, "c-tab c-zoomed", &tab, &zoomed)?;
    differ(rec, "a-first c-zoomed", &first, &zoomed)?;
    differ(rec, "b-scrolled c-zoomed", &scrolled, &zoomed)?;

    let released = lines_with(run, RELEASED).len();
    key(&window, VK_ESCAPE)?;
    wait_released(run, released)?;

    // ここから先はクリックしない。前面に出ていなければ失敗にする。
    let rect = window.rect;
    let window = open_readme(run, Place::Left)?;
    if window.rect != rect {
        return Err(format!(
            "the window is at {:?}, not at {rect:?}",
            window.rect
        ));
    }
    let reopened = look(rec, "d-reopened", &window)?;
    alike(rec, "a-first d-reopened", &first, &reopened)?;
    key(&window, VK_PAGE_DOWN)?;
    let again = look(rec, "e-scrolled", &window)?;
    alike(rec, "b-scrolled e-scrolled", &scrolled, &again)?;

    let released = lines_with(run, RELEASED).len();
    key(&window, VK_ESCAPE)?;
    wait_released(run, released)
}

fn key(window: &Win, vk: i32) -> Result<(), String> {
    in_front(window)?;
    tap(vk);
    sleep(OPEN_FOR);
    Ok(())
}

fn press_at(window: &Win, at: (i32, i32)) -> Result<(), String> {
    in_front(window)?;
    click(window.h, at, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)?;
    sleep(OPEN_FOR);
    park_cursor(trial_point().1);
    Ok(())
}

/// ほかの窓が重なっていない写しが、続けて 2 枚同じになるまで写す。待つ間は何も入力しない。
fn look(rec: &mut Records, label: &str, window: &Win) -> Result<Look, String> {
    let side = px(window, 16);
    let [left, top, right, bottom] = window.rect;
    let rect = [
        left + side,
        top + px(window, 40),
        right - side,
        bottom - px(window, 8),
    ];
    sleep(SETTLE);
    let until = Instant::now() + CLEAR;
    let mut last: Option<RgbImage> = None;
    let mut trouble = String::new();
    while Instant::now() < until {
        in_front(window)?;
        let whole = match shot_uncovered(rec, label, window, rect)? {
            Ok(whole) => whole,
            Err(cover) => {
                if trouble != cover {
                    rec.add(format!("way: {label}: waiting, {cover}"));
                }
                trouble = cover;
                last = None;
                sleep(CLEAR_POLL);
                continue;
            }
        };
        if last.is_some_and(|last| changed(&last, &whole) == Some(0)) {
            let (above, below) = (px(window, 36) as u32, px(window, 32) as u32);
            let height = whole.height() - above - below;
            let body =
                image::imageops::crop_imm(&whole, 0, above, whole.width(), height).to_image();
            return Ok(Look { whole, body });
        }
        trouble = "it kept changing".into();
        last = Some(whole);
    }
    Err(format!("no steady picture {label}: {trouble}"))
}

/// `rect` の写し。写す前か後に、手前の窓が重なっていれば、内側の `Err` にその窓を書く。
fn shot_uncovered(
    rec: &Records,
    label: &str,
    window: &Win,
    rect: [i32; 4],
) -> Result<Result<RgbImage, String>, String> {
    if let Some(cover) = covering(window.h, rect) {
        return Ok(Err(cover));
    }
    let path = rec.shot(label, rect)?;
    if let Some(cover) = covering(window.h, rect) {
        return Ok(Err(cover));
    }
    image::open(path)
        .map(|image| Ok(image.to_rgb8()))
        .map_err(|_| format!("the picture {label} was not read"))
}

/// `window` より手前に見えていて、`rect` に重なる窓のクラスと矩形。
fn covering(window: HWND, rect: [i32; 4]) -> Option<String> {
    let mut h = window;
    loop {
        // SAFETY: 値だけを返す照会。前が無ければ null を返すだけ。
        h = unsafe { GetWindow(h, GW_HWNDPREV as u32) };
        if h.is_null() {
            return None;
        }
        let mut r = RECT::default();
        // SAFETY: r はローカルの RECT で、そこへ書くだけ。窓が無効なら 0 のまま。
        let _ = unsafe { GetWindowRect(h, &mut r) };
        let other = [r.left, r.top, r.right, r.bottom];
        // SAFETY: 値だけを返す照会。
        let visible = unsafe { IsWindowVisible(h) }.as_bool();
        if visible && overlaps(rect, other) && !cloaked(h) {
            return Some(format!("{} at {other:?} is in front", class_of(h)));
        }
    }
}

/// DWM が隠している窓（見える印は付いたままだが、画面には出ない）か。
fn cloaked(h: HWND) -> bool {
    let mut value = 0u32;
    // SAFETY: value はローカルの u32 で、その大きさを渡す。失敗すれば 0 のまま。
    let _ = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut value).cast(), 4) };
    value != 0
}

/// 2 つの矩形に共通の画素が在るか。辺が触れるだけの矩形と、空の矩形は重ならない。
fn overlaps(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0].max(b[0]) < a[2].min(b[2]) && a[1].max(b[1]) < a[3].min(b[3])
}

fn alike(rec: &mut Records, what: &str, a: &Look, b: &Look) -> Result<(), String> {
    let count = changed(&a.whole, &b.whole);
    let (w, h) = a.whole.dimensions();
    rec.add(format!("way: {what}: whole changed={count:?} of {w}x{h}"));
    same(&a.whole, &b.whole)
        .then_some(())
        .ok_or_else(|| format!("{what} are not the same"))
}

fn differ(rec: &mut Records, what: &str, a: &Look, b: &Look) -> Result<(), String> {
    let count = changed(&a.body, &b.body);
    let (w, h) = a.body.dimensions();
    rec.add(format!("way: {what}: body changed={count:?} of {w}x{h}"));
    moved(&a.body, &b.body)
        .then_some(())
        .ok_or_else(|| format!("{what} do not differ enough"))
}

/// 白い 100×100 の写しに、左上から `side` 四方の黒を置く。
fn with_block(side: u32) -> RgbImage {
    RgbImage::from_fn(100, 100, |x, y| {
        image::Rgb([if x < side && y < side { 0 } else { 255 }; 3])
    })
}

#[test]
fn equal_pictures_are_the_same_and_not_moved() {
    let picture = with_block(0);
    assert_eq!(changed(&picture, &picture), Some(0));
    assert!(same(&picture, &picture) && !moved(&picture, &picture));
}

#[test]
fn one_different_block_is_not_the_same() {
    let picture = with_block(0);
    assert_eq!(changed(&picture, &with_block(11)), Some(121));
    assert!(!same(&picture, &with_block(11)) && !moved(&picture, &with_block(11)));
    assert!(moved(&picture, &with_block(15)));
}

#[test]
fn pictures_of_different_sizes_are_neither_the_same_nor_moved() {
    let (picture, narrow) = (with_block(0), RgbImage::new(99, 100));
    assert_eq!(changed(&picture, &narrow), None);
    assert!(!same(&picture, &narrow) && !moved(&picture, &narrow));
}

#[test]
fn only_a_window_that_shares_a_pixel_covers_the_picture() {
    let picture = [20, 160, 1422, 1357];
    assert!(overlaps(picture, [1421, 1356, 2093, 1704]));
    for beside in [
        [1422, 904, 2116, 1704],
        [0, 0, 1152, 56],
        [500, 500, 500, 900],
    ] {
        assert!(!overlaps(picture, beside), "{beside:?}");
    }
}
