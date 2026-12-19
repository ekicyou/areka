use super::resolve_test_support::input;
use super::test_support::work_area;
use super::*;
use crate::config::{Alignment, build_placement_config};
use crate::shared_test_support::MEASURE_DPI;
use crate::test_support::kv;
use log_capture_kit::capture;

// ------------------------------------------------------------------
// Anchor::from_alignment
// ------------------------------------------------------------------

/// cascade 解決済み `Alignment` の 5 値アンカーへの解釈写像を全分岐固定する。
/// `Bottom`→`Bottom`・`Free`→`Free`・`Seam("top"/"left"/"right")`→対応値・
/// 未知 `Seam` →`Bottom`（フォールバック・未知は bottom 相当）。
#[test]
fn from_alignment_maps_all_branches() {
    assert_eq!(
        Anchor::from_alignment(&Alignment::Bottom),
        Anchor::Bottom,
        "Bottom → Bottom"
    );
    assert_eq!(
        Anchor::from_alignment(&Alignment::Free),
        Anchor::Free,
        "Free → Free"
    );
    assert_eq!(
        Anchor::from_alignment(&Alignment::Seam("top".to_owned())),
        Anchor::Top,
        "Seam(top) → Top"
    );
    assert_eq!(
        Anchor::from_alignment(&Alignment::Seam("left".to_owned())),
        Anchor::Left,
        "Seam(left) → Left"
    );
    assert_eq!(
        Anchor::from_alignment(&Alignment::Seam("right".to_owned())),
        Anchor::Right,
        "Seam(right) → Right"
    );
    assert_eq!(
        Anchor::from_alignment(&Alignment::Seam("unknown-value".to_owned())),
        Anchor::Bottom,
        "Seam(未知) → Bottom（フォールバック）"
    );
}

/// `Seam` 値は `trim().to_ascii_lowercase()` で正規化してから解釈する
/// （`Seam` は descript に書かれたままの値を持つので、大文字小文字はここでそろえる）。
#[test]
fn from_alignment_normalizes_case_and_whitespace() {
    assert_eq!(
        Anchor::from_alignment(&Alignment::Seam(" TOP ".to_owned())),
        Anchor::Top,
        "前後空白＋大文字も Top へ"
    );
    assert_eq!(
        Anchor::from_alignment(&Alignment::Seam("Right".to_owned())),
        Anchor::Right,
        "大文字混じりも Right へ"
    );
}

/// descript の `alignmenttodesktop`（別綴 `alignmentondesktop`）は大文字小文字を区別しない。
/// 受け付ける 5 語はどの書き方でも同じ向きになり、未知アンカーの警告を出さない。
/// 知らない語は今までどおり bottom 相当で警告 1 行、`value` には書かれたままの値を載せる。
#[test]
fn descript_alignment_words_ignore_case() {
    let wa = work_area(96);
    let inputs = [input(0, 400, 600)];
    let resolve = |key: &str, raw: &str| {
        let cfg = build_placement_config(&kv(&[(key, raw)]), &kv(&[]));
        let anchor = Anchor::from_alignment(&cfg.scopes[&0].alignment);
        let (_, events) = capture(|| resolve_placement(&cfg, wa, &inputs, MEASURE_DPI));
        let warns: Vec<_> = events
            .into_iter()
            .filter(|e| e.level == tracing::Level::WARN)
            .collect();
        (anchor, warns)
    };
    let words = [
        ("bottom", Anchor::Bottom),
        ("free", Anchor::Free),
        ("top", Anchor::Top),
        ("left", Anchor::Left),
        ("right", Anchor::Right),
    ];
    for key in ["seriko.alignmenttodesktop", "seriko.alignmentondesktop"] {
        for (word, expected) in words {
            let mut capitalized = word.to_owned();
            capitalized[..1].make_ascii_uppercase();
            for raw in [word.to_owned(), word.to_ascii_uppercase(), capitalized] {
                let (anchor, warns) = resolve(key, &raw);
                assert_eq!(anchor, expected, "{key},{raw}");
                assert!(warns.is_empty(), "{key},{raw}: {warns:?}");
            }
        }
    }

    let (anchor, warns) = resolve("seriko.alignmenttodesktop", "Middle");
    assert_eq!(anchor, Anchor::Bottom, "知らない語は bottom 相当");
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert_eq!(warns[0].field("value"), Some("Middle"), "書かれたままの値");
}

