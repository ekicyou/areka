//! WucGraphicsResource — Windows.UI.Composition (WUC) 合成デバイスの遅延初期化管理
//!
//! GraphicsCore とは独立した ECS Resource として WUC デバイス群
//! （`Compositor` / `CompositionGraphicsDevice` / `DispatcherQueueController`）を
//! 管理する。WUC モードのウィンドウが初めて必要になった時点で初期化（遅延初期化）。

use crate::bindings::{
    DQTAT_COM_NONE, DispatcherQueue, ICompositor5, ICompositor6, ICompositorInterop, ID2D1Device,
};
use crate::com::shared::{CompositionGraphicsDevice, Compositor, DispatcherQueueController};
use bevy_ecs::prelude::*;
use tracing::{debug, info};
use windows_core::{Interface, Result};

use crate::com::wuc::{CompositorInteropExt, create_dispatcher_queue_controller};

/// WUC 合成デバイス群の内部構造体。
///
/// フィールド宣言順は `compositor` → `graphics_device` → `dq_controller`
/// （**controller を最後**）で固定する。Rust の宣言順 drop により
/// DispatcherQueueController が Compositor より**後**に drop され、終了時ドレインが
/// 成立する。
struct WucGraphicsResourceInner {
    compositor: Compositor,
    /// 切り抜きの図形と切り抜きを作る口（`Compositor` の別の面・作るときに 1 度だけ取る）。
    compositor5: ICompositor5,
    compositor6: ICompositor6,
    graphics_device: CompositionGraphicsDevice,
    // dq_controller は読み出さず、Compositor より後に drop させるためだけに保持する
    // （終了時ドレインの前提）。ゆえに dead_code を許可する。
    //
    // `Option`: 当該スレッドに既に DispatcherQueue が存在する場合（＝別の所有者が既に
    // controller を持つ・例: 共有 GPU オーナースレッドの常駐 controller）は**新規 controller を
    // 作らず既存 DQ を再利用**し `None` を保持する。`DQTYPE_THREAD_CURRENT` は 1 スレッド 1
    // controller ゆえ、同一スレッド上で controller を作り直すと `0x8001010E`（already created）
    // で失敗し、かつ生成/破棄の反復がプロセス内にリークする。
    #[allow(dead_code)]
    dq_controller: Option<DispatcherQueueController>,
}

/// WUC 合成デバイス群（`Compositor` / `CompositionGraphicsDevice` /
/// `DispatcherQueueController`）を遅延初期化し、WUC パイプライン専用リソースとして
/// 管理する ECS Resource。
///
/// `Option<Inner>` パターンにより、`invalidate()` でリソースを無効化し、
/// 次フレームで再初期化可能。
#[derive(Resource)]
pub struct WucGraphicsResource {
    inner: Option<WucGraphicsResourceInner>,
}

// SAFETY: WucGraphicsResource は `Compositor`（とその面 `ICompositor5`・`ICompositor6`）・`CompositionGraphicsDevice`・`DispatcherQueueController` を持つ。
// 作る: UI スレッド（GraphicsSetup の `init_wuc_resource`。controller は `DQTYPE_THREAD_CURRENT` で UI スレッドに結び付く。
// `single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定する）。使う: 同じ UI スレッドの係だけ（GraphicsSetup の
// `init_window_graphics`・`invalidate_dependent_components`、PreRenderSurface の `visual_resource_management_system`・
// `update_draw_trees`・`deferred_surface_creation_system`、GraphicsSetup・PreRenderSurface の実行の条件 `wuc_ready`
// （`is_valid` を読む）、Composition の `clip_sync_system`、wintf の外では
// areka-runtime の `run_attach_phase`・areka-emo-text の `present_actor`／`present_markers` が UI スレッドの World から読む。
// 係はどれも `par_iter`／`ComputeTaskPool` へ仕事を出さない。例外の PostLayout の `sync_simple_arrangements`・
// `propagate_global_arrangements`（`sync_simple_transforms`・`propagate_parent_transforms` の `par_iter_mut`）は COM を持たない
// `Arrangement` の系だけを触る）。
// 捨てる: UI スレッド（`invalidate_dependent_components` が `invalidate` で放すか、`init_wuc_resource` が入れ替えるか、
// UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: WUC のオブジェクトは UI スレッドに結び付き中で同期しないが、欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for WucGraphicsResource {}
// SAFETY: 共有の参照 `&WucGraphicsResource` を持つのは UI スレッドの係だけ（上と同じスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for WucGraphicsResource {}

impl std::fmt::Debug for WucGraphicsResource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WucGraphicsResource")
            .field("is_valid", &self.is_valid())
            .finish()
    }
}

