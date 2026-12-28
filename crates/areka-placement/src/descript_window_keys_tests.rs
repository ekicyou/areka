//! descript の既定の面の読みと戻り先の候補の並び・バルーンの
//! 動かせない指定（`balloon.dontmove`）・バルーンの倍率の連動（`balloon.syncscale`）の読みの決定論のテスト。

use std::collections::BTreeSet;

use super::*;
use crate::test_support::kv;
use log_capture_kit::{ExpectField, capture, expect_one};

/// 書かれていなければ組み込みの既定の面（本体側 0・相方側とスコープ 2 以降 10）で、記録も残さない。
#[test]
fn unwritten_scopes_use_builtin_default_surfaces_silently() {
    let (ds, events) = capture(|| read_default_surfaces(&kv(&[("name", "x")])));
    assert_eq!(ds, DefaultSurfaces::builtin());
    assert_eq!(ds.surface(0), 0);
    assert_eq!(ds.surface(1), 10);
    assert_eq!(ds.surface(2), 10);
    assert_eq!(ds.surface(7), 10);
    assert!(
        events.is_empty(),
        "書かれていないのは異常ではない: {events:?}"
    );
}

/// `sakura.`・`kero.` に書かれた値を読む。前後の空白は除く。
#[test]
fn written_values_are_read_per_scope() {
    let ds = read_default_surfaces(&kv(&[
        ("sakura.seriko.defaultsurface", "5"),
        ("kero.seriko.defaultsurface", " 12 "),
    ]));
    assert_eq!(ds.surface(0), 5);
    assert_eq!(ds.surface(1), 12);
}

/// 別名 `char0.`・`char1.` は配置のほかのキーと同じ優先（正典の綴り ＞ 別名）で扱う。
#[test]
fn aliases_follow_the_same_precedence_as_other_placement_keys() {
    let alias_only = read_default_surfaces(&kv(&[
        ("char0.seriko.defaultsurface", "3"),
        ("char1.seriko.defaultsurface", "13"),
    ]));
    assert_eq!(alias_only.surface(0), 3);
    assert_eq!(alias_only.surface(1), 13);

    let both = read_default_surfaces(&kv(&[
        ("sakura.seriko.defaultsurface", "5"),
        ("char0.seriko.defaultsurface", "3"),
        ("kero.seriko.defaultsurface", "12"),
        ("char1.seriko.defaultsurface", "13"),
    ]));
    assert_eq!(both.surface(0), 5, "sakura. が char0. に勝つ");
    assert_eq!(both.surface(1), 12, "kero. が char1. に勝つ");
}

/// `char2.`・`char7.` だけ書かれていれば、そのスコープだけ読み、ほかは組み込みのまま。
#[test]
fn scopes_two_and_up_are_read_only_where_written() {
    let ds = read_default_surfaces(&kv(&[
        ("char2.seriko.defaultsurface", "20"),
        ("char7.seriko.defaultsurface", "70"),
    ]));
    assert_eq!(ds.surface(0), 0);
    assert_eq!(ds.surface(1), 10);
    assert_eq!(ds.surface(2), 20);
    assert_eq!(ds.surface(3), 10);
    assert_eq!(ds.surface(7), 70);
}

/// 読めない値（負・数でない・空・桁あふれ）はそのスコープを組み込みの面にし、スコープ・キー・値の記録を 1 件残す。
#[test]
fn unreadable_values_fall_back_to_builtin_with_one_warning_each() {
    for raw in ["-1", "abc", "", "4294967296"] {
        for (scope, key) in [
            (0usize, "sakura.seriko.defaultsurface"),
            (1, "char1.seriko.defaultsurface"),
            (2, "char2.seriko.defaultsurface"),
        ] {
            let (ds, events) = capture(|| read_default_surfaces(&kv(&[(key, raw)])));
            assert_eq!(
                ds.surface(scope),
                builtin_default_surface(scope),
                "raw={raw:?} key={key}"
            );
            assert_eq!(events.len(), 1, "raw={raw:?} key={key}: {events:?}");
            let ev = expect_one(&events, "descript_value_unreadable");
            assert_eq!(ev.level, tracing::Level::WARN);
            assert_eq!(ev.expect_field("scope"), scope.to_string());
            assert_eq!(ev.expect_field("key"), key);
            assert_eq!(ev.expect_field("value"), raw);
        }
    }
}

