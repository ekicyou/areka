//! 起動解決の純粋な判断。
//!
//! 起動するゴースト（9 通り）とバルーン（8 分岐＝argv・記憶・descript・同梱・唯一・既定・
//! 無作為・0。経路 `Kept`・`DefaultGhost` は鎖でなく `boot_config` の最後の段が作る）を「argv・記憶の値・ゴーストの descript の 2 鍵・同梱の名・列挙の素性」だけから
//! 決める。判断は I/O・時計・乱数源を持たず、無作為は「候補数 → 添字」の関数を注入する
//! （本番は [`pick_index`]）。列挙の並びは判断に使わない。ただ 1 点、descript の
//! `balloon` に `name` が一致するバルーンが複数在るときだけ、列挙の並び（ゴーストの中が先、それぞれフォルダ名の昇順）で
//! 最初のものにする。
//!
//! 既定の定数 [`DEFAULT_GHOST_FOLDER`]／[`DEFAULT_BALLOON_FOLDER`] はこのファイルだけが持ち、
//! 解決の判断での参照はそれぞれゴーストの段 4・バルーンの段 6 の 1 か所だけ。
//! 判断の外では、席の名簿（`seat_roster`）が切替の途中の最後のゴーストに既定ゴーストを使う。

use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};

use crate::app_exit::ExitOrigin;
use areka_ghost::catalog::{BalloonEntry, GhostEntry};
use areka_ghost::catalog_shells::{ShellTier, find_shared_shell, find_shell, shell_tier};
use areka_ghost::same_folder_name;
use areka_ghost::sylphya_wiring::profile_areka_root;
use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::default_shell_folder;
use areka_sylphya::store::fs_backend;
use areka_sylphya::{
    PersistFailure, PersistKey, PersistOutcome, PersistScope, ScopeRoots, SylphyaPublisher,
    load_scope, remove_scope_keys,
};

// 判断と記憶の直読みの消費者は起動前の解決（`install::startup::resolve_boot`）。記憶の書き込み
// （[`LastUsed`]）の消費者は boot 成功直後の `boot_seam::on_boot_ok`。

/// 既定ゴースト（配布物に必ず同梱）。
pub const DEFAULT_GHOST_FOLDER: &str = "emo2";
/// 既定バルーン（フォルダ名と id はバイト一致）。
pub const DEFAULT_BALLOON_FOLDER: &str = "areka-balloon";

/// ゴーストが決まった経路（記録に載せる）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GhostRoute {
    Argv,
    /// `--ghost` の指し先で決まった（記憶・印の書き込みは他の経路と同じ）。
    Pointed,
    Memory,
    Only,
    Default,
    Random,
    /// 実行中の切替で決まった（記憶を書く経路。書かないのは `Argv` だけ）。
    Switched,
}

/// バルーンが決まった経路（記録に載せる）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BalloonRoute {
    Argv,
    Memory,
    /// ゴーストの descript.txt の `default.balloon.path`・`balloon` で決まった。
    Descript,
    Companion,
    Only,
    Default,
    Random,
    /// 切替先の候補が 0 なので、切り替えの直前まで使っていたバルーンのまま起こした。
    Kept,
    /// 起動するゴーストの候補が 0 なので、既定のゴーストに決まるバルーンで起こした。
    DefaultGhost,
}

impl BalloonRoute {
    /// 前回のバルーンの記憶へ書く経路か（`Argv`・`Kept`・`DefaultGhost` は書かない）。
    pub fn writes_memory(self) -> bool {
        !matches!(self, Self::Argv | Self::Kept | Self::DefaultGhost)
    }
}

/// 決まったゴースト（argv なら渡されたパスそのもの・それ以外は当たった和の項目の場所）。
/// argv の経路だけ `folder` が `None`（根の外かもしれないので名前を持たない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostDecision {
    pub route: GhostRoute,
    pub dir: PathBuf,
    pub folder: Option<String>,
}

/// 決まったバルーン（argv なら渡されたパスそのもの・それ以外は当たった和の項目の場所）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalloonDecision {
    pub route: BalloonRoute,
    pub dir: PathBuf,
    pub folder: Option<String>,
}

