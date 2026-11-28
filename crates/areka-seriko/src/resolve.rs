//! サーフェス解決モジュール（解決層・純粋・所有 alias 表）。
//!
//! `Emote{key}` の不透明文字列（数値 id／`-1` 非表示／alias・name）を [`SurfaceTarget`] へ
//! 写す純粋層。実行時 `EmoWorld` に依存せず、構築時に emo-compose から取り出した所有
//! スナップショット（[`SurfaceKeys`]）と話し手だけで解決する。
//! ログや状態変更などの副作用は一切持たず、失敗（[`SurfaceTarget::Unresolved`]）の
//! error ログ＋skip は呼び手（actor）の責務。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_compose::{SurfaceKeyOutcome, SurfaceKeys};
use areka_sakura::ActorKey;

/// 解決結果（非表示センチネル・未解決を型で区別する）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceTarget {
    /// 表示すべき surface id（数値 id または alias／name 解決）。
    Show(u32),
    /// 非表示（`\s[-1]` 相当）。
    Hide,
    /// 解決不能（未知 alias・範囲外数値など。呼び手が error ログ＋skip）。
    Unresolved,
}

impl SurfaceTarget {
    /// 文字の層の規則での `\s` の答え。面の表（`surface_ids`）に無い番号は解決できない扱いにする。
    pub fn for_text(&self, surface_ids: &BTreeSet<u32>) -> SurfaceKeyOutcome {
        match self {
            Self::Show(id) if surface_ids.contains(id) => SurfaceKeyOutcome::Show(*id),
            Self::Hide => SurfaceKeyOutcome::Hide,
            Self::Show(_) | Self::Unresolved => SurfaceKeyOutcome::Unresolved,
        }
    }
}

/// surface 引数の解釈（解決層）。
///
/// emo-compose の別名と面の名前の表を所有スナップショットとして保持し、話し手と `Emote{key}` を
/// 決定論的に [`SurfaceTarget`] へ写す。同一入力に対し常に同一出力（純粋）。
#[derive(Clone)]
pub struct SurfaceResolver {
    /// キャラクターごとの別名と面の名前（emo-compose の `alias_snapshot()` 由来・正本二重定義しない）。
    keys: SurfaceKeys,
}

impl SurfaceResolver {
    /// 全キャラクター共通の名前の表から作る。
    pub fn new(aliases: BTreeMap<String, Vec<u32>>) -> Self {
        Self::from_keys(aliases.into())
    }

    /// キャラクターごとの別名と面の名前から作る（本番の作り方）。
    pub fn from_keys(keys: SurfaceKeys) -> Self {
        Self { keys }
    }

    /// 話し手 `actor` の `\s[key]` を解く（純粋・副作用なし・ログは呼び手）。
    ///
    /// 順: `-1`（`i64` で読む）→ 話し手の別名 → 面の名前 → `u32` の番号 → 解けない。
    /// 別名と名前は鍵の字面で引き、番号の並びが空なら無いものとして次へ進み、並びの先頭を採る。
    /// 話し手の綴りが数字でなければキャラクターの別名は引かない。
    pub fn resolve(&self, actor: &ActorKey, key: &str) -> SurfaceTarget {
        let number = key.parse::<i64>().ok();
        if number == Some(-1) {
            return SurfaceTarget::Hide;
        }
        let alias = actor
            .as_str()
            .parse::<u32>()
            .ok()
            .and_then(|character| self.keys.character_alias(character, key))
            .and_then(<[u32]>::first);
        let name = || self.keys.surface_name(key).and_then(<[u32]>::first);
        if let Some(&id) = alias.or_else(name) {
            return SurfaceTarget::Show(id);
        }
        number
            .and_then(|n| u32::try_from(n).ok())
            .map_or(SurfaceTarget::Unresolved, SurfaceTarget::Show)
    }
}

/// バルーン面 key 解決結果（seriko バルーン専用・シェルの [`SurfaceTarget`] とは別型ゆえ
/// シェルの経路に干渉しない）。名前形と破損数値をログ水準のために類別する。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BalloonResolve {
    /// `0..=u32::MAX` の数値 id（→ 後段 [`SurfaceTarget::Show`] で `apply_balloon`）。
    Show(u32),
    /// 非表示センチネル `-1`（→ 後段 [`SurfaceTarget::Hide`] で `apply_balloon`）。
    Hide,
    /// 非数値（名前形 `\b[バルーン１]`）＝文字の層（emo-text）が箱の名前で読む正当構文。
    /// alias 表は引かず（数値解決のみ）、呼び手（actor）は `debug!`＋skip する。
    NameForm,
    /// 数値だが不正（`-2`・負の非 `-1`・`u32` 超過）＝破損入力。
    /// 呼び手（actor）が error!＋skip する（シェル経路と同水準）。
    Invalid,
}

