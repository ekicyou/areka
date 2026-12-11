//! 行の節の同期と薄れの台帳の合わせのテスト

use std::collections::BTreeSet;

use bevy_ecs::prelude::*;
use dola::time::testing::{at_ms, ms};
use wintf::com::shared::D2D1CommandList;
use wintf::ecs::{Arrangement, GraphicsCore, Visual, VisualDrawContent};

use super::nodes::{LineNodes, RecordedLine, SyncOutcome};
use crate::bindings::ID2D1DeviceContext;
use crate::canvas::{GlyphRunContent, RegionTransform, Resident, ResidentContent, TextEffects};
use crate::layout::PositionedGlyph;
use crate::look::StyleId;
use crate::scroll_fade::{PushPermit, PushStep, ScrollOutFrame};
use crate::viewbox::{LineKey, LineSpec, PxRect};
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
        }
    }

    fn list(&self) -> D2D1CommandList {
        // SAFETY: dc は生きている GraphicsCore の文脈。空の命令の列を作って閉じるだけで、的は呼び出しの中で付け替える。
        unsafe {
            let list = self.dc.CreateCommandList().unwrap();
            self.dc.SetTarget(&list);
            self.dc.BeginDraw();
            self.dc.EndDraw(None, None).ok().unwrap();
            list.Close().ok().unwrap();
            D2D1CommandList::new(list)
        }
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
        let mut records = 0;
        let mut record = |_: usize| {
            records += 1;
            Ok(RecordedLine {
                list: list.clone(),
                range_independent: true,
            })
        };
        let outcome = self
            .nodes
            .sync(&mut self.world, (0, block), &specs(indices), &mut record)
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
