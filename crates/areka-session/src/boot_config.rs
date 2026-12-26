//! 起動時の構成入力解決と ghost 結線ヘルパ。
//!
//! 構成入力（根 → ゴースト → バルーン）の起動前の解決と、`GhostBootOptions` の組み立てを置く。
//! 根の並びの決め方は `crate::roots`。

// ---------------------------------------------------------------------------
// Config Inputs
// ---------------------------------------------------------------------------

/// 構成入力（解決済みルートパス）。
///
/// ゴースト／バルーンのルートパスを保持する。値は `main` の起動前の解決（根 → ゴースト →
/// バルーン）が決めたもので、この型自身はマウントも読取もしない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigInputs {
    pub ghost_root: std::path::PathBuf,
    pub balloon_root: std::path::PathBuf,
}

// ---------------------------------------------------------------------------
// 起動した exe の本当の場所
// ---------------------------------------------------------------------------
// 純粋な判断 `follow_exe_links` と、実 I/O の口 `probe_link`・1 回だけ解いて覚える口 `exe_location`。
// 根・補助 exe・記憶の置き場を決める関数が `exe_location` を使う。

/// リンクを 1 段読んだ結果。I/O は呼び手（`probe_link`）か、テストの偽の口が返す。
pub(crate) enum LinkProbe {
    /// リンクではない（普通のファイル）。
    NotALink,
    /// リンクで、先はこのパス（`read_link` の綴りのまま・絶対でも相対でもよい）。
    Target(std::path::PathBuf),
    /// リンクかどうか、または先を読めなかった（理由の文）。
    Unreadable(String),
}

/// 解けなかった理由（警告の行に載せる）。どの形でも起動した exe のパスをそのまま使う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExeLinkWarning {
    /// `link` がリンクかどうか、または先を読めなかった（`reason` は読めなかった理由の文）。
    Unreadable {
        link: std::path::PathBuf,
        reason: String,
    },
    /// 辿った回数が `limit` に達した（輪になったリンク）。`last` は最後に読んだ先。
    TooManyHops {
        limit: usize,
        last: std::path::PathBuf,
    },
    /// たどり着いたパスに長いパスの接頭辞（`\\?\`）が付いている。
    VerbatimPrefix { path: std::path::PathBuf },
}

/// 辿る回数の上限（輪になったリンクで止まるため・Windows の再解析の上限 63 より小さい値）。
pub(crate) const EXE_LINK_MAX_HOPS: usize = 32;

/// 起動した exe のパス `exe` からリンクを辿って、根・補助 exe・記憶の置き場に使うパスを決める
/// 純粋な判断。
///
/// - `probe(path)` が `NotALink` → そのパスを使う（リンクを経ていなければ `exe` の綴りそのまま・
///   ドライブ文字や `subst` の綴りを書き換えない）。ただし `\\?\` の接頭辞が付いていれば
///   `VerbatimPrefix`。
/// - `Target(t)` → `t` が絶対ならそれ、相対ならリンクの親と結合して `std::path::absolute` で
///   `.`・`..` を畳み、次を読む。`absolute` が失敗すれば `Unreadable`。
/// - `Target` を `EXE_LINK_MAX_HOPS` 回受けたら次を読まずに `TooManyHops`。
/// - `Unreadable(r)` → `Unreadable { link, reason: r }`。
///
/// I/O は `probe` だけ（`absolute` は文字列の操作）。`canonicalize` は使わない。
/// 戻りの第 2 要素が `Some` のときは第 1 要素は `exe` そのもの（リンクを辿らずに使う）。
pub(crate) fn follow_exe_links(
    exe: &std::path::Path,
    probe: &mut dyn FnMut(&std::path::Path) -> LinkProbe,
) -> (std::path::PathBuf, Option<ExeLinkWarning>) {
    let fallback = |warning| (exe.to_path_buf(), Some(warning));
    let mut path = exe.to_path_buf();
    let mut hops = 0;
    loop {
        match probe(&path) {
            LinkProbe::NotALink => {
                let verbatim = matches!(
                    path.components().next(),
                    Some(std::path::Component::Prefix(p)) if p.kind().is_verbatim()
                );
                return if verbatim {
                    fallback(ExeLinkWarning::VerbatimPrefix { path })
                } else {
                    (path, None)
                };
            }
            LinkProbe::Unreadable(reason) => {
                return fallback(ExeLinkWarning::Unreadable { link: path, reason });
            }
            LinkProbe::Target(target) => {
                hops += 1;
                let next = if target.is_absolute() {
                    target
                } else {
                    let joined = path
                        .parent()
                        .unwrap_or(std::path::Path::new(""))
                        .join(&target);
                    match std::path::absolute(&joined) {
                        Ok(next) => next,
                        Err(e) => {
                            return fallback(ExeLinkWarning::Unreadable {
                                link: path,
                                reason: e.to_string(),
                            });
                        }
                    }
                };
                if hops >= EXE_LINK_MAX_HOPS {
                    return fallback(ExeLinkWarning::TooManyHops {
                        limit: EXE_LINK_MAX_HOPS,
                        last: next,
                    });
                }
                path = next;
            }
        }
    }
}

