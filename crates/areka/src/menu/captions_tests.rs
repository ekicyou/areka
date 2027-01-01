//! 項目名の照会と表示可否（[`super`]）の決定論テスト。
//!
//! 確かめること: 枠とリソース名と既定名の対応表・表示可否の名前をスコープで選ぶこと・
//! 問い合わせる名前の並びと重複の潰し方・返り値から項目名への 4 通りの写し・失敗の記録が
//! 1 回の表示につき 1 行であること・上限超過（`Timeout`）で全件が既定名になること・
//! 表示可否が `0` のときだけ抑止されること・問い合わせない 3 名が運行の許可表に無いこと。
//!
//! 期待値はすべて書き下した値で、対応表や [`Frame::ALL`] から導かない（表を書き換えたら
//! 赤になるように）。ただし「問い合わせない 3 名」だけは運行（kanade）の本物の許可表と
//! 突き合わせる——写しを置くと、許可表が増えた日に気付けないからである。

use std::rc::Rc;
use std::sync::mpsc::{TryRecvError, channel};

use areka_kanade::KanadeMsg;
use areka_kanade::resources::{ResourceId, ResourceOutcome, is_allowed_resource_id};
use log_capture_kit::{LineFormat, capture_lines};

use super::*;
use crate::menu::{ItemBody, MenuItem};

/// 文言にリソースを使う葉の項目。
fn leaf(label: &str, resource: Option<&'static str>) -> MenuItem {
    MenuItem {
        icon: None,
        label: label.to_string(),
        caption_resource: resource,
        enabled: true,
        checked: None,
        body: ItemBody::Action(Rc::new(|_, _| {})),
    }
}

/// 子項目を持つ見出し。
fn submenu(label: &str, resource: Option<&'static str>, children: Vec<MenuItem>) -> MenuItem {
    MenuItem {
        icon: None,
        label: label.to_string(),
        caption_resource: resource,
        enabled: true,
        checked: None,
        body: ItemBody::Submenu(children),
    }
}

/// 「情報」の見出しと子 2 つ。
fn info_submenu() -> MenuItem {
    submenu(
        "情報",
        Some("inforootbutton.caption"),
        vec![
            leaf("説明書", Some("readmebutton.caption")),
            leaf("バージョン情報", Some("firststaffbutton.caption")),
        ],
    )
}

/// 情報・終了だけが登記された写し。
fn info_and_close_snapshot() -> Vec<(Frame, MenuItem)> {
    vec![
        (Frame::Info, info_submenu()),
        (Frame::Close, leaf("終了", Some("closebutton.caption"))),
    ]
}

/// 名前の綴りだけを並べる。
fn names(ids: &[ResourceId]) -> Vec<&str> {
    ids.iter().map(ResourceId::as_str).collect()
}

/// 値が返った 1 件。
fn value(id: &'static str, body: &str) -> (ResourceId, ResourceOutcome) {
    (
        ResourceId::Fixed(id),
        ResourceOutcome::Value(body.to_string()),
    )
}

/// 失敗した 1 件。
fn failed(id: &'static str, reason: &str) -> (ResourceId, ResourceOutcome) {
    (
        ResourceId::Fixed(id),
        ResourceOutcome::Failed(reason.to_string()),
    )
}

/// 指定のレベルの行だけを拾う。
fn lines_at<'a>(lines: &'a [String], level: &str) -> Vec<&'a String> {
    let needle = format!("level={level}");
    lines.iter().filter(|l| l.contains(&needle)).collect()
}

/// 本体側（スコープ 0）の写しを取りつつ、記録された行も返す。
fn interpret_capturing(reply: Result<QueryReply, QueryFailure>) -> (Interpreted, Vec<String>) {
    capture_lines(LineFormat::LevelFields, || {
        interpret(reply, Some(ResourceId::popupmenu_visible(0)), 0)
    })
}

