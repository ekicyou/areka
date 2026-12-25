//! 余白を受ける口と答える口、表示のたびの当て直し、減らした記録の検証（窓は出さない・GPU）。

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use areka_emo_compose::BindSet;
use areka_parsers::shell::Surface;
use bevy_ecs::change_detection::Tick;
use bevy_ecs::prelude::{DetectChanges, DetectChangesMut, On};
use log_capture_kit::{CapturedEvent, capture};
use tracing::Level;
use wintf::ecs::{DPI, GraphicsCore, SurfaceInsets};

use super::super::test_support::{
    bake_world, elem, hide_ok, make_world_with_gpu, mount_entities, set_window_dpi, shell_of,
    show_ok, solid, spawn_window_with_dpi, surface,
};
use super::super::{AtlasTable, EmoWorld, PresentCommand, ShownPictureChanged};
use super::*;

const T: TargetId = TargetId(0);
const OTHER: TargetId = TargetId(1);
/// 8×6 の面。
const SMALL: u32 = 1000;
/// 40×20 の面。
const LARGE: u32 = 2000;
/// 3000×1 の面。
const LONG: u32 = 3000;
/// 外形が 0×0 の面。
const EMPTY: u32 = 7000;
const ZERO: OverflowMargin = OverflowMargin {
    left: 0,
    top: 0,
    right: 0,
    bottom: 0,
};
const UNEVEN: OverflowMargin = margin(1, 2, 3, 4);

const fn margin(left: u32, top: u32, right: u32, bottom: u32) -> OverflowMargin {
    OverflowMargin {
        left,
        top,
        right,
        bottom,
    }
}

fn px(left: i32, top: i32, right: i32, bottom: i32) -> InsetsPx {
    InsetsPx {
        left,
        top,
        right,
        bottom,
    }
}

fn assets() -> (EmoWorld, AtlasTable) {
    let face = |id: u32, name: &str| -> Surface { surface(id, vec![elem(name, 0, 0)]) };
    bake_world(
        shell_of(vec![
            face(SMALL, "s.png"),
            face(LARGE, "l.png"),
            face(LONG, "long.png"),
            surface(EMPTY, Vec::new()),
        ]),
        vec![
            ("s.png", 8, 6, solid(8, 6, [10, 20, 30])),
            ("l.png", 40, 20, solid(40, 20, [30, 20, 10])),
            ("long.png", 3000, 1, solid(3000, 1, [1, 2, 3])),
        ],
    )
}

struct Stage {
    world: World,
    presenter: EmoPresenter,
    window: Entity,
}

impl Stage {
    fn new() -> Self {
        let mut stage = Self {
            world: make_world_with_gpu(),
            presenter: EmoPresenter::new(),
            window: Entity::PLACEHOLDER,
        };
        stage.window = stage.attach(T, "Ghost-Char-Window-0");
        stage
    }

    fn shown(face: u32) -> Self {
        let mut stage = Self::new();
        stage.show(face);
        stage
    }

    fn attach(&mut self, target: TargetId, name: &'static str) -> Entity {
        let window = spawn_window_with_dpi(&mut self.world, 96);
        self.world.entity_mut(window).insert(Name::new(name));
        let (emo_world, atlas) = assets();
        self.presenter
            .attach_target(target, window, emo_world, atlas, 96);
        window
    }

    fn show(&mut self, face: u32) {
        show_ok(&mut self.presenter, &mut self.world, T, face);
    }

    fn hide(&mut self) {
        hide_ok(&mut self.presenter, &mut self.world, T);
    }

    fn give(&mut self, m: OverflowMargin) -> OverflowMargin {
        let used = self
            .presenter
            .set_target_overflow(&mut self.world, T, m)
            .unwrap();
        assert_eq!(self.used(), Some(used), "戻り値と照会");
        used
    }

    fn used(&self) -> Option<OverflowMargin> {
        self.presenter.target_overflow(T)
    }

    fn surface(&self) -> Entity {
        mount_entities(&self.presenter, T).0
    }

    /// 窓と描画面に書いてある幅（部品が無ければ `None`）。
    fn written(&self) -> [Option<InsetsPx>; 2] {
        [
            self.world.get::<WindowInsets>(self.window).map(|i| i.0),
            self.world.get::<SurfaceInsets>(self.surface()).map(|i| i.0),
        ]
    }