/// `std::fs::symlink_metadata` と `std::fs::read_link` で 1 段読む本物の口（配線・テストは踏まない）。
fn probe_link(path: &std::path::Path) -> LinkProbe {
    match std::fs::symlink_metadata(path) {
        Err(e) => LinkProbe::Unreadable(e.to_string()),
        Ok(meta) if !meta.file_type().is_symlink() => LinkProbe::NotALink,
        Ok(_) => match std::fs::read_link(path) {
            Ok(target) => LinkProbe::Target(target),
            Err(e) => LinkProbe::Unreadable(e.to_string()),
        },
    }
}

/// 起動した exe の本当の場所（プロセスで 1 回だけ解いて覚える）。`current_exe()` が失敗したときは `None`。
///
/// 解けなければ（`follow_exe_links` の警告が `Some`）初回に 1 度だけ `exe_link_unresolved` を
/// `warn!` に出し、起動した exe のパスをそのまま使う。覚えるのは、何度も呼ばれる
/// `default_app_profile_dir` で警告が繰り返されず、途中でリンクが張り替えられても置き場が変わらないため。
pub fn exe_location() -> Option<&'static std::path::Path> {
    static LOC: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    LOC.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let (path, warning) = follow_exe_links(&exe, &mut probe_link);
        if let Some(warning) = warning {
            tracing::warn!(event = "exe_link_unresolved", exe = %exe.display(), reason = ?warning, "起動した exe のリンクの先を解けなかったので、起動した exe のパスをそのまま使います");
        }
        Some(path)
    })
    .as_deref()
}

// ---------------------------------------------------------------------------
// 起動前の解決（`main` が WinApp 構築の前に呼ぶ）
// ---------------------------------------------------------------------------

/// 起動前に決まったもの: 構成入力と、ゴースト・バルーンの決定（経路とフォルダ）と、
/// 前回落ちたゴーストの名前（起動中の印の最も先のフォルダの descript の `name`・`read_session_mark`＝読むだけで消さない）と、
/// 根の並び（起動の文脈へ渡す）と、前回の並びの先頭の後に復元するゴーストのフォルダ（起こす順）。
pub type BootResolved = (
    ConfigInputs,
    crate::boot_resolve::GhostDecision,
    crate::boot_resolve::BalloonDecision,
    Option<String>,
    crate::roots::ResolvedRoots,
    Vec<std::path::PathBuf>,
);

/// 起動の文脈（プロセスに 1 つ）: 根の並びとその出どころ・記憶の置き場・helper のパス・argv で始まったプロセスか・起動の決め。
/// 目録とバルーンの解決に要る根を切替の経路へ渡す。`startup` は最初の席の決めで、切替では変わらない（今の決めは席の `GhostSeatCurrent`）。
/// 据え付けは `fn main`（系の登録の直後）。
#[derive(bevy_ecs::prelude::Resource)]
pub struct BootContext {
    pub roots: areka_ghost::BasewareRoots,
    /// 並びの出どころ。読み手はメニューの置き場の項目と並びの変更（`roots::add_root`・`remove_root`）。
    pub roots_origin: crate::roots::RootsOrigin,
    pub app_profile_dir: std::path::PathBuf,
    pub helper_dir: std::path::PathBuf,
    /// argv でゴーストを指定して始まったプロセスか。`fn main` が据え付けで 1 度だけ詰め、
    /// 以後変えない（切替の後の席の決めの `ghost.route` では判断しない）。真なら起動中の印を読まず
    /// 書かず消さない。
    pub argv_session: bool,
    pub startup: CurrentGhost,
}

/// 今のゴースト（構成入力・ゴーストの決定・バルーンの決定）。
#[derive(Clone)]
pub struct CurrentGhost {
    pub cfg: ConfigInputs,
    pub ghost: crate::boot_resolve::GhostDecision,
    /// バルーンの差し替えの完了で `hooks::set_current_balloon` が書き換える（経路は `Memory`＝記憶へは `record_last_skin` が書く）。
    pub balloon: crate::boot_resolve::BalloonDecision,
}

/// 起こす前に写す口（本番は `user_root::writable_ghost`）。断ったら起こさない。
pub type PrepareGhost = fn(
    &areka_ghost::BasewareRoots,
    &std::path::Path,
) -> Result<std::path::PathBuf, crate::roots::user_root::CopyRefused>;