/// 表示可否だけを 1 件返す照会結果から、表示するかどうかと記録を得る。
fn visibility_of(outcome: ResourceOutcome) -> (Visibility, Vec<String>) {
    let (interpreted, lines) =
        interpret_capturing(Ok(vec![(ResourceId::popupmenu_visible(0), outcome)]));
    (interpreted.visibility, lines)
}

/// 対応表は枠の数と同じ長さで、[`Frame::ALL`] の順に各枠の組を並べる。
/// SHIORI のリソース名を持たないのは、交代モードと置き場の 3 枠と「通知を受け取る」「スタートメニューに登録」である。
#[test]
fn frame_captions_table_is_the_eighteen_rows() {
    assert_eq!(
        FRAME_CAPTIONS.len(),
        Frame::ALL.len(),
        "枠を増やしたら対応表も同時に増やす"
    );
    assert_eq!(
        FRAME_CAPTIONS,
        [
            (Some("ghostrootbutton.caption"), Frame::Ghost, "ゴースト"),
            (
                Some("callghostrootbutton.caption"),
                Frame::CallGhost,
                "他のゴーストを呼ぶ"
            ),
            (None, Frame::GhostSwap, "交代モード"),
            (Some("shellrootbutton.caption"), Frame::Shell, "シェル"),
            (
                Some("balloonrootbutton.caption"),
                Frame::Balloon,
                "バルーン"
            ),
            (
                Some("switchmovetodefaultpositionbutton.caption"),
                Frame::ResetPosition,
                "シェル位置初期化",
            ),
            (
                Some("resetballoonpositionbutton.caption"),
                Frame::ResetBalloonPosition,
                "バルーン位置初期化",
            ),
            (
                Some("updatebutton.caption"),
                Frame::Update,
                "ネットワーク更新"
            ),
            (
                Some("ghostinstallbutton.caption"),
                Frame::Install,
                "インストール…"
            ),
            (None, Frame::RootAdd, "置き場を追加…"),
            (None, Frame::RootFront, "置き場を先頭へ"),
            (None, Frame::RootRemove, "置き場を外す"),
            (None, Frame::OsNotification, "通知を受け取る"),
            (None, Frame::StartMenu, "スタートメニューに登録"),
            (
                Some("configurationbutton.caption"),
                Frame::Settings,
                "設定…"
            ),
            (Some("inforootbutton.caption"), Frame::Info, "情報"),
            (Some("closebutton.caption"), Frame::Close, "終了"),
            (Some("quitbutton.caption"), Frame::CloseAll, "すべて終了"),
        ]
        .as_slice()
    );
    for (i, frame) in Frame::ALL.iter().enumerate() {
        assert_eq!(
            FRAME_CAPTIONS[i].1, *frame,
            "対応表は枠の判別値の順に並べる"
        );
    }
}

/// 枠からリソース名と既定名を引く。置き場の 3 枠はリソース名を持たない。
#[test]
fn resource_for_and_default_label_read_the_table() {
    assert_eq!(
        resource_for(Frame::Settings),
        Some("configurationbutton.caption")
    );
    assert_eq!(default_label(Frame::Settings), "設定…");
    assert_eq!(resource_for(Frame::Info), Some("inforootbutton.caption"));
    assert_eq!(default_label(Frame::Info), "情報");
    assert_eq!(resource_for(Frame::Close), Some("closebutton.caption"));
    assert_eq!(default_label(Frame::Close), "終了");
    assert_eq!(resource_for(Frame::Ghost), Some("ghostrootbutton.caption"));
    assert_eq!(default_label(Frame::Update), "ネットワーク更新");
    assert_eq!(
        resource_for(Frame::ResetPosition),
        Some("switchmovetodefaultpositionbutton.caption")
    );
    assert_eq!(default_label(Frame::ResetPosition), "シェル位置初期化");
    assert_eq!(
        resource_for(Frame::ResetBalloonPosition),
        Some("resetballoonpositionbutton.caption")
    );
    assert_eq!(
        default_label(Frame::ResetBalloonPosition),
        "バルーン位置初期化"
    );
    assert_eq!(resource_for(Frame::RootAdd), None);
    assert_eq!(default_label(Frame::RootAdd), "置き場を追加…");
    assert_eq!(resource_for(Frame::RootFront), None);
    assert_eq!(default_label(Frame::RootFront), "置き場を先頭へ");
    assert_eq!(resource_for(Frame::RootRemove), None);
    assert_eq!(default_label(Frame::RootRemove), "置き場を外す");
    assert_eq!(resource_for(Frame::OsNotification), None);
    assert_eq!(default_label(Frame::OsNotification), "通知を受け取る");
    assert_eq!(resource_for(Frame::StartMenu), None);
    assert_eq!(default_label(Frame::StartMenu), "スタートメニューに登録");
}

