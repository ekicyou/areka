//! ベースウェアの根の目録。
//!
//! 根の直下 `ghost/`・`balloon/`・`shell/` と、ゴーストの `shell/`・`balloon/` を**直下 1 段だけ**走査し、
//! ゴースト・シェル・バルーンを素性（6 項目）付きで返す。同梱バルーン名
//! （`install.txt` の同梱の最初の 1 個＝無印 → `balloon0` の `*.directory`）・ゴーストの descript の
//! 標準のバルーンの指定（`default.balloon.path`・`balloon`）・「そのフォルダはゴーストか」の判定・
//! サムネイルのファイルの探し方も持つ。
//!
//! - descript は `charset::decode`（既定 `Ansi`）＋`kv::parse_kv_lowercased` で読み、鍵は ASCII
//!   小文字化して引く（空の値は無い・大小の違う同じ鍵は後の行が勝つ）。`menu`／`type` の
//!   値は trim＋ASCII 小文字化して比べ、素性の値は無加工。
//! - 1 体のゴーストの解決（`package::resolve_with_shell`）とは別の読み手で、それを呼ばない。
//! - 記憶・解決順・既定の定数は知らない（`areka-sylphya`・`areka-nar` に依存しない）。
//! - 失敗は縮退（`warn!`＋除外）で、列挙は `Result` を返さない。格納フォルダが無いのは 0 件。
//! - 並びはフォルダ名のバイト順（`String::cmp`）。`recommended.*` は使わない。
//! - 1 根の走査（`scan_ghosts`・`scan_balloons`）とゴーストの中の走査（`scan_ghost_balloons`）は
//!   crate の中だけ。外から一覧と引き当てを得る口は和の部品（`catalog_roots`）だけ。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use areka_parsers::charset::{DefaultEncoding, decode};
use areka_parsers::kv::{parse_kv, parse_kv_lowercased};
use areka_parsers::package::readme_candidates;

/// descript のファイル名（ゴーストは `ghost/master/` の下・シェルとバルーンは最上位）。
const DESCRIPT_FILE: &str = "descript.txt";
/// サムネイルの拡張子（先に在るものほど優先する）。
const THUMBNAIL_EXTENSIONS: [&str; 8] = ["png", "pnr", "jpg", "jpeg", "webp", "apng", "bmp", "gif"];

/// 並びの項目の印。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RootMark {
    #[default]
    Plain,
    /// 書ける根（`from_env`＝`AREKA_USER_ROOT` で決まった）。付けるのは `resolve_roots_from` だけ。
    UserRoot { from_env: bool },
    /// この起動のあいだだけの、ゴーストだけの置き場（`--ghost` の絶対パスの親）。
    Temporary,
}

/// ベースウェアの根（直下に ghost/ と balloon/ と shell/）。値型・パスの解釈と印だけを持つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasewareRoot {
    dir: PathBuf,
    mark: RootMark,
}

impl BasewareRoot {
    /// 実在検査はしない（見つかるかは `BasewareRoots::present` が呼ぶたびに見る）。印は `Plain`。
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            mark: RootMark::Plain,
        }
    }

    /// 書ける根の印を付けた項目。
    pub fn user_root(dir: PathBuf, from_env: bool) -> Self {
        Self {
            dir,
            mark: RootMark::UserRoot { from_env },
        }
    }

    /// 一時の置き場。`dir` はゴーストのフォルダを並べたフォルダそのもの。
    pub fn temporary(dir: PathBuf) -> Self {
        Self {
            dir,
            mark: RootMark::Temporary,
        }
    }

    pub fn mark(&self) -> RootMark {
        self.mark
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// `<根>/ghost`。一時の置き場はフォルダそのもの。
    pub fn ghost_store(&self) -> PathBuf {
        match self.mark {
            RootMark::Temporary => self.dir.clone(),
            _ => self.dir.join("ghost"),
        }
    }

    /// 一時の置き場か（バルーンを探さず、入れ先にもしない）。
    pub fn is_temporary(&self) -> bool {
        self.mark == RootMark::Temporary
    }

    /// `<根>/balloon`
    pub fn balloon_store(&self) -> PathBuf {
        self.dir.join("balloon")
    }

    /// `<根>/shell`（最上位のシェルの置き場）
    pub fn shell_store(&self) -> PathBuf {
        self.dir.join("shell")
    }

    /// `<根>/ghost/<folder>`
    pub fn ghost_dir(&self, folder: &str) -> PathBuf {
        self.ghost_store().join(folder)
    }

    /// `<根>/balloon/<folder>`
    pub fn balloon_dir(&self, folder: &str) -> PathBuf {
        self.balloon_store().join(folder)
    }
}