/// 根の並び → ゴースト → バルーン → `ConfigInputs`。決まらなければ告知の場面を返す。
/// 並びは決まっても決まらなくても先に記録を残す。
///
/// 位置の引数のゴーストでも絶対パスの指し先でもないゴースト（前回きれいに終わらなかったときの既定も）は
/// `prepare_ghost` の答えのフォルダへ替え（断られたら告知の場面を返す）、バルーンと
/// `ConfigInputs` もそのフォルダで決める。表示するだけのバルーンは写さない。
///
/// 位置の引数のゴーストがある側は列挙も記憶も読まない。位置の引数のゴーストは
/// 「ゴーストか」の 1 検査だけ。起動中の印は位置の引数のゴーストが無く `nobootcheck` でない
/// ときに読む。決まるたびに経路と場所を info に残す。
pub fn resolve_boot_with(
    resolved: Result<crate::roots::ResolvedRoots, crate::roots::RootError>,
    request: &crate::boot_request::BootRequest,
    app_profile_dir: &std::path::Path,
    pick: fn(usize) -> usize,
    prepare_ghost: PrepareGhost,
) -> Result<BootResolved, crate::alert::AlertScene> {
    use crate::alert::AlertScene;
    use crate::boot_resolve::{self, BalloonInputs, GhostInputs, NoBalloon, NoGhost};
    use crate::roots::report::{self, ReportOccasion};
    use areka_ghost::catalog;

    let mut resolved = resolved.map_err(|err| {
        report::log_root_error(&err, ReportOccasion::Boot);
        AlertScene::RootMissing(err)
    })?;
    // `--ghost` の指し先。一時の置き場は並びと状態の先頭に同じ順で足し、
    // 以後の目録はこの並びで読む。
    let pointed = request
        .ghost
        .as_deref()
        .map_or(Pointed::Miss, |v| point_ghost(v, &resolved.roots));
    if let Pointed::Path {
        temporary: Some(dir),
        ..
    } = &pointed
    {
        let roots = std::iter::once(areka_ghost::BasewareRoot::temporary(dir.clone()))
            .chain(resolved.roots.roots().iter().cloned())
            .collect();
        resolved.roots = resolved.roots.with_roots(roots);
        resolved.status.insert(
            0,
            crate::roots::RootStatus {
                dir: dir.clone(),
                found: true,
            },
        );
        tracing::info!(event = "temporary_root_added", dir = %dir.display(), "--ghost の親のフォルダを、この起動のあいだだけの置き場として並びの先頭に足しました");
    }
    let pointed_at = match &pointed {
        Pointed::Path { dir, folder, .. } | Pointed::Name { dir, folder } => {
            Some((dir.as_path(), folder.as_str()))
        }
        Pointed::Miss => None,
    };
    report::log_roots(&resolved, ReportOccasion::Boot);
    let ghost_stores = resolved.roots.ghost_stores();
    let (argv_ghost, argv_balloon) = (
        request.positional_ghost.as_deref(),
        request.positional_balloon.as_deref(),
    );

    // 隠れの記録は目録を読む。argv でゴーストを渡した起動は目録の外なので読まない。ただし最上位の
    // シェルは使うので、その隠れとかぶりは記録する。
    if argv_ghost.is_none() {
        let survey = areka_ghost::catalog_roots::survey(&resolved.roots);
        report::log_hidden(&survey.hidden, ReportOccasion::Boot);
        report::log_shell_hidden(&survey.shell_hidden);
    } else {
        let hidden = areka_ghost::catalog_shells::hidden_shared_shells(&resolved.roots);
        report::log_hidden_items(&hidden, ReportOccasion::Boot);
    }
    report::log_shell_id_clashes(&resolved.roots, ReportOccasion::Boot);
    if let Some(argv) = argv_ghost.filter(|argv| !catalog::is_ghost_dir(argv)) {
        return Err(AlertScene::GhostMissing {
            ghost_stores,
            argv: Some(argv.to_path_buf()),
        });
    }
    // 起動中の印: argv でゴーストを指定した起動（開発者の上書き）と `nobootcheck` は読まない。
    // `--ghost`・`--random` でも読み、値は返す。在れば前回はきれいに終わらなかったので、最後のゴーストの記憶を
    // 読まずに残りの段（唯一 → 既定 → 無作為）で解く。印は読むだけで消さない（起こす前の書き込みが上書きする）。
    let mark = (argv_ghost.is_none() && !request.no_boot_check)
        .then(|| boot_resolve::read_session_mark(app_profile_dir))
        .flatten()
        .and_then(|value| {
            crate::seat_roster::halted_name(&crate::seat_roster::decode(&value), |folder| {
                areka_ghost::catalog_roots::find_ghost(&resolved.roots, folder).map(|entry| {
                    catalog::descript_name(&entry.dir.join("ghost").join("master"))
                        .unwrap_or_else(|| folder.to_owned())
                })
            })
        })
        .map(|halted| halted.name);
    if let Some(ghost) = &mark {
        tracing::info!(
            event = "session_mark_found",
            ghost = %ghost,
            "前回はきれいに終わらなかったので、最後のゴーストの記憶を読まずに起動するゴーストを決めます"
        );
    }
    let (last, listed) = match argv_ghost {
        Some(_) => (Vec::new(), Vec::new()),
        None => (
            // `--random` と指し先は記憶を読まない。
            (mark.is_none() && pointed_at.is_none() && !request.random)
                .then(|| boot_resolve::read_last_ghost(app_profile_dir))
                .flatten()
                .map(|value| crate::seat_roster::decode(&value))
                .unwrap_or_default(),
            areka_ghost::catalog_roots::list_ghosts(&resolved.roots),
        ),
    };
    let plan = crate::seat_roster::restore_plan(&last, mark.is_some());
    let mut ghost = boot_resolve::resolve_ghost(
        &GhostInputs {
            argv: argv_ghost,
            pointed: pointed_at,
            random: request.random,
            memory: plan.first.as_deref(),
            listed: &listed,
            stores: &ghost_stores,
        },
        pick,
    )
    .map_err(|NoGhost { ghost_stores }| AlertScene::GhostMissing {
        ghost_stores,
        argv: None,
    })?;
    // 書く前に写す: 位置の引数で渡したフォルダと絶対パスの指し先は写さない。名前の指し先は写す。
    let pointed_by_path = matches!(pointed, Pointed::Path { .. });
    if ghost.route != boot_resolve::GhostRoute::Argv && !pointed_by_path {
        ghost.dir = prepare_ghost(&resolved.roots, &ghost.dir)
            .map_err(|refused| refused.boot_scene("同梱のゴーストを置き場へ写せませんでした"))?;
    }
    // 指されたゴーストを起こすので `--random` は使わない。
    if request.random
        && matches!(
            ghost.route,
            boot_resolve::GhostRoute::Argv | boot_resolve::GhostRoute::Pointed
        )
    {
        tracing::info!(event = "random_unused", route = ?ghost.route, "指されたゴーストを起こすので --random は使いません");
    }
    tracing::info!(event = "ghost_resolved", route = ?ghost.route, dir = %ghost.dir.display(), "起動するゴーストを決めました");
    let restore = restore_dirs(&plan.rest, &resolved.roots, prepare_ghost);

    let balloon = match argv_balloon {
        Some(argv) => boot_resolve::resolve_balloon(
            &BalloonInputs {
                argv: Some(argv),
                memory: None,
                default_balloon_path: None,
                balloon_name: None,
                companion: None,
                listed: &[],
                stores: &[],
            },
            pick,
        )
        .map_err(|NoBalloon { balloon_stores }| AlertScene::BalloonMissing {
            balloon_stores,
            reason: "",
        }),
        None => resolve_balloon_or_last_resort(
            &resolved.roots,
            &ghost.dir,
            LastResort::DefaultGhost { booting: &ghost },
            pick,
        )
        .map_err(
            |BalloonUnresolved {
                 balloon_stores,
                 miss,
             }| AlertScene::BalloonMissing {
                balloon_stores,
                reason: miss.as_str(),
            },
        ),
    }?;
    tracing::info!(event = "balloon_resolved", route = ?balloon.route, dir = %balloon.dir.display(), "バルーンを決めました");

    let cfg = ConfigInputs {
        ghost_root: ghost.dir.clone(),
        balloon_root: balloon.dir.clone(),
    };
    Ok((cfg, ghost, balloon, mark, resolved, restore))
}

