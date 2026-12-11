// GraphicsCore＋WUC Compositor から Visual を作れることを確認する。
// WUC デバイス群のライフサイクル/往復は wuc_resource.rs・com/wuc.rs の統合テストが担保する。
//
// COM は MTA 初期化してから WucGraphicsResource::new を呼ぶ（本番 UI スレッド再現）。

#[cfg(test)]
mod graphics_core_tests {
    use crate::bindings::D2D1_DEVICE_CONTEXT_OPTIONS_NONE;
    use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
    use crate::ecs::graphics::GraphicsCore;
    use crate::ecs::graphics::wuc_resource::WucGraphicsResource;

    fn init_mta() {
        // S_FALSE / RPC_E_CHANGED_MODE は無視（既に初期化済みでも可）。
        unsafe {
            let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
        }
    }

    #[test]
    fn test_graphics_core_creation() {
        let _graphics = GraphicsCore::new().expect("GraphicsCore作成失敗");

        println!("[TEST PASS] GraphicsCore created successfully with all valid devices");
    }

    #[test]
    fn test_create_device_context() {
        let graphics = GraphicsCore::new().expect("GraphicsCore作成失敗");

        use crate::com::d2d::D2D1DeviceExt;
        let d2d = graphics.d2d_device().expect("D2Dデバイスが無効").get();
        let _dc = d2d
            .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("DeviceContext作成失敗");

        println!("[TEST PASS] ID2D1DeviceContext created successfully");
    }

    #[test]
    fn test_create_visual() {
        init_mta();
        let graphics = GraphicsCore::new().expect("GraphicsCore作成失敗");
        let d2d = graphics.d2d_device().expect("D2Dデバイスが無効").get();
        let wuc_resource = WucGraphicsResource::new(d2d).expect("WucGraphicsResource作成失敗");

        let compositor = wuc_resource.compositor().expect("Compositorが無効").get();
        let _visual = compositor
            .CreateSpriteVisual()
            .expect("SpriteVisual作成失敗");

        println!("[TEST PASS] WUC SpriteVisual created successfully");
    }

    #[test]
    fn test_create_multiple_device_contexts() {
        let graphics = GraphicsCore::new().expect("GraphicsCore作成失敗");

        use crate::com::d2d::D2D1DeviceExt;
        let d2d = graphics.d2d_device().expect("D2Dデバイスが無効").get();

        let _dc1 = d2d
            .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("DeviceContext1作成失敗");

        let _dc2 = d2d
            .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("DeviceContext2作成失敗");

        let _dc3 = d2d
            .create_device_context(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("DeviceContext3作成失敗");

        println!("[TEST PASS] Multiple ID2D1DeviceContext created successfully");
    }

    #[test]
    fn test_create_multiple_visuals() {
        init_mta();
        let graphics = GraphicsCore::new().expect("GraphicsCore作成失敗");
        let d2d = graphics.d2d_device().expect("D2Dデバイスが無効").get();
        let wuc_resource = WucGraphicsResource::new(d2d).expect("WucGraphicsResource作成失敗");

        let compositor = wuc_resource.compositor().expect("Compositorが無効").get();

        let _v1 = compositor
            .CreateSpriteVisual()
            .expect("SpriteVisual1作成失敗");
        let _v2 = compositor
            .CreateSpriteVisual()
            .expect("SpriteVisual2作成失敗");
        let _v3 = compositor
            .CreateSpriteVisual()
            .expect("SpriteVisual3作成失敗");

        println!("[TEST PASS] Multiple WUC SpriteVisual created successfully");
    }

    // 明示 commit は無い（WUC は DispatcherQueue 経由の暗黙反映）。
}

// 入れ物の寿命: 描画面の入れ替え（大きさの変化）と放し（持ち主から外れる・
// 装置の失い。どちらも `clear` を通る）の後に入れ物が残らない。
#[cfg(test)]
pub(crate) mod surface_composite_lifetime_tests {
    use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
    use crate::bindings::{DirectXAlphaMode, DirectXPixelFormat};
    use crate::bindings::{ICompositionSurface, Size};
    use crate::com::shared::{CompositionDrawingSurface, CompositionSurfaceBrush};
    use crate::ecs::graphics::GraphicsCore;
    use crate::ecs::graphics::SurfaceGraphics;
    use crate::ecs::graphics::composite::SurfaceComposite;
    use crate::ecs::graphics::visual::emit_test_support::warp_dc;
    use crate::ecs::graphics::wuc_resource::WucGraphicsResource;
    use windows_core::Interface;

    pub(crate) fn make_surface(
        resource: &WucGraphicsResource,
        w: u32,
        h: u32,
    ) -> (CompositionDrawingSurface, CompositionSurfaceBrush) {
        let gd = resource.graphics_device().expect("graphics_device").get();
        let surface = gd
            .CreateDrawingSurface(
                Size {
                    width: w as f32,
                    height: h as f32,
                },
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                DirectXAlphaMode::Premultiplied,
            )
            .expect("CreateDrawingSurface");
        let brush = resource
            .compositor()
            .expect("compositor")
            .get()
            .CreateSurfaceBrushWithSurface(&surface.cast::<ICompositionSurface>().unwrap())
            .expect("CreateSurfaceBrushWithSurface");
        (
            CompositionDrawingSurface::new(surface),
            CompositionSurfaceBrush::new(brush),
        )
    }