impl WucGraphicsResource {
    /// WUC 合成デバイスを初期化する。GraphicsCore の D2D デバイスに依存。
    ///
    /// # 初期化順序
    /// 1. `create_dispatcher_queue_controller(DQTAT_COM_NONE)`（Compositor 生成前）。
    ///    apartment は `DQTAT_COM_NONE`（実測で確定: 本番 UI スレッドは MTA であり、
    ///    MTA では apartment 不変の NONE が正解。ASTA は MTA で RPC_E_CHANGED_MODE になる）。
    /// 2. `Compositor::new()`。
    /// 3. `compositor.cast::<ICompositorInterop>().CreateGraphicsDevice(d2d_device)`。
    ///
    /// # Arguments
    /// * `d2d_device` - D2D デバイス参照（GraphicsCore から取得）
    ///
    /// # Errors
    /// COM/WinRT デバイス初期化に失敗した場合
    pub fn new<T: Interface>(d2d_device: &T) -> Result<Self> {
        let d2d_device: &ID2D1Device = d2d_device.as_interface();
        info!("[WucGraphicsResource] Initialization started");

        // (1) DispatcherQueue の確保（Compositor 生成前・apartment は NONE）。
        //     当該スレッドに既に DispatcherQueue があれば**再利用**し、新規 controller を作らない。
        let dq_controller = match DispatcherQueue::GetForCurrentThread() {
            Ok(_existing) => {
                debug!("[WucGraphicsResource] 既存スレッド DispatcherQueue を再利用");
                None
            }
            Err(_) => Some(create_dispatcher_queue_controller(DQTAT_COM_NONE)?),
        };

        let compositor = crate::bindings::Compositor::new()?;
        let compositor5: ICompositor5 = compositor.cast()?;
        let compositor6: ICompositor6 = compositor.cast()?;

        let interop: ICompositorInterop = compositor.cast()?;
        let graphics_device =
            CompositionGraphicsDevice::new(interop.create_graphics_device(d2d_device)?);

        info!("[WucGraphicsResource] Initialization completed");

        // controller 最後の順で構築（宣言順 drop 保証）。
        Ok(Self {
            inner: Some(WucGraphicsResourceInner {
                compositor: Compositor::new(compositor),
                compositor5,
                compositor6,
                graphics_device,
                dq_controller,
            }),
        })
    }

    /// 未初期化状態の WucGraphicsResource を作成する。
    ///
    /// テスト用。`is_valid()` は `false` を返す。
    pub fn new_empty() -> Self {
        Self { inner: None }
    }

    /// 全 WUC リソースを無効化する。
    ///
    /// デバイスロスト時に再初期化トリガから呼ばれる。次フレームの init 経路で再生成される。
    /// `inner = None` により宣言順 drop（controller を最後に解放）される。
    pub fn invalidate(&mut self) {
        if self.inner.is_some() {
            debug!("[WucGraphicsResource] Invalidated");
        }
        self.inner = None;
    }

    /// WUC デバイスが有効かどうかを返す。
    pub fn is_valid(&self) -> bool {
        self.inner.is_some()
    }

    /// Compositor への Option アクセサ
    pub fn compositor(&self) -> Option<&Compositor> {
        self.inner.as_ref().map(|i| &i.compositor)
    }

    /// 切り抜きを作る `Compositor` の口への Option アクセサ
    pub(crate) fn clip_compositor(&self) -> Option<(&ICompositor5, &ICompositor6)> {
        self.inner
            .as_ref()
            .map(|i| (&i.compositor5, &i.compositor6))
    }

    /// CompositionGraphicsDevice への Option アクセサ
    pub fn graphics_device(&self) -> Option<&CompositionGraphicsDevice> {
        self.inner.as_ref().map(|i| &i.graphics_device)
    }
}

#[cfg(test)]
mod tests {
    use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
    use crate::ecs::graphics::GraphicsCore;
    use crate::ecs::graphics::wuc_resource::WucGraphicsResource;
    use std::ptr::null_mut;

    /// WucGraphicsResource の遅延ライフサイクル統合テスト。
    ///
    /// 本番同様に COM を MTA 初期化してから `new` を呼ぶ（`new()` は
    /// `DQTAT_COM_NONE` を使うため COM 未初期化スレッドでは失敗する）。
    /// `DispatcherQueue` は 1 スレッド 1 つのため、全アサーションを 1 本に集約する。
    #[test]
    fn wuc_graphics_resource_lifecycle() {
        // 本番の UI スレッド（MTA）を再現。S_FALSE / RPC_E_CHANGED_MODE は無視。
        unsafe {
            let _ = CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32);
        }

        let core = GraphicsCore::new().expect("GraphicsCore::new 失敗（HARDWARE デバイス生成）");
        let d2d = core.d2d_device().expect("d2d_device が None");

        let resource = WucGraphicsResource::new(d2d.get()).expect("WucGraphicsResource::new 失敗");

        assert!(resource.is_valid(), "new 後は is_valid が true");
        assert!(resource.compositor().is_some(), "compositor() が Some");
        assert!(
            resource.graphics_device().is_some(),
            "graphics_device() が Some"
        );

        let mut resource = resource;
        resource.invalidate();
        assert!(!resource.is_valid(), "invalidate 後は is_valid が false");
        assert!(
            resource.compositor().is_none(),
            "invalidate 後 compositor() が None"
        );
        assert!(
            resource.graphics_device().is_none(),
            "invalidate 後 graphics_device() が None"
        );

        let empty = WucGraphicsResource::new_empty();
        assert!(!empty.is_valid(), "new_empty は is_valid が false");

        // ドレイン/drop 順の健全性: 生きた Resource を drop してもクラッシュしないこと
        // （controller 最後 drop の健全性）。スコープ終了で drop される。
        let live = WucGraphicsResource::new(d2d.get()).expect("再生成失敗");
        assert!(live.is_valid());
        drop(live); // controller が compositor より後に drop される（宣言順）— panic しないこと。

        println!("[TEST PASS] WucGraphicsResource lifecycle (new/invalidate/new_empty/drop)");
    }
}
