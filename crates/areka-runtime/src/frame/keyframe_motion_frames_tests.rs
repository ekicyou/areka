//! 表情・着せ替え・コマの切り替えと動きを同じフレームに重ね、フレームごとに画面の絵を読む
//! （窓は出さない・GPU の装置を使う）。
//!
//! 読むのは、席の相を本番の順に全部回し、続く配置・描画・合成の段も終えた後の描画面の画素である。
//! 画面の更新が見せるのはこの画素だけなので、相の間の途中の姿は数えない。

use areka_emo_compose::{ComposeMethod, PatternFrame};
use areka_placement::follow::refresh_osuwari_targets;
use bevy_ecs::schedule::ScheduleLabel;
use wintf::ecs::window::insets_double::written_offset;
use wintf::ecs::world::{
    Composition, Draw, FrameCount, PostLayout, PreRenderSurface, RenderSurface,
};
use wintf::ecs::{InsetsPx, Visual};

use super::super::super::super::run_seat_phases;
use super::*;
use crate::overflow_parity_test_support::{
    Desk, margin_of, screen_world, standing_of, surface_owner, surface_pixels,
};

#[path = "keyframe_motion_switch_tests.rs"]
mod switch;

/// どの動きも 1 秒に 1 px 動く。`enter` は 1 → 5、`leave` は 9 → 5、`tide` は 10 → 14 を繰り返す。
/// `appear` は 4 秒で透明から濃くなる。
const MOTIONS: &str = "\
keyframe.enter\n{\ntarget,translate-x\ntime,4s\neasing,linear\nfill-mode,forwards\nframe,0%,1\nframe,100%,5\n}\n\
keyframe.leave\n{\ntarget,translate-x\ntime,4s\neasing,linear\nfill-mode,forwards\nframe,0%,9\nframe,100%,5\n}\n\
keyframe.tide\n{\ntarget,translate-x\ntime,4s\neasing,linear\niteration-count,infinite\nframe,0%,10\nframe,100%,14\n}\n\
keyframe.appear\n{\ntarget,alpha\ntime,4s\neasing,linear\nframe,0%,0%\nframe,100%,100%\n}\n";

/// 点の絵は、動きが無ければどれも左上の同じ所に在る。
const FACES: &str = "\
surface0\n{\nelement0,overlay,ground.png,0,0\nelement1,overlay,red.png,0,0,--keyframe,enter\n\
element2,overlay,white.png,0,0,--keyframe,tide\n}\n\
surface1\n{\nelement0,overlay,ground.png,0,0\nelement1,overlay,green.png,0,0,--keyframe,leave\n\
element2,overlay,white.png,0,0,--keyframe,tide\n}\n\
surface2\n{\nelement0,overlay,ground.png,0,0\nelement1,overlay,blue.png,0,0\n}\n\
surface3\n{\nelement0,overlay,ground.png,0,0\nelement1,overlay,red.png,0,0,--keyframe,appear\n}\n\
surface4\n{\nelement0,overlay,ground.png,0,0\nelement2,overlay,white.png,0,0,--keyframe,tide\n\
animation5.interval,bind\nanimation5.pattern0,overlay,10,0,0,0\n\
animation6.interval,bind\nanimation6.pattern0,overlay,11,0,0,0\n\
animation7.interval,bind\nanimation7.pattern0,overlay,12,0,0,0\n\
animation8.interval,never\nanimation8.pattern0,overlay,10,0,0,0\n}\n\
surface10\n{\nelement0,overlay,blue.png,0,0,--keyframe,enter\n}\n\
surface11\n{\nelement0,overlay,green.png,0,0,--keyframe,leave\n}\n\
surface12\n{\nelement0,overlay,red.png,0,0,--keyframe,appear\n}\n";

/// フレームを画面まで回す席。
struct Screen {
    desk: Desk,
    stage: Stage,
}

impl Screen {
    fn new(text: &str) -> Self {
        let shell = shell_with(text, CopiedBraces::default());
        let mut stage = Stage::on(screen_world(), shell);
        let desk = Desk::adopt(&mut stage.rig.world, InsetsPx::default());
        Self { desk, stage }
    }

    fn faces() -> Self {
        Self::new(&format!("{MOTIONS}{FACES}"))
    }

    /// `secs` 秒の時刻のフレームに `commands` を届け、終わりに画面に在る絵を返す。
    fn frame<const N: usize>(&mut self, secs: i64, commands: [PresentCommand; N]) -> Vec<String> {
        self.stage.send(commands);
        let Rig { world, wiring, .. } = &mut self.stage.rig;
        world.insert_resource(FrameTime(at_ms(secs * 1_000)));
        world.resource_mut::<FrameCount>().0 += 1;
        let retargeted = refresh_osuwari_targets(world);
        run_seat_phases(wiring, SEAT, world, None, &retargeted);
        to_screen(world, &mut self.desk);
        self.seen()
    }

