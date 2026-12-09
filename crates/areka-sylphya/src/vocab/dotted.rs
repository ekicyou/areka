//! 点付き語彙台帳: ルート枝 10・汎用名 17・SET 有効群・ext 亜枝イベント名予約。
//!
//! ukadoc `list_propertysystem.html` の点付きプロパティ木を key モデル上の第一級
//! 語彙として保持する。backing を登録した枝（`baseware.*`・動く値の口へ登録した値）だけを実導出し、
//! ほかは NOT_FOUND へ縮退する（backing 登録だけで実導出化できる差替シーム付き）。
//!
//! SET 有効群は書込 API の型シームのみを予約し、M1 では実書込を行わない。
//! ext 亜枝（`activeghostlist(...).ext.*`・`pluginlist(...).ext.*`）の対応イベント名は
//! 予約のみで、M1 ではイベント発火を行わない。

use crate::vocab::SetSemantics;

/// 点付き語彙のルート枝 10 本（顔ぶれと重複の無さはテスト `dotted_roots_match_exactly` が縛る・並びは縛らない）。
///
/// ukadoc のルート枝はちょうど 10 本（`calendarlist` 等は存在しない）。
/// 実導出は `baseware` と `currentghost` の一部・他は NOT_FOUND 縮退（key モデル上は第一級で保持）。
pub const DOTTED_ROOTS: &[&str] = &[
    "system",
    "baseware",
    "ghostlist",
    "activeghostlist",
    "currentghost",
    "balloonlist",
    "headlinelist",
    "pluginlist",
    "history",
    "rateofuselist",
];

/// 汎用プロパティ名 17 種（顔ぶれはテスト `generic_prop_names_match_exactly` が縛る・並びは縛らない）。
///
/// リスト系ルート枝（ghostlist / currentghost 等）配下で共通に現れる名前族。
/// `shiori.変数名`・`char*.bind.menu` はテンプレート形（変数名/キャラクタ番号を含む名の型）
/// で、語彙台帳としては型どおりに第一級保持する。`[SET]` 印の 4 名（menu / sakura.bind.menu / kero.bind.menu / char*.bind.menu）
/// は SET 有効群にも登録される（`SET_EFFECTIVE` 参照）。
pub const GENERIC_PROP_NAMES: &[&str] = &[
    "name",
    "sakuraname",
    "keroname",
    "craftmanw",
    "craftmanurl",
    "path",
    "thumbnail",
    "update_result",
    "update_time",
    "homeurl",
    "username",
    "shiori.変数名",
    "index",
    "menu",
    "sakura.bind.menu",
    "kero.bind.menu",
    "char*.bind.menu",
];

