//! マニフェストとエントリ列と要求から配置計画を組む。
//!
//! 1 本の `.nar` は 1 つ以上の**配置**（[`Placement`]）になる。配置 1 つが
//! 「インストール済みフォルダ 1 つ」で、どのエントリをどの相対パスへ置くか・
//! 既存の宛先をどう扱うかまで決まっている。ここから先は
//! 判断をせず、この計画のとおりに組み上げて入れ替えるだけになる。
//!
//! # 宛先は継ぎ足しでしか組まない
//!
//! 宛先は必ず `root.join("ghost"|"balloon"|"shell").join(<1 階層の名前>)`、またはそのゴーストの
//! 宛先の下の `shell\<1 階層の名前>`・`balloon\<1 階層の名前>`（同梱）の形で組む。
//! フリーシェルの同梱は `root` の下の `balloon\<1 階層の名前>` に組む。
//! 継ぎ足す名前は 3 つの出どころしかなく、いずれも**先に検証されている**:
//!
//! - アーカイブ内の相対パス → [`crate::names::validate_entry_names`] が
//!   絶対・`..`・`\`・NUL・Windows で作れない名前を全て撥ねている。
//! - `install.txt` の `directory`／`*.directory` → [`crate::manifest`] が
//!   [`crate::names::is_valid_one_level_name`] で検証している。
//! - 呼び出し側が渡す宛先ゴーストの名前 → **本モジュールが**同じ規則で検証する
//!   （[`existing_target_ghost`]）。`..` は `<根>/ghost/..` として実在してしまうので、
//!   実在の検査だけでは根の外が宛先になる。
//!
//! 「外へ出ない」は 1 本の道筋を見ても証明にならないので、兄弟テストが全ての
//! 固定入力の全ての宛先・ファイル・フォルダを歩いて数える。
//!
//! # ここで触るファイルシステムは 1 つだけ
//!
//! 宛先ゴーストが実在するかの**読み取り**だけを行う。
//! 書き込みは 1 バイトもしない。兄弟テストが、全ての固定入力を通した前後で根の
//! 木が 1 つも変わらないことを突き合わせる。

use crate::error::{ElementKind, RefuseReason};
use crate::install::{InstallRequest, SkippedCompanion};
use crate::manifest::{Companion, ExistingPolicy, INSTALL_TXT, InstallKind, InstallManifest};
use crate::names::{EntryName, fold, is_valid_one_level_name};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// 計画の答え: 置く配置・飛ばした同梱・書庫の `balloon/<dir>/` を本体から除いた同梱の名前。
pub(crate) type Planned = (Vec<Placement>, Vec<SkippedCompanion>, Vec<String>);

/// 根の直下のゴースト格納先（ukadoc「全体の構成」）。
const GHOST_STORE: &str = "ghost";

/// 根の直下のバルーン格納先（ukadoc「全体の構成」）。
const BALLOON_STORE: &str = "balloon";

/// ゴーストの下と根の直下のシェル格納先。
const SHELL_STORE: &str = "shell";

/// インストール済みフォルダ 1 つぶんの計画。
pub(crate) struct Placement {
    pub kind: ElementKind,
    /// ghost／shell／supplement／balloon 本体は `manifest.name`・同梱バルーンは `directory`。
    pub name: String,
    /// 宛先の根。計画を組むとき呼び手に 1 回だけ尋ねた答え。同梱は本体の根の写し。
    pub root: PathBuf,
    /// 置き先の絶対パス。
    pub destination: PathBuf,
    pub target_ghost: Option<String>,
    pub existing: ExistingPolicy,
    /// 最上位の `install.txt` を置かない（`supplement` だけ真）。
    ///
    /// [`files`](Placement::files) からは既に除いてあるので、組み上げ側が改めて
    /// 判断する必要はない。決めたのが計画の側であることを結果に残すための欄。
    ///
    /// 読むのは兄弟テストだけ（4 種の別ごとに値を測る）。本番の経路に読み手が要ると
    /// 「除く判断」が 2 か所に散るので、意図して持たせたまま読ませない。
    #[allow(dead_code)]
    pub skip_top_level_install_txt: bool,
    /// (エントリ番号, 宛先からの相対パス `/` 区切り)。アーカイブの順。
    pub files: Vec<(usize, String)>,
    /// 作るフォルダの相対パス。名前順で、親は必ず子より前に並ぶ（親は子の接頭辞
    /// なので名前順がそのまま作れる順になる）。ファイルの親も全段そろう。
    pub dirs: Vec<String>,
    /// 本体の下敷きから外す相対のフォルダ（`\` 区切り・例 `balloon\kaku`）。
    /// 宛先の下に入れ子で置く同梱の場所で、本体の確定がそこへ古い木を持ち込まない。
    pub carve_out: Vec<String>,
    /// 宛先が、先に確定する本体の宛先の下に在る（入れ子の同梱）。確定は「無い所へ置く」1 手。
    pub within_body: bool,
}

