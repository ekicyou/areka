//! `surfaces.txt` の文字から、面の表・キーフレーム・描く計画を組むテストの足場。

use std::path::Path;
use std::sync::Arc;

use areka_emo_atlas::{
    AlphaParams, AnimationLimits, AtlasTable, MemoryDecoder, PackConfig, SetId, SurfaceSet,
    UseSelfAlpha, bake_with_limits,
};
use areka_parsers::shell::{DefRef, parse_all};

use crate::bind::BindSet;
use crate::draw_plan::DrawPlan;
use crate::keyframe::{CopiedBraces, CopiedFrom, KeyframeIssue, KeyframeReading, KeyframeSource};
use crate::pattern::PatternState;
use crate::plan_test_support::{image_map, insert_stills, plan_of, solid};
use crate::world::EmoWorld;

/// 束縛済みの面の表とアトラス。キーフレームは `world.keyframes()` で引く。
pub(crate) struct Scene {
    pub(crate) world: EmoWorld,
    pub(crate) atlas: AtlasTable,
    /// キーフレームの読み込みの記録。
    pub(crate) issues: Vec<KeyframeIssue>,
}

impl Scene {
    /// `pictures` は（ファイル名, 大きさ）で、どれも不透明の絵になる。
    pub(crate) fn new(text: &str, pictures: &[(&str, (u32, u32))]) -> Self {
        Self::with_lender(text, "", pictures)
    }

    /// `lender` に書いたサーフェスも、同じ番号のまま借りたシェル。
    pub(crate) fn with_lender(text: &str, lender: &str, pictures: &[(&str, (u32, u32))]) -> Self {
        let texts = [text, lender].map(parse_all);
        let sources = texts.each_ref().map(|text| KeyframeSource {
            text: &text.keyframes,
            shell: &text.shell,
        });
        let mut shell = texts[0].shell.clone();
        let mut copied = CopiedBraces::default();
        for (at, brace) in texts[1].shell.surfaces.iter().enumerate() {
            let copy = shell.surfaces.len();
            let shell_id = SetId(1);
            copied.surfaces.insert(
                copy,
                CopiedFrom {
                    shell: shell_id,
                    at,
                },
            );
            shell.definitions.push(DefRef::Surface(copy));
            shell.surfaces.push(brace.clone());
        }
        let (mut world, issues) = EmoWorld::build_with_keyframes(
            &shell,
            &image_map(&[]),
            Arc::default(),
            Default::default(),
            KeyframeReading::new(&sources, copied),
            false,
        );
        let base = Path::new("shell/master");
        let mut dec = MemoryDecoder::default();
        insert_stills(
            &mut dec,
            base,
            pictures.iter().map(|&(name, (w, h))| (name, w, h)),
        );
        for &(name, (w, h)) in pictures {
            // `asis` で描く絵は、乗算しない読みで焼く。
            dec.insert_unmultiplied(base.join(name), solid(w, h, 9));
        }
        let set = SurfaceSet {
            appends: 0..0,
            surfaces: &shell.surfaces,
            base_dir: base,
            alpha_params: AlphaParams {
                use_self_alpha: UseSelfAlpha::On,
            },
        };
        // 既定の頁（2048 四方）は、テストの小さい絵には広すぎて焼くのが遅い。
        let page = PackConfig {
            page_size: 256,
            ..PackConfig::default()
        };
        let baked = bake_with_limits(&[set], &dec, page, AnimationLimits::default());
        // 入れ子の面の番号も絵の名前として探すので、その分の失敗だけが残る。
        let errors = format!("{:?}", baked.errors);
        assert!(!errors.contains(".png"), "{errors}");
        let atlas = baked.table;
        world.bind_atlas(&atlas, SetId(0));
        Self {
            world,
            atlas,
            issues,
        }
    }

    pub(crate) fn plan(&self, surface: u32, binds: &[u32], pattern: &PatternState) -> DrawPlan {
        let binds = BindSet::from_ids(binds.iter().copied());
        plan_of(&self.world, &self.atlas, surface, &binds, pattern).expect("計画を組める")
    }
}

#[test]
fn references_are_read_back_for_the_pictures_the_plan_draws() {
    use crate::keyframe::{ElementKey, TargetKeyframes};
    use crate::origin::PathStep;

    let scene = Scene::new(
        "\
keyframe.呼吸
{
target,scaling-y
time,3s
iteration-count,infinite
frame,50%,102%
}
surface0
{
element0,overlay,body.png,0,0
element1,overlay,arm.png,2,3,--name,腕,--keyframe,swing,--delay,1s
keyframe,呼吸
animation10.interval,bind
animation10.pattern0,overlay,1,0,4,5
animation10.name,飾り
animation10.keyframe,hop
}
surface1
{
element0,overlay,arm.png,0,0
}
",
        &[("body.png", (20, 30)), ("arm.png", (4, 6))],
    );
    assert_eq!(scene.issues, []);

    let surface = scene.world.keyframes().surface(0).expect("surface0");
    let names = |target: &TargetKeyframes| -> Vec<String> {
        let defs = target.applied.iter();
        defs.map(|applied| applied.def().name.to_string()).collect()
    };
    assert_eq!(names(surface.own.as_ref().expect("own")), ["呼吸"]);
    let arm = &surface.elements[&ElementKey { number: 1, nth: 0 }];
    assert_eq!(arm.name.as_deref(), Some("腕"));
    assert_eq!(names(&arm.target), ["swing"]);
    assert!(arm.target.applied[0].options().delay.is_some());
    let ornament = &surface.animations[&10];
    assert_eq!(ornament.name.as_deref(), Some("飾り"));
    assert_eq!(names(&ornament.target), ["hop"]);

    let steps = |binds| {
        let plan = scene.plan(0, binds, &PatternState::default());
        let pictures = plan.pictures();
        pictures.map(|path| path.steps).collect::<Vec<_>>()
    };
    let element = |number| vec![PathStep::Element { number, nth: 0 }];
    let animation = PathStep::Animation(10);
    let part = PathStep::Surface { id: 1, nth: 0 };
    assert_eq!(steps(&[]), [vec![], element(0), element(1)]);
    assert_eq!(
        steps(&[10]),
        [
            vec![],
            element(0),
            element(1),
            vec![animation],
            vec![animation, part],
            vec![animation, part, PathStep::Element { number: 0, nth: 0 }],
        ]
    );
}