/// descript の値の最初のカンマ区切りの項目が（前後の空白を除き大小文字を問わず）`osuwari` なら、
/// 書かれたままの値を持つお座りになり、未知アンカーの警告を出さない。
#[test]
fn descript_osuwari_keeps_written_value_without_warning() {
    let wa = work_area(96);
    let inputs = [input(0, 400, 600)];
    for key in ["seriko.alignmenttodesktop", "seriko.alignmentondesktop"] {
        for raw in [
            "osuwari",
            "OSUWARI",
            " Osuwari ,--xmove=true",
            "osuwari,--origin=left.top,--offset=0.0",
        ] {
            let cfg = build_placement_config(&kv(&[(key, raw)]), &kv(&[]));
            assert_eq!(
                cfg.scopes[&0].alignment,
                Alignment::Osuwari(raw.to_owned()),
                "{key},{raw}"
            );
            assert_eq!(
                Anchor::from_alignment(&cfg.scopes[&0].alignment),
                Anchor::Osuwari
            );
            let (_, events) = capture(|| resolve_placement(&cfg, wa, &inputs, MEASURE_DPI));
            assert!(
                events.iter().all(|e| e.level != tracing::Level::WARN),
                "{key},{raw}: {events:?}"
            );
        }
    }

    for raw in ["osuwarix", "sit,osuwari", "free,osuwari"] {
        let cfg = build_placement_config(&kv(&[("seriko.alignmenttodesktop", raw)]), &kv(&[]));
        assert_eq!(
            cfg.scopes[&0].alignment,
            Alignment::Seam(raw.to_owned()),
            "最初の項目が osuwari でない {raw}"
        );
    }
}

/// お座りも 4 段の優先（shell のスコープ ＞ shell 全体 ＞ ghost のスコープ ＞ ghost 全体）で決まる。
#[test]
fn descript_osuwari_follows_the_four_layer_priority() {
    let alignment = |ghost: &[(&str, &str)], shell: &[(&str, &str)]| {
        build_placement_config(&kv(ghost), &kv(shell)).scopes[&0]
            .alignment
            .clone()
    };
    assert_eq!(
        alignment(
            &[("seriko.alignmenttodesktop", "osuwari")],
            &[("seriko.alignmenttodesktop", "bottom")]
        ),
        Alignment::Bottom
    );
    assert_eq!(
        alignment(
            &[("seriko.alignmenttodesktop", "free")],
            &[
                ("seriko.alignmenttodesktop", "top"),
                ("sakura.seriko.alignmenttodesktop", "osuwari,--ymove")
            ]
        ),
        Alignment::Osuwari("osuwari,--ymove".to_owned())
    );
}

/// お座りは areka が書き（`free` でない）、横の連なりに入らず、既定位置は X・Y とも効かない。
#[test]
fn osuwari_anchor_answers() {
    assert!(!Anchor::Osuwari.is_free());
    assert!(!joins_chain(Anchor::Osuwari));
    assert!(!ScopeConfig::x_effective(Anchor::Osuwari));
    assert!(!ScopeConfig::y_effective(Anchor::Osuwari));
}

/// お座りのスコープの起動の仮の位置は主モニタの作業領域の左上（既定位置が書いてあっても）で、
/// 後に続く連なりの出発点を動かさない。
#[test]
fn osuwari_scope_starts_at_primary_work_area_top_left() {
    let wa = RectPx {
        left: 100,
        top: 50,
        right: 1900,
        bottom: 1000,
    };
    let cfg = build_placement_config(
        &kv(&[
            ("sakura.seriko.alignmenttodesktop", "osuwari"),
            ("sakura.defaultleft", "300"),
            ("sakura.defaulttop", "200"),
        ]),
        &kv(&[]),
    );
    let inputs = [input(0, 400, 600), input(1, 300, 500)];
    let out = resolve_placement(&cfg, wa, &inputs, MEASURE_DPI);
    assert_eq!(out[0].anchor, Anchor::Osuwari);
    assert_eq!(out[0].char_pos, PointPx { x: 100, y: 50 });
    assert_eq!(
        out[1].char_pos,
        PointPx {
            x: 1900 - 300,
            y: 1000 - 500
        },
        "お座りの後の下端のスコープは連なりの頭と同じ所"
    );
}
