//! 行の節の同期と薄れの台帳の合わせのテスト

use std::collections::BTreeSet;

use bevy_ecs::prelude::*;
use dola::time::testing::{at_ms, ms};
use wintf::com::shared::D2D1CommandList;
use wintf::ecs::{Arrangement, GraphicsCore, Visual, VisualDrawContent};

use super::nodes::{LineNodes, RecordedLine, SyncOutcome};
use crate::bindings::ID2D1DeviceContext;
use crate::canvas::{
    ChoiceLineContent, ChoiceRowSegment, GlyphRunContent, RegionTransform, Resident,
    ResidentContent, TextEffects,
};
use crate::choice::test_support::filled;
use crate::color::ChoicePaint;
use crate::layout::PositionedGlyph;
use crate::look::StyleId;
use crate::scroll_fade::{PushPermit, PushStep, ScrollOutFrame, scroll_out_opacity};
use crate::viewbox::{LineFade, LineKey, LineSpec, PxRect, block_axis_vector};
use crate::writing::WritingMode;

const LINE_PX: i32 = 20;
const LENGTH_MS: u32 = 300;
/// 2 行の面（横書き）。
const SIZE: (u32, u32) = (200, 40);

struct Fixture {
    _core: GraphicsCore,
    dc: ID2D1DeviceContext,
    world: World,
    scroll: Entity,
    nodes: LineNodes,
    records: usize,
    /// 記録の答えの描く範囲を、行の範囲から 4 辺へ広げる幅。
    spill: i32,
}

impl Fixture {
    fn new() -> Fixture {
        let core = GraphicsCore::new().expect("GraphicsCore::new 失敗");
        let dc = core
            .device_context()
            .expect("device_context")
            .as_interface::<ID2D1DeviceContext>()
            .clone();
        let mut world = World::new();
        let scroll = world
            .spawn((Visual::default(), Arrangement::default()))
            .id();
        Fixture {
            _core: core,
            dc,
            world,
            scroll,
            nodes: LineNodes::new(scroll),
            records: 0,
            spill: 0,
        }
    }

    fn list(&self) -> D2D1CommandList {
        empty_list(&self.dc)
    }

    /// 送りの位置 `block`（横書きの縦の値）で行 `indices` を描く同期を 1 回回す。
    fn sync(
        &mut self,
        block: i32,
        indices: &[usize],
        frame: Option<ScrollOutFrame>,
    ) -> SyncOutcome {
        if let Some(frame) = frame {
            self.nodes.set_scroll_out(frame);
        }
        let list = self.list();
        let lines = specs(indices);
        let content = spilled(&lines, self.spill);
        let mut records = 0;
        let mut record = |line: &LineSpec| {
            records += 1;
            Ok(RecordedLine {
                list: list.clone(),
                content: content(line.index),
                range_independent: true,
                holds: Vec::new(),
            })
        };
        let outcome = self
            .nodes
            .sync(&mut self.world, (0, block), &lines, &mut record)
            .unwrap();
        self.records += records;
        outcome
    }

    /// 送りの節の子を、行の番号（中身の範囲の上端から引いた値）で並べたもの。
    fn child_lines(&self) -> Vec<usize> {
        self.world
            .get::<Children>(self.scroll)
            .map(|c| c.iter().collect::<Vec<_>>())
            .unwrap_or_default()
            .iter()
            .map(|e| {
                let top = self
                    .world
                    .get::<VisualDrawContent>(*e)
                    .unwrap()
                    .local_aabb
                    .0
                    .top;
                (top as i32 / LINE_PX) as usize
            })
            .collect()
    }

    fn ordinals(&self) -> Vec<usize> {
        self.nodes.fade_ordinals().collect()
    }
}

fn resident(top: f32) -> Resident {
    let glyphs: Vec<PositionedGlyph> = "あいう"
        .chars()
        .enumerate()
        .map(|(i, ch)| PositionedGlyph {
            text: ch.to_string().into(),
            inline_pos: i as f32 * 10.0,
            advance: 10.0,
            style: StyleId::DEFAULT,
        })
        .collect();
    let w = glyphs.len() as f32 * 10.0;
    Resident {
        content: ResidentContent::GlyphRun(GlyphRunContent {
            glyphs: glyphs.into(),
            size: (w, LINE_PX as f32),
        }),
        transform: RegionTransform::translation(0.0, top),
        effects: TextEffects::default(),
    }
}

