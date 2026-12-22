//! ベースウェアの根の並び。
//!
//! 並びは呼び手（bin）が決めた順のまま持つ（上ほど先に探す）。重複を除くのは作り手。
//! 見つからない根も並びに残り、在否（`is_dir`）は呼ぶたびに見直す。
//! フォルダ名の同じ・違うと同じ根の規則を 1 つずつ持つ。
//! 並び全体の和・隠れ・引き当て・入れる根は、どれも同じ和（`union`）の上で決める。
//! ゴーストの中の `balloon\` との合わせ方（ゴーストの中が先・同じフォルダ名は根を隠す）もここ
//! （`balloons_for`）。根だけの口はゴーストの中を見ない。
//! ゴーストごとのシェルの列挙と引き当て（`shells_for`・`shell_alias_dir`）もここ。
//! エイリアスの先の起動の 1 回の検査（`vet_aliases`）・「エイリアス由来か」（`is_alias_origin`）・
//! 書く直前の「エイリアスと重なるか」（`overlaps_alias`）もここ。

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf, Prefix};

use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::default_shell_folder;

use crate::catalog::{self, BalloonEntry, BasewareRoot, GhostEntry, ShellEntry};
use crate::catalog_shells::{find_shared_shell, holds_shared_shells};

/// エイリアスの層（種類ごとに表の順）。名前はフォルダの末尾。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Aliases {
    pub ghosts: Vec<PathBuf>,
    pub balloons: Vec<PathBuf>,
    pub shells: Vec<ShellAlias>,
}

/// シェルのエイリアス 1 行。`ghost` は結び付くゴーストのフォルダ名。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellAlias {
    pub ghost: String,
    pub dir: PathBuf,
}

/// エイリアスの種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasKind {
    Ghost,
    Balloon,
    Shell,
}

/// 根の順の付いた並び（上ほど先に探す）と、その前に探すエイリアスの層。重複を除くのは作り手。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasewareRoots {
    roots: Vec<BasewareRoot>,
    aliases: Aliases,
}

impl BasewareRoots {
    /// エイリアスの無い並び。
    pub fn new(roots: Vec<BasewareRoot>) -> Self {
        Self {
            roots,
            aliases: Aliases::default(),
        }
    }

    /// エイリアスの層を付ける。
    pub fn with_aliases(self, aliases: Aliases) -> Self {
        Self { aliases, ..self }
    }

    /// エイリアスの層。
    pub fn aliases(&self) -> &Aliases {
        &self.aliases
    }

    /// 並びだけを替え、エイリアスの層を持ち越す。
    pub fn with_roots(&self, roots: Vec<BasewareRoot>) -> Self {
        Self {
            roots,
            aliases: self.aliases.clone(),
        }
    }

    /// インストールの入れ先を答える並び。エイリアスの層を落とす。
    pub fn without_aliases(&self) -> Self {
        Self::new(self.roots.clone())
    }

    /// 根 1 つの並び（テストと単一の根の呼び手のための口）。
    pub fn single(dir: PathBuf) -> Self {
        Self::new(vec![BasewareRoot::new(dir)])
    }

    /// 根の並びだけ（エイリアスは載らない）。
    pub fn roots(&self) -> &[BasewareRoot] {
        &self.roots
    }

    /// 印の付いた項目（書ける根）。無ければ None。
    pub fn user_root(&self) -> Option<&BasewareRoot> {
        self.roots
            .iter()
            .find(|r| matches!(r.mark(), catalog::RootMark::UserRoot { .. }))
    }

    /// 今見つかる（`is_dir`）根を上から。呼ぶたびに見直す。
    pub fn present(&self) -> impl Iterator<Item = &BasewareRoot> {
        self.roots.iter().filter(|r| r.dir().is_dir())
    }

    /// 見つかる根の `ghost\`（上から）。
    pub fn ghost_stores(&self) -> Vec<PathBuf> {
        self.present().map(BasewareRoot::ghost_store).collect()
    }

