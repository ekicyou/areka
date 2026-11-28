//! `shell_box_assets.rs` の兄弟テスト。
//!
//! 面の表と箱の表はテストの中の surfaces.txt の文面から組む（検体は読まない）。別名の写しと
//! 在るサーフェス番号は本番と同じく `EmoWorld::alias_snapshot`・`EmoWorld::surface_ids` から採る。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use areka_emo_compose::{EmoWorld, box_index, fold_boxes};
use areka_emo_text::actor::SurfaceRef;
use areka_emo_text::state::SurfaceKeyOutcome;
use areka_parsers::shell::{parse, parse_boxes};
use areka_sakura::ActorKey;
use areka_seriko::SurfaceResolver;

use super::{ShellBoxAssets, box_font_search_dirs, resolve_for_text};

/// 箱のある `surface1000`。シェルに 9999 は無い。別名 `egao` は 1000 を、`nai` は 9999 を先頭に持つ。
const SHELL: &str = "\
balloon.fuda
{
size,100,50
}
surface1000
{
element1,balloon,fuda,0,0
}
kero.surface.alias
{
egao,[1000]
nai,[9999,1000]
}
";

/// 本番と同じ材料（別名の写しで組んだ seriko の解決器・面の表に在る番号）を文面から組む。
fn resolver_and_ids() -> (SurfaceResolver, BTreeSet<u32>) {
    let world = EmoWorld::build(&parse(SHELL));
    let (layout, report) = fold_boxes(&parse_boxes(SHELL), &BTreeMap::new(), &world);
    assert_eq!(report.issues, vec![], "文面は誤りを持たない");
    assert_eq!(layout.placements(1000).len(), 1, "surface1000 は箱を持つ");
    let ids: BTreeSet<u32> = world.surface_ids().collect();
    assert_eq!(ids, BTreeSet::from([1000]), "シェルに在るのは 1000 だけ");
    (SurfaceResolver::from_keys(world.alias_snapshot()), ids)
}

/// 別名の表の持ち主（`kero.surface.alias`）の話し手。
fn kero() -> ActorKey {
    ActorKey::from("1")
}

#[test]
fn text_routing_carries_box_index_and_surface_ids() {
    let world = EmoWorld::build(&parse(SHELL));
    let (layout, _) = fold_boxes(&parse_boxes(SHELL), &BTreeMap::new(), &world);
    let expected_boxes = box_index(&layout);
    let assets = ShellBoxAssets {
        layout,
        surface_ids: world.surface_ids().collect(),
        ..ShellBoxAssets::default()
    };
    let routing = assets.text_routing();
    assert_eq!(routing.boxes, expected_boxes);
    assert!(!routing.boxes.is_empty(), "surface1000 は箱を持つ");
    assert_eq!(routing.surface_ids, BTreeSet::from([1000]));
    assert_eq!(ShellBoxAssets::default().text_routing(), Default::default());
}

#[test]
fn font_search_dirs_are_shell_then_ghost() {
    let dirs = box_font_search_dirs(
        Path::new("ghost/a/shell/master"),
        Path::new("ghost/a/ghost/master"),
    );
    assert_eq!(
        dirs,
        vec![
            PathBuf::from("ghost/a/shell/master"),
            PathBuf::from("ghost/a/ghost/master"),
        ]
    );
}

#[test]
fn surface_in_shell_is_show() {
    let (resolver, ids) = resolver_and_ids();
    assert_eq!(
        resolve_for_text(&resolver, &ids, &kero(), SurfaceRef::Key("1000")),
        SurfaceKeyOutcome::Show(1000)
    );
}

#[test]
fn surface_missing_from_shell_is_unresolved() {
    let (resolver, ids) = resolver_and_ids();
    assert_eq!(
        resolve_for_text(&resolver, &ids, &kero(), SurfaceRef::Key("9999")),
        SurfaceKeyOutcome::Unresolved
    );
}

#[test]
fn alias_follows_its_first_id() {
    let (resolver, ids) = resolver_and_ids();
    assert_eq!(
        resolve_for_text(&resolver, &ids, &kero(), SurfaceRef::Key("egao")),
        SurfaceKeyOutcome::Show(1000)
    );
    // 先頭が 9999（シェルに無い）なら、後ろに 1000 があっても解決できない（seriko と同じ先頭固定）。
    assert_eq!(
        resolve_for_text(&resolver, &ids, &kero(), SurfaceRef::Key("nai")),
        SurfaceKeyOutcome::Unresolved
    );
}

#[test]
fn minus_one_is_hide() {
    let (resolver, ids) = resolver_and_ids();
    assert_eq!(
        resolve_for_text(&resolver, &ids, &kero(), SurfaceRef::Key("-1")),
        SurfaceKeyOutcome::Hide
    );
}

#[test]
fn unreadable_key_is_unresolved() {
    let (resolver, ids) = resolver_and_ids();
    for key in ["shiranai", "", "-2", "4294967296"] {
        assert_eq!(
            resolve_for_text(&resolver, &ids, &kero(), SurfaceRef::Key(key)),
            SurfaceKeyOutcome::Unresolved,
            "{key:?}"
        );
    }
}

#[test]
fn alias_belongs_to_its_speaker() {
    let (resolver, ids) = resolver_and_ids();
    assert_eq!(
        resolve_for_text(
            &resolver,
            &ids,
            &ActorKey::from("0"),
            SurfaceRef::Key("egao")
        ),
        SurfaceKeyOutcome::Unresolved,
        "本体は相方の別名を引かない"
    );
}

#[test]
fn resolved_id_skips_the_alias_and_checks_the_shell() {
    let world = EmoWorld::build(&parse(
        "surface10
{
}
surface20
{
}
kero.surface.alias
{
10,[20]
}
",
    ));
    let resolver = SurfaceResolver::from_keys(world.alias_snapshot());
    let ids: BTreeSet<u32> = world.surface_ids().collect();
    assert_eq!(
        resolve_for_text(&resolver, &ids, &kero(), SurfaceRef::Key("10")),
        SurfaceKeyOutcome::Show(20),
        "台本の鍵は別名を通る"
    );
    assert_eq!(
        resolve_for_text(&resolver, &ids, &kero(), SurfaceRef::Id(10)),
        SurfaceKeyOutcome::Show(10)
    );
    assert_eq!(
        resolve_for_text(&resolver, &ids, &kero(), SurfaceRef::Id(30)),
        SurfaceKeyOutcome::Unresolved,
        "面の表に無い番号は解けない"
    );
}
