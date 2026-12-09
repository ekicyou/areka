use crate::bindings::*;
use crate::com::d2d::*;
use crate::com::d3d11::*;
use crate::com::dwrite::*;
use crate::com::shared::{
    D2D1Device, D2D1DeviceContext, D2D1Factory, D3D11Device, DWriteFactory2, DXGIDevice4,
};
use crate::ecs::window::ModuleHandle;
use bevy_ecs::prelude::*;
use core::ffi::c_void;
use core::ptr::null_mut;
use tracing::{debug, error, info, warn};
use windows_core::{Error, HRESULT, Interface, PCWSTR, Result};

#[derive(Debug)]
struct GraphicsCoreInner {
    pub d3d: D3D11Device,
    pub dxgi: IDXGIDevice4,
    pub d2d_factory: ID2D1Factory1,
    pub d2d: ID2D1Device,
    pub d2d_device_context: ID2D1DeviceContext, // グローバル共有DeviceContext
    pub dwrite_factory: DWriteFactory2,
    /// 装置の失いの OS の知らせ（持つだけで捨てるときに後始末する・登録に失敗したら None・描画の失敗で気づく道だけで動く）。
    _lost_watch: Option<DeviceLostWatch>,
}

/// 装置の失いの OS の知らせ: 預けたイベント・スレッドプールの待ち・知らせの登録の札。
///
/// 捨てるとき（作り直しと `invalidate()`）に、待ちを終わるまで待って外し、知らせの登録を外し、
/// 最後にイベントを閉じる。
#[derive(Debug)]
struct DeviceLostWatch {
    device: ID3D11Device4,
    cookie: u32,
    event: HANDLE,
    wait: HANDLE,
}

impl DeviceLostWatch {
    fn register(d3d: &ID3D11Device, on_lost: fn()) -> Result<Self> {
        let device: ID3D11Device4 = d3d.cast()?;
        // 自動で戻るイベント: 1 回鳴るごとに待ちの係が 1 回だけ呼ばれる。
        // SAFETY: Windows API 境界。属性も名前も渡さない。
        let event = unsafe { CreateEventW(null_mut(), false.into(), false.into(), PCWSTR::null()) };
        if event.is_null() {
            return Err(Error::from_thread());
        }
        let mut cookie = 0;
        // SAFETY: Windows API 境界。event は今作った生きたイベントで、出の先は生きている u32 1 つ。
        if let Err(e) = unsafe { device.RegisterDeviceRemovedEvent(event, &mut cookie) }.ok() {
            // SAFETY: 今作って誰にも渡していないイベントを閉じる。
            if let Err(close) = unsafe { CloseHandle(event) }.ok() {
                error!(error = ?close, "[GraphicsCore] CloseHandle of device-removed event failed");
            }
            return Err(e);
        }
        // 待ちの登録に失敗したら、ここで捨てて Drop に札とイベントを片づけさせる。
        let mut watch = Self {
            device,
            cookie,
            event,
            wait: null_mut(),
        };
        // SAFETY: Windows API 境界。出の先は生きている HANDLE 1 つで、context は `fn()` のポインタ（'static）。
        unsafe {
            RegisterWaitForSingleObject(
                &mut watch.wait,
                event,
                Some(on_device_lost_signal),
                on_lost as *mut c_void,
                INFINITE,
                WT_EXECUTEDEFAULT as u32,
            )
        }
        .ok()?;
        Ok(watch)
    }
}

impl Drop for DeviceLostWatch {
    fn drop(&mut self) {
        if !self.wait.is_null() {
            // INVALID_HANDLE_VALUE＝走っている係が終わるまで待ってから外す。
            // SAFETY: wait は登録が書いた待ちの handle で、ここで 1 度だけ外す。
            if let Err(e) = unsafe { UnregisterWaitEx(self.wait, INVALID_HANDLE_VALUE) }.ok() {
                error!(error = ?e, "[GraphicsCore] UnregisterWaitEx of device-removed wait failed");
            }
        }
        // SAFETY: cookie は同じ装置の登録が返した札で、ここで 1 度だけ外す。
        unsafe { self.device.UnregisterDeviceRemoved(self.cookie) };
        // SAFETY: event は登録で作ったイベントで、待ちと知らせを外した後に 1 度だけ閉じる。
        if let Err(e) = unsafe { CloseHandle(self.event) }.ok() {
            error!(error = ?e, "[GraphicsCore] CloseHandle of device-removed event failed");
        }
    }
}

