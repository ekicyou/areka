//! 同じトークをくり返したときに作る絵の数の検査（実 GPU）。

use std::rc::Rc;
use std::sync::Arc;

use areka_emo_present::balloon_marker::{MarkerImage, MarkerPair};
use areka_parsers::balloon::{BalloonModel, Font, FontColor, Origin, ValidRect};
use areka_sakura::contract::FONT_TAG_CARRIER;
use bevy_ecs::prelude::World;
use dola::TimeSpan;
use dola::cue::{ActorKey, CueCommand};
use dola::time::testing::{at_ms, ms};
use wintf::ecs::GraphicsCore;
use wintf::ecs::color::ComposeMode;

use super::box_sync_tests::SHELL_IMAGE;
use super::test_support::{
    balloon, balloon_model_of, box_layout, box_name, com_world, cue_at, emote, fake_resolver,
    physical, reveal_duration,
};
use super::{TextLayerRuntime, TextSlotBinding, present_frame};
use crate::place::{PlaceKey, TextPlace};
use crate::reveal_fade::{REVEAL_ARG, TEXT_COMMAND};
use crate::state::TextLayerConfig;
use crate::viewbox_draw::test_support::require_hardware;
use crate::viewbox_draw::{LayerPictures, REUSE_OFF};
use crate::writing::WritingMode;

/// 1 フレームの間（字は 50 ms に 1 つ現れる）。
const FRAME: u32 = 25;

/// トークの 1 手（`Say` は 1 字ずつ現れ、ほかはすぐに効く）。
#[derive(Clone, Copy, Debug)]
enum Step {
    Say(&'static str),
    Line,
    /// 丸か画像の印。
    Marker,
    Reveal(&'static [&'static str]),
    Font(&'static [&'static str]),
}
use Step::{Font as Look, Line, Marker, Reveal, Say};

/// 1 回のトークの数え。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Count {
    /// 作った絵と貸した絵（行・残り・字・動いている字・続き・焼く下敷き）。
    made: [u32; 6],
    lent: [u32; 6],
    /// 使い回しに依らず受け手が頼んだ、続きの絵と焼く下敷き。
    asked: u32,
    glyphs_drawn: u64,
    glyphs_placed: u64,
    arrows: u32,
    dots: usize,
}

struct Stage {
    world: World,
    rt: TextLayerRuntime,
    place: PlaceKey,
    /// シェルの箱に出すときの、シェルの差し込み口。
    shell: Option<TextSlotBinding>,
    now: u32,
}

fn solid(w: u32, h: u32) -> Arc<MarkerImage> {
    Arc::new(MarkerImage {
        asset: Default::default(),
        width: w,
        height: h,
        bgra: vec![255; (w * h * 4) as usize],
    })
}

fn arrows() -> MarkerPair {
    let image = solid(10, 5);
    MarkerPair {
        up: Some(Arc::clone(&image)),
        down: Some(image),
    }
}

fn model_of(font: &str, height: u32, writing: Option<&str>) -> BalloonModel {
    balloon_model_of(
        Origin::new(Some(0), Some(0)),
        ValidRect::new(None, None, None, None),
        Font::new(
            Some(font.into()),
            Some(height),
            FontColor::new(None, None, None),
        ),
        writing,
        None,
    )
}

impl Stage {
    /// 画像の寸 `image` の普通のバルーン。
    fn balloon(model: &BalloonModel, image: (u32, u32), k: f32, compose: ComposeMode) -> Stage {
        let (world, window, slot) = com_world();
        require_hardware(world.resource::<GraphicsCore>());
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.set_balloon_markers(ActorKey::from("0"), arrows());
        let mut binding = TextSlotBinding::new(slot, window, k, physical(image, k), image);
        binding.compose = compose;
        rt.register_actor_binding(ActorKey::from("0"), binding, model);
        Stage {
            world,
            rt,
            place: balloon("0"),
            shell: None,
            now: 0,
        }
    }