/// `lines` の行の番号から、行の範囲を 4 辺へ `spill` 広げた描く範囲を引く。
fn spilled(lines: &[LineSpec], spill: i32) -> impl Fn(usize) -> PxRect + '_ {
    move |index| {
        let range = lines.iter().find(|l| l.index == index).unwrap().range;
        PxRect {
            left: range.left - spill,
            top: range.top - spill,
            right: range.right + spill,
            bottom: range.bottom + spill,
        }
    }
}

fn specs(indices: &[usize]) -> Vec<LineSpec> {
    indices
        .iter()
        .map(|&index| {
            let top = index as i32 * LINE_PX;
            LineSpec {
                index,
                key: LineKey::new(index, &resident(top as f32), 1.0),
                range: PxRect {
                    left: 0,
                    top,
                    right: 200,
                    bottom: top + LINE_PX,
                },
            }
        })
        .collect()
}

/// 送りの位置 `before` から 1 段で `committed` へ進んだ押し出しの入力。
fn push(
    now_ms: i64,
    first_visible_line: usize,
    before: i32,
    ordinal: usize,
    committed: i32,
) -> ScrollOutFrame {
    ScrollOutFrame {
        frame_now: at_ms(now_ms),
        mode: WritingMode::HorizontalTb,
        size: SIZE,
        drop_all: false,
        push: Some(PushPermit {
            first_visible_line,
            before,
            steps: vec![PushStep {
                ordinal,
                at: at_ms(now_ms),
                committed,
            }],
            length: ms(LENGTH_MS),
        }),
    }
}

/// 押し出しの無い、時刻だけの入力。
fn idle(now_ms: i64, drop_all: bool) -> ScrollOutFrame {
    ScrollOutFrame {
        frame_now: at_ms(now_ms),
        mode: WritingMode::HorizontalTb,
        size: SIZE,
        drop_all,
        push: None,
    }
}

/// 子の並びを行の番号で写し直す。各フレームは (描く行, 引き取る行)。
/// 引き取りは台帳の末尾へ動かし、新しい行は `position(台帳の行の数, 番号の小さい描く行の数)` へ挿す。
fn replay(
    frames: &[(&[usize], &[usize])],
    position: impl Fn(&[usize], usize, usize) -> usize,
) -> Vec<usize> {
    let mut children: Vec<usize> = Vec::new();
    let mut fades = 0;
    let mut drawn = BTreeSet::new();
    for (lines, adopted) in frames {
        for gone in drawn.iter().copied().collect::<Vec<_>>() {
            if lines.contains(&gone) {
                continue;
            }
            drawn.remove(&gone);
            let at = children.iter().position(|c| *c == gone).unwrap();
            children.remove(at);
            if adopted.contains(&gone) {
                children.insert(fades, gone);
                fades += 1;
            }
        }
        for &line in *lines {
            if drawn.insert(line) {
                let before = drawn.range(..line).count();
                let at = position(&children, fades, before);
                children.insert(at, line);
            }
        }
    }
    children
}

#[test]
fn pushed_lines_line_up_oldest_first_and_new_lines_go_behind_them() {
    let mut f = Fixture::new();
    f.sync(0, &[0, 1], None);
    let first = f.sync(-20, &[1, 2], Some(push(0, 1, 0, 10, -20)));
    assert_eq!(
        first,
        SyncOutcome {
            recorded: 1,
            spawned: 1,
            despawned: 0,
            moved: true
        },
        "引き取りは消しに数えない"
    );
    f.sync(-40, &[2, 3], Some(push(50, 2, -20, 20, -40)));
    // 1 回の押し出しで 2 行が外れる。
    f.sync(-80, &[4, 5], Some(push(100, 4, -40, 30, -80)));

    let frames: [(&[usize], &[usize]); 4] = [
        (&[0, 1], &[]),
        (&[1, 2], &[0]),
        (&[2, 3], &[1]),
        (&[4, 5], &[2, 3]),
    ];
    let expected = vec![0, 1, 2, 3, 4, 5];
    assert_eq!(
        f.child_lines(),
        expected,
        "古い押し出し → 新しい押し出し → 描く行"
    );
    assert_eq!(replay(&frames, |_, fades, before| fades + before), expected);
    assert_ne!(
        replay(&frames, |_, _, before| before),
        expected,
        "挿す位置に台帳の行の数を足さない形では描く行が薄れている行より前に来る"
    );
    assert_eq!(
        f.ordinals(),
        vec![10, 20, 30, 30],
        "同じ押し出しの行は同じ序数"
    );
    assert!(f.nodes.is_fading());
}

