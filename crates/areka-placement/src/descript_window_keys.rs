//! descript の既定の面（`*.seriko.defaultsurface`）の読みと戻り先の候補の並び、
//! バルーンの動かせない指定（`*.balloon.dontmove`）の読み、
//! バルーンの倍率をシェルに連動させる指定（`*.balloon.syncscale`）の読み。
//!
//! 組み込みの既定の面（本体側 0・それ以外 10）を持つのはこのモジュールだけ。
//! 既定の面はゴーストの descript だけから読む（シェルの KV を引数に持たない＝型で守る）。
//! I/O を持たない（`config` だけを `super::config` で引く）。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_compose::SurfaceKeys;
use tracing::{debug, warn};

use super::config::{scope_prefixes, scoped_value};
use super::scope_set::{CharKey, char_key_scope};

// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#sakura.seriko.defaultsurface_2c_6570_5024:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#kero.seriko.defaultsurface_2c_6570_5024:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#char_2a.seriko.defaultsurface_2c_6570_5024:1
/// 既定の面のキーのスコープの後ろの綴り。
const DEFAULT_SURFACE_SUFFIX: &str = "seriko.defaultsurface";

/// 組み込みの既定の面（ukadoc の既定の値・本体側 0・それ以外 10）。
pub const fn builtin_default_surface(scope: usize) -> u32 {
    if scope == 0 { 0 } else { 10 }
}

/// スコープごとの descript の既定の面（書かれていなければ組み込みの既定の面）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DefaultSurfaces {
    /// descript に読める値が書かれていたスコープだけ（スコープ 2 以降を含む）。
    written: BTreeMap<usize, u32>,
}

impl DefaultSurfaces {
    /// どのスコープも書かれていない値（`Default` と同じ・呼び手はテスト）。
    pub fn builtin() -> Self {
        Self::default()
    }

    /// スコープの descript の既定の面。
    pub fn surface(&self, scope: usize) -> u32 {
        self.written
            .get(&scope)
            .copied()
            .unwrap_or(builtin_default_surface(scope))
    }

    /// 戻り先の候補の並び（`fallback_candidates(scope, self.surface(scope))`）。
    pub fn candidates(&self, scope: usize) -> Vec<u32> {
        fallback_candidates(scope, self.surface(scope))
    }

    /// 合成シェルの戻り先の候補の並び: 無い番号は、そのスコープの別名かまとめ書きの先に直す
    /// （[`SurfaceKeys::initial_surface`]）。合成シェルでなければ [`Self::candidates`] と等しい。
    pub fn candidates_in(&self, scope: usize, keys: &SurfaceKeys) -> Vec<u32> {
        let mut candidates = self.candidates(scope);
        if let Ok(character) = u32::try_from(scope) {
            for id in &mut candidates {
                *id = keys.initial_surface(character, *id);
            }
        }
        candidates
    }

    /// descript に書かれたスコープごとの戻り先の候補の並び。
    pub fn written_candidates(&self) -> BTreeMap<usize, Vec<u32>> {
        self.written
            .keys()
            .map(|&scope| (scope, self.candidates(scope)))
            .collect()
    }

    /// descript に書かれていないスコープの戻り先の候補の並び（組み込みの既定の面だけ）。
    pub fn unwritten_candidates(scope: usize) -> Vec<u32> {
        vec![builtin_default_surface(scope)]
    }

    /// スコープに最初に出す面: 候補の並び（[`Self::candidates_in`]）のうちシェルに在る最初の面、どれも無ければ組み込みの既定の面
    /// （測りと手本が同じ答えを使うので、窓の大きさと表示する面の原寸が一致する）。
    pub fn initial_surface(
        &self,
        scope: usize,
        keys: &SurfaceKeys,
        exists: impl Fn(u32) -> bool,
    ) -> u32 {
        first_existing(&self.candidates_in(scope, keys), exists)
            .unwrap_or(builtin_default_surface(scope))
    }
}

/// 戻り先の候補の並び: descript の既定の面、それが組み込みの既定の面と違えば続けて組み込みの既定の面。
pub fn fallback_candidates(scope: usize, descript_default: u32) -> Vec<u32> {
    let builtin = builtin_default_surface(scope);
    if descript_default == builtin {
        vec![builtin]
    } else {
        vec![descript_default, builtin]
    }
}

/// 候補の並びのうち、前から最初に在る面。
pub fn first_existing(candidates: &[u32], exists: impl Fn(u32) -> bool) -> Option<u32> {
    candidates.iter().copied().find(|&id| exists(id))
}

