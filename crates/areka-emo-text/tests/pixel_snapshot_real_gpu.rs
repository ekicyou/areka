//! 実 GPU の画素の書き出しと比べ。4 つの場面を WUC の描画面（scRGB の f16）の生のバイトで残し、前と後を比べる。
//!
//! - `pixel_snapshot_write`: 環境変数 `WRM_PIXEL_OUT`（`before` か `after`）で選んだ `target\wrm-pixels\<値>` へ
//!   場面ごとに `<場面>.f16`（幅と高さの u32 LE の後に f16 の行を詰めた生のバイト）を書く。
//! - `pixel_snapshot_compare`: `before` と `after` を場面ごとに比べて違う画素の数を出し、1 つでも違えば
//!   （ファイルが無くても）赤。許容の幅は持たない。

#[path = "support/mod.rs"]
mod support;

use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};
use std::time::Duration;

use areka_actor::reply_channel;
use areka_emo_atlas::{
    AlphaParams, PackConfig, SetId, SurfaceSet, UseSelfAlpha, WicDecoderArm, bake,
};
use areka_emo_compose::{BindSet, EmoWorld, PatternState};
use areka_emo_present::{EmoPresenter, PresentCommand, PresentOutcome, TargetId};
use areka_emo_text::actor::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use areka_emo_text::state::TextLayerConfig;
use areka_parsers::balloon::parse_str;
use areka_parsers::shell::parse;
use areka_sakura::contract::FONT_TAG_CARRIER;
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::name::Name;
use bevy_ecs::prelude::World;
use dola::TimeSpan;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::ms;
use log_capture_kit::count_levels;
use sample_ghost_kit::SampleRoot;
use support::bindings::{
    CompositionDrawingSurface, D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED,
    D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_BLEND_MODE_MULTIPLY, D2D1_COLOR_F,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_MAP_OPTIONS_READ,
    D2D1_MAPPED_RECT, D2D1_PIXEL_FORMAT, ICompositionDrawingSurfaceInterop2, ID2D1Bitmap1,
    ID2D1Device, ID2D1DeviceContext, IDXGISurface,
};
use support::fixture::{png_native_size, read_balloon_file};
use support::{cue, make_world_with_gpu, present_at, render_frame, spawn_reserved_slot};
use windows_core::Interface;
use wintf::com::shared::D2D1CommandList;
use wintf::ecs::color::{ComposeMode, SURFACE_FORMAT};
use wintf::ecs::layout::{Arrangement, Size as LayoutSize};
use wintf::ecs::world::Composition;
use wintf::ecs::{
    DPI, GraphicsCore, HitTest, OwnSurface, SurfaceGraphics, Visual, VisualDrawContent, Window,
};
use wintf::numerics::{Aabb, RectF};

const SCENES: [&str; 4] = ["ghost", "horizontal", "vertical", "overlap"];
const ENV: &str = "WRM_PIXEL_OUT";
const PIXEL_BYTES: usize = 8;
const SETTLED: TimeSpan = ms(100_000);
const OVERLAP_SIZE: u32 = 48;

struct Image {
    width: u32,
    height: u32,
    bytes: Vec<u8>,
}

impl Image {
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.bytes.len());
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        out.extend_from_slice(&self.bytes);
        out
    }

    fn decode(raw: &[u8]) -> Option<Image> {
        let width = u32::from_le_bytes(raw.get(0..4)?.try_into().ok()?);
        let height = u32::from_le_bytes(raw.get(4..8)?.try_into().ok()?);
        let bytes = raw[8..].to_vec();
        (bytes.len() == width as usize * height as usize * PIXEL_BYTES).then_some(Image {
            width,
            height,
            bytes,
        })
    }

    fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }

    fn has_ink(&self) -> bool {
        self.bytes
            .as_chunks::<PIXEL_BYTES>()
            .0
            .iter()
            .any(|px| px[6] != 0 || px[7] != 0)
    }
}

/// 大きさが違えば両方の大きいほうの画素数を全部違うと数える。
fn differing_pixels(a: &Image, b: &Image) -> usize {
    if (a.width, a.height) != (b.width, b.height) {
        return a.pixels().max(b.pixels());
    }
    a.bytes
        .as_chunks::<PIXEL_BYTES>()
        .0
        .iter()
        .zip(b.bytes.as_chunks::<PIXEL_BYTES>().0)
        .filter(|(x, y)| x != y)
        .count()
}

