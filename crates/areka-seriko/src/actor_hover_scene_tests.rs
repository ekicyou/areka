//! 受け口へ台本の合図・刻み・乗っている名前の知らせを流し、乗る・離れるの場面を `Show` で確かめる。
//!
//! シェルはぱすたの × と同じ形（当たり判定 `閉じる`＋`animation1500.interval,bind` の 1 枚絵 1510＋
//! `sakura.bindgroup1500.hover,閉じる`）に、`頭` の `hover` のループ（番号 3）と `hover+runonce`（番号 4）、
//! 文字 1 つごとの口（番号 0）を足したもの。面 1 は `頭` のループ 7 と × を持ち、面 2 は部品 100 を置き、
//! 部品 100 に `頭` のループ 5 がある。

use areka_emo_compose::BindSet;
use areka_sakura::{ActorKey, CueCommand};
use dola::time::testing::{at_ms, ms};

use crate::actor::SerikoMsg;
use crate::actor::test_support::{
    ActorRig, carrier_cue, clear_all, cue, emote_cue, single_show, text, top_frames,
};
use crate::bind::tests::groups_of;
use crate::bind::{BindResolver, DefaultBinds};
use crate::looper::tests::{always_fire, cfg};
use crate::output::DisplayCommand;
use crate::state::{ScopeStates, Slot};
use crate::test_support::{part_frames, table_of};

const GROUPS: &str = "charset,UTF-8\r\nsakura.bindgroup1500.name,閉じる,赤\r\n\
     sakura.bindgroup1500.hover,閉じる\r\n";

const CROSS: &str = "animation1500.interval,bind\nanimation1500.pattern0,overlay,1510,0,0,0\n";

const SHELL: &str = "surface0\n{\n\
     collision0,20,430,54,476,閉じる\ncollision1,0,0,100,100,頭\ncollision2,0,200,100,300,頭\n\
     animation0.interval,talk,1\nanimation0.pattern0,overlay,601,0\n\
     animation0.pattern1,overlay,602,40\nanimation0.pattern2,overlay,-1,40\n\
     CROSS\
     animation3.interval,hover,頭\nanimation3.pattern0,overlay,101,0\n\
     animation3.pattern1,overlay,102,500\nanimation3.pattern2,overlay,101,500\n\
     animation4.interval,hover+runonce,頭\nanimation4.pattern0,overlay,201,0\n\
     animation4.pattern1,overlay,202,500\n}\n\
     surface1\n{\ncollision0,20,430,54,476,閉じる\ncollision1,0,0,100,100,頭\n\
     CROSS\
     animation7.interval,hover,頭\nanimation7.pattern0,overlay,301,0\n}\n\
     surface2\n{\nelement0,overlay,100,0,0\ncollision1,0,0,100,100,頭\n}\n\
     surface100\n{\nanimation5.interval,hover,頭\nanimation5.pattern0,overlay,401,0\n\
     animation5.pattern1,overlay,402,500\nanimation5.pattern2,overlay,401,500\n}\n\
     surface101\n{\n}\nsurface102\n{\n}\nsurface201\n{\n}\nsurface202\n{\n}\n\
     surface301\n{\n}\nsurface401\n{\n}\nsurface402\n{\n}\nsurface601\n{\n}\nsurface602\n{\n}\n\
     surface1510\n{\n}\n";

const CLOSE: u32 = 1500;
const MOUTH: u32 = 0;
const LOOP: u32 = 3;
const ONCE: u32 = 4;

fn key() -> ActorKey {
    ActorKey::from("0")
}

/// 面 0 を出した舞台。
fn stage() -> ActorRig {
    let groups = groups_of(GROUPS);
    let mut rig = ActorRig::configured(
        cfg(table_of(&SHELL.replace("CROSS", CROSS)), always_fire()),
        BindResolver::from_groups(&groups),
        BindSet::default(),
    );
    rig.states = ScopeStates::new(DefaultBinds::from_groups(&groups));
    rig.hear_fired(at_ms(0), emote_cue(ms(0), "0", "0"));
    rig.tick(at_ms(0));
    rig
}

fn hover(region: Option<&str>, at: i64) -> SerikoMsg {
    SerikoMsg::Hover {
        scope: 0,
        region: region.map(str::to_string),
        at: at_ms(at),
    }
}

fn bind(rig: &mut ActorRig, on: &str, at: i64) -> Vec<DisplayCommand> {
    rig.hear_fired(at_ms(at), carrier_cue("0", "bind", &["閉じる", "赤", on]))
}

/// 今の一番上の欄の番号 `id` の絵。
fn now(rig: &ActorRig, id: u32) -> Option<u32> {
    let pattern = rig.states.current_pattern(&key(), Slot::Shell);
    pattern.get(id).map(|f| f.surface_id)
}