/// 復元する残りのフォルダ名を置き場のフォルダへ引く（起動の席と同じく写す）。見つからないか、写しを断られたら飛ばす。
fn restore_dirs(
    rest: &[String],
    roots: &areka_ghost::BasewareRoots,
    prepare_ghost: PrepareGhost,
) -> Vec<std::path::PathBuf> {
    rest.iter()
        .filter_map(|folder| {
            let found = areka_ghost::catalog_roots::find_ghost(roots, folder);
            if found.is_none() {
                tracing::warn!(
                    event = "restore_skipped",
                    ghost = %folder,
                    reason = "not_found",
                    "前回の並びのゴーストが置き場に見つからないので、復元から外します"
                );
            }
            prepare_ghost(roots, &found?.dir)
                .inspect_err(|refused| {
                    tracing::warn!(
                        event = "restore_skipped",
                        ghost = %folder,
                        reason = "copy_refused",
                        to = %refused.to.display(),
                        "前回の並びのゴーストを置き場へ写せないので、復元から外します"
                    );
                })
                .ok()
        })
        .collect()
}

/// `--ghost` の値の指し先。
enum Pointed {
    /// 絶対パス。`temporary` は先頭に足す一時の置き場・None は一時の置き場なし。
    Path {
        dir: std::path::PathBuf,
        folder: String,
        temporary: Option<std::path::PathBuf>,
    },
    /// 名前。
    Name {
        dir: std::path::PathBuf,
        folder: String,
    },
    /// 指せなかった・値が無い（warn は `point_ghost` が出す）。
    Miss,
}