/// 候補の並びは descript の面、違えば続けて組み込みの面で、重ならない。
#[test]
fn fallback_candidates_do_not_overlap() {
    assert_eq!(fallback_candidates(0, 0), vec![0]);
    assert_eq!(fallback_candidates(1, 10), vec![10]);
    assert_eq!(fallback_candidates(0, 5), vec![5, 0]);
    assert_eq!(fallback_candidates(1, 12), vec![12, 10]);
    assert_eq!(fallback_candidates(3, 10), vec![10]);
    assert_eq!(fallback_candidates(3, 0), vec![0, 10]);

    let ds = read_default_surfaces(&kv(&[("kero.seriko.defaultsurface", "12")]));
    assert_eq!(ds.candidates(0), vec![0]);
    assert_eq!(ds.candidates(1), vec![12, 10]);
}

/// 前から最初に在る面: 先頭が在る・先頭が無く次が在る・どれも無い の 3 通り。
#[test]
fn first_existing_picks_the_first_present_candidate() {
    let shell = [0u32, 10];
    let exists = |id: u32| shell.contains(&id);
    assert_eq!(first_existing(&[10, 0], exists), Some(10));
    assert_eq!(first_existing(&[12, 10], exists), Some(10));
    assert_eq!(first_existing(&[12, 13], exists), None);
}

/// 最初に出す面: 候補の先頭から在る面、どれも無ければ組み込みの既定の面（測りと手本が使う答え）。
#[test]
fn initial_surface_is_first_present_candidate_else_builtin() {
    // descript が kero の既定の面に 12 を書いた（候補は 12・10）。
    let ds = read_default_surfaces(&kv(&[("kero.seriko.defaultsurface", "12")]));
    let keys = SurfaceKeys::default();
    assert_eq!(
        ds.initial_surface(1, &keys, |_| false),
        builtin_default_surface(1)
    );
    assert_eq!(ds.initial_surface(1, &keys, |id| id == 10), 10);
    assert_eq!(ds.initial_surface(1, &keys, |_| true), 12);
}

/// シェルのスコープ個別 `0` がゴーストの `true` に勝つ。
#[test]
fn shell_scope_value_beats_ghost_balloon_dontmove() {
    let ghost = kv(&[("balloon.dontmove", "true")]);
    let shell = kv(&[("sakura.balloon.dontmove", "0")]);
    let (locked, events) = capture(|| read_balloon_dontmove(&ghost, &shell, &[0, 1]));
    assert_eq!(
        locked,
        BTreeSet::from([1]),
        "本体側はシェルの 0、相方側はゴーストの true"
    );
    assert!(events.is_empty(), "{events:?}");
}

/// シェルの別名 `char1.` が相方側に効き、`kero.` が `char1.` に勝つ。
#[test]
fn shell_alias_char1_applies_to_partner_scope() {
    let none = kv(&[]);
    let alias = kv(&[("char1.balloon.dontmove", "1")]);
    assert_eq!(
        read_balloon_dontmove(&none, &alias, &[0, 1]),
        BTreeSet::from([1])
    );
    let both = kv(&[
        ("kero.balloon.dontmove", "false"),
        ("char1.balloon.dontmove", "1"),
    ]);
    assert_eq!(
        read_balloon_dontmove(&none, &both, &[0, 1]),
        BTreeSet::new()
    );
    let char2 = kv(&[("char2.balloon.dontmove", "true")]);
    assert_eq!(
        read_balloon_dontmove(&none, &char2, &[0, 1, 2]),
        BTreeSet::from([2])
    );
}

/// ゴーストだけが書いていれば全スコープに効く。
#[test]
fn ghost_only_locks_every_scope() {
    let ghost = kv(&[("balloon.dontmove", "1")]);
    assert_eq!(
        read_balloon_dontmove(&ghost, &kv(&[]), &[0, 1]),
        BTreeSet::from([0, 1])
    );
}

/// u32 に収まらないスコープ番号は集合に入れない（`1 << 32` が 0 番へ切り詰められない）。
#[test]
fn scope_that_does_not_fit_u32_is_not_locked() {
    let ghost = kv(&[("balloon.dontmove", "1")]);
    assert_eq!(
        read_balloon_dontmove(&ghost, &kv(&[]), &[1usize << 32]),
        BTreeSet::new()
    );
}

