//! 字の現れ方の実 GPU の画素の檻の共有の部品（見本の組と、同じ台本を並べて描く台）。

// テストのファイルごとに使う部品が違い、使わない部品が dead_code になるため。
#![allow(dead_code)]

use std::collections::BTreeMap;

use areka_emo_compose::{BoxLayout, EmoWorld, fold_boxes};
use areka_emo_present::{EmoPresenter, TargetId};
use areka_emo_text::actor::{
    ResolvedBalloonText, SurfaceKeyResolver, SurfaceRef, TextLayerRuntime, TextSlotBinding,
};
use areka_emo_text::place::{PlaceKey, TextPlace};
use areka_emo_text::state::{SurfaceKeyOutcome, TextLayerConfig};
use areka_parsers::balloon::parse_str;
use areka_parsers::sakura::MARKER_COMMAND;
use areka_parsers::shell::{parse, parse_boxes};
use areka_sakura::contract::FONT_TAG_CARRIER;
use bevy_ecs::prelude::World;
use dola::TimePoint;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::ms;
use wintf::ecs::DPI;
use wintf::ecs::color::ComposeMode;

use crate::support::{
    build_assets, cue, make_world_with_gpu, present_at, render_frame, set_frame_time, show_surface,
    spawn_reserved_slot,
};

/// 字の現れ方のキーの値（フェード 150ms）。
pub const FADE: &str = "fade,150";
pub const FADE_MS: u32 = 150;
/// 台本の字の間隔。
pub const GLYPH_MS: u32 = 50;
/// フレームの刻み（フェードの途中に 5 フレーム入る）。
pub const FRAME_MS: u32 = 25;
/// 先頭の字がフェードの半ばにある時刻。
pub const MIDWAY_MS: u32 = 75;

/// 普通のバルーンの絵と箱の、画像の画素の大きさ。
const IMAGE: (u32, u32) = (240, 200);
const BOX_NAME: &str = "a";
const SURFACE_ID: u32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sample {
    JapaneseMono,
    ItalicJapanese,
    KernedLatin,
    Emoji,
    ChoiceUnderline,
    Marker,
    Decorated,
    /// 同じ時刻にまとめて現れる字の塊。
    Burst,
}

pub const SAMPLES: [Sample; 8] = [
    Sample::JapaneseMono,
    Sample::ItalicJapanese,
    Sample::KernedLatin,
    Sample::Emoji,
    Sample::ChoiceUnderline,
    Sample::Marker,
    Sample::Decorated,
    Sample::Burst,
];