/// スレッドプールの待ちの係。旗を立てる関数を呼ぶだけで、WUC にも D3D にも触らない。
unsafe extern "system" fn on_device_lost_signal(context: *mut c_void, _timed_out: BOOLEAN) {
    // SAFETY: context は `DeviceLostWatch::register` が渡した `fn()` のポインタ。
    let on_lost: fn() = unsafe { std::mem::transmute(context) };
    on_lost();
}

/// 本番の知らせの係: 描画基盤の旗を立てて UI スレッドを起こす（どのスレッドからでも安全）。
fn mark_graphics_wake() {
    crate::ecs::world::tick_wake::mark(crate::ecs::world::tick_wake::GRAPHICS);
}

/// 描画の準備の先頭の確かめ: 装置が有効なら失いの理由を問い、失いなら無効にして旗を立てる。
///
/// 可変で触るのは失いのときだけ（ふだん可変で触ると変化の印が毎回立ち、下流が控えを捨てる）。
pub fn check_device_removed(gc: Option<ResMut<GraphicsCore>>) {
    let Some(mut gc) = gc else {
        return;
    };
    // SAFETY: Windows API 境界。生きた装置に失いの理由を問うだけ。
    let Some(Err(e)) = gc
        .d3d()
        .map(|d3d| unsafe { d3d.get().GetDeviceRemovedReason() }.ok())
    else {
        return;
    };
    error!(
        removed_reason = ?e.code(),
        "[GraphicsCore] Device removed; invalidating"
    );
    gc.invalidate();
    mark_graphics_wake();
}

/// 描画の装置（D3D11・D2D・DirectWrite）をまとめた資源。
///
/// 下流への約束: 作り直しと装置の失いのとき、この資源の変化の印が立つ。装置に結びつく
/// 控えを持つ側は、変化を見たら控えを捨て、`is_valid()` の間だけ作り直す。
#[derive(Resource, Debug)]
pub struct GraphicsCore {
    inner: Option<GraphicsCoreInner>,
}

// SAFETY: GraphicsCore は D3D11 と DXGI の装置・D2D の工場と装置と DC・DirectWrite の工場・装置の失いの知らせを持つ。
// 作る: UI スレッド（GraphicsSetup の `init_graphics_core`。`single_threaded_schedules` が 13 本のスケジュールを UI スレッドに
// 固定する）。例外として `GraphicsCore::new` を直に呼ぶ使い手（areka-emo-present の `hardware_device`）は呼んだスレッドで作り、
// 装置を複製して同じスレッドで捨てる。使う: UI スレッドの係（GraphicsSetup・PreRenderSurface の実行の条件
// `graphics_core_ready`・`wuc_ready` も含む）と、UI スレッドで `&World` から読む読み戻しと当たり判定。
// 装置の失いの待ちの係（スレッドプールのスレッド）は `fn()` を呼ぶだけでこの型に触らない。
// 捨てる: UI スレッド（GraphicsSetup の `check_device_removed` が `invalidate` で放すか、`init_graphics_core` が入れ替えるか、
// UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: 欄はすべて中で同期する。D2D の工場は `D2D1_FACTORY_TYPE_MULTI_THREADED` で、装置と DC はその工場の系列なので
// D2D が呼び出しを直列化する。D3D11 の装置は `D3D11_CREATE_DEVICE_SINGLETHREADED` を付けずに作るのでスレッド安全で、DXGI は
// 同じオブジェクトの別のインターフェース。DirectWrite の工場は `DWRITE_FACTORY_TYPE_SHARED`。知らせのイベントと待ちの handle は
// Drop でしか触らない。よって作ったスレッドの外から同時に触られても安全。
unsafe impl Send for GraphicsCore {}
// SAFETY: 共有の参照 `&GraphicsCore` を持つのは UI スレッドの係と読み手だけ（上と同じスケジュールの固定）で、欄はすべて中で同期するので同時の読みも安全。
unsafe impl Sync for GraphicsCore {}