/// 素性（6 項目）。「無し」は None。6 項目以外は足さない。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Identity {
    /// フォルダ名（UTF-8。非 UTF-8 名は `warn!` で除外）。
    pub folder: String,
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#name_2c_30b4_30fc_30b9_30c8_540d:1
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_balloon.html#name_2c_30d0_30eb_30fc_30f3_540d:1
    pub name: Option<String>,
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#craftman_2c_4f5c_8005_540d:1
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#craftman_2c_4f5c_8005_540d:1
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_balloon.html#craftman_2c_4f5c_8005_540d:1
    pub craftman: Option<String>,
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#craftmanw_2c_4f5c_8005_540d:1
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#craftmanw_2c_4f5c_8005_540d:1
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_balloon.html#craftmanw_2c_4f5c_8005_540d:1
    pub craftmanw: Option<String>,
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#id_2cID_540d:1
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#id_2cID_540d:1
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_balloon.html#id_2cID_540d:1
    pub id: Option<String>,
    /// フォルダ最上位に在る説明書のパス（descript の `readme`、無ければ既定の名前の順）。
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#readme_2c_30d5_30a1_30a4_30eb_540d:1
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_balloon.html#readme_2c_30d5_30a1_30a4_30eb_540d:1
    pub readme: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhostEntry {
    pub dir: PathBuf,
    /// 走査した根（項目からどの根の下にあるかを引く）。
    pub root: PathBuf,
    pub identity: Identity,
    /// ゴーストの descript の `icon` に書かれた値（空の値は `None`）。
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellEntry {
    pub dir: PathBuf,
    pub identity: Identity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BalloonEntry {
    pub dir: PathBuf,
    /// 走査した基のフォルダ（根の項目は根・ゴーストの中の項目はそのゴーストのフォルダ）。
    pub root: PathBuf,
    pub identity: Identity,
}

/// `<根>/ghost/` の直下で `ghost/master/descript.txt` を持つフォルダ。素性は
/// `ghost/master/descript.txt` から、readme はゴーストのフォルダ最上位で見る。
/// フォルダ名の昇順。
pub(crate) fn scan_ghosts(root: &BasewareRoot) -> Vec<GhostEntry> {
    subdirs(&root.ghost_store())
        .into_iter()
        .filter_map(|(_, dir)| {
            let entry = ghost_at(&dir).ok()?;
            Some(GhostEntry {
                root: root.dir().to_path_buf(),
                ..entry
            })
        })
        .collect()
}

/// 1 つのフォルダをゴーストとして読む。`root` はそのフォルダ自身。
/// 断りの理由は `missing`（フォルダが無い）・`no_descript`。
pub(crate) fn ghost_at(dir: &Path) -> Result<GhostEntry, &'static str> {
    let descript = descript_of(dir, &master_descript(dir))?;
    Ok(GhostEntry {
        dir: dir.to_path_buf(),
        root: dir.to_path_buf(),
        identity: identity(folder_name(dir), dir, &descript),
        icon: descript.get("icon").cloned(),
    })
}

/// `<ゴースト>/shell/` の直下で descript.txt を持ち、`menu` が `hidden` でないフォルダ。
/// 他のゴーストの更新（`updateother`）とメニューはこの除外に依るので、除外は外さない。
pub fn list_shells(ghost_dir: &Path) -> Vec<ShellEntry> {
    scan_shells(ghost_dir, false)
}

/// `list_shells` と同じ走査で、`menu,hidden` のシェルも除かない列挙（隠しシェルも名指しなら
/// 切り替えられる）。素性の型は同じ `ShellEntry`。
pub fn list_all_shells(ghost_dir: &Path) -> Vec<ShellEntry> {
    scan_shells(ghost_dir, true)
}

/// シェルの列挙の本体。`include_hidden` が偽なら `menu,hidden` を除く。
pub(crate) fn scan_shells(ghost_dir: &Path, include_hidden: bool) -> Vec<ShellEntry> {
    subdirs(&ghost_dir.join("shell"))
        .into_iter()
        .filter_map(|(_, dir)| shell_at(&dir, include_hidden).ok())
        .collect()
}

/// 1 つのフォルダをシェルとして読む。断りの理由は `missing`・`no_descript`・`hidden`
/// （`include_hidden` が偽で `menu,hidden`）。
pub(crate) fn shell_at(dir: &Path, include_hidden: bool) -> Result<ShellEntry, &'static str> {
    match read_shell(dir)? {
        (_, true) if !include_hidden => Err("hidden"),
        (entry, _) => Ok(entry),
    }
}