impl Sample {
    /// バルーンの書体。
    pub fn font(self) -> &'static str {
        match self {
            Sample::ItalicJapanese => "Yu Gothic UI",
            Sample::KernedLatin => "Segoe UI",
            _ => "MS Gothic",
        }
    }

    /// 見本が覆うのに要る書体（全部が機械に在るときだけ比べる）。
    pub fn fonts(self) -> Vec<&'static str> {
        let mut fonts = vec![self.font()];
        if self == Sample::Emoji {
            fonts.push("Segoe UI Emoji");
        }
        fonts
    }

    pub fn write(self, s: &mut Script) {
        match self {
            Sample::JapaneseMono => s.text("あいう漢字、かな。"),
            Sample::ItalicJapanese => {
                s.tag(&["italic", "1"]);
                s.text("あいう漢字");
            }
            Sample::KernedLatin => s.text("AVATAR To Wafj"),
            Sample::Emoji => s.text("あ\u{1f600}\u{1f34e}\u{1f308}い"),
            Sample::ChoiceUnderline => {
                s.text("選ぶ");
                s.tag(&["underline", "1"]);
                s.choice("はい");
                s.tag(&["default"]);
            }
            Sample::Marker => {
                s.text("印");
                s.marker();
                s.text("の後");
            }
            Sample::Decorated => {
                s.text("前");
                s.tag(&["color", "200", "40", "40"]);
                s.tag(&["bold", "1"]);
                s.text("飾り字");
                s.tag(&["default"]);
                s.text("後");
            }
            Sample::Burst => s.burst("まとめて現る"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Balloon,
    Box,
}

/// 見本によらない描き方の組。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axes {
    pub vertical: bool,
    pub scale: f32,
    pub compose: ComposeMode,
    pub place: Place,
    /// 文節の切れ目で折り返す（届いた字で文節が伸びると、行の末尾の字が次の行へ移る）。
    pub word_wrap: bool,
}

/// 横書きと縦書き × 拡大率 1.0 と 1.25 × `U8` と `F16` × 普通のバルーンと箱。
pub fn axes() -> Vec<Axes> {
    let mut out = Vec::new();
    for vertical in [false, true] {
        for scale in [1.0, 1.25] {
            for compose in [ComposeMode::U8, ComposeMode::F16] {
                for place in [Place::Balloon, Place::Box] {
                    out.push(Axes {
                        vertical,
                        scale,
                        compose,
                        place,
                        word_wrap: false,
                    });
                }
            }
        }
    }
    out
}

impl Axes {
    pub fn name(&self) -> String {
        format!(
            "{}/k{}/{:?}/{:?}",
            if self.vertical {
                "vertical"
            } else {
                "horizontal"
            },
            self.scale,
            self.compose,
            self.place
        )
    }

    /// バルーンの定義の本体の行（普通のバルーンの descript.txt と箱のブレスの本体で同じ）。
    fn body(&self, font: &str, reveal: Option<&str>) -> String {
        let mut lines = vec![
            format!("font.name,{font}"),
            "font.height,24".to_owned(),
            "validrect.left,8".to_owned(),
            "validrect.top,8".to_owned(),
            "validrect.right,-8".to_owned(),
            "validrect.bottom,-8".to_owned(),
        ];
        if self.vertical {
            lines.push("writing_mode,vertical_rl".to_owned());
        }
        if self.word_wrap {
            lines.push("budoux_newline,1".to_owned());
        }
        if let Some(reveal) = reveal {
            lines.push(format!("text_reveal,{reveal}"));
        }
        lines.join("\n") + "\n"
    }
}

/// 見本 1 つの描き方の組。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Case {
    pub sample: Sample,
    pub axes: Axes,
}

/// 見本の組 × [`axes`]。
pub fn all_cases() -> Vec<Case> {
    SAMPLES
        .into_iter()
        .flat_map(|sample| axes().into_iter().map(move |axes| Case { sample, axes }))
        .collect()
}

/// [`all_cases`] のうち、覆う書体がこの機械に在る組（無い見本は名前を出して外す）。
pub fn cases() -> Vec<Case> {
    let mut missing = BTreeMap::new();
    let out = all_cases()
        .into_iter()
        .filter(|case| {
            let absent: Vec<_> = case
                .sample
                .fonts()
                .into_iter()
                .filter(|font| !crate::support::fixture::font_is_installed(font))
                .collect();
            if !absent.is_empty() {
                missing.insert(case.sample, absent);
            }
            !missing.contains_key(&case.sample)
        })
        .collect();
    for (sample, fonts) in missing {
        eprintln!("{sample:?}: 書体 {fonts:?} がこの機械に無いので比べない");
    }
    out
}

impl Case {
    pub fn name(&self) -> String {
        format!("{:?}/{}", self.sample, self.axes.name())
    }

    pub fn script(&self) -> Script {
        let mut s = Script::default();
        self.sample.write(&mut s);
        s
    }

    pub fn frames(&self) -> Vec<u32> {
        self.script().frames()
    }
}

/// 台本を時刻を進めながら積む（`at` は次の合図のミリ秒）。
#[derive(Default)]
pub struct Script {
    pub at: u32,
    pub cues: Vec<TalkCue>,
}

impl Script {
    /// 最後の字が現れた時刻より後で、全部の字が薄れ切っている時刻（ミリ秒）。
    pub fn settled_ms(&self) -> u32 {
        self.at + FADE_MS + FRAME_MS
    }

    /// 0 から [`Self::settled_ms`] まで [`FRAME_MS`] 刻みのフレームの時刻（ミリ秒）。
    pub fn frames(&self) -> Vec<u32> {
        (0..=self.settled_ms().div_ceil(FRAME_MS))
            .map(|i| i * FRAME_MS)
            .collect()
    }