/// 0 体。告知の文面に置くべき場所を載せるため各根の格納フォルダ（上から）を持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NoGhost {
    pub ghost_stores: Vec<PathBuf>,
}

/// 0。告知の文面に置くべき場所を載せるため各根の格納フォルダ（上から）を持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoBalloon {
    pub balloon_stores: Vec<PathBuf>,
}

/// ゴーストの判断の入力（argv・記憶の値・列挙の結果だけ）。
/// `argv` があるとき `memory`／`listed`／`stores` は読まない（空でよい）。
pub(crate) struct GhostInputs<'a> {
    /// argv[1]
    pub argv: Option<&'a Path>,
    /// `--ghost` の指し先（場所・フォルダ名）。在れば記憶・列挙は読まない。
    pub pointed: Option<(&'a Path, &'a str)>,
    /// `--random`（記憶・唯一・既定の段を飛ばして列挙から無作為に選ぶ）。
    pub random: bool,
    /// App スコープ `areka.last.ghost`
    pub memory: Option<&'a str>,
    /// 和の `list_ghosts`（フォルダ名の昇順）
    pub listed: &'a [GhostEntry],
    /// 見つかる根の `ghost\`（上から・記録と 0 体の失敗に載せる）
    pub stores: &'a [PathBuf],
}

/// バルーンの判断の入力。`argv` があるとき他は読まない（空でよい）。
pub(crate) struct BalloonInputs<'a> {
    /// argv[2]
    pub argv: Option<&'a Path>,
    /// 起動するゴーストの Ghost スコープ `areka.last.balloon`
    pub memory: Option<&'a str>,
    /// ゴーストの descript.txt の `default.balloon.path`
    pub default_balloon_path: Option<&'a str>,
    /// ゴーストの descript.txt の `balloon`
    pub balloon_name: Option<&'a str>,
    /// `<ゴースト>/install.txt` の同梱の最初の 1 個（無印 → `balloon0`）の `*.directory`
    pub companion: Option<&'a str>,
    /// `balloons_for` の一覧（ゴーストの中が先、それぞれフォルダ名の昇順）
    pub listed: &'a [BalloonEntry],
    /// 見つかる根の `balloon\`（上から・記録と 0 の失敗に載せる）
    pub stores: &'a [PathBuf],
}

/// 格納フォルダの列を記録の値へ（`; ` でつなぐ・根 1 つならその綴りそのまま）。
pub(crate) fn joined(stores: &[PathBuf]) -> String {
    stores
        .iter()
        .map(|s| s.display().to_string())
        .collect::<Vec<_>>()
        .join("; ")
}

/// フォルダ名が `name` と同じ和の項目（在る・無いの判定だけ。並びは見ない）。
fn find<'a>(listed: &'a [GhostEntry], name: &str) -> Option<&'a GhostEntry> {
    listed
        .iter()
        .find(|e| same_folder_name(&e.identity.folder, name))
}

/// [`find`] のバルーンの一覧版（フォルダ名で突き合わせる）。
fn find_balloon<'a>(listed: &'a [BalloonEntry], name: &str) -> Option<&'a BalloonEntry> {
    listed
        .iter()
        .find(|e| same_folder_name(&e.identity.folder, name))
}

/// descript の `balloon` の突き合わせ: `name` が一致する最初（列挙の並び＝ゴーストの中が先、それぞれフォルダ名の昇順）、
/// 1 つも無いときに限りフォルダ名（実行中の `\![change,balloon,名前]` のふつうの名前と同じ）。
fn find_balloon_by_name<'a>(listed: &'a [BalloonEntry], name: &str) -> Option<&'a BalloonEntry> {
    listed
        .iter()
        .find(|e| e.identity.name.as_deref() == Some(name))
        .or_else(|| find_balloon(listed, name))
}

/// descript の段で鍵ごとに使う突き合わせ（[`find_balloon`] か [`find_balloon_by_name`]）。
type FindBalloon = for<'l> fn(&'l [BalloonEntry], &str) -> Option<&'l BalloonEntry>;