/// SET 有効群（正準語彙のうち SET が有効な名前族・件数 25）。
///
/// 書込 API の**型シームのみ**を予約し、M1 では実書込を行わない。全項目を
/// [`SetSemantics::RuntimeCommand`]（運行コマンド書込・ランタイムへの命令）へ写す——
/// [`SetSemantics::StoreWrite`] は**正準語彙外の自由 dotted key**（asker 別
/// host 区画への反映）に予約され、SET 有効群の正準語彙には現れない。SET 無効な正準語彙への
/// 書込は `NotSettable`（受理＋警告＋非反映）として扱う（`doc/COMPAT_ARCHITECTURE.md` 対応表・
/// 正典沈黙の areka 裁量）。
///
/// 群構成（ukadoc `list_propertysystem.html`）:
/// - 基本 3 項: `surface.num`（SET=`\s[]` 等価）・`animation.num`（SET=`\i[]` 連続等価）・`seriko.defaultsurface`
/// - mousecursor 群 10 項: 本体側 6・balloon 側 4
/// - seriko.cursor / tooltip 群 4 項: cursor の path/name・tooltip の text/name
/// - menu / bind.menu 群 4 項: `GENERIC_PROP_NAMES` の `[SET]` 4 名と同一
/// - 正典追随 4 項: `seriko.sticky-window`・サウンド SET 3 葉（`pause`・`playing`・`position`）
///
/// ## 件数 25 の導出（2 通り）
///
/// - **登記の側**: 21 項（基本・mousecursor・cursor/tooltip・menu の各群）に、正典追随の 4 項
///   （`seriko.sticky-window`・`pause`・`playing`・`position`）を加えて 25。
/// - **照合元の側**: 調査台帳 `doc/ukadoc-coverage/ledger/property.toml` で
///   「書き込み: 正典 SET有効」と記録する行は 26 行。そこから先送り中の 1 行（窓の重なり順の
///   プロパティ。所有は互換記録 `doc/COMPAT_ARCHITECTURE.md` の該当行を参照）を除いて 25 行。
///   このうち `seriko.cursor.path` と `seriko.tooltip.text` はセレクタの書き方違い（当たり判定名で
///   指す形と番号で指す形）で台帳が 2 行ずつに分かれているが、本表では 1 項目ずつなので 2 項目ぶん
///   縮んで 23 項目。これに、正典に設定の定めが無いまま areka が先取りで登記している
///   `seriko.cursor.name`・`seriko.tooltip.name` の 2 項目を足して 25。
///
/// 注記: 2 通りが同じ 25 に着くのは偶然の一致である（「台帳 2 行→本表 1 項目」の −2 と
/// 「先取り」の ＋2 が相殺しているだけ）。「26 から 1 を引く」だけの数え方は、本表の件数の
/// 根拠にならない。
///
/// 26 行に数えないもの: `activeghostlist(...).ext.拡張プロパティ名`・`pluginlist(...).ext.拡張プロパティ名`
/// 系の 4 行。正典本文は `property.set` を起こして設定すると述べるが `[SET有効]` の印は無く、
/// ext 亜枝の中継形なので 26 行に含めない（台帳の当該行の note のとおり）。この 4 行の語彙と
/// 運搬は本表の範囲外。
///
/// 既知の食い違い: 先取り 2 項（`seriko.cursor.name`・`seriko.tooltip.name`）は、正典が SET 有効と
/// 定めていない名前を登記している状態である（印が無く、族の頭の継承も無い＝areka の先取り）。
/// この食い違いは記録するだけで解消していない。
///
/// 本表は末尾形で持つ。正典のフルキーの形は [`SET_EFFECTIVE_FULL_KEYS`] に組で持ち、末尾形と
/// どちらで当たっても運行の値になる（[`SOUND_PROP_NAMES`] の説明文を参照）。
pub const SET_EFFECTIVE: &[(&str, SetSemantics)] = &[
    ("surface.num", SetSemantics::RuntimeCommand),
    ("animation.num", SetSemantics::RuntimeCommand),
    ("seriko.defaultsurface", SetSemantics::RuntimeCommand),
    // mousecursor 群（本体側 6）。
    ("mousecursor", SetSemantics::RuntimeCommand),
    ("mousecursor.text", SetSemantics::RuntimeCommand),
    ("mousecursor.wait", SetSemantics::RuntimeCommand),
    ("mousecursor.hand", SetSemantics::RuntimeCommand),
    ("mousecursor.grip", SetSemantics::RuntimeCommand),
    ("mousecursor.arrow", SetSemantics::RuntimeCommand),
    // mousecursor 群（balloon 側 4）。
    ("balloon.mousecursor", SetSemantics::RuntimeCommand),
    ("balloon.mousecursor.text", SetSemantics::RuntimeCommand),
    ("balloon.mousecursor.wait", SetSemantics::RuntimeCommand),
    ("balloon.mousecursor.arrow", SetSemantics::RuntimeCommand),
    // seriko.cursor / tooltip 群 4 項。
    ("seriko.cursor.path", SetSemantics::RuntimeCommand),
    ("seriko.cursor.name", SetSemantics::RuntimeCommand),
    ("seriko.tooltip.text", SetSemantics::RuntimeCommand),
    ("seriko.tooltip.name", SetSemantics::RuntimeCommand),
    // menu / bind.menu 群 4 項（GENERIC_PROP_NAMES の [SET] 4 名）。
    ("menu", SetSemantics::RuntimeCommand),
    ("sakura.bind.menu", SetSemantics::RuntimeCommand),
    ("kero.bind.menu", SetSemantics::RuntimeCommand),
    ("char*.bind.menu", SetSemantics::RuntimeCommand),
    // 正典追随 4 項。`pause`・`playing`・`position` の URL は記録用の表
    // `SOUND_PROP_NAMES` の同名要素に置く（正典の項目としては各 1 つ）。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.seriko.sticky-window:1
    ("seriko.sticky-window", SetSemantics::RuntimeCommand),
    ("pause", SetSemantics::RuntimeCommand),
    ("playing", SetSemantics::RuntimeCommand),
    ("position", SetSemantics::RuntimeCommand),
];

