//! 置換語 2 つの値の決定論テスト。
//!
//! 確かめること: 入れる前は置き換えない・入れた後は台詞の `%lastghostname`／`%lastobjectname` が
//! 置き換わる・バルーンだけなら `%lastghostname` は前の値のまま・複数なら最後のゴースト。
//! ゴーストを起こし直した後の載せ直しは areka-session のテストが確かめる。
//!
//! 置き換わるかは本番と同じ道筋で見る: 載せる口で記憶の書き手（本物の sylphya）へ載せ、反映の柵を
//! 掛けてから、台詞の開始で凍結する表（`from_sylphya_provider`＝`talk_snapshot`）を作り、
//! `resolve_system_var` で展開する。

use areka_ghost::sylphya_wiring::{from_sylphya_provider, spawn_ghost_sylphya};
use areka_runtime::spine::{SPIN_WAIT, join_bounded};
use areka_sakura::sysvar::{ResolvedVar, resolve_system_var};
use areka_sylphya::ScopeRoots;
use log_capture_kit::capture;
use tracing::Level;

use super::*;
use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};

/// 値を本物の記憶の書き手へ載せ、台詞の開始の表で 2 語を展開する（`%lastghostname`, `%lastobjectname`）。
fn resolved(names: &LastNameWords) -> (ResolvedVar, ResolvedVar) {
    let parts = spawn_ghost_sylphya(ScopeRoots::default(), None);
    let asker = AskerId::new("ghost/install-names");
    publish(&parts.publisher, asker.clone(), names);
    parts
        .publisher
        .barrier_within(SPIN_WAIT)
        .expect("書き手は生きている");
    let snapshot = from_sylphya_provider(parts.reader.clone(), asker)("");
    parts.publisher.close();
    join_bounded("sylphya", parts.handle).expect("書き手は閉じて終わる");
    (
        resolve_system_var("lastghostname", &snapshot),
        resolve_system_var("lastobjectname", &snapshot),
    )
}

fn text(s: &str) -> ResolvedVar {
    ResolvedVar::Text(s.to_owned())
}

fn raw(name: &str) -> ResolvedVar {
    ResolvedVar::PassThrough(format!("%{name}"))
}

fn names_of(world: &World) -> Option<LastNameWords> {
    world.get_resource::<LastNameWords>().cloned()
}

/// 入れる前: 値は World に無く、載せる語も無い＝台詞の 2 語はそのまま通る。
#[test]
fn before_any_install_nothing_is_replaced() {
    let world = World::new();
    assert_eq!(names_of(&world), None, "入れるまで World に無い");
    assert_eq!(
        resolved(&LastNameWords::default()),
        (raw("lastghostname"), raw("lastobjectname"))
    );
}

/// ゴーストを入れた後: 2 語が置き換わり、`info!(install_names_updated)` が 1 件。
#[test]
fn after_a_ghost_install_both_words_are_replaced() {
    let mut world = World::new();
    let ((), events) = capture(|| {
        update(
            &mut world,
            "あたらしいゴースト".to_owned(),
            Some("ニュービー".to_owned()),
        )
    });
    let names = names_of(&world).expect("入れた後は World に在る");
    assert_eq!(
        names,
        LastNameWords {
            ghost: Some("ニュービー".to_owned()),
            object: Some("あたらしいゴースト".to_owned()),
        }
    );
    assert_eq!(
        resolved(&names),
        (text("ニュービー"), text("あたらしいゴースト"))
    );
    let updated = events_named(&events, "install_names_updated");
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].level, Level::INFO);
    assert_eq!(updated[0].field_str("ghost"), Some("ニュービー"));
    assert_eq!(updated[0].field_str("object"), Some("あたらしいゴースト"));
}

/// バルーンだけを入れた: `%lastobjectname` はバルーン、`%lastghostname` は前の値のまま。
/// まだゴーストの値が無ければ `%lastghostname` は置き換えない。
#[test]
fn a_balloon_only_install_keeps_the_previous_ghost_name() {
    let mut world = World::new();
    update(&mut world, "ふわふわ".to_owned(), None);
    let first = names_of(&world).expect("入れた後は World に在る");
    assert_eq!(first.ghost, None);
    assert_eq!(resolved(&first), (raw("lastghostname"), text("ふわふわ")));

    update(&mut world, "ゴースト甲".to_owned(), Some("甲".to_owned()));
    update(&mut world, "もこもこ".to_owned(), None);
    let names = names_of(&world).unwrap();
    assert_eq!(resolved(&names), (text("甲"), text("もこもこ")));
}

/// 続けて入れたら最後のもの。シェル・追加ファイルは宛先のゴーストの名前で置き換わる。
#[test]
fn several_installs_leave_the_last() {
    let mut world = World::new();
    update(&mut world, "ゴースト甲".to_owned(), Some("甲".to_owned()));
    update(&mut world, "ゴースト乙".to_owned(), Some("乙".to_owned()));
    assert_eq!(
        names_of(&world),
        Some(LastNameWords {
            ghost: Some("乙".to_owned()),
            object: Some("ゴースト乙".to_owned()),
        })
    );
    update(&mut world, "乙の服".to_owned(), Some("乙".to_owned()));
    let names = names_of(&world).unwrap();
    assert_eq!(resolved(&names), (text("乙"), text("乙の服")));
}

/// ゴーストが居る間に入れると、値を今のゴーストの記憶の書き手へ載せる。
#[test]
fn an_install_while_a_ghost_runs_publishes_to_that_ghost() {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    rig.boot("A");

    let ((), events) = capture(|| {
        update(
            &mut rig.world,
            "ゴースト甲".to_owned(),
            Some("甲".to_owned()),
        )
    });
    assert!(rig.shutdown(), "A を降ろす");

    let updated = events_named(&events, "install_names_updated");
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].field("published"), Some("true"));
}
