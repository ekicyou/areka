//! 動きの在るスコープだけが集まり、動きの無いシェルでは確保も無く抜けること。

use std::path::Path;
use std::sync::Arc;

use alloc_count_kit::{AllocSession, AllocTally};
use areka_emo_atlas::{
    AlphaParams, AtlasTable, MemoryDecoder, PackConfig, SetId, SurfaceSet, UseSelfAlpha, bake,
};
use areka_emo_compose::keyframe::{CopiedBraces, KeyframeReading, KeyframeSource};
use areka_emo_compose::motion::Margin;
use areka_emo_compose::{BindSet, EmoWorld, PatternState};
use areka_emo_present::balloon_definitions::FaceDefinition;
use areka_emo_present::{PresentCommand, TargetId};
use areka_parsers::balloon::parse_str;
use areka_parsers::shell::parse_all;
use areka_placement::spawn::GhostWindows;
use dola::time::testing::at_ms;
use wintf::ecs::{FrameTime, WindowHandle, WindowHidden};

use super::super::shared_test_support::wiring;
use super::super::test_support::resnap_world;
use super::super::{balloon_target, run_drain_phase};
use super::*;

#[path = "keyframe_motion_hand_tests.rs"]
mod hand;

const SEAT: GhostSeatId = GhostSeatId::FIRST;
const EM: f64 = 20.0;

/// 右へ 1em 寄る動きの定義。
const LEAN: &str =
    "keyframe.lean\n{\ntarget,translate-x\ntime,10s\nframe,0%,0\nframe,100%,1em\n}\n";

/// 面 0 の絵 1 枚に `options` を足したシェル。
fn shell(options: &str) -> (EmoWorld, AtlasTable) {
    shell_with(
        &format!("{LEAN}surface0\n{{\nelement0,overlay,body.png,0,0{options}\n}}\n"),
        CopiedBraces::default(),
    )
}

/// 1×1 の不透明な絵の名前と色（BGRA）。
const DOTS: [(&str, [u8; 4]); 4] = [
    ("red", [0, 0, 255, 255]),
    ("green", [0, 255, 0, 255]),
    ("blue", [255, 0, 0, 255]),
    ("white", [255; 4]),
];

/// `text` のとおりのシェル。絵は `body.png`（4×6 の不透明）・`ground.png`（16×2 の透明）・[`DOTS`]。`copied` が指すブレスは、同じ文面の相手から借りる。
fn shell_with(text: &str, copied: CopiedBraces) -> (EmoWorld, AtlasTable) {
    let text = parse_all(text);
    let source = KeyframeSource {
        text: &text.keyframes,
        shell: &text.shell,
    };
    let (mut world, issues) = EmoWorld::build_with_keyframes(
        &text.shell,
        &Default::default(),
        Default::default(),
        Default::default(),
        KeyframeReading::new(&[source; 2], copied),
        false,
    );
    assert_eq!(issues, []);
    let base = Path::new("shell/master");
    let mut decoder = MemoryDecoder::new();
    decoder.insert(base.join("body.png"), 4, 6, 16, vec![255; 96], true);
    decoder.insert(base.join("ground.png"), 16, 2, 64, vec![0; 128], true);
    for (name, bgra) in DOTS {
        let dot = base.join(format!("{name}.png"));
        decoder.insert(dot, 1, 1, 4, bgra.to_vec(), true);
    }
    let set = SurfaceSet {
        appends: 0..0,
        surfaces: &text.shell.surfaces,
        base_dir: base,
        alpha_params: AlphaParams {
            use_self_alpha: UseSelfAlpha::On,
        },
    };
    let page = PackConfig {
        page_size: 256,
        ..PackConfig::default()
    };
    let baked = bake(&[set], &decoder, page);
    assert!(baked.errors.is_empty(), "{:?}", baked.errors);
    world.bind_atlas(&baked.table, SetId(0));
    (world, baked.table)
}

/// スコープ 0 と 1 の窓を持つ席。
struct Rig {
    world: World,
    windows: GhostWindows,
    wiring: RuntimeWiring,
}

impl Rig {
    /// `options` のシェルを、スコープ 0 から順に装着する（フレームの時刻は 0）。
    fn new(options: &[&str]) -> Self {
        Self::on(resnap_world(), options)
    }

    fn on((mut world, windows): (World, GhostWindows), options: &[&str]) -> Self {
        world.insert_resource(FrameTime(at_ms(0)));
        let mut wiring = wiring().1;
        for (scope, options) in options.iter().enumerate() {
            let window = windows.char_window(scope).expect("窓");
            let (emo_world, atlas) = shell(options);
            let target = shell_target(scope as u32);
            wiring
                .presenter
                .attach_target(target, window, emo_world, atlas, 96);
        }
        wiring.attached = true;
        Self {
            world,
            windows,
            wiring,
        }
    }

    fn frame(&mut self) {
        run_keyframe_motion_phase(&mut self.wiring, SEAT, &mut self.world, None);
    }

