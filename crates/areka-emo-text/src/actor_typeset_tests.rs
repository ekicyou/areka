//! 禁則・ぶら下げの計画を、本番と同じ経路で流した台詞の行の並べ方へつなぐ検査。
//!
//! 台本の流し方と判定の関数は `actor_lookahead_tests.rs` のものを使う。GPU の資源は使わない。

use std::time::{Duration, Instant};

use areka_parsers::balloon::{BalloonModel, parse_str};
use dola::TimeSpan;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::ms;

use super::TextSlotBinding;
use super::held::receive_msg;
use super::lookahead_tests::{
    ANCHOR, Delivery, EMO2_BOOT_TALK, Rig, Stage, Talk, cells, reveal_violations, rows_of, show,
    walk_injecting, walk_with, warns,
};
use super::test_support::{
    balloon, box_layout, box_name, capture_checked, fake_resolver, pump_until_idle,
};
use crate::layout::PositionedLine;
use crate::place::{PlaceKey, TextPlace};
use crate::sink::TextMsg;
use crate::state::TextItem;

const KERO: &str = "1";

/// 折り返し基準は全角 7 字（150）、絶対上限は全角 9 字（190）。
const IMAGE: (u32, u32) = (190, 200);
const BALLOON: &str = "origin.x,0\norigin.y,0\nwordwrappoint.x,150\nfont.height,20\n";

const NEW_PATH: &str = "禁則・ぶら下げで区間の全文を使えない";
const OLD_PATH: &str =
    "文節の折り返しで区間の全文を使えない——届いた字だけで区切って配置する（修正前の動き）";

pub(super) const CHAR: &str = "budoux_newline,0\n";
const PHRASE: &str = "budoux_newline,1\n";

/// 行の組み方のキーを書いていないバルーン。
fn plain(wrap: &str) -> BalloonModel {
    parse_str(&format!("{BALLOON}{wrap}"), None)
}

pub(super) fn definition(wrap: &str, line_break: &str, hanging: &str) -> String {
    format!("{BALLOON}{wrap}line_break,{line_break}\nhanging_punctuation,{hanging}\n")
}

fn model(wrap: &str, line_break: &str, hanging: &str) -> BalloonModel {
    parse_str(&definition(wrap, line_break, hanging), None)
}

fn walk(script: &str, model: &BalloonModel, delivery: Delivery) -> Vec<Stage> {
    walk_with(script, KERO, model, IMAGE, delivery)
}

fn last(stages: &[Stage]) -> Vec<String> {
    show(&stages.last().expect("段階がある").rows)
}

/// 捕捉窓の中の全部の WARN の（文, 欄 `reason`）。
fn noted<R>(f: impl FnOnce() -> R) -> (R, Vec<(String, String)>) {
    let (value, events) = capture_checked(f);
    let notes = warns(&events)
        .iter()
        .map(|e| {
            let reason = e.field_str("reason").unwrap_or("（欄 reason なし）");
            (e.message().to_owned(), reason.to_owned())
        })
        .collect();
    (value, notes)
}

fn note(message: &str, reason: &str) -> (String, String) {
    (message.to_owned(), reason.to_owned())
}

/// 装着した場所を、同じ結線のまま別のバルーンの定義へ替える口（面の切り替え・バルーンの切り替え）。
#[derive(Clone, Copy, Debug)]
enum Switch {
    Surface,
    Balloon,
}

fn switch(rig: &Rig, place: &PlaceKey, how: Switch, model: &BalloonModel) {
    let mut rt = rig.runtime.borrow_mut();
    let binding = rt.routing[place];
    match how {
        Switch::Surface => assert!(rt.refresh_actor_binding(&place.actor, binding, model)),
        Switch::Balloon => rt.register_actor_binding(place.actor.clone(), binding, model),
    }
}

