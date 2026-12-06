//! BitmapSource リソースコンポーネント
//!
//! CPU側（BitmapSourceResource）とGPU側（BitmapSourceGraphics）のリソース。

use super::alpha_mask::AlphaMask;
use bevy_ecs::prelude::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Imaging::IWICBitmapSource;

/// CPU側画像リソース（WIC BitmapSource + αマスク）
#[derive(Component)]
pub struct BitmapSourceResource {
    source: IWICBitmapSource,
    alpha_mask: Option<AlphaMask>,
}

// SAFETY: BitmapSourceResource は `IWICBitmapSource` を持つ。
// 作る: 例外として `WintfTaskPool` の作業スレッド（`on_bitmap_source_add` が出す解読の仕事）で作り、
// mpsc で UI スレッドへ移す（作るスレッドと使うスレッドが違う）。使う: UI スレッドの係だけ
// （`single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定し、Input の
// `drain_task_pool_commands` で World へ入る。以後は `source()` の読みだけ）。捨てる: UI スレッド
// （UI スレッドが持つ World と一緒に落ちる）。例外として受け手が無く `tx.send` が失敗したときは作業スレッドで落ちる。
// 健全な理由: WIC のオブジェクトは free-threaded で、プロセスは MTA（`CoInitializeEx(COINIT_MULTITHREADED)`）
// なので、作業スレッドから UI スレッドへ渡しても直に呼べ、どちらのスレッドで解放してもよい。移した後に作業スレッドは触らない。
unsafe impl Send for BitmapSourceResource {}
// SAFETY: 共有の参照 `&BitmapSourceResource` を持つのは UI スレッドの係だけ（上と同じスケジュールの固定）で、WIC のオブジェクトは free-threaded なので読みが重なっても安全。
unsafe impl Sync for BitmapSourceResource {}

impl BitmapSourceResource {
    /// WIC BitmapSourceから作成
    pub fn new(source: IWICBitmapSource) -> Self {
        Self {
            source,
            alpha_mask: None,
        }
    }

    /// BitmapSourceへの参照を取得
    pub fn source(&self) -> &IWICBitmapSource {
        &self.source
    }

    /// αマスクへの参照を取得
    pub fn alpha_mask(&self) -> Option<&AlphaMask> {
        self.alpha_mask.as_ref()
    }

    /// αマスクを設定（非同期生成完了時に呼び出し）
    pub fn set_alpha_mask(&mut self, mask: AlphaMask) {
        self.alpha_mask = Some(mask);
    }
}

/// GPU側画像リソース（D2D Bitmap）
///
/// BitmapSourceのon_add時にOption::Noneで作成され、
/// BitmapSourceResourceが追加されたらD2D Bitmapを生成する。
///
/// # Device Lost対応
/// 既存のVisualGraphics/SurfaceGraphicsと同じパターン:
/// - invalidate_dependent_componentsシステムがDevice Lost時にinvalidate()を呼ぶ
/// - 次フレームでis_valid() == falseを検出しBitmapを再生成
#[derive(Component, Default)]
pub struct BitmapSourceGraphics {
    bitmap: Option<ID2D1Bitmap1>,
}

// SAFETY: BitmapSourceGraphics は `ID2D1Bitmap1` を持つ。
// 作る: UI スレッド（`on_bitmap_source_add` の hook が空で入れ、Draw の `draw_bitmap_sources` が絵を据える。
// `single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定する）。使う: 同じ UI スレッドの係だけ
// （触る係は `par_iter`／`ComputeTaskPool` へ仕事を出さず、`WintfTaskPool::spawn` の閉包はこの型を捕まえない）。
// 捨てる: UI スレッド（装置の失いで外すか、UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: 欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for BitmapSourceGraphics {}
// SAFETY: 共有の参照 `&BitmapSourceGraphics` を持つのは UI スレッドの係だけ（上と同じスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for BitmapSourceGraphics {}

impl BitmapSourceGraphics {
    /// 空のBitmapSourceGraphicsを作成
    pub fn new() -> Self {
        Self { bitmap: None }
    }

    /// Bitmapへの参照を取得
    pub fn bitmap(&self) -> Option<&ID2D1Bitmap1> {
        self.bitmap.as_ref()
    }

    /// Bitmapを設定
    pub fn set_bitmap(&mut self, bitmap: ID2D1Bitmap1) {
        self.bitmap = Some(bitmap);
    }

    /// Device Lost時にBitmapを無効化
    pub fn invalidate(&mut self) {
        self.bitmap = None;
    }

    /// Bitmapが有効か判定
    pub fn is_valid(&self) -> bool {
        self.bitmap.is_some()
    }
}

impl std::fmt::Debug for BitmapSourceGraphics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BitmapSourceGraphics")
            .field("bitmap", &self.bitmap.is_some())
            .finish()
    }
}