    /// スコープ 0 の画面の点（[`dots_of`]）。
    fn seen(&mut self) -> Vec<String> {
        let window = self.stage.window();
        dots_of(&mut self.stage.rig.world, window)
    }

    fn cover(&mut self) {
        let window = self.stage.window();
        self.stage.rig.world.entity_mut(window).insert(WindowHidden);
    }

    fn uncover(&mut self) {
        let window = self.stage.window();
        let world = &mut self.stage.rig.world;
        world.entity_mut(window).remove::<WindowHidden>();
    }
}

/// 席の相を終えたフレームを、窓への書き込みと合成の段まで進める。
fn to_screen(world: &mut World, desk: &mut Desk) {
    world.run_schedule(PostLayout);
    desk.settle(world, "フレーム");
    for schedule in [
        Draw.intern(),
        PreRenderSurface.intern(),
        RenderSurface.intern(),
        Composition.intern(),
    ] {
        world.run_schedule(schedule);
    }
    world.clear_trackers();
}

/// キャラクターの窓 `window` の中に見える点を、上の行から・左から `色@外形の左上からの位置` で並べる
/// （外形の一番上の行に在れば横の位置だけ・薄ければ濃さも）。窓の外へ出た点は切れて見えない。
/// 窓か面が隠れていれば `hidden` だけ。
fn dots_of(world: &mut World, window: Entity) -> Vec<String> {
    let owner = surface_owner(world, window);
    let shown = world.get::<Visual>(owner).expect("見た目").is_visible;
    if !shown || world.get::<WindowHidden>(window).is_some() {
        return vec!["hidden".into()];
    }
    let (margin, standing) = (margin_of(world, window), standing_of(world, window));
    let widened = (
        standing.right - standing.left + margin.left + margin.right,
        standing.bottom - standing.top + margin.top + margin.bottom,
    );
    let [root, own] = [window, owner].map(|e| written_offset(world, e).expect("見た目"));
    let origin = ((root.0 + own.0) as i32, (root.1 + own.1) as i32);
    let (width, bytes) = surface_pixels(world, owner);
    let pixels = bytes.chunks(4).enumerate();
    pixels
        .filter(|(_, pixel)| pixel[3] > 0)
        .map(|(i, pixel)| {
            let at = ((i % width) as i32 + origin.0, (i / width) as i32 + origin.1);
            (at, pixel)
        })
        .filter(|((x, y), _)| (0..widened.0).contains(x) && (0..widened.1).contains(y))
        .map(|((x, y), pixel)| {
            let alpha = pixel[3];
            let lit = |color: [u8; 4]| color.map(|c| if c == 255 { alpha } else { 0 });
            let dot = DOTS.iter().find(|(_, color)| lit(*color) == pixel);
            let (name, _) = dot.unwrap_or_else(|| panic!("混ざった色 {pixel:?}"));
            let at = match (x - margin.left, y - margin.top) {
                (x, 0) => format!("{name}@{x}"),
                (x, y) => format!("{name}@{x},{y}"),
            };
            match (f64::from(alpha) / 2.55).round() {
                100.0 => at,
                percent => format!("{at} {percent}%"),
            }
        })
        .collect()
}

/// 面 4 に、着せ替え `binds` と、アニメーション 8 のコマ（サーフェスの番号と横の位置）を付けて出す。
fn dressed(binds: &[u32], cell: Option<(u32, i64)>) -> PresentCommand {
    let mut pattern = PatternState::default();
    if let Some((surface_id, x)) = cell {
        let frame = PatternFrame {
            surface_id,
            method: ComposeMethod::Overlay,
            x,
            y: 0,
        };
        pattern.set(8, frame);
    }
    PresentCommand::ShowSurface {
        target: BODY,
        surface_id: 4,
        binds: BindSet::from_ids(binds.iter().copied()),
        pattern,
        reply: None,
    }
}

fn hide() -> PresentCommand {
    PresentCommand::Hide {
        target: BODY,
        reply: None,
    }
}

#[test]
fn another_surface_appears_together_with_its_own_value() {
    let mut screen = Screen::faces();
    assert_eq!(screen.frame(0, [show(0)]), ["red@1", "white@10"]);
    assert_eq!(screen.frame(1, []), ["red@2", "white@11"]);
    assert_eq!(screen.frame(2, [show(1)]), ["green@9", "white@12"]);
    assert_eq!(screen.frame(3, []), ["green@8", "white@13"]);
    assert_eq!(screen.frame(5, [show(2)]), ["blue@0"]);
    assert_eq!(screen.frame(6, [show(0)]), ["red@1", "white@12"]);
    assert_eq!(screen.frame(7, [show(1)]), ["green@9", "white@13"]);
}