fn pixels_dir(which: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("wrm-pixels")
        .join(which)
}

fn scene_file(which: &str, scene: &str) -> PathBuf {
    pixels_dir(which).join(format!("{scene}.f16"))
}

// ══ 読み戻し ═════════════════════════════════════════════════════════════════════════

fn bitmap(
    dc: &ID2D1DeviceContext,
    (width, height): (u32, u32),
    options: D2D1_BITMAP_OPTIONS,
) -> ID2D1Bitmap1 {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: SURFACE_FORMAT.dxgi,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        colorContext: ManuallyDrop::new(None),
    };
    let size = D2D_SIZE_U { width, height };
    // SAFETY: Windows API 境界。初期の画素は渡さない。
    unsafe { dc.CreateBitmap(size, None, 0, &props) }.expect("CreateBitmap")
}

/// 持ち主 `owner` の WUC の描画面を f16 のまま読み、行の余りを除いて詰める。
fn read_f16(world: &World, owner: Entity) -> Image {
    let graphics = world
        .get::<SurfaceGraphics>(owner)
        .expect("SurfaceGraphics");
    let surface = graphics
        .surface()
        .expect("WUC の描画面")
        .as_interface::<CompositionDrawingSurface>()
        .cast::<ICompositionDrawingSurfaceInterop2>()
        .expect("ICompositionDrawingSurfaceInterop2");
    let (width, height) = graphics.size;
    assert!(width > 0 && height > 0, "描画面の大きさが 0");
    let device = world
        .resource::<GraphicsCore>()
        .d2d_device()
        .expect("d2d")
        .as_interface::<ID2D1Device>();
    let row = width as usize * PIXEL_BYTES;
    let mut bytes = Vec::with_capacity(row * height as usize);
    // SAFETY: Windows API 境界。`Map(READ)` の `bits` は `pitch` 刻みの `height` 行を指し、各行は少なくとも幅×8 バイト。
    unsafe {
        let dc = device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("dc");
        let target = bitmap(&dc, (width, height), D2D1_BITMAP_OPTIONS_TARGET);
        let mut dxgi: Option<IDXGISurface> = None;
        target.GetSurface(&mut dxgi).ok().expect("IDXGISurface");
        let dxgi = dxgi.expect("IDXGISurface");
        surface
            .CopySurface(&dxgi, 0, 0, None)
            .ok()
            .expect("CopySurface");
        let staging = bitmap(
            &dc,
            (width, height),
            D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        );
        staging
            .CopyFromBitmap(None, &target, None)
            .ok()
            .expect("CopyFromBitmap");
        let mut mapped = D2D1_MAPPED_RECT::default();
        staging
            .Map(D2D1_MAP_OPTIONS_READ, &mut mapped)
            .ok()
            .expect("Map");
        for y in 0..height as usize {
            let start = mapped.bits.add(y * mapped.pitch as usize);
            bytes.extend_from_slice(std::slice::from_raw_parts(start, row));
        }
        staging.Unmap().ok().expect("Unmap");
    }
    Image {
        width,
        height,
        bytes,
    }
}

fn render_and_compose(world: &mut World) {
    render_frame(world);
    let ((), counts) = count_levels(|| world.run_schedule(Composition));
    assert_eq!(counts.error, 0, "合成の段が error を残した");
}

fn named(world: &mut World, name: &str) -> Entity {
    let mut query = world.query::<(Entity, &Name)>();
    query
        .iter(world)
        .find(|(_, n)| n.as_str() == name)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("{name} の実体が無い"))
}

// ══ 場面 ═════════════════════════════════════════════════════════════════════════════

/// emo2 の面 0 を `EmoPresenter` で窓へ出した描画面。
fn ghost_scene() -> Image {
    let mut world = make_world_with_gpu();
    let emo2 = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let dir = emo2.folder().join("shell").join("master");
    let shell = parse(&std::fs::read_to_string(dir.join("surfaces.txt")).expect("surfaces.txt"));
    let set = SurfaceSet {
        surfaces: &shell.surfaces,
        base_dir: &dir,
        alpha_params: AlphaParams {
            use_self_alpha: UseSelfAlpha::On,
        },
        appends: 0..0,
    };
    let decoder = WicDecoderArm::new().expect("WIC");
    let baked = bake(&[set], &decoder, PackConfig::default());
    assert!(baked.errors.is_empty(), "emo2 の焼き: {:?}", baked.errors);
    let mut emo_world = EmoWorld::build(&shell);
    emo_world.bind_atlas(&baked.table, SetId(0));

    let window = world.spawn((DPI::from_dpi(96, 96), Window::default())).id();
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(TargetId(0), window, emo_world, baked.table, 96);
    let (tx, rx) = reply_channel::<PresentOutcome>();
    presenter.apply(
        &mut world,
        PresentCommand::ShowSurface {
            target: TargetId(0),
            surface_id: 0,
            binds: BindSet::default(),
            pattern: PatternState::default(),
            reply: Some(tx),
        },
    );
    let outcome = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("ShowSurface の返事");
    assert!(matches!(outcome, Ok(())), "ShowSurface: {outcome:?}");
    render_and_compose(&mut world);
    let owner = named(&mut world, "emo-surface");
    read_f16(&world, owner)
}

