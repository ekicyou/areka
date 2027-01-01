//! resources — SHIORI Resource 照会の許可集合（イベント檻とは別族の単一正本）。
//!
//! 本モジュールは kanade の **SHIORI リソース照会増分**
//! の許可語彙 [`ALLOWED_RESOURCE_IDS`] とその判定 [`is_allowed_resource_id`] を提供する。
//! イベント発火の許可集合（[`crate::schedule::events::ALLOWED_EVENT_IDS`]）とは**別族**であり、
//! egress チョークポイント（`actor.rs` の `round_trip_raw` が呼ぶ `refuse_unless_allowed`）の submit ガードは
//! 「`is_allowed_event_id(id)` ∨ `is_allowed_resource_id(id)`」で判定する（既存イベント檻は
//! 無改変・許可外は従来どおり `ShioriFailure::Internal`）。
//!
//! # 別族である理由
//! リソース照会は「イベント発火」ではなく「値源への問い合わせ」であり、`OnTalk`/`OnHour` を
//! 恒久禁止するイベント檻の語彙とは意味論が異なる。両者を混ぜず別集合として保つことで、
//! イベント語彙の不変量を保存したままリソース ID を additive に増分する。
//!
//! # 範囲
//! 許可集合と判定（[`ALLOWED_RESOURCE_IDS`]／[`is_allowed_resource_id`]）・照会構築関数
//! （汎用の [`resource_get`]・Reference つきの `resource_get_with`）・結果語彙
//! [`ResourceOutcome`]・注入シーム [`ResourceSink`]（boot 系列 prefetch から呼ばれる）を持つ。
//! prefetch 段そのものの挿入は `boot.rs`（OnInitialize 後・OnFirstBoot 前）が、メニューと
//! ツールチップの任意時点の照会は `actor_resources.rs` が担う。

use crate::msg::{ShioriCall, ShioriOutcome};
use crate::schedule::resource_id::ResourceId;
use crate::status::{ExecutionSnapshot, ExecutionStatus};

/// SHIORI Resource 照会で送出し得るリソース ID の確定ホワイトリスト（利用者名＋メニュー 17 名＋更新 2 名＋既定位置 8 名＋ツールチップ 2 名の 30 名）。
///
/// イベント発火の許可集合（[`crate::schedule::events::ALLOWED_EVENT_IDS`]）とは**別族**である。
/// egress ガードは「イベント許可 ∨ リソース許可」で判定するため、本集合の要素は許可外拒否を
/// 免れて送出される（ただし送出経路・往復規律はイベントと共通）。
///
/// 内訳は利用者名（boot prefetch）・メニュー枠 7 種の項目名・本体側／相方側の
/// メニュー表示可否・更新先と番号の起点・「シェル位置初期化」の項目名
/// ・「バルーン位置初期化」の項目名・「すべて終了」の項目名・「他のゴーストを呼ぶ」の項目名・「設定…」の項目名
/// ・「ネットワーク更新」の項目名の古い名前 `updatebuttoncaption`
/// ・「情報」枠の項目名 `inforootbutton.caption` と「バージョン情報」の項目名 `firststaffbutton.caption`
/// ・シェルのツールチップの文字 `tooltip` とバルーンのリンクのツールチップの文字 `balloon_tooltip`
/// である。`popupmenu.type` 系は**問い合わせない**裁定なので載せない。
/// n≧2 の `char*.popupmenu.visible` は番号つきの名前（[`ResourceId::Numbered`]）として運ぶので載せない。
///
/// SEAM(159 項目汎用化): SHIORI Resource は正典で 159 項目ある。語彙拡張は本集合への
/// ID 追加（additive）で行い、判定側と構築側（[`resource_get`]）は無改変で追随する。
pub const ALLOWED_RESOURCE_IDS: &[&str] = &[
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#username:1
    "username",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#ghostrootbutton.caption:1
    "ghostrootbutton.caption",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#shellrootbutton.caption:1
    "shellrootbutton.caption",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#balloonrootbutton.caption:1
    "balloonrootbutton.caption",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#updatebutton.caption:1
    "updatebutton.caption",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#ghostinstallbutton.caption:1
    "ghostinstallbutton.caption",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#readmebutton.caption:1
    "readmebutton.caption",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#closebutton.caption:1
    "closebutton.caption",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#quitbutton.caption:1
    "quitbutton.caption",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#sakura.popupmenu.visible:1
    "sakura.popupmenu.visible",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#kero.popupmenu.visible:1
    "kero.popupmenu.visible",
    // ネットワーク更新の更新先と番号の起点。問い合わせない `other_homeurl_override` は載せない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#homeurl:1
    "homeurl",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#useorigin1:1
    "useorigin1",
    // 右クリックのメニューの「シェル位置初期化」の項目名。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#switchmovetodefaultpositionbutton.caption:1
    "switchmovetodefaultpositionbutton.caption",
    // 右クリックのメニューの「バルーン位置初期化」の項目名。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#resetballoonpositionbutton.caption:1
    "resetballoonpositionbutton.caption",
    // 右クリックのメニューの「ネットワーク更新」の項目名の古い名前。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#updatebuttoncaption:1
    "updatebuttoncaption",
    // 右クリックのメニューの「他のゴーストを呼ぶ」の項目名。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#callghostrootbutton.caption:1
    "callghostrootbutton.caption",
    // 右クリックのメニューの「設定…」の項目名。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#configurationbutton.caption:1
    "configurationbutton.caption",
    // 右クリックのメニューの「情報」枠と、その中の「バージョン情報」の項目名。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#inforootbutton.caption:1
    "inforootbutton.caption",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#firststaffbutton.caption:1
    "firststaffbutton.caption",
    // 本体側／相方側の既定位置の語。n≧2 の `char{n}.` は番号つきの名前なので載せない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#sakura.defaultx:1
    "sakura.defaultx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#sakura.defaulty:1
    "sakura.defaulty",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#sakura.defaultleft:1
    "sakura.defaultleft",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#sakura.defaulttop:1
    "sakura.defaulttop",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#kero.defaultx:1
    "kero.defaultx",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#kero.defaulty:1
    "kero.defaulty",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#kero.defaultleft:1
    "kero.defaultleft",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#kero.defaulttop:1
    "kero.defaulttop",
    // シェルのツールチップの文字。Reference つきで聞く。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#tooltip:1
    "tooltip",
    // バルーンのリンクのツールチップの文字。Reference つきで聞く。色の 2 語は問い合わせないので載せない。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_resource.html#balloon_tooltip:1
    "balloon_tooltip",
];