/// `--ghost` の値を指し先へ解く（fs を読む）。絶対パスは `ghost\master\descript.txt` を持つかを見て、
/// 親がどの置き場の `ghost\` とも同じでなければ一時の置き場にする。
/// 絶対パスでなければ切り替えと同じ名前の引き当て（`name` が先・フォルダ名が後）で並びのゴーストから探す。
fn point_ghost(value: &str, roots: &areka_ghost::BasewareRoots) -> Pointed {
    use crate::ghost_switch::{GhostSpec, resolve_switch_target};
    let path = std::path::Path::new(value);
    if !path.is_absolute() {
        let listed = areka_ghost::catalog_roots::list_ghosts(roots);
        return match resolve_switch_target(&listed, &GhostSpec::Name(value.to_owned())) {
            Some(hit) => Pointed::Name {
                dir: hit.dir,
                folder: hit.folder,
            },
            None => {
                tracing::warn!(
                    event = "ghost_option_not_found",
                    value,
                    "--ghost の名前のゴーストが置き場に見つからないので、いつもの選び方で起こします"
                );
                Pointed::Miss
            }
        };
    }
    if !areka_ghost::catalog::is_ghost_dir(path) {
        tracing::warn!(event = "ghost_option_not_ghost_dir", dir = %path.display(), "--ghost のフォルダは ghost\\master\\descript.txt を持たないので、いつもの選び方で起こします");
        return Pointed::Miss;
    }
    let parent = path.parent().unwrap_or(path);
    let in_store = roots
        .ghost_stores()
        .iter()
        .any(|store| areka_ghost::catalog_roots::same_root(store, parent));
    Pointed::Path {
        dir: path.to_path_buf(),
        folder: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        temporary: (!in_store).then(|| parent.to_path_buf()),
    }
}

/// argv 無しの分岐（そのゴーストの最後のバルーンの記憶 → ゴーストの descript.txt の
/// `default.balloon.path` → `balloon` → 同梱の最初の 1 個 → 唯一 → 既定 → 無作為）で
/// 1 ゴースト分のバルーンを解く（起動前の解決の後半・切替先のバルーンの解決）。
/// 初回起動の argv の第 2 引数はここへ届かない。
///
/// 記憶・descript の 2 鍵・同梱・並びの和の一覧は、段が当たるかどうかに関わらず先にまとめて読み、
/// 判断と「当たらなかった」の記録は鎖（`boot_resolve::resolve_balloon`）に任せる。候補は
/// `balloons_for`（エイリアス・ゴーストのフォルダの中の `balloon\` が先・根の和が後・上の段と同じフォルダ名の根は外す）。
/// 外した根の項目は 1 件ごとに info `ghost_balloon_hides_root` を残す（起動と切替でだけ）。
/// 「当たらなかった」の記録の置き場は根の列だけ。
pub fn resolve_balloon_for_ghost(
    roots: &areka_ghost::BasewareRoots,
    ghost_dir: &std::path::Path,
    pick: fn(usize) -> usize,
) -> Result<crate::boot_resolve::BalloonDecision, crate::boot_resolve::NoBalloon> {
    use crate::boot_resolve::{self, BalloonInputs};
    use areka_ghost::catalog;

    let memory = boot_resolve::read_last_balloon(ghost_dir);
    let standard = catalog::standard_balloon_keys(ghost_dir);
    let companion = catalog::companion_balloon(ghost_dir);
    let areka_ghost::catalog_roots::GhostBalloons { listed, hidden } =
        areka_ghost::catalog_roots::balloons_for(roots, ghost_dir);
    for h in &hidden {
        tracing::info!(
            event = "ghost_balloon_hides_root",
            folder = h.folder.as_str(),
            hidden = %h.hidden.display(),
            by = %h.by.display(),
            "[boot_config] 上の段のバルーンが根の同じフォルダ名を隠した"
        );
    }
    boot_resolve::resolve_balloon(
        &BalloonInputs {
            stores: &roots.balloon_stores(),
            argv: None,
            memory: memory.as_deref(),
            default_balloon_path: standard.default_balloon_path.as_deref(),
            balloon_name: standard.balloon.as_deref(),
            companion: companion.as_deref(),
            listed: &listed,
        },
        pick,
    )
}