/// 段 1〜5＋0 体に、段 1b（指し先）・`--random` の段を足した並び。`pick` は「候補数 n（≥ 2）→ 0..n の添字」。純粋。
pub(crate) fn resolve_ghost(
    inputs: &GhostInputs<'_>,
    pick: impl FnOnce(usize) -> usize,
) -> Result<GhostDecision, NoGhost> {
    // 段 1: argv（開発者の上書き・記憶と列挙は見ない）。
    if let Some(argv) = inputs.argv {
        return Ok(GhostDecision {
            route: GhostRoute::Argv,
            dir: argv.to_path_buf(),
            folder: None,
        });
    }
    // 段 1b: `--ghost` の指し先（記憶・印・列挙に関わらず）。
    if let Some((dir, folder)) = inputs.pointed {
        return Ok(GhostDecision {
            route: GhostRoute::Pointed,
            dir: dir.to_path_buf(),
            folder: Some(folder.to_owned()),
        });
    }
    let listed = inputs.listed;
    // 当たった和の項目の場所とフォルダ名をそのまま使う（根から組み直さない）。
    let at = |route, entry: &GhostEntry| GhostDecision {
        route,
        dir: entry.dir.clone(),
        folder: Some(entry.identity.folder.clone()),
    };
    // `--random`: 記憶・唯一・既定を飛ばして列挙から選ぶ。
    if inputs.random {
        let entry = match listed {
            [] => {
                return Err(NoGhost {
                    ghost_stores: inputs.stores.to_vec(),
                });
            }
            [only] => only,
            _ => &listed[pick(listed.len())],
        };
        tracing::info!(
            event = "ghost_random_requested",
            folder = entry.identity.folder.as_str(),
            candidates = listed.len(),
            "[boot_resolve] --random なので置き場のゴーストから無作為に選びました"
        );
        return Ok(at(GhostRoute::Random, entry));
    }
    // 段 2: 記憶（列挙に在れば）。在らねば黙って読み替えず warn して次へ。
    if let Some(memory) = inputs.memory {
        match find(listed, memory) {
            Some(entry) => return Ok(at(GhostRoute::Memory, entry)),
            None => tracing::warn!(
                event = "last_ghost_not_found",
                memory,
                ghost_store = %joined(inputs.stores),
                "[boot_resolve] 前回のゴーストが根に見つからないので次の候補へ進みます"
            ),
        }
    }
    match listed {
        [] => Err(NoGhost {
            ghost_stores: inputs.stores.to_vec(),
        }),
        // 段 3: 唯一。
        [only] => Ok(at(GhostRoute::Only, only)),
        _ => {
            // 段 4: 既定（DEFAULT_GHOST_FOLDER を参照するのはこの段だけ）。
            if let Some(entry) = find(listed, DEFAULT_GHOST_FOLDER) {
                return Ok(at(GhostRoute::Default, entry));
            }
            // 段 5: 無作為。
            let entry = &listed[pick(listed.len())];
            tracing::info!(
                event = "ghost_picked_randomly",
                folder = entry.identity.folder.as_str(),
                candidates = listed.len(),
                "[boot_resolve] 既定のゴーストが無いので無作為に選びました"
            );
            Ok(at(GhostRoute::Random, entry))
        }
    }
}