    /// 見つかる根の `balloon\`（上から・一時の置き場は飛ばす）。
    pub fn balloon_stores(&self) -> Vec<PathBuf> {
        self.present()
            .filter(|r| !r.is_temporary())
            .map(BasewareRoot::balloon_store)
            .collect()
    }
}

/// 根の置き場の種類（隠れと入れる根は種類ごとに別々に判断する）。`Shell` は最上位の `shell/`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreKind {
    Ghost,
    Balloon,
    Shell,
}

/// 隠れた 1 件。`hidden` は隠れたフォルダ、`by` は隠したフォルダ（どちらも絶対）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hidden {
    pub kind: StoreKind,
    pub folder: String,
    pub hidden: PathBuf,
    pub by: PathBuf,
}

/// シェルのエイリアスに隠れたゴーストの下のシェル 1 件。`ghost` はゴーストのフォルダ名。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellHidden {
    pub ghost: String,
    pub folder: String,
    pub hidden: PathBuf,
    pub by: PathBuf,
}

/// 和と隠れ（起動と並びの変更のときの記録用）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Survey {
    pub ghosts: Vec<GhostEntry>,
    pub balloons: Vec<BalloonEntry>,
    pub hidden: Vec<Hidden>,
    pub shell_hidden: Vec<ShellHidden>,
}

/// 見つかる根を上から走査して和を組み、隠れを控える。
pub fn survey(roots: &BasewareRoots) -> Survey {
    let mut hidden = Vec::new();
    let ghosts = ghost_union(roots, &mut hidden);
    let balloons = balloon_union(roots, &mut hidden);
    let shell_hidden = ghosts
        .iter()
        .filter(|g| {
            roots
                .aliases
                .shells
                .iter()
                .any(|a| same_folder_name(&a.ghost, &g.identity.folder))
        })
        .flat_map(|g| shells_for(roots, &g.dir, true).hidden)
        .collect();
    Survey {
        ghosts,
        balloons,
        hidden,
        shell_hidden,
    }
}

/// 隠れを除いたゴーストの和（フォルダ名のバイト順）。
pub fn list_ghosts(roots: &BasewareRoots) -> Vec<GhostEntry> {
    ghost_union(roots, &mut Vec::new())
}

/// 隠れを除いたバルーンの和（フォルダ名のバイト順）。
pub fn list_balloons(roots: &BasewareRoots) -> Vec<BalloonEntry> {
    balloon_union(roots, &mut Vec::new())
}

fn ghost_union(roots: &BasewareRoots, hidden: &mut Vec<Hidden>) -> Vec<GhostEntry> {
    union(
        roots,
        StoreKind::Ghost,
        alias_entries(&roots.aliases.ghosts, catalog::ghost_at),
        catalog::scan_ghosts,
        |e: &GhostEntry| (&e.identity.folder, &e.dir),
        hidden,
    )
}

fn balloon_union(roots: &BasewareRoots, hidden: &mut Vec<Hidden>) -> Vec<BalloonEntry> {
    union(
        roots,
        StoreKind::Balloon,
        alias_entries(&roots.aliases.balloons, catalog::balloon_at),
        catalog::scan_balloons,
        |e: &BalloonEntry| (&e.identity.folder, &e.dir),
        hidden,
    )
}

/// エイリアスの項目を今のフォルダから読み直す（表の順）。起動の後に使えなくなった行は飛ばす。
fn alias_entries<E>(dirs: &[PathBuf], at: fn(&Path) -> Result<E, &'static str>) -> Vec<E> {
    dirs.iter()
        .filter_map(|dir| {
            at(dir)
                .inspect_err(|reason| {
                    tracing::debug!(
                        event = "alias_entry_unreadable",
                        path = %dir.display(),
                        reason = *reason,
                        "エイリアスの先を読めないので和から飛ばす"
                    );
                })
                .ok()
        })
        .collect()
}

/// 和からフォルダ名で 1 つ（`same_folder_name`）。
pub fn find_ghost(roots: &BasewareRoots, folder: &str) -> Option<GhostEntry> {
    list_ghosts(roots)
        .into_iter()
        .find(|e| same_folder_name(&e.identity.folder, folder))
}

