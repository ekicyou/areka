//! `areka-ghost` ⓪ghost の sylphya 結線層。
//!
//! ここでは descript 由来の名前情報（`GhostNames`）から sylphya のフラット静的値
//! （`selfname`／`selfname2`／`keroname`）を導出する純関数 [`derive_flat_statics`] と、
//! boot 系列が sylphya（統一プロパティシステム）を起動・結線するための薄い配線ヘルパ群
//! （アクター spawn・静的構成/baseware publish・prefetch sink クロージャ・provider 生成）を
//! 提供する。
//!
//! # テストの方針
//! [`derive_flat_statics`] は純関数（I/O・時計・乱数を持たない）であり、同一の `GhostNames`
//! からは常に同一順序・同一内容の `Vec` を返す。descript 実値解決の全判断分岐
//! （keroname の 3 分岐・selfname2 の有無・selfname の有無）を x64 純粋単体テストで固定する。
//! 配線ヘルパ（spawn／publish／sink／provider）は判断分岐を持たない薄い結線であり、
//! その振る舞いは boot 統合テストが受け持つ。

use std::path::{Path, PathBuf};

use areka_kanade::resources::{ResourceOutcome, ResourceSink};
use areka_parsers::package::GhostNames;
use areka_parsers::sakura::{property_var_name, property_var_names};
use areka_sakura::contract::SystemVarSnapshot;
use areka_sylphya::{
    AskerContext, AskerId, DottedResolution, ScopeRoots, SylphyaInit, SylphyaParts,
    SylphyaPublisher, SylphyaReader, parse_dotted, spawn_sylphya_with_failures,
};

use crate::runtime::SystemVarSource;

/// baseware 識別名（大域点付き `baseware.name`・実値）。
const BASEWARE_NAME: &str = "areka";

/// ログ target。
const LOG_TARGET: &str = "ghost-boot";

/// descript の名前情報 → sylphya フラット静的値（純関数）。
///
/// 生成規則（`doc/COMPAT_ARCHITECTURE.md` 参照）:
///
/// - `sakura.name` が `Some(v)` → `("selfname", v)` を積む。未定義なら積まない（素通し縮退）。
/// - `sakura.name2` が `Some(v)` → `("selfname2", v)` を積む。未定義なら**何も積まない**
///   （素通し縮退・フォールバック創作なし・既定値なし）。
/// - keroname（SSP 互換）:
///   - `kero.name` が `Some(v)` → `("keroname", v)` を積む。
///   - `kero.name` が `None` かつ `sakura.name` が `Some(v)` → `("keroname", v)` を積む
///     （SSP 互換フォールバック＝本体側の名前）。
///   - 両方 `None` → 何も積まない（素通し縮退）。
///
/// フラットトークン名は sylphya のフラット語彙に合わせ `%` を含まない
/// （`"selfname"`／`"selfname2"`／`"keroname"`）。返す `Vec` は決定論的な安定順
/// （selfname → selfname2 → keroname）で、これらは ghost が `PublishStatic` する。
pub fn derive_flat_statics(names: &GhostNames) -> Vec<(String, String)> {
    // 名前を足したら FLAT_STATIC_NAMES にも足す（読み直しで消す範囲）。
    let mut out: Vec<(String, String)> = Vec::new();

    // %selfname＝sakura.name。未定義→積まない（素通し縮退）。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_25selfname:1
    if let Some(v) = &names.sakura_name {
        out.push(("selfname".to_string(), v.clone()));
    }

    // %selfname2＝sakura.name2。未定義→積まない（素通し縮退・対応表 ②）。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_25selfname2:1
    if let Some(v) = &names.sakura_name2 {
        out.push(("selfname2".to_string(), v.clone()));
    }

    // %keroname＝kero.name。未定義なら sakura.name へフォールバック（SSP 互換）。
    // 両者未定義なら積まない（素通し縮退）。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_25keroname:1
    if let Some(v) = &names.kero_name {
        out.push(("keroname".to_string(), v.clone()));
    } else if let Some(v) = &names.sakura_name {
        out.push(("keroname".to_string(), v.clone()));
    }

    out
}

/// [`derive_flat_statics`] が積みうるフラットな静的名の全部。
pub const FLAT_STATIC_NAMES: [&str; 3] = ["selfname", "selfname2", "keroname"];

/// `names` で起動したなら積まれない静的名（[`FLAT_STATIC_NAMES`] のうち
/// [`derive_flat_statics`] に無いもの）。読み直しはこれを sylphya から消し、起動時と同じ状態にする
/// （ukadoc は名前が無いときの値を定めない）。
pub fn absent_flat_statics(names: &GhostNames) -> Vec<String> {
    let flat = derive_flat_statics(names);
    FLAT_STATIC_NAMES
        .iter()
        .filter(|name| !flat.iter().any(|(f, _)| f == *name))
        .map(|name| name.to_string())
        .collect()
}