/// `emo2` の初回起動トークの行（基準は全角 7 字）。隣り合う設定は違う行になる。
const BOOT_ROWS: [(&str, &str, &str, &[&str]); 5] = [
    (
        PHRASE,
        "normal",
        "none",
        &["イイジャ", "ン！‥‥", "ええと、"],
    ),
    (CHAR, "normal", "none", &["イイジャ", "ン！‥‥ええ", "と、"]),
    (CHAR, "loose", "none", &["イイジャン！‥", "‥ええと、"]),
    (CHAR, "normal", "allow-end", &["イイジャ", "ン！‥‥ええと、"]),
    (
        PHRASE,
        "anywhere",
        "allow-end",
        &["イイジャン！", "‥‥ええと、"],
    ),
];

#[test]
fn full_text_decides_the_rows_from_the_first_glyph_in_both_wraps() {
    for (wrap, line_break, hanging, want) in BOOT_ROWS {
        let model = model(wrap, line_break, hanging);
        let (stages, notes) = noted(|| walk(EMO2_BOOT_TALK, &model, Delivery::Staged));
        let case = format!("{wrap}{line_break} {hanging}");
        assert_eq!(last(&stages), want, "{case}");
        assert_eq!(reveal_violations(&stages), Vec::<String>::new(), "{case}");
        assert_eq!(notes, [], "{case}");
    }
}

/// `line_break` が既定でも、ぶら下げだけで新しい計画を使う。
#[test]
fn hanging_alone_uses_the_new_plan() {
    const TALK: &str = "\\1あいうえおかき\\_w[100]、く";
    let hung = walk(
        TALK,
        &model(CHAR, "anywhere", "allow-end"),
        Delivery::Staged,
    );
    assert_eq!(last(&hung), ["あいうえおかき、", "く"]);
    let old = walk(TALK, &plain(CHAR), Delivery::Staged);
    assert_eq!(last(&old), ["あいうえおかき", "、く"]);
}

#[test]
fn without_the_full_text_arrived_glyphs_are_planned_and_noted_once() {
    for wrap in [PHRASE, CHAR] {
        let model = model(wrap, "normal", "none");
        let full = walk(EMO2_BOOT_TALK, &model, Delivery::Staged);
        let (stages, notes) = noted(|| walk(EMO2_BOOT_TALK, &model, Delivery::WithoutPreview));
        assert_eq!(notes, [note(NEW_PATH, "先渡しが無い")], "{wrap}");
        assert_eq!(last(&stages), last(&full), "{wrap}: 出終われば同じ行");
        let counts = |stages: &[Stage]| -> Vec<usize> {
            stages.iter().map(|s| cells(&s.rows).len()).collect()
        };
        assert_eq!(counts(&stages), counts(&full), "{wrap}: 見える字の数");
        assert!(
            stages.iter().any(|s| show(&s.rows) == ["イイジャン！"]),
            "{wrap}: 後ろの字を知らない間は 1 行に置く: {:?}",
            rows_of(&stages)
        );
    }
}

#[test]
fn each_section_without_the_full_text_is_noted_once() {
    let script = format!("{EMO2_BOOT_TALK}\\_w[300]\\cあい\\_w[100]うえ");
    let model = model(CHAR, "normal", "none");
    let (_, notes) = noted(|| walk(&script, &model, Delivery::WithoutPreview));
    assert_eq!(notes, vec![note(NEW_PATH, "先渡しが無い"); 2]);
}

#[test]
fn a_stray_cue_is_noted_once_and_loses_no_glyph() {
    for wrap in [PHRASE, CHAR] {
        let model = model(wrap, "normal", "none");
        let run = |delivery| {
            let stray = Some((1, CueCommand::Text("ね".to_owned())));
            walk_injecting(EMO2_BOOT_TALK, KERO, &model, IMAGE, delivery, stray)
        };
        let (stages, notes) = noted(|| run(Delivery::Staged));
        assert_eq!(
            notes,
            [note(NEW_PATH, "届いた字が先渡しと食い違う")],
            "{wrap}"
        );
        assert_eq!(last(&stages).concat(), "イイジャン！ね‥‥ええと、", "{wrap}");
        let arrived = run(Delivery::WithoutPreview);
        assert_eq!(last(&stages), last(&arrived), "{wrap}");
    }
}