/// 1 つのフォルダをシェルとして読み、項目と `menu,hidden` かを返す。断りの理由は `missing`・`no_descript`。
pub(crate) fn read_shell(dir: &Path) -> Result<(ShellEntry, bool), &'static str> {
    let descript = descript_of(dir, &dir.join(DESCRIPT_FILE))?;
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#menu_2chidden:1
    let hidden = folded(&descript, "menu").as_deref() == Some("hidden");
    let entry = ShellEntry {
        dir: dir.to_path_buf(),
        identity: identity(folder_name(dir), dir, &descript),
    };
    Ok((entry, hidden))
}

/// `<根>/balloon/` の直下で descript.txt を持ち、`type` が無いか `balloon` のフォルダ。
/// `type` が他の値なら `warn!`＋除外。
pub(crate) fn scan_balloons(root: &BasewareRoot) -> Vec<BalloonEntry> {
    if root.is_temporary() {
        return Vec::new();
    }
    scan_balloon_store(&root.balloon_store(), root.dir())
}

/// `<ゴースト>/balloon/` の直下を根の `balloon/` と同じ判定で走査する。項目の `root` はそのゴーストのフォルダ。
/// 一時の置き場の印は見ない。
pub(crate) fn scan_ghost_balloons(ghost_dir: &Path) -> Vec<BalloonEntry> {
    scan_balloon_store(&ghost_dir.join("balloon"), ghost_dir)
}

/// バルーンの格納フォルダ `store` の直下 1 段の走査の本体。項目の `root` は `base`。
fn scan_balloon_store(store: &Path, base: &Path) -> Vec<BalloonEntry> {
    subdirs(store)
        .into_iter()
        .filter_map(|(_, dir)| {
            let entry = balloon_at(&dir).ok()?;
            Some(BalloonEntry {
                root: base.to_path_buf(),
                ..entry
            })
        })
        .collect()
}

/// 1 つのフォルダをバルーンとして読む。`root` はそのフォルダ自身。
/// 断りの理由は `missing`・`no_descript`・`not_balloon`（`type` が `balloon` 以外・`warn!`）。
pub(crate) fn balloon_at(dir: &Path) -> Result<BalloonEntry, &'static str> {
    let descript = descript_of(dir, &dir.join(DESCRIPT_FILE))?;
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_balloon.html#type_2c_7a2e_5225:1
    if let Some(r#type) = folded(&descript, "type").filter(|t| t != "balloon") {
        tracing::warn!(
            event = "catalog_type_not_balloon",
            path = %dir.display(),
            r#type = %r#type,
            "type が balloon でないフォルダはバルーンの列挙から除く"
        );
        return Err("not_balloon");
    }
    Ok(BalloonEntry {
        dir: dir.to_path_buf(),
        root: dir.to_path_buf(),
        identity: identity(folder_name(dir), dir, &descript),
    })
}