/// `id` がリソース送出許可集合（[`ALLOWED_RESOURCE_IDS`]）に属するかを判定する。
///
/// イベント許可判定（[`crate::schedule::events::is_allowed_event_id`]）とは独立した別族の判定で
/// あり、submit ガードは両者の論理和で送出可否を決める。
pub fn is_allowed_resource_id(id: &str) -> bool {
    ALLOWED_RESOURCE_IDS.contains(&id)
}

/// 任意のリソース ID への照会（GET・References なし・Status は snapshot から導出）を組み立てる
/// 純粋関数（副作用なし）。
///
/// 固定の名前は [`ALLOWED_RESOURCE_IDS`] の要素であることを**求めない**——メニューと更新の照会
/// （`actor_resources::answer`）は往復の前に許可表に無い ID を断り、本関数で組んだ GET の最後の
/// 番は egress チョークポイント（`actor.rs` の `round_trip_raw` が呼ぶ `refuse_unless_allowed`）が
/// [`is_allowed_resource_id`] で行い、許可外は `ShioriFailure::Internal` で拒否される。
/// 番号つきの名前は `EventId::NumberedResource` として渡り、型が許可の族を示す。
pub fn resource_get(id: &ResourceId, snapshot: &ExecutionSnapshot) -> ShioriCall {
    resource_get_with(id, Vec::new(), snapshot)
}

/// [`resource_get`] と同じ GET を、Reference つきで組み立てる（Reference0 から順）。
pub(crate) fn resource_get_with(
    id: &ResourceId,
    references: Vec<String>,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: id.event_id(),
        references,
        status: ExecutionStatus::derive(snapshot),
    }
}

/// リソース照会の結果語彙（SHIORI 応答から `outcome_of` で写す。起動の先読みは [`ResourceSink`] へ、
/// メニューの照会（`actor_resources.rs`）は返信端へ渡す）。
///
/// - [`Value`](ResourceOutcome::Value): 200 応答の値（不透明文字列）。
/// - [`NoContent`](ResourceOutcome::NoContent): 204（値なし）（既定値縮退は消費側 sakura の責務）。
/// - [`Failed`](ResourceOutcome::Failed): タイムアウト・IPC 断等の照会失敗（理由文字列を保持）。
///   失敗でも boot は殺さず続行する（prefetch 段が warn＋本語彙を sink へ渡す）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceOutcome {
    /// 200 応答の値（不透明文字列）。
    Value(String),
    /// 204（値なし）（既定値縮退は消費側 sakura に残置）。
    NoContent,
    /// 照会失敗（タイムアウト・IPC 断等・理由文字列を保持）。
    Failed(String),
}