/// 和からフォルダ名で 1 つ（`same_folder_name`）。
pub fn find_balloon(roots: &BasewareRoots, folder: &str) -> Option<BalloonEntry> {
    list_balloons(roots)
        .into_iter()
        .find(|e| same_folder_name(&e.identity.folder, folder))
}

/// 今のゴーストの候補の一覧と、上の段が隠した項目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhostBalloons {
    /// ゴーストの中が先・エイリアスを含む和が後（それぞれフォルダ名のバイト順）。
    pub listed: Vec<BalloonEntry>,
    /// エイリアスが隠したゴーストの中の項目と、ゴーストの中が隠した和の項目（根どうしの隠れは入れない）。
    pub hidden: Vec<Hidden>,
}

/// 「エイリアス → ゴーストの中 → 置き場」の 3 段。`ghost_dir` はゴーストのフォルダ
/// （`ghost\master\descript.txt` を持つフォルダ）。
/// 記録は残さず、保存もしない（呼ぶたびに今のファイルの状態から作る）。
pub fn balloons_for(roots: &BasewareRoots, ghost_dir: &Path) -> GhostBalloons {
    let aliased: HashMap<String, PathBuf> =
        alias_entries(&roots.aliases.balloons, catalog::balloon_at)
            .into_iter()
            .map(|e| (fold_key(&e.identity.folder), e.dir))
            .collect();
    let mut hidden = Vec::new();
    let mut listed = Vec::new();
    for entry in catalog::scan_ghost_balloons(ghost_dir) {
        match aliased.get(&fold_key(&entry.identity.folder)) {
            Some(by) => hidden.push(Hidden {
                kind: StoreKind::Balloon,
                folder: entry.identity.folder,
                hidden: entry.dir,
                by: by.clone(),
            }),
            None => listed.push(entry),
        }
    }
    let inner: HashMap<String, PathBuf> = listed
        .iter()
        .map(|e| (fold_key(&e.identity.folder), e.dir.clone()))
        .collect();
    for entry in list_balloons(roots) {
        match inner.get(&fold_key(&entry.identity.folder)) {
            Some(by) => hidden.push(Hidden {
                kind: StoreKind::Balloon,
                folder: entry.identity.folder,
                hidden: entry.dir,
                by: by.clone(),
            }),
            None => listed.push(entry),
        }
    }
    GhostBalloons { listed, hidden }
}

/// あるゴーストのシェルの一覧と、エイリアスに隠れたゴーストの下のシェル。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhostShells {
    pub listed: Vec<ShellEntry>,
    pub hidden: Vec<ShellHidden>,
}

/// ゴーストのフォルダ名（`ghost_dir` の末尾）に結び付いたシェルのエイリアスが先。同じ名前の
/// `<ghost_dir>\shell\<名>` は隠れる。`include_hidden` が偽なら `menu,hidden` を除く（除いた
/// エイリアスも名前は取るので、ゴーストの下の同じ名前は出ない）。フォルダ名のバイト順。
pub fn shells_for(roots: &BasewareRoots, ghost_dir: &Path, include_hidden: bool) -> GhostShells {
    let ghost = catalog::folder_name(ghost_dir);
    let mut taken: HashMap<String, PathBuf> = HashMap::new();
    let mut listed = Vec::new();
    for alias in roots
        .aliases
        .shells
        .iter()
        .filter(|a| same_folder_name(&a.ghost, &ghost))
    {
        match catalog::shell_at(&alias.dir, include_hidden) {
            Ok(entry) => {
                taken.insert(fold_key(&entry.identity.folder), entry.dir.clone());
                listed.push(entry);
            }
            Err("hidden") => {
                taken.insert(
                    fold_key(&catalog::folder_name(&alias.dir)),
                    alias.dir.clone(),
                );
            }
            Err(reason) => tracing::debug!(
                event = "alias_entry_unreadable",
                path = %alias.dir.display(),
                reason,
                "エイリアスの先を読めないのでシェルの一覧から飛ばす"
            ),
        }
    }
    let mut hidden = Vec::new();
    for entry in catalog::scan_shells(ghost_dir, include_hidden) {
        match taken.get(&fold_key(&entry.identity.folder)) {
            Some(by) => hidden.push(ShellHidden {
                ghost: ghost.clone(),
                folder: entry.identity.folder,
                hidden: entry.dir,
                by: by.clone(),
            }),
            None => listed.push(entry),
        }
    }
    listed.sort_by(|a, b| a.identity.folder.cmp(&b.identity.folder));
    GhostShells { listed, hidden }
}