#[test]
fn only_lines_pushed_above_the_window_are_adopted() {
    // 見える窓の先頭より後ろの外れた行は消す。
    let mut f = Fixture::new();
    f.sync(0, &[0, 1, 2], None);
    let outcome = f.sync(-20, &[1], Some(push(0, 1, 0, 10, -20)));
    assert_eq!(outcome.despawned, 1);
    assert_eq!(f.child_lines(), vec![0, 1]);
    assert_eq!(f.ordinals(), vec![10]);

    // どの段でも面と交わる行（縁が覗く行）は引き取らない。
    let mut f = Fixture::new();
    f.sync(0, &[0, 1], None);
    let outcome = f.sync(-10, &[1], Some(push(0, 1, 0, 10, -10)));
    assert_eq!(outcome.despawned, 1);
    assert_eq!(f.child_lines(), vec![1]);
    assert!(!f.nodes.is_fading());

    // 許しの無い入力では今と同じく消す。
    let mut f = Fixture::new();
    f.sync(0, &[0, 1], None);
    let outcome = f.sync(-20, &[1, 2], Some(idle(0, false)));
    assert_eq!(outcome.despawned, 1);
    assert_eq!(f.child_lines(), vec![1, 2]);
    assert!(!f.nodes.is_fading());
}

#[test]
fn expiry_and_drop_all_through_sync_count_as_despawns() {
    let mut f = Fixture::new();
    f.sync(0, &[0, 1], None);
    f.sync(-20, &[1, 2], Some(push(0, 1, 0, 10, -20)));
    f.sync(-40, &[2, 3], Some(push(100, 2, -20, 20, -40)));
    assert_eq!(f.child_lines(), vec![0, 1, 2, 3]);

    // 長さの直前は残り、長さちょうどのフレームで最初の押し出しの行だけが消える。
    let before = f.sync(-40, &[2, 3], Some(idle(LENGTH_MS as i64 - 1, false)));
    assert_eq!(before, SyncOutcome::default());
    let expired = f.sync(-40, &[2, 3], Some(idle(LENGTH_MS as i64, false)));
    assert_eq!(
        expired,
        SyncOutcome {
            despawned: 1,
            ..SyncOutcome::default()
        },
        "描く行の集まりは変わらないので、増えた 1 は台帳が消した節"
    );
    assert_eq!(f.child_lines(), vec![1, 2, 3]);
    assert_eq!(f.ordinals(), vec![20]);

    // 入力の無い同期は台帳に触らない。
    assert_eq!(f.sync(-40, &[2, 3], None), SyncOutcome::default());
    assert_eq!(f.ordinals(), vec![20]);

    let dropped = f.sync(-40, &[2, 3], Some(idle(150, true)));
    assert_eq!(dropped.despawned, 1);
    assert_eq!(f.child_lines(), vec![2, 3]);
    assert!(!f.nodes.is_fading());
}

#[test]
fn retimed_fades_expire_by_the_new_time() {
    let mut f = Fixture::new();
    f.sync(0, &[0, 1], None);
    f.sync(-20, &[1, 2], Some(push(0, 1, 0, 10, -20)));
    f.nodes
        .retime_fades(|ordinal| (ordinal == 10).then(|| at_ms(200)));
    assert_eq!(
        f.sync(-20, &[1, 2], Some(idle(LENGTH_MS as i64, false))),
        SyncOutcome::default(),
        "引き直した時刻からはまだ長さが経っていない"
    );
    f.nodes.retime_fades(|_| None);
    assert_eq!(
        f.sync(-20, &[1, 2], Some(idle(LENGTH_MS as i64, false)))
            .despawned,
        1,
        "時刻を引けない行は消す"
    );
}