/// 出た指令はどれもスコープ 0 の `Show` だけ（SHIORI へ向かう出口は無く、非表示にもしない）。
fn assert_only_shows(rig: &ActorRig) {
    for c in rig.all() {
        assert!(
            matches!(&c, DisplayCommand::Show { scope, .. } if *scope == key()),
            "{c:?}"
        );
    }
}

/// × に乗ると見た目の組に 1500 が入り、台本で着たときと同じ `Show` が出る。離れると組から抜ける。着ている組は変わらない。
#[test]
fn the_close_button_turns_red_only_while_hovered() {
    let mut worn = stage();
    let dressed = bind(&mut worn, "1", 100);

    let mut rig = stage();
    let shown = rig.send(hover(Some("閉じる"), 100));
    assert_eq!(shown, dressed);
    let (surface, binds, _) = single_show(shown);
    assert_eq!((surface, binds.ids()), (0, &[CLOSE][..]));
    assert_eq!(rig.tick(at_ms(600)), []);
    assert_eq!(rig.states.worn_binds(&key()).ids(), []);

    let (_, binds, pattern) = single_show(rig.send(hover(None, 700)));
    assert!(binds.ids().is_empty(), "{binds:?}");
    assert_eq!(top_frames(&pattern), []);
    assert_eq!(rig.tick(at_ms(1200)), []);
    assert_only_shows(&rig);
}

/// `頭` の当たり判定から同じ名前の別の当たり判定へ移っても、ループは始め直さない。
#[test]
fn moving_between_regions_of_the_same_name_keeps_the_loop_running() {
    let mut rig = stage();
    let (_, _, pattern) = single_show(rig.send(hover(Some("頭"), 100)));
    assert_eq!(top_frames(&pattern), [(LOOP, 101), (ONCE, 201)]);
    rig.tick(at_ms(700));
    assert_eq!(now(&rig, LOOP), Some(102));

    assert_eq!(rig.send(hover(Some("頭"), 750)), []);
    rig.tick(at_ms(1300));
    assert_eq!(now(&rig, LOOP), Some(101), "始め直せば 1250 に 102");
    assert_eq!(now(&rig, ONCE), Some(202));
    assert_only_shows(&rig);
}

/// `hover+runonce` は途中で離れても最後まで進み、終わった後にまた乗ると最初から鳴る。ループは離れた回で消える。
#[test]
fn the_once_form_runs_to_the_end_after_leaving_and_replays_on_return() {
    let mut rig = stage();
    rig.send(hover(Some("頭"), 100));

    let (_, _, pattern) = single_show(rig.send(hover(None, 300)));
    assert_eq!(top_frames(&pattern), [(ONCE, 201)]);
    rig.tick(at_ms(700));
    assert_eq!((now(&rig, LOOP), now(&rig, ONCE)), (None, Some(202)));

    let (_, _, pattern) = single_show(rig.send(hover(Some("頭"), 800)));
    assert_eq!(top_frames(&pattern), [(LOOP, 101), (ONCE, 201)]);
    assert_only_shows(&rig);
}

/// 台本が流れている間の 3 つの段（文字の表示中・クリック待ち・選択肢）。
enum Phase {
    Text,
    ClickWait,
    Choice,
}

/// 刻みごとの（口, ループ）の絵。
type Seen = Vec<(Option<u32>, Option<u32>)>;

/// 台詞を流しながら、`hovering` なら `頭` に乗って離れる。刻みごとの（口, ループ）の絵を返す。
fn talk(phase: &Phase, hovering: bool) -> (ActorRig, Seen) {
    let mut rig = stage();
    rig.hear_fired(at_ms(1000), clear_all());
    rig.hear_fired(
        at_ms(1000),
        text(ms(0), "0", "あいうえおかきくけこさしすせそたちつてと"),
    );
    let (enter, leave) = match phase {
        Phase::Text => (1120, 1690),
        Phase::ClickWait => (2020, 2590),
        Phase::Choice => {
            let choice = CueCommand::Choice {
                id: "yes".into(),
                text: "はいいいえ".into(),
                references: Vec::new(),
            };
            rig.hear_fired(at_ms(2000), cue(ms(1000), "0", choice, ms(250)));
            (2050, 2590)
        }
    };
    let mut seen = Vec::new();
    for t in (1010..2800).step_by(30) {
        if hovering && t == enter + 10 {
            rig.send(hover(Some("頭"), enter));
        }
        if hovering && t == leave + 10 {
            assert!(seen.iter().any(|p: &(_, Option<u32>)| p.1.is_some()));
            let (_, _, pattern) = single_show(rig.send(hover(None, leave)));
            assert!(pattern.get(LOOP).is_none(), "{pattern:?}");
        }
        rig.tick(at_ms(t));
        seen.push((now(&rig, MOUTH), now(&rig, LOOP)));
    }
    (rig, seen)
}