/// 鎖で決まらなかったときの最後の段の入力。
pub(crate) enum LastResort<'a> {
    /// 切り替え: 切り替えの直前まで使っていたバルーン（席の決めの `balloon`）。
    Kept(&'a crate::boot_resolve::BalloonDecision),
    /// 起動: 起動するゴースト（既定のゴースト自身かを見るため）。
    DefaultGhost {
        booting: &'a crate::boot_resolve::GhostDecision,
    },
}

/// 最後の段でも決まらなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LastResortMiss {
    /// 今のバルーンのフォルダに descript.txt が無い。
    KeptMissing { dir: std::path::PathBuf },
    /// 置き場に既定のゴーストが無い。
    NoDefaultGhost,
    /// 起動するゴーストが既定のゴースト自身。
    BootingIsDefault,
    /// 既定のゴーストのバルーンも決まらない。
    DefaultGhostUnresolved,
}

impl LastResortMiss {
    /// 記録に載せる理由の綴り。
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            Self::KeptMissing { .. } => "kept_balloon_missing",
            Self::NoDefaultGhost => "no_default_ghost",
            Self::BootingIsDefault => "booting_default_ghost",
            Self::DefaultGhostUnresolved => "default_ghost_unresolved",
        }
    }
}

/// 最後の段でも決まらなかった（起こすゴーストの置き場の列と理由）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BalloonUnresolved {
    pub balloon_stores: Vec<std::path::PathBuf>,
    pub miss: LastResortMiss,
}

impl std::fmt::Display for BalloonUnresolved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.miss.as_str())?;
        if let LastResortMiss::KeptMissing { dir } = &self.miss {
            write!(f, " dir={}", dir.display())?;
        }
        write!(
            f,
            " balloon_store={}",
            crate::boot_resolve::joined(&self.balloon_stores)
        )
    }
}

/// 1 ゴースト分のバルーンを [`resolve_balloon_for_ghost`] の段の並びで解き、候補が 0 のときだけ最後の段を見る。
///
/// 最後の段は候補の一覧に混ぜない。`Kept` は今のバルーンのフォルダに `descript.txt` がファイルとして
/// 在ればその場所とフォルダ名のまま経路 `Kept` で返す（読めるかは窓を開く段が確かめる）。
/// `DefaultGhost` は既定のゴーストを同じ鎖で解き、その答えを経路 `DefaultGhost` で返す。
/// 起動するゴーストが既定のゴースト自身かは、フォルダ名を持てばフォルダ名で、持たなければ場所で比べる
/// （目録のゴーストは書ける写しへ場所が移りうるし、位置の引数のゴーストは根の外に在りうる）。
/// 最後の段で決まったときだけ warn `last_resort_balloon_used` を 1 件残し、決まらなかったときは
/// 記録を残さず呼び手へ返す（呼び手がエラーの 1 件を持つ）。
pub(crate) fn resolve_balloon_or_last_resort(
    roots: &areka_ghost::BasewareRoots,
    ghost_dir: &std::path::Path,
    last: LastResort<'_>,
    pick: fn(usize) -> usize,
) -> Result<crate::boot_resolve::BalloonDecision, BalloonUnresolved> {
    use crate::boot_resolve::{BalloonDecision, BalloonRoute, NoBalloon};

    let balloon_stores = match resolve_balloon_for_ghost(roots, ghost_dir, pick) {
        Ok(decision) => return Ok(decision),
        Err(NoBalloon { balloon_stores }) => balloon_stores,
    };
    let decided = match last {
        LastResort::Kept(current) => current
            .dir
            .join("descript.txt")
            .is_file()
            .then(|| BalloonDecision {
                route: BalloonRoute::Kept,
                dir: current.dir.clone(),
                folder: current.folder.clone(),
            })
            .ok_or_else(|| LastResortMiss::KeptMissing {
                dir: current.dir.clone(),
            }),
        LastResort::DefaultGhost { booting } => {
            use crate::boot_resolve::DEFAULT_GHOST_FOLDER;
            use areka_ghost::catalog_roots::{find_ghost, same_folder_name, same_root};
            match find_ghost(roots, DEFAULT_GHOST_FOLDER) {
                None => Err(LastResortMiss::NoDefaultGhost),
                Some(default) => {
                    let is_default = match &booting.folder {
                        Some(folder) => same_folder_name(folder, DEFAULT_GHOST_FOLDER),
                        None => same_root(&booting.dir, &default.dir),
                    };
                    if is_default {
                        Err(LastResortMiss::BootingIsDefault)
                    } else {
                        resolve_balloon_for_ghost(roots, &default.dir, pick)
                            .map(|d| BalloonDecision {
                                route: BalloonRoute::DefaultGhost,
                                ..d
                            })
                            .map_err(|_| LastResortMiss::DefaultGhostUnresolved)
                    }
                }
            }
        }
    };
    match decided {
        Ok(decision) => {
            tracing::warn!(
                event = "last_resort_balloon_used",
                ghost = %ghost_dir.display(),
                route = ?decision.route,
                dir = %decision.dir.display(),
                balloon_store = %crate::boot_resolve::joined(&balloon_stores),
                "起こすゴーストのバルーンの候補が無いので、最後の段のバルーンで起こします"
            );
            Ok(decision)
        }
        Err(miss) => Err(BalloonUnresolved {
            balloon_stores,
            miss,
        }),
    }
}