/// バルーン面 key の数値解決（alias／名前解決なし）。
///
/// 純関数（`self` 不要・alias 表を一切引かない・決定論）。[`SurfaceResolver::resolve`] は
/// 非数値を alias 表で引くが、本関数は**引かず** [`BalloonResolve::NameForm`] で止める
/// （名前の形は文字の層が読む。seriko は数だけを読む）。
///
/// 分岐:
/// 1. `key` を `i64` として parse
///    - 成功かつ `== -1` → [`BalloonResolve::Hide`]（非表示センチネル）
///    - 成功かつ非負で `u32` に収まる → [`BalloonResolve::Show`]
///    - 成功だが負の非 `-1`（`-2` 等）・`u32` 範囲外（`4294967296` 等）→ [`BalloonResolve::Invalid`]（破損入力）
/// 2. parse 失敗（非数値・名前形）→ [`BalloonResolve::NameForm`]（alias 非適用）
pub(crate) fn resolve_balloon_key(key: &str) -> BalloonResolve {
    // 数値枝: `-1` は i64 で受けて判定し、それ以外の非負を u32 へ写す
    //（SurfaceResolver::resolve の数値枝と同型の判定・ただし帰結の型が異なる）。
    if let Ok(value) = key.parse::<i64>() {
        if value == -1 {
            return BalloonResolve::Hide;
        }
        return match u32::try_from(value) {
            // 非負かつ u32 に収まる（負の非 -1 と範囲外は Err→Invalid）。
            Ok(id) => BalloonResolve::Show(id),
            Err(_) => BalloonResolve::Invalid,
        };
    }

    // 非数値枝: alias 表は引かない。名前の形は文字の層が読む。seriko は数だけを読む。
    BalloonResolve::NameForm
}