/// シェルの名前（None は既定のシェル名＝`default_shell_folder`）に当たる、このゴーストの
/// シェルのエイリアスのフォルダ。無ければ None。
pub fn shell_alias_dir(
    roots: &BasewareRoots,
    ghost_dir: &Path,
    name: Option<&str>,
) -> Option<PathBuf> {
    let name = match name {
        Some(name) => name.to_owned(),
        None => default_shell_folder(ghost_dir, DefaultEncoding::Ansi)?,
    };
    let ghost = catalog::folder_name(ghost_dir);
    roots
        .aliases
        .shells
        .iter()
        .find(|a| {
            same_folder_name(&a.ghost, &ghost)
                && same_folder_name(&catalog::folder_name(&a.dir), &name)
        })
        .map(|a| a.dir.clone())
}

/// 使えないエイリアス 1 行（記録用）。`ghost` はシェルのときの結び付くゴーストのフォルダ名。
/// `reason` は `missing`・`no_descript`・`not_balloon`・`inside_root`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AliasUnusable {
    pub kind: AliasKind,
    pub name: String,
    pub ghost: Option<String>,
    pub dir: PathBuf,
    pub reason: &'static str,
}

/// エイリアスの先を起動の 1 回だけ調べ、使える行だけを表の順のまま残す。
/// 置き場の項目（ゴースト・バルーンのフォルダ。一時の置き場でない根では最上位の `shell/` とその直下も）と実体が同じ・その下・その上の行は `inside_root`。
/// 残す行は親までを実体のパスにし、末尾のフォルダは表に書いた名前のまま（名前は末尾から作るので、
/// 末尾がジャンクションでも名前は変わらない）。
pub fn vet_aliases(roots: &BasewareRoots, aliases: Aliases) -> (Aliases, Vec<AliasUnusable>) {
    let items: Vec<PathBuf> = roots
        .present()
        .flat_map(|r| [r.ghost_store(), r.balloon_store()])
        .flat_map(|store| catalog::subdirs(&store))
        .map(|(_, dir)| dir)
        .chain(
            roots
                .present()
                .filter(|r| !r.is_temporary())
                .map(BasewareRoot::shell_store)
                .flat_map(|store| {
                    let shells = catalog::subdirs(&store).into_iter().map(|(_, dir)| dir);
                    std::iter::once(store).chain(shells)
                }),
        )
        .filter_map(|dir| real_dir(&dir))
        .collect();
    let mut dropped = Vec::new();
    let mut vet = |kind, ghost: Option<&str>, dir: &Path, check: Result<(), &'static str>| {
        let reason = match check.map(|()| real_dir(dir)) {
            Err(reason) => reason,
            Ok(None) => "missing",
            Ok(Some(real))
                if !items
                    .iter()
                    .any(|i| real.starts_with(i) || i.starts_with(&real)) =>
            {
                return Some(written_leaf_under_real_parent(dir).unwrap_or(real));
            }
            Ok(Some(_)) => "inside_root",
        };
        dropped.push(AliasUnusable {
            kind,
            name: catalog::folder_name(dir),
            ghost: ghost.map(str::to_owned),
            dir: dir.to_path_buf(),
            reason,
        });
        None
    };
    let ghosts = aliases
        .ghosts
        .iter()
        .filter_map(|d| vet(AliasKind::Ghost, None, d, catalog::ghost_at(d).map(drop)))
        .collect();
    let balloons = aliases
        .balloons
        .iter()
        .filter_map(|d| {
            vet(
                AliasKind::Balloon,
                None,
                d,
                catalog::balloon_at(d).map(drop),
            )
        })
        .collect();
    let shells = aliases
        .shells
        .into_iter()
        .filter_map(|a| {
            let check = catalog::shell_at(&a.dir, true).map(drop);
            let dir = vet(AliasKind::Shell, Some(&a.ghost), &a.dir, check)?;
            Some(ShellAlias {
                ghost: a.ghost,
                dir,
            })
        })
        .collect();
    (
        Aliases {
            ghosts,
            balloons,
            shells,
        },
        dropped,
    )
}

