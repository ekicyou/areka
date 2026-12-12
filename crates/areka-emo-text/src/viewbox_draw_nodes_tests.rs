use std::cell::RefCell;
use wintf::com::shared::D2D1CommandList;

use crate::bindings::{D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1DeviceContext};
use bevy_ecs::change_detection::{ComponentTicks, Tick};
use bevy_ecs::prelude::*;
use wintf::ecs::{
    Arrangement, DrawRangeIndependent, GraphicsCore, HitTest, MixMode, Visual, VisualDrawContent,
};

use super::nodes::{LineNodes, RecordedLine, SyncOutcome};
use crate::TextLayerError;
use crate::canvas::{GlyphRunContent, RegionTransform, Resident, ResidentContent, TextEffects};
use crate::layout::PositionedGlyph;
use crate::look::StyleId;
use crate::viewbox::{LineKey, LineSpec, PxRect, block_axis_vector};
use crate::writing::WritingMode;

const LINE_PX: i32 = 20;

struct Fixture {
    _core: GraphicsCore,
    dc: ID2D1DeviceContext,
    world: World,
    scroll: Entity,
    nodes: LineNodes,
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

    /// 呼ばれた行の番号を数えながら、`independent` の宣言で記録する。
    fn sync(
        &mut self,
        offset: (i32, i32),
        lines: &[LineSpec],
        independent: impl Fn(usize) -> bool,
    ) -> (Result<SyncOutcome, TextLayerError>, Vec<usize>) {
        let called = RefCell::new(Vec::new());
        let list = self.list();
        let mut record = |index: usize| {
            called.borrow_mut().push(index);
            Ok(RecordedLine {
                list: list.clone(),
                content: lines.iter().find(|l| l.index == index).unwrap().range,
                range_independent: independent(index),
            })
        };
        let result = self.nodes.sync(&mut self.world, offset, lines, &mut record);
        (result, called.into_inner())
    }

    fn children(&self) -> Vec<Entity> {
        self.world
            .get::<Children>(self.scroll)
            .map(|c| c.iter().collect())
            .unwrap_or_default()
    }

    fn child_tops(&self) -> Vec<f32> {
        self.children()
            .iter()
            .map(|e| {
                self.world
                    .get::<VisualDrawContent>(*e)
                    .unwrap()
                    .local_aabb
                    .0
                    .top
            })
            .collect()
    }

    fn scroll_offset(&self) -> (f32, f32) {
        let o = self.world.get::<Arrangement>(self.scroll).unwrap().offset;
        (o.x, o.y)
    }

    /// `since` の後に送りの節か行の節のどれかの部品が書かれたか。
    fn written_since(&self, since: Tick, entities: &[Entity]) -> Vec<&'static str> {
        let now = self.world.read_change_tick();
        let mut written = Vec::new();
        for e in entities {
            let entity = self.world.entity(*e);
            let mut check = |name: &'static str, ticks: Option<ComponentTicks>| {
                if ticks.is_some_and(|t| t.is_changed(since, now)) {
                    written.push(name);
                }
            };
            check("Arrangement", entity.get_change_ticks::<Arrangement>());
            check(
                "VisualDrawContent",
                entity.get_change_ticks::<VisualDrawContent>(),
            );
            check(
                "DrawRangeIndependent",
                entity.get_change_ticks::<DrawRangeIndependent>(),
            );
            check("Children", entity.get_change_ticks::<Children>());
            check("ChildOf", entity.get_change_ticks::<ChildOf>());
        }
        written
    }

    fn mark(&mut self) -> Tick {
        let since = self.world.change_tick();
        self.world.increment_change_tick();
        since
    }
}