    /// 字の動く、2 行ほどの高さのシェルの箱。
    fn shell_box(k: f32, compose: ComposeMode) -> Stage {
        let (mut world, window, slot) = com_world();
        require_hardware(world.resource::<GraphicsCore>());
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.set_balloon_markers(ActorKey::from("0"), arrows());
        let boxes = box_layout(
            "balloon.a\n{\nsize,120,30\ntext_reveal,swing,300\n}\nsurface0\n{\nelement1,balloon,a,10,20\n}\n",
        );
        let place = PlaceKey {
            actor: ActorKey::from("0"),
            place: TextPlace::Box(box_name(&boxes, 0, "a")),
        };
        rt.set_box_layout(&mut world, boxes, fake_resolver(), vec![]);
        rt.apply_cue(&emote("0", "0"));
        let mut shell =
            TextSlotBinding::new(slot, window, k, physical(SHELL_IMAGE, k), SHELL_IMAGE);
        shell.compose = compose;
        Stage {
            world,
            rt,
            place,
            shell: Some(shell),
            now: 0,
        }
    }

    fn cue(&mut self, at: u32, command: CueCommand) {
        let duration = match &command {
            CueCommand::Text(text) => reveal_duration(text),
            _ => TimeSpan::ZERO,
        };
        self.rt.apply_cue(&cue_at("0", ms(at), command, duration));
    }

    fn frame(&mut self) {
        if let Some(shell) = self.shell {
            let shown = [(ActorKey::from("0"), Some((shell, 0)))];
            self.rt.sync_box_bindings(&mut self.world, &shown);
        }
        present_frame(&mut self.rt, &mut self.world, at_ms(self.now.into())).expect("提示");
    }

    fn pictures(&self) -> &Rc<LayerPictures> {
        &self.rt.place_pictures[&self.place].layer
    }

    /// 台詞の切れ目から `steps` を、終わりの字が落ち着くまで流す。
    fn play(&mut self, steps: &[Step]) -> Count {
        let mut before = self.total();
        if let Some(pictures) = self.rt.place_pictures.get(&self.place) {
            pictures.layer.take_asked();
        }
        let mut at = self.now;
        self.cue(at, CueCommand::ClearAll);
        if self.shell.is_some() {
            // 箱の描き手は空のフレームで捨てられ、文字は次のフレームに届く。
            self.frame();
            assert!(!self.rt.surfaces.contains_key(&self.place));
            // 丸の印の絵は描き手が持つので、新しい描き手の数は 0 から始まる。
            before.dots = 0;
            at += FRAME;
        }
        let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect();
        for step in steps {
            match *step {
                Say(text) => {
                    self.cue(at, CueCommand::Text(text.into()));
                    at += reveal_duration(text).to_std().as_millis() as u32;
                }
                Line => self.cue(at, CueCommand::NewLine { ratio: 1.0 }),
                Marker => self.cue(at, CueCommand::command_carrier("*", vec![])),
                Reveal(mode) => {
                    let mode = [&[REVEAL_ARG], mode].concat();
                    self.cue(at, CueCommand::command_carrier(TEXT_COMMAND, words(&mode)));
                }
                Look(look) => {
                    self.cue(
                        at,
                        CueCommand::command_carrier(FONT_TAG_CARRIER, words(look)),
                    );
                }
            }
        }
        let end = at + 500;
        while self.now < end {
            self.now += FRAME;
            self.frame();
        }
        assert!(
            !self
                .rt
                .wants_next_frame(&self.world, at_ms(self.now.into())),
            "前提: 落ち着いた"
        );
        let after = self.total();
        let less = |a: [u32; 6], b: [u32; 6]| std::array::from_fn(|i| a[i] - b[i]);
        Count {
            made: less(after.made, before.made),
            lent: less(after.lent, before.lent),
            asked: self.pictures().take_asked(),
            glyphs_drawn: after.glyphs_drawn - before.glyphs_drawn,
            glyphs_placed: after.glyphs_placed - before.glyphs_placed,
            arrows: after.arrows - before.arrows,
            dots: after.dots - before.dots,
        }
    }

