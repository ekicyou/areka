//! 本物の検体（dot_sakura・emo2）の別名を、解決器・文字の層・strict の判定が同じに解く檻。
//!
//! 別名の効く行の期待は、別名を読まなかったときの答え（番号のまま・解けない）と違う値にしてある。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use areka_emo_atlas::{AnimationLimits, WicDecoderArm};
use areka_emo_compose::{BulkRef, KeyTable, Lenders, LentKeys};
use areka_emo_text::actor::SurfaceRef;
use areka_emo_text::state::SurfaceKeyOutcome;
use areka_placement::DefaultSurfaces;
use areka_sakura::strict::DetectionPoint;
use areka_seriko::{
    DisplayCommand, MockSurfaceOutput, SerikoLoopConfig, SkinFacts, SurfaceResolver, SurfaceTarget,
    spawn_seriko, surface_missing,
};
use dola::cue::ActorKey;
use dola::time::testing::at_ms;
use sample_ghost_kit::SampleRoot;

use super::{ShellAssets, build_shell_assets_with_limits};
use crate::sample_test_support::emo2_root;
use crate::shell_box_assets::resolve_for_text;
use crate::shell_carry::{CarriedShow, decide, emit_shows};

/// 3 つの道を通す前の、あるべき答え。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Show(u32),
    Hide,
    Unresolved,
    /// 解けたがシェルに無い面。
    Absent(u32),
}

fn shell_assets(ghost_root: &Path) -> ShellAssets {
    let decoder = WicDecoderArm::new().expect("WIC のデコーダを作れる");
    build_shell_assets_with_limits(
        ghost_root,
        None,
        &areka_emo_present::shell_locator::NoLocator,
        &[0, 1],
        96,
        &DefaultSurfaces::builtin(),
        areka_emo_compose::ComposeMode::U8,
        &decoder,
        AnimationLimits::default(),
    )
    .expect("検体のシェルの資産を組める")
}

/// 解決器・文字の層の閉包と同じ解き・strict の判定のそれぞれが `expected` と同じ答えを出す。
fn assert_three_paths_agree(assets: &ShellAssets, cases: &[(u32, &str, Answer)]) {
    let text_resolver = SurfaceResolver::from_keys(assets.boxes.aliases.clone());
    let facts = SkinFacts::from_keys(
        assets.shells[0].emo_world.alias_snapshot(),
        assets
            .shells
            .iter()
            .map(|s| (s.scope, s.emo_world.surface_ids().collect()))
            .collect(),
        BTreeMap::new(),
    );
    let ids = &assets.boxes.surface_ids;
    for &(scope, key, expected) in cases {
        let actor = ActorKey::from(scope.to_string());
        let resolved = match assets.resolver.resolve(&actor, key) {
            SurfaceTarget::Show(id) if ids.contains(&id) => Answer::Show(id),
            SurfaceTarget::Show(id) => Answer::Absent(id),
            SurfaceTarget::Hide => Answer::Hide,
            SurfaceTarget::Unresolved => Answer::Unresolved,
        };
        assert_eq!(resolved, expected, "解決器: scope {scope} の {key}");

        // 文字の層は面の表に無い番号へ切り替えないので、無い面も解けないになる。
        let text_expected = match expected {
            Answer::Show(id) => SurfaceKeyOutcome::Show(id),
            Answer::Hide => SurfaceKeyOutcome::Hide,
            Answer::Unresolved | Answer::Absent(_) => SurfaceKeyOutcome::Unresolved,
        };
        assert_eq!(
            resolve_for_text(&text_resolver, ids, &actor, SurfaceRef::Key(key)),
            text_expected,
            "文字の層: scope {scope} の {key}"
        );

        let strict_expected = match expected {
            Answer::Show(_) | Answer::Hide => None,
            Answer::Unresolved => Some(DetectionPoint::SurfaceUnresolved),
            Answer::Absent(_) => Some(DetectionPoint::SurfaceAbsent),
        };
        assert_eq!(
            surface_missing(&facts, scope, key),
            strict_expected,
            "strict と台本の検査: scope {scope} の {key}"
        );
    }
}