/// 先渡しの列が捨てられて全文だけが残ったまま設定が変わると、全文の計画を作り直す。
/// 同じ設定の間は 1 度しか作らない。
#[test]
fn a_changed_setting_rebuilds_the_plan_of_the_kept_full_text() {
    let place = balloon(KERO);
    let mut rig = Rig::new();
    rig.attach(KERO, &plain(CHAR), IMAGE);
    let mut talk = rig.play(EMO2_BOOT_TALK, ANCHOR, Delivery::Staged);
    let end = *talk.times.last().expect("時刻がある");
    talk.tick(end);
    rig.emit(TalkCue::scheduled(
        ANCHOR,
        end,
        ActorKey::from("0"),
        CueCommand::Text("ね".to_owned()),
        TimeSpan::ZERO,
    ));
    rig.rows(&place, talk.at(end));
    assert!(
        rig.runtime.borrow().lookahead.talk.upcoming.is_none(),
        "前提: 先渡しの列は捨てられた"
    );

    let ((), notes) = noted(|| {
        for (built, (wrap, line_break, hanging, want)) in (1..).zip(BOOT_ROWS) {
            let model = model(wrap, line_break, hanging);
            switch(&rig, &place, Switch::Surface, &model);
            for _ in 0..2 {
                let rows = show(&rig.rows(&place, talk.at(end)));
                assert_eq!(rows, want, "{wrap}{line_break} {hanging}");
            }
            assert_eq!(rig.runtime.borrow().lookahead.typeset_runs(&place), built);
        }
    });
    assert_eq!(notes, [], "全文は残っている");
}

/// 記録済みの印は 2 つの経路で共有し、設定が変わっても同じ区間を記録し直さない。
#[test]
fn both_paths_share_the_noted_mark() {
    let place = balloon(KERO);
    let plain = plain(PHRASE);
    let normal = model(PHRASE, "normal", "none");
    for (first, second, message) in [(&plain, &normal, OLD_PATH), (&normal, &plain, NEW_PATH)] {
        let ((), notes) = noted(|| {
            let mut rig = Rig::new();
            rig.attach(KERO, first, IMAGE);
            let mut talk = rig.play(EMO2_BOOT_TALK, ANCHOR, Delivery::WithoutPreview);
            let end = *talk.times.last().expect("時刻がある");
            talk.tick(end);
            rig.rows(&place, talk.at(end));
            switch(&rig, &place, Switch::Surface, second);
            rig.rows(&place, talk.at(end));
        });
        assert_eq!(notes, [note(message, "先渡しが無い")]);
    }
}

/// 話の途中で有効な値が変わると、出ている字を新しい値で折り返し直し、その後は動かさない。
#[test]
fn switching_the_balloon_rewraps_the_text_on_screen() {
    let place = balloon(KERO);
    for how in [Switch::Surface, Switch::Balloon] {
        for wrap in [PHRASE, CHAR] {
            let (plain, normal) = (plain(wrap), model(wrap, "normal", "none"));
            let mut rig = Rig::new();
            rig.attach(KERO, &plain, IMAGE);
            let mut talk = rig.play(EMO2_BOOT_TALK, ANCHOR, Delivery::Staged);
            let times = talk.times.clone();
            for &t in &times[..2] {
                talk.tick(t);
            }
            let on_screen = |rig: &Rig| show(&rig.rows(&place, ANCHOR + times[1]));
            assert_eq!(on_screen(&rig), ["イイジャン！"], "{how:?} {wrap}");
            switch(&rig, &place, how, &normal);
            assert_eq!(on_screen(&rig), ["イイジャ", "ン！"], "{how:?} {wrap}");
            switch(&rig, &place, how, &plain);
            assert_eq!(on_screen(&rig), ["イイジャン！"], "{how:?} {wrap}");
            switch(&rig, &place, how, &normal);

            let stages: Vec<Stage> = times[1..]
                .iter()
                .map(|&time| {
                    talk.tick(time);
                    let rows = rig.rows(&place, talk.at(time));
                    Stage { time, rows }
                })
                .collect();
            assert_eq!(reveal_violations(&stages), Vec::<String>::new());
            let whole = walk(EMO2_BOOT_TALK, &normal, Delivery::Staged);
            assert_eq!(last(&stages), last(&whole), "{how:?} {wrap}");
        }
    }
}