    fn scopes(&self) -> &[u32] {
        &self.wiring.keyframe_motion.scopes
    }

    /// 台帳へ余白を尋ねる。同じ台帳では 1 度しか答えない。
    fn margin(&mut self, scope: u32) -> Option<Margin> {
        let RuntimeWiring {
            presenter,
            keyframe_motion,
            ..
        } = &mut self.wiring;
        let subject = presenter.motion_subject(shell_target(scope)).expect("装着");
        let motions = &mut keyframe_motion.motions;
        motions.margin(scope, subject.world, subject.atlas, EM)
    }

    /// スコープ 0 に、設定ファイルが `descript` のバルーンの定義を入れる。
    fn define_balloon(&mut self, descript: &str) {
        let face0 = FaceDefinition {
            model: parse_str(descript, None),
            arrows: Default::default(),
        };
        let definitions = ScopeBalloonDefinitions::single(0, face0);
        self.wiring.balloon_definitions.insert(0, definitions);
    }

    /// スコープ 0 に、作者の DPI が `author_dpi` のバルーンを装着する。
    fn attach_balloon(&mut self, author_dpi: u16) {
        let window = self.windows.balloon_window(0).expect("窓");
        let (emo_world, atlas) = shell("");
        let target = balloon_target(0);
        let presenter = &mut self.wiring.presenter;
        presenter.attach_target(target, window, emo_world, atlas, author_dpi);
    }

    /// 作者の DPI が `shell_dpi` のシェルの、スコープ 0 の 1em。
    fn em(&self, shell_dpi: u16) -> f64 {
        let RuntimeWiring {
            presenter,
            balloon_definitions,
            ..
        } = &self.wiring;
        em_px(presenter, balloon_definitions, 0, shell_dpi)
    }

    /// 装着されていない対象を、1 フレームに 2 つの面で出直させる。
    fn reappear(&mut self) {
        let (tx, rx) = areka_actor::retained_channel();
        for surface_id in [1, 2] {
            let show = PresentCommand::ShowSurface {
                target: TargetId(99),
                surface_id,
                binds: BindSet::default(),
                pattern: PatternState::default(),
                reply: None,
            };
            assert!(tx.send(show).is_ok());
        }
        self.wiring.rx = rx;
        run_drain_phase(&mut self.wiring, SEAT, &mut self.world);
    }

    fn reappeared(&mut self) -> Vec<TargetId> {
        self.wiring.present_drain.take_reappeared().collect()
    }
}

const MOVING: &str = ",--keyframe,lean";

/// 動きの無い 3 種類のシェル（定義だけ・名前だけ・中心だけ）。
const STILL: [&str; 3] = ["", ",--name,arm", ",--transform-origin,50%,50%"];

#[test]
fn only_the_scopes_with_a_motion_are_gathered_in_the_order_of_their_numbers() {
    for (options, gathered) in [
        ([MOVING, MOVING], &[0, 1][..]),
        (["", MOVING], &[1]),
        ([MOVING, ""], &[0]),
    ] {
        let mut rig = Rig::new(&options);
        for _ in 0..2 {
            rig.frame();
            assert_eq!(rig.scopes(), gathered, "{options:?}");
        }
    }
}

#[test]
fn a_window_without_an_attached_shell_is_passed_over() {
    let mut rig = Rig::new(&[MOVING]);
    rig.frame();
    assert_eq!(rig.scopes(), [0]);
}

#[test]
fn a_seat_without_a_motion_drops_the_reappeared_list() {
    for still in STILL {
        let mut rig = Rig::new(&[still, still]);
        rig.reappear();
        assert_eq!(rig.wiring.present_drain.take_reappeared().len(), 1);
        rig.reappear();
        rig.frame();
        assert!(rig.scopes().is_empty(), "{still:?}");
        assert!(rig.reappeared().is_empty(), "{still:?}");
    }
}

#[test]
fn nothing_is_gathered_before_the_attach_or_without_a_frame_time() {
    let mut rig = Rig::new(&[MOVING]);
    rig.wiring.attached = false;
    rig.frame();
    assert!(rig.scopes().is_empty(), "装着の前");

    let mut rig = Rig::new(&[MOVING]);
    rig.world.remove_resource::<FrameTime>();
    rig.frame();
    assert!(rig.scopes().is_empty(), "時刻が無い");
}

/// フレームの時刻が無いフレームで外れたスコープも、同じシェルのまま付け直されたら余白を渡し直す
/// （外れたとき、窓の余白は 0 に戻っている）。
#[test]
fn a_scope_removed_in_a_frame_without_a_time_is_told_its_margin_again() {
    let mut rig = Rig::new(&[MOVING, MOVING]);
    let told = Some([0, 0, EM as u32, 0]);
    assert_eq!([rig.margin(0), rig.margin(1)], [told; 2]);
    rig.frame();
    assert_eq!([rig.margin(0), rig.margin(1)], [None; 2]);

    let window = rig.windows.char_window(1).expect("窓");
    let subject = rig.wiring.presenter.motion_subject(shell_target(1));
    let keyframes = Arc::clone(subject.expect("装着").world.keyframes());
    rig.wiring.remove_scope(SEAT, &mut rig.world, 1, "test");
    rig.world.remove_resource::<FrameTime>();
    rig.frame();

    let (mut emo_world, atlas) = shell(MOVING);
    emo_world.set_keyframes(keyframes);
    rig.wiring
        .presenter
        .attach_target(shell_target(1), window, emo_world, atlas, 96);
    assert_eq!([rig.margin(0), rig.margin(1)], [None, told]);
}

