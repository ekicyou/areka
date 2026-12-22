//! 合図を種類ごとに字の行き先と字の列へ当てる道を、`observe_cue` から刻みまで通す決定論テスト。
//!
//! シェルは面 0 が箱なし、面 10 に箱 `fuda`（element1）と `kami`（element2）。どちらの面も一番上に
//! `talk,3` の口（animation 0・601 → 40ms で 602 → 40ms で `-1`）を持つ。合図はどれも、刻みの前に
//! その時刻までに発火した物だけを渡す。期待の値は、場所ごとの前の字から 1 本の式で手で求めた固定の値。

use std::collections::BTreeMap;

use areka_emo_compose::{EmoWorld, SurfaceKeyOutcome, box_index, fold_boxes};
use areka_parsers::shell::{parse, parse_boxes};
use areka_sakura::CueCommand;
use areka_sakura::contract::APPEND_TAG_CARRIER;
use dola::TimeSpan;
use dola::time::testing::{at_ms, ms};

use super::test_support::{started, switch};
use super::tests::{cfg, counting_rng};
use super::*;
use crate::resolve::{SurfaceResolver, SurfaceTarget};
use crate::test_support::{capture_logs, clear_all, cue, empty_states, scope, table_of, text};

const BOXES: &str = "\
balloon.fuda
{
size,100,50
}
balloon.kami
{
size,80,40
}
";

pub(crate) const SURFACES: &str = "\
surface0
{
animation0.interval,talk,3
animation0.pattern0,overlay,601,0,0,0
animation0.pattern1,overlay,602,40,0,0
animation0.pattern2,overlay,-1,40,0,0
}
surface10
{
element1,balloon,fuda,0,0
element2,balloon,kami,0,60
animation0.interval,talk,3
animation0.pattern0,overlay,601,0,0,0
animation0.pattern1,overlay,602,40,0,0
animation0.pattern2,overlay,-1,40,0,0
}
surface601
{
}
surface602
{
}
";

/// 面 10 に箱を置くが、どの面にも `talk` が無いシェル（門が閉じている）。
const SURFACES_WITHOUT_TALK: &str = "\
surface0
{
}
surface10
{
element1,balloon,fuda,0,0
element2,balloon,kami,0,60
}
";

pub(crate) fn shell_text(surfaces: &str) -> String {
    format!("{BOXES}{surfaces}")
}

pub(crate) fn routing() -> TextRouting {
    let text = shell_text(SURFACES);
    let world = EmoWorld::build(&parse(&text));
    let (layout, report) = fold_boxes(&parse_boxes(&text), &BTreeMap::new(), &world);
    assert_eq!(report.issues, vec![], "文面は誤りを持たない");
    TextRouting {
        boxes: box_index(&layout),
        surface_ids: [0, 10].into(),
    }
}

struct Rig {
    rt: LoopRuntime,
    states: ScopeStates,
    resolver: SurfaceResolver,
}

impl Rig {
    fn new(surfaces: &str) -> Rig {
        let (rng, _probe) = counting_rng(&[]);
        let mut config = cfg(table_of(&shell_text(surfaces)), rng);
        config.text_routing = routing();
        Rig {
            rt: LoopRuntime::new(config),
            states: empty_states(),
            resolver: SurfaceResolver::new(BTreeMap::new()),
        }
    }

    /// 時計 1000 に面 `sid` を出し、台本の 0 秒の全消去を届けた舞台。
    fn shown(surfaces: &str, sid: u32) -> Rig {
        let mut rig = Rig::new(surfaces);
        rig.tick(1000);
        switch(
            &mut rig.rt,
            &mut rig.states,
            SurfaceTarget::Show(sid),
            at_ms(1000),
        );
        rig.hear(1000, clear_all());
        rig
    }

    fn tick(&mut self, now_ms: i64) {
        self.rt.on_tick(at_ms(now_ms), &mut self.states);
    }