/// 既定の値を書いたバルーンは、書いていないバルーンと同じ経路を通り、同じ行になる。
#[test]
fn default_values_keep_the_old_plans() {
    for (wrap, want, notes_without_preview) in [
        (
            PHRASE,
            ["イイジャン！", "‥‥ええと、"],
            &[note(OLD_PATH, "先渡しが無い")][..],
        ),
        (CHAR, ["イイジャン！‥", "‥ええと、"], &[]),
    ] {
        for model in [plain(wrap), model(wrap, "anywhere", "none")] {
            let (staged, notes) = noted(|| walk(EMO2_BOOT_TALK, &model, Delivery::Staged));
            assert_eq!(last(&staged), want);
            assert_eq!(notes, []);
            let (dropped, notes) = noted(|| walk(EMO2_BOOT_TALK, &model, Delivery::WithoutPreview));
            assert_eq!(last(&dropped), want);
            assert_eq!(notes, notes_without_preview, "{wrap}");
        }
    }
}

/// 見えている字 1 つの（行, 行内の位置, 行の左端と上端, 字）。
type Shown = (usize, f32, (f32, f32), String);

fn shown(lines: &[PositionedLine]) -> Vec<Shown> {
    let glyphs = lines.iter().enumerate().flat_map(|(line, l)| {
        let corner = (l.rect.left, l.rect.top);
        let glyphs = l.glyphs.iter();
        glyphs.map(move |g| (line, g.inline_pos, corner, g.text.to_string()))
    });
    glyphs.collect()
}

/// 1 字の間隔（50 ミリ秒）より細かい時刻の刻み。
const FRAME: u32 = 25;

/// 場所ごとの、フレームごとに見えている字の列と、行の並べ方 1 回にかかった最大の時間。
struct Seen {
    places: Vec<Vec<Vec<Shown>>>,
    slowest: Duration,
}

impl Seen {
    /// どの場所のどの字も、最初に出た所が出終わったときの所と同じ。
    fn assert_still(&self, case: &str) {
        for frames in &self.places {
            let whole = frames.last().expect("フレームがある");
            let mut shown = 0;
            for frame in frames {
                assert!(
                    frame.len() >= shown && whole.starts_with(frame),
                    "{case}: 出ている字が動いた\n{frame:?}\n出終わったとき\n{whole:?}"
                );
                shown = frame.len();
            }
        }
    }

    fn last_rows(&self, place: usize) -> Vec<String> {
        rows(self.places[place].last().expect("フレームがある"))
    }
}

fn rows(frame: &[Shown]) -> Vec<String> {
    let lines = frame.last().map_or(0, |glyph| glyph.0 + 1);
    let mut rows = vec![String::new(); lines];
    for (line, _, _, text) in frame {
        rows[*line].push_str(text);
    }
    rows
}

fn joined(frame: &[Shown]) -> String {
    frame.iter().map(|glyph| glyph.3.as_str()).collect()
}