/// マニフェストとエントリ列と要求から配置計画を組む。
///
/// 返すのは「置く配置」と「飛ばした同梱」の 2 つの列。置く配置の先頭は必ず本体の
/// 配置で、その後ろに同梱バルーンが探索の順（無印 → `balloon0` → `balloon1` …）で
/// 並ぶ。取り出し元の配下にエントリが 1 件も無い同梱は置く配置に入れず、飛ばした同梱の
/// 列へ探索の順で積む。2 つの列を足すと、本体 1 つと同梱の全部になる。
/// 組み上げも確定もこの順で行い、巻き戻しは逆順になる。
///
/// 3 つ目の列は、書庫の `balloon/<directory>/` の項目（取り出し元の外）を本体から除いた
/// 同梱の名前（記録は公開面が出す）。
///
/// # Errors
///
/// 宛先ゴーストが渡されない・1 階層の名前でない・根に実在しないとき
/// [`RefuseReason::TargetGhostMissing`]。同梱のせいで断ることは無い。
pub(crate) fn build_plan(
    manifest: &InstallManifest,
    names: &[EntryName],
    request: &InstallRequest<'_>,
) -> Result<Planned, RefuseReason> {
    // 大小の畳みはエントリごと・取り出し元ごとに 1 回だけ（内側の突き合わせで繰り返さない）。
    let folded: Vec<Vec<String>> = names
        .iter()
        .map(|entry| entry.components.iter().map(|c| fold(c)).collect())
        .collect();
    let sources: Vec<Vec<String>> = manifest
        .companions
        .iter()
        .map(|companion| companion.source_directory.split('/').map(fold).collect())
        .collect();
    let mut body = body_placement(manifest, names, &folded, &sources, request)?;
    // 同梱の入るフォルダ: ゴーストの書庫は本体の宛先、シェルの書庫は確かめた宛先のゴースト、
    // どのゴーストにも属さないフリーシェルの書庫は本体の根。
    let holder = match (manifest.kind, &body.target_ghost) {
        (InstallKind::FreeShell { .. }, _) => body.root.clone(),
        (_, Some(target)) => body.root.join(GHOST_STORE).join(target),
        (_, None) => body.destination.clone(),
    };
    // ゴーストの書庫の同梱は本体の宛先の下に入れ子で置く（シェルの宛先の下ではない）。
    let nested = manifest.kind == InstallKind::Ghost;
    let mut companions = Vec::with_capacity(manifest.companions.len());
    let mut skipped = Vec::new();
    let mut overridden = Vec::new();
    // 本体のファイルとフォルダも 1 回だけ畳み、同梱ごとの除外は畳んだ段の前方一致で測る。
    let segments = |relative: &str| -> Vec<String> { relative.split('/').map(fold).collect() };
    let mut body_files: Vec<_> = std::mem::take(&mut body.files)
        .into_iter()
        .map(|file| {
            let key = segments(&file.1);
            (file, key)
        })
        .collect();
    let mut body_dirs: Vec<_> = std::mem::take(&mut body.dirs)
        .into_iter()
        .map(|dir| {
            let key = segments(&dir);
            (dir, key)
        })
        .collect();
    for (companion, source) in manifest.companions.iter().zip(&sources) {
        let Some(mut placement) =
            companion_placement(companion, source, names, &folded, &body, &holder)
        else {
            skipped.push(skipped_companion(companion));
            continue;
        };
        if nested {
            // 名指しされた同梱が書庫の同じ名前のフォルダより先（同じ宛先を取り合わない）。
            // ここで除くのは取り出し元の外の項目だけ（取り出し元の中は本体が既に除いている）。
            // `balloon/<directory>` そのもの、またはその配下（大小は [`fold`] で無視）。
            let home = [fold(BALLOON_STORE), fold(&companion.directory)];
            let files_before = body_files.len();
            let dirs_before = body_dirs.len();
            body_files.retain(|(_, key)| !key.starts_with(&home));
            body_dirs.retain(|(_, key)| !key.starts_with(&home));
            if body_files.len() != files_before || body_dirs.len() != dirs_before {
                overridden.push(companion.directory.clone());
            }
            body.carve_out
                .push(format!("{BALLOON_STORE}\\{}", companion.directory));
            placement.within_body = true;
        }
        companions.push(placement);
    }
    body.files = body_files.into_iter().map(|(file, _)| file).collect();
    body.dirs = body_dirs.into_iter().map(|(dir, _)| dir).collect();
    let mut placements = Vec::with_capacity(1 + companions.len());
    placements.push(body);
    placements.extend(companions);
    Ok((placements, skipped, overridden))
}