/// トークの再生中も乗っている間だけループが出て、口の進みは乗らないときと同じ。指令は `Show` だけ。
#[test]
fn hovering_during_talk_plays_without_disturbing_the_mouth() {
    for phase in [Phase::Text, Phase::ClickWait, Phase::Choice] {
        let (_, plain) = talk(&phase, false);
        let (rig, hovered) = talk(&phase, true);

        let mouth = |s: &Seen| s.iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(mouth(&hovered), mouth(&plain));
        assert!(plain.iter().any(|p| p.0.is_some()), "口が動く");
        assert!(plain.iter().all(|p| p.1.is_none()), "乗らなければ 0 枚");
        assert!(hovered.iter().any(|p| p.1 == Some(101)));
        assert!(hovered.iter().any(|p| p.1 == Some(102)));
        assert_eq!(hovered.last(), Some(&(None, None)));
        assert_only_shows(&rig);
    }
}

/// 乗ったまま台本の `\s` で面が替わると、前の面の絵は消え、新しい面の hover の絵がすぐ出る。見た目の組も持ち越す。
#[test]
fn a_script_surface_change_restarts_the_hover_pictures_on_the_new_surface() {
    let mut rig = stage();
    rig.send(hover(Some("頭"), 100));
    rig.tick(at_ms(700));
    assert_eq!(now(&rig, LOOP), Some(102));

    let (surface, _, pattern) = single_show(rig.hear_fired(at_ms(800), emote_cue(ms(0), "0", "1")));
    assert_eq!((surface, top_frames(&pattern)), (1, vec![(7, 301)]));

    let back = rig.hear_fired(at_ms(900), emote_cue(ms(0), "0", "0"));
    let (surface, _, pattern) = single_show(back);
    assert_eq!(surface, 0);
    assert_eq!(top_frames(&pattern), [(LOOP, 101), (ONCE, 201)]);

    rig.send(hover(Some("閉じる"), 1000));
    let (surface, binds, pattern) =
        single_show(rig.hear_fired(at_ms(1100), emote_cue(ms(0), "0", "1")));
    assert_eq!((surface, binds.ids()), (1, &[CLOSE][..]));
    assert_eq!(top_frames(&pattern), []);
    assert_only_shows(&rig);
}

/// 台本の `\![bind]` と重なっても、見た目の組は「着ている組 ∪ 乗っている名前の組」で、着ている組に hover は混ざらない。
#[test]
fn a_script_bind_overlapping_the_hover_keeps_the_worn_set_apart() {
    let mut rig = stage();
    let visible = |rig: &ActorRig| rig.states.current_binds(&key()).ids().to_vec();
    let worn = |rig: &ActorRig| rig.states.worn_binds(&key()).ids().to_vec();

    let shown_binds = |cmds: Vec<DisplayCommand>| -> Vec<Vec<u32>> {
        (cmds.into_iter())
            .map(|c| single_show(vec![c]).1.ids().to_vec())
            .collect()
    };

    rig.send(hover(Some("閉じる"), 100));
    assert!(
        shown_binds(bind(&mut rig, "1", 200))
            .iter()
            .all(|b| b == &[CLOSE])
    );
    assert_eq!((visible(&rig), worn(&rig)), (vec![CLOSE], vec![CLOSE]));
    assert_eq!(
        rig.send(hover(None, 300)),
        [],
        "着ている間は離れても出たまま"
    );
    assert_eq!(visible(&rig), [CLOSE]);

    let (_, binds, _) = single_show(bind(&mut rig, "0", 400));
    assert!(binds.ids().is_empty());

    rig.send(hover(Some("閉じる"), 500));
    bind(&mut rig, "1", 600);
    let unbound = shown_binds(bind(&mut rig, "0", 700));
    assert!(
        unbound.iter().all(|b| b == &[CLOSE]),
        "乗っている間は見た目が変わらない: {unbound:?}"
    );
    assert_eq!((visible(&rig), worn(&rig)), (vec![CLOSE], vec![]));
    let (_, binds, pattern) = single_show(rig.send(hover(None, 800)));
    assert!(binds.ids().is_empty());
    assert_eq!(top_frames(&pattern), []);
    assert_only_shows(&rig);
}

/// 入れ子の部品の hover の絵も、一番上と同じに乗ると出て離れると消える。
#[test]
fn a_nested_part_follows_the_hover_like_the_top() {
    let mut rig = stage();
    rig.hear_fired(at_ms(100), emote_cue(ms(0), "0", "2"));
    let part = |rig: &ActorRig| part_frames(rig.states.current_pattern(&key(), Slot::Shell), 100);

    rig.tick(at_ms(200));
    assert_eq!(part(&rig), []);
    let (_, _, pattern) = single_show(rig.send(hover(Some("頭"), 300)));
    assert_eq!(part_frames(&pattern, 100), [(5, 401)]);
    rig.tick(at_ms(900));
    assert_eq!(part(&rig), [(5, 402)]);
    let (_, _, pattern) = single_show(rig.send(hover(None, 1000)));
    assert_eq!(part_frames(&pattern, 100), []);
    assert_only_shows(&rig);
}
