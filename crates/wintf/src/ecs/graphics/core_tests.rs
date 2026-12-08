//! GraphicsCore: 開発用の旗の作り直し・工場の同一性・装置の失いの判定

use super::*;
use crate::bindings::{
    DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET,
    DXGI_ERROR_SDK_COMPONENT_MISSING,
};
use std::cell::RefCell;
use windows_core::Error;

const DEBUG_FLAGS: D3D11_CREATE_DEVICE_FLAG =
    D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_DEBUG;

/// 開発用の旗が SDK の部品の無さで断られたら、旗を外した 2 度目で作れる。
#[test]
fn debug_flag_rejected_for_missing_sdk_retries_without_it() {
    let calls = RefCell::new(Vec::new());
    let made = create_device_3d_with(DEBUG_FLAGS, |flags| {
        calls.borrow_mut().push(flags);
        if flags & D3D11_CREATE_DEVICE_DEBUG != 0 {
            Err(Error::from(DXGI_ERROR_SDK_COMPONENT_MISSING))
        } else {
            Ok(flags)
        }
    });
    assert_eq!(
        made.expect("2 度目で作れる"),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT
    );
    assert_eq!(
        calls.into_inner(),
        vec![DEBUG_FLAGS, D3D11_CREATE_DEVICE_BGRA_SUPPORT]
    );
}

/// ほかの失敗では作り直さず、1 度目の失敗をそのまま返す。
#[test]
fn other_failures_are_returned_without_retry() {
    let calls = RefCell::new(0);
    let made: Result<()> = create_device_3d_with(DEBUG_FLAGS, |_| {
        *calls.borrow_mut() += 1;
        Err(Error::from(E_INVALIDARG))
    });
    assert_eq!(made.unwrap_err().code(), E_INVALIDARG);
    assert_eq!(calls.into_inner(), 1);
}

/// 描く文脈が属する工場は、`d2d_factory()` と同じ物（COM の同一性）。
#[test]
fn device_context_belongs_to_the_exposed_factory() {
    let core = GraphicsCore::new().expect("GraphicsCore");
    let exposed: windows_core::IUnknown =
        core.d2d_factory().expect("factory").get().cast().unwrap();
    let dc = core.device_context().expect("dc").get();
    let mut owner: Option<ID2D1Factory> = None;
    unsafe { dc.GetFactory(&mut owner) };
    let owner: windows_core::IUnknown = owner.expect("GetFactory").cast().unwrap();
    assert_eq!(exposed, owner);
}

/// 失いの判定の真偽表。
#[test]
fn is_device_lost_truth_table() {
    for lost in [
        DXGI_ERROR_DEVICE_REMOVED,
        DXGI_ERROR_DEVICE_RESET,
        DXGI_ERROR_DEVICE_HUNG,
        D2DERR_RECREATE_TARGET,
    ] {
        assert!(is_device_lost(lost, S_OK), "{lost:?} は失い");
    }
    assert!(!is_device_lost(E_INVALIDARG, S_OK));
    assert!(!is_device_lost(E_FAIL, S_OK));
    // 装置が失いの理由を返すなら、描画の失敗の値に依らず失い。
    assert!(is_device_lost(E_INVALIDARG, DXGI_ERROR_DEVICE_REMOVED));
}

/// 健全な実の装置で、失いの値なら無効になり、2 度目は偽。
#[test]
fn note_draw_failure_invalidates_on_device_removed() {
    let mut core = GraphicsCore::new().expect("GraphicsCore");
    assert!(core.note_draw_failure(&Error::from(DXGI_ERROR_DEVICE_REMOVED)));
    assert!(!core.is_valid());
    assert!(!core.note_draw_failure(&Error::from(DXGI_ERROR_DEVICE_REMOVED)));
}

/// 健全な実の装置で、失いでない失敗（`E_INVALIDARG`）なら有効のまま。
#[test]
fn note_draw_failure_keeps_healthy_device_on_invalid_arg() {
    let mut core = GraphicsCore::new().expect("GraphicsCore");
    assert!(!core.note_draw_failure(&Error::from(E_INVALIDARG)));
    assert!(core.is_valid());
}

static LOST_SIGNALS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn count_lost_signal() {
    LOST_SIGNALS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

/// OS の知らせ: 預けたイベントを手で鳴らすと係が呼ばれ、装置を捨てた後に鳴らしても呼ばれない。
#[test]
fn device_lost_notice_fires_until_core_dropped() {
    use crate::bindings::{GetCurrentProcess, SetEvent, WaitForSingleObject};
    use std::sync::atomic::Ordering::SeqCst;
    use std::time::{Duration, Instant};

    let core = GraphicsCore::create(count_lost_signal).expect("GraphicsCore");
    let event = core
        .inner
        .as_ref()
        .and_then(|i| i._lost_watch.as_ref())
        .expect("知らせが登録されている")
        .event;
    // 捨てた後にも鳴らせるよう、イベントの handle を複製しておく。
    let mut dup: HANDLE = std::ptr::null_mut();
    unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            event,
            GetCurrentProcess(),
            &mut dup,
            0,
            false.into(),
            DUPLICATE_SAME_ACCESS as u32,
        )
    }
    .ok()
    .expect("DuplicateHandle");

    unsafe { SetEvent(dup) }.ok().expect("SetEvent");
    let deadline = Instant::now() + Duration::from_secs(30);
    while LOST_SIGNALS.load(SeqCst) == 0 {
        assert!(Instant::now() < deadline, "30 秒たっても係が呼ばれない");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(LOST_SIGNALS.load(SeqCst), 1, "1 回鳴らして 1 回");

    drop(core);
    unsafe { SetEvent(dup) }.ok().expect("SetEvent");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(LOST_SIGNALS.load(SeqCst), 1, "捨てた後は呼ばれない");
    // 自動で戻るイベントが鳴ったまま＝待つ者がもう居ない。
    assert_eq!(
        unsafe { WaitForSingleObject(dup, 0) },
        WAIT_OBJECT_0.0 as u32
    );
    unsafe { CloseHandle(dup) }.ok().expect("CloseHandle");
}

/// 確かめの係は健全な装置を無効にせず、資源に変化の印を立てない。
#[test]
fn check_device_removed_leaves_healthy_device_untouched() {
    use bevy_ecs::system::RunSystemOnce;
    let mut world = World::new();
    world.insert_resource(GraphicsCore::new().expect("GraphicsCore"));
    let before = world.resource_ref::<GraphicsCore>().last_changed();
    world.run_system_once(check_device_removed).unwrap();
    let gc = world.resource_ref::<GraphicsCore>();
    assert!(gc.is_valid());
    assert_eq!(gc.last_changed(), before);
}

/// 失いの判定だけの口は、記録も無効化もしない（読み戻しが使う）。
#[test]
fn is_lost_failure_does_not_invalidate() {
    let core = GraphicsCore::new().expect("GraphicsCore");
    assert!(core.is_lost_failure(&Error::from(DXGI_ERROR_DEVICE_REMOVED)));
    assert!(!core.is_lost_failure(&Error::from(E_INVALIDARG)));
    assert!(core.is_valid());
}
