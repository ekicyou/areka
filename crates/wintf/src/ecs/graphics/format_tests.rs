//! 合成の色空間ごとの形式（入れ物・1×1 の写し先・描画面・当たりの ID の描き先）を読んで確かめ、形式の値が `color` の外に書かれていないことを字面で確かめる（WARP）。

use super::color::{
    ComposeMode, ID_FORMAT, SURFACE_FORMAT, SurfaceTone, intermediate_format, prepare_dc,
};
use super::composite::SurfaceComposite;
use super::core::GraphicsCore;
use super::id_target::IdTarget;
use super::wuc_resource::WucGraphicsResource;
use crate::bindings::{
    COINIT_MULTITHREADED, CoInitializeEx, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DirectXAlphaMode,
    DirectXPixelFormat, Size,
};
use std::path::{Path, PathBuf};

const MODES: [ComposeMode; 2] = [ComposeMode::U8, ComposeMode::F16];

fn composite(core: &GraphicsCore, mode: ComposeMode) -> SurfaceComposite {
    // SAFETY: Windows API 境界。生きている装置から DC を作るだけ。
    let dc = unsafe {
        core.d2d_device()
            .expect("d2d")
            .get()
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
    }
    .expect("DC");
    prepare_dc(&dc, mode);
    let mut comp = SurfaceComposite::new(&dc, (8, 8)).expect("入れ物");
    comp.set_tone(SurfaceTone {
        mode,
        white_scale: 1.0,
    })
    .expect("合成の色空間");
    comp
}

/// 両方の合成の色空間の入れ物・1×1 の写し先と、8 ビットの ID の描き先の形式を読む。
fn assert_core_formats(core: &GraphicsCore) {
    for mode in MODES {
        let comp = composite(core, mode);
        // SAFETY: 生きている絵の形式を読むだけ。
        let container = unsafe { comp.bitmap().GetPixelFormat() }.format;
        assert_eq!(container, intermediate_format(mode), "{mode:?}: 入れ物");
        assert_eq!(
            comp.staging_format(),
            intermediate_format(mode),
            "{mode:?}: 1×1 の写し先"
        );
    }
    // SAFETY: Windows API 境界。生きている装置から DC を作るだけ。
    let dc = unsafe {
        core.d2d_device()
            .expect("d2d")
            .get()
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
    }
    .expect("DC");
    let target = IdTarget::with_dc(&dc, (8, 8)).expect("ID の描き先");
    // SAFETY: 生きている絵の形式を読むだけ。
    let id = unsafe { target.bitmap().GetPixelFormat() }.format;
    assert_eq!(id, ID_FORMAT);
    assert_eq!(id, DXGI_FORMAT_B8G8R8A8_UNORM, "ID の描き先は 8 ビット");
}

#[test]
fn container_and_one_pixel_staging_follow_the_compose_mode_and_id_target_is_8bit() {
    assert_eq!(
        intermediate_format(ComposeMode::U8),
        DXGI_FORMAT_B8G8R8A8_UNORM
    );
    assert_eq!(
        intermediate_format(ComposeMode::F16),
        DXGI_FORMAT_R16G16B16A16_FLOAT
    );
    // SAFETY: 呼ぶスレッドの COM を MTA で初期化するだけ（既に初期化済みでも害は無い）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    assert_core_formats(&GraphicsCore::new_warp().expect("GraphicsCore"));
}

#[test]
fn formats_stay_the_same_after_the_graphics_core_is_rebuilt() {
    // SAFETY: 呼ぶスレッドの COM を MTA で初期化するだけ（既に初期化済みでも害は無い）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let mut core = GraphicsCore::new_warp().expect("GraphicsCore");
    assert_core_formats(&core);
    core.invalidate();
    let rebuilt = GraphicsCore::new_warp().expect("作り直した GraphicsCore");
    assert_core_formats(&rebuilt);
}

#[test]
fn drawing_surface_is_f16_premultiplied_scrgb() {
    assert_eq!(SURFACE_FORMAT.dxgi, intermediate_format(ComposeMode::F16));
    assert_eq!(SURFACE_FORMAT.wuc, DirectXPixelFormat::R16G16B16A16Float.0);
    // SAFETY: 呼ぶスレッドの COM を MTA で初期化するだけ（既に初期化済みでも害は無い）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let core = GraphicsCore::new_warp().expect("GraphicsCore");
    let resource = WucGraphicsResource::new(core.d2d_device().expect("d2d").get()).expect("WUC");
    let surface = resource
        .graphics_device()
        .expect("graphics_device")
        .get()
        .CreateDrawingSurface(
            Size {
                width: 16.0,
                height: 16.0,
            },
            DirectXPixelFormat(SURFACE_FORMAT.wuc),
            DirectXAlphaMode(SURFACE_FORMAT.alpha),
        )
        .expect("CreateDrawingSurface");
    assert_eq!(
        surface.PixelFormat().expect("形式"),
        DirectXPixelFormat::R16G16B16A16Float
    );
    assert_eq!(surface.AlphaMode().expect("α").0, SURFACE_FORMAT.alpha);
    let creation =
        std::fs::read_to_string(src_root().join("wintf/src/ecs/graphics/systems/surface.rs"))
            .expect("surface.rs");
    assert!(
        creation.contains("DirectXPixelFormat(SURFACE_FORMAT.wuc)")
            && creation.contains("DirectXAlphaMode(SURFACE_FORMAT.alpha)"),
        "描画面を作る所は SURFACE_FORMAT から引く"
    );
}

fn src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn production_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            production_sources(&path, out);
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // 生成した束縛は形式の定数の定義を並べるだけで、書いた値ではない。
        let generated = name == "bindings.rs";
        let test_file = generated
            || name.ends_with("_tests.rs")
            || name == "tests.rs"
            || name.ends_with("_test_support.rs")
            || name == "test_support.rs";
        if name.ends_with(".rs") && !test_file {
            out.push(path);
        }
    }
}

fn code_only(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn intermediate_format_values_are_written_only_in_color() {
    let mut files = Vec::new();
    for krate in ["wintf", "areka-emo-text", "areka-emo-present"] {
        production_sources(&src_root().join(krate).join("src"), &mut files);
    }
    assert!(files.len() > 100, "走査の対象が見つかる: {}", files.len());
    let color = src_root().join("wintf/src/ecs/graphics/color.rs");
    let color = color.canonicalize().expect("color.rs");
    let graphics = src_root().join("wintf/src/ecs/graphics");
    let graphics = graphics.canonicalize().expect("graphics");
    let mut offenders = Vec::new();
    for file in files {
        let canonical = file.canonicalize().expect("file");
        if canonical == color {
            continue;
        }
        let code = code_only(&std::fs::read_to_string(&file).expect("read"));
        let f16 = ["R16G16B16A16", "16BPC_FLOAT"]
            .iter()
            .any(|word| code.contains(word));
        let u8_in_graphics = canonical.starts_with(&graphics) && code.contains("B8G8R8A8");
        if f16 || u8_in_graphics {
            offenders.push(file.display().to_string());
        }
    }
    assert!(
        offenders.is_empty(),
        "形式の値は color にだけ書く: {offenders:?}"
    );
}