    /// 時刻 `now_ms` に発火した合図が届く（台本の起点は `now_ms − cue.at`）。
    fn hear(&mut self, now_ms: i64, cue: TalkCue) {
        let fired = TalkCue::scheduled(
            at_ms(now_ms) - cue.at,
            cue.at,
            cue.actor,
            cue.command,
            cue.duration,
        );
        self.rt.observe_cue(&fired, &self.resolver);
    }

    fn started(&self) -> Option<TimePoint> {
        started(&self.rt, Slot::Shell, 0)
    }
}

fn surface(key: &str) -> TalkCue {
    cue(
        TimeSpan::ZERO,
        "0",
        CueCommand::Emote { key: key.into() },
        TimeSpan::ZERO,
    )
}

fn balloon(key: &str) -> TalkCue {
    cue(
        TimeSpan::ZERO,
        "0",
        CueCommand::BalloonSurface { key: key.into() },
        TimeSpan::ZERO,
    )
}

fn marker(duration_ms: u32) -> TalkCue {
    cue(
        TimeSpan::ZERO,
        "0",
        CueCommand::command_carrier("*", Vec::new()),
        ms(duration_ms),
    )
}

fn append(scope: &str) -> TalkCue {
    cue(
        TimeSpan::ZERO,
        scope,
        CueCommand::command_carrier(APPEND_TAG_CARRIER, Vec::new()),
        TimeSpan::ZERO,
    )
}

/// 箱の在る面 10 で `\s[10]`（行き先＝先頭の箱 `fuda`）に「あい」（1000・1050）、`\s[0]`（行き先＝普通の
/// バルーン）に「うえお」（前の字が無いので塊の頭から 1000・1050・1100）。時刻の順の 3 字目は 1050。
/// 場所を分けなければ「うえお」は「い」に続いて 1100 から並び、3 字目は 1100 になる。
#[test]
fn surface_cue_moves_the_glyphs_to_their_own_place() {
    let mut rig = Rig::shown(SURFACES, 10);
    rig.hear(1000, surface("10"));
    rig.hear(1000, text(ms(0), "0", "あい"));
    rig.hear(1000, surface("0"));
    rig.hear(1000, text(ms(0), "0", "うえお"));

    rig.tick(1040);
    assert_eq!(rig.started(), None, "2 字（1000・1000）ではまだ");
    rig.tick(1060);
    assert_eq!(rig.started(), Some(at_ms(1050)), "3 字目は 1050");
}

/// 解いた面の合図 `ShowSurface { id: 0 }` は別名 `0,[10]` を通らず面 0（普通のバルーン）へ行き先を替える:
/// 「うえお」は塊の頭から 1000・1050・1100 に並び、3 字目は 1050。別名を通すか読み捨てれば行き先は
/// `fuda` のまま「い」に続き、3 字目は 1100 になる。
#[test]
fn shown_surface_cue_moves_the_glyphs_without_the_alias() {
    let mut rig = Rig::shown(SURFACES, 10);
    let mut keys = areka_emo_compose::SurfaceKeys::default();
    keys.insert(
        areka_parsers::shell::AliasOwner::Character(0),
        "0".into(),
        vec![10],
    );
    rig.resolver = SurfaceResolver::from_keys(keys);
    rig.hear(1000, surface("10"));
    rig.hear(1000, text(ms(0), "0", "あい"));
    rig.hear(
        1000,
        cue(
            TimeSpan::ZERO,
            "0",
            CueCommand::ShowSurface { id: 0 },
            TimeSpan::ZERO,
        ),
    );
    rig.hear(1000, text(ms(0), "0", "うえお"));

    rig.tick(1040);
    assert_eq!(rig.started(), None, "2 字（1000・1000）ではまだ");
    rig.tick(1060);
    assert_eq!(rig.started(), Some(at_ms(1050)), "3 字目は 1050");
}

