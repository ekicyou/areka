//! 押し出された行の薄れの台帳のテスト

use bevy_ecs::change_detection::Tick;
use bevy_ecs::prelude::*;
use dola::time::testing::{at_ms, ms};
use log_capture_kit::capture;
use wintf::ecs::{Arrangement, DrawRangeIndependent, Offset, Visual};

use super::scroll_fade::{FadingLine, ScrollFades};

const LENGTH_MS: u32 = 300;

/// 送りの節と、その子の行の節（番号 0..n の昇順・どれも描く範囲に依らない宣言つき）を持つ World。
struct Fixture {
    world: World,
    scroll: Entity,
    lines: Vec<Entity>,
    fades: ScrollFades,
}

impl Fixture {
    fn new(count: usize) -> Fixture {
        let mut world = World::new();
        let scroll = world
            .spawn((Visual::default(), Arrangement::default()))
            .id();
        let lines = (0..count)
            .map(|i| {
                let entity = world
                    .spawn((
                        Visual::default(),
                        Arrangement::default(),
                        DrawRangeIndependent,
                    ))
                    .id();
                world.entity_mut(scroll).insert_child(i, entity);
                entity
            })
            .collect();
        Fixture {
            world,
            scroll,
            lines,
            fades: ScrollFades::default(),
        }
    }

    fn adopt(&mut self, index: usize, pushed_at_ms: i64, before: (i32, i32)) {
        let line = FadingLine::new(
            self.lines[index],
            index,
            index * 10,
            at_ms(pushed_at_ms),
            ms(LENGTH_MS),
            before,
        );
        self.fades.adopt(&mut self.world, self.scroll, line);
    }

    fn children(&self) -> Vec<Entity> {
        self.world
            .get::<Children>(self.scroll)
            .map(|c| c.iter().collect())
            .unwrap_or_default()
    }

    fn alive(&self) -> Vec<bool> {
        self.lines
            .iter()
            .map(|e| self.world.get_entity(*e).is_ok())
            .collect()
    }

    fn mark(&mut self) -> Tick {
        let since = self.world.change_tick();
        self.world.increment_change_tick();
        since
    }

    fn visual_written_since(&self, since: Tick, entity: Entity) -> bool {
        let now = self.world.read_change_tick();
        self.world
            .entity(entity)
            .get_change_ticks::<Visual>()
            .is_some_and(|t| t.is_changed(since, now))
    }
}

#[test]
fn adopted_nodes_line_up_at_the_front_in_push_order() {
    let mut f = Fixture::new(4);
    let [l0, l1, l2, l3] = [f.lines[0], f.lines[1], f.lines[2], f.lines[3]];
    f.adopt(1, 1000, (0, 0));
    f.adopt(3, 1100, (0, -20));
    let expected = vec![l1, l3, l0, l2];
    assert_eq!(f.children(), expected);
    assert_eq!(f.fades.len(), 2);
    assert_eq!(f.fades.ordinals().collect::<Vec<_>>(), vec![10, 30]);
    for e in [l1, l3] {
        assert!(!f.world.entity(e).contains::<DrawRangeIndependent>());
    }
    for e in [l0, l2] {
        assert!(f.world.entity(e).contains::<DrawRangeIndependent>());
    }

    // 較正: 新しい押し出しを先頭へ挿す形なら並びが逆になる。
    let mut newest_first = Fixture::new(4);
    for index in [1, 3] {
        let e = newest_first.lines[index];
        newest_first
            .world
            .entity_mut(newest_first.scroll)
            .insert_child(0, e);
    }
    let lines = &newest_first.lines;
    assert_eq!(
        newest_first.children(),
        vec![lines[3], lines[1], lines[0], lines[2]]
    );
    assert_ne!(
        newest_first.children().iter().position(|e| *e == lines[1]),
        expected.iter().position(|e| *e == l1)
    );
}

#[test]
fn place_keeps_the_world_position_and_writes_the_opacity() {
    let mut f = Fixture::new(3);
    let l0 = f.lines[0];
    f.adopt(0, 1000, (0, -20));
    let current = (0, -40);
    f.world.get_mut::<Arrangement>(f.scroll).unwrap().offset = Offset { x: 0.0, y: -40.0 };
    f.fades.place(&mut f.world, current, at_ms(1150));

    let own = f.world.get::<Arrangement>(l0).unwrap().offset;
    let scroll = f.world.get::<Arrangement>(f.scroll).unwrap().offset;
    assert_eq!((own.x, own.y), (0.0, 20.0));
    assert_eq!((scroll.x + own.x, scroll.y + own.y), (0.0, -20.0));
    assert_eq!(f.world.get::<Visual>(l0).unwrap().opacity, 0.5);

    // 較正: 位置を書き直さない形なら世界の位置は今の送りの位置に付いて動く。
    assert_ne!((scroll.x, scroll.y), (0.0, -20.0));

    // 送りがさらに進むと書き直す。
    f.fades.place(&mut f.world, (0, -60), at_ms(1150));
    let own = f.world.get::<Arrangement>(l0).unwrap().offset;
    assert_eq!((own.x, own.y), (0.0, 40.0));
}