#[test]
fn a_dress_put_on_or_taken_off_appears_together_with_its_own_value() {
    let mut screen = Screen::faces();
    let wear = |binds: &[u32]| [dressed(binds, None)];
    assert_eq!(screen.frame(0, wear(&[5])), ["blue@1", "white@10"]);
    assert_eq!(screen.frame(1, []), ["blue@2", "white@11"]);
    assert_eq!(screen.frame(2, wear(&[6])), ["green@9", "white@12"]);
    let both = ["blue@1", "green@8", "white@13"];
    assert_eq!(screen.frame(3, wear(&[5, 6])), both);
    assert_eq!(screen.frame(4, wear(&[5])), ["blue@2", "white@10"]);
    assert_eq!(screen.frame(5, wear(&[])), ["white@11"]);
}

#[test]
fn another_cell_of_an_animation_appears_together_with_its_own_value() {
    let mut screen = Screen::faces();
    let cell = |surface, x| [dressed(&[], Some((surface, x)))];
    assert_eq!(screen.frame(0, cell(10, 0)), ["blue@1", "white@10"]);
    assert_eq!(screen.frame(1, cell(10, 3)), ["blue@5", "white@11"]);
    assert_eq!(screen.frame(2, cell(11, 0)), ["green@9", "white@12"]);
    assert_eq!(screen.frame(3, []), ["green@8", "white@13"]);
    assert_eq!(screen.frame(4, cell(10, 0)), ["blue@1", "white@10"]);
    assert_eq!(screen.frame(5, [dressed(&[], None)]), ["white@11"]);
}

/// 透明から始まる絵は、出たフレームに見えない。次のフレームの濃さで、絵が載っていることも分かる。
#[test]
fn a_picture_that_starts_transparent_is_never_seen_at_full_density() {
    let mut screen = Screen::faces();
    assert_eq!(screen.frame(0, [show(3)]), [""; 0]);
    assert_eq!(screen.frame(1, []), ["red@0 25%"]);
    assert_eq!(screen.frame(2, [show(0)]), ["red@1", "white@10"]);
    assert_eq!(screen.frame(3, [show(3)]), [""; 0]);
    assert_eq!(screen.frame(5, []), ["red@0 50%"]);
    assert_eq!(screen.frame(6, [hide()]), ["hidden"]);
    assert_eq!(screen.frame(7, [show(3)]), [""; 0]);
    assert_eq!(screen.frame(8, [show(0), show(3)]), [""; 0]);
    assert_eq!(screen.frame(9, [dressed(&[7], None)]), ["white@13"]);
    assert_eq!(
        screen.frame(10, [dressed(&[7], None)]),
        ["red@0 25%", "white@10"]
    );
    assert_eq!(
        screen.frame(11, [dressed(&[], Some((12, 0)))]),
        ["white@11"]
    );
    assert_eq!(screen.frame(12, []), ["red@0 25%", "white@12"]);
}

#[test]
fn a_surface_left_and_returned_within_one_frame_starts_over_in_that_frame() {
    let mut screen = Screen::faces();
    screen.frame(0, [show(0)]);
    assert_eq!(screen.frame(3, []), ["red@4", "white@13"]);
    let again = [show(1), show(0)];
    assert_eq!(screen.frame(5, again), ["red@1", "white@11"]);
    assert_eq!(screen.frame(6, []), ["red@2", "white@12"]);
    assert_eq!(screen.frame(7, [hide(), show(0)]), ["red@1", "white@13"]);
    assert_eq!(screen.frame(9, [show(0)]), ["red@3", "white@11"]);
}

#[test]
fn a_surface_shown_again_starts_over_from_its_first_frame() {
    let mut screen = Screen::faces();
    screen.frame(0, [show(0)]);
    assert_eq!(screen.frame(2, []), ["red@3", "white@12"]);
    assert_eq!(screen.frame(3, [hide()]), ["hidden"]);
    assert_eq!(screen.frame(5, []), ["hidden"]);
    assert_eq!(screen.frame(6, [show(0)]), ["red@1", "white@12"]);
    assert_eq!(screen.frame(7, []), ["red@2", "white@13"]);
    screen.frame(8, [hide()]);
    assert_eq!(screen.frame(9, [show(1)]), ["green@9", "white@11"]);
}

#[test]
fn a_window_uncovered_shows_the_value_of_now_from_its_first_frame() {
    let mut screen = Screen::faces();
    assert_eq!(screen.frame(0, [show(0)]), ["red@1", "white@10"]);
    screen.cover();
    assert_eq!(screen.frame(1, []), ["hidden"]);
    screen.uncover();
    assert_eq!(screen.frame(3, []), ["red@4", "white@13"]);
    screen.cover();
    screen.frame(4, []);
    screen.uncover();
    assert_eq!(screen.frame(5, [show(1)]), ["green@9", "white@11"]);
}