/// 面 10 で `\b[kami]` は行き先を 2 つ目の箱へ替える: `fuda` の「あい」（1000・1050）に続く「うえお」は
/// `kami` の頭から 1000・1050・1100 に並び、3 字目は 1050。無い名前の `\b[nai]` は行き先を変えず、
/// 記録も出さない。
#[test]
fn name_form_balloon_cue_selects_a_box_and_a_missing_name_is_silent() {
    let mut rig = Rig::shown(SURFACES, 10);
    rig.hear(1000, surface("10"));
    rig.hear(1000, text(ms(0), "0", "あい"));
    rig.hear(1000, balloon("kami"));
    let logs = capture_logs(|| rig.hear(1000, balloon("nai")));
    assert_eq!(logs, Vec::<String>::new(), "無い名前でも記録しない");
    rig.hear(1000, text(ms(0), "0", "うえお"));

    rig.tick(1040);
    assert_eq!(rig.started(), None);
    rig.tick(1060);
    assert_eq!(rig.started(), Some(at_ms(1050)), "`kami` の字は頭から並ぶ");
}

/// `\c` は行き先の場所の字だけを捨てる: `fuda` の「あいう」（1000・1050・1100）と普通のバルーンの
/// 「かき」（1000・1050）の後、1020 の `\c`（行き先は普通のバルーン）は「き」（1050）だけを捨て、次の
/// 「くけこ」は頭から 1020・1070・1120。時刻の順は 1000・1000・1020・1050・1070・1100・1120 で、
/// 3 字目は 1020・6 字目は 1100。
#[test]
fn clear_cue_drops_only_the_destination_place() {
    let mut rig = Rig::shown(SURFACES, 10);
    rig.hear(1000, surface("10"));
    rig.hear(1000, text(ms(0), "0", "あいう"));
    rig.hear(1000, surface("0"));
    rig.hear(1000, text(ms(0), "0", "かき"));
    rig.tick(1010);
    rig.hear(
        1020,
        cue(TimeSpan::ZERO, "0", CueCommand::Clear, TimeSpan::ZERO),
    );
    rig.hear(1020, text(ms(0), "0", "くけこ"));

    rig.tick(1030);
    assert_eq!(rig.started(), Some(at_ms(1020)), "3 字目は 1020");
    rig.tick(1095);
    assert_eq!(rig.started(), Some(at_ms(1020)), "5 字ではまだ");
    rig.tick(1105);
    assert_eq!(rig.started(), Some(at_ms(1100)), "6 字目は `fuda` の 1100");
}

/// 印は前の字だけを進め、数えない: 「あ」（1000）の後の 200ms の印で前の字は 1200 になり、続く「いう」
/// は 1250・1300。3 字目は 1300。
#[test]
fn marker_cue_advances_the_previous_glyph_without_counting() {
    let mut rig = Rig::shown(SURFACES, 0);
    rig.hear(1000, text(ms(0), "0", "あ"));
    rig.hear(1000, marker(200));
    rig.hear(1000, text(ms(0), "0", "いう"));

    rig.tick(1260);
    assert_eq!(rig.started(), None, "印は数えない（2 字）");
    rig.tick(1310);
    assert_eq!(rig.started(), Some(at_ms(1300)), "3 字目は 1300");
}

/// どの表にも `talk` が無い間は、`\s`・`\b`・字のどれが届いても字の列も行き先も作らない。
#[test]
fn nothing_is_kept_while_no_table_has_talk() {
    let mut rig = Rig::shown(SURFACES_WITHOUT_TALK, 10);
    rig.hear(1000, surface("10"));
    rig.hear(1000, balloon("kami"));
    rig.hear(1000, text(ms(0), "0", "あい"));
    rig.hear(1000, marker(100));
    assert!(rig.rt.feeds.is_empty(), "字の列も行き先も作らない");
}

