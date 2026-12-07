//! `log_history` の上限（字数・バイト）の決定論テスト。

use super::*;

const AT: Stamp = Stamp {
    year: 2026,
    month: 12,
    day: 7,
    hour: 9,
    minute: 8,
};

/// 4 バイト・3 バイト・1 バイトの字を順に混ぜた `n` 字。
fn mixed(n: usize) -> String {
    ['𠮷', 'あ', 'a'].into_iter().cycle().take(n).collect()
}

/// 長さより大きな容量を持たせた文字列。
fn roomy(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 777);
    out.push_str(s);
    out
}

fn draft_of(kind: Kind, label: String, name: String, body: String) -> Draft {
    Draft {
        kind,
        label,
        name,
        body,
    }
}

fn long_draft(kind: Kind, seed: usize) -> Draft {
    draft_of(
        kind,
        roomy(&mixed(TEXT_CAP_CHARS + 1 + seed % 7)),
        mixed(TEXT_CAP_CHARS + 50),
        roomy(&mixed(TEXT_CAP_CHARS * 2 + seed % 11)),
    )
}

/// 3 欄とも 4,096 字の 4 バイトの字を切り詰めた 1 件（49,197 バイト）。
fn max_draft(kind: Kind) -> Draft {
    let s = "𠮷".repeat(TEXT_CAP_CHARS + 1);
    draft_of(kind, s.clone(), s.clone(), s)
}

/// 3 欄の和がちょうど 2,097 バイトの 1 件。
fn small_draft(kind: Kind) -> Draft {
    draft_of(kind, "L".into(), "N".into(), "x".repeat(2095))
}

fn tiny_draft(kind: Kind) -> Draft {
    draft_of(kind, "L".into(), "N".into(), "x".into())
}

fn assert_consistent(h: &History, kind: Kind) {
    let k = kind as usize;
    let sum: usize = h.rows[k].iter().map(|r| r.counted_bytes()).sum();
    assert_eq!(sum, h.bytes[k]);
    assert!(sum <= PER_KIND_BYTE_CAP);
    assert!(h.rows[k].len() <= PER_KIND_CAP);
    let max_chars = TEXT_CAP_CHARS + TRUNCATED_SUFFIX.len();
    for r in &h.rows[k] {
        for s in [&r.label, &r.name, &r.body] {
            assert_eq!(s.capacity(), s.len());
            assert!(s.chars().count() <= max_chars);
        }
    }
}

fn assert_ids_contiguous(h: &History, kind: Kind) {
    let ids: Vec<u64> = h.rows(kind).map(|r| r.id).collect();
    assert!(ids.windows(2).all(|w| w[1] == w[0] + 1));
    assert_eq!(ids.last().copied(), Some(h.last_id()));
}

#[test]
fn long_fields_keep_the_sum_within_the_byte_cap_on_every_push() {
    let mut h = History::new();
    for i in 0..1100 {
        h.push(AT, long_draft(Kind::Script, i));
        assert_consistent(&h, Kind::Script);
    }
    assert!(h.rows[Kind::Script as usize].len() < PER_KIND_CAP);
}

#[test]
fn oldest_records_drop_first_and_the_newest_stays() {
    let mut h = History::new();
    for _ in 0..60 {
        h.push(AT, max_draft(Kind::Error));
        assert_consistent(&h, Kind::Error);
    }
    let kept = h.rows[Kind::Error as usize].len();
    assert_eq!(
        kept,
        PER_KIND_BYTE_CAP / (3 * (TEXT_CAP_CHARS * 4 + TRUNCATED_SUFFIX.len()))
    );
    assert_ids_contiguous(&h, Kind::Error);
    assert_eq!(
        h.rows(Kind::Error).next().map(|r| r.id),
        Some(60 - kept as u64 + 1)
    );
    assert_eq!(h.last_id(), 60);
}

#[test]
fn pushing_one_kind_leaves_other_kinds_untouched() {
    let mut h = History::new();
    for i in 0..3 {
        h.push(AT, long_draft(Kind::Status, i));
        h.push(AT, long_draft(Kind::Network, i));
    }
    let status: Vec<Record> = h.rows(Kind::Status).cloned().collect();
    let network: Vec<Record> = h.rows(Kind::Network).cloned().collect();
    let bytes = h.bytes;
    for _ in 0..60 {
        h.push(AT, max_draft(Kind::Script));
    }
    assert_eq!(h.rows(Kind::Status).cloned().collect::<Vec<_>>(), status);
    assert_eq!(h.rows(Kind::Network).cloned().collect::<Vec<_>>(), network);
    assert_eq!(h.bytes[Kind::Status as usize], bytes[Kind::Status as usize]);
    assert_eq!(
        h.bytes[Kind::Network as usize],
        bytes[Kind::Network as usize]
    );
    assert_eq!(h.bytes[Kind::Error as usize], 0);
}

