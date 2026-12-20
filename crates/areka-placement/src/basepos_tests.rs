//! シェル原点を留める左上の計算の檻（既定・宣言した基準位置・横の裏返し）。

use wintf::ecs::SizeI;

use super::{BaseposResolver, CanonDefaultBasepos, MirrorX, top_left_keeping_origin};
use crate::resolver::PointPx;

const AT: PointPx = PointPx { x: -1280, y: 553 };

fn origin<R: BaseposResolver>(r: &R, at: PointPx, size: SizeI, mirrored: bool) -> PointPx {
    let p = r.basepos(size);
    let x = if mirrored { size.width - p.x } else { p.x };
    PointPx {
        x: at.x + x,
        y: at.y + p.y,
    }
}

#[test]
fn the_default_base_point_stays_on_the_bottom_center_through_any_size() {
    let mut at = AT;
    let mut size = SizeI::new(382, 547);
    let start = origin(&CanonDefaultBasepos, at, size, false);
    for next in [(383, 548), (764, 1094), (765, 273), (1, 1), (382, 547)] {
        let next = SizeI::new(next.0, next.1);
        at = top_left_keeping_origin(&CanonDefaultBasepos, at, size, next, MirrorX::default());
        size = next;
        assert_eq!(
            origin(&CanonDefaultBasepos, at, size, false),
            start,
            "{size:?}"
        );
    }
    assert_eq!(at, AT);
}

struct Declared;

impl BaseposResolver for Declared {
    fn basepos(&self, size: SizeI) -> PointPx {
        PointPx {
            x: size.width / 4,
            y: size.height * 3 / 4,
        }
    }
}

#[test]
fn a_declared_base_point_stays_where_it_was() {
    let before = SizeI::new(400, 600);
    let after = SizeI::new(800, 1200);
    let at = top_left_keeping_origin(&Declared, AT, before, after, MirrorX::default());
    assert_eq!(
        at,
        PointPx {
            x: AT.x - 100,
            y: AT.y - 450
        }
    );
    assert_eq!(
        origin(&Declared, at, after, false),
        origin(&Declared, AT, before, false)
    );
}

#[test]
fn a_horizontal_flip_mirrors_the_base_point_inside_the_box() {
    let size = SizeI::new(400, 600);
    let flip = MirrorX {
        before: false,
        after: true,
    };
    let at = top_left_keeping_origin(&Declared, AT, size, size, flip);
    assert_eq!(
        at,
        PointPx {
            x: AT.x + 100 - 300,
            y: AT.y
        }
    );
    assert_eq!(
        origin(&Declared, at, size, true),
        origin(&Declared, AT, size, false)
    );

    let back = top_left_keeping_origin(
        &Declared,
        at,
        size,
        size,
        MirrorX {
            before: true,
            after: false,
        },
    );
    assert_eq!(back, AT);
}