/// 段 1〜7＋0。`pick` は「候補数 n（≥ 2）→ 0..n の添字」。純粋。
pub(crate) fn resolve_balloon(
    inputs: &BalloonInputs<'_>,
    pick: impl FnOnce(usize) -> usize,
) -> Result<BalloonDecision, NoBalloon> {
    // 段 1: argv（開発者の上書き・以下を見ない）。
    if let Some(argv) = inputs.argv {
        return Ok(BalloonDecision {
            route: BalloonRoute::Argv,
            dir: argv.to_path_buf(),
            folder: None,
        });
    }
    let listed = inputs.listed;
    // 当たった和の項目の場所とフォルダ名をそのまま使う（根から組み直さない）。
    let at = |route, entry: &BalloonEntry| BalloonDecision {
        route,
        dir: entry.dir.clone(),
        folder: Some(entry.identity.folder.clone()),
    };
    let store = joined(inputs.stores);
    // 段 2: ゴーストごとの記憶（同梱より先）。
    if let Some(memory) = inputs.memory {
        match find_balloon(listed, memory) {
            Some(entry) => return Ok(at(BalloonRoute::Memory, entry)),
            None => tracing::warn!(
                event = "last_balloon_not_found",
                memory,
                balloon_store = %store,
                "[boot_resolve] 前回のバルーンが根にもゴーストの中にも見つからないので次の候補へ進みます"
            ),
        }
    }
    // 段 3: ゴーストの descript.txt（`default.balloon.path` → `balloon`・当たった鍵より後ろは見ない）。
    // 値は読み替えない（`..`・絶対パス・区切りはフォルダ名に完全一致しないので当たらない）。
    // `random`・`lastinstalled` も他の値と同じく突き合わせるだけ。
    let descript: [(&str, Option<&str>, FindBalloon); 2] = [
        (
            "default.balloon.path",
            inputs.default_balloon_path,
            find_balloon,
        ),
        ("balloon", inputs.balloon_name, find_balloon_by_name),
    ];
    for (key, value, find) in descript {
        let Some(value) = value else { continue };
        match find(listed, value) {
            Some(entry) => return Ok(at(BalloonRoute::Descript, entry)),
            None => tracing::warn!(
                event = "descript_balloon_not_found",
                key,
                value,
                balloon_store = %store,
                "[boot_resolve] ゴーストの descript.txt が指すバルーンが根にもゴーストの中にも見つからないので次の候補へ進みます"
            ),
        }
    }
    // 段 4: ゴーストの同梱（install.txt の同梱の最初の 1 個＝無印 → `balloon0`）。
    if let Some(companion) = inputs.companion {
        match find_balloon(listed, companion) {
            Some(entry) => return Ok(at(BalloonRoute::Companion, entry)),
            None => tracing::warn!(
                event = "companion_balloon_not_found",
                companion,
                balloon_store = %store,
                "[boot_resolve] ゴーストの同梱バルーンが根にもゴーストの中にも見つからないので次の候補へ進みます"
            ),
        }
    }
    match listed {
        [] => Err(NoBalloon {
            balloon_stores: inputs.stores.to_vec(),
        }),
        // 段 5: 唯一。
        [only] => Ok(at(BalloonRoute::Only, only)),
        _ => {
            // 段 6: 既定（DEFAULT_BALLOON_FOLDER を参照するのはこの段だけ）。
            if let Some(entry) = find_balloon(listed, DEFAULT_BALLOON_FOLDER) {
                return Ok(at(BalloonRoute::Default, entry));
            }
            // 段 7: 無作為。
            let entry = &listed[pick(listed.len())];
            tracing::info!(
                event = "balloon_picked_randomly",
                folder = entry.identity.folder.as_str(),
                candidates = listed.len(),
                "[boot_resolve] 既定のバルーンが無いので無作為に選びました"
            );
            Ok(at(BalloonRoute::Random, entry))
        }
    }
}

/// 本番の添字（std の `RandomState` のプロセスごとの鍵から。新規依存 0）。
/// 質は問わない（初回起動の 1 回だけ・その後は記憶で固定）。`n == 0` は呼ばれない。
pub fn pick_index(n: usize) -> usize {
    (RandomState::new().hash_one(n) % n as u64) as usize
}

// ---------------------------------------------------------------- 記憶の直読みと書き込み

/// `scope` の記憶ファイルを実 fs から直接読み、`key` の値を拾う（アクター不在の起動前用）。
/// 読めなければ無し（`load_scope` が不在・読取失敗を空へ縮退し、失敗は warn を残す）。
pub(crate) fn read_last(
    scope: PersistScope,
    roots: &ScopeRoots,
    key: PersistKey,
) -> Option<String> {
    load_scope(scope, roots, &fs_backend())
        .into_iter()
        .find_map(|(k, v)| (k == key).then_some(v))
}

