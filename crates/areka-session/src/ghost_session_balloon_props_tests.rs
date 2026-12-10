//! バルーンのプロパティの読み手の決定論テスト（本物の読み口と手で入れた表）。

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use super::*;
use areka_runtime::balloon_props::{BalloonNames, FaceProps};
use areka_runtime::scope_scale::ScopeScaleCells;
use areka_runtime::target_map::TargetWindow;
use areka_sylphya::store::MemBackend;
use areka_sylphya::{
    AskerContext, AskerId, DottedResolution, ScopeRoots, SylphyaInit, SylphyaParts, spawn_sylphya,
};

use crate::ghost_session::ghost_session_scope_rect::{
    RectPart, RectTarget, ScopeRectSource, ScopeWindowTable, WindowRectFn,
};
use crate::ghost_session::ghost_session_scope_scale::test_support::applied;

/// 13 の葉と、面 0 の束での答え。
const LEAVES: [(&str, &str); 13] = [
    ("num", "0"),
    ("count", "3"),
    ("validwidth", "436"),
    ("validwidth.initial", "431"),
    ("validheight", "404"),
    ("validheight.initial", "400"),
    ("lines", "19"),
    ("lines.initial", "18"),
    ("basepos.x", "431"),
    ("basepos.y", "-4"),
    ("char_width", "10"),
    ("background.color", "255,250,240"),
    ("vertical", "1"),
];

/// 6 つの名前と、入れた名前の値での答え。
const NAMES: [(&str, &str); 6] = [
    ("name", "縦書きバルーン"),
    ("path", "C:\\ssp\\balloon\\tate\\"),
    ("craftman", "maker"),
    ("craftmanw", "作者"),
    ("craftmanurl", "https://example.invalid/"),
    ("homeurl", ""),
];

fn leaf(sel: &str, leaf: &str) -> String {
    format!("currentghost.balloon.scope({sel}).{leaf}")
}

fn generic(name: &str) -> String {
    format!("currentghost.balloon.{name}")
}

fn parts() -> SylphyaParts {
    spawn_sylphya(SylphyaInit::new(ScopeRoots::default(), MemBackend::new()))
}

fn resolve(reader: &SylphyaReader, name: &str) -> Option<String> {
    let asker = AskerContext {
        asker: AskerId::new("test"),
    };
    match reader.resolve_dotted_str(&asker, name) {
        DottedResolution::Value(v) => Some(v),
        DottedResolution::NotFound => None,
    }
}

fn face() -> FaceProps {
    FaceProps {
        validwidth: 436,
        validwidth_initial: 431,
        validheight: 404,
        validheight_initial: 400,
        lines: 19,
        lines_initial: 18,
        basepos: (431, -4),
        char_width: Some(10),
        background: Some((255, 250, 240)),
        vertical: true,
    }
}

fn names() -> Arc<BalloonNames> {
    Arc::new(BalloonNames {
        name: NAMES[0].1.to_owned(),
        path: NAMES[1].1.to_owned(),
        craftman: NAMES[2].1.to_owned(),
        craftmanw: NAMES[3].1.to_owned(),
        craftmanurl: NAMES[4].1.to_owned(),
        homeurl: String::new(),
    })
}

/// スコープ 0 に面 0 の束（画像 3 枚）と名前の値を入れた表。
fn filled() -> BalloonPropsTable {
    let t = BalloonPropsTable::default();
    t.install(0, BTreeMap::from([(0, face())]), 3);
    t.set_names(names());
    t
}

fn wired(table: BalloonPropsTable) -> SylphyaReader {
    let r = parts().reader;
    wire(&r, Some(table));
    r
}

/// 13 の葉がスコープの今の面の束から答える。
#[test]
fn every_scope_leaf_answers_from_the_table() {
    let r = wired(filled());
    for (name, want) in LEAVES {
        assert_eq!(
            resolve(&r, &leaf("0", name)).as_deref(),
            Some(want),
            "{name}"
        );
    }
}

/// 6 つの名前が今のバルーンの名前の値から答える（`path` の末尾は `\`・descript に無い名前は空の文字）。
#[test]
fn every_generic_name_answers_from_the_table() {
    let r = wired(filled());
    for (name, want) in NAMES {
        assert_eq!(resolve(&r, &generic(name)).as_deref(), Some(want), "{name}");
    }
    assert!(resolve(&r, &generic("path")).unwrap().ends_with('\\'));
}

/// 行の無いスコープ・名前の値がまだ入っていない表は、19 の形すべて値なし。
#[test]
fn scope_without_row_and_names_not_yet_set_have_no_value() {
    let t = BalloonPropsTable::default();
    t.install(0, BTreeMap::from([(0, face())]), 3);
    let r = wired(t);
    for (name, _) in LEAVES {
        assert_eq!(resolve(&r, &leaf("1", name)), None, "{name}");
    }
    for (name, _) in NAMES {
        assert_eq!(resolve(&r, &generic(name)), None, "{name}");
    }
}

/// 面の束に欄の無い `char_width`・`background.color` は値なし（ほかの葉は答える）。
#[test]
fn missing_fields_have_no_value() {
    let t = BalloonPropsTable::default();
    let bare = FaceProps {
        char_width: None,
        background: None,
        ..face()
    };
    t.install(0, BTreeMap::from([(0, bare)]), 1);
    let r = wired(t);
    assert_eq!(resolve(&r, &leaf("0", "char_width")), None);
    assert_eq!(resolve(&r, &leaf("0", "background.color")), None);
    assert_eq!(
        resolve(&r, &leaf("0", "validwidth")).as_deref(),
        Some("436")
    );
}

