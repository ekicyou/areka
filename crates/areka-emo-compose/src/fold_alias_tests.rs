//! 別名と面の名前を持ち主ごとに表へ畳む檻。

use areka_parsers::shell::{Shell, parse, parse_alias_file};

use crate::fold::fold_shell_with;
use crate::plan_test_support::{fresh_world, snapshot_world};
use crate::surface_keys::SurfaceKeys;
use crate::world::{AliasMap, Records};

fn fold(shell: &Shell) -> SurfaceKeys {
    let mut world = fresh_world();
    fold_shell_with(&mut world, shell, Records::Emit);
    world.resource::<AliasMap>().0.clone()
}

#[test]
fn same_character_same_key_is_last_wins_and_characters_stay_apart() {
    let keys = fold(&parse(
        "sakura.surface.alias\n{\n笑顔,[5]\n笑顔,[6,7]\n}\nkero.surface.alias\n{\n笑顔,[10]\n}\nchar2.surface.alias\n{\n笑顔,[20]\n}\n",
    ));
    assert_eq!(keys.character_alias(0, "笑顔"), Some(&[6, 7][..]));
    assert_eq!(keys.character_alias(1, "笑顔"), Some(&[10][..]));
    assert_eq!(keys.character_alias(2, "笑顔"), Some(&[20][..]));
    assert_eq!(keys.surface_name("笑顔"), None);
}

#[test]
fn surfaces_txt_beats_alias_txt_and_one_sided_keys_both_remain() {
    let mut shell = parse("sakura.surface.alias\n{\n笑顔,[5]\n怒り,[8]\n}\n");
    let file = parse_alias_file("sakura.surface.alias\n{\n笑顔,[1]\n泣き,[3]\n}\n");
    assert!(file.issues.is_empty());
    shell.prepend_aliases(file.aliases);

    let keys = fold(&shell);
    assert_eq!(keys.character_alias(0, "笑顔"), Some(&[5][..]));
    assert_eq!(keys.character_alias(0, "怒り"), Some(&[8][..]));
    assert_eq!(keys.character_alias(0, "泣き"), Some(&[3][..]));
}

#[test]
fn same_surface_name_on_two_surfaces_is_the_later_surface() {
    let keys = fold(&parse(
        "surface3\n{\nname,通常\n}\nsurface9\n{\nname,通常\n}\n",
    ));
    assert_eq!(keys.surface_name("通常"), Some(&[9][..]));
    assert_eq!(keys.character_alias(0, "通常"), None);
}

#[test]
fn folding_twice_gives_equal_tables() {
    let shell = parse(
        "surface0\n{\nname,通常\n}\nsakura.surface.alias\n{\n笑顔,[0]\n}\nkero.surface.alias\n{\n笑顔,[10]\n}\n",
    );
    let mut w1 = fresh_world();
    fold_shell_with(&mut w1, &shell, Records::Emit);
    let mut w2 = fresh_world();
    fold_shell_with(&mut w2, &shell, Records::Emit);
    let (s1, s2) = (snapshot_world(&w1), snapshot_world(&w2));
    assert!(!s1.1.is_empty());
    assert_eq!(s1, s2);
}
