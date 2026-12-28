//! 頭の無い別名とまとめ書きを、解決器と台本の検査が同じに解くことの決定論テスト。

use std::sync::Arc;

use areka_emo_compose::{BulkRef, EmoWorld, KeyTable, Lenders, LentKeys};
use areka_parsers::shell::parse;

use super::*;
use crate::skin_facts::{SkinFacts, SkinLookup};

const LENT: u32 = 1_000_000_001;

fn world() -> EmoWorld {
    EmoWorld::build(&parse(
        "surface3\n{\nelement0,overlay,a.png,0,0\n}\n\
         surface.alias\n{\n名前,[3]\n}\n\
         sakura.surface.alias\n{\n名前,[4]\n}\n",
    ))
}

#[test]
fn unprefixed_alias_from_the_file_answers_for_every_speaker() {
    let resolver = SurfaceResolver::from_keys(world().alias_snapshot());
    for actor in ["0", "1", "2", "sakura"] {
        assert_eq!(
            resolver.resolve(&ActorKey::from(actor), "名前"),
            SurfaceTarget::Show(3),
            "{actor}"
        );
    }
}

#[test]
fn bulk_rows_answer_the_same_in_playback_and_script_check() {
    let bulk = |prefix: &str| BulkRef {
        prefix: prefix.into(),
        table: 0,
    };
    let mut world = world();
    world.set_lenders(
        Arc::new(Lenders::default()),
        LentKeys {
            known: BTreeSet::from([3, LENT]),
            shared_bulks: vec![bulk("まりか/")],
            scope_bulks: BTreeMap::from([(1, vec![bulk("")])]),
            tables: [KeyTable {
                shared: BTreeMap::new(),
                aliases: BTreeMap::from([("照れ".into(), vec![LENT])]),
                names: BTreeMap::new(),
                numbers: BTreeMap::from([(1, LENT)]),
                bulks: Vec::new(),
            }]
            .into(),
        },
    );
    let keys = world.alias_snapshot();
    let resolver = SurfaceResolver::from_keys(keys.clone());
    let facts = SkinFacts::from_keys(keys, BTreeMap::new(), BTreeMap::new());
    for (scope, key, expected) in [
        (0, "まりか/1", SurfaceTarget::Show(LENT)),
        (1, "まりか/照れ", SurfaceTarget::Show(LENT)),
        (0, "まりか/-1", SurfaceTarget::Unresolved),
        (0, "照れ", SurfaceTarget::Unresolved),
        (1, "照れ", SurfaceTarget::Show(LENT)),
        (0, "1", SurfaceTarget::Show(1)),
        (1, "1", SurfaceTarget::Show(LENT)),
        (1, "3", SurfaceTarget::Show(3)),
        (0, "1000000001", SurfaceTarget::Show(LENT)),
        (1, "-1", SurfaceTarget::Hide),
    ] {
        let actor = ActorKey::from(scope.to_string());
        assert_eq!(resolver.resolve(&actor, key), expected, "{scope} {key}");
        assert_eq!(facts.resolve_surface(scope, key), expected, "{scope} {key}");
    }
}