/// 親の実体のパスに表に書いた末尾のフォルダを継いだパス。親や末尾が無ければ None。
fn written_leaf_under_real_parent(dir: &Path) -> Option<PathBuf> {
    Some(real_dir(dir.parent()?)?.join(dir.file_name()?))
}

/// 実体のパス（ジャンクションをたどった先）。引けなければ None。
fn real_dir(dir: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(dir).ok().map(strip_verbatim)
}

/// `canonicalize` の付ける長いパスの頭（`\\?\C:\`・`\\?\UNC\`）を外す。ほかの形はそのまま。
fn strip_verbatim(path: PathBuf) -> PathBuf {
    let mut parts = path.components();
    let head = match parts.next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::VerbatimDisk(drive) => PathBuf::from(format!("{}:", drive as char)),
            Prefix::VerbatimUNC(server, share) => {
                let mut head = std::ffi::OsString::from(r"\\");
                head.push(server);
                head.push(r"\");
                head.push(share);
                PathBuf::from(head)
            }
            _ => return path,
        },
        _ => return path,
    };
    head.join(parts.as_path())
}

/// エイリアス由来か: エイリアスのフォルダそのもの、またはエイリアスのゴーストのフォルダの下。
/// 綴りの比べ（`same_root` と同じ鍵・実体は見ない）。
pub fn is_alias_origin(roots: &BasewareRoots, dir: &Path) -> bool {
    if dir.as_os_str().is_empty() {
        return false;
    }
    let key = root_key(dir);
    let a = &roots.aliases;
    a.ghosts.iter().any(|g| {
        let g = root_key(g);
        key.strip_prefix(&g)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
    }) || a
        .balloons
        .iter()
        .chain(a.shells.iter().map(|s| &s.dir))
        .any(|d| root_key(d) == key)
}

/// `dir` が、どれかのエイリアスのフォルダと同じ・その下・その上か（実体のパスの比べ）。
/// まだ無いフォルダは、在る所までの実体のパスに残りの名前を継いで比べる。
pub fn overlaps_alias(roots: &BasewareRoots, dir: &Path) -> bool {
    let dir = real_key(dir);
    let a = &roots.aliases;
    a.ghosts
        .iter()
        .chain(&a.balloons)
        .chain(a.shells.iter().map(|s| &s.dir))
        .map(|alias| real_key(alias))
        .any(|alias| dir.starts_with(&alias) || alias.starts_with(&dir))
}

/// 実体のパスを比べる鍵。まだ無い分の名前は実体の綴りが無いので、大文字と小文字を `root_key` でそろえる。
fn real_key(dir: &Path) -> PathBuf {
    let abs = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let real = abs
        .ancestors()
        .find_map(|head| Some(real_dir(head)?.join(abs.strip_prefix(head).ok()?)));
    PathBuf::from(root_key(&real.unwrap_or(abs)))
}

/// 入れる根。見えているものがあればその根、無ければ見つかるいちばん上の根。
/// `head_skipped` は先頭の根が見つからず飛ばしたときのその根（記録用）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallRoot {
    pub root: PathBuf,
    pub head_skipped: Option<PathBuf>,
}