    fn total(&self) -> Count {
        let Some(pictures) = self.rt.place_pictures.get(&self.place) else {
            return Count {
                made: [0; 6],
                lent: [0; 6],
                asked: 0,
                glyphs_drawn: 0,
                glyphs_placed: 0,
                arrows: 0,
                dots: 0,
            };
        };
        let store = pictures.layer.tally_of_store();
        let render = self.rt.surfaces.get(&self.place);
        Count {
            made: store.made,
            lent: store.lent,
            asked: 0,
            glyphs_drawn: store.glyphs_drawn,
            glyphs_placed: store.glyphs_placed,
            arrows: pictures.arrows.made.get(),
            dots: render.map_or(0, |render| render.executor.dots_baked()),
        }
    }
}

/// 2 行ほどの高さのバルーンからあふれる台詞。絵文字は、覚えた絵で描ける並びだけを使う。
const TALK: &[Step] = &[
    Reveal(&["fade", "150"]),
    Marker,
    Say("あ\u{1f600}い\u{1f34e}う"),
    Line,
    Look(&["underline", "1"]),
    Say("かざり\u{1f308}の行"),
    Look(&["default"]),
    Line,
    Reveal(&["swing", "300"]),
    Say("ゆれる\u{1f600}字"),
    Line,
    Marker,
    Say("はねた\u{1f34e}よ"),
];

const COMPOSES: [ComposeMode; 2] = [ComposeMode::U8, ComposeMode::F16];

fn sum(of: [u32; 6]) -> u32 {
    of.iter().sum()
}

fn talk_stage(compose: ComposeMode) -> Stage {
    let model = model_of("MS Gothic", 16, None).with_text_scroll_out_raw(Some("fade,300".into()));
    Stage::balloon(&model, (240, 40), 1.25, compose)
}

/// 2 回目から後は、どの種類の絵も作らない。使い回さない描きは、同じトークのたびに作る。
#[test]
fn a_repeated_talk_makes_no_pictures_after_the_first_time() {
    for compose in COMPOSES {
        REUSE_OFF.set(true);
        let mut stage = talk_stage(compose);
        let before = [stage.play(TALK), stage.play(TALK)];
        REUSE_OFF.set(false);
        assert_eq!(before[0].made, before[1].made, "{compose:?}");
        let before = sum(before[1].made) + before[1].asked;

        let mut stage = talk_stage(compose);
        let first = stage.play(TALK);
        let what = format!("{compose:?} {first:?}");
        let [row, rest, group, moving, art, bake] = first.lent;
        assert!(
            [row, rest, group, moving, bake].iter().all(|n| *n > 0),
            "{what}"
        );
        assert_eq!(art > 0, compose == ComposeMode::F16, "{what}");
        assert_eq!((first.arrows, first.dots), (1, 2), "{what}");
        assert_eq!(before, sum(first.lent) - bake, "{what}: 前の手順の枚数");
        // 切り出した字の絵も、作った枚数に入れる。
        let glyphs = stage.pictures().tally_of_store().glyphs;
        assert!(sum(first.made) + (glyphs.1 as u32) < before, "{what}");

        let warm = Count {
            made: [0; 6],
            lent: [row, rest, group, moving, art, 0],
            asked: art,
            glyphs_drawn: 0,
            glyphs_placed: first.glyphs_placed,
            arrows: 0,
            dots: 0,
        };
        for round in 2..=4 {
            assert_eq!(stage.play(TALK), warm, "{compose:?} {round} 回目");
        }
        let store = stage.pictures().tally_of_store();
        assert_eq!(store.glyphs, glyphs, "{compose:?}: 覚えは増えない");
        println!(
            "{compose:?}: 前 {before} 枚・字の絵の覚え {glyphs:?}・控え {:?}",
            store.unused
        );

        stage.pictures().make_one();
        let broken = stage.play(TALK);
        assert_ne!(broken, warm, "{compose:?}");
        assert_eq!(sum(broken.made), 1, "{compose:?}: 1 枚だけ多い");
    }
}

