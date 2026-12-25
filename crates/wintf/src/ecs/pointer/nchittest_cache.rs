//! # WM_NCHITTEST キャッシュ
//!
//! WM_NCHITTEST の高頻度呼び出しに対するパフォーマンス最適化を提供する。
//! 同一座標での重複ヒットテストをスキップし、World 借用オーバーヘッドを削減する。
//!
//! ## 設計
//! - thread_local! + RefCell パターンで内部可変性を提供
//! - HWND をキーとしたエントリ管理（HashMap）
//! - try_tick_world() 終了時に全エントリをクリア

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::bindings::{HTCLIENT, HTTRANSPARENT, HWND, LRESULT, POINT, ScreenToClient};
use tracing::trace;

use crate::ecs::window::window_insets::to_standing_point;
use crate::ecs::world::EcsWorld;
use crate::ecs::{PointF, hit_test_in_window};

/// 当たりがある・または左を押している間は HTCLIENT、どちらでもなければ HTTRANSPARENT。
///
/// 左ボタンを押している間は、透明領域でも HTCLIENT を返す（ドラッグ操作の継続性のため）。
fn answer(hit: bool, held: bool) -> LRESULT {
    if hit || held {
        HTCLIENT as LRESULT
    } else {
        HTTRANSPARENT as LRESULT
    }
}

// ============================================================================
// キャッシュエントリ
// ============================================================================

/// キャッシュエントリ
struct NchittestCacheEntry {
    /// スクリーン座標（物理ピクセル）
    screen_point: (i32, i32),
    /// WM_NCHITTEST 戻り値
    lresult: LRESULT,
}

// ============================================================================
// スレッドローカルキャッシュ
// ============================================================================

thread_local! {
    /// HWND ごとの WM_NCHITTEST 結果キャッシュ
    static NCHITTEST_CACHE: RefCell<HashMap<isize, NchittestCacheEntry>>
        = RefCell::new(HashMap::new());
}

// ============================================================================
// キャッシュ操作API
// ============================================================================

/// キャッシュルックアップ
fn lookup(hwnd: HWND, screen_point: (i32, i32)) -> Option<LRESULT> {
    NCHITTEST_CACHE.with(|cache| {
        let cache = cache.borrow();
        if let Some(entry) = cache.get(&(hwnd as isize)) {
            if entry.screen_point == screen_point {
                return Some(entry.lresult);
            }
        }
        None
    })
}

/// キャッシュ挿入
fn insert(hwnd: HWND, screen_point: (i32, i32), lresult: LRESULT) {
    NCHITTEST_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.insert(
            hwnd as isize,
            NchittestCacheEntry {
                screen_point,
                lresult,
            },
        );
    });
}

// ============================================================================
// 公開API
// ============================================================================

/// キャッシュ付き WM_NCHITTEST 処理
///
/// # Arguments
/// - `hwnd`: ウィンドウハンドル
/// - `screen_point`: スクリーン座標（lparam から取得済み）
/// - `entity`: ウィンドウエンティティ
/// - `ecs_world`: ECS World（借用元）
///
/// # Returns
/// - `Some(LRESULT)`: HTCLIENT (1) または HTTRANSPARENT (-1)
/// - `None`: 処理失敗時（DefWindowProcW に委譲）
pub fn cached_nchittest(
    hwnd: HWND,
    screen_point: (i32, i32),
    entity: bevy_ecs::prelude::Entity,
    ecs_world: &Rc<RefCell<EcsWorld>>,
) -> Option<LRESULT> {
    if let Some(lresult) = lookup(hwnd, screen_point) {
        trace!(
            hwnd = ?hwnd,
            x = screen_point.0,
            y = screen_point.1,
            lresult = lresult,
            "NCHITTEST cache hit"
        );
        return Some(lresult);
    }

    let mut pt = POINT {
        x: screen_point.0,
        y: screen_point.1,
    };
    // SAFETY: ScreenToClient は HWND と POINT への有効なポインタを必要とする
    if unsafe { !ScreenToClient(hwnd, &mut pt).as_bool() } {
        return None;
    }
    let (x, y) = to_standing_point(hwnd, (pt.x, pt.y));

    let hit_result = match ecs_world.try_borrow() {
        Ok(world_ref) => {
            hit_test_in_window(world_ref.world(), entity, PointF::new(x as f32, y as f32))
        }
        Err(_) => {
            return None;
        }
    };

    // DragState ガード: 左ボタンを押している間は透明領域でも HTCLIENT を強制返却
    // （ドラッグ操作の継続性を保証するため）
    let button_held = crate::ecs::drag::read_drag_state(|state| state.is_button_held());
    let lresult = answer(hit_result.is_some(), button_held);

    insert(hwnd, screen_point, lresult);

    trace!(
        hwnd = ?hwnd,
        x = screen_point.0,
        y = screen_point.1,
        lresult = lresult,
        hit_entity = ?hit_result,
        "NCHITTEST cache miss"
    );

    Some(lresult)
}