/// 1 フレームずつ流す。`flows`（時刻・絵の番号）は、同じ時刻の台本の合図の後に当てるパラレルの流れの `\s`。
fn watch(rig: &mut Rig, talk: &mut Talk, places: &[PlaceKey], flows: &[(u32, &str)]) -> Seen {
    let main = ActorKey::from("0");
    let slot = rig.world.spawn_empty().id();
    let window = rig.world.spawn_empty().id();
    let shell = TextSlotBinding::new(slot, window, 1.0, (400, 400), (400, 400));
    let mut seen = Seen {
        places: vec![Vec::new(); places.len()],
        slowest: Duration::ZERO,
    };
    let end = talk.times.last().expect("合図がある").as_ticks() / ms(1).as_ticks();
    for t in (0..=end as u32 + FRAME).step_by(FRAME as usize) {
        let (time, now) = (ms(t), talk.at(ms(t)));
        talk.tick(time);
        for (_, key) in flows.iter().filter(|(at, _)| *at == t) {
            let key = (*key).to_owned();
            let command = CueCommand::Emote { key };
            let cue = TalkCue::scheduled(ANCHOR, time, main.clone(), command, TimeSpan::ZERO);
            assert!(receive_msg(&rig.runtime, TextMsg::ParallelSurface(cue)).is_ok());
        }
        {
            let mut rt = rig.runtime.borrow_mut();
            rt.advance(now);
            rt.sync_box_bindings(&mut rig.world, &[(main.clone(), Some((shell, BOTH_BOXES)))]);
        }
        for (frames, place) in seen.places.iter_mut().zip(places) {
            let began = Instant::now();
            let lines = rig.lines(place, now);
            seen.slowest = seen.slowest.max(began.elapsed());
            frames.push(shown(&lines));
        }
    }
    seen
}

/// 相方側だけの台本を流す。
fn watch_kero(script: &str, model: &BalloonModel, image: (u32, u32), delivery: Delivery) -> Seen {
    let mut rig = Rig::new();
    rig.attach(KERO, model, image);
    let mut talk = rig.play(script, ANCHOR, delivery);
    watch(&mut rig, &mut talk, &[balloon(KERO)], &[])
}

/// 2 つの箱を持ち、台本では使わない絵。同期にはいつもこれを渡し、両方の箱を登録したままにする。
const BOTH_BOXES: u32 = 5;

/// 絵 0 に箱 a だけ、絵 1 に大きさの違う箱 b だけを置き、2 つの箱の場所を返す（絵 4 は箱を持たない）。
fn put_boxes(rig: &mut Rig, a: &str, b: &str) -> [PlaceKey; 2] {
    let layout = box_layout(&format!(
        "balloon.a\n{{\nsize,190,200\n{a}}}\nballoon.b\n{{\nsize,150,200\n{b}}}\n\
         surface0\n{{\nelement1,balloon,a,0,0\n}}\n\
         surface1\n{{\nelement1,balloon,b,0,0\n}}\n\
         surface{BOTH_BOXES}\n{{\nelement1,balloon,a,0,0\nelement2,balloon,b,200,0\n}}\n"
    ));
    let places = ["a", "b"].map(|name| PlaceKey {
        actor: ActorKey::from("0"),
        place: TextPlace::Box(box_name(&layout, BOTH_BOXES, name)),
    });
    let mut rt = rig.runtime.borrow_mut();
    rt.set_box_layout(&mut rig.world, layout, fake_resolver(), vec![]);
    places
}

/// 行内軸が全角 9 字の幅で、最初の字から最後の字まで 1 字ずつ、決まった行と位置に出る。
/// 行送りは 22（字 20 ＋ 行間 2）で、縦書きの `vertical_rl` は右の端から左へ進む。
#[test]
fn every_glyph_of_the_boot_talk_appears_where_it_stays() {
    type Corners = [(f32, f32); 2];
    let modes: [(&str, u32, (u32, u32), Corners); 3] = [
        ("horizontal_tb", 0, (190, 200), [(0.0, 0.0), (0.0, 22.0)]),
        ("vertical_rl", 200, (200, 190), [(180.0, 0.0), (158.0, 0.0)]),
        ("vertical_lr", 0, (200, 190), [(0.0, 0.0), (22.0, 0.0)]),
    ];
    for (mode, x, image, corners) in modes {
        for (line_break, want) in [
            ("anywhere", ["イイジャン！", "‥‥ええと、"]),
            ("normal", ["イイジャン！‥‥", "ええと、"]),
        ] {
            let case = format!("{mode} {line_break}");
            let definition = format!(
                "origin.x,{x}\norigin.y,0\nfont.height,20\nwriting_mode,{mode}\n\
                 {PHRASE}line_break,{line_break}\n"
            );
            let model = parse_str(&definition, None);
            let seen = watch_kero(EMO2_BOOT_TALK, &model, image, Delivery::Staged);
            seen.assert_still(&case);
            let frames = &seen.places[0];
            let rows = want.iter().zip(corners).enumerate();
            let want_places: Vec<Shown> = rows
                .flat_map(|(line, (row, corner))| {
                    let glyphs = row.chars().enumerate();
                    glyphs.map(move |(at, c)| (line, (at * 20) as f32, corner, c.to_string()))
                })
                .collect();
            assert_eq!(frames.last(), Some(&want_places), "{case}");
            let mut counts: Vec<_> = frames.iter().map(Vec::len).collect();
            counts.dedup();
            assert_eq!(counts, Vec::from_iter(1..=12), "{case}: 1 字ずつ見た");
        }
    }
}