/// 飛ばした同梱 1 件の値を組む。`*.source.directory` が書かれていれば
/// その鍵と書かれていた値、無ければ `*.directory` の鍵と置き場の名前。
fn skipped_companion(companion: &Companion) -> SkippedCompanion {
    let (key, source) = match &companion.source_written {
        Some(written) => (
            format!("{}.source.directory", companion.key),
            written.clone(),
        ),
        None => (
            format!("{}.directory", companion.key),
            companion.directory.clone(),
        ),
    };
    SkippedCompanion {
        directory: companion.directory.clone(),
        key,
        source,
    }
}

/// 本体（ゴースト／バルーン／シェル／サプリメント）の配置を組む。
fn body_placement(
    manifest: &InstallManifest,
    names: &[EntryName],
    folded: &[Vec<String>],
    sources: &[Vec<String>],
    request: &InstallRequest<'_>,
) -> Result<Placement, RefuseReason> {
    // 宛先の根は配置ごとに 1 回だけ尋ねる。
    let (kind, root, destination, target_ghost) = match manifest.kind {
        InstallKind::Ghost => {
            let root = request.roots.ghost_root(&manifest.directory);
            let destination = root.join(GHOST_STORE).join(&manifest.directory);
            (ElementKind::Ghost, root, destination, None)
        }
        InstallKind::Balloon => {
            let root = request.roots.balloon_root(&manifest.directory);
            let destination = root.join(BALLOON_STORE).join(&manifest.directory);
            (ElementKind::Balloon, root, destination, None)
        }
        InstallKind::Shell => {
            let (target, root) = existing_target_ghost(request)?;
            let destination = root
                .join(GHOST_STORE)
                .join(&target)
                .join(SHELL_STORE)
                .join(&manifest.directory);
            (ElementKind::Shell, root, destination, Some(target))
        }
        InstallKind::FreeShell { .. } => {
            let root = request.roots.shell_root(&manifest.directory);
            let destination = root.join(SHELL_STORE).join(&manifest.directory);
            (ElementKind::Shell, root, destination, None)
        }
        // サプリメントの宛先はゴースト本体そのもの。`directory` は使わない。
        InstallKind::Supplement => {
            let (target, root) = existing_target_ghost(request)?;
            let destination = root.join(GHOST_STORE).join(&target);
            (ElementKind::Supplement, root, destination, Some(target))
        }
    };

    // 同梱バルーンの取り出し元は本体の側に複製しない。フォルダの
    // エントリそのものも除く——残すと中身の無い抜け殻が本体側に生える。
    // 取り出し元へ降りる途中のフォルダのエントリも同じ理由で除く。
    // その配下に本体のものが在れば、親として同じフォルダが作られる。
    // ゴーストだけでなくシェルとフリーシェルにも同じ規則を当てる。同梱を持てるのはこの 3 種で、
    // どれも「取り出し元は本体の置き場ではない」ことに違いが無い。
    let skip_install_txt = manifest.kind == InstallKind::Supplement;
    let accept = |entry: &EntryName, components: &[String]| {
        !sources.iter().any(|source| {
            in_folder(components, source) || leads_to_folder(entry.is_dir, components, source)
        }) && !(skip_install_txt && is_top_level_install_txt(entry))
    };

    let (files, dirs) = collect_tree(names, folded, accept, 0);
    Ok(Placement {
        kind,
        name: manifest.name.clone(),
        root,
        destination,
        target_ghost,
        existing: manifest.existing.clone(),
        skip_top_level_install_txt: skip_install_txt,
        files,
        dirs,
        carve_out: Vec::new(),
        within_body: false,
    })
}

