//! 読み直しの前の seriko で着せ替えた姿が、控え → 決め方 → 出し直しを経て、読み直したシェルの seriko から
//! 同じ番号の組で出るかを、通しで固定する。

use std::sync::{Arc, Mutex};

use areka_actor::ActorHandle;
use areka_parsers::package::BindGroupDefaults;
use areka_seriko::{
    DisplayCommand, MockSurfaceOutput, SerikoLoopConfig, SerikoSink, SurfaceResolver, spawn_seriko,
};
use dola::cue::test_support::carrier_cue;
use dola::time::testing::at_ms;
use log_capture_kit::{LineFormat, capture_lines};

use super::tests::groups_of;
use super::*;
use crate::session_hooks::NO_BODY;
use crate::session_hooks::test_support::{seat_sink, seated_sink};

const BEFORE: &str = "charset,UTF-8\r\n\
sakura.bindgroup20.name,服,制服\r\n\
sakura.bindgroup20.default,1\r\n\
sakura.bindgroup21.name,服,私服\r\n\
sakura.bindoption0.group,服,mustselect\r\n\
sakura.bindgroup11.name,帽子,麦わら\r\n\
sakura.bindgroup11.default,1\r\n\
sakura.bindgroup10.name,帽子,野球帽\r\n\
sakura.bindgroup30.name,飾り,星\r\n\
sakura.bindgroup30.default,1\r\n\
sakura.bindgroup31.name,飾り,月\r\n\
sakura.bindoption1.group,飾り,multiple\r\n\
sakura.bindgroup70.name,靴,長靴\r\n\
kero.bindgroup10.name,帽子,野球帽\r\n";

/// 読み直しで靴が消え、番号 31 の名前が替わり、眼鏡（80）が既定で増えたシェル。
const EDITED: &str = "charset,UTF-8\r\n\
sakura.bindgroup20.name,服,制服\r\n\
sakura.bindgroup20.default,1\r\n\
sakura.bindgroup21.name,服,私服\r\n\
sakura.bindoption0.group,服,mustselect\r\n\
sakura.bindgroup11.name,帽子,麦わら\r\n\
sakura.bindgroup11.default,1\r\n\
sakura.bindgroup10.name,帽子,野球帽\r\n\
sakura.bindgroup30.name,飾り,星\r\n\
sakura.bindgroup30.default,1\r\n\
sakura.bindgroup31.name,飾り,三日月\r\n\
sakura.bindoption1.group,飾り,multiple\r\n\
sakura.bindgroup80.name,眼鏡,丸\r\n\
sakura.bindgroup80.default,1\r\n\
kero.bindgroup10.name,帽子,野球帽\r\n";

type Records = Arc<Mutex<Vec<DisplayCommand>>>;

fn seriko_of(groups: &BindGroupDefaults) -> (SerikoSink, ActorHandle, Records) {
    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (sink, actor) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        DefaultBinds::from_groups(groups),
        BindResolver::from_groups(groups),
        SerikoLoopConfig::disabled(),
        out,
    );
    (sink, actor, records)
}

fn finish(sink: SerikoSink, actor: ActorHandle, records: Records) -> Vec<(u32, u32, Vec<u32>)> {
    sink.close().expect("seriko の受け口が在る");
    actor.join().expect("seriko が止まる");
    let shows = records.lock().expect("記録の鍵");
    (shows.iter())
        .map(|command| match command {
            DisplayCommand::Show {
                scope,
                surface_id,
                binds,
                ..
            } => (
                scope.as_str().parse().expect("数のスコープ"),
                *surface_id,
                binds.ids().to_vec(),
            ),
            other => panic!("Show を期待: {other:?}"),
        })
        .collect()
}

/// `before` のシェルで `shows` の面を出して `binds` を着せ替え、`after` のシェル（在る面は `exists`）で読み直す。
/// 読み直しの前の最後の姿と、読み直した後に出た（スコープ, 面, 着せ替えの番号）と記録の行を並べた写しを返す。
fn reload(
    before: &BindGroupDefaults,
    after: &BindGroupDefaults,
    shows: &[(u32, u32)],
    binds: &[(&str, [&str; 3])],
    exists: &[u32],
) -> String {
    let (mut sink, actor, records) = seriko_of(before);
    let first: Vec<_> = (shows.iter())
        .map(|&(scope, surface)| (scope, CarriedShow::Carried(surface)))
        .collect();
    emit_shows(&mut sink, at_ms(0), &first);
    for (scope, tokens) in binds {
        sink.emit(carrier_cue(scope, "bind", tokens));
    }
    let worn = sink.clone();
    let shown = finish(sink, actor, records);
    let last = |scope: u32| shown.iter().rfind(|(s, ..)| *s == scope);
    let carry = snapshot(
        shows.iter().map(|(scope, _)| *scope),
        |scope| last(scope).map(|(_, surface, _)| *surface),
        |scope| worn.worn_binds(scope),
        DefaultBinds::from_groups(before),
    );
    let mut lines: Vec<String> = (shows.iter())
        .map(|(scope, _)| format!("前 {:?}", last(*scope).expect("出した面")))
        .collect();

    let (sink, actor, records) = seriko_of(after);
    let mut world = World::new();
    areka_placement::test_support::ensure_first_seat(&mut world);
    seat_sink(&mut world, sink.clone());
    world.insert_resource(SessionHooks {
        seriko_sink: seated_sink,
        ..NO_BODY
    });
    world.insert_resource(wintf::ecs::FrameTime(at_ms(1_000)));
    let resolver = BindResolver::from_groups(after);
    let new_static = DefaultBinds::from_groups(after);
    let mut carried_shows = Vec::new();
    let mut carried_binds = Vec::new();
    for &(scope, _) in shows {
        if let Some(surface) = carry.surface(scope) {
            let candidates = fallback_candidates(scope as usize, scope * 10);
            let show = decide(&Default::default(), surface, &candidates, |id| {
                exists.contains(&id)
            });
            carried_shows.push((scope, show));
        }
        if let Some(worn) = carry.binds(scope) {
            let key = ActorKey::from(scope.to_string());
            let decided = decide_binds(
                scope,
                worn,
                carry.old_static().for_scope(&key),
                new_static.for_scope(&key),
                &resolver,
            );
            carried_binds.push((scope, decided));
        }
    }
    let ((), logs) = capture_lines(LineFormat::LevelFields, || {
        replay(&world, GhostSeatId::FIRST, &carried_shows, &carried_binds);
    });
    drop(world);
    lines.extend(logs);
    lines.extend((finish(sink, actor, records).iter()).map(|shown| format!("後 {shown:?}")));
    lines.join("\n")
}