/// 起動前の記憶の直読み（App スコープ `areka.last.ghost`）。無ければ `None`。
pub fn read_last_ghost(app_profile_dir: &Path) -> Option<String> {
    read_last(
        PersistScope::App,
        &app_roots(app_profile_dir),
        PersistKey::LastGhost,
    )
}

/// 起動前の記憶の直読み（App スコープの鍵を `keys` の順に読む）。無い鍵は `None`。
pub fn read_app_values(app_profile_dir: &Path, keys: &[PersistKey]) -> Vec<Option<String>> {
    let roots = app_roots(app_profile_dir);
    keys.iter()
        .map(|&key| read_last(PersistScope::App, &roots, key))
        .collect()
}

/// 起動前の記憶の直読み（起動するゴーストの Ghost スコープ `areka.last.balloon`）。
/// 根は boot が据える場所と同じ `profile_areka_root(<ゴースト>/ghost/master)`。無ければ `None`。
pub fn read_last_balloon(ghost_dir: &Path) -> Option<String> {
    read_last(
        PersistScope::Ghost,
        &ghost_roots(ghost_dir),
        PersistKey::LastBalloon,
    )
}

/// 起動前の記憶の直読み（起動するゴーストの Ghost スコープ `areka.last.shell`）。
/// 置き場は [`read_last_balloon`] と同じ。無ければ `None`。
pub(crate) fn read_last_shell(ghost_dir: &Path) -> Option<String> {
    read_last(
        PersistScope::Ghost,
        &ghost_roots(ghost_dir),
        PersistKey::LastShell,
    )
}

/// 起動するゴーストの Ghost スコープの根（boot が据える `profile_areka_root(<ゴースト>/ghost/master)`）。
fn ghost_roots(ghost_dir: &Path) -> ScopeRoots {
    ScopeRoots {
        ghost: Some(profile_areka_root(&ghost_dir.join("ghost").join("master"))),
        ..ScopeRoots::default()
    }
}

/// 起こす処理へ渡すシェルの名前。`dir` がゴーストの中ならフォルダ名、ほかは絶対パス。
pub(crate) fn shell_field(
    roots: &areka_ghost::BasewareRoots,
    ghost_dir: &Path,
    dir: &Path,
) -> String {
    match dir.file_name() {
        Some(name) if shell_tier(roots, ghost_dir, dir) == ShellTier::Ghost => {
            name.to_string_lossy().into_owned()
        }
        _ => dir.to_string_lossy().into_owned(),
    }
}

/// 読み直しの先のシェルのフォルダ。今のシェルが最上位のときだけ、最上位の中で同じフォルダ名を
/// 探し直す（先の根に写しが在れば写し・ゴーストの中の同じ名前には替わらない）。ほかは `running` のまま。
pub(crate) fn running_shell_dir(
    roots: Option<&areka_ghost::BasewareRoots>,
    ghost_dir: &Path,
    running: &Path,
) -> PathBuf {
    roots
        .filter(|r| shell_tier(r, ghost_dir, running) == ShellTier::Shared)
        .and_then(|r| find_shared_shell(r, &running.file_name()?.to_string_lossy()))
        .map_or_else(|| running.to_path_buf(), |shell| shell.entry.dir)
}

/// 組み直しと読み直しのシェルの欄（[`shell_field`]）。今のシェルのフォルダから作り、探し直さない。
pub(crate) fn running_shell_field(
    roots: Option<&areka_ghost::BasewareRoots>,
    ghost_dir: &Path,
    running: Option<PathBuf>,
) -> Option<String> {
    let no_roots = areka_ghost::BasewareRoots::new(Vec::new());
    running.map(|dir| shell_field(roots.unwrap_or(&no_roots), ghost_dir, &dir))
}