#[test]
fn sync_without_input_keeps_todays_answers() {
    // 押し出しのある台本を入力なしで回すと、外れた行は消え、子は番号の順に並ぶ。
    let script: [(i32, &[usize]); 5] = [
        (0, &[0, 1]),
        (-20, &[1, 2]),
        (-40, &[2, 3]),
        (-20, &[1, 2, 3]),
        (-80, &[4, 5]),
    ];
    let expected = [
        SyncOutcome {
            recorded: 2,
            spawned: 2,
            despawned: 0,
            moved: false,
        },
        SyncOutcome {
            recorded: 1,
            spawned: 1,
            despawned: 1,
            moved: true,
        },
        SyncOutcome {
            recorded: 1,
            spawned: 1,
            despawned: 1,
            moved: true,
        },
        SyncOutcome {
            recorded: 1,
            spawned: 1,
            despawned: 0,
            moved: true,
        },
        SyncOutcome {
            recorded: 2,
            spawned: 2,
            despawned: 3,
            moved: true,
        },
    ];
    let mut f = Fixture::new();
    let mut frames: Vec<(&[usize], &[usize])> = Vec::new();
    for ((block, lines), want) in script.iter().zip(expected) {
        assert_eq!(f.sync(*block, lines, None), want, "{lines:?}");
        frames.push((lines, &[]));
        if *lines == [1, 2, 3] {
            assert_eq!(f.child_lines(), vec![1, 2, 3]);
            let today = replay(&frames, |_, fades, before| fades + before);
            assert_eq!(today, vec![1, 2, 3]);
            assert_ne!(
                replay(&frames, |children, _, _| children.len()),
                today,
                "入力の無い道で挿す位置を変える形（末尾へ足す）では並びが違う"
            );
        }
    }
    assert_eq!(f.child_lines(), vec![4, 5]);
    assert_eq!(f.records, 7);
    assert!(!f.nodes.is_fading());
    assert_eq!(f.ordinals(), Vec::<usize>::new());
}

/// 縦書きの 2 列の面（列の幅 20）。
const VERTICAL_SIZE: (u32, u32) = (40, 200);

/// 書字方向 `mode` の行 `index` の範囲（行の丈 `LINE_PX` に `ink` だけインクの縁が送りの向きの手前へはみ出す）。
fn range_in(mode: WritingMode, index: usize, ink: i32) -> PxRect {
    let start = index as i32 * LINE_PX;
    match mode {
        WritingMode::HorizontalTb => PxRect {
            left: 0,
            top: start,
            right: 200,
            bottom: start + LINE_PX + ink,
        },
        WritingMode::VerticalLr => PxRect {
            left: start,
            top: 0,
            right: start + LINE_PX + ink,
            bottom: 200,
        },
        WritingMode::VerticalRl => {
            let right = VERTICAL_SIZE.0 as i32 - start;
            PxRect {
                left: right - LINE_PX - ink,
                top: 0,
                right,
                bottom: 200,
            }
        }
    }
}

/// 1 行ぶん送ったときの送りの位置の符号（横書きと vertical_lr は負・vertical_rl は正）。
fn sign(mode: WritingMode) -> i32 {
    match mode {
        WritingMode::VerticalRl => 1,
        _ => -1,
    }
}

fn size_of(mode: WritingMode) -> (u32, u32) {
    match mode {
        WritingMode::HorizontalTb => SIZE,
        _ => VERTICAL_SIZE,
    }
}

fn plain_spec(mode: WritingMode, index: usize) -> LineSpec {
    LineSpec {
        index,
        key: LineKey::new(index, &resident(index as f32 * LINE_PX as f32), 1.0),
        range: range_in(mode, index, 0),
    }
}

