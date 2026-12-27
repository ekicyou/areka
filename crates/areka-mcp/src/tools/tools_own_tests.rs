//! 独自のツールの表と 14 本の登録の決定論テスト（実ソケットなし）。

use std::collections::BTreeSet;

use super::*;

fn specs(registry: &ToolRegistry) -> Vec<ToolSpec> {
    registry.entries().iter().map(|(s, _)| s.clone()).collect()
}

/// 14 本・先頭 10 本は SSP の表（`TABLE`）と同じ並びと定義・11 本目は `check_script`・12 本目は `set_property`・13 本目は `wait_user_response`・14 本目は `query_shiori`。
#[test]
fn all_entrances_is_ssp_ten_then_own_rows() {
    let (all, _rx) = all_entrances(REPLY_WAIT);
    let (ssp, _rx) = register_rows(TABLE, REPLY_WAIT);
    let all = specs(&all);
    assert_eq!(all.len(), 14);
    assert_eq!(&all[..10], specs(&ssp).as_slice());
    assert_eq!(all[10].name, "check_script");
    assert_eq!(all[11].name, "set_property");
    assert_eq!(all[12].name, "wait_user_response");
    assert_eq!(all[13].name, "query_shiori");
}

/// 名前の重複 0（登録口は後勝ちで畳むので、表の全行の名前で見る）・独自の表の各行が登録表に在る。
#[test]
fn own_rows_are_registered_without_duplicate_names() {
    let names: Vec<String> = rows()
        .map(|(def, _)| spec_from_definition(def).unwrap().name)
        .collect();
    let unique: BTreeSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), names.len(), "名前が重なっている: {names:?}");

    let (all, _rx) = all_entrances(REPLY_WAIT);
    let all = specs(&all);
    for (def, _, _) in OWN_TABLE {
        let own = spec_from_definition(def).unwrap();
        assert!(all.contains(&own), "{} が登録表に無い", own.name);
    }
}

/// `all_specs` の列は、本番の登録表（`all_entrances`）の
/// 定義の列と同じ名前・同じ順・同じ中身（中継の組み込みの一覧はこの列から組む）。
#[test]
fn all_specs_equals_the_specs_of_the_production_registry() {
    let (all, _rx) = all_entrances(REPLY_WAIT);
    assert_eq!(all_specs(), specs(&all));
    assert_eq!(all_specs()[11].name, "set_property");
    assert_eq!(all_specs()[12].name, "wait_user_response");
    assert_eq!(all_specs()[13].name, "query_shiori");
}