/// 1 フォルダの口の共通の入口: フォルダが無ければ `missing`、descript が無い・読めなければ `no_descript`。
fn descript_of(dir: &Path, descript: &Path) -> Result<BTreeMap<String, String>, &'static str> {
    if !dir.is_dir() {
        return Err("missing");
    }
    read_descript(descript).ok_or("no_descript")
}

/// フォルダの末尾の名前。走査は UTF-8 の名前だけを渡し、エイリアスの先は UTF-8 の文字列から来る。
pub(crate) fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `<ゴースト>/install.txt` の同梱の最初の 1 個の `*.directory` の値（鍵は小文字化・値は trim）。
///
/// 探索は無印 → `balloon0` で、行が在るものを最初の 1 個とする（空の値の行も「見つかった」に
/// 数え、その先へは進まない）。`balloon0` が無ければ `balloon1` 以降は最初の 1 個になり得ない
/// （探索は最初に無い番号で止まる）ので、引く鍵はこの 2 つだけ。先頭に 0 を付けた綴りは引かない。
/// 値が空 → None。無い／読めない → None（読めないときは `warn!`）。探索の順は ukadoc「Install設定」
/// に依る。
pub fn companion_balloon(ghost_dir: &Path) -> Option<String> {
    let text = install_text(ghost_dir)?;
    // `parse_kv_lowercased` は空の値の鍵を落とすので、行の有無は `parse_kv` で見る。
    let lines: BTreeSet<String> = parse_kv(&text)
        .keys()
        .map(|key| key.to_ascii_lowercase())
        .collect();
    let first = ["balloon.directory", "balloon0.directory"]
        .into_iter()
        .find(|key| lines.contains(*key))?;
    parse_kv_lowercased(&text).remove(first)
}

/// `<dir>/install.txt` の復号した中身。無い → 黙って None・読めない → `warn!`＋None。
pub(crate) fn install_text(dir: &Path) -> Option<String> {
    let path = dir.join("install.txt");
    match std::fs::read(&path) {
        Ok(bytes) => Some(decode(&bytes, DefaultEncoding::Ansi)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => {
            tracing::warn!(
                event = "catalog_install_unreadable",
                path = %path.display(),
                error = %err,
                "install.txt が読めない——無いものとして扱う"
            );
            None
        }
    }
}

/// バルーンの descript の名前の値。無い鍵・空の値は `None`。素性（`Identity`）には載せない。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct BalloonDescriptNames {
    pub name: Option<String>,
    pub craftman: Option<String>,
    pub craftmanw: Option<String>,
    pub craftmanurl: Option<String>,
    pub homeurl: Option<String>,
}

/// `<バルーン>/descript.txt` を 1 回だけ読み、5 つの名前の値を前後の空白を落として返す。
/// 読めない → `warn!` 1 件＋5 つとも None。
pub fn balloon_descript_names(balloon_dir: &Path) -> BalloonDescriptNames {
    let mut keys = read_descript(&balloon_dir.join(DESCRIPT_FILE)).unwrap_or_default();
    let mut take = |key: &str| {
        keys.remove(key)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    BalloonDescriptNames {
        name: take("name"),
        craftman: take("craftman"),
        craftmanw: take("craftmanw"),
        craftmanurl: take("craftmanurl"),
        homeurl: take("homeurl"),
    }
}

/// ゴーストの descript.txt に書かれた標準のバルーンの指定。書かれていない鍵・空の値は `None`。
/// 値は前後の空白を落としただけで読み替えない（当たり・外れは鎖が決める）。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct StandardBalloonKeys {
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#default.balloon.path_2c_30d1_30b9:1
    pub default_balloon_path: Option<String>,
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#balloon_2c_30d0_30eb_30fc_30f3_540d:1
    pub balloon: Option<String>,
}

/// `<ゴースト>/ghost/master/descript.txt` を 1 回だけ読み、`default.balloon.path` と `balloon` を返す。
/// 無い → 2 欄とも None・読めない → `warn!` 1 件＋2 欄とも None。`recommended.*` は引かない。
pub fn standard_balloon_keys(ghost_dir: &Path) -> StandardBalloonKeys {
    let mut keys = master_descript_keys(ghost_dir).unwrap_or_default();
    StandardBalloonKeys {
        default_balloon_path: keys.remove("default.balloon.path"),
        balloon: keys.remove("balloon"),
    }
}