fn push_in(
    mode: WritingMode,
    now_ms: i64,
    first_visible_line: usize,
    before: i32,
    ordinal: usize,
    committed: i32,
) -> ScrollOutFrame {
    let mut frame = push(now_ms, first_visible_line, before, ordinal, committed);
    frame.mode = mode;
    frame.size = size_of(mode);
    frame
}

fn idle_in(mode: WritingMode, now_ms: i64) -> ScrollOutFrame {
    let mut frame = idle(now_ms, false);
    frame.mode = mode;
    frame.size = size_of(mode);
    frame
}

impl Fixture {
    /// 送りの位置 `block` を `mode` のベクトルへ写し、`specs` を描く同期を 1 回回す（記録ごとに別の命令の列を作る）。
    fn sync_specs(
        &mut self,
        mode: WritingMode,
        block: i32,
        specs: &[LineSpec],
        frame: Option<ScrollOutFrame>,
    ) -> SyncOutcome {
        if let Some(frame) = frame {
            self.nodes.set_scroll_out(frame);
        }
        let dc = self.dc.clone();
        let content = spilled(specs, self.spill);
        let mut records = 0;
        let mut record = |line: &LineSpec| {
            records += 1;
            Ok(RecordedLine {
                list: empty_list(&dc),
                content: content(line.index),
                range_independent: true,
                holds: Vec::new(),
            })
        };
        let outcome = self
            .nodes
            .sync(
                &mut self.world,
                block_axis_vector(mode, block),
                specs,
                &mut record,
            )
            .unwrap();
        self.records += records;
        outcome
    }

    fn children(&self) -> Vec<Entity> {
        self.world
            .get::<Children>(self.scroll)
            .map(|c| c.iter().collect())
            .unwrap_or_default()
    }

    fn offset_of(&self, entity: Entity) -> (i32, i32) {
        let offset = self
            .world
            .get::<Arrangement>(entity)
            .map(|a| a.offset)
            .unwrap_or_default();
        (offset.x as i32, offset.y as i32)
    }

    fn scroll_offset(&self) -> (i32, i32) {
        self.offset_of(self.scroll)
    }

    fn opacity_of(&self, entity: Entity) -> f32 {
        self.world.get::<Visual>(entity).unwrap().opacity
    }
}

fn empty_list(dc: &ID2D1DeviceContext) -> D2D1CommandList {
    // SAFETY: dc は生きている GraphicsCore の文脈。空の命令の列を作って閉じるだけで、的は呼び出しの中で付け替える。
    unsafe {
        let list = dc.CreateCommandList().unwrap();
        dc.SetTarget(&list);
        dc.BeginDraw();
        dc.EndDraw(None, None).ok().unwrap();
        list.Close().ok().unwrap();
        D2D1CommandList::new(list)
    }
}

fn add((ax, ay): (i32, i32), (bx, by): (i32, i32)) -> (i32, i32) {
    (ax + bx, ay + by)
}

/// 描く範囲が行の範囲より広くても、押し出される行と段は行の範囲から決まる（描く範囲では面に残って見える行も押し出す）。
#[test]
fn a_line_drawn_beyond_its_range_is_pushed_at_the_same_step() {
    for mode in [
        WritingMode::HorizontalTb,
        WritingMode::VerticalLr,
        WritingMode::VerticalRl,
    ] {
        let s = sign(mode);
        let play = |spill: i32| {
            let lines = |of: &[usize]| -> Vec<LineSpec> {
                of.iter().map(|&i| plain_spec(mode, i)).collect()
            };
            let mut f = Fixture::new();
            f.spill = spill;
            f.sync_specs(mode, 0, &lines(&[0, 1]), None);
            let first = f.children()[0];
            let mut frame = push_in(mode, 0, 2, 0, 10, s * 20);
            let permit = frame.push.as_mut().unwrap();
            permit.steps.push(PushStep {
                ordinal: 20,
                at: at_ms(0),
                committed: s * 40,
            });
            f.sync_specs(mode, s * 40, &lines(&[2, 3]), Some(frame));
            let places: Vec<_> = f.children().iter().map(|e| f.offset_of(*e)).collect();
            (f.children()[0] == first, f.ordinals(), places)
        };
        let plain = play(0);
        assert_eq!(
            (plain.0, &plain.1[..]),
            (true, &[10, 20][..]),
            "前提: {mode:?}"
        );
        assert_eq!(play(LINE_PX + 5), plain, "{mode:?}");
    }
}