    fn fill_composite(sg: &mut SurfaceGraphics) {
        let dc = warp_dc();
        *sg.composite_slot() = Some(SurfaceComposite::new(&dc, sg.size).expect("入れ物"));
        assert!(sg.composite().is_some());
    }

    #[test]
    fn set_surface_and_clear_release_the_composite() {
        unsafe {
            let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
        }
        let core = GraphicsCore::new().expect("GraphicsCore作成失敗");
        let resource = WucGraphicsResource::new(core.d2d_device().expect("d2d").get())
            .expect("WucGraphicsResource");
        let (s1, b1) = make_surface(&resource, 16, 16);
        let (s2, b2) = make_surface(&resource, 24, 20);

        let mut sg = SurfaceGraphics::new(s1, b1, (16, 16));
        assert!(sg.composite().is_none(), "作った直後は入れ物が無い");
        fill_composite(&mut sg);
        sg.set_surface(s2, b2, (24, 20));
        assert!(
            sg.composite().is_none(),
            "描画面を入れ替えた後に入れ物が残る"
        );

        fill_composite(&mut sg);
        sg.clear();
        assert!(sg.composite().is_none(), "描画面を放した後に入れ物が残る");
    }

    // 描画面を入れ替えた後の入れ物は控えに移り、次に作る回に同じ入れ物が戻る。放すと控えも消える。
    #[test]
    fn set_surface_keeps_the_composite_for_reuse_and_clear_drops_it() {
        unsafe {
            let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
        }
        let core = GraphicsCore::new().expect("GraphicsCore作成失敗");
        let resource = WucGraphicsResource::new(core.d2d_device().expect("d2d").get())
            .expect("WucGraphicsResource");
        let (s1, b1) = make_surface(&resource, 16, 16);
        let (s2, b2) = make_surface(&resource, 24, 20);
        let (s3, b3) = make_surface(&resource, 16, 16);

        let mut sg = SurfaceGraphics::new(s1, b1, (16, 16));
        assert!(sg.take_composite().is_none(), "入れ物も控えも無い");
        fill_composite(&mut sg);
        let bitmap = sg.composite().unwrap().bitmap().clone();
        sg.set_surface(s2, b2, (24, 20));
        assert!(sg.composite().is_none());
        let kept = sg.take_composite().expect("控えの入れ物");
        assert_eq!(kept.bitmap(), &bitmap, "同じ入れ物");
        assert!(sg.take_composite().is_none(), "控えは 1 度だけ戻る");

        *sg.composite_slot() = Some(kept);
        sg.set_surface(s3, b3, (16, 16));
        sg.clear();
        assert!(sg.take_composite().is_none(), "放した後に控えが残る");
    }

    // 入れ物を作る回の理由: 初めての作成は First、捨てた後・同じ大きさで
    // 描画面を差し替えた後の作成は Recreated。
    #[test]
    fn note_composite_created_tells_first_from_recreated() {
        use crate::ecs::graphics::damage::FullReason;
        unsafe {
            let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
        }
        let core = GraphicsCore::new().expect("GraphicsCore作成失敗");
        let resource = WucGraphicsResource::new(core.d2d_device().expect("d2d").get())
            .expect("WucGraphicsResource");
        let (s1, b1) = make_surface(&resource, 16, 16);
        let (s2, b2) = make_surface(&resource, 16, 16);

        let mut sg = SurfaceGraphics::new(s1, b1, (16, 16));
        assert_eq!(sg.note_composite_created(), FullReason::First);
        fill_composite(&mut sg);

        *sg.composite_slot() = None; // 合成の失敗で捨てた
        assert_eq!(sg.note_composite_created(), FullReason::Recreated);
        fill_composite(&mut sg);

        sg.set_surface(s2, b2, (16, 16)); // 同じ大きさの差し替え
        assert!(sg.composite().is_none());
        assert_eq!(sg.note_composite_created(), FullReason::Recreated);
        fill_composite(&mut sg);

        sg.clear();
        assert_eq!(sg.note_composite_created(), FullReason::Recreated);
    }

    // 作りたての入れ物は、作った回のうちに描画面の尺度と白の倍率を持つ。
    #[test]
    fn note_composite_created_copies_tone_to_new_composite() {
        use crate::ecs::graphics::color::{ComposeMode, SurfaceTone};
        // SAFETY: スレッドの COM 初期化だけ。S_FALSE / RPC_E_CHANGED_MODE は無視してよい。
        unsafe {
            let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
        }
        let core = GraphicsCore::new().expect("GraphicsCore作成失敗");
        let resource = WucGraphicsResource::new(core.d2d_device().expect("d2d").get())
            .expect("WucGraphicsResource");
        let (s1, b1) = make_surface(&resource, 16, 16);
        let tone = SurfaceTone {
            mode: ComposeMode::F16,
            white_scale: 2.5,
        };

        let mut sg = SurfaceGraphics::new(s1, b1, (16, 16));
        assert_eq!(sg.tone(), SurfaceTone::default());
        sg.set_tone(tone);
        fill_composite(&mut sg);
        assert_eq!(sg.composite().unwrap().tone(), SurfaceTone::default());
        sg.note_composite_created();
        assert_eq!(sg.composite().unwrap().tone(), tone);
        // SAFETY: 生きている絵の形式を読むだけ。
        let format = unsafe { sg.composite().unwrap().bitmap().GetPixelFormat() }.format;
        assert_eq!(
            format,
            crate::ecs::graphics::color::intermediate_format(ComposeMode::F16)
        );
    }
}