/// ゴーストの descript.txt に書かれたタスクトレイのアイコンの 2 欄。書かれていない鍵・空の値は `None`。
/// 値は前後の空白を落としただけで読み替えない。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TrayIconKeys {
    pub icon: Option<String>,
    pub icon_interval: Option<String>,
}

/// `<ゴースト>/ghost/master/descript.txt` を 1 回だけ読み、`icon` と `icon.interval` を返す。
/// 無い → 2 欄とも None・読めない → `warn!` 1 件＋2 欄とも None。
pub fn tray_icon_keys(ghost_dir: &Path) -> TrayIconKeys {
    let mut keys = master_descript_keys(ghost_dir).unwrap_or_default();
    TrayIconKeys {
        icon: keys.remove("icon"),
        icon_interval: keys.remove("icon.interval"),
    }
}

/// `<ゴースト>/ghost/master/descript.txt` の `sakura.name`（切替先の本体側の名前）。
/// `companion_balloon` と同型: 無い → None・読めない → `warn!`＋None。素性（`Identity`）には載せない。
/// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#sakura.name_2c_540d_524d:1
pub fn sakura_name(ghost_dir: &Path) -> Option<String> {
    master_descript_keys(ghost_dir)?.remove("sakura.name")
}

/// インストールの受け手の照合に使う、ゴーストの descript.txt の 2 欄。素性（`Identity`）には載せない。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MasterInstallKeys {
    /// [`sakura_name`] と同じ欄。
    pub sakura_name: Option<String>,
    /// 受け手の名乗りをカンマで分け、前後の空白を落とした名前の列（空の名前は落とす）。
    /// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#install.accept_2c_540d_524d1_2c_540d_524d2_2c_540d_524d3...:1
    pub install_accept: Vec<String>,
}

