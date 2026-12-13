//! 描画の木の足場（区画の持ち主の下の行の節を wintf の段で描き、記録の行と入れ物を読む）。

use dola::time::testing::at_ms;
use wintf::ecs::GraphicsCore;

use super::nodes::RecordedLine;
use super::test_support::{Rig, build, filled, geo_model, glyph_items};
use crate::actor::test_support::{damage_row, field, read_container, render_frame, set_frame_time};
use crate::region::TextRegion;
use crate::viewbox::{LineKey, LineSpec, PxRect};
use crate::writing::WritingMode;

const SIZE: (u32, u32) = (32, 24);
const FILL: PxRect = PxRect {
    left: 4,
    top: 6,
    right: 20,
    bottom: 14,
};
const RED_BGRA: [u8; 4] = [0, 0, 255, 255];

#[test]
fn one_line_node_is_logged_and_read_back_from_the_container() {
    let mut rig = Rig::new();
    let mut region = rig.region("rig-region", SIZE, 1.0);
    let mode = WritingMode::HorizontalTb;
    let text_region = TextRegion::resolve(&geo_model(Some(10)), SIZE, mode);
    let (canvas, _) = build(&glyph_items("あ"), &text_region, mode, 10.0);
    let line = LineSpec {
        index: 0,
        key: LineKey::new(0, &canvas.residents[0], 1.0),
        range: FILL,
    };
    let list = filled(rig.tree_world().resource::<GraphicsCore>(), FILL);
    let world = rig.tree_world();
    region
        .nodes
        .sync(world, (0, 0), &[line], &mut |_| {
            Ok(RecordedLine {
                list: list.clone(),
                content: FILL,
                range_independent: true,
            })
        })
        .expect("行の節の同期");

    set_frame_time(world, at_ms(50));
    let events = render_frame(world);
    let row = damage_row(world, &events, region.owner).expect("区画の持ち主の記録の行");
    assert_eq!(row.field_str("mode"), Some("full"), "{row:?}");
    assert_eq!(field(row, "surface_area"), (SIZE.0 * SIZE.1) as u64);

    let px = read_container(world, region.owner);
    assert_eq!(px.len(), (SIZE.0 * SIZE.1 * 4) as usize);
    for (i, p) in px.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = ((i as u32 % SIZE.0) as i32, (i as u32 / SIZE.0) as i32);
        let inside = (FILL.left..FILL.right).contains(&x) && (FILL.top..FILL.bottom).contains(&y);
        if inside {
            assert_eq!(*p, RED_BGRA, "({x}, {y}) は塗りの中");
        } else {
            assert_eq!(p[3], 0, "({x}, {y}) は塗りの外");
        }
    }

    set_frame_time(world, at_ms(100));
    let events = render_frame(world);
    assert!(
        damage_row(world, &events, region.owner).is_none(),
        "変化の無いフレームは区画の持ち主の行を出さない"
    );
}