// ---------------------------------------------------------------------------
// Ghost Wiring
// ---------------------------------------------------------------------------

/// 実行ファイル隣接の SHIORI の helper を置いたフォルダを解決する。
///
/// 起動した exe の本当の場所（`exe_location`）の親ディレクトリを返す（ファイル名は `HelperSet::in_dir` が決める）。
/// `current_exe()` が失敗した場合は `"."` を親ディレクトリ扱いにフォールバックする——`boot` 呼び出し
/// 自体はどのみち非致命として扱われるため、ここで panic/Err 伝播する必要はない。
pub fn default_helper_dir() -> std::path::PathBuf {
    exe_location()
        .and_then(std::path::Path::parent)
        .unwrap_or(std::path::Path::new("."))
        .to_path_buf()
}

/// App スコープの sylphya profile root を解決する。
///
/// - 環境変数 `AREKA_PROFILE_DIR` が設定されていればそのパスを採用する。
/// - 未設定でプロセスの形に書ける根が在れば `<書ける根>\profile\areka`（`areka_user_data::app_profile_dir`）。
/// - 無ければ実行ファイル隣接の `profile/areka/`（起動した exe の本当の場所（`exe_location`）の親ディレクトリ／
///   `current_exe()` 失敗時は `"."` へフォールバック）。
///
/// App スコープはマウント解決に現れない（ghost/shell スコープは `<shiori.dir>`／`<shell.dir>` から
/// ghost が導く）ため、bin が本関数で供給して `GhostBootOptions.app_profile_dir` へ渡す。
///
/// 読み取りだけの走りでは 1 回の走りに 1 度だけ決めて覚える
/// （呼び手は 1 回の走りで 3 か所以上・別の areka が途中で写しを終えても置き場が変わらないため）。
pub fn default_app_profile_dir() -> std::path::PathBuf {
    static READONLY_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    let readonly = crate::readonly::is_on();
    let decide = || {
        app_profile_dir_for(
            readonly,
            std::env::var_os(areka_user_data::PROFILE_DIR_ENV).as_deref(),
            crate::roots::user_root::layout(),
            exe_location().and_then(std::path::Path::parent),
        )
    };
    if readonly {
        remembered(&READONLY_DIR, decide)
    } else {
        decide()
    }
}

/// [`default_app_profile_dir`] の選び分け（旗を引数で受ける）。共有の決め方: env → 書ける根 →
/// 実行ファイルの隣。読み取りだけなら写す元をそのまま読む `readonly_app_profile_dir`。
pub(crate) fn app_profile_dir_for(
    readonly: bool,
    profile_env: Option<&std::ffi::OsStr>,
    layout: &areka_user_data::Layout,
    exe_dir: Option<&std::path::Path>,
) -> std::path::PathBuf {
    let dir = if readonly {
        areka_user_data::readonly_app_profile_dir(profile_env, layout, exe_dir)
    } else {
        areka_user_data::app_profile_dir(profile_env, layout, exe_dir)
    };
    // 決まらない（実行ファイルの場所が取れない）ときは `"."` の下。
    dir.unwrap_or_else(|| areka_user_data::profile_areka_root(std::path::Path::new(".")))
}

/// 覚える所: 初めの 1 回だけ `decide` を呼び、後は覚えた値を返す（試験は自分の `OnceLock` を渡す）。
pub(crate) fn remembered(
    cell: &std::sync::OnceLock<std::path::PathBuf>,
    decide: impl FnOnce() -> std::path::PathBuf,
) -> std::path::PathBuf {
    cell.get_or_init(decide).clone()
}

