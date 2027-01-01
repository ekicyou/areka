//! 箱のリンクと、その下のキャラクターの当たり判定の檻。
//!
//! 箱の窓の全体を当たり判定にし、リンクの出入りをまたぐ当たり判定の 1 回の機会を、見張りの系だけを回して見る。

use areka_kanade::MouseEventKind;
use areka_runtime::frame::RuntimeWiring;
use bevy_ecs::hierarchy::ChildOf;

use super::*;

#[path = "link_hover_crossing_tests.rs"]
mod crossing;

thread_local! {
    /// この x から右が `Face`、左が `Head`。
    static FACE_FROM: Cell<i64> = const { Cell::new(i64::MAX) };
}

fn head_and_face(scope: u32, x: i64, y: i64) -> HitRegion {
    let region = if x < FACE_FROM.get() { "Head" } else { "Face" };
    HitRegion {
        scope,
        region: Some(region.into()),
        surface_point: (x, y),
    }
}

/// 当たり判定に重なる箱の選択肢。カーソルは絵の上（窓の子の entity）に居る。
struct Body {
    s: Scene,
    picture: Entity,
    on: (i32, i32),
    off: (i32, i32),
    /// 答えていない問い合わせ。
    replies: Vec<Reply>,
}

impl Body {
    fn new() -> Body {
        FACE_FROM.set(i64::MAX);
        let commands = one_link(SpanKind::Choice, "x", &[]);
        let mut s = Scene::with_tooltip(Where::ShellBox, commands);
        s.mouse().region_source = RegionSource::Mock(head_and_face);
        let (on, off, window) = (s.on(SpanKind::Choice), s.off(), s.window());
        let picture = s.world().spawn(ChildOf(window)).id();
        Body {
            s,
            picture,
            on,
            off,
            replies: Vec::new(),
        }
    }

    /// カーソルを `to` へ動かして 1 刻み回す。
    fn go(&mut self, to: (i32, i32), ms: u64) -> Vec<String> {
        self.s.point_in(self.picture, to);
        self.at(ms)
    }

    /// 時計を `ms` に合わせて 1 刻み回し、届いた知らせの名前を届いた順に返す。
    fn at(&mut self, ms: u64) -> Vec<String> {
        self.s.clock.set(ms);
        char_watch(self.s.world());
        let replies = &mut self.replies;
        self.s
            .rx
            .try_iter()
            .map(|msg| match msg {
                KanadeMsg::Mouse(m) => match m.kind {
                    MouseEventKind::Hover(edge) => {
                        format!("{edge:?} {}", m.region.unwrap_or_default())
                    }
                    kind => panic!("出入りと止まりのほかのマウスの知らせが届いた: {kind:?}"),
                },
                KanadeMsg::RaiseEvent { id, .. } => id,
                KanadeMsg::ReferencedResourceQuery(q) => {
                    replies.push(q.reply);
                    let ResourceId::Fixed(name) = q.id else {
                        panic!("決まった名前の問い合わせだけが届く");
                    };
                    name.to_owned()
                }
                _ => panic!("思わぬ知らせが届いた"),
            })
            .collect()
    }

    /// 止まったまま、どの刻みでも何も届かない。
    fn quiet(&mut self, ms: impl IntoIterator<Item = u64>) {
        for ms in ms {
            assert_eq!(self.at(ms), [""; 0], "{ms}");
        }
    }
}

const ENTERED_HEAD: [&str; 2] = ["EnterAll Head", "Enter Head"];
const RESTED_ON_LINK: [&str; 2] = ["OnChoiceHover", "balloon_tooltip"];
const RESTED_ON_HEAD: [&str; 2] = ["Rest Head", "tooltip"];

#[test]
fn over_a_box_link_the_region_sends_only_its_edges() {
    let mut b = Body::new();
    let on = b.on;
    FACE_FROM.set(on.0.into());
    assert_eq!(b.go(b.off, 0), ["EnterAll Face", "Enter Face"]);
    assert_eq!(b.go((on.0 - 1, on.1), 100), ["Leave Face", "Enter Head"]);
    b.quiet([499]);
    assert_eq!(b.at(500), RESTED_ON_LINK);
    b.quiet([900, 5_000]);

    assert_eq!(b.go(on, 6_000), ["Leave Head", "Enter Face"]);
    b.quiet([6_400, 9_000]);

    b.s.leave(b.picture);
    assert_eq!(b.at(10_000), ["Leave Face", "LeaveAll Face"]);
}