/// 門が閉じている間に `\s[10]` を受けた（控えは面 10）後、シェルの表の差し替えで門が開くと、行き先は
/// 控えから決め直される（面 10 の先頭の箱 `fuda`）。「あい」は `fuda` に 2000・2050、`\s[0]` の後の
/// 「うえお」は普通のバルーンの頭から 2000・2050・2100 で、3 字目は 2050。
#[test]
fn opening_the_gate_seeds_the_destination_from_the_kept_surface() {
    let mut rig = Rig::shown(SURFACES_WITHOUT_TALK, 10);
    rig.hear(1000, surface("10"));
    rig.states
        .note_text_surface(&scope(), SurfaceKeyOutcome::Show(10));

    assert!(rig.rt.replace_shell_table(table_of(&shell_text(SURFACES))));
    rig.rt.seed_talk_routes(&rig.states);
    rig.tick(2000);
    rig.hear(2000, clear_all());
    rig.hear(2000, text(ms(0), "0", "あい"));
    rig.hear(2000, surface("0"));
    rig.hear(2000, text(ms(0), "0", "うえお"));

    rig.tick(2040);
    assert_eq!(rig.started(), None);
    rig.tick(2060);
    assert_eq!(rig.started(), Some(at_ms(2050)), "行き先は控えの面 10 の箱");
}

/// actor の `\s` の経路は、門が閉じていても文字の層の規則の答えを控える（面の表に無い番号は控えない）。
#[test]
fn actor_surface_path_keeps_the_text_answer_regardless_of_the_gate() {
    let mut config = SerikoLoopConfig::disabled();
    config.text_routing = routing();
    let mut rt = LoopRuntime::new(config);
    let mut states = empty_states();
    let mut out = crate::output::MockSurfaceOutput::new();
    let resolver = SurfaceResolver::new(BTreeMap::new());
    for key in ["10", "7"] {
        let flow = crate::actor::handle_message(
            &resolver,
            &crate::BindResolver::empty(),
            &mut states,
            &mut rt,
            &mut out,
            crate::SerikoMsg::Cue(surface(key)),
        );
        assert_eq!(flow, std::ops::ControlFlow::Continue(()));
    }
    assert_eq!(
        states.text_surface(&scope()),
        Some(SurfaceKeyOutcome::Show(10)),
        "面 7 は面の表に無いので控えを変えない"
    );
    assert!(rt.feeds.is_empty(), "門が閉じているので字の列は作らない");
}

/// 時刻 1000 に普通のバルーンへ「かきくけ」（1000・1050・1100・1150）、1020 に `fuda` へ「あいう」
/// （1020・1070・1120）。時刻の順は 1000・1020・1050・1070・1100・1120・1150 で、1050 で 1 回目の口が
/// 鳴る（1130 まで）。
fn speak_in_both_places(rig: &mut Rig) {
    rig.hear(1000, surface("0"));
    rig.hear(1000, text(ms(0), "0", "かきくけ"));
    rig.tick(1010);
    rig.hear(1020, surface("10"));
    rig.hear(1020, text(ms(0), "0", "あいう"));
    rig.tick(1030);
    rig.tick(1060);
    assert_eq!(rig.started(), Some(at_ms(1050)), "3 字目は 1050");
}

fn apply_box_table(rig: &mut Rig, at: i64) {
    rig.rt.replace_text_routing(
        at_ms(at),
        routing(),
        &crate::ShellSurfaceFallback::default(),
    );
}

/// 箱の表が効いた時刻 1060 の知らせが、1080 の刻みで `fuda` の 1070 を数えた後に届く: 1070 は数えたまま、
/// まだ現れていない `fuda` の 1120 だけを捨てる。6 字目は普通のバルーンの 1150（1120 を残せば 6 字目は
/// 1 回目の口の再生中で見送り、数えた 1070 を失えば 6 字目が来ない）。
#[test]
fn late_box_table_keeps_the_counted_box_glyph_and_drops_the_rest() {
    let mut rig = Rig::shown(SURFACES, 10);
    speak_in_both_places(&mut rig);
    rig.tick(1080);

    apply_box_table(&mut rig, 1060);

    rig.tick(1140);
    assert_eq!(rig.started(), None, "1 回目の口は 1130 に終わった");
    rig.tick(1160);
    assert_eq!(rig.started(), Some(at_ms(1150)), "6 字目は 1150");
}