/// 起動のシェル。記憶の名前を `find_shell` の段の順（エイリアス → ゴーストの中 → 最上位）で引き、
/// ゴーストの中ならフォルダ名、ほかは絶対パスを返す（`menu,hidden` でも可）。どの段にも無ければ
/// （`..`・区切り・絶対パスの壊れた記憶も）`warn!` 1 件で既定へ進む。既定のシェルの名前も同じ順に引き、
/// ゴーストの中に在るか、どの段にも無ければ `None`（既定のシェルの解決に任せる）。記憶は起動の成功
/// （`LastUsed::record`）がシェルのフォルダの末尾で書き直す。
pub(crate) fn decide_boot_shell(
    roots: Option<&areka_ghost::BasewareRoots>,
    ghost_dir: &Path,
) -> Option<String> {
    let no_roots = areka_ghost::BasewareRoots::new(Vec::new());
    let roots = roots.unwrap_or(&no_roots);
    if let Some(name) = read_last_shell(ghost_dir) {
        if let Some(shell) = find_shell(roots, ghost_dir, &name) {
            return Some(shell_field(roots, ghost_dir, &shell.dir));
        }
        tracing::warn!(
            event = "boot_shell_missing",
            name = %name,
            expected = %ghost_dir.join("shell").join(&name).join("descript.txt").display(),
            "[boot_resolve] 前回のシェルが見つからないので既定のシェルで起動します（起動に成功すれば記憶は既定のシェルへ書き直ります）"
        );
    }
    let default = default_shell_folder(ghost_dir, DefaultEncoding::Ansi)?;
    let dir = find_shell(roots, ghost_dir, &default)?.dir;
    (shell_tier(roots, ghost_dir, &dir) != ShellTier::Ghost)
        .then(|| dir.to_string_lossy().into_owned())
}

pub(crate) fn app_roots(app_profile_dir: &Path) -> ScopeRoots {
    ScopeRoots {
        app: Some(app_profile_dir.to_path_buf()),
        ..ScopeRoots::default()
    }
}

// ---------------------------------------------------------------- 起動中の印
//
// 印（App スコープ `areka.last.running`）は「今動いているゴーストのフォルダ名の並び」。起こす前に
// 名簿（`seat_roster`）が書き、きれいな終わりでだけ消す（強制終了・クラッシュ・電源断では消えずに残る）。次の起動で残って
// いれば前回はきれいに終わらなかった＝最後のゴーストの記憶を読まずに解き、`OnBoot` の Ref7 に載せる。

/// 起動中の印（App スコープ `areka.last.running`）。空文字・無しは `None`。読むだけで消さない。
pub fn read_session_mark(app_profile_dir: &Path) -> Option<String> {
    read_last(
        PersistScope::App,
        &app_roots(app_profile_dir),
        PersistKey::LastRunning,
    )
}

/// 前の走りが残した印を置き場へ直に書く（テストが前の状態を据える）。本番の書き手は名簿だけ。
#[cfg(any(test, feature = "test-support"))]
pub fn seed_session_mark(app_profile_dir: &Path, running: &str) -> Result<(), PersistFailure> {
    match areka_sylphya::save_scope(
        PersistScope::App,
        &app_roots(app_profile_dir),
        &fs_backend(),
        vec![(PersistKey::LastRunning, running.to_owned())],
    ) {
        PersistOutcome::Degraded(failure) => Err(failure),
        PersistOutcome::Saved | PersistOutcome::Withheld => Ok(()),
    }
}

