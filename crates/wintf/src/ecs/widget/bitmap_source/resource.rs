//! BitmapSource リソースコンポーネント
//!
//! CPU側（BitmapSourceResource）とGPU側（BitmapSourceGraphics）のリソース。

use super::alpha_mask::AlphaMask;
use super::systems::pbgra32_layout;
use super::wic_core::WicCore;
use crate::bindings::{E_INVALIDARG, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory2};
use crate::com::shared::{D2D1Bitmap1, WICBitmapSource};
use bevy_ecs::prelude::*;
use windows_core::{Error, Result};

/// CPU側画像リソース（WIC BitmapSource + αマスク）
#[derive(Component)]
pub struct BitmapSourceResource {
    source: WICBitmapSource,
    alpha_mask: Option<AlphaMask>,
}

// SAFETY: BitmapSourceResource は `WICBitmapSource` を持つ。
// 作る: 例外として `WintfTaskPool` の作業スレッド（`on_bitmap_source_add` が出す解読の仕事と、使う側の crate が `from_pbgra` を呼ぶ仕事）で作り、
// mpsc で UI スレッドへ移す（作るスレッドと使うスレッドが違う）。使う: UI スレッドの係だけ
// （`single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定し、Input の
// `drain_task_pool_commands` で World へ入る。以後は `source()` の読みだけ）。捨てる: UI スレッド
// （UI スレッドが持つ World と一緒に落ちる）。例外として受け手が無く `tx.send` が失敗したときと、仕事が渡す前に絵を捨てたときは、作業スレッドで落ちる。
// 健全な理由: WIC のオブジェクトは free-threaded で、プロセスは MTA（`CoInitializeEx(COINIT_MULTITHREADED)`）
// なので、作業スレッドから UI スレッドへ渡しても直に呼べ、どちらのスレッドで解放してもよい。移した後に作業スレッドは触らない。
unsafe impl Send for BitmapSourceResource {}
// SAFETY: 共有の参照 `&BitmapSourceResource` を持つのは UI スレッドの係だけ（上と同じスケジュールの固定）で、WIC のオブジェクトは free-threaded なので読みが重なっても安全。
unsafe impl Sync for BitmapSourceResource {}

impl BitmapSourceResource {
    /// WIC BitmapSourceから作成
    pub fn new(source: WICBitmapSource) -> Self {
        Self {
            source,
            alpha_mask: None,
        }
    }

    /// メモリの画素（PBGRA32・1 行 `stride` バイト）の写しから作成
    ///
    /// `stride` が 1 行の画素より狭いか、`pixels` が `stride * height` バイトに足りなければ `Err` を返す。
    pub fn from_pbgra(
        wic: &WicCore,
        width: u32,
        height: u32,
        stride: u32,
        pixels: &[u8],
    ) -> Result<Self> {
        let pixels = pbgra32_layout(width, height)
            .filter(|&(row, _)| stride >= row)
            .and_then(|_| stride.checked_mul(height))
            .and_then(|size| pixels.get(..size as usize))
            .ok_or_else(|| {
                Error::new(
                    E_INVALIDARG,
                    format!(
                        "pbgra {width}x{height} stride {stride} len {}",
                        pixels.len()
                    ),
                )
            })?;
        let factory: &IWICImagingFactory2 = wic.factory().as_interface();
        // SAFETY: `pixels` はちょうど `stride * height` バイト（足りなければ上で `Err` を返す）で、その長さを大きさとして渡す。
        // WIC は呼び出しの間だけ画素を読んで写しを持ち、渡した先へは書かない。
        let bitmap = unsafe {
            factory.CreateBitmapFromMemory(
                width,
                height,
                &GUID_WICPixelFormat32bppPBGRA,
                stride,
                pixels.len() as u32,
                pixels.as_ptr().cast_mut(),
            )
        }?;
        Ok(Self::new(WICBitmapSource::new((*bitmap).clone())))
    }

    /// BitmapSourceへの参照を取得
    pub fn source(&self) -> &WICBitmapSource {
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
    bitmap: Option<D2D1Bitmap1>,
}

// SAFETY: BitmapSourceGraphics は `D2D1Bitmap1` を持つ。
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
    pub fn bitmap(&self) -> Option<&D2D1Bitmap1> {
        self.bitmap.as_ref()
    }

    /// Bitmapを設定
    pub fn set_bitmap(&mut self, bitmap: D2D1Bitmap1) {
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
