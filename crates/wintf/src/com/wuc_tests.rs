use super::*;
use crate::bindings::{
    CompositionDrawingSurface, Compositor, DQTAT_COM_ASTA, DQTAT_COM_NONE, DirectXAlphaMode,
    DirectXPixelFormat, Size,
};
use crate::ecs::GraphicsCore;

/// BeginDraw wrapper の往復単体テスト（atlas offset 非ゼロケース含む）。
///
/// 実グラフィックスデバイス（D3D11 HARDWARE）と WUC ランタイムを要する。
#[test]
fn begin_draw_roundtrip() {
    // cargo test の各テストスレッドは COM を自分で初期化していない（落ちの報告の初期化子が
    // プロセスの寿命の MTA を立てるので暗黙の MTA に居る）。よって ASTA を第一候補とし、
    // 失敗したら NONE を試す。
    let dq = create_dispatcher_queue_controller(DQTAT_COM_ASTA)
        .or_else(|e_asta| create_dispatcher_queue_controller(DQTAT_COM_NONE).map_err(|_| e_asta))
        .expect("DispatcherQueueController 生成失敗（ASTA/NONE いずれも不可）");
    // controller は Compositor より長寿命でなければならないので、テスト末尾まで保持する。
    let _dq = dq;

    let compositor = Compositor::new().expect("Compositor::new 失敗");

    let core = GraphicsCore::new().expect("GraphicsCore::new 失敗（HARDWARE デバイス生成）");
    let d2d_device = core.d2d_device().expect("d2d_device が None");

    let interop = compositor
        .cast::<ICompositorInterop>()
        .expect("ICompositorInterop へ cast 失敗");
    let graphics_device = interop
        .create_graphics_device(d2d_device.get())
        .expect("create_graphics_device 失敗");

    // atlas offset 非ゼロを引き出しやすいよう、やや大きめにする。
    let size = Size {
        width: 256.0,
        height: 256.0,
    };
    let surface: CompositionDrawingSurface = graphics_device
        .CreateDrawingSurface(
            size,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )
        .expect("CreateDrawingSurface 失敗");

    let surface_interop = surface
        .cast::<ICompositionDrawingSurfaceInterop>()
        .expect("ICompositionDrawingSurfaceInterop へ cast 失敗");

    // WUC の BeginDraw に Some(部分矩形) を渡すと、作りたての描画面では
    // E_INVALIDARG (0x80070057) で断られ、全面を 1 度描いた後は通る。ここは作りたての
    // 描画面なので None（全面）で渡す。
    // atlas offset は WUC の配置しだいで値を主張できないので、観測としてテスト出力へ残すに留める。
    let (_dc, offset) = surface_interop
        .begin_draw(None)
        .expect("begin_draw(None) 失敗");
    eprintln!(
        "[begin_draw_roundtrip] atlas updateoffset = ({}, {})",
        offset.x, offset.y
    );

    surface_interop.end_draw().expect("end_draw 失敗");
}