impl GraphicsCore {
    pub fn new() -> Result<Self> {
        Self::create(mark_graphics_wake)
    }

    /// WARP（ソフトウェアの D3D）の装置で作る。テストの世界で実 GPU の無い描画の経路を通すための口。
    pub fn new_warp() -> Result<Self> {
        Self::create_on(D3D_DRIVER_TYPE_WARP, mark_graphics_wake)
    }

    /// `on_lost` は装置の失いの OS の知らせが鳴ったとき、スレッドプールから呼ばれる。
    fn create(on_lost: fn()) -> Result<Self> {
        Self::create_on(D3D_DRIVER_TYPE_HARDWARE, on_lost)
    }

    fn create_on(driver: D3D_DRIVER_TYPE, on_lost: fn()) -> Result<Self> {
        info!(?driver, "[GraphicsCore] Initialization started");

        let d3d = create_device_3d(driver)?;
        let dxgi: IDXGIDevice4 = d3d.get().cast()?;
        let d2d_factory = create_d2d_factory()?;
        // 公開する工場から装置を作る（D2D1CreateDevice は別の工場を新しく作ってしまう）。
        // SAFETY: Windows API 境界。dxgi は今作った生きた装置。
        let d2d = unsafe { d2d_factory.CreateDevice(&dxgi)? };

        let d2d_device_context = d2d.create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        debug!("[GraphicsCore] Global DeviceContext created");

        let dwrite_factory = dwrite_create_factory(DWRITE_FACTORY_TYPE_SHARED)?;

        let _lost_watch = DeviceLostWatch::register(d3d.get(), on_lost)
            .inspect_err(|e| {
                error!(
                    error = ?e,
                    "[GraphicsCore] Device-removed notice unavailable; relying on draw failures"
                )
            })
            .ok();

        info!("[GraphicsCore] Initialization completed");

        Ok(Self {
            inner: Some(GraphicsCoreInner {
                d3d,
                dxgi,
                d2d_factory,
                d2d,
                d2d_device_context,
                dwrite_factory,
                _lost_watch,
            }),
        })
    }

    pub fn invalidate(&mut self) {
        self.inner = None;
    }

    /// 描画の失敗を受け、装置が失われていれば自分を無効にして true を返す。
    ///
    /// 既に無効なら false（2 度目の記録を出さない）。失いでない失敗の記録は呼び出し元が残す。
    pub(crate) fn note_draw_failure(&mut self, error: &Error) -> bool {
        let Some(removed_reason) = self.lost_reason(error) else {
            return false;
        };
        error!(
            draw_error = ?error.code(),
            removed_reason = ?removed_reason,
            "[GraphicsCore] Device lost; invalidating"
        );
        self.invalidate();
        mark_graphics_wake();
        true
    }

    /// 描画の失敗が装置の失いかだけを判じる（記録も無効化もしない・読み戻しが使う）。無効なら false。
    pub(crate) fn is_lost_failure(&self, error: &Error) -> bool {
        self.lost_reason(error).is_some()
    }

    /// 装置の失いなら `GetDeviceRemovedReason()` の値。失いでないか既に無効なら `None`。
    fn lost_reason(&self, error: &Error) -> Option<HRESULT> {
        let inner = self.inner.as_ref()?;
        // SAFETY: Windows API 境界。生きた装置に失いの理由を問うだけ。
        let removed_reason = match unsafe { inner.d3d.get().GetDeviceRemovedReason() }.ok() {
            Ok(()) => S_OK,
            Err(e) => e.code(),
        };
        is_device_lost(error.code(), removed_reason).then_some(removed_reason)
    }

    pub fn is_valid(&self) -> bool {
        self.inner.is_some()
    }

    pub fn d2d_factory(&self) -> Option<&D2D1Factory> {
        self.inner
            .as_ref()
            .map(|i| D2D1Factory::from_ref::<ID2D1Factory>(&i.d2d_factory))
    }

    pub fn d2d_device(&self) -> Option<&D2D1Device> {
        self.inner.as_ref().map(|i| D2D1Device::from_ref(&i.d2d))
    }