#[test]
fn dot_sakura_aliases_agree_across_resolver_text_and_strict() {
    let sample = SampleRoot::acquire("dot_sakura").expect("dot_sakura は登記済みの検体");
    let assets = shell_assets(sample.folder());
    assert_three_paths_agree(
        &assets,
        &[
            (0, "9", Answer::Show(7)),
            (1, "13", Answer::Show(11)),
            // 相方の 9 は別名が無いので番号のまま、シェルに面 9 は無い。
            (1, "9", Answer::Absent(9)),
            (0, "-1", Answer::Hide),
            (0, "存在しない名前", Answer::Unresolved),
            (1, "存在しない名前", Answer::Unresolved),
        ],
    );
}

#[test]
fn emo2_kero_aliases_agree_across_resolver_text_and_strict() {
    let assets = shell_assets(&emo2_root());
    assert_three_paths_agree(
        &assets,
        &[
            (1, "0", Answer::Show(2100)),
            (1, "10", Answer::Show(2110)),
            (0, "存在しない名前", Answer::Unresolved),
            (1, "存在しない名前", Answer::Unresolved),
        ],
    );
}

/// まとめ書きを載せたシェルでも、3 つの道の答えが揃う。
#[test]
fn bulk_rows_agree_across_resolver_text_and_strict() {
    let mut assets = shell_assets(&emo2_root());
    let table = KeyTable {
        shared: BTreeMap::new(),
        aliases: BTreeMap::from([("照れ".into(), vec![2106])]),
        names: BTreeMap::new(),
        numbers: BTreeMap::from([(1, 2110), (2, 987_654)]),
        bulks: Vec::new(),
    };
    let lent = LentKeys {
        known: assets.boxes.surface_ids.clone(),
        shared_bulks: vec![BulkRef {
            prefix: "まりか/".into(),
            table: 0,
        }],
        scope_bulks: BTreeMap::new(),
        tables: [table].into(),
    };
    for shell in &mut assets.shells {
        shell
            .emo_world
            .set_lenders(Arc::new(Lenders::default()), lent.clone());
    }
    let keys = assets.shells[0].emo_world.alias_snapshot();
    assets.resolver = SurfaceResolver::from_keys(keys.clone());
    assets.boxes.aliases = keys;
    assert_three_paths_agree(
        &assets,
        &[
            (0, "まりか/1", Answer::Show(2110)),
            (1, "まりか/照れ", Answer::Show(2106)),
            (0, "まりか/2", Answer::Absent(987_654)),
            (0, "まりか/-1", Answer::Unresolved),
            (0, "まりか/3", Answer::Unresolved),
            (1, "0", Answer::Show(2100)),
        ],
    );
}

/// 読み直しで出し直す面は別名を通らない: 相方の既定の面 10 は、別名 `10,[2110]` のある emo2 でも 10 のまま。
#[test]
fn emo2_reload_keeps_kero_default_surface_without_alias() {
    let ShellAssets {
        resolver,
        static_binds,
        bind_resolver,
        boxes,
        ..
    } = shell_assets(&emo2_root());
    assert_eq!(
        resolver.resolve(&ActorKey::from("1"), "10"),
        SurfaceTarget::Show(2110),
        "較正: 台本の相方の \\s[10] は別名で 2110"
    );
    let shown = decide(
        &Default::default(),
        10,
        &DefaultSurfaces::builtin().candidates(1),
        |id| boxes.surface_ids.contains(&id),
    );
    assert_eq!(shown, CarriedShow::Carried(10));

    let out = MockSurfaceOutput::new();
    let records = out.records();
    let (mut sink, handle) = spawn_seriko(
        resolver,
        static_binds,
        bind_resolver,
        SerikoLoopConfig::disabled(),
        out,
    );
    emit_shows(&mut sink, at_ms(0), &[(1, shown)]);
    sink.close().expect("Close を送れる");
    handle.join().expect("Close で正常終了する");

    let kero_shows: Vec<u32> = records
        .lock()
        .unwrap()
        .iter()
        .filter_map(|c| match c {
            DisplayCommand::Show {
                scope, surface_id, ..
            } if *scope == ActorKey::from("1") => Some(*surface_id),
            _ => None,
        })
        .collect();
    assert_eq!(kero_shows, vec![10]);
}