/// ゴーストの descript から既定の面を読む（`sakura.`＞`char0.`、`kero.`＞`char1.`、`char<n>.`（n≥2）の
/// `seriko.defaultsurface`）。値は前後の空白を除いて `u32` として読む。
pub fn read_default_surfaces(ghost_kv: &BTreeMap<String, String>) -> DefaultSurfaces {
    let mut written = BTreeMap::new();
    // 本体側・相方側は別名つき（配置の設定のほかのキーと同じ読み）。
    for scope in [0usize, 1] {
        if let Some((key, raw)) = scoped_entry(ghost_kv, scope, DEFAULT_SURFACE_SUFFIX) {
            insert_readable(&mut written, scope, &key, raw);
        }
    }
    // スコープ 2 以降は `char<n>.`（n は 10 進の 2 以上・先頭の 0 なし）だけ。
    for (key, raw) in ghost_kv {
        if let Some(scope) = numbered_scope(key, DEFAULT_SURFACE_SUFFIX) {
            insert_readable(&mut written, scope, key, raw);
        }
    }
    DefaultSurfaces { written }
}

// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#balloon.dontmove_2ctrue:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.balloon.dontmove_2c_6570_5024:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#kero.balloon.dontmove_2c_6570_5024:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#char_2a.balloon.dontmove_2c_6570_5024:1
/// バルーンの動かせない指定のキーのスコープの後ろの綴り（ゴーストの段はこの綴りそのもの）。
const BALLOON_DONTMOVE: &str = "balloon.dontmove";

/// スコープ別キーの値と、実際に書かれていた綴り（正典の綴りが在ればそれが読まれている）。
fn scoped_entry<'a>(
    kv: &'a BTreeMap<String, String>,
    scope: usize,
    suffix: &str,
) -> Option<(String, &'a str)> {
    let raw = scoped_value(kv, scope, &[suffix])?;
    let (canon, alias) = scope_prefixes(scope);
    let canon_key = format!("{canon}{suffix}");
    let key = match alias {
        Some(alias) if !kv.contains_key(&canon_key) => format!("{alias}{suffix}"),
        _ => canon_key,
    };
    Some((key, raw))
}

/// `scopes` のうち、descript の段が利用者のドラッグを禁止するスコープ。
/// 段の優先: シェルの `<スコープ>.balloon.dontmove`（`sakura.`＞`char0.`・`kero.`＞`char1.`・`char<n>.`）
/// ＞ ゴーストの `balloon.dontmove` ＞ 禁止しない。値は `0`・`1`・`true`・`false` だけを読む。
pub fn read_balloon_dontmove(
    ghost_kv: &BTreeMap<String, String>,
    shell_kv: &BTreeMap<String, String>,
    scopes: &[usize],
) -> BTreeSet<u32> {
    let mut locked = BTreeSet::new();
    // ゴーストの段は全スコープに共通なので 1 回だけ読む（読めない記録もスコープの数だけ重ねない）。
    let ghost = ghost_kv
        .get(BALLOON_DONTMOVE)
        .and_then(|raw| read_flag("all", BALLOON_DONTMOVE, raw));
    for &scope in scopes {
        // 読めない段は書かれていないものとして次の段へ進む。
        let shell = scoped_entry(shell_kv, scope, BALLOON_DONTMOVE)
            .and_then(|(key, raw)| read_flag(scope, &key, raw));
        // 収まらない番号の窓は在り得ないので、集合には入れない（`read_balloon_syncscale` と同じ）。
        if shell.or(ghost).unwrap_or(false)
            && let Ok(scope) = u32::try_from(scope)
        {
            locked.insert(scope);
        }
    }
    locked
}

/// 動かせない指定の値を読む（`0`・`false` → 許す・`1`・`true` → 禁止・それ以外は記録して読めない）。
/// 大文字小文字は区別しない（`TRUE` も `true`）。
fn read_flag(scope: impl std::fmt::Display, key: &str, raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "0" | "false" => Some(false),
        "1" | "true" => Some(true),
        _ => {
            warn!(
                event = "descript_value_unreadable",
                %scope,
                %key,
                value = %raw,
                "descript_value_unreadable: 動かせない指定が 0・1・true・false のどれでもない——次の段で決める"
            );
            None
        }
    }
}