// ============================================================================
// sylphya 起動・結線の薄い配線ヘルパ（判断分岐なし）
// ============================================================================

/// スコープ root の profile フォルダ（`<base>/profile/areka/`）を組む（層別 profile 物理分離）。
///
/// sylphya はパスを解釈しない最下層規律ゆえ、所属実体（ghost/shell）の分離は結線側の per-実体 profile
/// ディレクトリの物理分離が担う。ghost スコープは `<MountModel.shiori.dir>`、shell スコープは
/// `<ShellMount.dir>` を base に取る。
pub fn profile_areka_root(base: &Path) -> PathBuf {
    base.join("profile").join("areka")
}

/// ghost 自身の `AskerId` を `MountModel.shiori.dir` の正準文字列から構築する。
///
/// フラット静的値（selfname 等）・SHIORI 照会値（username）の per-asker 着地先であり、
/// provider／prefetch sink が同一 asker を共有する（同一ゴーストの読み書きが一致する）。
pub fn ghost_asker_id(shiori_dir: &Path) -> AskerId {
    AskerId::new(shiori_dir.to_string_lossy().into_owned())
}

/// boot 系列の sylphya アクターを起動する（本番の置き場の口＝[`areka_sylphya::store::fs_backend`]）。
///
/// `roots` は層別 profile root（ghost/shell/app/balloon）。番人が層ごとの sylphya.sqlite を開き、
/// 覚える値はそこから読む（ファイルの無い層は空扱い）。書き込みは呼び手の `persist_put` と、`boot` の
/// profile の根の作成（`runtime.rs` の step 2b）が行う。返る [`SylphyaParts`] の reader は
/// 結線直後から読める。
///
/// `failures` は保存の失敗の受け口。`Some` なら保存が失敗するたびに中身を 1 件送る。
pub fn spawn_ghost_sylphya(
    roots: ScopeRoots,
    failures: Option<std::sync::mpsc::Sender<areka_sylphya::PersistFailure>>,
) -> SylphyaParts {
    spawn_sylphya_with_failures(
        SylphyaInit::new(roots, areka_sylphya::store::fs_backend()),
        failures,
    )
}

/// 静的構成層を publish する（フラット＝`derive_flat_statics`・大域点付き＝baseware 2 項）。
///
/// フラット（selfname/selfname2/keroname）は `asker` の per-asker 区画へ、baseware（`baseware.name`
/// ＝実値 `"areka"`／`baseware.version`＝`baseware_version`）は大域点付き区画へ着地する
/// （sylphya `PublishStatic` の flat/dotted 区分に対応）。投函のみで反映はアクターが担う——呼び出し側は
/// 必要に応じ `barrier()` で反映完了を待つ。
pub fn publish_ghost_statics(
    publisher: &SylphyaPublisher,
    asker: AskerId,
    names: &GhostNames,
    baseware_version: &str,
) {
    let flat = derive_flat_statics(names);
    let dotted = vec![
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#baseware.name:1
        ("baseware.name".to_string(), BASEWARE_NAME.to_string()),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#baseware.version:1
        ("baseware.version".to_string(), baseware_version.to_string()),
    ];
    publisher.publish_static(asker, flat, dotted);
}

/// kanade へ注入する実 [`ResourceSink`]（publish_shiori＋barrier のクロージャ）。
///
/// prefetch 段（kanade boot 系列）が `(id, outcome)` を **同期的に** 呼ぶ。本 sink は:
/// - [`ResourceOutcome::Value(v)`] → `publish_shiori(asker, id, Some(v))`
/// - [`ResourceOutcome::NoContent`]／[`ResourceOutcome::Failed`] → `publish_shiori(asker, id, None)`
///   （不在の観測記録・既定値は書かない＝sakura の唯一定義点に残置）
///
/// を投函した **後** `barrier()` で反映完了を待ってから返る。これにより prefetch→初回 talk までの
/// 反映順序が決定論化する。barrier が [`areka_actor::ReplyError`] を返す（sylphya アクター死亡）場合は
/// **error＋続行**（永久ブロックしない・panic しない）。
pub fn make_username_resource_sink(publisher: SylphyaPublisher, asker: AskerId) -> ResourceSink {
    Box::new(move |id, outcome| {
        let value = match outcome {
            ResourceOutcome::Value(v) => Some(v),
            // 204／失敗は不在記録（既定値縮退は消費側 sakura の責務）。
            ResourceOutcome::NoContent | ResourceOutcome::Failed(_) => None,
        };
        publisher.publish_shiori(asker.clone(), id.to_string(), value);
        if let Err(err) = publisher.barrier() {
            tracing::error!(
                target: LOG_TARGET,
                id = id,
                error = %err,
                "sylphya barrier failed after publishing shiori resource \
                 (actor stopped); continuing without reflection guarantee"
            );
        }
    })
}