#[test]
fn fading_lines_stay_where_they_were_just_before_the_push() {
    for mode in [
        WritingMode::HorizontalTb,
        WritingMode::VerticalLr,
        WritingMode::VerticalRl,
    ] {
        let s = sign(mode);
        let specs = |indices: &[usize]| -> Vec<LineSpec> {
            indices.iter().map(|&i| plain_spec(mode, i)).collect()
        };
        let mut f = Fixture::new();
        f.sync_specs(mode, 0, &specs(&[0, 1]), None);
        f.sync_specs(
            mode,
            s * 20,
            &specs(&[1, 2]),
            Some(push_in(mode, 0, 1, 0, 10, s * 20)),
        );
        let first = f.children()[0];
        let unrewritten = f.offset_of(first);
        f.sync_specs(
            mode,
            s * 40,
            &specs(&[2, 3]),
            Some(push_in(mode, 50, 2, s * 20, 20, s * 40)),
        );
        let children = f.children();
        let (first_now, second) = (children[0], children[1]);
        assert_eq!(first_now, first, "{mode:?}");
        assert_eq!(f.scroll_offset(), block_axis_vector(mode, s * 40));
        assert_eq!(
            add(f.scroll_offset(), f.offset_of(first)),
            (0, 0),
            "{mode:?}: 最初に押し出された行は送りの位置 0 のときの場所のまま"
        );
        assert_eq!(
            add(f.scroll_offset(), f.offset_of(second)),
            block_axis_vector(mode, s * 20),
            "{mode:?}: 次に押し出された行はその押し出しの直前の場所"
        );
        assert_ne!(
            add(f.scroll_offset(), unrewritten),
            (0, 0),
            "{mode:?}: 据え直さない形では送りと一緒に動いてしまう"
        );
    }
}

/// 押し出される行の、フレーム `frame` での鍵の形（どれもフレームごとに鍵が変わる）。
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// 現れるフェードの途中の字を含む行。
    RevealFade,
    /// ホバーの帯のある選択肢の行。
    HoverBand,
    /// 色つきの字（既定でない書式の字）を、現れるフェードの途中で含む行。
    Coloured,
}

fn varying_spec(kind: Kind, frame: usize) -> LineSpec {
    let mut spec = plain_spec(WritingMode::HorizontalTb, 0);
    let mut resident = resident(0.0);
    let fading = LineFade::new(&[(2, 0.1 + 0.1 * frame as f32)], &[]);
    match kind {
        Kind::RevealFade => spec.key.set_fade(fading),
        Kind::HoverBand => {
            let ResidentContent::GlyphRun(run) = resident.content.clone() else {
                unreachable!()
            };
            let paint = match frame.is_multiple_of(2) {
                true => filled((0, 0, 255), (255, 255, 255)),
                false => ChoicePaint::default(),
            };
            resident.content = ResidentContent::Choice(ChoiceLineContent {
                run,
                segments: vec![ChoiceRowSegment {
                    ordinal: 0,
                    inline_range: (0.0, 30.0),
                    paint,
                }]
                .into(),
                band_extent: LINE_PX as f32,
                band_offset: 0.0,
            });
            spec.key = LineKey::new(0, &resident, 1.0);
        }
        Kind::Coloured => {
            let ResidentContent::GlyphRun(run) = &mut resident.content else {
                unreachable!()
            };
            let mut glyphs = run.glyphs.to_vec();
            glyphs[1].style = StyleId(1);
            run.glyphs = glyphs.into();
            spec.key = LineKey::new(0, &resident, 1.0);
            spec.key.set_fade(fading);
        }
    }
    spec
}