/// `ghost_root`／helper パスから `GhostBootOptions` を組み立てる純粋ヘルパ。strict の判定・既定の文字コード（`Ansi`）・
/// システム変数の結線は窓の在る起動と同じ [`runtime_boot_options`](crate::runtime_boot::runtime_boot_options)
/// が決める。ここで決めるのは次の 3 つだけ。
///
/// - `shiori`: `shiori_wiring_for(modules, helper_dir)`（「読む」は実行ファイル隣接の helper・本番結線、「読まない」は差し替え口）。
/// - `sinks`: 可変長 sink 列を `vec![LogSink, DiscardSink]` で埋める。broadcast で
///   全 cue は登録された全 sink へ配られるため、両スロットを `LogSink` にすると 1 cue が 2 回ログ
///   される。記録 sink を **1 本（`LogSink`）だけ**にし、もう一方を破棄専用の
///   `DiscardSink` で埋めることで cue ごと 1 回ログへ正す。パラレルの流れの sink は、当てる窓が無いので空。
/// - `ticker`: `TickerMode::Real` を既定 `TickerConfig`（`base_interval=50ms`／
///   `kanade_interval=1000ms`／実クロック `dola::now`）で駆動する。
///
/// `app_profile_dir`（App スコープの sylphya profile root）は呼び手が渡す（本番の fallback の腕は結線の
/// 入力の置き場＝`default_app_profile_dir()`）。ここで本物の環境から決めないので、テストが書ける根の
/// 形を作らない。
pub fn ghost_boot_options(
    ghost_root: std::path::PathBuf,
    helper_dir: std::path::PathBuf,
    app_profile_dir: Option<std::path::PathBuf>,
    modules: crate::boot_request::ModulePolicy,
) -> areka_ghost::GhostBootOptions {
    crate::runtime_boot::runtime_boot_options(
        ghost_root,
        shiori_wiring_for(modules, helper_dir),
        vec![
            Box::new(areka_ghost::sink::LogSink::new()),
            Box::new(areka_ghost::sink::DiscardSink::new()),
        ],
        Vec::new(),
        app_profile_dir,
        areka_ghost::TickerMode::Real(Default::default()),
    )
}

/// SHIORI の読み方の指定から結線を決める純粋な口。「読む」は今の補助のプロセス
/// （`Helper { helper_dir }`）、「読まない」は何を聞かれても中身なしで答える差し替え口
/// （`Custom(empty_connect())`）。倒れ先の [`ghost_boot_options`] と結線ありの起動の両方が使う。
pub fn shiori_wiring_for(
    modules: crate::boot_request::ModulePolicy,
    helper_dir: std::path::PathBuf,
) -> areka_ghost::ShioriWiring {
    match modules {
        crate::boot_request::ModulePolicy::Load => areka_ghost::ShioriWiring::Helper { helper_dir },
        crate::boot_request::ModulePolicy::Skip => {
            areka_ghost::ShioriWiring::Custom(Box::new(areka_ghost::shiori_wiring::empty_connect()))
        }
    }
}

/// `GhostBootError` を「起点不在（良性・`warn!` どまり）」と「それ以外（予期しない・`error!`）」
/// へ分類する純粋関数。
///
/// 起動前の解決（`install::startup::resolve_boot`）が `ghost/master/descript.txt` の実在を確かめてから
/// boot するので、ここでの `MountError::StartPointMissing` は解決後の消失（起動中の削除等）に
/// 限られる。分類は `ghost_session` の起動が使う。読取不能
/// （`StartPointUnreadable`）・shell 不在（`ShellDirMissing`）・将来追加される
/// `#[non_exhaustive]` variant は、真に予期しない I/O 問題として区別する。
///
/// `pub(crate)`: 窓の在る起動（`areka_session::runtime_boot::boot_runtime`）も boot 失敗（`GhostBootError`）を
/// 同じ方針（起点不在＝良性 `warn!`・他＝`error!`）で分類するため再利用する。
pub(crate) fn is_benign_boot_error(err: &areka_ghost::GhostBootError) -> bool {
    match err {
        areka_ghost::GhostBootError::Mount(
            areka_parsers::package::MountError::StartPointMissing { .. },
        ) => true,
        _ => false,
    }
}

#[cfg(test)]
#[path = "boot_config_exe_link_tests.rs"]
mod exe_link_tests;

#[cfg(test)]
#[path = "boot_config_readonly_tests.rs"]
mod readonly_tests;

#[cfg(test)]
#[path = "boot_config_balloon_tests.rs"]
mod balloon_tests;

#[cfg(test)]
#[path = "boot_config_roots_tests.rs"]
mod roots_tests;

#[cfg(test)]
#[path = "boot_config_guard_tests.rs"]
mod guard_tests;

#[cfg(test)]
#[path = "boot_config_last_resort_tests.rs"]
mod last_resort_tests;

/// ghost 結線ヘルパの headless 単体テスト。
///
/// `areka_ghost::boot`／`GhostRuntime::shutdown` 自体は実 I/O・実スレッドを伴うため、
/// ここでは純粋な組み立て・分類ロジック（`default_helper_dir`／`ghost_boot_options`／
/// `is_benign_boot_error`）だけを headless に検証する。実際の boot→shutdown 一巡は
/// 既存の実プロセス smoke テスト（`crates/areka/tests/smoke_boot_loop_exit.rs`）が証明する。
#[cfg(test)]
#[path = "boot_config_ghost_wiring_tests.rs"]
mod ghost_wiring_tests;