    /// 2 つの部品を書いた時刻。
    fn ticks(&self) -> [Tick; 2] {
        let window = self.world.entity(self.window);
        let surface = self.world.entity(self.surface());
        [
            window.get_ref::<WindowInsets>().unwrap().last_changed(),
            surface.get_ref::<SurfaceInsets>().unwrap().last_changed(),
        ]
    }

    fn replace(&mut self, show: Option<u32>) {
        let (emo_world, atlas) = assets();
        self.presenter.apply(
            &mut self.world,
            PresentCommand::ReplaceTarget {
                target: T,
                emo_world: Box::new(emo_world),
                atlas,
                author_dpi: 96,
                show: show.map(|face| (face, BindSet::default())),
                reply: None,
            },
        );
    }
}

fn warns(events: &[CapturedEvent]) -> Vec<&CapturedEvent> {
    events
        .iter()
        .filter(|e| e.level == Level::WARN && e.message().contains("余白"))
        .collect()
}

#[test]
fn an_unattached_target_is_an_error_and_has_no_answer() {
    let mut world = World::new();
    let mut presenter = EmoPresenter::new();
    let (got, events) = capture(|| presenter.set_target_overflow(&mut world, T, UNEVEN));
    assert!(matches!(got, Err(PresentError::TargetNotAttached(T))));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, Level::ERROR);
    assert_eq!(presenter.target_overflow(T), None);
}

#[test]
fn a_target_given_no_margin_or_zero_gets_no_component() {
    let mut stage = Stage::shown(SMALL);
    let other = stage.attach(OTHER, "Ghost-Char-Window-1");
    show_ok(&mut stage.presenter, &mut stage.world, OTHER, SMALL);
    let other_surface = mount_entities(&stage.presenter, OTHER).0;
    assert_eq!(stage.used(), Some(ZERO));
    assert_eq!(stage.give(ZERO), ZERO);
    assert_eq!(stage.written(), [None, None]);

    stage.give(UNEVEN);
    stage.show(LARGE);
    stage.replace(Some(SMALL));

    assert!(stage.world.get::<WindowInsets>(other).is_none());
    assert!(stage.world.get::<SurfaceInsets>(other_surface).is_none());
    assert_eq!(stage.presenter.target_overflow(OTHER), Some(ZERO));
}

#[test]
fn a_margin_given_before_the_first_show_is_applied_by_that_show() {
    let mut stage = Stage::new();
    set_window_dpi(&mut stage.world, stage.window, 192);
    assert_eq!(stage.give(UNEVEN), ZERO);
    assert!(stage.world.get::<WindowInsets>(stage.window).is_none());

    stage.show(SMALL);

    assert_eq!(stage.used(), Some(UNEVEN));
    assert_eq!(stage.written(), [Some(px(2, 4, 6, 8)); 2]);
}

#[test]
fn a_margin_is_kept_until_the_next_value_and_zero_is_written_back() {
    let mut stage = Stage::shown(SMALL);
    let wide = [Some(px(1, 2, 3, 4)); 2];
    assert_eq!(stage.give(UNEVEN), UNEVEN);
    assert_eq!(stage.written(), wide);
    for face in [LARGE, EMPTY, SMALL] {
        stage.show(face);
        assert_eq!((stage.used(), stage.written()), (Some(UNEVEN), wide));
    }
    stage.hide();
    assert_eq!((stage.used(), stage.written()), (Some(UNEVEN), wide));
    stage.show(SMALL);
    assert_eq!((stage.used(), stage.written()), (Some(UNEVEN), wide));

    assert_eq!(stage.give(ZERO), ZERO);
    assert_eq!(stage.written(), [Some(InsetsPx::default()); 2]);
}

#[test]
fn a_hidden_target_takes_a_margin_at_the_last_drawn_scale_and_refits_on_the_next_show() {
    let mut stage = Stage::shown(SMALL);
    stage.hide();
    set_window_dpi(&mut stage.world, stage.window, 192);
    let resized = stage.presenter.resize_hidden(&stage.world, T);
    assert_eq!(resized, Some((16, 12)));

    assert_eq!(stage.give(UNEVEN), UNEVEN);
    assert_eq!(stage.written(), [Some(px(1, 2, 3, 4)); 2]);

    stage.show(SMALL);
    assert_eq!(stage.written(), [Some(px(2, 4, 6, 8)); 2]);
}

