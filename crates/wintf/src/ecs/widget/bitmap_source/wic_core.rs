//! WicCore - WIC関連リソース（Device Lostの影響を受けない）
//!
//! WICはCPUベースのイメージ処理のため、GPUのDevice Lostとは独立。
//! GraphicsCore.invalidate()時もWicCoreは有効なまま。

use bevy_ecs::prelude::*;
use std::sync::OnceLock;
use windows::Win32::Graphics::Imaging::D2D::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::core::Result;

/// プロセス寿命の暗黙 MTA を一度だけ確立するためのガード（cookie は保持しない＝leak）。
static MTA_KEEPER: OnceLock<()> = OnceLock::new();

/// WIC factory 生成に先立ち、プロセス寿命の暗黙 MTA を確立する。
///
/// layout 等のテストバイナリは `CoInitializeEx` を呼ばないため、`WicCore::new()` の
/// `CoCreateInstance` が並走テストの副作用で立つ一時的 MTA の窓で成功しうる。その MTA が
/// 解体されると COM ランタイムごと factory が解放され、`EcsWorld` drop 時の
/// `IUnknown::Release` が use-after-free（0xC0000005）を起こす。
///
/// `CoIncrementMTAUsage` で暗黙 MTA を自ら常駐させる。返る `CO_MTA_USAGE_COOKIE` は保持せず
/// leak する（`CoDecrementMTAUsage` は呼ばない）。`OnceLock` で初回のみ確立し、以降は no-op。
/// 失敗（極稀）は `Err` 伝播し、panic しない（縮退は呼び元 `world/mod.rs` の log-first が担う）。
fn ensure_process_mta() -> Result<()> {
    if MTA_KEEPER.get().is_some() {
        return Ok(());
    }
    // SAFETY: Win32 境界。`CoIncrementMTAUsage` は暗黙 MTA をプロセス寿命で常駐させる
    // 純粋な COM ランタイム操作で、事前の apartment 初期化を要さない（任意スレッドから
    // 呼び出し可）。返る `CO_MTA_USAGE_COOKIE`（`!Send`）は **意図的に leak** する:
    // 目的はプロセス寿命 MTA の維持であり、`CoDecrementMTAUsage`（cookie を消費）は
    // 決して呼ばない。windows-rs 0.62.2 の `CO_MTA_USAGE_COOKIE` に Drop は無く、
    // cookie を drop しても MTA は解体されない。
    let _cookie = unsafe { CoIncrementMTAUsage()? };
    // 並行初回で複数スレッドが increment しても、decrement しないため過剰増分は無害。
    let _ = MTA_KEEPER.set(());
    Ok(())
}

/// WIC関連リソース
///
/// WICファクトリを保持し、画像デコード機能を提供する。
/// Device Lostの影響を受けない独立リソース。
#[derive(Resource, Clone)]
pub struct WicCore {
    factory: IWICImagingFactory2,
}

// SAFETY: WicCore は `IWICImagingFactory2` を持つ。
// 作る: UI スレッド（`EcsWorld::new` が資源として入れる）。使う: 例外として作るスレッドと使うスレッドが違う。UI スレッドの hook
// `on_bitmap_source_add` が複製し、`WintfTaskPool` の作業スレッドへ移して `factory()` で解読に使う（wintf の中で
// `WintfTaskPool::spawn` の閉包が捕まえる COM はこの型だけ）。捨てる: 資源は UI スレッド（UI スレッドが持つ World と一緒に落ちる）、
// 複製は作業スレッド（仕事の終わりに落ちる）。
// 健全な理由: WIC のオブジェクトは free-threaded で、`WicCore::new` は `CoCreateInstance` の前に `ensure_process_mta`
// （`CoIncrementMTAUsage`）でプロセス寿命の暗黙の MTA を自ら確立するので、工場は呼び手のアパートメントに依らず生きた COM の上に在り、
// どのスレッドから同時に呼んでも、どのスレッドで解放してもよい。
unsafe impl Send for WicCore {}
// SAFETY: 共有の参照 `&WicCore` は UI スレッドの係と、複製を持つ作業スレッドの解読が同時に使いうるが、WIC のオブジェクトは free-threaded なので同時の呼び出しも安全。
unsafe impl Sync for WicCore {}

impl WicCore {
    /// WicCoreを作成
    pub fn new() -> Result<Self> {
        // factory 生成に先立ち、プロセス寿命の暗黙 MTA を自己確立する（借り物 MTA 解体に伴う use-after-free の根絶）。
        ensure_process_mta()?;
        let factory: IWICImagingFactory2 =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER)? };
        Ok(Self { factory })
    }

    /// WICファクトリへの参照を取得
    pub fn factory(&self) -> &IWICImagingFactory2 {
        &self.factory
    }
}