/// 動かせない指定の値は大文字小文字を区別しない（`TRUE`・`True` → 禁止・`FALSE` → 許す）。
#[test]
fn balloon_dontmove_words_ignore_case() {
    for (raw, locked_scopes) in [
        ("TRUE", BTreeSet::from([0])),
        ("True", BTreeSet::from([0])),
        ("FALSE", BTreeSet::new()),
    ] {
        let shell = kv(&[("sakura.balloon.dontmove", raw)]);
        let (locked, events) = capture(|| read_balloon_dontmove(&kv(&[]), &shell, &[0]));
        assert_eq!(locked, locked_scopes, "{raw}");
        assert!(events.is_empty(), "{raw}: {events:?}");
    }
}

/// どちらにも指定が無ければ禁止しない。
#[test]
fn nothing_written_locks_nothing() {
    let (locked, events) =
        capture(|| read_balloon_dontmove(&kv(&[("name", "x")]), &kv(&[]), &[0, 1]));
    assert!(locked.is_empty());
    assert!(events.is_empty(), "{events:?}");
}

/// シェルの値が読めなければ記録 1 件を残してゴーストの値へ進む。
#[test]
fn unreadable_shell_value_falls_through_to_ghost() {
    let ghost = kv(&[("balloon.dontmove", "true")]);
    let shell = kv(&[("char0.balloon.dontmove", "yes")]);
    let (locked, events) = capture(|| read_balloon_dontmove(&ghost, &shell, &[0]));
    assert_eq!(locked, BTreeSet::from([0]));
    assert_eq!(events.len(), 1, "{events:?}");
    let ev = expect_one(&events, "descript_value_unreadable");
    assert_eq!(ev.level, tracing::Level::WARN);
    assert_eq!(ev.expect_field("scope"), "0");
    assert_eq!(ev.expect_field("key"), "char0.balloon.dontmove");
    assert_eq!(ev.expect_field("value"), "yes");
}

/// ゴーストの値も読めなければ禁止しない。読めない段ごとに記録を 1 件残す。
#[test]
fn unreadable_ghost_value_locks_nothing() {
    let ghost = kv(&[("balloon.dontmove", "2")]);
    let shell = kv(&[("kero.balloon.dontmove", "")]);
    let (locked, events) = capture(|| read_balloon_dontmove(&ghost, &shell, &[1]));
    assert!(locked.is_empty());
    assert_eq!(events.len(), 2, "{events:?}");
    let keys: Vec<&str> = events.iter().map(|e| e.expect_field("key")).collect();
    // ゴーストの段はスコープの前に 1 回だけ読む。
    assert_eq!(keys, ["balloon.dontmove", "kero.balloon.dontmove"]);
    let scopes: Vec<&str> = events.iter().map(|e| e.expect_field("scope")).collect();
    assert_eq!(scopes, ["all", "1"]);
}

/// 読めないゴーストの値の記録は、スコープがいくつあっても 1 件（ゴーストの鍵のスコープは「all」）。
#[test]
fn unreadable_ghost_value_warns_once_for_all_scopes() {
    let ghost = kv(&[("balloon.dontmove", "2")]);
    let (locked, events) = capture(|| read_balloon_dontmove(&ghost, &kv(&[]), &[0, 1]));
    assert!(locked.is_empty());
    assert_eq!(events.len(), 1, "{events:?}");
    let ev = expect_one(&events, "descript_value_unreadable");
    assert_eq!(ev.expect_field("key"), "balloon.dontmove");
    assert_eq!(ev.expect_field("scope"), "all");
}

/// ゴーストの `balloon.syncscale,true` はすべてのスコープを連動させ、鍵ごとに警告より下の段の記録を 1 件残す
/// （ゴーストの鍵のスコープは「all」）。
#[test]
fn ghost_syncscale_true_links_every_scope() {
    let ghost = kv(&[("balloon.syncscale", "true")]);
    let (sync, events) = capture(|| read_balloon_syncscale(&ghost, &kv(&[])));
    for scope in [0, 1, 2, 7] {
        assert!(sync.is_synced(scope), "scope={scope}");
    }
    let ev = expect_one(&events, "balloon_syncscale_read");
    assert_eq!(ev.level, tracing::Level::DEBUG);
    assert_eq!(ev.expect_field("key"), "balloon.syncscale");
    assert_eq!(ev.expect_field("scope"), "all");
    assert_eq!(ev.expect_field("value"), "\"true\"");
    assert_eq!(ev.expect_field("synced"), "true");
}