#[test]
fn the_limit_is_taken_from_the_given_value_whenever_the_outline_changes() {
    let mut stage = Stage::shown(SMALL);
    let given = margin(30, 1, 50, 0);
    assert_eq!(stage.give(given), margin(8, 1, 8, 0));
    stage.show(LARGE);
    assert_eq!(stage.used(), Some(margin(30, 1, 40, 0)));
    assert_eq!(stage.written(), [Some(px(30, 1, 40, 0)); 2]);
    stage.show(SMALL);
    assert_eq!(stage.used(), Some(margin(8, 1, 8, 0)));
    assert_eq!(stage.written(), [Some(px(8, 1, 8, 0)); 2]);
}

#[test]
fn the_limit_is_taken_again_when_the_scale_changes() {
    let given = margin(3000, 0, 0, 0);
    // 3000 × 4 = 12000。残りの 4384 は原寸で 1096。
    let reduced = margin(1096, 0, 0, 0);
    let mut stage = Stage::shown(LONG);
    assert_eq!(stage.give(given), given);

    set_window_dpi(&mut stage.world, stage.window, 384);
    let (_, events) = capture(|| stage.presenter.refresh_scale(&mut stage.world, T));
    assert_eq!(stage.used(), Some(reduced));
    assert_eq!(stage.written(), [Some(px(4384, 0, 0, 0)); 2]);
    let warns = warns(&events);
    assert_eq!(warns.len(), 1, "表示の中で初めて減ったときも残す");
    assert_eq!(
        warns[0].field("requested"),
        Some(format!("{given:?}").as_str())
    );
    assert_eq!(
        warns[0].field("used"),
        Some(format!("{reduced:?}").as_str())
    );

    // 見えていない間は前の値を答え、次の表示で当て直す。
    stage.hide();
    set_window_dpi(&mut stage.world, stage.window, 96);
    stage.presenter.resize_hidden(&stage.world, T);
    assert_eq!(stage.used(), Some(reduced));
    stage.show(LONG);
    assert_eq!(stage.used(), Some(given));
}

#[test]
fn a_replacement_starts_from_zero() {
    for show in [Some(SMALL), None] {
        let mut stage = Stage::shown(SMALL);
        stage.give(UNEVEN);

        stage.replace(show);

        let window = |stage: &Stage| stage.world.get::<WindowInsets>(stage.window).unwrap().0;
        assert_eq!(stage.used(), Some(ZERO), "{show:?}");
        assert_eq!(window(&stage), InsetsPx::default(), "{show:?}");
        if show.is_none() {
            assert_eq!(stage.give(UNEVEN), ZERO, "差し替えの後はまだ表示していない");
            assert_eq!(window(&stage), InsetsPx::default());
            stage.show(SMALL);
            assert_eq!(stage.written(), [Some(px(1, 2, 3, 4)); 2]);
        } else {
            assert_eq!(stage.written(), [Some(InsetsPx::default()), None]);
        }
    }
}

#[test]
fn a_detached_window_goes_back_to_the_outline() {
    let mut stage = Stage::shown(SMALL);
    stage.give(UNEVEN);
    stage.presenter.detach_target(&mut stage.world, T).unwrap();
    assert_eq!(stage.used(), None);
    assert_eq!(
        stage.world.get::<WindowInsets>(stage.window),
        Some(&WindowInsets::default())
    );
}

#[test]
fn the_same_margin_marks_nothing_and_logs_nothing() {
    let mut stage = Stage::shown(SMALL);
    let given = margin(100, 2, 3, 4);
    let used = stage.give(given);
    stage
        .presenter
        .refresh_after_device_change(&mut stage.world);
    let before = stage.ticks();

    stage.world.increment_change_tick();
    let (again, events) = capture(|| stage.give(given));
    assert_eq!((again, events.len()), (used, 0), "{events:?}");
    assert_eq!(stage.ticks(), before);

    // 同じ外形と倍率の表示と、装置の作り直しの後の出し直しでも書かない。
    stage.show(SMALL);
    stage.world.resource_mut::<GraphicsCore>().set_changed();
    stage
        .presenter
        .refresh_after_device_change(&mut stage.world);
    assert_eq!((stage.used(), stage.ticks()), (Some(used), before));

    stage.give(margin(5, 2, 3, 4));
    assert_ne!(stage.ticks(), before, "較正: 違う値では印が立つ");
}