/// 1060 の刻みの後、箱の表が効いた時刻 1075 より前に現れた `fuda` の 1070 は残して数え、1120 だけを
/// 捨てる。6 字目は普通のバルーンの 1150（箱の字を時刻によらず全部捨てれば 6 字目が来ない）。
#[test]
fn box_glyph_before_the_effective_time_is_kept_and_counted() {
    let mut rig = Rig::shown(SURFACES, 10);
    speak_in_both_places(&mut rig);

    apply_box_table(&mut rig, 1075);

    rig.tick(1080);
    rig.tick(1140);
    assert_eq!(rig.started(), None, "1 回目の口は 1130 に終わった");
    rig.tick(1160);
    assert_eq!(rig.started(), Some(at_ms(1150)), "6 字目は 1150");
}

/// 1010 の刻みの後、1060 に面 0 へ替えて数え直す（1060 までに現れた 4 字の次から）。箱の表が効いた
/// 時刻 1040 の知らせがその後に届くと、`fuda` の 1050・1100 を捨て、数え済みを捨てた分だけ下げる:
/// 残る普通のバルーンの 1100・1150・1200 を数えて 1200 で鳴る（下げなければ 1200 が 2 字目になり、
/// 捨てなければ `fuda` の 1100 で 3 字目の 1150 に鳴る）。
#[test]
fn box_table_after_a_recount_realigns_the_count_to_the_dropped_glyphs() {
    let mut rig = Rig::shown(SURFACES, 10);
    rig.hear(1000, surface("10"));
    rig.hear(1000, text(ms(0), "0", "あいう"));
    rig.hear(1000, surface("0"));
    rig.hear(1000, text(ms(0), "0", "かきくけこ"));
    rig.tick(1010);
    switch(
        &mut rig.rt,
        &mut rig.states,
        SurfaceTarget::Show(0),
        at_ms(1060),
    );

    apply_box_table(&mut rig, 1040);

    rig.tick(1160);
    assert_eq!(rig.started(), None, "数え直してから 2 字");
    rig.tick(1210);
    assert_eq!(rig.started(), Some(at_ms(1200)), "3 字目は 1200");
}

/// 前の台詞 9 字（1000〜1400）の途中の 1110 に追記が始まる: 現れていない 6 字では口が動かず、1500 から
/// 足した 6 字（1500〜1750）の 3 字目と 6 字目でだけ動く。
#[test]
fn append_moves_the_mouth_only_for_the_added_glyphs() {
    let mut rig = Rig::shown(SURFACES, 0);
    rig.hear(1000, text(ms(0), "0", "あいうえおかきくけ"));
    rig.tick(1105);
    assert_eq!(rig.started(), Some(at_ms(1100)), "前提: 3 字目");
    rig.hear(1110, append("0"));

    for now in (1190..1500).step_by(10) {
        rig.tick(now);
        assert_eq!(rig.started(), None, "{now}: 前の台詞の字では動かない");
    }
    rig.hear(1500, text(ms(0), "0", "さしすせそた"));
    rig.tick(1590);
    assert_eq!(rig.started(), None, "足した 2 字ではまだ");
    rig.tick(1610);
    assert_eq!(rig.started(), Some(at_ms(1600)), "足した 3 字目");
    rig.tick(1740);
    assert_eq!(rig.started(), None, "足した 5 字ではまだ");
    rig.tick(1760);
    assert_eq!(rig.started(), Some(at_ms(1750)), "足した 6 字目");
    for now in (1840..2200).step_by(10) {
        rig.tick(now);
        assert_eq!(rig.started(), None, "{now}: 足した字の後は動かない");
    }
}