/// 表示可否の問い合わせ先はスコープで選ぶ。
#[test]
fn visible_resource_is_chosen_by_scope() {
    assert_eq!(visible_resource_for(0).as_str(), "sakura.popupmenu.visible");
    assert_eq!(visible_resource_for(1).as_str(), "kero.popupmenu.visible");
    assert_eq!(visible_resource_for(2).as_str(), "char2.popupmenu.visible");
    assert_eq!(visible_resource_for(9).as_str(), "char9.popupmenu.visible");
    assert!(visible_resource_for(2).is_allowed());
}

/// 問い合わせない 3 名は運行の許可表に 1 つも無く、引く項目名はすべて許可表にある。
#[test]
fn unqueried_resources_are_absent_from_the_real_allow_table() {
    assert_eq!(
        UNQUERIED_POPUPMENU_RESOURCES,
        [
            "sakura.popupmenu.type",
            "kero.popupmenu.type",
            "char*.popupmenu.type",
        ]
        .as_slice()
    );
    for id in UNQUERIED_POPUPMENU_RESOURCES {
        assert!(
            !is_allowed_resource_id(id),
            "{id} は問い合わせない名前なので運行の許可表に入れてはならない"
        );
    }
    for id in FRAME_CAPTIONS.iter().filter_map(|row| row.0) {
        assert!(is_allowed_resource_id(id), "{id} を引けない");
    }
    assert!(is_allowed_resource_id("sakura.popupmenu.visible"));
    assert!(is_allowed_resource_id("kero.popupmenu.visible"));
    assert_eq!(
        LEGACY_CAPTION_RESOURCES,
        [("updatebutton.caption", "updatebuttoncaption")].as_slice()
    );
    for (new, legacy) in LEGACY_CAPTION_RESOURCES {
        assert!(is_allowed_resource_id(new), "{new} を引けない");
        assert!(is_allowed_resource_id(legacy), "{legacy} を引けない");
    }
}

/// 「情報」の子の名前の表と、その名前が運行（kanade）の許可表に在ること。
#[test]
fn info_child_captions_are_fixed_and_allowed() {
    assert_eq!(
        INFO_CHILD_CAPTIONS,
        [
            ("readmebutton.caption", "説明書"),
            ("firststaffbutton.caption", "バージョン情報"),
        ]
    );
    for (id, _) in INFO_CHILD_CAPTIONS {
        assert!(is_allowed_resource_id(id), "{id} を引けない");
    }
}

/// 問い合わせる名前は「表示可否が先頭・続いて写しに現れた順（サブメニューの子を含む）」。
#[test]
fn query_ids_puts_the_visible_name_first_then_the_snapshot_order() {
    let snapshot = info_and_close_snapshot();
    assert_eq!(
        names(&query_ids(&snapshot, Some(visible_resource_for(0)))),
        [
            "sakura.popupmenu.visible",
            "inforootbutton.caption",
            "readmebutton.caption",
            "firststaffbutton.caption",
            "closebutton.caption",
        ]
    );
    assert_eq!(
        names(&query_ids(&snapshot, Some(visible_resource_for(1)))),
        [
            "kero.popupmenu.visible",
            "inforootbutton.caption",
            "readmebutton.caption",
            "firststaffbutton.caption",
            "closebutton.caption",
        ]
    );
}