/// `scope(00)` は `scope(0)` と同じ値・負の数・数でない・空は値なし。
#[test]
fn selectors_zero_padded_negative_malformed_and_empty() {
    let r = wired(filled());
    for (name, want) in LEAVES {
        assert_eq!(
            resolve(&r, &leaf("00", name)).as_deref(),
            Some(want),
            "{name}"
        );
        for sel in ["-1", "x", ""] {
            assert_eq!(resolve(&r, &leaf(sel, name)), None, "{name} {sel}");
        }
    }
}

/// 名前の大文字と小文字の違いは区別しない。
#[test]
fn case_different_names_answer_the_same_value() {
    let r = wired(filled());
    for (name, want) in LEAVES {
        let upper = leaf("0", name).to_ascii_uppercase();
        assert_eq!(resolve(&r, &upper).as_deref(), Some(want), "{upper}");
    }
    for (name, want) in NAMES {
        let upper = generic(name).to_ascii_uppercase();
        assert_eq!(resolve(&r, &upper).as_deref(), Some(want), "{upper}");
    }
}

/// 6 つの外の汎用プロパティ名は値なし。
#[test]
fn unregistered_generic_names_have_no_value() {
    let r = wired(filled());
    for name in [
        "sakuraname",
        "keroname",
        "menu",
        "sakura.bind.menu",
        "shiori.name",
        "author",
    ] {
        assert_eq!(resolve(&r, &generic(name)), None, "{name}");
    }
}

/// 新しい表で登録し直すと前の表の値は出ない。
#[test]
fn rewiring_with_a_new_table_drops_the_old_values() {
    let r = wired(filled());
    let fresh = BalloonPropsTable::default();
    wire(&r, Some(fresh.clone()));
    assert_eq!(resolve(&r, &leaf("0", "validwidth")), None);
    assert_eq!(resolve(&r, &generic("name")), None);
    fresh.install(
        0,
        BTreeMap::from([(
            0,
            FaceProps {
                validwidth: 200,
                ..face()
            },
        )]),
        1,
    );
    assert_eq!(
        resolve(&r, &leaf("0", "validwidth")).as_deref(),
        Some("200")
    );
}

/// 配線の無い起動（`None`）は空の表で登録する＝どの名前も値なし。
#[test]
fn wire_without_table_answers_nothing() {
    let r = parts().reader;
    wire(&r, None);
    for (name, _) in LEAVES {
        assert_eq!(resolve(&r, &leaf("0", name)), None, "{name}");
    }
    for (name, _) in NAMES {
        assert_eq!(resolve(&r, &generic(name)), None, "{name}");
    }
}

/// 名前への書き込みは受け取っても値を変えない（表も変わらない）。
#[test]
fn writes_do_not_change_values() {
    let p = parts();
    let table = filled();
    wire(&p.reader, Some(table.clone()));
    for (name, _) in LEAVES {
        p.publisher
            .set(AskerId::new("test"), leaf("0", name), "7".to_owned());
    }
    for (name, _) in NAMES {
        p.publisher
            .set(AskerId::new("test"), generic(name), "7".to_owned());
    }
    p.publisher.barrier().expect("番人が居る");
    for (name, want) in LEAVES {
        assert_eq!(
            resolve(&p.reader, &leaf("0", name)).as_deref(),
            Some(want),
            "{name}"
        );
    }
    for (name, want) in NAMES {
        assert_eq!(
            resolve(&p.reader, &generic(name)).as_deref(),
            Some(want),
            "{name}"
        );
    }
    assert_eq!(
        table.scope_text(0, BalloonQuantity::ValidWidth).as_deref(),
        Some("436")
    );
}

/// `rect`・`scaling`・`currentmonitor.dpi` の答えは登録の前と同じ。
#[test]
fn rect_scaling_and_dpi_answers_are_unchanged() {
    let r = parts().reader;
    let scale = ScopeScaleCells::default();
    scale.set(0, TargetWindow::Shell, applied(144, 96, Some(144)));
    scale.set(0, TargetWindow::Balloon, applied(144, 96, Some(144)));
    crate::ghost_session::ghost_session_scope_scale::wire(&r, Some(scale));
    let read_rect: WindowRectFn = Arc::new(|_| None);
    let windows = Arc::new(RwLock::new(ScopeWindowTable::default()));
    for (target, pattern) in [
        (RectTarget::Character, "currentghost.scope(*).rect"),
        (RectTarget::Balloon, "currentghost.balloon.scope(*).rect"),
    ] {
        let source =
            ScopeRectSource::new(target, RectPart::Whole, windows.clone(), read_rect.clone());
        r.register_pull(PullShape::parse(pattern).unwrap(), Arc::new(source));
    }
    let others = [
        "currentghost.scope(0).rect",
        "currentghost.balloon.scope(0).rect",
        "currentghost.scope(0).scaling",
        "currentghost.balloon.scope(0).scaling",
        "currentghost.scope(0).currentmonitor.dpi",
        "currentghost.balloon.scope(0).currentmonitor.dpi",
    ];
    let before: Vec<_> = others.iter().map(|n| resolve(&r, n)).collect();
    assert_eq!(before[0].as_deref(), Some("0,0,0,0"));
    assert!(before[2..].iter().all(Option::is_some), "{before:?}");
    wire(&r, Some(filled()));
    let after: Vec<_> = others.iter().map(|n| resolve(&r, n)).collect();
    assert_eq!(before, after);
}