fn text_cue(body: &str) -> TalkCue {
    cue("0", ms(0), CueCommand::Text(body.to_owned()), ms(0))
}

/// バルーン `balloon` の `descript.txt`（末尾に `extra` の行を足す）と `balloons0.png` の原寸で、台本を文字の区画へ描く。
fn text_scene(balloon: &str, extra: &str, script: &[TalkCue]) -> Image {
    let mut world = make_world_with_gpu();
    let sample = SampleRoot::acquire(balloon).expect("登記済みのバルーンの検体");
    let dir = sample.folder();
    let image = png_native_size(&dir.join("balloons0.png"));
    let descript = format!("{}\n{extra}", read_balloon_file(dir, "descript.txt"));
    let model = parse_str(&descript, None);

    let (window, slot) = spawn_reserved_slot(&mut world);
    let actor = ActorKey::from("0");
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor(
        actor.clone(),
        TextSlotBinding::new(slot, window, 1.0, image, image),
        ResolvedBalloonText::resolve(&model, image),
    );
    for c in script {
        rt.apply_cue(c);
    }
    present_at(&mut rt, &mut world, SETTLED).expect("提示");
    render_and_compose(&mut world);
    read_f16(&world, rt.surface(&actor).expect("文字の区画").owner())
}

fn horizontal_scene() -> Image {
    text_scene(
        "areka-balloon",
        "",
        &[text_cue("こんにちは。横書きのバルーンの文字、Areka 0123。")],
    )
}

fn vertical_scene() -> Image {
    let underline = cue(
        "0",
        ms(0),
        CueCommand::command_carrier(FONT_TAG_CARRIER, vec!["underline".into(), "1".into()]),
        ms(0),
    );
    text_scene(
        "StayseeBalloon",
        "writing_mode,vertical_rl\n",
        &[underline, text_cue("縦書きの下線😀と色の絵文字🍣です")],
    )
}