/// SHIORI 応答を照会結果へ写す（メニューの照会 `actor_resources.rs` と起動の先読み `boot.rs` の両方が呼ぶ 1 つの写像・純粋＋記録）。
///
/// 200→`Value`（空文字もそのまま・既定名へ倒すのは受け手）／204→`NoContent`／失敗→`Failed`
/// （理由の文字列を保持）。GET の応答としてあり得ない完了語彙（`Notified`／`Unloaded`）は
/// `warn!` を残して `Failed("unexpected")` へ倒す。失敗の利用者向けの記録（`warn!` 1 回）は
/// 受け手が残す。送出失敗・拒否そのものの記録は往復側が既に残している。
pub(crate) fn outcome_of(id: &ResourceId, outcome: ShioriOutcome) -> ResourceOutcome {
    match outcome {
        ShioriOutcome::Value(body, _) => ResourceOutcome::Value(body),
        ShioriOutcome::NoContent => ResourceOutcome::NoContent,
        ShioriOutcome::Failed(failure) => ResourceOutcome::Failed(failure.to_string()),
        other => {
            tracing::warn!(
                target: "areka_kanade::resource",
                event = "resource_query_unexpected_reply",
                id = %id.as_str(),
                reply = %other.kind(),
                "リソース照会が想定外の応答（GET は Value/NoContent/Failed のみ）——失敗として返す"
            );
            ResourceOutcome::Failed("unexpected".to_string())
        }
    }
}