/// `<ゴースト>/ghost/master/descript.txt` を 1 回だけ読み、`sakura.name` と `install.accept` を返す。
/// 無い → 2 欄とも空・読めない → `warn!` 1 件＋2 欄とも空。
pub fn master_install_keys(ghost_dir: &Path) -> MasterInstallKeys {
    let mut keys = master_descript_keys(ghost_dir).unwrap_or_default();
    MasterInstallKeys {
        sakura_name: keys.remove("sakura.name"),
        install_accept: keys
            .remove("install.accept")
            .map(|names| {
                names
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// `<descript_dir>/descript.txt` の `homeurl`（ネットワーク更新の更新先）。前後の空白を落とし、
/// 空は無し。無い → 黙って None・読めない → `warn!`＋None。呼び手はゴーストなら
/// `<ゴースト>/ghost/master`、シェル・バルーンは各フォルダを渡す。素性（`Identity`）には載せない。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#homeurl_2cURL:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#homeurl_2cURL:1
// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_balloon.html#homeurl_2cURL:1
pub fn homeurl(descript_dir: &Path) -> Option<String> {
    read_descript(&descript_dir.join(DESCRIPT_FILE))?.remove("homeurl")
}

/// `<descript_dir>/descript.txt` の `name`。読み方は `homeurl` と同じ。
pub fn descript_name(descript_dir: &Path) -> Option<String> {
    let path = descript_dir.join(DESCRIPT_FILE);
    unreadable_is_none(&path, descript_name_in(descript_dir, DefaultEncoding::Ansi)).flatten()
}

/// `<descript_dir>/descript.txt` を `encoding` で読んだ `name`（鍵の大小を無視・空は無し）。
/// 読めない（無いも含む）→ `Err`。記録は呼び手が出す（一覧は [`descript_name`]、シェル名は `config`）。
pub(crate) fn descript_name_in(
    descript_dir: &Path,
    encoding: DefaultEncoding,
) -> std::io::Result<Option<String>> {
    Ok(read_descript_in(&descript_dir.join(DESCRIPT_FILE), encoding)?.remove("name"))
}

/// `<dir>/ghost/master/descript.txt` が実在するか（argv のゴーストの検査）。
pub fn is_ghost_dir(dir: &Path) -> bool {
    master_descript(dir).is_file()
}

/// ゴーストの descript（`ghost/master/descript.txt`）を鍵を小文字化した表で読む（単独の鍵の読み手用）。
fn master_descript_keys(ghost_dir: &Path) -> Option<BTreeMap<String, String>> {
    read_descript(&master_descript(ghost_dir))
}

/// `<ゴースト>/ghost/master/descript.txt`
fn master_descript(ghost_dir: &Path) -> PathBuf {
    ghost_dir.join("ghost").join("master").join(DESCRIPT_FILE)
}

/// フォルダの直下 1 段の項目のパス。フォルダが無ければ黙って 0 件、読めなければ `warn!`＋0 件。
fn entries_in(folder: &Path) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(err) => {
            tracing::warn!(
                event = "catalog_store_unreadable",
                path = %folder.display(),
                error = %err,
                "フォルダが読めない——0 件として扱う"
            );
            return Vec::new();
        }
    };
    entries
        .filter_map(|entry| match entry {
            Ok(entry) => Some(entry.path()),
            Err(err) => {
                tracing::warn!(
                    event = "catalog_store_entry_unreadable",
                    path = %folder.display(),
                    error = %err,
                    "フォルダの項目が読めない——その項目を除く"
                );
                None
            }
        })
        .collect()
}

/// 格納フォルダの直下 1 段のフォルダを（フォルダ名, パス）でバイト順に返す。
/// 格納フォルダが無ければ 0 件。非 UTF-8 のフォルダ名は `warn!`＋除外。
pub(crate) fn subdirs(store: &Path) -> Vec<(String, PathBuf)> {
    let mut dirs: Vec<(String, PathBuf)> = entries_in(store)
        .into_iter()
        .filter(|path| path.is_dir())
        .filter_map(
            |path| match path.file_name().map(|n| n.to_owned().into_string()) {
                Some(Ok(folder)) => Some((folder, path)),
                _ => {
                    tracing::warn!(
                        event = "catalog_non_utf8_name",
                        path = %path.display(),
                        "フォルダ名が UTF-8 でない——列挙から除く"
                    );
                    None
                }
            },
        )
        .collect();
    dirs.sort();
    dirs
}

/// descript を読み、鍵を ASCII 小文字化した表を返す。無ければ黙って None（その項目ではない）、
/// 読めなければ `warn!`＋None。
fn read_descript(path: &Path) -> Option<BTreeMap<String, String>> {
    unreadable_is_none(path, read_descript_in(path, DefaultEncoding::Ansi))
}

/// descript を `encoding` で読み、鍵を ASCII 小文字化した表（記録は出さない）。
fn read_descript_in(
    path: &Path,
    encoding: DefaultEncoding,
) -> std::io::Result<BTreeMap<String, String>> {
    Ok(parse_kv_lowercased(&decode(
        &std::fs::read(path)?,
        encoding,
    )))
}

/// descript の読みの結果を一覧の扱いへ: 無い → 黙って None、読めない → `warn!`＋None。
fn unreadable_is_none<T>(path: &Path, read: std::io::Result<T>) -> Option<T> {
    match read {
        Ok(value) => Some(value),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => {
            tracing::warn!(
                event = "catalog_descript_unreadable",
                path = %path.display(),
                error = %err,
                "descript.txt が読めない——列挙ではその項目を除き、単独の鍵は無しとして扱う"
            );
            None
        }
    }
}

/// フォルダの並びを順に見て、最初に候補の在ったフォルダのサムネイルのファイルを、名前の順で返す。
pub fn thumbnail_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    dirs.iter()
        .map(|dir| thumbnails_in(dir))
        .find(|files| !files.is_empty())
        .unwrap_or_default()
}

/// ゴーストのサムネイルを探すフォルダ（最上位、`ghost/master/` の順）。
pub fn ghost_thumbnail_dirs(top: &Path) -> Vec<PathBuf> {
    vec![top.to_path_buf(), top.join("ghost").join("master")]
}

/// 1 つのフォルダの直下で、最も優先する拡張子のサムネイルのファイル全部。
fn thumbnails_in(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<(usize, PathBuf)> = entries_in(dir)
        .into_iter()
        .filter_map(|path| Some((thumbnail_priority(&path)?, path)))
        .filter(|(_, path)| is_regular_file(path))
        .collect();
    found.sort();
    let best = found.first().map(|(priority, _)| *priority);
    found
        .into_iter()
        .take_while(|(priority, _)| Some(*priority) == best)
        .map(|(_, path)| path)
        .collect()
}

/// `thumbnail<数字>.<拡張子>`（数字は無くてもよい・大小は区別しない）なら、拡張子の優先順。
fn thumbnail_priority(path: &Path) -> Option<usize> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    let (stem, extension) = name.rsplit_once('.')?;
    let number = stem.strip_prefix("thumbnail")?;
    if !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    THUMBNAIL_EXTENSIONS.iter().position(|e| *e == extension)
}

