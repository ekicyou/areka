//! 着せ替えの一覧の値の檻。
//!
//! 借り口は甲（直に借りた相手・面 100・鍵 1000 番台）と乙（相手の相手・面 200・鍵 2000 番台）。

use dola::cue::ActorKey;
use dola::time::testing::at_ms;

use super::{DressItem, dress_list};
use crate::bind::tests::groups_of;
use crate::bind::{apply_bind_directive, parse_bind_directive};
use crate::test_support::lenders_of;
use crate::{BindChoicePolicy, BindResolver, DefaultBinds, ScopeStates, SurfaceTarget};

/// 自前。服の赤は着ず、服は複数着けられる。kero は帽子だけ。
const OWN: &str = "charset,UTF-8\r\n\
    sakura.bindgroup10.name,小物,鈴\r\nsakura.bindgroup10.default,1\r\n\
    sakura.bindgroup11.name,服,赤\r\nsakura.bindoption0.group,服,multiple\r\n\
    sakura.bindgroup12.name,小物,傘\r\nsakura.bindgroup12.hover,頭\r\n\
    kero.bindgroup10.name,帽子,麦わら\r\nkero.bindgroup10.default,1\r\n";

/// 相手の表。書かれた順は名前の順と違う。服の赤を初めから着る。服の鈴は、自前の小物の鈴とは別の物。
const LENT: &str = "charset,UTF-8\r\n\
    sakura.bindgroup12.name,服,鈴\r\nsakura.bindgroup10.name,帽子,麦わら\r\n\
    sakura.bindoption0.group,帽子,mustselect\r\n\
    sakura.bindgroup11.name,服,赤\r\nsakura.bindgroup11.default,1\r\n";

fn stage(own: &str, lenders: usize) -> (ScopeStates, BindResolver) {
    let own = groups_of(own);
    let lent = [true, false][..lenders]
        .iter()
        .map(|&direct| (groups_of(LENT).remove(&0).expect("表"), direct))
        .collect();
    let lenders = lenders_of(lent);
    (
        ScopeStates::new(DefaultBinds::with_lenders(&own, lenders.clone())),
        BindResolver::with_lenders(&own, lenders),
    )
}

fn show(states: &mut ScopeStates, scope: &str, surface: u32) {
    states.apply(&ActorKey::from(scope), SurfaceTarget::Show(surface));
}

/// 1 件を `カテゴリ/パーツ` と、選び方（`!`＝mustselect・`*`＝multiple）と、着けていれば `+` で書く。
fn listed(states: &ScopeStates, resolver: &BindResolver, scope: &str) -> Vec<String> {
    dress_list(resolver, states, &ActorKey::from(scope))
        .into_iter()
        .map(|item: DressItem| {
            let policy = match item.policy {
                BindChoicePolicy::Default => "",
                BindChoicePolicy::MustSelect => "!",
                BindChoicePolicy::Multiple => "*",
            };
            let worn = if item.worn { "+" } else { "" };
            format!("{}/{}{policy}{worn}", item.category, item.part)
        })
        .collect()
}

const OWN_ONLY: [&str; 3] = ["小物/鈴+", "服/赤*", "小物/傘"];

/// まだ何も出していないか、自前の面なら、自前の表だけを書かれた順に返す。
#[test]
fn the_own_table_alone_is_listed_until_a_lent_surface_is_shown() {
    let (mut states, resolver) = stage(OWN, 2);
    assert_eq!(listed(&states, &resolver, "0"), OWN_ONLY);
    show(&mut states, "0", 10);
    assert_eq!(listed(&states, &resolver, "0"), OWN_ONLY);
    assert_eq!(listed(&states, &resolver, "1"), ["帽子/麦わら+"]);
}

/// 今の借り口の書かれた順、続けて自前の残り。同じ名前は 1 件で、値は借り口の方。出どころが替われば次の一覧も替わる。
#[test]
fn the_shown_lender_comes_first_and_a_shared_name_appears_once() {
    let (mut states, resolver) = stage(OWN, 2);
    // 甲は直に借りた相手なので、服の赤は自前の値（着ない・multiple）になる。
    show(&mut states, "0", 100);
    assert_eq!(
        listed(&states, &resolver, "0"),
        ["服/鈴*", "帽子/麦わら!", "服/赤*", "小物/鈴+", "小物/傘"]
    );
    // 乙は相手の値のまま。同じ名前の自前の赤は着ていないが、乙の赤が出る。
    show(&mut states, "0", 200);
    assert_eq!(
        listed(&states, &resolver, "0"),
        ["服/鈴", "帽子/麦わら!", "服/赤+", "小物/鈴+", "小物/傘"]
    );
}

/// 隠れている間は、隠れる前の面の出どころの一覧。
#[test]
fn a_hidden_scope_lists_the_lender_it_last_showed() {
    let (mut states, resolver) = stage(OWN, 2);
    show(&mut states, "0", 200);
    states.apply(&ActorKey::from("0"), SurfaceTarget::Hide);
    assert_eq!(
        listed(&states, &resolver, "0"),
        ["服/鈴", "帽子/麦わら!", "服/赤+", "小物/鈴+", "小物/傘"]
    );
}

/// 着けているかは操作に従い、当たり判定に乗っただけの物は着けていない。
#[test]
fn worn_follows_operations_and_ignores_hover() {
    let (mut states, resolver) = stage(OWN, 0);
    let scope = ActorKey::from("0");
    show(&mut states, "0", 10);
    states.set_hover(&scope, Some("頭"), at_ms(0));
    assert!(states.current_binds(&scope).contains(12));
    assert_eq!(listed(&states, &resolver, "0"), OWN_ONLY);
    let off = parse_bind_directive(&["小物", "鈴", "0"]);
    apply_bind_directive(&mut states, &resolver, &scope, &off);
    assert_eq!(
        listed(&states, &resolver, "0"),
        ["小物/鈴", "服/赤*", "小物/傘"]
    );
}

/// 自前の表に無いスコープは今の借り口の分だけ。数でないスコープは空。
#[test]
fn a_scope_without_an_own_table_lists_the_lender_only() {
    let (mut states, resolver) = stage(OWN, 2);
    assert!(listed(&states, &resolver, "2").is_empty());
    show(&mut states, "2", 200);
    assert_eq!(
        listed(&states, &resolver, "2"),
        ["服/鈴", "帽子/麦わら!", "服/赤+"]
    );
    show(&mut states, "x", 200);
    assert!(listed(&states, &resolver, "x").is_empty());
}