fn resident(text: &str, top: f32) -> Resident {
    let glyphs: Vec<PositionedGlyph> = text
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

fn spec(index: usize, text: &str) -> LineSpec {
    let top = index as i32 * LINE_PX;
    LineSpec {
        index,
        key: LineKey::new(index, &resident(text, top as f32), 1.0),
        range: PxRect {
            left: 0,
            top,
            right: 200,
            bottom: top + LINE_PX,
        },
    }
}

fn specs(indices: &[usize]) -> Vec<LineSpec> {
    indices.iter().map(|i| spec(*i, "あいう")).collect()
}

fn all(_: usize) -> bool {
    true
}

#[test]
fn second_sync_with_same_input_writes_nothing() {
    let mut f = Fixture::new();
    let lines = specs(&[0, 1, 2]);
    let (first, called) = f.sync((0, -5), &lines, all);
    assert_eq!(
        first.unwrap(),
        SyncOutcome {
            recorded: 3,
            spawned: 3,
            despawned: 0,
            moved: true
        }
    );
    assert_eq!(called, vec![0, 1, 2]);

    let since = f.mark();
    let (second, called) = f.sync((0, -5), &lines, all);
    assert_eq!(second.unwrap(), SyncOutcome::default());
    assert!(called.is_empty());
    let mut entities = f.children();
    entities.push(f.scroll);
    assert_eq!(f.written_since(since, &entities), Vec::<&str>::new());
}

#[test]
fn line_nodes_carry_nearest_content_at_zero_offset_without_hit() {
    let mut f = Fixture::new();
    let lines = specs(&[0, 1]);
    f.sync((0, 0), &lines, all).0.unwrap();
    assert_eq!(f.children().len(), 2);
    for (e, line) in f.children().iter().zip(&lines) {
        let content = f.world.get::<VisualDrawContent>(*e).unwrap();
        assert_eq!(
            content.interpolation_mode,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR
        );
        assert_eq!(content.mix_mode, MixMode::default());
        let r = content.local_aabb.0;
        assert_eq!(
            (r.left, r.top, r.right, r.bottom),
            (
                line.range.left as f32,
                line.range.top as f32,
                line.range.right as f32,
                line.range.bottom as f32
            )
        );
        let a = f.world.get::<Arrangement>(*e).unwrap();
        assert_eq!((a.offset.x, a.offset.y), (0.0, 0.0));
        assert_eq!(f.world.get::<HitTest>(*e), Some(&HitTest::none()));
        assert_eq!(
            f.world.get::<ChildOf>(*e).map(|c| c.parent()),
            Some(f.scroll)
        );
    }
}

/// 描く範囲は記録の答えのとおりで、行の範囲より広くなっても、次の記録で縮んでも付いていく。
#[test]
fn the_drawn_range_follows_every_record_not_the_line_range() {
    let mut f = Fixture::new();
    let drawn = |f: &Fixture| {
        let line = f.children()[0];
        let r = f.world.get::<VisualDrawContent>(line).unwrap().local_aabb.0;
        [r.left, r.top, r.right, r.bottom]
    };
    for (text, content) in [
        ("あ", (-7, -13, 210, 25)),
        ("い", (-3, -4, 200, 20)),
        ("う", (0, 0, 200, 20)),
    ] {
        let list = f.list();
        let (left, top, right, bottom) = content;
        f.nodes
            .sync(&mut f.world, (0, 0), &[spec(0, text)], &mut |_| {
                Ok(RecordedLine {
                    list: list.clone(),
                    content: PxRect {
                        left,
                        top,
                        right,
                        bottom,
                    },
                    range_independent: true,
                })
            })
            .unwrap();
        assert_eq!(drawn(&f), [left, top, right, bottom].map(|v| v as f32));
    }
}

#[test]
fn scroll_only_writes_only_the_scroll_offset() {
    for mode in [WritingMode::HorizontalTb, WritingMode::VerticalRl] {
        let mut f = Fixture::new();
        let lines = specs(&[0, 1, 2]);
        f.sync(block_axis_vector(mode, 0), &lines, all).0.unwrap();
        let line_nodes = f.children();

        let since = f.mark();
        let offset = block_axis_vector(mode, -13);
        let (outcome, called) = f.sync(offset, &lines, all);
        assert_eq!(
            outcome.unwrap(),
            SyncOutcome {
                moved: true,
                ..SyncOutcome::default()
            },
            "{mode:?}"
        );
        assert!(called.is_empty(), "{mode:?}");
        assert_eq!(
            f.written_since(since, &line_nodes),
            Vec::<&str>::new(),
            "{mode:?}"
        );
        assert_eq!(
            f.written_since(since, &[f.scroll]),
            vec!["Arrangement"],
            "{mode:?}"
        );
        let expected = match mode {
            WritingMode::HorizontalTb => (0.0, -13.0),
            _ => (-13.0, 0.0),
        };
        assert_eq!(f.scroll_offset(), expected, "{mode:?}");
        assert_eq!(f.children(), line_nodes, "{mode:?}");
    }
}

#[test]
fn appended_glyph_records_only_the_last_line() {
    let mut f = Fixture::new();
    let mut lines = specs(&[0, 1, 2]);
    f.sync((0, 0), &lines, all).0.unwrap();
    let before = f.children();

    lines[2] = spec(2, "あいうえ");
    let since = f.mark();
    let (outcome, called) = f.sync((0, 0), &lines, all);
    assert_eq!(
        outcome.unwrap(),
        SyncOutcome {
            recorded: 1,
            ..SyncOutcome::default()
        }
    );
    assert_eq!(called, vec![2]);
    assert_eq!(f.children(), before);
    assert_eq!(f.written_since(since, &before[..2]), Vec::<&str>::new());
    assert_eq!(
        f.written_since(since, &[before[2]]),
        vec!["VisualDrawContent"]
    );
}

#[test]
fn leaving_lines_despawn_and_entering_lines_insert_in_line_order() {
    let mut f = Fixture::new();
    f.sync((0, -40), &specs(&[2, 3, 4]), all).0.unwrap();
    let kept = f.children()[..2].to_vec();
    let leaving = f.children()[2];

    // 送りを戻して上から行 1 が入り、下の行 4 が外れる（縦書きなら右から入る行が残りの前に来る）。
    let (outcome, called) = f.sync((0, -20), &specs(&[1, 2, 3]), all);
    assert_eq!(
        outcome.unwrap(),
        SyncOutcome {
            recorded: 1,
            spawned: 1,
            despawned: 1,
            moved: true
        }
    );
    assert_eq!(called, vec![1]);
    assert!(f.world.get_entity(leaving).is_err());
    let children = f.children();
    assert_eq!(&children[1..], &kept[..]);
    assert_eq!(f.child_tops(), vec![20.0, 40.0, 60.0]);

    // 間の行と末尾の行も番号の順の位置に入る。
    f.sync((0, -20), &specs(&[1, 3]), all).0.unwrap();
    f.sync((0, -20), &specs(&[1, 2, 3, 5]), all).0.unwrap();
    assert_eq!(f.child_tops(), vec![20.0, 40.0, 60.0, 100.0]);
}

#[test]
fn record_failure_forgets_all_keys_and_returns_err() {
    let mut f = Fixture::new();
    let lines = specs(&[0, 1, 2]);
    f.sync((0, 0), &lines, all).0.unwrap();

    let mut changed = lines.clone();
    changed[0] = spec(0, "か");
    changed[1] = spec(1, "き");
    let since = f.mark();
    let mut called = Vec::new();
    let mut failing = |index: usize| -> Result<RecordedLine, TextLayerError> {
        called.push(index);
        Err(TextLayerError::Device {
            hresult: -1,
            context: "test",
        })
    };
    let result = f.nodes.sync(&mut f.world, (0, -7), &changed, &mut failing);
    assert!(result.is_err());
    assert_eq!(called, vec![0], "失敗の後の行を記録しない");
    let mut entities = f.children();
    entities.push(f.scroll);
    assert_eq!(
        f.written_since(since, &entities),
        Vec::<&str>::new(),
        "残りを書かない"
    );

    let (outcome, called) = f.sync((0, 0), &lines, all);
    assert_eq!(outcome.unwrap().recorded, 3);
    assert_eq!(called, vec![0, 1, 2], "鍵を全部忘れている");
}

#[test]
fn forget_rerecords_every_line_on_the_next_sync() {
    let mut f = Fixture::new();
    let lines = specs(&[0, 1]);
    f.sync((0, 0), &lines, all).0.unwrap();
    let before = f.children();
    f.nodes.forget();
    let (outcome, called) = f.sync((0, 0), &lines, all);
    assert_eq!(
        outcome.unwrap(),
        SyncOutcome {
            recorded: 2,
            ..SyncOutcome::default()
        }
    );
    assert_eq!(called, vec![0, 1]);
    assert_eq!(f.children(), before);
}

#[test]
fn range_independent_mark_follows_the_recorded_answer() {
    let mut f = Fixture::new();
    let mut lines = specs(&[0, 1]);
    f.sync((0, 0), &lines, |i| i == 0).0.unwrap();
    let nodes = f.children();
    let marked = |f: &Fixture| -> Vec<bool> {
        nodes
            .iter()
            .map(|e| f.world.get::<DrawRangeIndependent>(*e).is_some())
            .collect()
    };
    assert_eq!(marked(&f), vec![true, false]);

    lines[0] = spec(0, "か");
    lines[1] = spec(1, "き");
    f.sync((0, 0), &lines, |i| i == 1).0.unwrap();
    assert_eq!(marked(&f), vec![false, true]);

    // 鍵が同じ行は記録しないので、宣言の印も書き替えない。
    f.sync((0, 0), &lines, |_| false).0.unwrap();
    assert_eq!(marked(&f), vec![false, true]);
}
