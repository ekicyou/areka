//! ツールチップの測りの読み（記録・窓の並び・写し）と、答えの決め。

use std::path::Path;

use super::{CYCLES, NUDGES, REGION, ROUND_TRIPS, TRIES, center};
use crate::bindings::HWND;
use crate::desktop::{HOST_CLASS, Win, hwnds};
use crate::probe::{inside, menus_above, verdict};

const SENT: &str = "event=\"mouse_event_sent\"";
/// 頼んでから見えるまでの上限。
const VISIBLE_MS: u64 = 100;
/// 測った大きさと出た窓の大きさの差の上限（論理の画素）。
const SIZE_GAP: f64 = 2.0;
/// 枠の幅の上限（論理の画素）。
const MAX_WIDTH: f64 = 320.0;
/// 枠の地の色のざらつき。縁の色との差（9 ほど）より小さい。
const BODY_NOISE: u8 = 4;
/// 字とみなす、地の色との差。
const LETTER: u8 = 60;
/// 標準の `ToolTip` の余白（左・上・右・下・論理の画素）。
const PADDING: [f64; 4] = [9.0, 6.0, 9.0, 8.0];
/// 字の形と文字の枠の間に、フォントが持つ隙間の上限（標準の `ToolTip` で測ると 4 まで）。
const LETTER_BLANK: f64 = 4.0;
const SAME_READS: usize = 5;

fn quads(text: &str) -> Vec<[i32; 4]> {
    text.split('[')
        .filter_map(|part| {
            let numbers: Vec<i32> = part
                .split(']')
                .next()?
                .split(',')
                .map(|n| n.trim().parse().ok())
                .collect::<Option<_>>()?;
            numbers.try_into().ok()
        })
        .collect()
}

/// `rects=[[left, top, right, bottom], ..]` を読む。
pub(super) fn tip_rects(line: &str) -> Vec<[i32; 4]> {
    line.split_once("rects=[")
        .and_then(|(_, rest)| rest.split_once(" measured="))
        .map_or_else(Vec::new, |(rects, _)| quads(rects))
}

