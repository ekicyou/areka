//! 取り出した指令を、OS を呼ばずに本番と同じ余白の切り替え・広げ・引き・片付けへ通す口。

use super::*;
use crate::ecs::graphics::VisualGraphics;

thread_local! {
    /// 流した指令で OS が持つはずの窓の矩形。
    static OS_RECTS: RefCell<BTreeMap<HWND, RectI>> = const { RefCell::new(BTreeMap::new()) };
}

/// 指令 1 本を流した後の窓の矩形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlushedRects {
    /// 立つ矩形。
    pub standing: RectI,
    /// OS の窓の矩形（立つ矩形 ＋ 余白）。
    pub expanded: RectI,
}

/// `drain_window_pos_commands` で取り出した指令を流し、指令の順に矩形を返す。
///
/// `SWP_NOMOVE`・`SWP_NOSIZE` の付いた側は、このスレッドで前に流した値のまま（無ければ 0）。
/// 束が当たる前の矩形を運ぶ `WM_WINDOWPOSCHANGED` は再現しない（矩形は指令 1 本ごとに当たる）。
pub fn flush_without_os(commands: &[SetWindowPosCommand]) -> Vec<FlushedRects> {
    settle(commands);
    let flushed = commands
        .iter()
        .map(|cmd| {
            let args = window_pos_args(cmd);
            let expanded = OS_RECTS.with_borrow_mut(|rects| {
                let rect = rects.entry(args.hwnd).or_default();
                let (mut x, mut y) = (rect.left, rect.top);
                let (mut cx, mut cy) = (rect.right - x, rect.bottom - y);
                if args.flags.0 & SWP_NOMOVE as u32 == 0 {
                    (x, y) = (args.x, args.y);
                }
                if args.flags.0 & SWP_NOSIZE as u32 == 0 {
                    (cx, cy) = (args.cx, args.cy);
                }
                *rect = rect_at(x, y, cx, cy);
                *rect
            });
            let standing = contract(args.hwnd, expanded);
            note_standing(args.hwnd, standing);
            FlushedRects { standing, expanded }
        })
        .collect();
    finish();
    flushed
}

/// このスレッドで余白を持った窓を、足し引きの表と立つ矩形の表から消し、流した矩形も忘れる。
pub fn clear_tables() {
    let rows = ROWS.take();
    for &hwnd in rows.keys() {
        STANDING.remove(hwnd);
    }
    OS_RECTS.take();
}

/// 合成の木に書いた `entity` の見た目の位置（物理ピクセル）。見た目がまだ無ければ `None`。
pub fn written_offset(world: &World, entity: Entity) -> Option<(f32, f32)> {
    let visual = world.get::<VisualGraphics>(entity)?.visual()?;
    let offset = visual.get().Offset().ok()?;
    Some((offset.x, offset.y))
}