#[test]
fn place_does_not_rewrite_an_unchanged_opacity() {
    let mut f = Fixture::new(2);
    let l0 = f.lines[0];
    f.adopt(0, 1000, (0, 0));
    f.fades.place(&mut f.world, (0, 0), at_ms(1150));

    let since = f.mark();
    f.fades.place(&mut f.world, (0, 0), at_ms(1150));
    assert!(!f.visual_written_since(since, l0));
    let arrangement_written = f
        .world
        .entity(l0)
        .get_change_ticks::<Arrangement>()
        .is_some_and(|t| t.is_changed(since, f.world.read_change_tick()));
    assert!(!arrangement_written);

    // 較正: 同じ値でも書く形なら変化の印が立つ。
    let since = f.mark();
    f.world.get_mut::<Visual>(l0).unwrap().opacity = 0.5;
    assert!(f.visual_written_since(since, l0));

    let since = f.mark();
    f.fades.place(&mut f.world, (0, 0), at_ms(1225));
    assert!(f.visual_written_since(since, l0));
    assert_eq!(f.world.get::<Visual>(l0).unwrap().opacity, 0.25);
}

#[test]
fn expire_removes_a_line_exactly_at_its_length() {
    let mut f = Fixture::new(3);
    f.adopt(0, 1000, (0, 0));
    f.adopt(1, 1100, (0, 0));

    assert_eq!(f.fades.expire(&mut f.world, at_ms(1299)), 0);
    assert_eq!(f.alive(), vec![true, true, true]);

    let end = 1000 + i64::from(LENGTH_MS);
    assert_eq!(f.fades.expire(&mut f.world, at_ms(end)), 1);
    assert_eq!(f.alive(), vec![false, true, true]);
    assert_eq!(f.fades.len(), 1);

    // 較正: 期限を `>` で判定する形なら長さちょうどのフレームで残る。
    let elapsed = (at_ms(end) - at_ms(1000)).as_ticks();
    let strictly_after = elapsed > ms(LENGTH_MS).as_ticks();
    assert!(!strictly_after);

    assert_eq!(
        f.fades
            .expire(&mut f.world, at_ms(1100 + i64::from(LENGTH_MS))),
        1
    );
    assert!(f.fades.is_empty());
    assert_eq!(f.fades.capacity(), 0);
    assert_eq!(f.children(), vec![f.lines[2]]);
}

#[test]
fn retime_follows_the_ordinal_and_drops_lines_without_a_time() {
    let mut f = Fixture::new(3);
    f.adopt(0, 1000, (0, 0));
    f.adopt(1, 1000, (0, 0));
    // 序数 0 は 1200 へ置き直り、序数 10 は時刻の列に無い。
    f.fades
        .retime(|ordinal| (ordinal == 0).then(|| at_ms(1200)));
    assert_eq!(f.fades.expire(&mut f.world, at_ms(1300)), 1);
    assert_eq!(f.alive(), vec![true, false, true]);
    assert_eq!(f.fades.expire(&mut f.world, at_ms(1499)), 0);
    assert_eq!(f.fades.expire(&mut f.world, at_ms(1500)), 1);
    assert!(f.fades.is_empty());
}

#[test]
fn drop_all_despawns_every_line_and_releases_the_capacity() {
    let mut f = Fixture::new(4);
    f.adopt(0, 1000, (0, 0));
    f.adopt(1, 1000, (0, 0));
    f.adopt(2, 1100, (0, 0));
    assert!(f.fades.capacity() > 0);
    assert_eq!(f.fades.drop_all(&mut f.world), 3);
    assert_eq!(f.alive(), vec![false, false, false, true]);
    assert!(f.fades.is_empty());
    assert_eq!(f.fades.capacity(), 0);
    assert_eq!(f.children(), vec![f.lines[3]]);
}

#[test]
fn release_returned_despawns_only_the_lines_drawn_again() {
    let mut f = Fixture::new(4);
    f.adopt(0, 1000, (0, 0));
    f.adopt(1, 1000, (0, 0));
    assert_eq!(f.fades.release_returned(&mut f.world, &[1, 2, 3]), 1);
    assert_eq!(f.alive(), vec![true, false, true, true]);
    assert_eq!(f.fades.ordinals().collect::<Vec<_>>(), vec![0]);
    assert_eq!(f.fades.release_returned(&mut f.world, &[2, 3]), 0);
    assert_eq!(f.fades.len(), 1);
}

#[test]
fn a_missing_node_is_dropped_with_one_warning() {
    let mut f = Fixture::new(3);
    f.adopt(0, 1000, (0, 0));
    f.adopt(1, 1000, (0, 0));
    let gone = f.lines[0];
    f.world.despawn(gone);

    let (_, events) = capture(|| f.fades.place(&mut f.world, (0, 0), at_ms(1100)));
    let warns = events
        .iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .count();
    assert_eq!(warns, 1, "{events:?}");
    assert_eq!(f.fades.ordinals().collect::<Vec<_>>(), vec![10]);

    f.world.despawn(f.lines[1]);
    let (count, events) = capture(|| f.fades.drop_all(&mut f.world));
    assert_eq!(count, 0);
    assert_eq!(
        events
            .iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .count(),
        1
    );
    assert!(f.fades.is_empty());
    assert_eq!(f.fades.capacity(), 0);

    let (_, events) = capture(|| {
        let line = FadingLine::new(gone, 0, 0, at_ms(1000), ms(LENGTH_MS), (0, 0));
        f.fades.adopt(&mut f.world, f.scroll, line);
    });
    assert_eq!(events.len(), 1, "{events:?}");
    assert!(f.fades.is_empty());
}