/// 同梱バルーン 1 件の配置を組む。取り出し元が書庫に無ければ `None`。
///
/// 宛先は `holder`（同梱の入るゴースト、フリーシェルなら本体の根）の下の `balloon\<directory>`、根は本体の根。
/// バルーンの根は尋ねない——根の置き場の同じフォルダ名に触れない。
/// 入れ子にするか（`within_body`）は呼び手が決める。
///
/// 取り出し元の全ての段を剥がしてバルーン格納先へ写す。宛先のパスには
/// 取り出し元の値を継ぎ足さない——置く相対パスは検証済みのエントリ名の尾だけになる。
/// 中の `install.txt` は解釈せず、普通のファイルとして置く（正典 `manual_install`
/// 「同梱される側には install.txt 不要。あっても無視される」）。
fn companion_placement(
    companion: &Companion,
    source: &[String],
    names: &[EntryName],
    folded: &[Vec<String>],
    body: &Placement,
    holder: &Path,
) -> Option<Placement> {
    // `in_folder` が通したエントリは取り出し元の段数以上を持つので、剥がしは範囲を外れない。
    let (files, dirs) = collect_tree(
        names,
        folded,
        |_, components| in_folder(components, source),
        source.len(),
    );
    // フォルダのエントリだけがあって配下が空の書庫も「取り出せない」に含める。
    // 空のバルーンを作っても利用者には何も届かないので、置かずに飛ばす。根も尋ねない。
    if files.is_empty() && dirs.is_empty() {
        return None;
    }
    Some(Placement {
        kind: ElementKind::Balloon,
        name: companion.directory.clone(),
        destination: holder.join(BALLOON_STORE).join(&companion.directory),
        root: body.root.clone(),
        target_ghost: None,
        existing: companion.existing.clone(),
        skip_top_level_install_txt: false,
        files,
        dirs,
        carve_out: Vec::new(),
        within_body: false,
    })
}

/// 呼び出し側が渡した宛先ゴーストの名前を検証し、その根を尋ね、答えの根に実在することを
/// 確かめる。返すのは名前と答えの根。
///
/// 渡されない・1 階層の名前でない・実在しないの 3 つを同じ理由で返す。利用者から
/// 見ればどれも「その名前のゴーストが入っていない」で、`ghost-install` が採る手も
/// 同じ（宛先を選び直す）。名前の形を**実在の検査より先に**見るのは、`..` のような
/// 名前が `<根>/ghost/..` として実在してしまい、宛先が根の外へ出るため。
fn existing_target_ghost(request: &InstallRequest<'_>) -> Result<(String, PathBuf), RefuseReason> {
    let missing = |target: Option<&str>| RefuseReason::TargetGhostMissing {
        target: target.map(str::to_owned),
    };
    let target = request.target_ghost.ok_or_else(|| missing(None))?;
    if !is_valid_one_level_name(target) {
        return Err(missing(Some(target)));
    }
    let root = request.roots.ghost_root(target);
    if !root.join(GHOST_STORE).join(target).is_dir() {
        return Err(missing(Some(target)));
    }
    Ok((target.to_owned(), root))
}

/// エントリが `folder`（`/` 区切りの取り出し元）そのもの、またはその配下か。
///
/// 本体から除く側と同梱バルーンへ取り込む側が**同じ一言**を
/// 使う。二重に書くと、片方だけを直したときに同じエントリが両方へ入る（複製が残る）か
/// どちらにも入らない（消える）。取り出し元のフォルダのエントリそのものは、剥がすと
/// 何も残らないので [`collect_tree`] が落とす。
///
/// `folder` の全ての段を、エントリの先頭の段と比べる。綴りの前方一致では測らない
/// （`extra/bal10/x` は `extra/bal1` の配下ではない）。1 段の `folder` では先頭の
/// 1 段だけを比べることになる。どちらも [`fold`] で畳んだ段を受け取る。
fn in_folder(components: &[String], folder: &[String]) -> bool {
    components.len() >= folder.len() && leading_segments_match(components, folder)
}