/// 運行の値の正典のフルキーの形と、対応する [`SET_EFFECTIVE`] の項目。
///
/// 形は [`crate::pull::PullShape`] の文字（選択子は `(*)`）。区切りの名前 `char*` は `char` と
/// 1 桁以上の数字に当たる。`seriko.cursor.name`・`seriko.tooltip.name` は正典に SET の定めが
/// 無いので形を持たない。
/// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html
pub(crate) const SET_EFFECTIVE_FULL_KEYS: &[(&str, &str)] = &[
    ("surface.num", "currentghost.scope(*).surface.num"),
    ("animation.num", "currentghost.scope(*).animation.num"),
    (
        "seriko.defaultsurface",
        "currentghost.scope(*).seriko.defaultsurface",
    ),
    ("mousecursor", "currentghost.mousecursor"),
    ("mousecursor.text", "currentghost.mousecursor.text"),
    ("mousecursor.wait", "currentghost.mousecursor.wait"),
    ("mousecursor.hand", "currentghost.mousecursor.hand"),
    ("mousecursor.grip", "currentghost.mousecursor.grip"),
    ("mousecursor.arrow", "currentghost.mousecursor.arrow"),
    ("balloon.mousecursor", "currentghost.balloon.mousecursor"),
    (
        "balloon.mousecursor.text",
        "currentghost.balloon.mousecursor.text",
    ),
    (
        "balloon.mousecursor.wait",
        "currentghost.balloon.mousecursor.wait",
    ),
    (
        "balloon.mousecursor.arrow",
        "currentghost.balloon.mousecursor.arrow",
    ),
    (
        "seriko.cursor.path",
        "currentghost.seriko.cursor.scope(*).mouseuplist.index(*).path",
    ),
    (
        "seriko.cursor.path",
        "currentghost.seriko.cursor.scope(*).mousedownlist.index(*).path",
    ),
    (
        "seriko.cursor.path",
        "currentghost.seriko.cursor.scope(*).mousehoverlist.index(*).path",
    ),
    (
        "seriko.cursor.path",
        "currentghost.seriko.cursor.scope(*).mousewheellist.index(*).path",
    ),
    (
        "seriko.cursor.path",
        "currentghost.seriko.cursor.scope(*).mouseuplist(*).path",
    ),
    (
        "seriko.cursor.path",
        "currentghost.seriko.cursor.scope(*).mousedownlist(*).path",
    ),
    (
        "seriko.cursor.path",
        "currentghost.seriko.cursor.scope(*).mousehoverlist(*).path",
    ),
    (
        "seriko.cursor.path",
        "currentghost.seriko.cursor.scope(*).mousewheellist(*).path",
    ),
    (
        "seriko.tooltip.text",
        "currentghost.seriko.tooltip.scope(*).textlist.index(*).text",
    ),
    (
        "seriko.tooltip.text",
        "currentghost.seriko.tooltip.scope(*).textlist(*).text",
    ),
    ("seriko.sticky-window", "currentghost.seriko.sticky-window"),
    ("menu", "currentghost.shelllist.current.menu"),
    ("menu", "currentghost.shelllist.index(*).menu"),
    ("menu", "currentghost.shelllist(*).menu"),
    ("sakura.bind.menu", "currentghost.sakura.bind.menu"),
    ("kero.bind.menu", "currentghost.kero.bind.menu"),
    ("char*.bind.menu", "currentghost.char*.bind.menu"),
    ("pause", "currentghost.sound.index(*).pause"),
    ("pause", "currentghost.sound(*).pause"),
    ("playing", "currentghost.sound.index(*).playing"),
    ("playing", "currentghost.sound(*).playing"),
    ("position", "currentghost.sound.index(*).position"),
    ("position", "currentghost.sound(*).position"),
];