/// `measured=(width, height)` を読む。
pub(super) fn measured_of(line: &str) -> Option<(i32, i32)> {
    let (w, h) = line
        .split_once("measured=(")?
        .1
        .split_once(')')?
        .0
        .split_once(',')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

/// 送った出入りの知らせ（`OnMouseEnter`・`OnMouseLeave` と、`All` の付く 2 つ）の数。
pub(super) fn edges_in(log: &str) -> usize {
    log.lines()
        .filter(|l| {
            l.contains(SENT) && (l.contains("id=\"OnMouseEnter") || l.contains("id=\"OnMouseLeave"))
        })
        .count()
}

/// 当たり判定の中の `OnMouseMove` を SHIORI へ送った数。
pub(super) fn moves_in(log: &str) -> usize {
    log.lines()
        .filter(|l| l.contains("id=OnMouseMove ") && l.contains(REGION))
        .count()
}

/// 1 つだけ見えているツールチップの窓の矩形。`wins` は手前からの並びで、キャラクターより手前でなければ `None`。
pub(super) fn tip_in_front(
    wins: &[Win],
    reactor_tid: Option<u32>,
    character: HWND,
) -> Option<[i32; 4]> {
    let mut tips = wins
        .iter()
        .filter(|w| w.visible && Some(w.tid) == reactor_tid && w.class != HOST_CLASS);
    let (Some(tip), None) = (tips.next(), tips.next()) else {
        return None;
    };
    let above = menus_above(&hwnds(wins), &[tip.h as isize], &[character as isize]);
    (above == Some(true)).then_some(tip.rect)
}

pub(super) fn contains([l, t, r, b]: [i32; 4], (x, y): (i32, i32)) -> bool {
    x >= l && x < r && y >= t && y < b
}

/// その画面に中心が在る、持ち主の無い窓のうちいちばん大きいもの。拡大率の低い画面のキャラクターは、
/// ほかの画面のキャラクターより小さいことが在るので、画面を絞ってから比べる。
pub(super) fn character_on(wins: &[Win], work: [i32; 4]) -> Option<&Win> {
    wins.iter()
        .filter(|w| !w.owned && contains(work, center(w.rect)))
        .max_by_key(|w| i64::from(w.rect[2] - w.rect[0]) * i64::from(w.rect[3] - w.rect[1]))
}

/// その画面の下端に立たせるための、記憶に書く位置（窓の下端の中央の x と、窓の上端の y）。
pub(super) fn planted_place([l, t, r, b]: [i32; 4]) -> (i32, i32) {
    ((l + r) / 2, t + (b - t) / 4)
}

/// ゴーストの記憶のファイル `sylphya.toml` に、キャラクター 0 の位置を書く。本体は、ゴーストを初めて
/// 起こすときにこのファイルを取り込む。
pub(super) fn plant_memory(ghost: &Path, (x, y): (i32, i32)) {
    let memory = ghost.join(r"ghost\master\profile\areka");
    let text = format!("format-version = 1\n[window.\"0\"]\nx = \"{x}\"\ny = \"{y}\"\n");
    std::fs::create_dir_all(&memory)
        .and_then(|()| std::fs::write(memory.join("sylphya.toml"), text))
        .unwrap_or_else(|e| panic!("{} に記憶を植えられない: {e}", memory.display()));
}

/// 1 往復で見たもの。`moves` はツールチップの上で届いた移動の数。
/// `on_tip` は、上に来たときと離れる前の 2 回とも、カーソルの下のツールチップがキャラクターより手前に見えていたか。
#[derive(Debug, Clone, Copy)]
pub(super) struct Round {
    pub(super) on_tip: bool,
    pub(super) edges: usize,
    pub(super) moves: usize,
    pub(super) same_cursor: bool,
}

/// `told_before` は、往復の前に記録に出ていた出入りの数。0 なら、出入りが記録に出ることを確かめていない。
pub(super) fn rounds_answer(told_before: usize, rounds: &[Round]) -> String {
    let good = |r: &Round| r.edges == 0 && r.moves >= NUDGES && r.same_cursor;
    let off_tip = rounds.iter().filter(|r| !r.on_tip).count();
    if rounds.iter().any(|r| r.on_tip && !good(r)) {
        verdict(false).to_owned()
    } else if off_tip > 0 {
        format!("unmeasured(rounds_off_the_tooltip={off_tip})")
    } else if rounds.len() < ROUND_TRIPS {
        format!("unmeasured(rounds={})", rounds.len())
    } else if told_before == 0 {
        "unmeasured(no_edge_was_ever_logged)".to_owned()
    } else {
        verdict(true).to_owned()
    }
}

/// `seen` は、置いた間のどの確かめでもツールチップが見えていたか。`moves` は当たり判定の中で届いた移動の数。
pub(super) fn stays_answer(closed: usize, seen: bool, moves: usize) -> String {
    if closed > 0 {
        verdict(false).to_owned()
    } else if !seen {
        "unmeasured(tooltip_not_in_front)".to_owned()
    } else if moves == 0 {
        "unmeasured(no_moves_arrived)".to_owned()
    } else {
        verdict(true).to_owned()
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Front {
    Kept,
    Changed,
    /// areka の起動が前面を取った。戻してから測る。
    Refocus,
}

/// `opened` は、前面を読む前に出ていたツールチップの数。
pub(super) fn front_of(
    front: isize,
    other: isize,
    opened: usize,
    on_reactor_thread: bool,
) -> Front {
    if front == other {
        Front::Kept
    } else if opened > 0 || on_reactor_thread {
        Front::Changed
    } else {
        Front::Refocus
    }
}

/// `watched` は、出ている間に前面を確かめて文字を打てた回の数。
pub(super) fn foreground_answer(
    changes: usize,
    same_text: bool,
    refocused_in_opening: bool,
    watched: usize,
) -> String {
    if changes > 0 || !same_text {
        verdict(false).to_owned()
    } else if refocused_in_opening {
        "unmeasured(refocused_in_the_first_opening)".to_owned()
    } else if watched < CYCLES {
        format!("unmeasured(watched={watched})")
    } else {
        verdict(true).to_owned()
    }
}

pub(super) fn visible_answer(requests: &[u64]) -> String {
    if requests.iter().any(|&ms| ms > VISIBLE_MS) {
        verdict(false).to_owned()
    } else if requests.len() < CYCLES {
        format!("unmeasured(openings={})", requests.len())
    } else {
        verdict(true).to_owned()
    }
}

pub(super) fn press_answer(hits: usize, tries: usize) -> String {
    if hits == tries && tries < TRIES {
        format!("unmeasured(tries={tries})")
    } else {
        verdict(hits == tries).to_owned()
    }
}

/// 出た窓と測った大きさの差（論理の画素）。
pub(super) fn size_gap(rect: [i32; 4], measured: (i32, i32), dpi: u32) -> (f64, f64) {
    let logical = |px: i32| f64::from(px.abs()) * 96.0 / f64::from(dpi.max(1));
    (
        logical(rect[2] - rect[0] - measured.0),
        logical(rect[3] - rect[1] - measured.1),
    )
}

pub(super) fn overlaps(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// 出たツールチップの見た目（窓と枠は画面の物理の画素）。窓は枠の外に見えない余白を持つ。
#[derive(Debug, Clone, Copy)]
pub(super) struct Look {
    pub(super) window: [i32; 4],
    pub(super) frame: [i32; 4],
    pub(super) measured: (i32, i32),
    pub(super) dpi: u32,
    pub(super) work: [i32; 4],
    pub(super) avoid: [i32; 4],
    /// 1 行の文の枠の高さ。折り返しか改行の在る文の枠は、これより高い。
    pub(super) taller_than: i32,
}

impl Look {
    pub(super) fn gap(&self) -> (f64, f64) {
        size_gap(self.frame, self.measured, self.dpi)
    }

    /// 枠の幅（論理の画素）。
    pub(super) fn width(&self) -> f64 {
        size_gap(self.frame, (0, 0), self.dpi).0
    }

    /// 枠の外の見えない余白（左・上・右・下）。
    pub(super) fn margins(&self) -> [i32; 4] {
        let (w, f) = (self.window, self.frame);
        [f[0] - w[0], f[1] - w[1], w[2] - f[2], w[3] - f[3]]
    }

    pub(super) fn answer(&self) -> &'static str {
        let gap = self.gap();
        verdict(
            gap.0 <= SIZE_GAP
                && gap.1 <= SIZE_GAP
                && self.width() <= MAX_WIDTH
                && self.frame[3] - self.frame[1] > self.taller_than
                && inside(self.frame, self.work)
                && !overlaps(self.frame, self.avoid),
        )
    }
}

/// 窓か枠の中ほどの地の色。
fn body_color(img: &image::RgbImage, [l, t, r, b]: [u32; 4]) -> [u8; 3] {
    let (w, h) = (r - l, b - t);
    std::array::from_fn(|c| {
        let mut values: Vec<u8> = (t + h / 4..b - h / 4)
            .flat_map(|y| (l + w / 4..r - w / 4).map(move |x| (x, y)))
            .map(|(x, y)| img.get_pixel(x, y).0[c])
            .collect();
        values.sort_unstable();
        values.get(values.len() / 2).copied().unwrap_or(0)
    })
}

/// 縁の内側から字の形までの隙間（左・上・右・下・論理の画素）。字が見つからなければ `None`。
pub(super) fn blanks(img: &image::RgbImage, frame: [u32; 4], dpi: u32) -> Option<[f64; 4]> {
    // Past the round corners, short of the least padding.
    let inset = 4 * dpi / 96;
    let body = body_color(img, frame);
    let [l, t, r, b] = frame;
    let letters: Vec<(u32, u32)> = (t + inset..b.checked_sub(inset)?)
        .flat_map(|y| (l + inset..r.saturating_sub(inset)).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = img.get_pixel(x, y).0;
            (0..3).any(|c| p[c].abs_diff(body[c]) > LETTER)
        })
        .collect();
    // The border is drawn in whole pixels: 2 at 150%.
    let scale = f64::from(dpi) / 96.0;
    let logical = |px: u32| (f64::from(px) - scale.round()) / scale;
    Some([
        logical(letters.iter().map(|p| p.0).min()? - l),
        logical(letters.iter().map(|p| p.1).min()? - t),
        logical(r - 1 - letters.iter().map(|p| p.0).max()?),
        logical(b - 1 - letters.iter().map(|p| p.1).max()?),
    ])
}

pub(super) fn blanks_answer(blanks: [f64; 4]) -> &'static str {
    verdict((0..4).all(|i| blanks[i] <= PADDING[i] + LETTER_BLANK))
}

/// 写しの中の枠（縁を含む・画素の座標）。窓の中ほどの地の色から、色の違う縁まで外へたどる。
/// 縁が窓の内に見つからなければ `None`。
pub(super) fn frame_in(img: &image::RgbImage, window: [u32; 4], dpi: u32) -> Option<[u32; 4]> {
    let [l, t, r, b] = window;
    let w = r - l;
    let middle = l + w / 4..r - w / 4;
    let body = body_color(img, window);
    let is_body = |x: u32, y: u32| {
        let p = img.get_pixel(x, y).0;
        (0..3).all(|c| p[c].abs_diff(body[c]) <= BODY_NOISE)
    };
    let row = |y: u32| middle.clone().filter(|&x| is_body(x, y)).count() * 8 >= middle.len();
    let top = (t..(t + b) / 2).rev().find(|&y| !row(y))? + 1;
    let bottom = ((t + b) / 2..b).find(|&y| !row(y))?;
    // Between the round corner and the text the columns hold only the body.
    let band = top + 3 * dpi / 96..top + 6 * dpi / 96;
    let column = |x: u32| {
        band.clone()
            .filter(|&y| y < bottom && is_body(x, y))
            .count()
            * 2
            > band.len()
    };
    let left = (l..(l + r) / 2).rev().find(|&x| !column(x))? + 1;
    let right = ((l + r) / 2..r).find(|&x| !column(x))?;
    let border = ((dpi + 48) / 96).max(1);
    Some([
        left.saturating_sub(border),
        top.saturating_sub(border),
        right + border,
        bottom + border,
    ])
}

/// 同じ値が `SAME_READS` 回続けて読めるまで、`tries` 回まで読む。
pub(super) fn settled<T: PartialEq>(
    mut read: impl FnMut() -> Option<T>,
    tries: usize,
) -> Option<T> {
    let (mut last, mut same) = (None, 0);
    for _ in 0..tries {
        let now = read();
        same = if now.is_some() && now == last {
            same + 1
        } else {
            1
        };
        last = now;
        if last.is_some() && same == SAME_READS {
            return last;
        }
    }
    None
}

/// 検体のむらさきの当たり判定 2 つを、体の全体の 1 つに替える。
pub(super) fn one_region(surfaces: &str) -> String {
    with_collisions(surfaces, &format!("collision0,0,0,4000,4000,{REGION}\n"))
}

/// 検体のむらさきの当たり判定 2 行を `rows` に替える。検体の行が変わっていたら落ちる。
pub(super) fn with_collisions(surfaces: &str, rows: &str) -> String {
    const HEAD: &str = "collision0,93,62,271,130,Head";
    const BODY: &str = "collision1,105,222,268,365,Body";
    for row in [HEAD, BODY] {
        assert!(
            surfaces.lines().any(|l| l == row),
            "検体の当たり判定が変わった: {row} が無い"
        );
    }
    surfaces
        .lines()
        .filter(|l| *l != BODY)
        .map(|l| match l {
            HEAD => rows.to_owned(),
            l => format!("{l}\n"),
        })
        .collect()
}