/// リソース照会結果の注入シンク（kanade 構築時に注入・prefetch 段が**同期的に**呼ぶ）。
///
/// `SystemVarSource` と同型の疎結合シームであり、kanade は結果の消費側（ghost/sylphya）へ**依存しない**
/// （sink は素のクロージャ）。prefetch 段は `(id, outcome)` を渡して sink が**返るまで boot を進めない**
/// （ghost が据える sink 内の publish＋barrier により初回 talk までの反映が決定論化する）。
///
/// # 契約
/// sink は `Send`（別スレッドの kanade アクターから呼ばれる）であり、呼出で panic しない（ghost 結線の
/// 責務）。既存テストのように結果を使わない構成では no-op sink（`Box::new(|_, _| {})`）を注入してよい。
pub type ResourceSink = Box<dyn Fn(&'static str, ResourceOutcome) + Send>;

#[cfg(test)]
mod tests {
    use super::*;

    /// リソース許可集合は厳密にこの並びの名前だけ（語彙の凍結檻）。
    #[test]
    fn allowed_resource_ids_are_exactly_the_listed_names() {
        assert_eq!(
            ALLOWED_RESOURCE_IDS,
            &[
                "username",
                "ghostrootbutton.caption",
                "shellrootbutton.caption",
                "balloonrootbutton.caption",
                "updatebutton.caption",
                "ghostinstallbutton.caption",
                "readmebutton.caption",
                "closebutton.caption",
                "quitbutton.caption",
                "sakura.popupmenu.visible",
                "kero.popupmenu.visible",
                "homeurl",
                "useorigin1",
                "switchmovetodefaultpositionbutton.caption",
                "resetballoonpositionbutton.caption",
                "updatebuttoncaption",
                "callghostrootbutton.caption",
                "configurationbutton.caption",
                "inforootbutton.caption",
                "firststaffbutton.caption",
                "sakura.defaultx",
                "sakura.defaulty",
                "sakura.defaultleft",
                "sakura.defaulttop",
                "kero.defaultx",
                "kero.defaulty",
                "kero.defaultleft",
                "kero.defaulttop",
                "tooltip",
                "balloon_tooltip",
            ],
            "リソース許可集合は利用者名＋メニュー枠 7 種の項目名＋本体側／相方側の表示可否＋更新先と番号の起点＋位置初期化の項目名 2 つ＋「ネットワーク更新」の項目名の古い名前＋「他のゴーストを呼ぶ」の項目名＋「設定…」の項目名＋「情報」枠と「バージョン情報」の項目名＋本体側／相方側の既定位置 4 語ずつと「すべて終了」の項目名＋シェルとバルーンのツールチップの 30 名"
        );
    }

    /// 問い合わせない裁定の名前（`popupmenu.type` 系）は
    /// 許可集合に**入れない**——従来どおり拒否される。
    #[test]
    fn unqueried_menu_names_are_not_allowed() {
        for id in [
            "sakura.popupmenu.type",
            "kero.popupmenu.type",
            "char2.popupmenu.type",
            "other_homeurl_override",
        ] {
            assert!(
                !is_allowed_resource_id(id),
                "{id} は問い合わせない名前なので許可集合に属してはならない"
            );
        }
    }

    /// windows-reactor 待ちの名前（8 つ・`char*.recommend*` の 3 つ）と、取らない裁定の
    /// `readmebuttoncaption`・`sakura.updatebuttoncaption` は許可集合に**入れない**。
    /// 問い合わせない裁定の名前とは理由が違うので別のテストに置く。
    #[test]
    fn deferred_menu_item_names_are_not_allowed() {
        for id in [
            "vanishbuttoncaption",
            "vanishbuttonvisible",
            "sakura.recommendbuttoncaption",
            "kero.recommendbuttoncaption",
            "sakura.recommendsites",
            "kero.recommendsites",
            "sakura.portalbuttoncaption",
            "sakura.portalsites",
            // 台帳の綴り（`char*`）と 3 人目の窓の綴り（`char2.`）の両方。
            "char*.recommendbuttoncaption",
            "char*.recommendsites",
            "char*.recommendsites.caption",
            "char2.recommendbuttoncaption",
            "char2.recommendsites",
            "char2.recommendsites.caption",
            "readmebuttoncaption",
            "sakura.updatebuttoncaption",
        ] {
            assert!(
                !is_allowed_resource_id(id),
                "{id} は windows-reactor 待ちか取らない裁定の名前なので許可集合に属してはならない"
            );
        }
    }

    /// バルーンのツールチップの色の 2 語は問い合わせないので許可集合に**入れない**。
    #[test]
    fn balloon_tooltip_color_names_are_not_allowed() {
        for id in [
            "balloon_tooltip.font.color",
            "balloon_tooltip.background.color",
        ] {
            assert!(
                !is_allowed_resource_id(id),
                "{id} は問い合わせない名前なので許可集合に属してはならない"
            );
        }
    }

    /// イベント許可集合とは**別族**であること: イベント ID はリソース判定を通らない
    /// （族の分離檻）。
    #[test]
    fn event_ids_are_not_resource_ids() {
        for ev in crate::schedule::events::ALLOWED_EVENT_IDS {
            assert!(
                !is_allowed_resource_id(ev),
                "イベント ID {ev} はリソース許可集合に属してはならない（別族）"
            );
        }
    }

    /// `resource_get` は任意の許可名について `"username"` と同じ形の GET を組む
    /// （id だけが違う・References なし・Status は snapshot 由来）。
    #[test]
    fn resource_get_builds_the_same_shape_for_any_allowed_id() {
        let call = resource_get(
            &ResourceId::Fixed("readmebutton.caption"),
            &ExecutionSnapshot::INACTIVE,
        );
        match call {
            ShioriCall::Get {
                id,
                references,
                status,
            } => {
                assert_eq!(
                    id,
                    crate::msg::EventId::Static("readmebutton.caption"),
                    "渡した id がそのまま照会 id になる"
                );
                assert!(
                    references.is_empty(),
                    "Resource GET は References を持たない"
                );
                assert_eq!(
                    status.render(),
                    None,
                    "INACTIVE スナップショットは Status ヘッダを出さない"
                );
            }
            ShioriCall::Notify { .. } => panic!("resource_get は GET を返すべき"),
        }
    }

    /// talk_active=true では Status: talking を snapshot から導出する（既存イベント構築子と同一規律）。
    #[test]
    fn resource_get_carries_talking_status_when_active() {
        let call = resource_get(
            &ResourceId::Fixed("username"),
            &ExecutionSnapshot {
                talk_active: true,
                ..ExecutionSnapshot::INACTIVE
            },
        );
        let status = match call {
            ShioriCall::Get { status, .. } => status.render(),
            ShioriCall::Notify { .. } => panic!("expected GET"),
        };
        assert_eq!(status, Some("talking".to_string()));
    }
}