#[cfg(test)]
#[path = "resolve_text_tests.rs"]
mod text_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use areka_parsers::shell::AliasOwner;
    use std::collections::BTreeMap;

    fn sakura() -> ActorKey {
        ActorKey::from("0")
    }

    fn kero() -> ActorKey {
        ActorKey::from("1")
    }

    /// 手組みの小さな名前の表（emo2 実測値に一致）。
    fn hand_built() -> SurfaceResolver {
        let mut aliases: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        aliases.insert("通常".to_string(), vec![2100]);
        aliases.insert("静観".to_string(), vec![2106, 2206]);
        SurfaceResolver::new(aliases)
    }

    fn keys(entries: &[(AliasOwner, &str, &[u32])]) -> SurfaceResolver {
        let mut keys = SurfaceKeys::default();
        for (owner, key, ids) in entries {
            assert!(keys.insert(*owner, key.to_string(), ids.to_vec()));
        }
        SurfaceResolver::from_keys(keys)
    }

    #[test]
    fn numeric_positive_is_show() {
        let r = hand_built();
        assert_eq!(r.resolve(&sakura(), "2100"), SurfaceTarget::Show(2100));
    }

    #[test]
    fn numeric_zero_is_show() {
        let r = hand_built();
        assert_eq!(r.resolve(&sakura(), "0"), SurfaceTarget::Show(0));
    }

    #[test]
    fn minus_one_is_hide() {
        let r = hand_built();
        assert_eq!(r.resolve(&sakura(), "-1"), SurfaceTarget::Hide);
    }

    #[test]
    fn negative_non_minus_one_is_unresolved() {
        let r = hand_built();
        assert_eq!(r.resolve(&sakura(), "-2"), SurfaceTarget::Unresolved);
    }

    #[test]
    fn out_of_u32_range_is_unresolved() {
        let r = hand_built();
        // u32::MAX + 1 は i64 で parse 成功するが u32 に収まらない。
        assert_eq!(
            r.resolve(&sakura(), "4294967296"),
            SurfaceTarget::Unresolved
        );
    }

    #[test]
    fn u32_max_is_show() {
        let r = hand_built();
        assert_eq!(
            r.resolve(&sakura(), "4294967295"),
            SurfaceTarget::Show(u32::MAX)
        );
    }

    #[test]
    fn single_candidate_name_resolves() {
        let r = hand_built();
        assert_eq!(r.resolve(&sakura(), "通常"), SurfaceTarget::Show(2100));
    }

    #[test]
    fn multi_candidate_name_picks_first_deterministically() {
        let r = hand_built();
        assert_eq!(r.resolve(&kero(), "静観"), SurfaceTarget::Show(2106));
    }

    #[test]
    fn unknown_key_is_unresolved() {
        let r = hand_built();
        assert_eq!(
            r.resolve(&sakura(), "知らない名前"),
            SurfaceTarget::Unresolved
        );
    }

    #[test]
    fn empty_key_is_unresolved() {
        let r = hand_built();
        assert_eq!(r.resolve(&sakura(), ""), SurfaceTarget::Unresolved);
    }

    #[test]
    fn empty_vec_name_is_unresolved() {
        let mut aliases: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        aliases.insert("空".to_string(), Vec::new());
        let r = SurfaceResolver::new(aliases);
        assert_eq!(r.resolve(&sakura(), "空"), SurfaceTarget::Unresolved);
    }

    // ---- 規則の 5 段: -1 → 話し手の別名 → 面の名前 → 番号 → 解けない ----

    #[test]
    fn step_minus_one_hides_even_with_alias_keyed_minus_one() {
        let r = keys(&[
            (AliasOwner::Character(0), "-1", &[5]),
            (AliasOwner::SurfaceName, "-1", &[6]),
        ]);
        assert_eq!(r.resolve(&sakura(), "-1"), SurfaceTarget::Hide);
        assert_eq!(r.resolve(&sakura(), "-01"), SurfaceTarget::Hide);
    }

    #[test]
    fn step_character_alias_wins_over_surface_zero() {
        let r = keys(&[(AliasOwner::Character(0), "0", &[152])]);
        assert_eq!(r.resolve(&sakura(), "0"), SurfaceTarget::Show(152));
    }

    #[test]
    fn step_character_alias_wins_over_name() {
        let r = keys(&[
            (AliasOwner::Character(0), "笑顔", &[3]),
            (AliasOwner::SurfaceName, "笑顔", &[4]),
        ]);
        assert_eq!(r.resolve(&sakura(), "笑顔"), SurfaceTarget::Show(3));
        assert_eq!(r.resolve(&kero(), "笑顔"), SurfaceTarget::Show(4));
    }

    #[test]
    fn step_numeric_name_wins_over_number() {
        let r = keys(&[(AliasOwner::SurfaceName, "5", &[50])]);
        assert_eq!(r.resolve(&kero(), "5"), SurfaceTarget::Show(50));
    }

    #[test]
    fn step_plain_number_without_alias_is_number() {
        let r = keys(&[(AliasOwner::Character(0), "9", &[7])]);
        assert_eq!(r.resolve(&sakura(), "8"), SurfaceTarget::Show(8));
    }

    #[test]
    fn step_unknown_name_is_unresolved() {
        let r = keys(&[(AliasOwner::Character(0), "笑顔", &[3])]);
        assert_eq!(r.resolve(&sakura(), "泣き"), SurfaceTarget::Unresolved);
    }

    #[test]
    fn kero_only_key_is_not_borrowed_by_sakura() {
        let r = keys(&[
            (AliasOwner::Character(1), "13", &[11]),
            (AliasOwner::Character(1), "照れ", &[12]),
        ]);
        assert_eq!(r.resolve(&sakura(), "13"), SurfaceTarget::Show(13));
        assert_eq!(r.resolve(&sakura(), "照れ"), SurfaceTarget::Unresolved);
        assert_eq!(r.resolve(&kero(), "13"), SurfaceTarget::Show(11));
    }

    #[test]
    fn same_key_resolves_per_character() {
        let r = keys(&[
            (AliasOwner::Character(0), "9", &[7]),
            (AliasOwner::Character(1), "9", &[17]),
        ]);
        assert_eq!(r.resolve(&sakura(), "9"), SurfaceTarget::Show(7));
        assert_eq!(r.resolve(&kero(), "9"), SurfaceTarget::Show(17));
    }

    #[test]
    fn alias_picks_first_of_list() {
        let r = keys(&[(AliasOwner::Character(0), "静観", &[2106, 2206])]);
        assert_eq!(r.resolve(&sakura(), "静観"), SurfaceTarget::Show(2106));
    }

    #[test]
    fn empty_alias_falls_through_to_name_then_number() {
        let r = keys(&[
            (AliasOwner::Character(0), "笑顔", &[]),
            (AliasOwner::SurfaceName, "笑顔", &[4]),
            (AliasOwner::Character(0), "6", &[]),
            (AliasOwner::SurfaceName, "6", &[]),
        ]);
        assert_eq!(r.resolve(&sakura(), "笑顔"), SurfaceTarget::Show(4));
        assert_eq!(r.resolve(&sakura(), "6"), SurfaceTarget::Show(6));
    }

    #[test]
    fn key_is_looked_up_by_spelling() {
        let r = keys(&[(AliasOwner::Character(0), "9", &[7])]);
        assert_eq!(r.resolve(&sakura(), "09"), SurfaceTarget::Show(9));
    }

    #[test]
    fn non_numeric_actor_uses_names_and_numbers_only() {
        let r = keys(&[
            (AliasOwner::Character(0), "笑顔", &[3]),
            (AliasOwner::Character(0), "9", &[7]),
            (AliasOwner::SurfaceName, "通常", &[1]),
        ]);
        let actor = ActorKey::from("sakura");
        assert_eq!(r.resolve(&actor, "笑顔"), SurfaceTarget::Unresolved);
        assert_eq!(r.resolve(&actor, "9"), SurfaceTarget::Show(9));
        assert_eq!(r.resolve(&actor, "通常"), SurfaceTarget::Show(1));
    }

    /// emo2 fixture（実上流データ）の別名の表で、相方だけが別名を持つことを追験する。
    #[test]
    fn resolves_with_real_emo2_snapshot() {
        use areka_emo_compose::EmoWorld;

        let path = crate::sample_test_support::emo2_root()
            .join("shell")
            .join("master")
            .join("surfaces.txt");
        let content = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("emo2 surfaces.txt を読めること: {}: {e}", path.display()));
        let shell = areka_parsers::shell::parse(&content);
        let world = EmoWorld::build(&shell);
        let snapshot = world.alias_snapshot();
        assert!(!snapshot.is_empty(), "emo2 fixture は alias を含む");

        let resolver = SurfaceResolver::from_keys(snapshot);

        assert_eq!(resolver.resolve(&kero(), "0"), SurfaceTarget::Show(2100));
        assert_eq!(resolver.resolve(&kero(), "10"), SurfaceTarget::Show(2110));
        assert_eq!(resolver.resolve(&kero(), "通常"), SurfaceTarget::Show(2100));
        assert_eq!(resolver.resolve(&kero(), "静観"), SurfaceTarget::Show(2106));
        assert_eq!(resolver.resolve(&sakura(), "0"), SurfaceTarget::Show(0));
        assert_eq!(
            resolver.resolve(&sakura(), "通常"),
            SurfaceTarget::Unresolved
        );
        assert_eq!(
            resolver.resolve(&kero(), "存在しないエイリアス"),
            SurfaceTarget::Unresolved
        );
        assert_eq!(resolver.resolve(&kero(), "-1"), SurfaceTarget::Hide);
    }

    // ---- resolve_balloon_key（バルーン面 key・数値のみ・alias 非適用・純関数） ----

    #[test]
    fn balloon_numeric_positive_is_show() {
        // 数値 id → Show（→ 後段 SurfaceTarget::Show で apply_balloon）。
        assert_eq!(resolve_balloon_key("2"), BalloonResolve::Show(2));
    }

    #[test]
    fn balloon_zero_is_show() {
        // 0 も正当な数値 id（境界）。
        assert_eq!(resolve_balloon_key("0"), BalloonResolve::Show(0));
    }

    #[test]
    fn balloon_minus_one_is_hide() {
        // 非表示センチネル `-1` → Hide。
        assert_eq!(resolve_balloon_key("-1"), BalloonResolve::Hide);
    }

    #[test]
    fn balloon_name_form_is_name_form() {
        // 名前形（非数値 `\b[バルーン１]`）は alias 表を引かず NameForm で止める
        //（名前の形は文字の層が読む。seriko は数だけを読む）。
        assert_eq!(resolve_balloon_key("バルーン１"), BalloonResolve::NameForm);
    }

    #[test]
    fn balloon_negative_non_minus_one_is_invalid() {
        // 負の非 `-1`（破損数値）→ Invalid。
        assert_eq!(resolve_balloon_key("-2"), BalloonResolve::Invalid);
    }

    #[test]
    fn balloon_out_of_u32_range_is_invalid() {
        // u32::MAX + 1 は i64 で parse 成功するが u32 に収まらない → Invalid。
        assert_eq!(resolve_balloon_key("4294967296"), BalloonResolve::Invalid);
    }

    #[test]
    fn balloon_u32_max_is_show() {
        // 上端境界 u32::MAX は Show（範囲内）。
        assert_eq!(
            resolve_balloon_key("4294967295"),
            BalloonResolve::Show(u32::MAX)
        );
    }

    #[test]
    fn balloon_resolve_does_not_consult_alias_table() {
        // 純関数・alias 非適用の担保: SurfaceResolver では alias で引ける名前
        //（"通常"）も、resolve_balloon_key では表を引かず NameForm で止まる。
        assert_eq!(resolve_balloon_key("通常"), BalloonResolve::NameForm);
    }
}