    pub fn dwrite_factory(&self) -> Option<&DWriteFactory2> {
        self.inner.as_ref().map(|i| &i.dwrite_factory)
    }

    /// グローバル共有DeviceContextへの参照を取得
    pub fn device_context(&self) -> Option<&D2D1DeviceContext> {
        self.inner
            .as_ref()
            .map(|i| D2D1DeviceContext::from_ref(&i.d2d_device_context))
    }

    pub fn d3d(&self) -> Option<&D3D11Device> {
        self.inner.as_ref().map(|i| &i.d3d)
    }

    pub fn dxgi(&self) -> Option<&DXGIDevice4> {
        self.inner.as_ref().map(|i| DXGIDevice4::from_ref(&i.dxgi))
    }
}

/// 描画の失敗が装置の失いかを判じる（`removed_reason` は `GetDeviceRemovedReason()` の値）。
pub(crate) fn is_device_lost(draw_error: HRESULT, removed_reason: HRESULT) -> bool {
    removed_reason.is_err()
        || [
            DXGI_ERROR_DEVICE_REMOVED,
            DXGI_ERROR_DEVICE_RESET,
            DXGI_ERROR_DEVICE_HUNG,
            D2DERR_RECREATE_TARGET,
        ]
        .contains(&draw_error)
}

/// D2DFactoryを作成（マルチスレッド対応）
pub(super) fn create_d2d_factory() -> Result<ID2D1Factory1> {
    let mut factory: Option<ID2D1Factory1> = None;
    // SAFETY: 出の場所は `Option<ID2D1Factory1>`（null の COM のポインタと同じ表現）で、成功なら D2D が
    // 参照 1 つを書き、`Option` が解放を引き受ける。工場の設定は渡さない。
    unsafe {
        D2D1CreateFactory(
            D2D1_FACTORY_TYPE_MULTI_THREADED,
            &ID2D1Factory1::IID,
            core::ptr::null(),
            (&mut factory as *mut Option<ID2D1Factory1>).cast::<*mut c_void>(),
        )
        .ok()?;
    }
    factory.ok_or_else(|| Error::from_hresult(E_POINTER))
}

fn create_device_3d(driver: D3D_DRIVER_TYPE) -> Result<D3D11Device> {
    #[cfg(debug_assertions)]
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_DEBUG;

    #[cfg(not(debug_assertions))]
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;

    create_device_3d_with(flags, |flags| {
        d3d11_create_device(
            driver,
            ModuleHandle::from_raw(null_mut()),
            flags,
            None,
            D3D11_SDK_VERSION as u32,
            None,
            None,
        )
    })
}

/// 開発用の旗（D3D11 デバッグ層）が SDK の部品の無さで断られたら、旗を外して作り直す。
fn create_device_3d_with<T>(
    flags: D3D11_CREATE_DEVICE_FLAG,
    mut create: impl FnMut(D3D11_CREATE_DEVICE_FLAG) -> Result<T>,
) -> Result<T> {
    match create(flags) {
        Err(e)
            if flags & D3D11_CREATE_DEVICE_DEBUG != 0
                && e.code() == DXGI_ERROR_SDK_COMPONENT_MISSING =>
        {
            warn!(
                "[GraphicsCore] D3D11 debug layer unavailable (Graphics Tools not installed); creating device without it"
            );
            create(flags & !D3D11_CREATE_DEVICE_DEBUG)
        }
        made => made,
    }
}

// ============================================================
// FrameTime - 高精度フレーム時刻リソース
// ============================================================

/// FrameTime - 高精度フレーム時刻リソース（時計の時刻）
///
/// `FrameCount` と同じ設計パターン。ワールド外（`try_tick_world()` 実行前）で
/// `dola::now()` を呼び出して値を更新する。
/// ワールド内の全システムは同じフレームの時刻値（`.0`）を参照する。
///
/// 時刻基準: `dola::now()`（`QueryUnbiasedInterruptTimePrecise`）
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct FrameTime(pub dola::TimePoint);

#[cfg(test)]
#[path = "core_tests.rs"]
mod core_tests;
