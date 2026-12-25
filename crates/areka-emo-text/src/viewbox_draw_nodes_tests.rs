use std::cell::RefCell;
use std::sync::Weak;
use wintf::com::shared::D2D1CommandList;

use crate::bindings::{D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1DeviceContext};
use bevy_ecs::change_detection::{ComponentTicks, Tick};
use bevy_ecs::prelude::*;
use dola::time::testing::{at_ms, ms};
use wintf::ecs::{
    Arrangement, DrawRangeIndependent, GraphicsCore, HitTest, MixMode, Visual, VisualDrawContent,
};

use super::nodes::{LineNodes, LinePictures, RecordedLine, SyncOutcome};
use super::pictures::PictureHold;
use crate::TextLayerError;
use crate::actor::Margin;
use crate::canvas::{GlyphRunContent, RegionTransform, Resident, ResidentContent, TextEffects};
use crate::layout::PositionedGlyph;
use crate::look::StyleId;
use crate::scroll_fade::{PushPermit, PushStep, ScrollOutFrame};
use crate::viewbox::{LineFade, LineKey, LineSpec, PxRect, block_axis_vector};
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
        let mut record = |line: &LineSpec| {
            called.borrow_mut().push(line.index);
            Ok(RecordedLine {
                list: list.clone(),
                content: line.range,
                range_independent: independent(line.index),
                holds: Vec::new(),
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
fn an_equal_line_from_a_new_canvas_releases_the_glyphs_of_the_old_canvas() {
    let mut f = Fixture::new();
    let old = resident("あいう", 0.0);
    let ResidentContent::GlyphRun(run) = &old.content else {
        unreachable!("字の行")
    };
    let glyphs = std::sync::Arc::downgrade(&run.glyphs);
    let line = LineSpec {
        key: LineKey::new(0, &old, 1.0),
        ..spec(0, "あいう")
    };
    f.sync((0, 0), &[line], all).0.unwrap();
    drop(old);
    assert!(glyphs.upgrade().is_some(), "行の節の鍵が字の並びを持つ");

    let (second, called) = f.sync((0, 0), &specs(&[0]), all);
    assert_eq!(second.unwrap(), SyncOutcome::default());
    assert!(called.is_empty());
    assert!(glyphs.upgrade().is_none(), "前の面の字の並びは手放している");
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
                    holds: Vec::new(),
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
    let mut failing = |line: &LineSpec| -> Result<RecordedLine, TextLayerError> {
        called.push(line.index);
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

/// 2 行と半分の高さの文字の領域。
const REGION: (u32, u32) = (200, 50);

/// 送り 0 から -10 を経て -100 まで、1 回のコマで 2 段進む押し出しの入力。
fn two_steps() -> ScrollOutFrame {
    let step = |ordinal, committed| PushStep {
        ordinal,
        at: at_ms(0),
        committed,
    };
    ScrollOutFrame {
        frame_now: at_ms(0),
        mode: WritingMode::HorizontalTb,
        size: REGION,
        drop_all: false,
        push: Some(PushPermit {
            first_visible_line: 5,
            before: 0,
            steps: vec![step(10, -10), step(20, -100)],
            length: ms(300),
        }),
    }
}

/// 3 行を送り 0 で描いた、余白が `margin` の台と、描いたときの行。1 行目は薄れている字を持ち、3 行目は縁をまたぐ。
fn drawn_at_home(margin: Margin) -> (Fixture, Vec<LineSpec>) {
    let mut f = Fixture::new();
    f.nodes.set_margin(margin);
    let mut lines = specs(&[0, 1, 2]);
    lines[0].key.set_fade(LineFade::new(&[(1, 0.5)], &[]));
    lines[2].key.set_pull(Some((1, 2)));
    if margin != Margin::default() {
        for line in &mut lines {
            line.cut_to(REGION, (0, 0));
        }
    }
    f.sync((0, 0), &lines, all).0.unwrap();
    (f, lines)
}

const RIGHT_ONLY: Margin = Margin {
    left: 0,
    top: 0,
    right: 8,
    bottom: 0,
};

/// 1 回のコマの後の段で押し出された行は、台帳の位置で切り抜きが変わるときだけ、最後に描いた鍵のまま切り抜きだけを
/// 直して 1 度記録し直す。節は替わらない。余白の無い面では記録しない。
#[test]
fn lines_pushed_at_a_later_step_are_cut_again_once_where_they_stay() {
    for margin in [RIGHT_ONLY, Margin::default()] {
        let (mut f, lines) = drawn_at_home(margin);
        let nodes = f.children();
        let list = f.list();
        let mut asked = Vec::new();
        let mut record = |line: &LineSpec| {
            asked.push(line.clone());
            Ok(RecordedLine {
                list: list.clone(),
                content: line.settled_range(),
                range_independent: true,
                holds: Vec::new(),
            })
        };
        f.nodes.set_scroll_out(two_steps());
        let outcome = f
            .nodes
            .sync(&mut f.world, (0, -100), &[], &mut record)
            .unwrap();
        f.nodes.set_scroll_out(ScrollOutFrame {
            push: None,
            ..two_steps()
        });
        f.nodes
            .sync(&mut f.world, (0, -100), &[], &mut record)
            .unwrap();

        let want: Vec<LineSpec> = if margin == Margin::default() {
            Vec::new()
        } else {
            let mut first = lines[0].clone();
            first.key.set_clip(Some(PxRect {
                top: 10,
                ..first.range
            }));
            let mut last = lines[2].clone();
            last.key.set_clip(None);
            vec![first, last]
        };
        assert_eq!(asked, want, "{margin:?}");
        assert_eq!(outcome.recorded, want.len());
        assert_eq!(outcome.despawned, 0);
        assert_eq!(f.children(), nodes, "{margin:?}: 節は替わらない");
        for node in f.children() {
            assert!(f.world.get::<DrawRangeIndependent>(node).is_none());
        }
        let tops: Vec<f32> = f.child_tops();
        let first = if want.is_empty() { 0.0 } else { 10.0 };
        assert_eq!(tops, vec![first, 20.0, 40.0], "{margin:?}");
    }
}

/// 押し出された行の記録のし直しが失敗しても、節は台帳に残り、次の回に送りの位置へ置かれる。
#[test]
fn a_pushed_line_stays_in_the_ledger_when_its_recording_fails() {
    let (mut f, _) = drawn_at_home(RIGHT_ONLY);
    let nodes = f.children();
    f.nodes.set_scroll_out(two_steps());
    let result = f
        .nodes
        .sync(&mut f.world, (0, -100), &[], &mut |_: &LineSpec| {
            Err(TextLayerError::Device {
                hresult: -1,
                context: "test",
            })
        });
    assert!(result.is_err());
    assert_eq!(f.nodes.fade_ordinals().collect::<Vec<_>>(), vec![20]);
    assert_eq!(f.children(), nodes, "どの節も消えない");

    f.nodes.set_scroll_out(ScrollOutFrame {
        push: None,
        ..two_steps()
    });
    f.sync((0, -100), &[], all).0.unwrap();
    assert_eq!(f.children(), nodes[..1], "台帳の行だけが残る");
    let offset = f.world.get::<Arrangement>(nodes[0]).unwrap().offset;
    assert_eq!((offset.x, offset.y), (0.0, 90.0), "押し出しの直前の位置");
}

impl Fixture {
    /// 記録ごとに新しい札を 1 つ渡して同期する。答えは、記録した行の札の残りを見る口（記録の順）。
    fn sync_holding(
        &mut self,
        block: i32,
        lines: &[LineSpec],
        frame: Option<ScrollOutFrame>,
    ) -> Vec<Weak<()>> {
        if let Some(frame) = frame {
            self.nodes.set_scroll_out(frame);
        }
        let list = self.list();
        let mut left = Vec::new();
        let mut record = |line: &LineSpec| {
            let (hold, sample) = PictureHold::sample();
            left.push(sample);
            Ok(RecordedLine {
                list: list.clone(),
                content: line.range,
                range_independent: true,
                holds: vec![hold],
            })
        };
        self.nodes
            .sync(&mut self.world, (0, block), lines, &mut record)
            .unwrap();
        left
    }
}

/// どの札が残っているか。
fn held(holds: &[Weak<()>]) -> Vec<bool> {
    holds.iter().map(|hold| hold.strong_count() > 0).collect()
}

/// `now_ms` の、行 `0..first_visible_line` を 1 段で押し出す入力（0 なら押し出しの無い、時刻だけの入力）。
fn at(now_ms: i64, first_visible_line: usize) -> ScrollOutFrame {
    let committed = -(first_visible_line as i32) * LINE_PX;
    let push = PushPermit {
        first_visible_line,
        before: 0,
        steps: vec![PushStep {
            ordinal: 10,
            at: at_ms(now_ms),
            committed,
        }],
        length: ms(300),
    };
    ScrollOutFrame {
        frame_now: at_ms(now_ms),
        push: (first_visible_line > 0).then_some(push),
        ..two_steps()
    }
}

/// 部品が挿されるたびに見た、（描く範囲が新しいか, 前の札が残っているか）。
#[derive(Resource, Default)]
struct Inserted(Vec<(bool, bool)>);

#[test]
fn a_row_swaps_its_commands_and_holds_in_one_insert() {
    let mut f = Fixture::new();
    let mut line = spec(0, "あ");
    let first = f.sync_holding(0, std::slice::from_ref(&line), None);

    // 同じ鍵・失敗した記録・鍵を忘れただけの回は、前の列と一緒に札も残す。
    assert!(
        f.sync_holding(0, std::slice::from_ref(&line), None)
            .is_empty()
    );
    line.key = spec(0, "い").key;
    let failed = f.nodes.sync(
        &mut f.world,
        (0, 0),
        std::slice::from_ref(&line),
        &mut |_: &LineSpec| {
            Err(TextLayerError::Device {
                hresult: -1,
                context: "test",
            })
        },
    );
    assert!(failed.is_err());
    f.nodes.forget();
    assert_eq!(held(&first), [true]);

    f.world.init_resource::<Inserted>();
    let old = first[0].clone();
    f.world.add_observer(
        move |on: On<Insert<(VisualDrawContent, LinePictures)>>,
              rows: Query<&VisualDrawContent>,
              mut seen: ResMut<Inserted>| {
            let new = rows
                .get(on.entity)
                .is_ok_and(|content| content.local_aabb.0.right == 300.0);
            seen.0.push((new, old.strong_count() > 0));
        },
    );
    line.range.right = 300;
    let second = f.sync_holding(0, std::slice::from_ref(&line), None);
    assert_eq!(f.world.resource::<Inserted>().0, [(true, false)]);
    assert_eq!((held(&first), held(&second)), (vec![false], vec![true]));
}

#[test]
fn a_removed_row_drops_only_its_own_holds() {
    let mut f = Fixture::new();
    let holds = f.sync_holding(0, &specs(&[0, 1, 2]), None);
    f.sync_holding(0, &specs(&[0, 2]), None);
    assert_eq!(held(&holds), [true, false, true]);
    f.world.despawn(f.scroll);
    assert_eq!(held(&holds), [false; 3], "描き手の片付けは節ごと消す");
}

#[test]
fn a_fading_row_keeps_its_holds_until_it_is_released() {
    for (name, now, drop_all, lines) in [
        ("期限", 300, false, vec![1, 2]),
        ("戻り", 150, false, vec![0, 1, 2]),
        ("全部の放し", 150, true, vec![1, 2]),
    ] {
        let mut f = Fixture::new();
        let holds = f.sync_holding(0, &specs(&[0, 1]), None);
        f.sync_holding(-LINE_PX, &specs(&[1, 2]), Some(at(0, 1)));
        for before in [now / 2, now - 1] {
            f.sync_holding(-LINE_PX, &specs(&[1, 2]), Some(at(before, 0)));
            assert_eq!(held(&holds), [true, true], "{name}: {before} ms");
        }
        let frame = ScrollOutFrame {
            drop_all,
            ..at(now, 0)
        };
        let new = f.sync_holding(-LINE_PX, &specs(&lines), Some(frame));
        assert_eq!(held(&holds), [false, true], "{name}");
        assert_eq!(held(&new), vec![true; lines.len() - 2], "{name}");
    }
}

/// 台帳の位置で切り直した行は、切り直した列の札だけを期限まで持つ。
#[test]
fn a_pushed_row_that_is_cut_again_swaps_its_holds() {
    let (mut f, lines) = drawn_at_home(RIGHT_ONLY);
    f.nodes.forget();
    let home = f.sync_holding(0, &lines, None);
    let cut = f.sync_holding(-100, &[], Some(two_steps()));
    assert_eq!(
        held(&home),
        [false, true, false],
        "切り直したのは 1・3 行目"
    );
    f.sync_holding(-100, &[], Some(at(299, 0)));
    assert_eq!((held(&home)[1], held(&cut)), (true, vec![true, true]));
    f.sync_holding(-100, &[], Some(at(300, 0)));
    assert_eq!((held(&home)[1], held(&cut)), (false, vec![false, false]));
}