/// 値を `u32` として読めれば入れ、読めなければ組み込みの面のまま記録を 1 件残す。
fn insert_readable(written: &mut BTreeMap<usize, u32>, scope: usize, key: &str, raw: &str) {
    match raw.trim().parse::<u32>() {
        Ok(id) => {
            written.insert(scope, id);
        }
        Err(error) => warn!(
            event = "descript_value_unreadable",
            scope,
            %key,
            value = %raw,
            %error,
            to = builtin_default_surface(scope),
            "descript_value_unreadable: 既定の面が 0 以上の整数として読めない——組み込みの既定の面を使う"
        ),
    }
}

// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#balloon.syncscale_2ctrue:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#sakura.balloon.syncscale_2ctrue:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#kero.balloon.syncscale_2ctrue:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#char_2a.balloon.syncscale_2ctrue:1
/// バルーンの倍率をシェルに連動させる指定のキーのスコープの後ろの綴り（ゴーストの段はこの綴りそのもの）。
const BALLOON_SYNCSCALE: &str = "balloon.syncscale";

/// `balloon.syncscale` の指定: スコープの付かない値と、スコープつきの値（シェルがゴーストに重なった後の値）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BalloonSyncScale {
    unscoped: Option<bool>,
    scoped: BTreeMap<u32, bool>,
}

impl BalloonSyncScale {
    /// スコープのバルーンの倍率をシェルに連動させるか（スコープつきの値、無ければスコープの付かない値、どちらも無ければ連動させない）。
    pub fn is_synced(&self, scope: u32) -> bool {
        self.scoped
            .get(&scope)
            .copied()
            .or(self.unscoped)
            .unwrap_or(false)
    }
}

/// ゴーストとシェルの `balloon.syncscale`・`sakura.`＞`char0.`・`kero.`＞`char1.`・`char<n>.`（n≥2）の
/// 4 つの綴りを読む。同じ綴りが両方に書かれていればシェルの値を使う。値は前後の空白を除き、大文字小文字を問わず
/// `true` のときだけ有効。
pub fn read_balloon_syncscale(
    ghost_kv: &BTreeMap<String, String>,
    shell_kv: &BTreeMap<String, String>,
) -> BalloonSyncScale {
    let mut merged: BTreeMap<String, String> = BTreeMap::new();
    for (key, raw) in ghost_kv.iter().chain(shell_kv) {
        if key.ends_with(BALLOON_SYNCSCALE) {
            merged.insert(key.clone(), raw.clone());
        }
    }
    let unscoped = merged
        .get(BALLOON_SYNCSCALE)
        .map(|raw| read_syncscale("all", BALLOON_SYNCSCALE, raw));
    let mut scoped = BTreeMap::new();
    let mut read = |scope: usize, key: &str, raw: &str| {
        // 収まらない番号の窓は在り得ないので、読んだ記録だけ残して表には入れない。
        let synced = read_syncscale(scope, key, raw);
        if let Ok(scope) = u32::try_from(scope) {
            scoped.insert(scope, synced);
        }
    };
    for scope in [0usize, 1] {
        if let Some((key, raw)) = scoped_entry(&merged, scope, BALLOON_SYNCSCALE) {
            read(scope, &key, raw);
        }
    }
    for (key, raw) in &merged {
        if let Some(scope) = numbered_scope(key, BALLOON_SYNCSCALE) {
            read(scope, key, raw);
        }
    }
    BalloonSyncScale { unscoped, scoped }
}

/// 連動の指定の値を読み、鍵ごとに警告より下の段の記録を 1 件残す（`true` 以外は指定なし）。
/// 大文字小文字は問わない（`TRUE` も `true`・`balloon.dontmove` と同じ決まり）。
fn read_syncscale(scope: impl std::fmt::Display, key: &str, raw: &str) -> bool {
    let synced = raw.trim().eq_ignore_ascii_case("true");
    debug!(
        event = "balloon_syncscale_read",
        %key,
        %scope,
        value = ?raw,
        synced,
        "balloon_syncscale_read: バルーンの倍率をシェルに連動させる指定を読んだ"
    );
    synced
}

/// `char<n>.<suffix>` のスコープ番号（読みは `scope_set::char_key_scope` が持つ）。
fn numbered_scope(key: &str, suffix: &str) -> Option<usize> {
    match char_key_scope(key)? {
        CharKey::Scope { scope, rest } if rest == suffix => Some(scope),
        _ => None,
    }
}

#[cfg(test)]
#[path = "descript_window_keys_tests.rs"]
mod tests;