/// きれいな終わり: 印を消す。呼び手は後始末で降ろした後。
/// 消せなければ記憶の印を読み直し、残る印が在るときだけ次の起動を予告する。
pub fn clear_session_mark(app_profile_dir: &Path) -> Result<(), PersistFailure> {
    match remove_scope_keys(
        PersistScope::App,
        &app_roots(app_profile_dir),
        &fs_backend(),
        vec![PersistKey::LastRunning],
    ) {
        PersistOutcome::Saved => {
            tracing::info!(
                event = "session_mark_cleared",
                "[boot_resolve] きれいに終わったので起動中の印を消しました"
            );
            Ok(())
        }
        PersistOutcome::Withheld => {
            tracing::info!(
                event = "session_mark_clear_withheld",
                "[boot_resolve] 読み取りだけなので、起動中の印に触れていません"
            );
            Ok(())
        }
        PersistOutcome::Degraded(failure) => {
            match read_session_mark(app_profile_dir) {
                Some(remaining) => tracing::warn!(
                    event = "session_mark_clear_degraded",
                    dir = %app_profile_dir.display(),
                    remaining = remaining.as_str(),
                    "[boot_resolve] 起動中の印を消せませんでした（きれいに終わったのに、次の起動は前回落ちたとして既定のゴーストで起き、Ref7 は{remaining}になります）"
                ),
                None => tracing::warn!(
                    event = "session_mark_clear_degraded",
                    dir = %app_profile_dir.display(),
                    remaining = "-",
                    "[boot_resolve] 起動中の印を消せませんでした（記憶に起動中の印は残っていません）"
                ),
            }
            Err(failure)
        }
    }
}

/// きれいに終わらなかったので印を残すときの記録（`session_mark_kept`）。記憶の印を読み直し、
/// 印が在るときだけ次の起動の Ref6/7 を予告する。呼び手は `session_mark::settle_session_mark`。
/// 置き場が控える範囲の中なら印を読み直さない（控えの印で次の起動を予告しない）。
pub fn keep_session_mark(app_profile_dir: &Path, reason: &'static str, first: Option<&ExitOrigin>) {
    if areka_sylphya::persist::withhold::withholds(app_profile_dir) {
        tracing::info!(
            event = "session_mark_kept",
            readonly = true,
            reason,
            first = ?first,
            "[boot_resolve] 読み取りだけなので起動中の印に触れていません（次の起動は、この走りの前の記憶のとおりに起きます）"
        );
        return;
    }
    match read_session_mark(app_profile_dir) {
        Some(remaining) => tracing::info!(
            event = "session_mark_kept",
            reason,
            first = ?first,
            remaining = remaining.as_str(),
            "[boot_resolve] きれいに終わらなかったので起動中の印を残します（次の起動は既定のゴーストで Ref6/7 付き（Ref7＝{remaining}））"
        ),
        None => tracing::info!(
            event = "session_mark_kept",
            reason,
            first = ?first,
            remaining = "-",
            "[boot_resolve] きれいに終わらなかったので起動中の印を残します（記憶に起動中の印が無いので、次の起動は前回落ちたとは扱われません）"
        ),
    }
}

/// 印の項目に載るフォルダ名（argv の決定はフォルダの末尾）。
pub fn running_folder(ghost: &GhostDecision) -> String {
    ghost.folder.clone().unwrap_or_else(|| {
        ghost
            .dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    })
}

/// 動いているゴーストの名前: 決まったゴーストの場所の descript の `name`、無ければフォルダ名。
/// 和は引かない（同じフォルダ名が別の根から見えても、動いているゴーストの名前を返す）。
pub fn running_name(ghost: &GhostDecision) -> String {
    areka_ghost::catalog::descript_name(&ghost.dir.join("ghost").join("master"))
        .unwrap_or_else(|| running_folder(ghost))
}

/// 起動成功時に書く内容。
pub struct LastUsed<'a> {
    pub ghost: &'a GhostDecision,
    pub balloon: &'a BalloonDecision,
    /// `mount().shell.dir` の末尾（`seriko.defaultsurfacedirectoryname` か `master`）
    pub shell_folder: &'a str,
}