const DRESSING: [(&str, [&str; 3]); 6] = [
    ("0", ["服", "私服", "1"]),
    ("0", ["帽子", "麦わら", "0"]),
    ("0", ["飾り", "月", "1"]),
    ("0", ["飾り", "星", "0"]),
    ("0", ["靴", "長靴", "1"]),
    ("1", ["帽子", "野球帽", "1"]),
];

/// シェルを変えずに読み直すと、着せ替えた姿がそのまま戻る。着せ替えていないスコープ 2 には何も送らない。
#[test]
fn an_unchanged_shell_comes_back_dressed_the_same() {
    let groups = groups_of(BEFORE);
    let shows = [(0, 5), (1, 11), (2, 3)];
    let got = reload(&groups, &groups, &shows, &DRESSING, &[3, 5, 11]);
    assert_eq!(
        got,
        r#"前 (0, 5, [21, 31, 70])
前 (1, 11, [10])
前 (2, 3, [])
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=服 part=私服 on=true
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=飾り part=月 on=true
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=靴 part=長靴 on=true
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=帽子 part=麦わら on=false
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=飾り part=星 on=false
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=1 category=帽子 part=野球帽 on=true
level=INFO message=読み直しの前の面を出し直す event="reload_shell_restored" seat=1 ghost="" scope=0 surface=5
level=INFO message=読み直しの前の面を出し直す event="reload_shell_restored" seat=1 ghost="" scope=1 surface=11
level=INFO message=読み直しの前の面を出し直す event="reload_shell_restored" seat=1 ghost="" scope=2 surface=3
後 (0, 5, [21, 31, 70])
後 (1, 11, [10])
後 (2, 3, [])"#,
        "{got}"
    );
}

/// 書き換えたシェルでは、番号が同じパーツは新しい名前で着て、無くなった番号は落とし、増えた既定は効く。
/// 相方の無くなった面は既定の面へ戻る。
#[test]
fn an_edited_shell_keeps_only_the_dresses_it_still_has() {
    let shows = [(0, 5), (1, 11)];
    let (before, after) = (groups_of(BEFORE), groups_of(EDITED));
    let got = reload(&before, &after, &shows, &DRESSING, &[5, 10]);
    assert_eq!(
        got,
        r#"前 (0, 5, [21, 31, 70])
前 (1, 11, [10])
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=服 part=私服 on=true
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=飾り part=三日月 on=true
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=帽子 part=麦わら on=false
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=飾り part=星 on=false
level=WARN message=読み直しの前の着せ替えが読み直したシェルで名前を持たない——持ち越さない event="reload_shell_bind_dropped" seat=1 ghost="" scope=0 id=70
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=1 category=帽子 part=野球帽 on=true
level=INFO message=読み直しの前の面を出し直す event="reload_shell_restored" seat=1 ghost="" scope=0 surface=5
level=WARN message=読み直しの前の面が読み直したシェルに無い——既定の面を出す event="reload_shell_fell_back" seat=1 ghost="" scope=1 missing=11 to=10 passed_over=None
後 (0, 5, [21, 31, 80])
後 (1, 10, [10])"#,
        "{got}"
    );
}

/// 同梱の検体 emo2 で着せ替えて読み直す（髪飾りは既定を脱いだまま戻る）。
#[test]
fn emo2_comes_back_dressed_the_same() {
    let groups = areka_parsers::package::resolve_with_shell(
        &crate::sample_test_support::emo2_root(),
        areka_parsers::charset::DefaultEncoding::Utf8,
        None,
    )
    .expect("emo2 のシェルは解決できる")
    .bindgroups;
    let dressing = [
        ("0", ["目", "笑顔", "1"]),
        ("0", ["髪飾り", "リボン", "0"]),
        ("0", ["まばたき", "ジトー", "1"]),
    ];
    let shows = [(0, 1000), (1, 2106)];
    let got = reload(&groups, &groups, &shows, &dressing, &[1000, 2106]);
    assert_eq!(
        got,
        r#"前 (0, 1000, [1100, 1207, 1303, 1402, 1500])
前 (1, 2106, [])
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=目 part=笑顔 on=true
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=まばたき part=ジトー on=true
level=INFO message=読み直しの前の着せ替えを出し直す event="reload_shell_bind_restored" seat=1 ghost="" scope=0 category=髪飾り part=リボン on=false
level=INFO message=読み直しの前の面を出し直す event="reload_shell_restored" seat=1 ghost="" scope=0 surface=1000
level=INFO message=読み直しの前の面を出し直す event="reload_shell_restored" seat=1 ghost="" scope=1 surface=2106
後 (0, 1000, [1100, 1207, 1303, 1402, 1500])
後 (1, 2106, [])"#,
        "{got}"
    );
}