    pub fn push(&mut self, command: CueCommand) {
        self.cues.push(cue("0", ms(self.at), command, ms(0)));
    }

    pub fn tag(&mut self, tokens: &[&str]) {
        let tokens = tokens.iter().map(|t| (*t).to_owned()).collect();
        self.push(CueCommand::command_carrier(FONT_TAG_CARRIER, tokens));
    }

    pub fn text(&mut self, text: &str) {
        self.cues.push(cue(
            "0",
            ms(self.at),
            CueCommand::Text(text.to_owned()),
            ms(GLYPH_MS),
        ));
        self.at += GLYPH_MS * text.chars().count() as u32;
    }

    pub fn burst(&mut self, text: &str) {
        self.push(CueCommand::Text(text.to_owned()));
        self.at += GLYPH_MS;
    }

    pub fn choice(&mut self, text: &str) {
        self.push(CueCommand::Choice {
            id: "choice".to_owned(),
            text: text.to_owned(),
            references: Vec::new(),
        });
        self.at += GLYPH_MS;
    }

    pub fn marker(&mut self) {
        self.push(CueCommand::command_carrier(MARKER_COMMAND, Vec::new()));
        self.at += GLYPH_MS;
    }
}

/// 1 つの現れ方のキーで同じ台本を描く文字の層。
pub struct Scene {
    pub rt: TextLayerRuntime,
    pub place: PlaceKey,
    /// 箱のときのシェルの表示層。
    presenter: Option<EmoPresenter>,
}

impl Scene {
    fn balloon(world: &mut World, axes: &Axes, font: &str, reveal: Option<&str>) -> Scene {
        let model = parse_str(&axes.body(font, reveal), None);
        let physical = (
            (IMAGE.0 as f32 * axes.scale).round() as u32,
            (IMAGE.1 as f32 * axes.scale).round() as u32,
        );
        let (window, slot) = spawn_reserved_slot(world);
        let actor = ActorKey::from("0");
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.register_actor(
            actor.clone(),
            TextSlotBinding {
                compose: axes.compose,
                ..TextSlotBinding::new(slot, window, axes.scale, physical, IMAGE)
            },
            ResolvedBalloonText::resolve(&model, IMAGE),
        );
        Scene {
            rt,
            place: PlaceKey::balloon(&actor),
            presenter: None,
        }
    }

    fn boxed(world: &mut World, axes: &Axes, font: &str, reveal: Option<&str>) -> Scene {
        let dpi = (96.0 * axes.scale).round() as u16;
        let window = world
            .spawn((DPI::from_dpi(dpi, dpi), wintf::ecs::Window::default()))
            .id();
        let (w, h) = IMAGE;
        let (mut emo_world, atlas) = build_assets(w, h, vec![0x80; (w * h * 4) as usize]);
        emo_world.set_compose_mode(match axes.compose {
            ComposeMode::U8 => areka_emo_compose::ComposeMode::U8,
            ComposeMode::F16 => areka_emo_compose::ComposeMode::F16,
        });
        let mut presenter = EmoPresenter::new();
        presenter.attach_target(TargetId(0), window, emo_world, atlas, 96);
        show_surface(&mut presenter, world, TargetId(0));

        let shell = format!(
            "balloon.{BOX_NAME}\n{{\nsize,{w},{h}\n{}}}\nsurface{SURFACE_ID}\n{{\nelement0,overlay,p.png,0,0\nelement1,balloon,{BOX_NAME},0,0\n}}\n",
            axes.body(font, reveal)
        );
        let (layout, report) = fold_boxes(
            &parse_boxes(&shell),
            &BTreeMap::new(),
            &EmoWorld::build(&parse(&shell)),
        );
        assert_eq!(report.issues, vec![], "箱の文面は誤りを持たない");
        let name = layout_box_name(&layout);
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.set_box_layout(world, layout, resolver(), vec![]);
        Scene {
            rt,
            place: PlaceKey {
                actor: ActorKey::from("0"),
                place: TextPlace::Box(name),
            },
            presenter: Some(presenter),
        }
    }