impl LastUsed<'_> {
    /// Ghost へ `LastBalloon`（[`BalloonRoute::writes_memory`] が真のときだけ＝argv と最後の段は書かない）＋`LastShell`
    /// （常に）を投函する。App の範囲（最後のゴースト・起動中の印）は席の名簿（`seat_roster`）が書く。
    /// 投函だけで待たない（反映は `GhostRuntime::shutdown` の barrier に任せる）。
    /// `areka.last.shell` は次の起動のシェルの決定（[`decide_boot_shell`]）が読む。
    /// 記憶の先が無かった起動では、ここで今マウントした既定のシェルへ書き直る。
    pub fn record(&self, publisher: &SylphyaPublisher) {
        let balloon = if self.balloon.route.writes_memory() {
            remembered(false, "balloon", &self.balloon.dir, &self.balloon.folder)
        } else if self.balloon.route == BalloonRoute::Argv {
            remembered(true, "balloon", &self.balloon.dir, &self.balloon.folder)
        } else {
            tracing::info!(
                event = "last_used_skipped_last_resort",
                route = ?self.balloon.route,
                dir = %self.balloon.dir.display(),
                "[boot_resolve] 最後の段で決まったバルーンなので前回のバルーンの記憶は変えません"
            );
            None
        };
        let mut entries: Vec<_> = balloon
            .map(|folder| (PersistKey::LastBalloon, folder.to_owned()))
            .into_iter()
            .collect();
        entries.push((PersistKey::LastShell, self.shell_folder.to_owned()));
        publisher.persist_put(PersistScope::Ghost, entries);
        tracing::info!(
            event = "last_used_recorded",
            ghost = ?self.ghost.folder,
            balloon = balloon.unwrap_or("-"),
            shell = self.shell_folder,
            "[boot_resolve] 最後に使ったバルーンとシェルを記憶へ書くように頼みました（- は argv か最後の段で決まったので書いていない）"
        );
    }
}

/// シェルの差し替えの完了: Ghost スコープへ `LastShell` だけを投函する。
/// `LastBalloon`・App スコープには触れない。投函だけで待たない（[`LastUsed::record`] と同じ）。
pub fn record_last_shell(publisher: &SylphyaPublisher, folder: &str) {
    publisher.persist_put(
        PersistScope::Ghost,
        vec![(PersistKey::LastShell, folder.to_owned())],
    );
    tracing::info!(
        event = "last_shell_recorded",
        shell = folder,
        "[boot_resolve] 最後のシェルだけを記憶へ書くように頼みました"
    );
}

/// バルーンの差し替えの完了: Ghost スコープへ `LastBalloon` だけを投函する。
/// 3 つを書く [`LastUsed::record`] を通さないのは、入れた直後の `remember_balloon` の記憶を
/// 上書きしないため。`LastShell`・App スコープには触れない。
pub fn record_last_balloon(publisher: &SylphyaPublisher, folder: &str) {
    publisher.persist_put(
        PersistScope::Ghost,
        vec![(PersistKey::LastBalloon, folder.to_owned())],
    );
    tracing::info!(
        event = "last_balloon_recorded",
        balloon = folder,
        "[boot_resolve] 最後のバルーンだけを記憶へ書くように頼みました"
    );
}

/// argv で決まった側は `None`（書かない旨を info に残す）。それ以外はフォルダ名。
fn remembered<'a>(
    argv: bool,
    side: &str,
    dir: &Path,
    folder: &'a Option<String>,
) -> Option<&'a str> {
    if argv {
        tracing::info!(
            event = "last_used_skipped_argv",
            side,
            dir = %dir.display(),
            "[boot_resolve] argv で決まったので記憶を書き換えません"
        );
        return None;
    }
    if folder.is_none() {
        // resolve_* は argv 以外で必ず folder を持つ。来たら型の約束が崩れている。
        tracing::warn!(
            event = "last_used_folder_missing",
            side,
            dir = %dir.display(),
            "[boot_resolve] argv でないのにフォルダ名が無いので記憶を書きません"
        );
    }
    folder.as_deref()
}

#[cfg(test)]
#[path = "boot_resolve_tests.rs"]
pub(crate) mod boot_resolve_tests;

#[cfg(test)]
#[path = "boot_resolve_option_tests.rs"]
mod boot_resolve_option_tests;

#[cfg(test)]
#[path = "boot_resolve_balloon_tests.rs"]
mod boot_resolve_balloon_tests;

#[cfg(test)]
#[path = "boot_resolve_readonly_tests.rs"]
mod boot_resolve_readonly_tests;

#[cfg(test)]
#[path = "boot_resolve_last_used_tests.rs"]
mod boot_resolve_last_used_tests;