/// 句点が届く前に台詞を止め、`\C` で書き足しても、残った字は行も位置も動かない。
/// `。` だけなら基準の外へぶら下がるので `気` は 1 行目に、`。」` なら入らないので 2 行目に在る。
#[test]
fn text_added_after_a_talk_cut_before_its_full_stop_moves_no_kept_glyph() {
    let place = balloon(KERO);
    for (wrap, rest, kept, end) in [
        (
            CHAR,
            "。",
            &["今日はいい天気"][..],
            ["今日はいい天気", "はい"],
        ),
        (
            PHRASE,
            "。",
            &["今日はいい天気"],
            ["今日はいい天気", "はい"],
        ),
        (
            CHAR,
            "。」",
            &["今日はいい天", "気"],
            ["今日はいい天", "気はい"],
        ),
        (
            PHRASE,
            "。」",
            &["今日は", "いい天気"],
            ["今日は", "いい天気はい"],
        ),
    ] {
        let case = format!("{wrap}{rest}");
        let ((), notes) = noted(|| {
            let mut rig = Rig::new();
            rig.attach(KERO, &model(wrap, "normal", "allow-end"), IMAGE);
            let script = format!("\\1今日はいい天気\\_w[500]{rest}");
            let mut talk = rig.play(&script, ANCHOR, Delivery::Staged);
            for t in (0..=400).step_by(FRAME as usize) {
                talk.tick(ms(t));
                rig.lines(&place, talk.at(ms(t)));
            }
            let before = shown(&rig.lines(&place, talk.at(ms(400))));
            assert_eq!(rows(&before), kept, "{case}: 前提: 止めた所");
            assert_eq!(
                rig.runtime.borrow().glyphs_at(&place),
                7,
                "{case}: 前提: `{rest}` は届いていない"
            );
            drop(talk);
            pump_until_idle();

            let mut next = rig.play("\\C\\1はい", ANCHOR + ms(50_000), Delivery::Staged);
            let waiting = shown(&rig.lines(&place, next.at(TimeSpan::ZERO)));
            assert_eq!(waiting, before, "{case}: 合図が届くまで");
            let seen = watch(&mut rig, &mut next, std::slice::from_ref(&place), &[]);
            for frame in &seen.places[0] {
                assert!(
                    frame.starts_with(&before),
                    "{case}: 残った字が動いた\n{before:?}\n{frame:?}"
                );
            }
            seen.assert_still(&case);
            assert_eq!(seen.last_rows(0), end, "{case}");

            let rt = rig.runtime.borrow();
            assert_eq!(rt.talk_openings().appends, 1, "{case}");
            let state = rt.state().place_state(&place).expect("場所がある");
            let tails: Vec<String> = state
                .items()
                .iter()
                .filter_map(|item| match item {
                    TextItem::Seam { tail } => Some(tail.iter().map(|(text, _)| &**text).collect()),
                    _ => None,
                })
                .collect();
            assert_eq!(tails, [rest], "{case}: 届かなかった字が境目に残る");
        });
        assert_eq!(notes, [], "{case}");
    }
}

