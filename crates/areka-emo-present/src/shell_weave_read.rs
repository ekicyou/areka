//! 相手のシェル 1 つの読み（定義・別名・絵の一覧・`descript.txt` のうち使う値）。

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use areka_emo_atlas::UseSelfAlpha;
use areka_emo_compose::{AssetColorSpace, ElementKind, EmoWorld};
use areka_parsers::charset::{DefaultEncoding, decode};
use areka_parsers::kv::parse_kv;
use areka_parsers::package::{BindGroupDefaults, points_outside, read_bindgroup_defaults};
use areka_parsers::shell::{
    AliasFile, CollisionShape, LentText, PatternWord, Shell, ShellIssue, ShellText,
    parse_alias_file, parse_all, pattern_word,
};

use crate::load_records::LoadRecords;
use crate::scale::DEFAULT_AUTHOR_DPI;
use crate::shell_target::alias_file::{ALIAS_TXT, prepend_aliases};
use crate::shell_target::digit_image::resolve_digit_images;
use crate::shell_target::{DESCRIPT_TXT, SURFACES_TXT, list_file_names, select_surface_images};

/// 読んだ相手のフォルダ 1 つ。
pub(crate) struct ReadShell {
    pub dir: PathBuf,
    /// `alias.txt` の別名を先頭へ混ぜ、数字だけの `element` の欄を決め、フォルダの外を指す絵を除いた定義。
    pub shell: Shell,
    /// 相手がさらに借りる書き方。別名の添字は `shell.aliases` に合わせてある。
    pub lent: LentText,
    /// 番号 → `surface<番号>.png` のファイル名。
    pub images: BTreeMap<u32, String>,
    /// 在るサーフェス → その `element` と `pattern` が指すサーフェス（無い番号も含む）。
    pub uses: BTreeMap<u32, BTreeSet<u32>>,
    /// フォルダの外を指すので除いた絵の、書かれたパス。
    #[allow(dead_code, reason = "相手ごとの記録がまだ読まない")]
    pub outside: BTreeSet<String>,
    /// `surfaces.txt` の崩れ。
    #[allow(dead_code, reason = "相手ごとの記録がまだ読まない")]
    pub issues: Vec<ShellIssue>,
    /// `alias.txt` の崩れ。
    #[allow(dead_code, reason = "相手ごとの記録がまだ読まない")]
    pub alias_issues: Vec<ShellIssue>,
    pub use_self_alpha: UseSelfAlpha,
    pub asset_space: AssetColorSpace,
    /// `seriko.dpi`（書かれていないか読めなければ既定）。
    #[allow(dead_code, reason = "相手ごとの記録がまだ読まない")]
    pub dpi: u16,
    pub binds: BindGroupDefaults,
}

/// 相手のフォルダのうち、読めなかったもの。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unreadable {
    pub path: PathBuf,
    pub error: String,
}

/// 相手のフォルダを読む。絵は開かない。`surfaces.txt` と `alias.txt` は無くてもよい。
pub(crate) fn read_shell(dir: &Path, records: LoadRecords) -> Result<ReadShell, Unreadable> {
    let unreadable = |path: &Path, error: Error| Unreadable {
        path: path.to_path_buf(),
        error: error.to_string(),
    };
    let text_of = |file: &str| {
        let path = dir.join(file);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(decode(&bytes, DefaultEncoding::Ansi)),
            Err(error) if error.kind() == ErrorKind::NotFound && file != DESCRIPT_TXT => {
                Ok(String::new())
            }
            Err(error) => Err(unreadable(&path, error)),
        }
    };
    let names = list_file_names(dir, records).map_err(|error| unreadable(dir, error))?;
    let images = select_surface_images(&names).images;
    let ShellText {
        mut shell,
        mut lent,
        mut issues,
        ..
    } = parse_all(&text_of(SURFACES_TXT)?);
    let AliasFile {
        aliases,
        issues: alias_issues,
    } = parse_alias_file(&text_of(ALIAS_TXT)?);
    let descript = text_of(DESCRIPT_TXT)?;

    prepend_aliases(&mut shell, &mut lent, aliases);
    resolve_digit_images(&mut shell, &mut issues, &names, &images);
    let outside = drop_outside_pictures(&mut shell);

    Ok(ReadShell {
        dir: dir.to_path_buf(),
        uses: surface_uses(&EmoWorld::build_with_images_quiet(&shell, &images)),
        shell,
        lent,
        images,
        outside,
        issues,
        alias_issues,
        use_self_alpha: crate::self_alpha::read_use_self_alpha(
            "shell",
            "seriko.use_self_alpha",
            dir,
            Some(&descript),
            LoadRecords::Quiet,
        ),
        asset_space: crate::asset_space::read_asset_space(dir, Some(&descript), LoadRecords::Quiet),
        dpi: parse_kv(&descript)
            .get("seriko.dpi")
            .and_then(|value| value.parse().ok())
            .filter(|&dpi| dpi != 0)
            .unwrap_or(DEFAULT_AUTHOR_DPI),
        binds: read_bindgroup_defaults(dir, DefaultEncoding::Ansi),
    })
}

/// フォルダの外を指す絵の行を定義から除き、書かれたパスを返す。
fn drop_outside_pictures(shell: &mut Shell) -> BTreeSet<String> {
    let mut outside = BTreeSet::new();
    let mut inside = |path: &str| {
        let out = points_outside(path);
        if out {
            outside.insert(path.to_owned());
        }
        !out
    };
    let surfaces = shell
        .surfaces
        .iter_mut()
        .map(|s| (&mut s.elements, &mut s.collisions, &mut s.animations));
    let appends = shell
        .appends
        .iter_mut()
        .map(|a| (&mut a.elements, &mut a.collisions, &mut a.animations));
    for (elements, collisions, animations) in surfaces.chain(appends) {
        elements.retain(|e| inside(e.path.as_str()));
        collisions.retain(|c| match &c.shape {
            CollisionShape::Region(region) => inside(region.file.as_str()),
            _ => true,
        });
        for animation in animations {
            animation.patterns.retain(|p| {
                pattern_word(p.method.as_str()) != PatternWord::Import || inside(&p.target)
            });
        }
    }
    outside
}

fn surface_uses(world: &EmoWorld) -> BTreeMap<u32, BTreeSet<u32>> {
    let uses_of = |id| {
        let master = world.surface(id)?;
        let nested = master.elements.iter().filter_map(|e| match e.kind {
            ElementKind::Surface(id) => Some(id),
            _ => None,
        });
        let drawn = master
            .animations
            .iter()
            .flat_map(|a| &a.patterns)
            .filter(|p| pattern_word(p.method.as_str()) == PatternWord::Draw)
            .filter_map(|p| u32::try_from(p.surface_id).ok());
        Some((id, nested.chain(drawn).collect()))
    };
    world.surface_ids().filter_map(uses_of).collect()
}

#[cfg(test)]
#[path = "shell_weave_read_tests.rs"]
mod tests;