/// 入れる根を決める。見つかる根が 1 つも無ければ `None`。
/// 一時の置き場と、シェルではゴーストのフォルダそのものの根は入れ先にしない。先に並びから除いてから探すので、一時の置き場が
/// 同じフォルダ名を隠していても、その奥で見えている根を答える。
/// エイリアスの層を落とした並びで引くので、エイリアスに隠れた置き場の根を答える。
pub fn install_root(roots: &BasewareRoots, kind: StoreKind, folder: &str) -> Option<InstallRoot> {
    let roots = &BasewareRoots::new(
        roots
            .roots()
            .iter()
            .filter(|r| match kind {
                StoreKind::Shell => holds_shared_shells(r),
                StoreKind::Ghost | StoreKind::Balloon => !r.is_temporary(),
            })
            .cloned()
            .collect(),
    );
    let visible = match kind {
        StoreKind::Ghost => find_ghost(roots, folder).map(|e| e.root),
        StoreKind::Balloon => find_balloon(roots, folder).map(|e| e.root),
        StoreKind::Shell => find_shared_shell(roots, folder).map(|s| s.root),
    };
    if let Some(root) = visible {
        return Some(InstallRoot {
            root,
            head_skipped: None,
        });
    }
    let top = roots.present().next()?.dir().to_path_buf();
    let head_skipped = roots
        .roots()
        .first()
        .filter(|head| !head.dir().is_dir())
        .map(|head| head.dir().to_path_buf());
    Some(InstallRoot {
        root: top,
        head_skipped,
    })
}

/// エイリアスの項目（表の順）を先に、続けて見つかる根を上から 1 根ずつ走査して足す。
/// 同じフォルダ名がすでにあれば隠れとして控える。最後にフォルダ名のバイト順に並べ直す。
fn union<E>(
    roots: &BasewareRoots,
    kind: StoreKind,
    aliases: Vec<E>,
    scan: fn(&BasewareRoot) -> Vec<E>,
    key: impl Fn(&E) -> (&String, &PathBuf),
    hidden: &mut Vec<Hidden>,
) -> Vec<E> {
    let mut seen: HashMap<String, PathBuf> = HashMap::new();
    let mut out = Vec::new();
    for entry in aliases.into_iter().chain(roots.present().flat_map(scan)) {
        let (folder, dir) = key(&entry);
        match seen.get(&fold_key(folder)) {
            Some(by) => hidden.push(Hidden {
                kind,
                folder: folder.clone(),
                hidden: dir.clone(),
                by: by.clone(),
            }),
            None => {
                seen.insert(fold_key(folder), dir.clone());
                out.push(entry);
            }
        }
    }
    out.sort_by(|a, b| key(a).0.cmp(key(b).0));
    out
}

/// フォルダ名の同じ・違う。
pub fn same_folder_name(a: &str, b: &str) -> bool {
    fold_key(a) == fold_key(b)
}

/// 比べるための鍵: 1 字ずつ Unicode の単純大文字へ（1 字 → 1 字のときだけ写す）。
///
/// ponytail: Rust の Unicode の版が NTFS の大文字表（ボリュームを作った時点の表）と違う字では
/// OS と判断が分かれうる。食い違いが出たら OS の比較（`CompareStringOrdinal`）へ替える。
pub fn fold_key(name: &str) -> String {
    name.chars()
        .map(|c| {
            let mut up = c.to_uppercase();
            match (up.next(), up.next()) {
                (Some(u), None) => u,
                _ => c,
            }
        })
        .collect()
}

/// 同じ根か: 両方を絶対化し、末尾の区切りを落とした綴りを `fold_key` で比べる（実体は見ない）。
pub fn same_root(a: &Path, b: &Path) -> bool {
    root_key(a) == root_key(b)
}

fn root_key(p: &Path) -> String {
    // 絶対化に失敗する（空のパス等）ときはそのままの綴りで比べる。
    let abs = std::path::absolute(p).unwrap_or_else(|e| {
        tracing::warn!(
            event = "root_absolute_failed",
            path = %p.display(),
            error = %e,
            "根を絶対化できないのでそのままの綴りで比べる"
        );
        p.to_path_buf()
    });
    let s = abs.to_string_lossy();
    let trimmed = s.trim_end_matches(['\\', '/']);
    fold_key(trimmed)
}

#[cfg(test)]
#[path = "catalog_roots_ghost_balloon_tests.rs"]
mod ghost_balloon_tests;
#[cfg(test)]
#[path = "catalog_roots_temporary_tests.rs"]
mod temporary_tests;
#[cfg(test)]
#[path = "catalog_roots_tests.rs"]
mod tests;