    fn present(&mut self, world: &mut World, t: u32) {
        if let Some(presenter) = &self.presenter {
            let view = presenter
                .text_slot_view(TargetId(0))
                .expect("表示確立後の text_slot_view");
            let shown = presenter
                .current_surface_id(TargetId(0))
                .expect("絵を表示している");
            self.rt
                .sync_boxes(world, &[(self.place.actor.clone(), Some((view, shown)))]);
        }
        present_at(&mut self.rt, world, ms(t)).expect("提示");
    }

    /// 文字の面の読み戻し（premultiplied BGRA）。
    pub fn read(&self, world: &World) -> Vec<u8> {
        self.rt
            .surface_at(&self.place)
            .expect("提示済みの文字の面")
            .read_back(world)
            .expect("読み戻し")
    }

    pub fn size(&self) -> (u32, u32) {
        self.rt.surface_at(&self.place).expect("文字の面").size()
    }
}

fn layout_box_name(layout: &BoxLayout) -> areka_emo_compose::BoxName {
    layout
        .placements(SURFACE_ID)
        .iter()
        .find(|p| p.name.as_str() == BOX_NAME)
        .expect("文面にある箱")
        .name
        .clone()
}

fn resolver() -> SurfaceKeyResolver {
    Box::new(|_: &ActorKey, surface: SurfaceRef<'_>| match surface {
        SurfaceRef::Key(key) => key
            .parse()
            .map_or(SurfaceKeyOutcome::Unresolved, SurfaceKeyOutcome::Show),
        SurfaceRef::Id(id) => SurfaceKeyOutcome::Show(id),
    })
}

/// 同じ台本を、現れ方のキーの値ごとの場面で 1 つの世界に並べ、同じ時刻へ揃えて描く台。
pub struct Bench {
    pub world: World,
    pub scenes: Vec<Scene>,
}

impl Bench {
    /// `reveals` の値ごとに場面を作る（`None` はキーを書かない）。
    pub fn new(case: &Case, reveals: &[Option<&str>]) -> Bench {
        Bench::with_script(&case.axes, case.sample.font(), &case.script(), reveals)
    }

    /// 見本の組の外の書体と台本で、[`Self::new`] と同じ台を作る。
    pub fn with_script(
        axes: &Axes,
        font: &str,
        script: &Script,
        reveals: &[Option<&str>],
    ) -> Bench {
        let mut world = make_world_with_gpu();
        let opening = match axes.place {
            Place::Balloon => vec![],
            Place::Box => vec![
                CueCommand::Emote {
                    key: SURFACE_ID.to_string(),
                },
                CueCommand::BalloonSurface {
                    key: BOX_NAME.to_owned(),
                },
            ],
        };
        let scenes = reveals
            .iter()
            .map(|reveal| {
                let mut scene = match axes.place {
                    Place::Balloon => Scene::balloon(&mut world, axes, font, *reveal),
                    Place::Box => Scene::boxed(&mut world, axes, font, *reveal),
                };
                for command in &opening {
                    scene.rt.apply_cue(&cue("0", ms(0), command.clone(), ms(0)));
                }
                for c in &script.cues {
                    scene.rt.apply_cue(c);
                }
                scene
            })
            .collect();
        Bench { world, scenes }
    }

    /// 全部の場面を時刻 `t`（ミリ秒）へ進めて提示し、描画の係を 1 回回す。
    pub fn advance(&mut self, t: u32) {
        set_frame_time(&mut self.world, TimePoint::ZERO + ms(t));
        for scene in &mut self.scenes {
            scene.present(&mut self.world, t);
        }
        render_frame(&mut self.world);
    }

    /// 場面ごとの読み戻し。
    pub fn read_all(&self) -> Vec<Vec<u8>> {
        self.scenes.iter().map(|s| s.read(&self.world)).collect()
    }
}

/// 違う画素（4 バイトの組）の数。長さが違えば大きいほうの画素数を全部違うと数える。
pub fn differing(a: &[u8], b: &[u8]) -> usize {
    if a.len() != b.len() {
        return a.len().max(b.len()) / 4;
    }
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .filter(|(x, y)| x != y)
        .count()
}