/// 正典「サウンドプロパティ名」の葉 18（記録用・書き込みの仕分け `classify_set` は読まない）。
///
/// 括弧を含まない 10 葉は SSP 2.8.72、`meta.` を伴う 8 葉は SSP 2.8.73。
///
/// ## 件数 18 の導出
///
/// 正典「サウンドプロパティ名」の葉は 18 件＝括弧を含まない 10 葉（`duration`・`error`・`id`・
/// `loop`・`name`・`path`・`preload`・`pause`・`playing`・`position`）＋ `meta.` を伴う 8 葉
/// （`meta.album`〜`meta.year`）。調査台帳 `property.toml` のサウンドの独立行 18 と一致する。
///
/// `name`・`path` は [`GENERIC_PROP_NAMES`] にも同じ綴りがあるが、正典はサウンドの `name`・`path`
/// を汎用名の `name`・`path` とは別の項目（アンカー `name:2`／`path:2` と `name:1`／`path:1`）として
/// 定めている。本表はサウンド族の記録なので汎用名の表からは引かない（汎用名の表の件数 17 は
/// 動かさない）。`pause`・`playing`・`position` は [`SET_EFFECTIVE`] にも載るが本表からは外さない。
///
/// ## 正典に根拠のない areka 固有の作り（是正した点と残した点）
///
/// - **是正した点**: [`SET_EFFECTIVE`] が末尾形でしか持たれず、実際の書込キー
///   （例 `currentghost.sound(要素名).pause`）と突き合わされなかった。正典のフルキーの形を
///   [`SET_EFFECTIVE_FULL_KEYS`] に足し、書き込みの仕分けはフルキーでも運行の値と判定する。
/// - **残した点 1（葉の名前だけで正準語彙とみなす判定）**: 書き込みの仕分け（`keytable.rs` の
///   鍵の表の葉の行）は、キーの根が [`DOTTED_ROOTS`] に無くても、葉の名前が
///   [`GENERIC_PROP_NAMES`] に載っていれば正準語彙（設定できない名前）とみなす。正典はどの葉も
///   属する根の下でのみ定義しており、葉の名前が単独で意味を持つ定めは無い。利用者から見える
///   結果として、正典に無い名前（例 `myplugin.name`）への書き込みは「受理して捨てる」になる。
/// - **残した点 2（末尾形の当て方）**: `surface.num`・`menu` のような末尾形だけの名前も今のとおり
///   運行の値と判定する。鍵の表の行を変えずに済み、末尾形で書く既存の呼び手と試験の分かれ方が
///   変わらないため。
pub const SOUND_PROP_NAMES: &[&str] = &[
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#duration:1
    "duration",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#error:1
    "error",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#id:1
    "id",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#loop:1
    "loop",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#name:2
    "name",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#path:2
    "path",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#preload:1
    "preload",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#pause:1
    "pause",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#playing:1
    "playing",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#position:1
    "position",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#meta.album:1
    "meta.album",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#meta.albumartist:1
    "meta.albumartist",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#meta.artist:1
    "meta.artist",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#meta.artwork:1
    "meta.artwork",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#meta.genre:1
    "meta.genre",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#meta.title:1
    "meta.title",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#meta.track:1
    "meta.track",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#meta.year:1
    "meta.year",
];

/// ext 亜枝の GET イベント名（予約のみ・M1 では発火しない）。
///
/// `activeghostlist(...).ext.*`・`pluginlist(...).ext.*` は所有者（ゴースト/プラグイン）側へ
/// この名の SHIORI/PLUGIN イベントを発生させて値を取得する語彙。M1 は名前の予約に留め、
/// イベント発火（ext 亜枝の実働）は α 後の領分。
pub const EXT_EVENT_GET: &str = "property.get";

