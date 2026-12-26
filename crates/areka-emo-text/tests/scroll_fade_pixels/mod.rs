//! 押し出しの薄れの実 GPU の画素の檻の共有の部品（見本の組と、同じ台本を値ごとに並べて描く台と、重ねの式）。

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
use areka_parsers::shell::{parse, parse_boxes};
use areka_sakura::contract::FONT_TAG_CARRIER;
use bevy_ecs::prelude::World;
use dola::TimePoint;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::ms;
use log_capture_kit::CapturedEvent;
use wintf::ecs::DPI;

use crate::support::{
    build_assets, cue, make_world_with_gpu, present_at, render_frame, set_frame_time, show_surface,
    spawn_reserved_slot,
};

/// 押し出しの薄れのキーの値（150ms）。
pub const FADE: &str = "fade,150";
pub const FADE_MS: u32 = 150;
/// 台本の字の間隔。
pub const GLYPH_MS: u32 = 10;
/// フレームの刻み。
pub const FRAME_MS: u32 = 25;
/// 先頭の行を押し出す字の現れる時刻（フレームの刻みに揃えない）。
pub const PUSH_MS: u32 = 105;
/// 先頭の行と押し出す行の間の空の行の数（どの組の見える窓の行の数より多い）。
pub const GAP_LINES: usize = 16;

/// 普通のバルーンの絵と箱の、画像の画素の大きさ。
const IMAGE: (u32, u32) = (240, 200);
const BOX_NAME: &str = "a";
const SURFACE_ID: u32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sample {
    /// 単色の行。
    Mono,
    /// 色つきの字（絵文字）を含む行。
    Emoji,
}

pub const SAMPLES: [Sample; 2] = [Sample::Mono, Sample::Emoji];

impl Sample {
    pub fn font(self) -> &'static str {
        "MS Gothic"
    }

    /// 見本が覆うのに要る書体（全部が機械に在るときだけ比べる）。
    pub fn fonts(self) -> Vec<&'static str> {
        match self {
            Sample::Mono => vec![self.font()],
            Sample::Emoji => vec![self.font(), "Segoe UI Emoji"],
        }
    }

    /// 1 行に収まる行の文字列。
    pub fn line(self) -> &'static str {
        match self {
            Sample::Mono => "あいう漢字",
            Sample::Emoji => "あ\u{1f600}\u{1f34e}\u{1f308}い",
        }
    }

    /// 先頭の行を描き、[`PUSH_MS`] に空の行を [`GAP_LINES`] 挟んで同じ行を足し、先頭の行を 1 回で押し出す台本。
    /// 押し出された行と押し出しの後に字のある行の帯は重ならない。
    pub fn script(self) -> Script {
        let mut s = Script::default();
        s.text(self.line());
        s.at = PUSH_MS;
        for _ in 0..GAP_LINES {
            s.newline();
        }
        s.text(self.line());
        s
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
    pub place: Place,
}

/// 横書きと縦書き × 拡大率 1.0 と 1.25 × 普通のバルーンと箱。
pub fn axes() -> Vec<Axes> {
    let mut out = Vec::new();
    for vertical in [false, true] {
        for scale in [1.0, 1.25] {
            for place in [Place::Balloon, Place::Box] {
                out.push(Axes {
                    vertical,
                    scale,
                    place,
                });
            }
        }
    }
    out
}

impl Axes {
    pub fn name(&self) -> String {
        let mode = if self.vertical {
            "vertical"
        } else {
            "horizontal"
        };
        format!("{mode}/k{}/{:?}", self.scale, self.place)
    }