/// 字の出る時刻は、どの設定でも、全文を知らせても知らせなくても、設定の無いバルーンと同じ。字は欠けない。
#[test]
fn settings_change_neither_the_times_nor_the_glyphs() {
    // 1 行目の後ろの 2 つ目の空白は表示されず、2 行目の `、` はぶら下がる。
    const SPACED: &str = "\\1あいうえおか\\_w[100]き  くけこさ\\_w[100]しす、\\_w[50]せそ。";
    let spaced = watch_kero(
        SPACED,
        &model(CHAR, "normal", "allow-end"),
        IMAGE,
        Delivery::Staged,
    );
    assert_eq!(
        spaced.last_rows(0),
        ["あいうえおかき ", "くけこさしす、", "せそ。"]
    );

    let glyphs = |frame: &Vec<Shown>| (frame.len(), joined(frame).replace(' ', ""));
    for script in [EMO2_BOOT_TALK, SPACED] {
        for (wrap, line_break, hanging, _) in BOOT_ROWS {
            let old = watch_kero(script, &plain(wrap), IMAGE, Delivery::Staged);
            let model = model(wrap, line_break, hanging);
            for delivery in [Delivery::Staged, Delivery::WithoutPreview] {
                let case = format!("{script} {wrap}{line_break} {hanging} {delivery:?}");
                let (new, notes) = noted(|| watch_kero(script, &model, IMAGE, delivery));
                if delivery == Delivery::Staged {
                    new.assert_still(&case);
                    assert_eq!(notes, [], "{case}");
                } else {
                    assert_eq!(notes, [note(NEW_PATH, "先渡しが無い")], "{case}");
                }
                for (t, (new, old)) in new.places[0].iter().zip(&old.places[0]).enumerate() {
                    assert_eq!(glyphs(new), glyphs(old), "{case} {t}");
                }
            }
        }
    }
}

/// 本体側・相方側・シェル内バルーンが別々の設定で同時に話しても、それぞれの設定の行になる。
#[test]
fn three_places_with_different_settings_do_not_mix() {
    let mut script = String::new();
    for (part, wait) in [
        ("イイジャン！", 450),
        ("‥", 150),
        ("‥", 150),
        ("ええと、", 150),
    ] {
        for to in ["\\0\\s[4]", "\\1", "\\0\\s[0]"] {
            script.push_str(&format!("{to}{part}\\_w[{wait}]"));
        }
    }
    // 行がどれも違う 3 つ。
    let settings = [BOOT_ROWS[0], BOOT_ROWS[2], BOOT_ROWS[3]];
    for shift in 0..settings.len() {
        let of = |place: usize| settings[(place + shift) % settings.len()];
        for delivery in [Delivery::Staged, Delivery::WithoutPreview] {
            let case = format!("{shift} {delivery:?}");
            let (seen, notes) = noted(|| {
                let mut rig = Rig::new();
                for (place, actor) in ["0", KERO].into_iter().enumerate() {
                    let (wrap, line_break, hanging, _) = of(place);
                    rig.attach(actor, &model(wrap, line_break, hanging), IMAGE);
                }
                let (wrap, line_break, hanging, _) = of(2);
                let a = definition(wrap, line_break, hanging);
                let [a, _] = put_boxes(&mut rig, &a, BALLOON);
                let mut talk = rig.play(&script, ANCHOR, delivery);
                watch(&mut rig, &mut talk, &[balloon("0"), balloon(KERO), a], &[])
            });
            for place in 0..settings.len() {
                assert_eq!(seen.last_rows(place), of(place).3, "{case} {place}");
            }
            if delivery == Delivery::Staged {
                seen.assert_still(&case);
                assert_eq!(notes, [], "{case}");
            } else {
                let once_each = vec![note(NEW_PATH, "先渡しが無い"); settings.len()];
                assert_eq!(notes, once_each, "{case}");
            }
        }
    }
}