#[test]
fn pushed_lines_keep_their_commands_and_are_not_recorded_again() {
    const FRAMES: usize = 5;
    for kind in [Kind::RevealFade, Kind::HoverBand, Kind::Coloured] {
        assert_ne!(
            varying_spec(kind, 0).key,
            varying_spec(kind, 1).key,
            "{kind:?}: 描かれ続けるなら鍵が毎フレーム変わる行"
        );
        let mode = WritingMode::HorizontalTb;
        let rest = |indices: &[usize]| -> Vec<LineSpec> {
            indices.iter().map(|&i| plain_spec(mode, i)).collect()
        };
        let mut first = vec![varying_spec(kind, 0)];
        first.extend(rest(&[1]));

        let mut f = Fixture::new();
        f.sync_specs(mode, 0, &first, None);
        let line = f.children()[0];
        let content = f.world.get::<VisualDrawContent>(line).unwrap().clone();
        f.sync_specs(mode, -20, &rest(&[1, 2]), Some(push(0, 1, 0, 10, -20)));
        let records = f.records;
        let mut opacities = Vec::new();
        for frame in 1..=FRAMES {
            let outcome = f.sync_specs(
                mode,
                -20,
                &rest(&[1, 2]),
                Some(idle(frame as i64 * 40, false)),
            );
            assert_eq!(outcome, SyncOutcome::default(), "{kind:?}");
            assert_eq!(f.children()[0], line);
            assert_eq!(
                f.world.get::<VisualDrawContent>(line),
                Some(&content),
                "{kind:?}: 命令の列は押し出しの直前のまま"
            );
            opacities.push(f.opacity_of(line));
        }
        assert_eq!(f.records, records, "{kind:?}: 不透明度だけのフレーム");
        assert!(
            opacities.windows(2).all(|w| w[1] < w[0]),
            "{kind:?}: 毎フレーム不透明度だけが変わる {opacities:?}"
        );

        // 毎フレーム記録し直す形の答え: 同じ行を同じ台で描き続けると鍵が変わるたびに記録する。
        let mut g = Fixture::new();
        g.sync_specs(mode, 0, &first, None);
        let base = g.records;
        for frame in 1..=FRAMES {
            let mut specs = vec![varying_spec(kind, frame)];
            specs.extend(rest(&[1, 2]));
            g.sync_specs(mode, -20, &specs, None);
        }
        let rerecorded = g.records - base - 1;
        assert_eq!(rerecorded, FRAMES, "{kind:?}");
        assert_ne!(
            f.records - records,
            rerecorded,
            "{kind:?}: 毎フレーム記録し直す形なら記録の回数が増える"
        );
    }
}

#[test]
fn a_fading_line_whose_index_is_drawn_again_is_released() {
    let mut f = Fixture::new();
    f.sync(0, &[0, 1], None);
    f.sync(-20, &[1, 2], Some(push(0, 1, 0, 10, -20)));
    let fading = f.children()[0];
    assert!(f.nodes.is_fading());

    let outcome = f.sync(0, &[0, 1, 2], Some(idle(50, false)));
    // 入力の無い同期は台帳に触らないので、同じ流れを入力なしで戻すと戻った行を放さない。
    let mut kept = Fixture::new();
    kept.sync(0, &[0, 1], None);
    kept.sync(-20, &[1, 2], Some(push(0, 1, 0, 10, -20)));
    kept.sync(0, &[0, 1, 2], None);
    assert!(kept.nodes.is_fading());
    assert_eq!(kept.child_lines().len(), 4);
    assert_ne!(
        f.child_lines(),
        kept.child_lines(),
        "戻った行を放さない形では同じ番号の行が 2 つ並ぶ"
    );
    assert_eq!(
        outcome,
        SyncOutcome {
            recorded: 1,
            spawned: 1,
            despawned: 1,
            moved: true
        },
        "台帳が消した節は消しに数える"
    );
    assert!(!f.nodes.is_fading());
    assert!(f.world.get_entity(fading).is_err());
    assert_eq!(f.child_lines(), vec![0, 1, 2]);
}