/// シェルの鍵はそのスコープだけを連動させる: `sakura.`・別名 `char0.`・`kero.`・`char2.`。
#[test]
fn shell_syncscale_links_only_its_scope() {
    for (key, scope) in [
        ("sakura.balloon.syncscale", 0u32),
        ("char0.balloon.syncscale", 0),
        ("kero.balloon.syncscale", 1),
        ("char1.balloon.syncscale", 1),
        ("char2.balloon.syncscale", 2),
    ] {
        let shell = kv(&[(key, "true")]);
        let (sync, events) = capture(|| read_balloon_syncscale(&kv(&[]), &shell));
        for other in 0..4u32 {
            assert_eq!(
                sync.is_synced(other),
                other == scope,
                "key={key} scope={other}"
            );
        }
        let ev = expect_one(&events, "balloon_syncscale_read");
        assert_eq!(ev.level, tracing::Level::DEBUG);
        assert_eq!(ev.expect_field("key"), key);
        assert_eq!(ev.expect_field("scope"), scope.to_string());
        assert_eq!(ev.expect_field("synced"), "true");
    }
}

/// 正典の綴りが別名に勝つ（`sakura.`＞`char0.`・`kero.`＞`char1.`）。
#[test]
fn shell_syncscale_canonical_prefix_beats_alias() {
    let shell = kv(&[
        ("sakura.balloon.syncscale", "false"),
        ("char0.balloon.syncscale", "true"),
        ("kero.balloon.syncscale", "true"),
        ("char1.balloon.syncscale", "false"),
    ]);
    let sync = read_balloon_syncscale(&kv(&[]), &shell);
    assert!(!sync.is_synced(0));
    assert!(sync.is_synced(1));
}

/// 先頭の 0 のある `char02.` は読まない（記録も残さない）。
#[test]
fn shell_syncscale_ignores_leading_zero_scope() {
    let shell = kv(&[("char02.balloon.syncscale", "true")]);
    let (sync, events) = capture(|| read_balloon_syncscale(&kv(&[]), &shell));
    assert_eq!(sync, BalloonSyncScale::default());
    assert!(events.is_empty(), "{events:?}");
}

/// u32 に収まらない `char<n>.` の番号は集合に入れない（`4294967296` が 0 番へ切り詰められない）。
#[cfg(target_pointer_width = "64")]
#[test]
fn shell_syncscale_ignores_scope_beyond_u32() {
    let shell = kv(&[("char4294967296.balloon.syncscale", "true")]);
    let sync = read_balloon_syncscale(&kv(&[]), &shell);
    assert_eq!(sync, BalloonSyncScale::default());
}

/// 4 つの綴りはゴーストの descript でも同じに読む（スコープの付かない綴りはすべてのスコープへ落ちる）。
#[test]
fn ghost_syncscale_reads_all_four_spellings() {
    for (key, scope) in [
        ("sakura.balloon.syncscale", 0u32),
        ("kero.balloon.syncscale", 1),
        ("char0.balloon.syncscale", 0),
        ("char1.balloon.syncscale", 1),
        ("char3.balloon.syncscale", 3),
    ] {
        let sync = read_balloon_syncscale(&kv(&[(key, "true")]), &kv(&[]));
        for other in 0..5u32 {
            assert_eq!(
                sync.is_synced(other),
                other == scope,
                "key={key} scope={other}"
            );
        }
    }
    let unscoped = read_balloon_syncscale(&kv(&[("balloon.syncscale", "true")]), &kv(&[]));
    assert!((0..5u32).all(|scope| unscoped.is_synced(scope)));
}

/// 同じ綴りが両方に書かれていればシェルの値を使う: シェルの `false` はゴーストの `true` に勝つ。
#[test]
fn shell_false_beats_ghost_true_for_the_same_spelling() {
    let unscoped = read_balloon_syncscale(
        &kv(&[("balloon.syncscale", "true")]),
        &kv(&[("balloon.syncscale", "false")]),
    );
    assert!(!unscoped.is_synced(0) && !unscoped.is_synced(2));

    let scoped = read_balloon_syncscale(
        &kv(&[("kero.balloon.syncscale", "true")]),
        &kv(&[("kero.balloon.syncscale", "false")]),
    );
    assert!(!scoped.is_synced(1));

    let numbered = read_balloon_syncscale(
        &kv(&[("char2.balloon.syncscale", "true")]),
        &kv(&[("char2.balloon.syncscale", "false")]),
    );
    assert!(!numbered.is_synced(2));
}