/// サブメニューの子のリソース名も集め、重複は 1 つに潰す（並びは最初に現れた順）。
#[test]
fn query_ids_collects_submenu_children_and_collapses_duplicates() {
    let snapshot = vec![
        (
            Frame::Ghost,
            submenu(
                "ゴースト",
                Some("ghostrootbutton.caption"),
                vec![
                    leaf("子1", None),
                    leaf("子2", Some("closebutton.caption")),
                    submenu(
                        "孫の親",
                        None,
                        vec![leaf("孫", Some("updatebutton.caption"))],
                    ),
                ],
            ),
        ),
        (Frame::Close, leaf("終了", Some("closebutton.caption"))),
    ];
    assert_eq!(
        names(&query_ids(&snapshot, Some(visible_resource_for(0)))),
        [
            "sakura.popupmenu.visible",
            "ghostrootbutton.caption",
            "closebutton.caption",
            "updatebuttoncaption",
            "updatebutton.caption",
        ]
    );
}

/// 「ネットワーク更新」の項目があれば、古い名前を新しい名前の直前に 1 回だけ問う。
/// 項目を 2 つ置いても重ならない。
#[test]
fn query_ids_puts_the_legacy_name_just_before_the_new_name_once() {
    let snapshot = vec![
        (
            Frame::Update,
            leaf("ネットワーク更新", Some("updatebutton.caption")),
        ),
        (
            Frame::Update,
            leaf("ネットワーク更新", Some("updatebutton.caption")),
        ),
        (Frame::Info, info_submenu()),
        (Frame::Close, leaf("終了", Some("closebutton.caption"))),
    ];
    assert_eq!(
        names(&query_ids(&snapshot, Some(visible_resource_for(0)))),
        [
            "sakura.popupmenu.visible",
            "updatebuttoncaption",
            "updatebutton.caption",
            "inforootbutton.caption",
            "readmebutton.caption",
            "firststaffbutton.caption",
            "closebutton.caption",
        ]
    );
}

/// 「ネットワーク更新」の項目が無い写しでは古い名前を問わない。
#[test]
fn query_ids_omits_the_legacy_name_without_the_update_item() {
    let ids = query_ids(&info_and_close_snapshot(), Some(visible_resource_for(0)));
    assert!(!names(&ids).contains(&"updatebuttoncaption"), "{ids:?}");
}

/// 値が非空ならその文言をそのまま使う（`&` もそのまま）。
#[test]
fn non_empty_value_becomes_the_caption_verbatim() {
    let (interpreted, lines) = interpret_capturing(Ok(vec![
        value("sakura.popupmenu.visible", "1"),
        value("readmebutton.caption", "取扱説明書(&R)"),
    ]));
    assert_eq!(
        interpreted.captions.get("readmebutton.caption"),
        Some("取扱説明書(&R)")
    );
    assert!(lines_at(&lines, "WARN").is_empty(), "{lines:?}");
    assert!(lines_at(&lines, "DEBUG").is_empty(), "{lines:?}");
}

/// 空文字列と値なしは既定名（表に入らない）＋ `debug!` で記録する。
#[test]
fn empty_value_and_no_content_fall_back_to_the_default_label_with_debug() {
    for outcome in [
        ResourceOutcome::Value(String::new()),
        ResourceOutcome::NoContent,
    ] {
        let (interpreted, lines) = interpret_capturing(Ok(vec![(
            ResourceId::Fixed("readmebutton.caption"),
            outcome.clone(),
        )]));
        assert_eq!(
            interpreted.captions.get("readmebutton.caption"),
            None,
            "{outcome:?} は既定名に落ちる（文言の表に入らない）"
        );
        let debug = lines_at(&lines, "DEBUG");
        assert_eq!(debug.len(), 1, "{outcome:?} の記録: {lines:?}");
        assert!(debug[0].contains("readmebutton.caption"), "{:?}", debug[0]);
        assert!(debug[0].contains("[menu]"), "{:?}", debug[0]);
        assert!(
            lines_at(&lines, "WARN").is_empty(),
            "空は警告ではない: {lines:?}"
        );
    }
}