#[test]
fn a_reduction_is_recorded_once_per_value_up_to_sixteen_values() {
    let mut stage = Stage::shown(SMALL);
    let stop = "以後は記録しない";
    let (_, events) = capture(|| {
        for _ in 0..2 {
            for left in 101..=116 {
                stage.give(margin(left, 0, 0, 0));
                stage.show(SMALL);
            }
            stage.replace(Some(SMALL));
        }
    });
    let first = warns(&events);
    assert_eq!(first.len(), 16);
    for (event, left) in first.iter().zip(101..) {
        assert!(!event.message().contains(stop));
        for (name, value) in [
            ("target_id", format!("{T:?}")),
            ("window", format!("{:?}", "Ghost-Char-Window-0")),
            ("requested", format!("{:?}", margin(left, 0, 0, 0))),
            ("used", format!("{:?}", margin(8, 0, 0, 0))),
        ] {
            assert_eq!(event.field(name), Some(value.as_str()));
        }
    }

    let (_, events) = capture(|| {
        for left in [117, 118, 117, 101, 119] {
            stage.give(margin(left, 0, 0, 0));
        }
    });
    let after = warns(&events);
    assert_eq!(after.len(), 1, "{after:?}");
    assert!(after[0].message().contains(stop));
}

#[test]
fn a_margin_changes_no_answer_about_the_drawn_size() {
    let mut stage = Stage::shown(SMALL);
    let sizes = |stage: &mut Stage| {
        (
            stage.presenter.drawn_extent(&stage.world, T),
            stage.presenter.target_physical_size(T),
            stage.presenter.text_slot_view(T).map(|v| v.surface_size()),
            stage.presenter.take_pending_resize(T),
        )
    };
    assert_eq!(stage.presenter.take_pending_resize(T), Some((8, 6)));
    let plain = sizes(&mut stage);
    assert_eq!(plain.0, Some((8, 6)));

    let notices = Arc::new(AtomicUsize::new(0));
    let count = notices.clone();
    stage.world.add_observer(move |_: On<ShownPictureChanged>| {
        count.fetch_add(1, Ordering::Relaxed);
    });
    stage.give(UNEVEN);
    assert_eq!(sizes(&mut stage), plain);
    assert_eq!(notices.load(Ordering::Relaxed), 0, "余白だけの変化");

    // 倍率の変化で届く大きさも外形の分だけ。
    let window = stage.window;
    stage
        .world
        .entity_mut(window)
        .insert(DPI::from_dpi(192, 192));
    let answer = stage.presenter.drawn_extent(&stage.world, T);
    assert_eq!(answer, Some((16, 12)));
    assert_eq!(stage.presenter.refresh_scale(&mut stage.world, T), answer);
}

/// 窓の端を文字の倍率で戻した所まで。裏返した絵では、絵の左と上の余白が画面の右と下に来る。
#[test]
fn the_text_view_tells_how_far_the_window_shows_past_the_right_and_bottom() {
    let given = margin(10, 20, 3, 4);
    // (dpi, 横と縦の百分率, 外形 40×20 の先に見せる幅)
    for (dpi, tag, beyond) in [
        (96, (100.0, 100.0), (3, 4)),
        (192, (100.0, 100.0), (3, 4)),
        (96, (-100.0, 100.0), (10, 4)),
        (96, (-150.0, -150.0), (10, 20)),
        // 右 3×1.1 と下 4×1.1 は 3 と 4 画素。窓の端 (47, 26) は 42.7 と 23.6 なので切り上げる。
        (96, (110.0, 110.0), (3, 4)),
        // 文字は小さい方の 100% で並ぶ。窓の右端は 80＋6。
        (96, (200.0, 100.0), (46, 4)),
    ] {
        let mut stage = Stage::shown(LARGE);
        stage
            .presenter
            .set_target_tag_scale(T, TagScale::from_percent(tag.0, tag.1).unwrap());
        set_window_dpi(&mut stage.world, stage.window, dpi);
        stage.show(LARGE);
        let read = |stage: &Stage| {
            let view = stage.presenter.text_slot_view(T).unwrap();
            view.revealed_beyond()
        };
        assert_eq!(read(&stage), (0, 0), "余白 0・{dpi}・{tag:?}");
        stage.give(given);
        assert_eq!(read(&stage), beyond, "{dpi}・{tag:?}");
        stage.give(ZERO);
        assert_eq!(read(&stage), (0, 0), "0 に戻す・{dpi}・{tag:?}");
    }
}