#[test]
fn lines_peeking_at_the_edge_fade_only_after_they_leave_the_drawn_set() {
    let mode = WritingMode::HorizontalTb;
    // 行 0 はインクの縁が 5px 下へはみ出す。
    let specs = |indices: &[usize]| -> Vec<LineSpec> {
        indices
            .iter()
            .map(|&i| LineSpec {
                range: range_in(mode, i, if i == 0 { 5 } else { 0 }),
                ..plain_spec(mode, i)
            })
            .collect()
    };
    let mut f = Fixture::new();
    f.sync_specs(mode, 0, &specs(&[0, 1]), None);
    let peeking = f.children()[0];
    // 同じ押し出しで、縁がはみ出さず最初の押し出しで描く集まりから外れる行 0。
    let plain = |indices: &[usize]| -> Vec<LineSpec> {
        indices.iter().map(|&i| plain_spec(mode, i)).collect()
    };
    let mut g = Fixture::new();
    g.sync_specs(mode, 0, &plain(&[0, 1]), None);
    let left = g.children()[0];

    // 見える窓は行 1 からだが、行 0 は縁が覗いて描く集まりに残る。
    f.sync_specs(
        mode,
        -20,
        &specs(&[0, 1, 2]),
        Some(push_in(mode, 0, 1, 0, 10, -20)),
    );
    assert!(!f.nodes.is_fading());
    assert_eq!(f.opacity_of(peeking), 1.0, "覗いている間は不透明のまま");
    f.sync_specs(mode, -20, &specs(&[0, 1, 2]), Some(idle_in(mode, 100)));
    assert_eq!(f.opacity_of(peeking), 1.0);
    g.sync_specs(
        mode,
        -20,
        &plain(&[1, 2]),
        Some(push_in(mode, 0, 1, 0, 10, -20)),
    );
    g.sync_specs(mode, -20, &plain(&[1, 2]), Some(idle_in(mode, 100)));

    // 描く集まりから外れたフレームから薄れる。
    f.sync_specs(
        mode,
        -40,
        &specs(&[2, 3]),
        Some(push_in(mode, 200, 2, -20, 20, -40)),
    );
    assert_eq!(f.ordinals(), vec![20, 20]);
    let children = f.children();
    assert_eq!(children[0], peeking);
    assert_eq!(
        add(f.scroll_offset(), f.offset_of(peeking)),
        (0, -20),
        "外れる直前の場所"
    );
    assert_eq!(f.opacity_of(peeking), 1.0, "押し出しのフレームは 1");

    g.sync_specs(
        mode,
        -40,
        &plain(&[2, 3]),
        Some(push_in(mode, 200, 2, -20, 20, -40)),
    );

    let now = 200 + LENGTH_MS as i64 / 2;
    f.sync_specs(mode, -40, &specs(&[2, 3]), Some(idle_in(mode, now)));
    g.sync_specs(mode, -40, &plain(&[2, 3]), Some(idle_in(mode, now)));
    let expected = scroll_out_opacity(at_ms(now), at_ms(200), ms(LENGTH_MS)).unwrap();
    assert_eq!(f.opacity_of(peeking).to_bits(), expected.to_bits());
    assert_eq!(
        f.opacity_of(children[1]).to_bits(),
        expected.to_bits(),
        "同じ押し出しで外れた行は同じ時刻で薄れる"
    );
    assert!(g.world.get_entity(left).is_err());
    assert_ne!(
        f.ordinals(),
        g.ordinals(),
        "見える窓から外れた時点で引き取る形なら早く薄れる（この時刻には薄れ切って消えている）"
    );
}

#[test]
fn lines_never_drawn_do_not_enter_the_ledger() {
    let mut f = Fixture::new();
    f.sync(0, &[0, 1], None);
    // 1 回にまとめて足された字で行 2・3 は一度も描かれずに見える窓の上へ抜ける。
    f.sync(-80, &[4, 5], Some(push(0, 4, 0, 10, -80)));
    assert_eq!(f.ordinals(), vec![10, 10]);
    assert_eq!(f.child_lines(), vec![0, 1, 4, 5]);
    // 同じ押し出しの前に行 2・3 も描いていた形。
    let mut g = Fixture::new();
    g.sync(0, &[0, 1, 2, 3], None);
    g.sync(-80, &[4, 5], Some(push(0, 4, 0, 10, -80)));
    assert_eq!(g.ordinals().len(), 4);
    assert_ne!(
        f.ordinals(),
        g.ordinals(),
        "見える窓より前の番号を全部引き取る形なら描かれなかった行も入る"
    );
}
