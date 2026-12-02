//! 焼きが「動く GIF を 1 枚目だけで焼いた絵」の事実を索引表に残すことの檻。

use crate::decode::{AnimationInfo, DecodedImage, MemoryDecoder};
use crate::limits::AnimationLimits;
use crate::pack::PackConfig;
use crate::table::SetId;
use crate::test_support::{elem, image, opaque_2x2, register, set, surface};
use crate::{BakeResult, bake_with_limits};
use std::path::Path;

const BASE: &str = "shell/master";

fn opaque() -> DecodedImage {
    image(2, 2, true, &[[10, 20, 30, 255]; 4])
}

/// anim.gif（動く GIF）・still.png（1 枚）・shrunk.apng（3 コマで上限の 2 コマを越える）を焼く。
fn bake_three() -> BakeResult {
    let base = Path::new(BASE);
    let mut dec = MemoryDecoder::new();
    register(&mut dec, base, "anim.gif", opaque_2x2());
    dec.insert_animated_gif(base.join("anim.gif"));
    register(&mut dec, base, "still.png", opaque_2x2());
    let apng = base.join("shrunk.apng");
    let info = AnimationInfo {
        width: 2,
        height: 2,
        frame_count: 3,
    };
    dec.insert_animated_unmultiplied(&apng, Ok(opaque()), Err("not read".into()));
    dec.insert_animated(&apng, info, Ok(opaque()), Err("not read".into()));

    let shell = vec![surface(
        0,
        vec![
            elem(0, "anim.gif"),
            elem(1, "still.png"),
            elem(2, "shrunk.apng"),
        ],
    )];
    let limits = AnimationLimits {
        max_frames: 2,
        ..AnimationLimits::default()
    };
    let result = bake_with_limits(&[set(&shell, base)], &dec, PackConfig::default(), limits);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    result
}

#[test]
fn only_the_animated_gif_carries_the_fact() {
    let table = bake_three().table;
    let id = |rel| table.resolve(SetId(0), rel).expect(rel);

    assert!(table.is_animated_gif(id("anim.gif")));
    assert!(!table.is_animated_gif(id("still.png")));
    let shrunk = id("shrunk.apng");
    assert!(table.animation(shrunk).is_none(), "shrunk to one picture");
    assert!(!table.is_animated_gif(shrunk));
}

#[test]
fn baking_twice_gives_the_same_fact() {
    let a = bake_three().table;
    let b = bake_three().table;
    for i in 0..a.len() as u32 {
        let id = crate::table::ElementId(i);
        assert_eq!(a.is_animated_gif(id), b.is_animated_gif(id));
    }
}

#[test]
fn with_animated_gifs_adds_to_the_table() {
    let table = bake_three().table;
    let still = table.resolve(SetId(0), "still.png").unwrap();
    let marked = table.with_animated_gifs(vec![still]);
    assert!(marked.is_animated_gif(still));
}