fn filled(core: &GraphicsCore, area: RectF, color: D2D1_COLOR_F, blend: bool) -> VisualDrawContent {
    let device = core
        .d2d_device()
        .expect("d2d")
        .as_interface::<ID2D1Device>();
    let fill = D2D_RECT_F {
        left: area.left,
        top: area.top,
        right: area.right,
        bottom: area.bottom,
    };
    // SAFETY: Windows API 境界。記録用の DC で命令の列を 1 本記録して閉じる。
    let list = unsafe {
        let dc = device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .expect("dc");
        let list = dc.CreateCommandList().expect("command list");
        dc.SetTarget(&list);
        dc.BeginDraw();
        let brush = dc.CreateSolidColorBrush(&color, None).expect("brush");
        dc.FillRectangle(&fill, &brush);
        dc.EndDraw(None, None).ok().expect("EndDraw");
        list.Close().ok().expect("Close");
        D2D1CommandList::new(list)
    };
    if blend {
        VisualDrawContent::new_blend(
            Aabb(area),
            list,
            D2D1_INTERPOLATION_MODE_LINEAR,
            D2D1_BLEND_MODE_MULTIPLY,
        )
    } else {
        VisualDrawContent::new(Aabb(area), list)
    }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> RectF {
    RectF {
        left,
        top,
        right,
        bottom,
    }
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

/// f16 で合成する持ち主の下に、半透明・不透明度・MULTIPLY の節を重ねた描画面。
fn overlap_scene() -> Image {
    let mut world = make_world_with_gpu();
    let size = OVERLAP_SIZE as f32;
    let nodes = {
        let core = world.resource::<GraphicsCore>();
        [
            (
                filled(
                    core,
                    rect(0.0, 0.0, 36.0, 36.0),
                    rgba(1.0, 0.2, 0.1, 0.8),
                    false,
                ),
                1.0,
            ),
            (
                filled(
                    core,
                    rect(10.0, 10.0, 46.0, 40.0),
                    rgba(0.1, 0.3, 1.0, 1.0),
                    false,
                ),
                0.5,
            ),
            (
                filled(
                    core,
                    rect(16.0, 4.0, 30.0, 44.0),
                    rgba(1.0, 1.0, 0.2, 1.0),
                    true,
                ),
                1.0,
            ),
            (
                filled(
                    core,
                    rect(4.0, 24.0, 44.0, 32.0),
                    rgba(0.2, 1.0, 0.4, 0.4),
                    false,
                ),
                1.0,
            ),
        ]
    };
    let full = Arrangement {
        size: LayoutSize {
            width: size,
            height: size,
        },
        ..Default::default()
    };
    let window = world.spawn(Window::default()).id();
    let owner = world
        .spawn((
            Name::new("overlap"),
            Visual::default(),
            OwnSurface,
            ComposeMode::F16,
            full,
            HitTest::none(),
            ChildOf(window),
        ))
        .id();
    for (content, opacity) in nodes {
        let mut visual = Visual::default();
        visual.set_opacity(opacity);
        world.spawn((visual, content, full, HitTest::none(), ChildOf(owner)));
    }
    world.flush();
    render_and_compose(&mut world);
    read_f16(&world, owner)
}

fn render_scene(scene: &str) -> Image {
    match scene {
        "ghost" => ghost_scene(),
        "horizontal" => horizontal_scene(),
        "vertical" => vertical_scene(),
        "overlap" => overlap_scene(),
        other => unreachable!("場面は 4 つだけ: {other}"),
    }
}

// ══ 試験 ═════════════════════════════════════════════════════════════════════════════

#[test]
#[ignore = "real GPU; writes target/wrm-pixels/<WRM_PIXEL_OUT>"]
fn pixel_snapshot_write() {
    let which = std::env::var(ENV).unwrap_or_default();
    assert!(
        which == "before" || which == "after",
        "{ENV} は before か after（今: {which:?}）"
    );
    let dir = pixels_dir(&which);
    std::fs::create_dir_all(&dir).expect("書き出しの置き場");
    for scene in SCENES {
        let image = render_scene(scene);
        assert!(image.has_ink(), "{scene}: 画素が全部透明");
        let path = scene_file(&which, scene);
        std::fs::write(&path, image.encode()).expect("書き出し");
        println!(
            "wrote {scene}: {}x{} -> {}",
            image.width,
            image.height,
            path.display()
        );
    }
}

#[test]
#[ignore = "compares target/wrm-pixels/before with after"]
fn pixel_snapshot_compare() {
    let load = |which: &str, scene: &str| {
        std::fs::read(scene_file(which, scene))
            .ok()
            .and_then(|raw| Image::decode(&raw))
    };
    let mut red = Vec::new();
    for scene in SCENES {
        match (load("before", scene), load("after", scene)) {
            (Some(before), Some(after)) => {
                let n = differing_pixels(&before, &after);
                println!("{scene}: {n} differing pixels of {}", before.pixels());
                if n > 0 {
                    red.push(format!("{scene}: {n}"));
                }
            }
            (before, after) => {
                println!(
                    "{scene}: missing (before: {}, after: {})",
                    before.is_some(),
                    after.is_some()
                );
                red.push(format!("{scene}: missing"));
            }
        }
    }
    assert!(red.is_empty(), "前と後の画素が違う: {red:?}");
}

#[test]
fn differing_pixels_counts_each_changed_pixel_once() {
    let a = Image {
        width: 2,
        height: 1,
        bytes: vec![0; 16],
    };
    let mut b = Image {
        width: 2,
        height: 1,
        bytes: vec![0; 16],
    };
    assert_eq!(differing_pixels(&a, &b), 0);
    b.bytes[3] = 1;
    b.bytes[7] = 1;
    assert_eq!(differing_pixels(&a, &b), 1);
    b.bytes[15] = 1;
    assert_eq!(differing_pixels(&a, &b), 2);
    let c = Image {
        width: 1,
        height: 3,
        bytes: vec![0; 24],
    };
    assert_eq!(differing_pixels(&a, &c), 3);
    assert!(Image::decode(&a.encode()).is_some_and(|d| differing_pixels(&a, &d) == 0));
}
