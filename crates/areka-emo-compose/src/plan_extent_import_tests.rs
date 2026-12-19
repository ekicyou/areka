//! 取り込んだ絵（`import`）を外形に数える。

use std::path::{Path, PathBuf};

use areka_emo_atlas::{
    AlphaParams, AnimationLimits, AtlasTable, MemoryDecoder, PackConfig, SurfaceSet, UseSelfAlpha,
    bake_with_limits,
};
use areka_parsers::shell::{Animation, DrawMethod, Interval, Pattern, PatternWait, Surface};

use super::compute_extent;
use crate::plan::Extent;
use crate::plan_test_support::{bound_world, elem, shell_of, solid, surface_with_anims};

const BASE: &str = "shell";

fn path(rel: &str) -> PathBuf {
    Path::new(BASE).join(rel)
}

fn row(index: u32, method: &str, target: &str, x: i64) -> Pattern {
    Pattern {
        index,
        method: DrawMethod::new(method.to_string()),
        surface_id: 0,
        target: target.to_string(),
        wait: PatternWait::fixed(100),
        x,
        y: 0,
    }
}

/// 16×8 の土台と 8×8 の `anim.png` を持つ面 0 の外形。
fn extent_of(interval: Interval, patterns: Vec<Pattern>) -> Extent {
    let mut dec = MemoryDecoder::new();
    dec.insert(path("body.png"), 16, 8, 64, solid(16, 8, 9).bgra, true);
    dec.insert(path("anim.png"), 8, 8, 32, solid(8, 8, 9).bgra, true);
    let surfaces: Vec<Surface> = vec![surface_with_anims(
        0,
        vec![elem(0, "body.png", 0, 0)],
        vec![Animation {
            options: Default::default(),
            id: 1,
            interval,
            patterns,
        }],
    )];
    let set = SurfaceSet {
        appends: 0..0,
        surfaces: &surfaces,
        base_dir: Path::new(BASE),
        alpha_params: AlphaParams {
            use_self_alpha: UseSelfAlpha::On,
        },
    };
    let atlas: AtlasTable = bake_with_limits(
        &[set],
        &dec,
        PackConfig::default(),
        AnimationLimits::default(),
    )
    .table;
    let world = bound_world(&shell_of(surfaces), &[], &atlas);
    compute_extent(&world, &atlas, 0)
}

fn always() -> Interval {
    Interval::Other("always".into())
}

#[test]
fn always_import_grows_the_extent() {
    let got = extent_of(always(), vec![row(0, "import", "anim.png", 12)]);
    assert_eq!(got, Extent { w: 20, h: 8 });
}

#[test]
fn pure_bind_import_counts() {
    let got = extent_of(Interval::Bind, vec![row(0, "import", "anim.png", 12)]);
    assert_eq!(got, Extent { w: 20, h: 8 });
}

#[test]
fn runonce_import_does_not_count() {
    let got = extent_of(Interval::Runonce, vec![row(0, "import", "anim.png", 12)]);
    assert_eq!(got, Extent { w: 16, h: 8 });
}

#[test]
fn skipped_import_does_not_count() {
    let got = extent_of(always(), vec![row(0, "import", "missing.png", 12)]);
    assert_eq!(got, Extent { w: 16, h: 8 });
}

#[test]
fn bind_random_import_counts_only_when_lowest_numbered() {
    let random = || Interval::BindRandom { k: 2 };
    let lowest = extent_of(
        random(),
        vec![
            row(1, "import", "missing.png", 12),
            row(0, "import", "anim.png", 12),
        ],
    );
    assert_eq!(lowest, Extent { w: 20, h: 8 });
    let not_lowest = extent_of(
        random(),
        vec![
            row(0, "import", "missing.png", 12),
            row(1, "import", "anim.png", 12),
        ],
    );
    assert_eq!(not_lowest, Extent { w: 16, h: 8 });
}