/// 2 フレームの温まりの後の `frames` 個を数える。`extra_at` 番目のフレームで確保を 1 つ足す。
fn counted_frames(rig: &mut Rig, frames: usize, extra_at: Option<usize>) -> Vec<AllocTally> {
    let session = AllocSession::begin();
    for _ in 0..2 {
        rig.frame();
    }
    (0..frames)
        .map(|n| {
            let frame = || {
                rig.frame();
                if extra_at == Some(n) {
                    drop(std::hint::black_box(Box::new(0u64)));
                }
            };
            session.window(frame).1
        })
        .collect()
}

#[test]
fn a_seat_without_a_motion_allocates_nothing_after_warm_up() {
    for still in STILL {
        let mut rig = Rig::new(&[still, still]);
        for (n, tally) in counted_frames(&mut rig, 10, None).iter().enumerate() {
            let counts = (tally.allocs, tally.reallocs);
            assert_eq!(counts, (0, 0), "{still:?} の {n} 番目: {tally:?}");
        }
    }
}

#[test]
fn one_added_allocation_turns_the_cage_red() {
    let counts = counted_frames(&mut Rig::new(&["", ""]), 10, Some(4));
    let allocs: Vec<u64> = counts.iter().map(|tally| tally.allocs).collect();
    assert_eq!(allocs, [0, 0, 0, 0, 1, 0, 0, 0, 0, 0]);
}

#[test]
fn one_em_is_the_font_height_of_the_balloon_in_the_pixels_of_the_shell() {
    let mut rig = Rig::new(&[MOVING]);
    rig.define_balloon("font.height,20");
    for (shell_dpi, balloon_dpi, em) in [
        (96, 96, 20.0),
        (192, 96, 40.0),
        (96, 192, 10.0),
        (144, 96, 30.0),
        (96, 144, 20.0 * 96.0 / 144.0),
    ] {
        rig.attach_balloon(balloon_dpi);
        let got = rig.em(shell_dpi);
        assert!(
            (got - em).abs() < 1e-9,
            "シェル {shell_dpi}・バルーン {balloon_dpi}: {got}"
        );
    }
}

#[test]
fn a_balloon_without_a_usable_font_height_counts_as_twelve() {
    let mut rig = Rig::new(&[MOVING]);
    rig.attach_balloon(96);
    for descript in ["", "font.height,0", "font.height,-20", "font.height,28px"] {
        rig.define_balloon(descript);
        assert_eq!(rig.em(192), 24.0, "{descript:?}");
    }
}

#[test]
fn a_scope_without_a_balloon_takes_twelve_without_a_ratio() {
    assert_eq!(Rig::new(&[MOVING]).em(192), 12.0);
}

#[test]
fn a_balloon_defined_but_not_attached_takes_its_height_without_a_ratio() {
    let mut rig = Rig::new(&[MOVING]);
    rig.define_balloon("font.height,20");
    assert_eq!(rig.em(192), 20.0);
}

#[test]
fn a_surface_not_shown_is_gone_whatever_the_window_is() {
    for (hidden, minimized) in [(false, false), (true, false), (false, true), (true, true)] {
        let case = format!("隠れ {hidden}・最小化 {minimized}");
        assert_eq!(presence(false, hidden, minimized), Presence::Gone, "{case}");
        let shown = if hidden || minimized {
            Presence::Covered
        } else {
            Presence::Seen
        };
        assert_eq!(presence(true, hidden, minimized), shown, "{case}");
    }
}

/// 窓は、隠す印が無ければ、面が出たフレームの後の段で作られて見える。まだ作られていなくても見えていると数える。
#[test]
fn a_window_is_covered_only_while_the_hidden_mark_is_on() {
    let mut rig = Rig::new(&[MOVING]);
    let window = rig.windows.char_window(0).expect("窓");
    assert!(rig.world.get::<WindowHandle>(window).is_some(), "前提");
    for created in [true, false] {
        if !created {
            rig.world.entity_mut(window).remove::<WindowHandle>();
        }
        assert_eq!(window_presence(&rig.world, window, true), Presence::Seen);
        rig.world.entity_mut(window).insert(WindowHidden);
        assert_eq!(window_presence(&rig.world, window, true), Presence::Covered);
        assert_eq!(window_presence(&rig.world, window, false), Presence::Gone);
        rig.world.entity_mut(window).remove::<WindowHidden>();
        assert_eq!(window_presence(&rig.world, window, true), Presence::Seen);
    }
}