/// キャッシュをクリア
///
/// try_tick_world() 終了時に呼び出す。
/// 全ウィンドウのキャッシュエントリを削除する。
pub fn clear_nchittest_cache() {
    NCHITTEST_CACHE.with(|cache| {
        cache.borrow_mut().clear();
    });
}

// ============================================================================
// テスト
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::window::WindowHandle;

    fn test_hwnd(v: usize) -> HWND {
        WindowHandle::from_raw(v as *mut std::ffi::c_void).hwnd()
    }

    /// キャッシュルックアップとインサートの基本動作
    #[test]
    fn test_cache_lookup_insert() {
        // テスト用のダミー HWND
        let hwnd = test_hwnd(12345);
        let screen_point = (100, 200);
        let lresult = 1;

        assert!(lookup(hwnd, screen_point).is_none());

        insert(hwnd, screen_point, lresult);

        assert_eq!(lookup(hwnd, screen_point), Some(lresult));

        assert!(lookup(hwnd, (101, 200)).is_none());

        clear_nchittest_cache();
    }

    /// 異なる HWND で独立したキャッシュ
    #[test]
    fn test_cache_multiple_hwnds() {
        let hwnd1 = test_hwnd(111);
        let hwnd2 = test_hwnd(222);
        let screen_point = (50, 50);
        let lresult1 = 1;
        let lresult2 = -1;

        insert(hwnd1, screen_point, lresult1);
        insert(hwnd2, screen_point, lresult2);

        assert_eq!(lookup(hwnd1, screen_point), Some(lresult1));
        assert_eq!(lookup(hwnd2, screen_point), Some(lresult2));

        clear_nchittest_cache();
    }

    /// キャッシュクリアの動作確認
    #[test]
    fn test_cache_clear() {
        let hwnd = test_hwnd(999);
        let screen_point = (10, 20);
        let lresult = 1;

        insert(hwnd, screen_point, lresult);
        assert!(lookup(hwnd, screen_point).is_some());

        clear_nchittest_cache();
        assert!(lookup(hwnd, screen_point).is_none());
    }

    /// キャッシュ更新の動作確認
    #[test]
    fn test_cache_update() {
        let hwnd = test_hwnd(777);
        let point1 = (100, 100);
        let point2 = (200, 200);
        let lresult1 = 1;
        let lresult2 = -1;

        insert(hwnd, point1, lresult1);
        assert_eq!(lookup(hwnd, point1), Some(lresult1));

        insert(hwnd, point2, lresult2);
        // 古い座標はヒットしない
        assert!(lookup(hwnd, point1).is_none());
        // 新しい座標がヒット
        assert_eq!(lookup(hwnd, point2), Some(lresult2));

        clear_nchittest_cache();
    }

    /// 透過になるのは「当たりなし」かつ「左を押していない」ときだけ
    #[test]
    fn test_answer_four_combinations() {
        let client = HTCLIENT as LRESULT;
        let transparent = HTTRANSPARENT as LRESULT;
        assert_eq!(answer(false, false), transparent);
        assert_eq!(answer(true, false), client);
        assert_eq!(answer(false, true), client);
        assert_eq!(answer(true, true), client);
    }
}