    /// バルーンの定義の本体の行（普通のバルーンの descript.txt と箱のブレスの本体で同じ）。
    fn body(&self, font: &str, extra: &str, scroll_out: Option<&str>) -> String {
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
        if let Some(value) = scroll_out {
            lines.push(format!("text_scroll_out,{value}"));
        }
        lines.join("\n") + "\n" + extra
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

/// [`all_cases`]。覆う書体が 1 つでもこの機械に無ければ赤で止める（見本を外して比べないまま緑にしない）。
pub fn cases() -> Vec<Case> {
    let missing: Vec<_> = SAMPLES
        .into_iter()
        .flat_map(|sample| sample.fonts().into_iter().map(move |font| (sample, font)))
        .filter(|(_, font)| !crate::support::fixture::font_is_installed(font))
        .collect();
    assert!(
        missing.is_empty(),
        "見本の書体 {missing:?} がこの機械に無い。見本を外したまま緑にしない"
    );
    all_cases()
}

impl Case {
    pub fn name(&self) -> String {
        format!("{:?}/{}", self.sample, self.axes.name())
    }
}

/// 0 から `end_ms` を過ぎる最初の刻みまで、[`FRAME_MS`] 刻みのフレームの時刻（ミリ秒）。
pub fn frames_until(end_ms: u32) -> Vec<u32> {
    (0..=end_ms.div_ceil(FRAME_MS))
        .map(|i| i * FRAME_MS)
        .collect()
}

/// `t` 以後の最初のフレームの時刻。
pub fn first_frame_at_or_after(t: u32) -> u32 {
    t.div_ceil(FRAME_MS) * FRAME_MS
}

/// 押し出しの時刻 `pushed_ms` から `now_ms` のフレームの、押し出された行の不透明度（薄れ切っていれば `None`）。
pub fn opacity(now_ms: u32, pushed_ms: u32, length_ms: u32) -> Option<f32> {
    let elapsed = f64::from(now_ms) - f64::from(pushed_ms);
    if elapsed < 0.0 {
        return Some(1.0);
    }
    (elapsed < f64::from(length_ms)).then(|| (1.0 - elapsed / f64::from(length_ms)) as f32)
}

/// 台本を時刻を進めながら積む（`at` は次の合図のミリ秒）。
#[derive(Default)]
pub struct Script {
    pub at: u32,
    pub cues: Vec<TalkCue>,
}

impl Script {
    pub fn push(&mut self, command: CueCommand) {
        self.cues.push(cue("0", ms(self.at), command, ms(0)));
    }

    pub fn tag(&mut self, tokens: &[&str]) {
        let tokens = tokens.iter().map(|t| (*t).to_owned()).collect();
        self.push(CueCommand::command_carrier(FONT_TAG_CARRIER, tokens));
    }

    /// 字を [`GLYPH_MS`] おきに 1 つずつ出す。
    pub fn text(&mut self, text: &str) {
        self.cues.push(cue(
            "0",
            ms(self.at),
            CueCommand::Text(text.to_owned()),
            ms(GLYPH_MS),
        ));
        self.at += GLYPH_MS * text.chars().count() as u32;
    }

    pub fn newline(&mut self) {
        self.push(CueCommand::NewLine { ratio: 1.0 });
    }

    pub fn choice(&mut self, id: &str, text: &str) {
        self.push(CueCommand::Choice {
            id: id.to_owned(),
            text: text.to_owned(),
            references: Vec::new(),
        });
        self.at += GLYPH_MS;
    }
}

/// 1 つの押し出しの薄れのキーの値で同じ台本を描く文字の層。
pub struct Scene {
    pub rt: TextLayerRuntime,
    pub place: PlaceKey,
    /// 箱のときのシェルの表示層。
    presenter: Option<EmoPresenter>,
}

impl Scene {
    fn balloon(world: &mut World, axes: &Axes, body: &str) -> Scene {
        let model = parse_str(body, None);
        let physical = (
            (IMAGE.0 as f32 * axes.scale).round() as u32,
            (IMAGE.1 as f32 * axes.scale).round() as u32,
        );
        let (window, slot) = spawn_reserved_slot(world);
        let actor = ActorKey::from("0");
        let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
        rt.register_actor(
            actor.clone(),
            TextSlotBinding::new(slot, window, axes.scale, physical, IMAGE),
            ResolvedBalloonText::resolve(&model, IMAGE),
        );
        Scene {
            rt,
            place: PlaceKey::balloon(&actor),
            presenter: None,
        }
    }

    fn boxed(world: &mut World, axes: &Axes, body: &str) -> Scene {
        let dpi = (96.0 * axes.scale).round() as u16;
        let window = world
            .spawn((DPI::from_dpi(dpi, dpi), wintf::ecs::Window::default()))
            .id();
        let (w, h) = IMAGE;
        let (emo_world, atlas) = build_assets(w, h, vec![0x80; (w * h * 4) as usize]);
        let mut presenter = EmoPresenter::new();
        presenter.attach_target(TargetId(0), window, emo_world, atlas, 96);
        show_surface(&mut presenter, world, TargetId(0));

        let shell = format!(
            "balloon.{BOX_NAME}\n{{\nsize,{w},{h}\n{body}}}\nsurface{SURFACE_ID}\n{{\nelement0,overlay,p.png,0,0\nelement1,balloon,{BOX_NAME},0,0\n}}\n"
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

    /// 文字の面の読み戻し（上がった子孫を重ねた premultiplied BGRA）。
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

/// 同じ台本を、押し出しの薄れのキーの値ごとの場面で 1 つの世界に並べ、同じ時刻へ揃えて描く台。
pub struct Bench {
    pub world: World,
    pub scenes: Vec<Scene>,
}

impl Bench {
    /// 見本の台本で、`values` の値ごとに場面を作る（`None` はキーを書かない）。
    pub fn new(case: &Case, values: &[Option<&str>]) -> Bench {
        Bench::with_script(
            &case.axes,
            case.sample.font(),
            "",
            &case.sample.script(),
            values,
        )
    }

    /// 見本の組の外の台本と、バルーンの定義に足す行 `extra`（`text_reveal` など・各行の末尾に改行）で、
    /// [`Self::new`] と同じ台を作る。
    pub fn with_script(
        axes: &Axes,
        font: &str,
        extra: &str,
        script: &Script,
        values: &[Option<&str>],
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
        let scenes = values
            .iter()
            .map(|value| {
                let body = axes.body(font, extra, *value);
                let mut scene = match axes.place {
                    Place::Balloon => Scene::balloon(&mut world, axes, &body),
                    Place::Box => Scene::boxed(&mut world, axes, &body),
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

    /// 全部の場面を時刻 `t`（ミリ秒）へ進めて提示し、描画の係を 1 回回してその回の記録を返す。
    pub fn advance(&mut self, t: u32) -> Vec<CapturedEvent> {
        set_frame_time(&mut self.world, TimePoint::ZERO + ms(t));
        for scene in &mut self.scenes {
            scene.present(&mut self.world, t);
        }
        render_frame(&mut self.world)
    }

    /// 場面ごとの読み戻し。
    pub fn read_all(&self) -> Vec<Vec<u8>> {
        self.scenes.iter().map(|s| s.read(&self.world)).collect()
    }

    /// `frames` の時刻ごとに進めて、場面ごとの読み戻しを控える。
    pub fn record(&mut self, frames: &[u32]) -> Vec<Frame> {
        frames
            .iter()
            .map(|&t| {
                let events = self.advance(t);
                Frame {
                    t,
                    reads: self.read_all(),
                    events,
                }
            })
            .collect()
    }
}

/// 1 フレームの、場面ごとの読み戻しと描画の係の記録（`[surface_promotion] activated` などで相を読む）。
pub struct Frame {
    pub t: u32,
    pub reads: Vec<Vec<u8>>,
    pub events: Vec<CapturedEvent>,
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

/// 1 階調より大きく違う成分の数。長さが違えば大きいほうの成分数を全部違うと数える。
pub fn beyond_one_level(a: &[u8], b: &[u8]) -> usize {
    if a.len() != b.len() {
        return a.len().max(b.len());
    }
    a.iter().zip(b).filter(|(x, y)| x.abs_diff(**y) > 1).count()
}

/// premultiplied BGRA の `front` の奥に、`back` に不透明度 `opacity` を掛けた画素を重ねた答え。
pub fn under(front: &[u8], back: &[u8], opacity: f32) -> Vec<u8> {
    assert_eq!(front.len(), back.len(), "同じ大きさの面");
    let mut out = Vec::with_capacity(front.len());
    for (f, b) in front.as_chunks::<4>().0.iter().zip(back.as_chunks::<4>().0) {
        let rest = 1.0 - f32::from(f[3]) / 255.0;
        for c in 0..4 {
            let v = f32::from(f[c]) + f32::from(b[c]) * opacity * rest;
            out.push(v.round().clamp(0.0, 255.0) as u8);
        }
    }
    out
}