/// 失敗した項目は既定名に落ちる。
#[test]
fn failed_resource_falls_back_to_the_default_label() {
    let (interpreted, _) =
        interpret_capturing(Ok(vec![failed("readmebutton.caption", "shiori timeout")]));
    assert_eq!(interpreted.captions.get("readmebutton.caption"), None);
}

/// 2 件失敗しても記録は 1 回の表示につき 1 行で、両方の名前を載せる。
#[test]
fn two_failed_ids_are_reported_in_a_single_warn_line() {
    let (interpreted, lines) = interpret_capturing(Ok(vec![
        value("sakura.popupmenu.visible", "1"),
        failed("readmebutton.caption", "broken reply"),
        failed("closebutton.caption", "shiori down"),
    ]));
    assert_eq!(interpreted.captions.get("readmebutton.caption"), None);
    assert_eq!(interpreted.captions.get("closebutton.caption"), None);
    let warns = lines_at(&lines, "WARN");
    assert_eq!(warns.len(), 1, "失敗 2 件でも警告は 1 行: {lines:?}");
    assert!(warns[0].contains("readmebutton.caption"), "{:?}", warns[0]);
    assert!(warns[0].contains("closebutton.caption"), "{:?}", warns[0]);
    assert!(warns[0].contains("broken reply"), "{:?}", warns[0]);
    assert!(warns[0].contains("shiori down"), "{:?}", warns[0]);
    assert!(warns[0].contains("[menu]"), "{:?}", warns[0]);
    assert!(
        matches!(interpreted.visibility, Visibility::Show),
        "失敗してもメニューは出す"
    );
}

/// 上限超過は全件既定名で、警告は 1 行・理由に `timeout` を載せる。
#[test]
fn timeout_defaults_every_id_with_one_warn_carrying_the_reason() {
    let (interpreted, lines) = interpret_capturing(Err(QueryFailure::Timeout));
    for id in FRAME_CAPTIONS.iter().filter_map(|row| row.0) {
        assert_eq!(interpreted.captions.get(id), None, "{id} も既定名へ落ちる");
    }
    let warns = lines_at(&lines, "WARN");
    assert_eq!(warns.len(), 1, "{lines:?}");
    assert!(warns[0].contains("timeout"), "{:?}", warns[0]);
    assert!(warns[0].contains("[menu]"), "{:?}", warns[0]);
    assert!(
        matches!(interpreted.visibility, Visibility::Show),
        "返事が来なくてもメニューは出す"
    );
}

/// 切断と送出失敗も同じく全件既定名＋警告 1 行で、理由の綴りが違う。
#[test]
fn dropped_and_send_failed_carry_their_own_reason() {
    for (failure, reason) in [
        (QueryFailure::Dropped, "dropped"),
        (QueryFailure::SendFailed, "send_failed"),
    ] {
        let (interpreted, lines) = interpret_capturing(Err(failure));
        let warns = lines_at(&lines, "WARN");
        assert_eq!(warns.len(), 1, "{reason}: {lines:?}");
        assert!(warns[0].contains(reason), "{:?}", warns[0]);
        assert!(matches!(interpreted.visibility, Visibility::Show));
    }
}

/// 表示可否が `0` のときだけ抑止し、`info!` を 1 回残す。
#[test]
fn visible_zero_suppresses_the_menu_and_records_once() {
    let (visibility, lines) = visibility_of(ResourceOutcome::Value("0".to_string()));
    assert!(matches!(visibility, Visibility::Suppress));
    let infos = lines_at(&lines, "INFO");
    assert_eq!(infos.len(), 1, "{lines:?}");
    assert!(
        infos[0].contains("sakura.popupmenu.visible"),
        "{:?}",
        infos[0]
    );
    assert!(
        infos[0].contains("[menu] suppressed by popupmenu.visible"),
        "{:?}",
        infos[0]
    );
}

