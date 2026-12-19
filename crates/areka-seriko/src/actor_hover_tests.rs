//! 乗っている名前の知らせ `SerikoMsg::Hover` が、`Show` の見た目の組と再生を動かすかの檻。
//!
//! 面 0 の animation 3 は `hover,閉じる` のループ（101 → 500ms で 102 → 500ms で 101）。着せ替え 1500 は
//! `閉じる` に乗っている間だけ見た目の組に入る。

use std::collections::BTreeMap;

use areka_emo_compose::BindSet;
use areka_sakura::ActorKey;
use dola::TimePoint;
use dola::cue::CueSink;
use dola::time::testing::{at_ms, ms};

use crate::actor::test_support::{
    ActorRig, carrier_cue, emote_cue, frames, single_show, top_frames,
};
use crate::actor::{SerikoMsg, spawn_seriko};
use crate::bind::tests::groups_of;
use crate::bind::{BindResolver, DefaultBinds};
use crate::looper::tests::{cfg, counting_rng};
use crate::output::{DisplayCommand, MockSurfaceOutput};
use crate::resolve::{SurfaceResolver, SurfaceTarget};
use crate::state::ScopeStates;
use crate::test_support::table_of;
use crate::{AnimationTable, SerikoLoopConfig};

const GROUPS: &str = "charset,UTF-8\r\nsakura.bindgroup1500.name,ボタン,閉じる\r\n\
     sakura.bindgroup1500.hover,閉じる\r\nsakura.bindgroup5.name,目,閉\r\n";

const SHELL: &str = "surface0\n{\nanimation3.interval,hover,閉じる\n\
     animation3.pattern0,overlay,101,0\nanimation3.pattern1,overlay,102,500\n\
     animation3.pattern2,overlay,101,500\n}\nsurface101\n{\n}\nsurface102\n{\n}\n";

const CLOSE: u32 = 1500;

fn table() -> AnimationTable {
    table_of(SHELL)
}

/// 面 0 を出して 0 の刻みを済ませた舞台。
fn stage() -> ActorRig {
    let (rng, _probe) = counting_rng(&[]);
    let mut rig =
        ActorRig::configured(cfg(table(), rng), BindResolver::empty(), BindSet::default());
    rig.states = ScopeStates::new(DefaultBinds::from_groups(&groups_of(GROUPS)));
    rig.states
        .apply(&ActorKey::from("0"), SurfaceTarget::Show(0));
    rig.tick(at_ms(0));
    rig
}

fn hover(region: Option<&str>, at: TimePoint) -> SerikoMsg {
    SerikoMsg::Hover {
        scope: 0,
        region: region.map(str::to_string),
        at,
    }
}

#[test]
fn entering_and_leaving_change_the_visible_set_and_the_playback() {
    let mut rig = stage();

    let (surface, binds, pattern) = single_show(rig.send(hover(Some("閉じる"), at_ms(100))));
    assert_eq!(surface, 0);
    assert_eq!(binds.ids(), [CLOSE]);
    assert_eq!(top_frames(&pattern), [(3, 101)]);
    assert_eq!(frames(&rig.tick(at_ms(700)), 3), [("0", Some(102))]);

    let (_, binds, pattern) = single_show(rig.send(hover(None, at_ms(800))));
    assert!(binds.ids().is_empty(), "{binds:?}");
    assert_eq!(top_frames(&pattern), []);
    assert_eq!(rig.tick(at_ms(1500)), []);
    assert_eq!(rig.states.worn_binds(&ActorKey::from("0")).ids(), []);
}

/// `bind+always` で 101 → 102 → 101 と回す animation `id` の行。
fn dressed_loop(id: u32) -> String {
    format!(
        "animation{id}.interval,bind+always\nanimation{id}.pattern0,overlay,101,0\n\
         animation{id}.pattern1,overlay,102,500\nanimation{id}.pattern2,overlay,101,500\n"
    )
}

/// 面 0 と、その部品の面 100 に `bind+always` の 1500 と 5 を置いた舞台（面 100 には `hover,閉じる` も）。
fn dressed_stage() -> ActorRig {
    let loops = format!("{}{}", dressed_loop(CLOSE), dressed_loop(5));
    let hover_loop = "animation4.interval,hover,閉じる\nanimation4.pattern0,overlay,101,0\n\
         animation4.pattern1,overlay,102,500\nanimation4.pattern2,overlay,101,500\n";
    let shell = SHELL.replacen(
        "surface0\n{\n",
        &format!(
            "surface100\n{{\n{loops}{hover_loop}}}\n\
             surface0\n{{\nelement0,overlay,100,0,0\n{loops}"
        ),
        1,
    );
    let groups = groups_of(GROUPS);
    let (rng, _probe) = counting_rng(&[]);
    let mut rig = ActorRig::configured(
        cfg(table_of(&shell), rng),
        BindResolver::from_groups(&groups),
        BindSet::default(),
    );
    rig.states = ScopeStates::new(DefaultBinds::from_groups(&groups));
    rig.states
        .apply(&ActorKey::from("0"), SurfaceTarget::Show(0));
    rig.tick(at_ms(0));
    rig
}

fn stop_lines(logs: &[String]) -> Vec<&String> {
    (logs.iter())
        .filter(|l| l.contains("停止") || l.contains("保持コマを除去"))
        .collect()
}