fn is_regular_file(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(metadata) => metadata.is_file(),
        Err(err) => {
            tracing::warn!(
                event = "catalog_thumbnail_unreadable",
                path = %path.display(),
                error = %err,
                "サムネイルの候補を調べられない——候補から除く"
            );
            false
        }
    }
}

/// 比べるための値（trim＋ASCII 小文字化）。
fn folded(descript: &BTreeMap<String, String>, key: &str) -> Option<String> {
    descript.get(key).map(|v| v.trim().to_ascii_lowercase())
}

/// 素性 6 項目を組む。readme は `top`（フォルダ最上位）で見る。
fn identity(folder: String, top: &Path, descript: &BTreeMap<String, String>) -> Identity {
    let get = |key: &str| descript.get(key).cloned();
    let readme = readme_path(top, descript);
    Identity {
        folder,
        name: get("name"),
        craftman: get("craftman"),
        craftmanw: get("craftmanw"),
        id: get("id"),
        readme,
    }
}

/// シェル・バルーンの説明書のファイルと、その読み解きに使う `readme.charset`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadmeFile {
    pub path: PathBuf,
    pub charset: Option<String>,
}

/// `top` 直下の説明書のファイル（実在するもの）と、`descript` の `readme.charset`。
pub fn readme_file(top: &Path, descript: &Path) -> Option<ReadmeFile> {
    let descript = read_descript(descript).unwrap_or_default();
    Some(ReadmeFile {
        path: readme_path(top, &descript)?,
        charset: charset_of(&descript),
    })
}

/// `descript` の `readme.charset`（空の値は宣言なし）。
/// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_ghost.html#readme.charset_2c_6587_5b57_30b3_30fc_30c9:1
/// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell.html#readme.charset_2c_6587_5b57_30b3_30fc_30c9:1
/// ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_balloon.html#readme.charset_2c_6587_5b57_30b3_30fc_30c9:1
pub fn readme_charset(descript: &Path) -> Option<String> {
    charset_of(&read_descript(descript)?)
}

fn charset_of(descript: &BTreeMap<String, String>) -> Option<String> {
    descript
        .get("readme.charset")
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

/// 説明書の候補のうち、`top` 直下に実在する最初のもの（`sub/x.txt`・`..` は直下でないので受けない）。
fn readme_path(top: &Path, descript: &BTreeMap<String, String>) -> Option<PathBuf> {
    readme_candidates(descript.get("readme").map(String::as_str))
        .into_iter()
        .filter(|name| Path::new(name).file_name() == Some(name.as_ref()))
        .map(|name| top.join(name))
        .find(|path| path.is_file())
}

#[cfg(test)]
#[path = "catalog_all_shells_tests.rs"]
mod all_shells_tests;
#[cfg(test)]
#[path = "catalog_balloon_names_tests.rs"]
mod balloon_names_tests;
#[cfg(test)]
#[path = "catalog_standard_balloon_tests.rs"]
mod standard_balloon_tests;
#[cfg(test)]
#[path = "catalog_test_support.rs"]
pub(crate) mod test_support;
#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "catalog_thumbnail_tests.rs"]
mod thumbnail_tests;