/// 字ごとに寸の違う絵を使う長い行も、控えに収まる。
#[test]
fn a_long_row_of_exact_pictures_fits_in_the_pool() {
    const LONG: &str = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわを漢字行";
    for steps in [
        [Look(&["underline", "1"]), Say(LONG)],
        [Reveal(&["swing", "300"]), Say(LONG)],
    ] {
        let model = model_of("MS Gothic", 16, None);
        let mut stage = Stage::balloon(&model, (800, 60), 1.25, ComposeMode::U8);
        let first = stage.play(&steps);
        assert!(sum(first.made) >= 48, "{first:?}");
        assert_eq!(stage.play(&steps).made, [0; 6], "{steps:?}");
    }
}

/// 字が足されて走りの単位が替わる縦書きの絵文字も、2 回目は覚えた絵だけで描く。
#[test]
fn a_growing_vertical_run_of_emoji_is_not_drawn_again() {
    let steps = [Say("\u{1f600}\u{1f34e}\u{1f308}")];
    for compose in COMPOSES {
        let model = model_of("Segoe UI Emoji", 12, Some("vertical_rl"));
        assert_eq!(WritingMode::resolve(&model), WritingMode::VerticalRl);
        let mut stage = Stage::balloon(&model, (100, 100), 1.0, compose);
        let first = stage.play(&steps);
        let glyphs = stage.pictures().tally_of_store().glyphs;
        println!("{compose:?}: 字の絵の覚え {glyphs:?}");
        assert!(first.glyphs_drawn > 0);
        assert_eq!(glyphs.1, 4, "字形 3 つと、インクの重なる走り 1 つ");
        let again = stage.play(&steps);
        assert_eq!((again.glyphs_drawn, again.made), (0, [0; 6]), "{compose:?}");
        assert!(again.glyphs_placed > 0);
        assert_eq!(stage.pictures().tally_of_store().glyphs, glyphs);
    }
}

/// 箱の描き手が台詞ごとに作り直されても、覚えた字の絵・控え・矢印の絵は残る。丸の印だけは描き手が持つ。
#[test]
fn a_talk_in_a_shell_box_reuses_the_pictures_of_the_discarded_painter() {
    let steps = [
        Marker,
        Say("あ\u{1f600}い"),
        Line,
        Say("う\u{1f34e}え"),
        Line,
        Say("お\u{1f308}か"),
    ];
    for compose in COMPOSES {
        let mut stage = Stage::shell_box(1.25, compose);
        let first = stage.play(&steps);
        assert!(first.glyphs_drawn > 0 && first.arrows == 1, "{first:?}");
        for round in 2..=4 {
            let again = stage.play(&steps);
            let what = format!("{compose:?} {round} 回目 {again:?}");
            assert_eq!((again.glyphs_drawn, again.arrows), (0, 0), "{what}");
            assert_eq!((again.made, again.dots), ([0; 6], first.dots), "{what}");
            assert!(again.glyphs_placed > 0, "{what}");
        }
    }
}

/// 覚えと控えが在っても、中身の変わらないフレームは門で抜け、次のフレームを起こさない。
#[test]
fn an_unchanged_frame_with_pictures_in_store_leaves_by_the_gate() {
    let mut stage = talk_stage(ComposeMode::U8);
    stage.play(TALK);
    let store = stage.pictures().tally_of_store();
    assert!(store.glyphs.1 > 0 && store.unused.1 > 0, "前提: {store:?}");
    let (hits, total) = (stage.rt.frame_gate_hits, stage.total());
    for n in 1..=3 {
        stage.now += FRAME;
        stage.frame();
        assert_eq!(stage.rt.frame_gate_hits, hits + n);
        let now = at_ms(stage.now.into());
        assert!(!stage.rt.wants_next_frame(&stage.world, now));
    }
    assert_eq!(stage.total(), total, "何も借りない");
}
