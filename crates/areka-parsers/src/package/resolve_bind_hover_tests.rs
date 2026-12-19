//! resolve_bind_hover_tests — `bindgroupN.hover,名前` の読みの兄弟テスト。

use std::fs;

use log_capture_kit::CapturedEvent;
use temp_path_kit::TempPath;

use super::read_bindgroup_defaults;
use crate::charset::DefaultEncoding;
use crate::package::model::BindGroupDefaults;
use crate::shell::CollisionName;

fn read(tag: &str, body: &str) -> (BindGroupDefaults, Vec<CapturedEvent>) {
    let dir = TempPath::new(&format!("parsers-bind-hover-{tag}"));
    fs::write(dir.path().join("descript.txt"), body.as_bytes()).expect("write descript.txt");
    let (d, events) =
        log_capture_kit::capture(|| read_bindgroup_defaults(dir.path(), DefaultEncoding::Utf8));
    let warns = events
        .into_iter()
        .filter(|e| e.level == tracing::Level::WARN)
        .collect();
    (d, warns)
}

fn name(s: &str) -> CollisionName {
    CollisionName::new(s.to_owned())
}

#[test]
fn hover_key_is_read_per_scope_and_group() {
    let (d, warns) = read(
        "scopes",
        "charset,UTF-8\nsakura.bindgroup1500.hover,閉じる\nkero.bindgroup3.hover, 頭 \nchar2.bindgroup7.hover,腕\n",
    );
    assert!(warns.is_empty(), "{warns:?}");
    assert_eq!(d[&0].hover.get(&1500), Some(&name("閉じる")));
    assert_eq!(d[&1].hover.get(&3), Some(&name("頭")));
    assert_eq!(d[&2].hover.get(&7), Some(&name("腕")));
}

#[test]
fn empty_hover_name_warns_and_is_not_read() {
    let (d, warns) = read("empty", "sakura.bindgroup1500.hover,  \n");
    assert!(d.get(&0).is_none_or(|b| b.hover.is_empty()), "{d:?}");
    assert_eq!(warns.len(), 1, "{warns:?}");
    let w = &warns[0];
    assert_eq!(w.field("key"), Some("sakura.bindgroup1500.hover"), "{w:?}");
    assert_eq!(w.field("line"), Some("1"), "{w:?}");
    assert_eq!(w.field("scope"), Some("0"), "{w:?}");
    assert_eq!(w.field("group"), Some("1500"), "{w:?}");
    assert!(w.field("spelling").is_some(), "{w:?}");
    assert!(w.field("reason").is_some(), "{w:?}");
}

#[test]
fn later_line_wins_for_the_same_hover_key() {
    let (d, warns) = read(
        "dup",
        "sakura.bindgroup1500.hover,先\nsakura.bindgroup1500.hover,後\n",
    );
    assert!(warns.is_empty(), "{warns:?}");
    assert_eq!(d[&0].hover.get(&1500), Some(&name("後")));
    assert_eq!(d[&0].hover.len(), 1);
}

#[test]
fn bad_group_number_warns_and_other_keys_are_unchanged() {
    let (d, warns) = read(
        "others",
        "sakura.bindgroup010.hover,x\nsakura.bindgroup5.default,1\nsakura.bindgroup5.name,服,A\nsakura.bindoption1.group,服,mustselect\n",
    );
    assert_eq!(warns.len(), 1, "{warns:?}");
    let b = &d[&0];
    assert!(b.hover.is_empty());
    assert_eq!(b.default_on, vec![5]);
    assert_eq!(b.names.len(), 1);
    assert_eq!(b.mustselect, vec!["服".to_owned()]);
}