/// `FromSylphya` provider を構築する（reader＋自 asker を捕捉・`talk_snapshot` → [`SystemVarSnapshot`]）。
///
/// dispatcher が talk 起動ごとに一度呼び出す（凍結像の刻印点）。呼び出し時点の読み口から
/// [`SylphyaReader::talk_snapshot`]（値実在フラット名のみの `BTreeMap`）を取り、各名→値を
/// sakura 所有の [`SystemVarSnapshot`] へ insert 写像して返す。sakura の契約（`SystemVarSnapshot`・
/// 値源優先・既定値唯一定義点）は無改変で、変わるのは **スナップショットの源**（sylphya の読み口）だけ。
pub fn from_sylphya_provider(reader: SylphyaReader, asker: AskerId) -> SystemVarSource {
    let ctx = AskerContext { asker };
    Box::new(move |script: &str| {
        let raw = reader.talk_snapshot(&ctx);
        // talk 起動ごとに 1 回、スナップショットの源が sylphya 読み口であることを記録する
        // （この固定 target/メッセージは実機の確かめと単体テストが見る）。
        tracing::debug!(
            target: "areka_ghost",
            asker = ctx.asker.as_str(),
            count = raw.len(),
            "talk snapshot from sylphya reader"
        );
        let mut snapshot = snapshot_from(raw);
        fill_property_vars(&reader, &ctx, script, &mut snapshot);
        snapshot
    })
}

/// 翻訳用の写しの源を構築する（再生用の [`from_sylphya_provider`] と同じ読み口から読む）。
///
/// 再生用の固定の記録「talk snapshot from sylphya reader」は実機の確かめで数を数える記録
/// なので、翻訳用はそれを出さず、別の記録「translate snapshot from sylphya reader」を出す。
pub(crate) fn translate_snapshot_source(reader: SylphyaReader, asker: AskerId) -> SystemVarSource {
    let ctx = AskerContext { asker };
    Box::new(move |script: &str| {
        let raw = reader.talk_snapshot(&ctx);
        tracing::debug!(
            target: "areka_ghost",
            asker = ctx.asker.as_str(),
            count = raw.len(),
            "translate snapshot from sylphya reader"
        );
        let mut snapshot = snapshot_from(raw);
        fill_property_vars(&reader, &ctx, script, &mut snapshot);
        snapshot
    })
}

// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_25property_5b_30d7_30ed_30d1_30c6_30a3_540d_5d:1
/// 台本の `%property[…]` の値を写しへ入れる（`\![get,property]` と同じ読み・同じ名前は 1 回だけ引く）。
fn fill_property_vars(
    reader: &SylphyaReader,
    ctx: &AskerContext,
    script: &str,
    snapshot: &mut SystemVarSnapshot,
) {
    for spelling in property_var_names(script) {
        let Some(name) = property_var_name(&spelling) else {
            continue;
        };
        // resolve_dotted_str は読めない名前で warn! を出すので、自分で分けて debug! に留める。
        let value = match parse_dotted(name) {
            Ok(path) => match reader.resolve_dotted(ctx, &path) {
                DottedResolution::Value(v) => v,
                DottedResolution::NotFound => String::new(),
            },
            Err(error) => {
                tracing::debug!(event = "property_var_unreadable", name, error = %error);
                String::new()
            }
        };
        snapshot.insert(spelling, value);
    }
}

/// 読み口の写し（名前→値）を sakura の [`SystemVarSnapshot`] へ写す。
fn snapshot_from(raw: impl IntoIterator<Item = (String, String)>) -> SystemVarSnapshot {
    let mut snapshot = SystemVarSnapshot::default();
    for (name, value) in raw {
        snapshot.insert(name, value);
    }
    snapshot
}