/// エントリが、`folder` へ降りる途中のフォルダのエントリか（取り出し元が `extra/bal1`
/// のときの `extra/`）。
///
/// 本体の側はこれをエントリとしては置かない。途中のフォルダの配下に本体のものが
/// 在れば、[`collect_tree`] が親として同じフォルダを作る。無ければ作られない。
/// 書庫がフォルダのエントリを持つかどうかで結果が変わらない。
fn leads_to_folder(is_dir: bool, components: &[String], folder: &[String]) -> bool {
    is_dir && components.len() < folder.len() && leading_segments_match(components, folder)
}

/// エントリと `folder` の段を先頭から突き合わせ、短いほうが尽きるまで全て合うか。
///
/// 突き合わせは大小を無視する（両方とも [`fold`] で畳んだ段＝[`crate::names::same_name`] と同じ規則）。
/// `install.txt` に書かれた綴りと書庫の中の綴りが大小だけ違う配布物は普通にあり、
/// Windows では同じフォルダを指す。
fn leading_segments_match(components: &[String], folder: &[String]) -> bool {
    components.iter().zip(folder).all(|(a, b)| a == b)
}

/// 最上位の `install.txt`（マニフェストそのもの）か。
///
/// 下の階層の `install.txt` は普通のファイル。除くのは最上位の 1 件だけ。
/// [`EntryName::path`] は区切りを正規化してあるので、**丸ごと `install.txt` に等しい**
/// という一言が「最上位にある」と「名前が `install.txt` である」の両方を言っている
/// （`sub/install.txt` は等しくならない）。階層の数を別に数えても同じ判定にしか
/// ならないので、二重には書かない。
///
/// フォルダのエントリかどうかも見ない。ここへ来るのはマニフェストを読み終えた後で、
/// そのとき最上位に `install.txt` という**ファイル**が在ることが確定している。
/// [`crate::names::validate_entry_names`] は `a` と `a/` を衝突として撥ねるので、
/// 同じ名前のフォルダのエントリは同じ書庫に居られない。見ても決して効かない腕になる。
fn is_top_level_install_txt(entry: &EntryName) -> bool {
    entry.path.eq_ignore_ascii_case(INSTALL_TXT)
}

/// `accept` が通したエントリを、先頭 `strip` 要素を剥がした相対パスの木に写す。
///
/// フォルダの一覧には⑴フォルダのエントリそのものと⑵全てのファイルの親を全段入れる。
/// これで「フォルダのエントリを空フォルダとして作る」と「フォルダのエントリが無い
/// 書庫でもファイルの親を作る」が、組み上げ側から見て 1 つの手順になる。
///
/// `folded` は `names` と同じ順の、[`fold`] で畳んだ段（`accept` に添えて渡す）。
fn collect_tree(
    names: &[EntryName],
    folded: &[Vec<String>],
    accept: impl Fn(&EntryName, &[String]) -> bool,
    strip: usize,
) -> (Vec<(usize, String)>, Vec<String>) {
    let mut files = Vec::new();
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    for (entry, _) in names
        .iter()
        .zip(folded)
        .filter(|(entry, components)| accept(entry, components))
    {
        let tail = &entry.components[strip..];
        // 取り出し元のフォルダのエントリそのもの。剥がすと何も残らない。
        let Some((_, parents)) = tail.split_last() else {
            continue;
        };
        let depth = if entry.is_dir {
            tail.len()
        } else {
            parents.len()
        };
        for ancestor in 1..=depth {
            dirs.insert(tail[..ancestor].join("/"));
        }
        if !entry.is_dir {
            files.push((entry.index, tail.join("/")));
        }
    }
    (files, dirs.into_iter().collect())
}

#[cfg(test)]
#[path = "plan_tests.rs"]
pub(crate) mod tests;
