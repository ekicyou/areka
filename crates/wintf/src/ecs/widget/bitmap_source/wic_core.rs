//! WicCore - WIC関連リソース（Device Lostの影響を受けない）
//!
//! WICはCPUベースのイメージ処理のため、GPUのDevice Lostとは独立。
//! GraphicsCore.invalidate()時もWicCoreは有効なまま。

use bevy_ecs::prelude::*;
use std::sync::OnceLock;
use windows_core::{Error, Interface, Result};

use crate::bindings::{
    CLSCTX_INPROC_SERVER, CLSID_WICImagingFactory2, CoCreateInstance, CoIncrementMTAUsage,
    E_POINTER, IWICImagingFactory2,
};
use crate::com::shared::WICImagingFactory2;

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
    let mut cookie = core::ptr::null_mut();
    // SAFETY: Win32 境界。`CoIncrementMTAUsage` は暗黙 MTA をプロセス寿命で常駐させる
    // 純粋な COM ランタイム操作で、事前の apartment 初期化を要さない（任意スレッドから
    // 呼び出し可）。返る `CO_MTA_USAGE_COOKIE`（`!Send`）は **意図的に leak** する:
    // 目的はプロセス寿命 MTA の維持であり、`CoDecrementMTAUsage`（cookie を消費）は
    // 決して呼ばない。`CO_MTA_USAGE_COOKIE` は生のポインタで Drop は無く、
    // cookie を捨てても MTA は解体されない。出の場所 `cookie` は呼び出しの間生きている。
    unsafe { CoIncrementMTAUsage(&mut cookie) }.ok()?;
    // 並行初回で複数スレッドが increment しても、decrement しないため過剰増分は無害。
    let _ = MTA_KEEPER.set(());
    Ok(())
}

fn create_instance() -> Result<IWICImagingFactory2> {
    let mut factory: Option<IWICImagingFactory2> = None;
    // SAFETY: 出の場所は `Option<IWICImagingFactory2>`（null の COM のポインタと同じ表現）で、渡す IID はその型の IID。
    // 成功なら COM が参照 1 つを書き、`Option` が解放を引き受ける。
    unsafe {
        CoCreateInstance(
            &CLSID_WICImagingFactory2,
            core::ptr::null_mut(),
            CLSCTX_INPROC_SERVER as u32,
            &IWICImagingFactory2::IID,
            (&mut factory as *mut Option<IWICImagingFactory2>).cast(),
        )
        .ok()?;
    }
    factory.ok_or_else(|| Error::from_hresult(E_POINTER))
}

/// WIC関連リソース
///
/// WICファクトリを保持し、画像デコード機能を提供する。
/// Device Lostの影響を受けない独立リソース。
#[derive(Resource, Clone)]
pub struct WicCore {
    factory: WICImagingFactory2,
}

// SAFETY: WicCore は `WICImagingFactory2` を持つ。
// 作る: UI スレッド（`EcsWorld::new` が資源として入れる）。使う: 例外として作るスレッドと使うスレッドが違う。UI スレッドで
// 複製し、`WintfTaskPool` の作業スレッドへ移して `factory()` を使う（wintf の `on_bitmap_source_add` の解読と、使う側の crate の
// `BitmapSourceResource::from_pbgra`。どちらも `WintfTaskPool::spawn` の閉包が捕まえる COM はこの型だけ）。捨てる: 資源は UI スレッド（UI スレッドが持つ World と一緒に落ちる）、
// 複製は作業スレッド（仕事の終わりに落ちる）。
// 健全な理由: WIC のオブジェクトは free-threaded で、`WicCore::new` は `CoCreateInstance` の前に `ensure_process_mta`
// （`CoIncrementMTAUsage`）でプロセス寿命の暗黙の MTA を自ら確立するので、工場は呼び手のアパートメントに依らず生きた COM の上に在り、
// どのスレッドから同時に呼んでも、どのスレッドで解放してもよい。
unsafe impl Send for WicCore {}
// SAFETY: 共有の参照 `&WicCore` は UI スレッドの係と、複製を持つ作業スレッドの仕事が同時に使いうるが、WIC のオブジェクトは free-threaded なので同時の呼び出しも安全。
unsafe impl Sync for WicCore {}

impl WicCore {
    /// WicCoreを作成
    pub fn new() -> Result<Self> {
        // factory 生成に先立ち、プロセス寿命の暗黙 MTA を自己確立する（借り物 MTA 解体に伴う use-after-free の根絶）。
        ensure_process_mta()?;
        create_instance().map(|factory| Self {
            factory: WICImagingFactory2::new(factory),
        })
    }

    /// WICファクトリへの参照を取得
    pub fn factory(&self) -> &WICImagingFactory2 {
        &self.factory
    }
}