/// ext 亜枝の SET イベント名（予約のみ・M1 では発火しない）。
pub const EXT_EVENT_SET: &str = "property.set";

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// ルート枝 10 本の集合が過不足なく一致（タイポ・重複・欠落を検出）。
    #[test]
    fn dotted_roots_match_exactly() {
        let expected: [&str; 10] = [
            "system",
            "baseware",
            "ghostlist",
            "activeghostlist",
            "currentghost",
            "balloonlist",
            "headlinelist",
            "pluginlist",
            "history",
            "rateofuselist",
        ];
        let got: BTreeSet<&str> = DOTTED_ROOTS.iter().copied().collect();
        let exp: BTreeSet<&str> = expected.iter().copied().collect();
        assert_eq!(got, exp);
        assert_eq!(DOTTED_ROOTS.len(), got.len(), "DOTTED_ROOTS に重複あり");
    }

    /// 汎用名に重複がない（件数＝集合サイズ）。
    #[test]
    fn generic_prop_names_no_duplicates() {
        let set: BTreeSet<&str> = GENERIC_PROP_NAMES.iter().copied().collect();
        assert_eq!(
            GENERIC_PROP_NAMES.len(),
            set.len(),
            "GENERIC_PROP_NAMES に重複あり"
        );
    }

    /// 汎用名 17 種が過不足なく一致。
    #[test]
    fn generic_prop_names_match_exactly() {
        let expected: [&str; 17] = [
            "name",
            "sakuraname",
            "keroname",
            "craftmanw",
            "craftmanurl",
            "path",
            "thumbnail",
            "update_result",
            "update_time",
            "homeurl",
            "username",
            "shiori.変数名",
            "index",
            "menu",
            "sakura.bind.menu",
            "kero.bind.menu",
            "char*.bind.menu",
        ];
        let got: BTreeSet<&str> = GENERIC_PROP_NAMES.iter().copied().collect();
        let exp: BTreeSet<&str> = expected.iter().copied().collect();
        assert_eq!(got, exp);
    }

    /// SET 有効群に key 重複がない。
    #[test]
    fn set_effective_no_duplicate_keys() {
        let set: BTreeSet<&str> = SET_EFFECTIVE.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            SET_EFFECTIVE.len(),
            set.len(),
            "SET_EFFECTIVE に key 重複あり"
        );
    }

    /// SET 有効群の全群メンバーが登録済み。
    #[test]
    fn set_effective_covers_all_named_group_members() {
        let keys: BTreeSet<&str> = SET_EFFECTIVE.iter().map(|(k, _)| *k).collect();
        let required: [&str; 25] = [
            "surface.num",
            "animation.num",
            "seriko.defaultsurface",
            "mousecursor",
            "mousecursor.text",
            "mousecursor.wait",
            "mousecursor.hand",
            "mousecursor.grip",
            "mousecursor.arrow",
            "balloon.mousecursor",
            "balloon.mousecursor.text",
            "balloon.mousecursor.wait",
            "balloon.mousecursor.arrow",
            "seriko.cursor.path",
            "seriko.cursor.name",
            "seriko.tooltip.text",
            "seriko.tooltip.name",
            "menu",
            "sakura.bind.menu",
            "kero.bind.menu",
            "char*.bind.menu",
            "seriko.sticky-window",
            "pause",
            "playing",
            "position",
        ];
        for member in required {
            assert!(keys.contains(member), "SET 有効群に {member} が欠落");
        }
        let exp: BTreeSet<&str> = required.iter().copied().collect();
        assert_eq!(keys, exp);
    }

    /// SET 有効群の意味論は全て RuntimeCommand（StoreWrite は正準語彙外の自由 key 用）。
    #[test]
    fn set_effective_all_runtime_command() {
        for (key, sem) in SET_EFFECTIVE {
            assert_eq!(
                *sem,
                SetSemantics::RuntimeCommand,
                "{key} は RuntimeCommand であるべき"
            );
        }
        let surface = SET_EFFECTIVE
            .iter()
            .find(|(k, _)| *k == "surface.num")
            .unwrap();
        assert_eq!(surface.1, SetSemantics::RuntimeCommand);
    }

    /// ext 亜枝イベント名は予約定数として厳密一致し、どの解決の表にも入らない。
    #[test]
    fn ext_event_names_reserved_exact() {
        assert_eq!(EXT_EVENT_GET, "property.get");
        assert_eq!(EXT_EVENT_SET, "property.set");
        for reserved in [EXT_EVENT_GET, EXT_EVENT_SET] {
            assert!(
                crate::vocab::flat::FLAT_VOCAB
                    .iter()
                    .all(|e| e.token != reserved),
                "{reserved} はフラット解決語彙に混入しない"
            );
            assert!(
                !DOTTED_ROOTS.contains(&reserved),
                "{reserved} はルート枝でない"
            );
            assert!(
                !GENERIC_PROP_NAMES.contains(&reserved),
                "{reserved} は汎用名でない"
            );
        }
    }
}

/// 記録用の表・設定可能語彙への登記を項目ごとに判定する兄弟テスト。
#[cfg(test)]
#[path = "dotted_set_ledger_tests.rs"]
mod set_ledger_tests;

#[cfg(test)]
#[path = "dotted_full_keys_tests.rs"]
mod full_keys_tests;