#[test]
fn records_of_2097_bytes_keep_a_thousand() {
    let mut h = History::new();
    for _ in 0..1005 {
        h.push(AT, small_draft(Kind::Update));
        assert_consistent(&h, Kind::Update);
    }
    assert_eq!(h.rows[Kind::Update as usize].len(), PER_KIND_CAP);
    assert!(h.bytes[Kind::Update as usize] <= PER_KIND_BYTE_CAP);
    assert_ids_contiguous(&h, Kind::Update);
}

#[test]
fn fit_text_keeps_exactly_the_cap_and_shrinks_capacity() {
    let mut s = roomy(&"a".repeat(TEXT_CAP_CHARS));
    fit_text(&mut s);
    assert_eq!(s, "a".repeat(TEXT_CAP_CHARS));
    assert_eq!(s.capacity(), s.len());

    let mut wide = roomy(&"𠮷".repeat(TEXT_CAP_CHARS));
    fit_text(&mut wide);
    assert_eq!(wide, "𠮷".repeat(TEXT_CAP_CHARS));
    assert_eq!(wide.capacity(), wide.len());
}

#[test]
fn fit_text_cuts_one_over_the_cap_and_marks_it() {
    let mut s = roomy(&"a".repeat(TEXT_CAP_CHARS + 1));
    fit_text(&mut s);
    assert_eq!(
        s,
        format!("{}{}", "a".repeat(TEXT_CAP_CHARS), TRUNCATED_SUFFIX)
    );
    assert_eq!(s.capacity(), s.len());
}

#[test]
fn fit_text_cuts_on_a_char_boundary_for_four_byte_chars() {
    let mut s = roomy(&"𠮷".repeat(TEXT_CAP_CHARS + 1));
    fit_text(&mut s);
    assert_eq!(
        s,
        format!("{}{}", "𠮷".repeat(TEXT_CAP_CHARS), TRUNCATED_SUFFIX)
    );
    assert_eq!(s.capacity(), s.len());
}

#[test]
fn fit_text_is_idempotent() {
    let mut s = mixed(TEXT_CAP_CHARS * 2);
    fit_text(&mut s);
    let once = s.clone();
    fit_text(&mut s);
    assert_eq!(s, once);
    assert_eq!(s.capacity(), s.len());
}

#[test]
fn push_cuts_long_label_and_name_given_directly() {
    let mut h = History::new();
    h.push(
        AT,
        draft_of(
            Kind::Update,
            roomy(&mixed(TEXT_CAP_CHARS + 100)),
            roomy(&mixed(TEXT_CAP_CHARS + 100)),
            "b".into(),
        ),
    );
    let r = h.rows(Kind::Update).next().expect("one record");
    for s in [&r.label, &r.name] {
        assert!(s.ends_with(TRUNCATED_SUFFIX));
        assert_eq!(s.chars().count(), TEXT_CAP_CHARS + TRUNCATED_SUFFIX.len());
        assert_eq!(s.capacity(), s.len());
    }
    assert_consistent(&h, Kind::Update);
}

#[test]
fn dropping_for_the_cap_advances_last_id_by_exactly_one() {
    let mut h = History::new();
    for _ in 0..60 {
        let before = h.last_id();
        let id = h.push(AT, max_draft(Kind::Error));
        assert_eq!(id, before + 1);
        assert_eq!(h.last_id(), before + 1);
    }
}

#[test]
fn one_push_drops_several_records_when_one_big_record_arrives() {
    let mut h = History::new();
    for _ in 0..PER_KIND_CAP {
        h.push(AT, small_draft(Kind::Network));
    }
    let before = h.last_id();
    let id = h.push(AT, max_draft(Kind::Network));
    assert_eq!(id, before + 1);
    let k = Kind::Network as usize;
    assert!(h.rows[k].len() < PER_KIND_CAP);
    assert!(h.rows[k].len() <= PER_KIND_CAP + 1 - 2);
    assert!(h.bytes[k] <= PER_KIND_BYTE_CAP);
    assert_eq!(h.rows[k].back().map(|r| r.id), Some(id));
    assert_consistent(&h, Kind::Network);
    assert_ids_contiguous(&h, Kind::Network);
}

#[test]
fn byte_capped_column_grows_back_to_the_count_cap() {
    let mut h = History::new();
    for _ in 0..60 {
        h.push(AT, max_draft(Kind::Error));
    }
    let k = Kind::Error as usize;
    assert!(h.rows[k].len() < 100);
    for _ in 0..3000 {
        h.push(AT, tiny_draft(Kind::Error));
        assert!(h.rows[k].len() <= PER_KIND_CAP);
    }
    assert_eq!(h.rows[k].len(), PER_KIND_CAP);
    assert_consistent(&h, Kind::Error);
    assert_ids_contiguous(&h, Kind::Error);
}