/// `0` 以外・値なし・失敗・返事なしはすべて「出す」。
#[test]
fn everything_other_than_zero_shows_the_menu() {
    for outcome in [
        ResourceOutcome::Value("1".to_string()),
        ResourceOutcome::Value(String::new()),
        ResourceOutcome::Value(" 0 ".to_string()),
        ResourceOutcome::Value("00".to_string()),
        ResourceOutcome::NoContent,
        ResourceOutcome::Failed("shiori down".to_string()),
    ] {
        let (visibility, lines) = visibility_of(outcome.clone());
        assert!(
            matches!(visibility, Visibility::Show),
            "{outcome:?} は「出す」: {lines:?}"
        );
        assert!(
            lines_at(&lines, "INFO").is_empty(),
            "抑止していないので info! は残さない: {lines:?}"
        );
    }
    let (interpreted, _) = interpret_capturing(Err(QueryFailure::Dropped));
    assert!(matches!(interpreted.visibility, Visibility::Show));
}

/// 表示可否の名前は文言の表へ入れない（項目名に化けない）。
#[test]
fn the_visible_name_never_becomes_a_caption() {
    let (interpreted, _) = interpret_capturing(Ok(vec![value("sakura.popupmenu.visible", "1")]));
    assert_eq!(interpreted.captions.get("sakura.popupmenu.visible"), None);
}

/// 照会は 1 通だけ送り、待たずに受信端を返す。返事は受信端から覗ける。
#[test]
fn send_query_posts_exactly_one_message_and_returns_a_receiver() {
    let (tx, kanade) = channel::<KanadeMsg>();
    let ids = vec![
        ResourceId::popupmenu_visible(2),
        ResourceId::Fixed("readmebutton.caption"),
    ];
    let rx = send_query(&tx, ids.clone()).expect("受け手が生きていれば送れる");

    assert!(
        matches!(rx.try_recv(), Ok(None)),
        "送っただけでは返事はまだ無い（待たない）"
    );
    let msg = kanade.try_recv().expect("照会が 1 通届く");
    assert!(
        matches!(kanade.try_recv(), Err(TryRecvError::Empty)),
        "送るのは 1 通だけ"
    );
    let KanadeMsg::ResourceQuery { ids: sent, reply } = msg else {
        panic!("送るのは ResourceQuery");
    };
    assert_eq!(sent, ids);

    reply
        .send(vec![value("readmebutton.caption", "取扱説明書")])
        .expect("受信端は生きている");
    let got = rx.try_recv().expect("切れていない").expect("返事が届く");
    assert_eq!(got, vec![value("readmebutton.caption", "取扱説明書")]);
}

/// 運行が止まっていて送れなければ `SendFailed`（受け手は全件既定名で出す）。
#[test]
fn send_query_reports_send_failed_when_kanade_is_gone() {
    let (tx, kanade) = channel::<KanadeMsg>();
    drop(kanade);
    assert!(matches!(
        send_query(&tx, vec![ResourceId::Fixed("readmebutton.caption")]),
        Err(QueryFailure::SendFailed)
    ));
}

/// 新しい名前と古い名前。
const NEW_UPDATE: &str = "updatebutton.caption";
const OLD_UPDATE: &str = "updatebuttoncaption";

/// 新しい名前だけが引ければ、その値を使う。
#[test]
fn update_caption_uses_the_new_name_when_only_it_answers() {
    let (interpreted, _) = interpret_capturing(Ok(vec![
        (ResourceId::Fixed(OLD_UPDATE), ResourceOutcome::NoContent),
        value(NEW_UPDATE, "新しい名前"),
    ]));
    assert_eq!(interpreted.captions.get(NEW_UPDATE), Some("新しい名前"));
}

