//! 喋った中身（[`SpokenTalk`]）の種類の語の並びと比較の決まりの検証テスト。

use super::*;

fn talk(sstp_send_owned: bool, notranslate: bool) -> SpokenTalk {
    SpokenTalk::new(
        Arc::from("\\0hi\\e"),
        None,
        SpokenKinds {
            sstp_send_owned,
            notranslate,
        },
    )
}

#[test]
fn kinds_wire_is_empty_without_marks() {
    assert_eq!(talk(false, false).kinds_wire(true), "");
}

#[test]
fn kinds_wire_sstp_send_owned() {
    assert_eq!(talk(true, false).kinds_wire(true), "sstp-send,owned");
}

#[test]
fn kinds_wire_notranslate() {
    assert_eq!(talk(false, true).kinds_wire(false), "notranslate");
}

#[test]
fn kinds_wire_puts_break_first_in_ukadoc_order() {
    let t = talk(true, true);
    t.mark_broken();
    assert_eq!(t.kinds_wire(true), "break,sstp-send,owned,notranslate");
}

#[test]
fn kinds_wire_break_only_alone() {
    let t = talk(false, false);
    t.mark_broken();
    assert_eq!(t.kinds_wire(true), "break");
}

#[test]
fn kinds_wire_never_has_break_at_start() {
    let t = talk(true, false);
    t.mark_broken();
    assert_eq!(t.kinds_wire(false), "sstp-send,owned");
}

#[test]
fn broken_flag_starts_false_and_sticks() {
    let t = talk(false, false);
    assert!(!t.was_broken());
    t.mark_broken();
    assert!(t.was_broken());
}

#[test]
fn equality_ignores_the_broken_flag() {
    let a = talk(true, false);
    let b = talk(true, false);
    a.mark_broken();
    assert_eq!(a, b);
}

#[test]
fn equality_compares_script_heard_and_kinds() {
    let heard = Arc::new(HeardEvent {
        id: Arc::from("OnTalk"),
        references: Arc::from("a\u{1}b"),
    });
    let base = SpokenTalk::new(Arc::from("x"), Some(heard.clone()), SpokenKinds::default());
    assert_eq!(
        base,
        SpokenTalk::new(Arc::from("x"), Some(heard), SpokenKinds::default())
    );
    assert_ne!(
        base,
        SpokenTalk::new(Arc::from("y"), base.heard.clone(), base.kinds)
    );
    assert_ne!(base, SpokenTalk::new(Arc::from("x"), None, base.kinds));
    assert_ne!(base, talk(true, false));
}