/// スコープつきの指定は、スコープの付かない指定に勝つ（どちらの段に書かれていても）。
#[test]
fn scoped_syncscale_beats_unscoped() {
    let scoped_false = read_balloon_syncscale(
        &kv(&[("balloon.syncscale", "true")]),
        &kv(&[
            ("sakura.balloon.syncscale", "false"),
            ("char2.balloon.syncscale", "false"),
        ]),
    );
    assert!(!scoped_false.is_synced(0));
    assert!(scoped_false.is_synced(1));
    assert!(!scoped_false.is_synced(2));

    let ghost_scoped = read_balloon_syncscale(
        &kv(&[("kero.balloon.syncscale", "false")]),
        &kv(&[("balloon.syncscale", "true")]),
    );
    assert!(ghost_scoped.is_synced(0));
    assert!(!ghost_scoped.is_synced(1));
}

/// ゴーストとシェルの別々の綴りは重なって効く。
#[test]
fn ghost_and_shell_syncscale_layer_by_spelling() {
    let both = read_balloon_syncscale(
        &kv(&[("balloon.syncscale", "true")]),
        &kv(&[("kero.balloon.syncscale", "true")]),
    );
    assert!(both.is_synced(0) && both.is_synced(1) && both.is_synced(3));

    let shell_only = read_balloon_syncscale(
        &kv(&[("balloon.syncscale", "false")]),
        &kv(&[("kero.balloon.syncscale", "true")]),
    );
    assert!(!shell_only.is_synced(0));
    assert!(shell_only.is_synced(1));
}

/// 前後の空白を除いて大文字小文字を問わず `true` のときだけ有効。ほかは「指定なし」で、警告を出さず
/// 警告より下の段に `synced = false` を残す。
#[test]
fn syncscale_values_other_than_true_mean_unspecified() {
    for (raw, synced) in [
        ("true", true),
        (" true ", true),
        ("false", false),
        ("", false),
        ("True", true),
        ("TRUE", true),
        ("1", false),
    ] {
        let (sync, events) = capture(|| {
            read_balloon_syncscale(
                &kv(&[("balloon.syncscale", raw)]),
                &kv(&[("sakura.balloon.syncscale", raw)]),
            )
        });
        assert_eq!(sync.is_synced(0), synced, "raw={raw:?}");
        assert_eq!(sync.is_synced(1), synced, "raw={raw:?}");
        assert_eq!(events.len(), 2, "raw={raw:?}: {events:?}");
        for ev in &events {
            assert_eq!(ev.level, tracing::Level::DEBUG, "raw={raw:?}");
            assert_eq!(ev.expect_field("value"), format!("{raw:?}"));
            assert_eq!(ev.expect_field("synced"), synced.to_string());
        }
    }
}

/// どちらにも書かれていなければ指定なしで、記録も残さない。
#[test]
fn unwritten_syncscale_is_unspecified_silently() {
    let (sync, events) =
        capture(|| read_balloon_syncscale(&kv(&[("name", "x")]), &kv(&[("name", "y")])));
    assert_eq!(sync, BalloonSyncScale::default());
    assert!(!sync.is_synced(0));
    assert!(events.is_empty(), "{events:?}");
}

/// 書かれたスコープと書かれていないスコープの候補の並びの口。
#[test]
fn written_and_unwritten_candidate_accessors() {
    let ds = read_default_surfaces(&kv(&[
        ("kero.seriko.defaultsurface", "5"),
        ("char3.seriko.defaultsurface", "10"),
    ]));
    let written = ds.written_candidates();
    assert_eq!(written.keys().copied().collect::<Vec<_>>(), [1, 3]);
    assert_eq!(written[&1], [5, 10]);
    assert_eq!(written[&3], [10]);
    assert_eq!(DefaultSurfaces::unwritten_candidates(0), [0]);
    assert_eq!(DefaultSurfaces::unwritten_candidates(4), [10]);
}