#[test]
fn entering_a_box_link_hides_the_region_tooltip_at_once_and_it_never_returns() {
    let mut b = Body::new();
    let wiring = b.s.world().first_seat_map::<RuntimeWiring>().unwrap();
    let tooltips = wiring.shell_tooltips();
    tooltips.set_by_name(0, "Head", "頭").unwrap();
    assert_eq!(b.go(b.off, 0), ENTERED_HEAD);
    assert_eq!(b.at(400), ["Rest Head"]);
    set_progress(TooltipProgress::Shown);
    b.quiet([500]);
    assert_eq!((shows().len(), hides().len()), (1, 0));

    let log = logged(|| assert_eq!(b.go(b.on, 600), [""; 0]));
    assert_eq!(log, ["DEBUG shell_tooltip_hidden -/- - - [LeftRegion]"]);
    assert_eq!(hides().len(), 1);
    b.quiet([999]);
    assert_eq!(b.at(1_000), RESTED_ON_LINK);

    assert_eq!(b.go(b.off, 2_000), [""; 0]);
    b.quiet([2_400, 9_000]);
    assert_eq!((shows().len(), hides().len()), (1, 1));
}

#[test]
fn an_answer_for_the_region_is_discarded_after_entering_a_box_link() {
    let mut b = Body::new();
    assert_eq!(b.go(b.off, 0), ENTERED_HEAD);
    assert_eq!(b.at(400), RESTED_ON_HEAD);
    let reply = b.replies.remove(0);
    reply.send(answered("頭")).unwrap();
    assert_eq!(b.go(b.on, 500), [""; 0]);
    assert_eq!(b.go(b.off, 600), [""; 0]);
    b.quiet([1_000, 9_000]);
    assert_eq!(shows(), []);
}

/// リンクの上の押下も、当たり判定の機会を使わない。
#[test]
fn an_unused_region_opportunity_survives_a_box_link_and_counts_from_leaving() {
    for pressed in [false, true] {
        let mut b = Body::new();
        assert_eq!(b.go(b.off, 0), ENTERED_HEAD);
        assert_eq!(b.go(b.on, 300), [""; 0], "{pressed}");
        if pressed {
            let world = b.s.world();
            world.get_mut::<PointerState>(b.picture).unwrap().left_down = true;
            b.s.mouse().buttons_held = || true;
            b.quiet([350]);
            b.s.mouse().buttons_held = || false;
            assert_eq!(b.go(b.on, 400), [""; 0]);
            b.quiet([700, 5_000]);
        } else {
            assert_eq!(b.at(700), RESTED_ON_LINK);
            b.quiet([5_000]);
        }

        assert_eq!(b.go(b.off, 6_000), [""; 0], "{pressed}");
        b.quiet([6_399]);
        assert_eq!(b.at(6_400), RESTED_ON_HEAD, "{pressed}");
        b.quiet([6_800, 9_000]);
    }
}

#[test]
fn a_box_link_vanishing_under_a_still_cursor_starts_the_region_count() {
    let mut b = Body::new();
    assert_eq!(b.go(b.off, 0), ENTERED_HEAD);
    assert_eq!(b.go(b.on, 100), [""; 0]);
    assert_eq!(b.at(500), RESTED_ON_LINK);
    b.quiet([4_000]);
    b.s.apply(vec![CueCommand::Clear]);
    b.quiet([5_000, 5_399]);
    assert_eq!(b.at(5_400), RESTED_ON_HEAD);
    b.quiet([9_000]);
}

/// 押したまま当たり判定へ出ると、その 1 回を使い切る。
#[test]
fn a_button_still_held_when_leaving_a_box_link_spends_the_region_opportunity() {
    let mut b = Body::new();
    assert_eq!(b.go(b.off, 0), ENTERED_HEAD);
    assert_eq!(b.go(b.on, 100), [""; 0]);
    let world = b.s.world();
    world.get_mut::<PointerState>(b.picture).unwrap().left_down = true;
    b.s.mouse().buttons_held = || true;
    b.quiet([200]);
    assert_eq!(b.go(b.off, 300), [""; 0]);
    b.s.mouse().buttons_held = || false;
    b.quiet([400, 800, 9_000]);
}