/// 新しい名前が値なしで古い名前が引ければ、古い名前の値をそのまま使う（`&` も前後の空白も）。
#[test]
fn update_caption_falls_back_to_the_old_name_verbatim() {
    let (interpreted, _) = interpret_capturing(Ok(vec![
        value(OLD_UPDATE, " 更新(&U) "),
        (ResourceId::Fixed(NEW_UPDATE), ResourceOutcome::NoContent),
    ]));
    assert_eq!(interpreted.captions.get(NEW_UPDATE), Some(" 更新(&U) "));
}

/// 両方引ければ新しい名前の値を使う。
#[test]
fn update_caption_prefers_the_new_name_when_both_answer() {
    let (interpreted, _) = interpret_capturing(Ok(vec![
        value(OLD_UPDATE, "古い"),
        value(NEW_UPDATE, "新しい"),
    ]));
    assert_eq!(interpreted.captions.get(NEW_UPDATE), Some("新しい"));
}

/// どちらも値なしなら既定名（鍵なし）で、空の記録は 1 行に両方の名前を載せる。
#[test]
fn update_caption_without_either_value_defaults_with_one_debug_line() {
    let (interpreted, lines) = interpret_capturing(Ok(vec![
        value("sakura.popupmenu.visible", "1"),
        (ResourceId::Fixed(OLD_UPDATE), ResourceOutcome::NoContent),
        (ResourceId::Fixed(NEW_UPDATE), ResourceOutcome::NoContent),
    ]));
    assert_eq!(interpreted.captions.get(NEW_UPDATE), None);
    let debug = lines_at(&lines, "DEBUG");
    assert_eq!(debug.len(), 1, "{lines:?}");
    assert!(
        debug[0].contains(&format!("\"{OLD_UPDATE}\"")),
        "{:?}",
        debug[0]
    );
    assert!(
        debug[0].contains(&format!("\"{NEW_UPDATE}\"")),
        "{:?}",
        debug[0]
    );
    assert!(matches!(interpreted.visibility, Visibility::Show));
}

/// 新しい名前が空の値でも、古い名前が引ければその値を使う。
#[test]
fn update_caption_falls_back_when_the_new_name_is_empty() {
    let (interpreted, _) =
        interpret_capturing(Ok(vec![value(OLD_UPDATE, "古い"), value(NEW_UPDATE, "")]));
    assert_eq!(interpreted.captions.get(NEW_UPDATE), Some("古い"));
}

/// 新しい名前が失敗しても古い名前が引ければその値を使い、警告 1 行に新しい名前を載せる。
#[test]
fn update_caption_falls_back_when_the_new_name_fails() {
    let (interpreted, lines) = interpret_capturing(Ok(vec![
        value(OLD_UPDATE, "古い"),
        failed(NEW_UPDATE, "shiori down"),
    ]));
    assert_eq!(interpreted.captions.get(NEW_UPDATE), Some("古い"));
    let warns = lines_at(&lines, "WARN");
    assert_eq!(warns.len(), 1, "{lines:?}");
    assert!(
        warns[0].contains(&format!("\"{NEW_UPDATE}\"")),
        "{:?}",
        warns[0]
    );
}

/// 古い名前が失敗しても新しい名前が引ければその値を使い、警告 1 行に古い名前を載せる。
#[test]
fn update_caption_keeps_the_new_name_when_the_old_name_fails() {
    let (interpreted, lines) = interpret_capturing(Ok(vec![
        failed(OLD_UPDATE, "broken reply"),
        value(NEW_UPDATE, "新しい"),
    ]));
    assert_eq!(interpreted.captions.get(NEW_UPDATE), Some("新しい"));
    let warns = lines_at(&lines, "WARN");
    assert_eq!(warns.len(), 1, "{lines:?}");
    assert!(
        warns[0].contains(&format!("\"{OLD_UPDATE}\"")),
        "{:?}",
        warns[0]
    );
}