/// 話の途中にパラレルの流れの `\s` で字の行き先が替わっても、戻っても、見えている字は動かない。
#[test]
fn a_flow_surface_in_mid_talk_moves_no_shown_glyph() {
    // `ね。` の `。` は基準の外へぶら下がる。`ね` の後で行き先が替わっても `ね` は 1 行目に残る。
    // 箱には先に `今日はいい天気` が出ていて、移って来た字がその後ろへ続く。
    const TALK: &str = "いい天気ですね。彼は、「コーヒー。」と言う。イイジャン！\\_w[100]‥\\_w[50]‥\\_w[50]ええと、いい天\\_w[50]気です。 明日も、晴れ。";
    for wrap in [PHRASE, CHAR] {
        let definition = definition(wrap, "normal", "allow-end");
        let run = |flows: &[(u32, &str)]| {
            let mut rig = Rig::new();
            rig.attach("0", &model(wrap, "normal", "allow-end"), IMAGE);
            let [a, _] = put_boxes(&mut rig, &definition, &definition);
            let mut talk = rig.play(
                &format!("\\0\\s[0]今日はいい天気\\s[4]{TALK}"),
                ANCHOR,
                Delivery::Staged,
            );
            watch(&mut rig, &mut talk, &[balloon("0"), a], flows)
        };
        let whole = run(&[]);
        assert_eq!(whole.last_rows(0)[0], "いい天気ですね。", "{wrap}");
        let count = |seen: &Seen| -> usize {
            let last = seen.places.iter().filter_map(|frames| frames.last());
            last.map(Vec::len).sum()
        };
        // 箱の 7 字が出て、行き先が普通のバルーンになった後（350 ミリ秒から）。
        for at in (350 + FRAME..2_600).step_by(50) {
            for back in [None, Some(at + 150), Some(at + 400)] {
                let mut flows = vec![(at, "0")];
                flows.extend(back.map(|back| (back, "4")));
                let case = format!("{wrap}{flows:?}");
                let (seen, notes) = noted(|| run(&flows));
                seen.assert_still(&case);
                assert_eq!(notes, [], "{case}");
                assert_eq!(count(&seen), count(&whole), "{case}");
                let in_box = |seen: &Seen| seen.last_rows(1).concat().chars().count();
                assert!(
                    in_box(&seen) > in_box(&whole),
                    "{case}: 残りの字が箱へ移った"
                );
            }
        }
    }
}

/// 改行の無い `length` 字の間に、大きさの違う箱の絵を `trips` 往復し、切り替えのたびに残りの字を移す。
fn round_trips(setting: &str, length: usize, trips: u32) -> Seen {
    let sentence = "今日はとても良い天気なので、公園まで散歩に行きました。「帰りに本屋へ寄って、コーヒーを飲む。」‥‥ええと、";
    let text: String = sentence.chars().cycle().take(length).collect();
    let mut rig = Rig::new();
    let a = format!("{BALLOON}{PHRASE}{setting}");
    let b = a.replace("wordwrappoint.x,150", "wordwrappoint.x,110");
    let boxes = put_boxes(&mut rig, &a, &b);
    let mut talk = rig.play(&format!("\\0\\s[0]{text}"), ANCHOR, Delivery::Staged);
    let every = length as u32 * 50 / (trips * 2 + 1) / FRAME * FRAME;
    let flows: Vec<_> = (0..trips * 2)
        .map(|n| ((n + 1) * every, ["1", "0"][n as usize % 2]))
        .collect();
    let seen = watch(&mut rig, &mut talk, &boxes, &flows);
    let moves = rig.runtime.borrow().state().cuts();
    assert_eq!(moves, u64::from(trips) * 2, "どの切り替えでも字が移った");
    seen.assert_still(setting);
    let last = seen.places.iter().filter_map(|frames| frames.last());
    let shown: usize = last.map(Vec::len).sum();
    assert_eq!(shown, length);
    seen
}

#[test]
fn round_trips_between_boxes_move_no_shown_glyph() {
    round_trips("line_break,normal\n", 120, 6);
}

/// 行の並べ方 1 回の最大の時間を出す（合否の線は無い）。
#[test]
#[ignore = "load: release で静かな機械で 1 度だけ測る"]
fn measure_the_slowest_wrap_of_a_long_talk() {
    for setting in ["", "line_break,normal\n"] {
        let slowest = round_trips(setting, 1_000, 50).slowest;
        println!(
            "slowest_wrap_ms={:.3} {setting:?}",
            slowest.as_secs_f64() * 1e3
        );
    }
}