/// 乗る・離れるで止めた一番上と部品の再生・捨てた保持コマは記録に出ない。台本の着せ替えで外した番号 5 は、
/// 保持コマ・一番上・部品の 1 行ずつが出る。
#[test]
fn entering_and_leaving_leave_no_stop_lines_but_a_script_unbind_does() {
    let mut rig = dressed_stage();
    let logs = crate::test_support::capture_logs(|| {
        for lap in 0..3 {
            let t = lap * 1000;
            rig.send(hover(Some("閉じる"), at_ms(t + 100)));
            assert_eq!(frames(&rig.tick(at_ms(t + 700)), 3), [("0", Some(102))]);
            rig.send(hover(None, at_ms(t + 800)));
        }
        rig.hear_fired(at_ms(3000), carrier_cue("0", "bind", &["目", "閉", "1"]));
        rig.tick(at_ms(3700));
        rig.hear_fired(at_ms(3800), carrier_cue("0", "bind", &["目", "閉", "0"]));
    });

    let stops = stop_lines(&logs);
    assert_eq!(stops.len(), 3, "{logs:#?}");
    assert!(stops.iter().all(|l| l.ends_with("id=5")), "{stops:#?}");
}

/// 隠れている間に離れても、その後の台本の着せ替えで外した番号 5 の記録は、乗らなかった時と同じだけ出る。
#[test]
fn leaving_while_hidden_keeps_the_stop_lines_of_a_later_script_unbind() {
    let run = |hovering: bool| {
        let mut rig = dressed_stage();
        crate::test_support::capture_logs(|| {
            rig.hear_fired(at_ms(100), carrier_cue("0", "bind", &["目", "閉", "1"]));
            if hovering {
                rig.send(hover(Some("閉じる"), at_ms(200)));
            }
            rig.tick(at_ms(300));
            rig.hear_fired(at_ms(400), emote_cue(ms(0), "0", "-1"));
            if hovering {
                rig.send(hover(None, at_ms(500)));
            }
            rig.hear_fired(at_ms(600), carrier_cue("0", "bind", &["目", "閉", "0"]));
            rig.hear_fired(at_ms(700), emote_cue(ms(0), "0", "0"));
            rig.tick(at_ms(800));
        })
    };

    let (plain, hovered) = (run(false), run(true));
    let info = |logs: &[String]| -> Vec<String> {
        (logs.iter().filter(|l| l.contains("level=INFO")).cloned()).collect()
    };
    let (plain, hovered) = (info(&plain), info(&hovered));
    assert!(
        stop_lines(&plain).iter().any(|l| l.contains("part=100")),
        "{plain:#?}"
    );
    assert_eq!(hovered, plain);
}

#[test]
fn a_notice_with_the_same_name_does_nothing() {
    let mut rig = stage();
    rig.send(hover(Some("閉じる"), at_ms(100)));
    rig.tick(at_ms(300));

    assert_eq!(rig.send(hover(Some("閉じる"), at_ms(300))), []);
    assert_eq!(
        rig.states.hover_since(&ActorKey::from("0")),
        Some(at_ms(100))
    );
    assert_eq!(frames(&rig.tick(at_ms(700)), 3), [("0", Some(102))]);
}

#[test]
fn a_notice_for_a_hidden_scope_only_keeps_the_name() {
    let mut rig = stage();
    rig.states.apply(&ActorKey::from("0"), SurfaceTarget::Hide);

    assert_eq!(rig.send(hover(Some("閉じる"), at_ms(100))), []);
    assert_eq!(
        rig.states.hover_region(&ActorKey::from("0")),
        Some("閉じる")
    );
}

/// 送り口は seriko の状態と同じ置き場を読み、乗っている名前の組は入らない。
#[test]
fn the_sink_reads_the_worn_set_without_the_hover_groups() {
    let groups = groups_of(GROUPS);
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        DefaultBinds::from_groups(&groups),
        BindResolver::from_groups(&groups),
        SerikoLoopConfig {
            shell_table: table(),
            ..SerikoLoopConfig::disabled()
        },
        out,
    );
    CueSink::emit(&mut sink, emote_cue(ms(0), "0", "0"));
    sink.send_hover(0, Some("閉じる".into()), at_ms(0));
    CueSink::emit(&mut sink, carrier_cue("0", "bind", &["目", "閉", "1"]));
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    assert_eq!(sink.worn_binds(0).map(|b| b.ids().to_vec()), Some(vec![5]));
    assert_eq!(sink.worn_binds(1), None);
    let shown: Vec<Vec<u32>> = (records.lock().unwrap().iter())
        .filter_map(|c| match c {
            DisplayCommand::Show { binds, .. } => Some(binds.ids().to_vec()),
            _ => None,
        })
        .collect();
    assert_eq!(shown.last(), Some(&vec![5, CLOSE]), "{shown:?}");
}

#[test]
fn sending_after_the_actor_stopped_only_leaves_a_debug_line() {
    let (sink, handle) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    );
    sink.close().expect("Close を送れること");
    handle.join().expect("Close で正常終了する");

    let logs = crate::test_support::capture_logs(|| sink.send_hover(0, None, at_ms(0)));
    assert!(
        logs.iter()
            .any(|l| l.contains("DEBUG") && l.contains("乗っている名前の知らせ")),
        "{logs:#?}"
    );
}