#[cfg(test)]
#[path = "sylphya_wiring_property_tests.rs"]
mod sylphya_wiring_property_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// `GhostNames` は `#[non_exhaustive]` ゆえ他クレートから構造体リテラル構築不可。
    /// `Default` を起点にフィールドをミューテートして組み立てる（決定論檻の入力構築）。
    fn names(
        sakura_name: Option<&str>,
        sakura_name2: Option<&str>,
        kero_name: Option<&str>,
    ) -> GhostNames {
        let mut n = GhostNames::default();
        n.sakura_name = sakura_name.map(|s| s.to_string());
        n.sakura_name2 = sakura_name2.map(|s| s.to_string());
        n.kero_name = kero_name.map(|s| s.to_string());
        n
    }

    // --- selfname ---

    /// sakura.name あり → `selfname` エントリが実値で積まれる。
    #[test]
    fn selfname_present_when_sakura_name_defined() {
        let got = derive_flat_statics(&names(Some("むらさき"), None, None));
        assert!(
            got.contains(&("selfname".to_string(), "むらさき".to_string())),
            "sakura.name 定義時は selfname が実値で積まれるべき: {got:?}"
        );
    }

    /// sakura.name 未定義 → `selfname` エントリを積まない（素通し縮退）。
    #[test]
    fn selfname_absent_when_sakura_name_undefined() {
        let got = derive_flat_statics(&names(None, None, None));
        assert!(
            !got.iter().any(|(k, _)| k == "selfname"),
            "sakura.name 未定義時は selfname を積まない（素通し）: {got:?}"
        );
    }

    // --- selfname2 ---

    /// sakura.name2 あり → `selfname2` エントリが実値で積まれる。
    #[test]
    fn selfname2_present_when_name2_defined() {
        let got = derive_flat_statics(&names(Some("むらさき"), Some("紫"), None));
        assert!(
            got.contains(&("selfname2".to_string(), "紫".to_string())),
            "sakura.name2 定義時は selfname2 が実値で積まれるべき: {got:?}"
        );
    }

    /// sakura.name2 未定義 → `selfname2` エントリを積まない（素通し縮退・フォールバック創作なし）。
    #[test]
    fn selfname2_absent_when_name2_undefined() {
        let got = derive_flat_statics(&names(Some("むらさき"), None, None));
        assert!(
            !got.iter().any(|(k, _)| k == "selfname2"),
            "sakura.name2 未定義時は selfname2 を積まない（素通し・既定値やフォールバックを創作しない）: {got:?}"
        );
    }

    // --- keroname 3 分岐 ---

    /// (a) kero.name あり → `keroname` = kero.name。
    #[test]
    fn keroname_from_kero_name_when_defined() {
        let got = derive_flat_statics(&names(Some("むらさき"), None, Some("エモ")));
        assert!(
            got.contains(&("keroname".to_string(), "エモ".to_string())),
            "kero.name 定義時は keroname = kero.name: {got:?}"
        );
    }

    /// (b) kero.name 未定義＋sakura.name あり → `keroname` = sakura.name（SSP 互換フォールバック）。
    #[test]
    fn keroname_falls_back_to_sakura_name_when_kero_undefined() {
        let got = derive_flat_statics(&names(Some("むらさき"), None, None));
        assert!(
            got.contains(&("keroname".to_string(), "むらさき".to_string())),
            "kero.name 未定義＋sakura.name 定義時は keroname が sakura.name へフォールバック: {got:?}"
        );
    }

    /// (c) kero.name・sakura.name 両方未定義 → `keroname` エントリを積まない（素通し縮退）。
    #[test]
    fn keroname_absent_when_both_undefined() {
        let got = derive_flat_statics(&names(None, None, None));
        assert!(
            !got.iter().any(|(k, _)| k == "keroname"),
            "kero.name・sakura.name 両方未定義時は keroname を積まない（素通し）: {got:?}"
        );
    }

    /// kero.name が定義されていれば sakura.name の有無に依らず kero.name が勝つ（フォールバック非適用）。
    #[test]
    fn keroname_prefers_kero_name_over_sakura_fallback() {
        let got = derive_flat_statics(&names(Some("むらさき"), None, Some("エモ")));
        assert!(
            got.contains(&("keroname".to_string(), "エモ".to_string()))
                && !got.contains(&("keroname".to_string(), "むらさき".to_string())),
            "kero.name 定義時は sakura.name へフォールバックしない: {got:?}"
        );
    }

    // --- 全語彙同時・順序・決定論 ---

    /// 全て定義 → selfname／selfname2／keroname がこの安定順で並ぶ（決定論の順序契約）。
    #[test]
    fn full_names_produce_stable_order() {
        let got = derive_flat_statics(&names(Some("むらさき"), Some("紫"), Some("エモ")));
        assert_eq!(
            got,
            vec![
                ("selfname".to_string(), "むらさき".to_string()),
                ("selfname2".to_string(), "紫".to_string()),
                ("keroname".to_string(), "エモ".to_string()),
            ],
            "安定順（selfname → selfname2 → keroname）で並ぶべき"
        );
    }

    /// 同一 `GhostNames` からは常に同一の `Vec`（順序・内容）を返す（決定論）。
    #[test]
    fn deterministic_same_input_same_output() {
        let n = names(Some("むらさき"), None, None);
        let a = derive_flat_statics(&n);
        let b = derive_flat_statics(&n);
        assert_eq!(a, b, "同一入力は同一出力（決定論）");
        // フォールバック経路でも selfname と keroname の両方が sakura.name 由来で並ぶ。
        assert_eq!(
            a,
            vec![
                ("selfname".to_string(), "むらさき".to_string()),
                ("keroname".to_string(), "むらさき".to_string()),
            ]
        );
    }

    /// [`FLAT_STATIC_NAMES`] は [`derive_flat_statics`] が積みうる名の全部と一致する
    /// （名を足して一覧に足し忘れると、読み直しで古い値が残る）。
    #[test]
    fn flat_static_names_match_what_derive_can_publish() {
        let all = names(Some("むらさき"), Some("紫"), Some("エモ"));
        let keys: Vec<_> = derive_flat_statics(&all)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(keys, FLAT_STATIC_NAMES);
        assert_eq!(
            absent_flat_statics(&names(None, None, None)),
            FLAT_STATIC_NAMES
        );
    }

    // --- provider 差替の固定ログ ---

    /// `from_sylphya_provider` が生成するスナップショットのたびに、固定ログ
    /// `debug!(target: "areka_ghost", "talk snapshot from sylphya reader")` が**必ず 1 回**発火する。
    /// ログが削除・target/メッセージ変更・レベル変更されると落ちる。
    ///
    /// 共有機構へ委譲する [`crate::test_log_capture::capture`] で捕捉し、並列 `cargo test` 負荷下
    /// でも `Interest::never` 焼き付きに影響されず決定論的に判定する（bare `with_default` 不使用）。
    #[test]
    fn provider_snapshot_emits_fixed_debug_log() {
        use crate::test_log_capture::{assert_logged, capture};

        // 空 roots（全 None）で sylphya を起動——本番の置き場の口だが root 不在で FS を一切触らない
        // （load_scope は root 不在→空縮退・決定論）。selfname を publish して asker 区画へ着地させる。
        let parts = spawn_ghost_sylphya(ScopeRoots::default(), None);
        let asker = AskerId::new("ghost/provider-log-cage");
        parts.publisher.publish_static(
            asker.clone(),
            vec![("selfname".into(), "さくら".into())],
            vec![],
        );
        parts
            .publisher
            .barrier()
            .expect("barrier while actor alive");

        let provider = from_sylphya_provider(parts.reader.clone(), asker);

        // provider をテストスレッド上で駆動——debug! は同一スレッドで発火し capture が確実に捕える。
        let mut snapshot = None;
        let events = capture(|| {
            snapshot = Some(provider(""));
        });

        // 固定ログが規約どおり（target="areka_ghost"・DEBUG・固定メッセージ）で発火している。
        assert_logged(
            &events,
            tracing::Level::DEBUG,
            "areka_ghost",
            "talk snapshot from sylphya reader",
        );
        // スナップショットの源が sylphya 読み口であること（publish した値が provider 像に載る）。
        assert_eq!(
            snapshot
                .expect("provider produced a snapshot")
                .get("selfname"),
            Some("さくら"),
            "provider 像は sylphya 読み口由来（publish した selfname が載る）"
        );

        parts.publisher.close();
        parts
            .handle
            .join()
            .expect("clean close joins without panic");
    }

    /// sylphya の役者を畳んだ後に sink を呼ぶと、barrier の失敗が ERROR で 1 件だけ記録され、
    /// sink は panic せず返る（続行）。
    #[test]
    fn a_dead_sylphya_barrier_is_logged_as_error() {
        use crate::test_log_capture::capture;

        let parts = spawn_ghost_sylphya(ScopeRoots::default(), None);
        parts.publisher.close();
        parts
            .handle
            .join()
            .expect("clean close joins without panic");

        let sink = make_username_resource_sink(parts.publisher, AskerId::new("ghost/dead-barrier"));
        let events = capture(|| sink("username", ResourceOutcome::Value("さくら".into())));

        let errors: Vec<_> = events
            .iter()
            .filter(|e| e.target == LOG_TARGET && e.level == tracing::Level::ERROR)
            .collect();
        assert_eq!(
            errors.len(),
            1,
            "barrier の失敗は ERROR で 1 件: {events:?}"
        );
    }
}
