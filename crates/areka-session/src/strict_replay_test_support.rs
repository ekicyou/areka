//! 台本を strict で再生する支えと、その記録の読み。
//!
//! 実の走査（`parse_noted` → `compile_strict`）・覆い（`StrictTap`）・事実を入れた表情の受け口
//! （`SerikoSink`）・areka の判定・文字の層の受け手（`EmoTextSink`）を、`talk_handler` でテストの
//! スレッドの上に回す。文字の層の知らせは、名前つきの箱を持つ試しのサーフェスを載せた状態へ、
//! 受け手が送った知らせをこのスレッドの待ち行列で捌かせる（UI のスレッドも窓も使わない）。
//! 記録の捕捉は呼ぶ側が [`replay`] を包み、捕まえた出来事を 1 件ずつ [`Rec::read`] に渡す。
//! `Rec::read` は、出来事をログの履歴の下書き（`log_history::draft`）に通して読む。

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use areka_emo_compose::{EmoWorld, fold_boxes};
use areka_emo_text::actor::{TextLayerRuntime, spawn_emo_text};
use areka_emo_text::state::TextLayerConfig;
use areka_parsers::shell::{parse, parse_boxes};
use areka_sakura::strict::{RECORD_TARGET, StrictHooks};
use areka_sakura::{SakuraMsg, SystemVarSnapshot, talk_handler};
use areka_seriko::{
    BindResolver, MockSurfaceOutput, SerikoLoopConfig, SkinFacts, SurfaceResolver, spawn_seriko,
};
use areka_talk::{ChoiceWaiting, StartTalk, TalkDone, TalkId};
use bevy_ecs::world::World;
use dola::cue::{ActorKey, CueCommand, CueSink, TalkCue};
use tracing::Level;

use crate::log_history::{FieldText, Kind, draft};
use areka_runtime::shell_box_assets::ShellBoxAssets;
use areka_runtime::spine::pump_until_idle;
use areka_runtime::strict_judges::ArekaStrictJudges;

const GHOST: &str = "窓際のぱすたさん";

/// サーフェス 0 は箱 `a` を持つ。
const SHELL: &str = "\
balloon.a
{
size,100,50
}
surface0
{
element1,balloon,a,0,0
}
";

/// スコープ 0 の絵は 0・3（別名 `笑顔` は 3）、バルーンは 0。
fn aliases() -> BTreeMap<String, Vec<u32>> {
    BTreeMap::from([("笑顔".to_string(), vec![3])])
}
fn surface_ids() -> BTreeSet<u32> {
    BTreeSet::from([0, 3])
}
/// 再生が表情の受け口へ渡す事実。
pub fn facts() -> SkinFacts {
    SkinFacts::new(
        aliases(),
        BTreeMap::from([(0, surface_ids())]),
        BTreeMap::from([(0, BTreeSet::from([0]))]),
    )
}

/// 記録 1 件（下書きの本文を割った形）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rec {
    pub kind: String,
    pub start: usize,
    pub end: usize,
    pub message: String,
    pub text: String,
    pub point: String,
}

/// 本文 `<kind> <start>-<end> <message>: <text> point="<点>"` を割る。
fn split_body(body: &str) -> Rec {
    let bad = || -> ! { panic!("記録の本文の形でない: {body}") };
    let (kind, rest) = body.split_once(' ').unwrap_or_else(|| bad());
    let (range, rest) = rest.split_once(' ').unwrap_or_else(|| bad());
    let (start, end) = range.split_once('-').unwrap_or_else(|| bad());
    let (message, rest) = rest.split_once(": ").unwrap_or_else(|| bad());
    let (text, point) = rest.rsplit_once(" point=\"").unwrap_or_else(|| bad());
    Rec {
        kind: kind.into(),
        start: start.parse().unwrap_or_else(|_| bad()),
        end: end.parse().unwrap_or_else(|_| bad()),
        message: message.into(),
        text: text.into(),
        point: point.strip_suffix('"').unwrap_or_else(|| bad()).into(),
    }
}

impl Rec {
    /// `script` の再生中の出来事 1 件を、水準・出所・欄の列から読む。strict の記録でなければ `None`。
    pub fn read<'a>(
        script: &str,
        level: Level,
        target: &str,
        fields: impl IntoIterator<Item = FieldText<'a>>,
    ) -> Option<Rec> {
        if target != RECORD_TARGET {
            return None;
        }
        let d = draft(level, target, fields).expect("記録はエラーログの種別に当たる");
        // 記録の名は束ねに渡したゴースト名（`listed_ghost_name` で作る・areka-ghost の config が固定）。
        assert_eq!((d.kind, d.name.as_str()), (Kind::Error, GHOST), "{script}");
        Some(split_body(&d.body))
    }
}

/// 終わりと選択待ちの知らせの受け皿（中身は見ない）。
struct Notice;
impl From<TalkDone> for Notice {
    fn from(_: TalkDone) -> Self {
        Notice
    }
}
impl From<ChoiceWaiting> for Notice {
    fn from(_: ChoiceWaiting) -> Self {
        Notice
    }
}

/// 台本を strict で最後まで（選択肢で終わるなら選択待ちまで）再生する。
pub fn replay(script: &str) {
    // 文字の層: 名前つきの箱を持つサーフェス 0 を今のサーフェスにした状態。
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    let world = EmoWorld::build(&parse(SHELL));
    let (layout, _) = fold_boxes(&parse_boxes(SHELL), &BTreeMap::new(), &world);
    ShellBoxAssets {
        layout,
        aliases: aliases().into(),
        surface_ids: surface_ids(),
        ..ShellBoxAssets::default()
    }
    .hand_to(&mut runtime.borrow_mut(), &mut World::new());
    runtime.borrow_mut().apply_cue(&TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from("0"),
        CueCommand::Emote { key: "0".into() },
        dola::TimeSpan::ZERO,
    ));
    let (text, _drain) = spawn_emo_text(Rc::clone(&runtime));
    // 表情の受け口: 今のシェルとバルーンの事実を入れる。
    let (surface, _seriko) = spawn_seriko(
        SurfaceResolver::new(aliases()),
        areka_seriko::DefaultBinds::uniform(areka_emo_compose::BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    );
    surface.set_facts(facts());

    let sinks: Vec<Box<dyn CueSink + Send>> = vec![Box::new(surface), Box::new(text)];
    let (tx, _rx) = mpsc::channel::<Notice>();
    let hooks = StrictHooks {
        ghost: GHOST.into(),
        judges: Arc::new(ArekaStrictJudges::canonical()),
    };
    let mut handle = talk_handler(sinks, SystemVarSnapshot::default(), tx, Some(hooks));
    let start = StartTalk {
        strict: true,
        ..StartTalk::new(TalkId(1), script)
    };
    let mut flow = handle(SakuraMsg::Start(start));
    let mut t = dola::TimePoint::ZERO;
    while flow.is_continue() && t < dola::time::testing::at_ms(10_000_000_000) {
        flow = handle(SakuraMsg::Tick(t));
        t = t + dola::time::testing::ms(1_000_000_000);
    }
    // 受け手を落としてトークの終わりまで積み、文字の層が受け取った物をこのスレッドで全部当てる
    // （名前の形の `\b` の箱が無い知らせは当てる時に出る）。
    drop(handle);
    pump_until_idle();
    runtime.borrow_mut().advance(dola::TimePoint::MAX);
}