/// 追記の発火時刻ちょうどの 1100 に現れる 3 字目は残り、口が動く。
#[test]
fn append_keeps_the_glyph_revealed_exactly_at_its_fire_time() {
    let mut rig = Rig::shown(SURFACES, 0);
    rig.hear(1000, text(ms(0), "0", "あいうえおか"));
    rig.tick(1060);
    rig.hear(1100, append("0"));

    rig.tick(1110);
    assert_eq!(rig.started(), Some(at_ms(1100)));
    rig.tick(1260);
    assert_eq!(rig.started(), None, "6 字目（1250）は捨てた");
}

/// `\b[kami]` で箱へ向けた行き先は追記の後も続く: `kami` の 5 字（1000〜1200）を 1190 の追記で 4 字に切り、
/// 続く「あい」は `kami` の 1190・1240、`\b[fuda]` の後の「うえ」は `fuda` の頭から 1190・1240 で、通算
/// 6 字目は 1190。行き先を面の既定の `fuda` へ戻せば「うえ」は「い」に続き、6 字目は 1240 になる。
#[test]
fn append_keeps_the_destination_pointed_at_a_box() {
    let mut rig = Rig::shown(SURFACES, 10);
    rig.hear(1000, surface("10"));
    rig.hear(1000, balloon("kami"));
    rig.hear(1000, text(ms(0), "0", "さしすせそ"));
    rig.tick(1110);
    rig.tick(1185);
    assert_eq!(rig.started(), None, "前提: 1 回目の口は 1180 に終わった");

    rig.hear(1190, append("0"));
    rig.hear(1190, text(ms(0), "0", "あい"));
    rig.hear(1190, balloon("fuda"));
    rig.hear(1190, text(ms(0), "0", "うえ"));
    rig.tick(1195);
    assert_eq!(rig.started(), Some(at_ms(1190)), "6 字目は `fuda` の頭");
}

/// 追記の合図のスコープと行き先によらず、全部のスコープの全部の場所の現れていない字を捨てる: どの場所の
/// 3 字（1000・1050・1100）も、1060 の追記で 2 字になる。
#[test]
fn append_cuts_every_scope_and_place() {
    let mut rig = Rig::shown(SURFACES, 10);
    rig.hear(1000, text(ms(0), "0", "あいう"));
    rig.hear(1000, surface("10"));
    rig.hear(1000, text(ms(0), "0", "さしす"));
    rig.hear(1000, text(ms(0), "1", "かきく"));
    rig.hear(1060, append("0"));

    let glyphs = |scope: &str| rig.rt.feeds[&scope.into()].revealed_until(at_ms(9000));
    assert_eq!(glyphs("0"), 4, "普通のバルーンと箱");
    assert_eq!(glyphs("1"), 2);
}

/// 1160 に面 10 へ替えて数え直した（1000〜1150 の 4 字の次から）後に、1070 に発火した追記が届く: 捨てた
/// 1100・1150 の分だけ数え済みを下げるので、足した 3 字目の 1170 で口が動く。下げなければ足した字の
/// 頭の 2 字が数え済みに埋もれて動かない。数えを揃えるのは、合図のスコープでなく字を捨てたスコープ。
#[test]
fn append_after_a_recount_realigns_the_count_to_the_dropped_glyphs() {
    for cue_scope in ["0", "1"] {
        let mut rig = Rig::shown(SURFACES, 0);
        rig.hear(1000, text(ms(0), "0", "あいうえおかきくけ"));
        rig.tick(1060);
        switch(
            &mut rig.rt,
            &mut rig.states,
            SurfaceTarget::Show(10),
            at_ms(1160),
        );
        rig.hear(1070, append(cue_scope));
        rig.hear(1070, text(ms(0), "0", "さしす"));

        rig.tick(1165);
        assert_eq!(rig.started(), None, "{cue_scope}: 足した 2 字ではまだ");
        rig.tick(1180);
        assert_eq!(rig.started(), Some(at_ms(1170)), "{cue_scope}");
    }
}
