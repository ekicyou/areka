//! 相手のシェル 1 つの読み（定義・別名・絵の一覧・`descript.txt` のうち使う値）。

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use areka_emo_atlas::UseSelfAlpha;
use areka_emo_compose::fold::MAX_COPIED_LINES;
use areka_emo_compose::{AssetColorSpace, ElementKind, EmoWorld};
use areka_parsers::charset::{DefaultEncoding, decode};
use areka_parsers::kv::parse_kv;
use areka_parsers::package::{BindGroupDefaults, points_outside, read_bindgroup_defaults_quiet};
use areka_parsers::shell::{
    AliasFile, AliasOwner, Animation, Collision, CollisionShape, Element, ElementLine, FileIssue,
    KeyframeBlock, KeyframeText, LentText, PatternWord, Shell, ShellIssue, ShellText,
    parse_alias_file, pattern_word, split_lent_picture,
};

use super::copy::{dress_numbers, own_lines};
use crate::asset_space::ASSET_SPACE_KEY;
use crate::load_records::LoadRecords;
use crate::scale::DEFAULT_AUTHOR_DPI;
use crate::shell_target::alias_file::{ALIAS_TXT, prepend_aliases};
use crate::shell_target::digit_image::{digit_images, resolve_digit_images};
use crate::shell_target::issue_log::undrawn_elements;
use crate::shell_target::surfaces_files::{ReadFiles, read_surfaces_files};
use crate::shell_target::{
    DESCRIPT_TXT, ShellLoadError, SurfaceImageSelection, list_file_names, select_surface_images,
};

/// 読んだ相手のフォルダ 1 つ。
pub(crate) struct ReadShell {
    pub dir: PathBuf,
    /// 読んだ surfaces のファイルと、開けずに飛ばしたもの。
    pub files: ReadFiles,
    /// `alias.txt` の別名を先頭へ混ぜ、数字だけの `element` の欄を決め、フォルダの外を指す絵を除いた定義。
    pub shell: Shell,
    /// 相手がさらに借りる書き方。別名の添字は `shell.aliases` に合わせてある。
    pub lent: LentText,
    /// キーフレームに関わる行の転記。`shell` から除いた絵の行は、こちらからも除いてある。
    pub keyframes: KeyframeText,
    /// 番号 → `surface<番号>.png` のファイル名。
    pub images: BTreeMap<u32, String>,
    /// 同じ番号に複数の絵が在ったもの（番号, 採った名前, 使わなかった名前）。
    pub duplicates: Vec<(u32, String, Vec<String>)>,
    /// 番号が大きすぎて使わない絵の名前。
    pub overflow: Vec<String>,
    /// サーフェスを先に読んだので使わなかった、`element` の数字と同じ名前の絵。
    pub shadowed: BTreeSet<String>,
    /// 在るサーフェス → その `element` と `pattern` が指すサーフェス（無い番号も含む）。
    pub uses: BTreeMap<u32, BTreeSet<u32>>,
    /// 在るサーフェス → その `element` の欄のうち、別のシェルを指す `シェル:名前`。
    pub lent_fields: BTreeMap<u32, Vec<String>>,
    /// 数字だけの名前の画像（数字列 → ファイル名）。
    pub digit_images: BTreeMap<String, String>,
    /// 在るサーフェスと、そのコマが指す無いサーフェスの組。
    pub dangling: BTreeSet<(u32, u32)>,
    /// 描けない描画メソッドの `element` の行。
    pub undrawn: Vec<ElementLine>,
    /// フォルダの外を指すので除いた絵の、書かれたパス。
    pub outside: BTreeSet<String>,
    /// surfaces のファイルの崩れ（番号は `files.names` の位置）。
    pub issues: Vec<FileIssue>,
    /// `alias.txt` の崩れ。
    pub alias_issues: Vec<ShellIssue>,
    pub use_self_alpha: UseSelfAlpha,
    pub asset_space: AssetColorSpace,
    /// `seriko.dpi`（書かれていないか読めなければ既定）。
    pub dpi: u16,
    pub binds: BindGroupDefaults,
    /// `descript.txt` の、値か鍵が読めなかった行（使う設定と着せ替えだけ）。
    pub unread_rows: Vec<String>,
    /// どの側から借りても借り口ごとに表へ入る行の数（サーフェス・借りる欄・見出しの行き先・側によらない別名とまとめ書き）。
    shared_rows: usize,
    /// 側 → その側の借り口だけが表へ入れる行の数（別名・まとめ書き・着せ替え）。
    side_rows: BTreeMap<u32, usize>,
    /// サーフェスの表を組むときに番号ごとに写した行の数。
    pub lines: usize,
}

impl ReadShell {
    /// `side` を借りる借り口 1 つの表へ入る行の数。
    pub fn rows(&self, side: u32) -> usize {
        self.shared_rows + self.side_rows.get(&side).copied().unwrap_or(0)
    }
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
    let SurfaceImageSelection {
        images,
        duplicates,
        overflow,
    } = select_surface_images(&names);
    let (files, text) = read_surfaces_files(dir, &names).map_err(|failed| match failed {
        ShellLoadError::Read { path, source } => unreadable(&path, source),
        other => unreadable(dir, Error::other(other)),
    })?;
    let ShellText {
        mut shell,
        mut lent,
        mut issues,
        undrawn,
        image_elements,
        // 箱・カーソル・ツールチップは相手から引き継がない。
        boxes: _,
        cursor_braces: _,
        tooltip_braces: _,
        mut keyframes,
    } = text;
    let AliasFile {
        aliases,
        issues: alias_issues,
    } = parse_alias_file(&text_of(ALIAS_TXT)?);
    let descript = text_of(DESCRIPT_TXT)?;

    prepend_aliases(&mut shell, &mut lent, aliases);
    let shadowed = resolve_digit_images(&mut shell, &mut issues, &names, &images);
    let outside = drop_outside_pictures(&mut shell, &mut keyframes);
    let use_self_alpha = crate::self_alpha::read_use_self_alpha(
        "shell",
        SELF_ALPHA_KEY,
        dir,
        Some(&descript),
        LoadRecords::Quiet,
    );
    let asset_space =
        crate::asset_space::read_asset_space(dir, Some(&descript), LoadRecords::Quiet);
    let (binds, bind_rows) = read_bindgroup_defaults_quiet(dir, DefaultEncoding::Ansi);
    let mut unread_rows = unread_settings(&descript, use_self_alpha, asset_space);
    unread_rows.extend(bind_rows);
    let lines = own_lines(&shell, MAX_COPIED_LINES);
    let world = EmoWorld::build_with_images_quiet(&shell, &images);
    let uses = surface_uses(&world);
    let lent_fields = lent_fields(&world);
    let fields = lent_fields.values().map(Vec::len);
    let headings = lent.overrides.iter().map(|o| o.targets.len());
    // 借りる欄と見出しの行き先は、側ごとに名前から引いて残すので、ほかの行の 4 倍ほどかかる。
    let mut shared_rows = uses.len() + 4 * fields.chain(headings).sum::<usize>();
    let mut side_rows: BTreeMap<u32, usize> = BTreeMap::new();
    let plain = shell.aliases.iter().map(|a| (a.owner, 1 + a.ids.len()));
    let mixed = lent.aliases.iter();
    let mixed = mixed.map(|a| (shell.aliases[a.alias].owner, a.targets.len()));
    let bulks = lent.bulks.iter().map(|b| (b.owner, 1));
    let dresses = binds.iter();
    let dresses = dresses.map(|(&side, b)| (AliasOwner::Character(side), dress_numbers(b).count()));
    for (owner, rows) in plain.chain(mixed).chain(bulks).chain(dresses) {
        *match owner {
            AliasOwner::Character(side) => side_rows.entry(side).or_default(),
            _ => &mut shared_rows,
        } += rows;
    }

    Ok(ReadShell {
        dir: dir.to_path_buf(),
        files,
        uses,
        lent_fields,
        digit_images: digit_images(&names),
        dangling: world.dangling_pattern_targets(),
        undrawn: undrawn_elements(undrawn, image_elements),
        shell,
        lent,
        keyframes,
        images,
        duplicates,
        overflow,
        shadowed,
        outside,
        issues,
        alias_issues,
        use_self_alpha,
        asset_space,
        dpi: author_dpi(&descript),
        binds,
        unread_rows,
        shared_rows,
        side_rows,
        lines,
    })
}

const SELF_ALPHA_KEY: &str = "seriko.use_self_alpha";
const DPI_KEY: &str = "seriko.dpi";

/// `descript.txt` の `seriko.dpi`（書かれていないか読めなければ既定）。
pub(crate) fn author_dpi(descript: &str) -> u16 {
    parse_kv(descript)
        .get(DPI_KEY)
        .and_then(|value| parse_dpi(value))
        .unwrap_or(DEFAULT_AUTHOR_DPI)
}

fn parse_dpi(value: &str) -> Option<u16> {
    value.parse().ok().filter(|&dpi| dpi != 0)
}

/// 書かれているのに値が読めず、既定として扱う設定の行。
fn unread_settings(descript: &str, alpha: UseSelfAlpha, space: AssetColorSpace) -> Vec<String> {
    let rows = parse_kv(descript);
    let unread = |key: &str, is_read: &dyn Fn(&str) -> bool| {
        let value = rows.get(key).filter(|value| !is_read(value))?;
        Some(format!("{key},{value}"))
    };
    let settings = [
        unread(SELF_ALPHA_KEY, &|_| alpha != UseSelfAlpha::Undeclared),
        unread(ASSET_SPACE_KEY, &|value| {
            space != AssetColorSpace::Srgb || value.trim().eq_ignore_ascii_case("srgb")
        }),
        unread(DPI_KEY, &|value| parse_dpi(value).is_some()),
    ];
    settings.into_iter().flatten().collect()
}

/// フォルダの外を指す絵の行を定義と転記から除き、書かれたパスを返す。別のシェルを指す欄は、相手を探すときに調べる。
fn drop_outside_pictures(shell: &mut Shell, keyframes: &mut KeyframeText) -> BTreeSet<String> {
    let mut outside = BTreeSet::new();
    for (at, brace) in shell.surfaces.iter_mut().enumerate() {
        drop_outside_rows(
            &mut brace.elements,
            &mut brace.collisions,
            &mut brace.animations,
            keyframes.surfaces.get_mut(&at),
            &mut outside,
        );
    }
    for (at, brace) in shell.appends.iter_mut().enumerate() {
        drop_outside_rows(
            &mut brace.elements,
            &mut brace.collisions,
            &mut brace.animations,
            keyframes.appends.get_mut(&at),
            &mut outside,
        );
    }
    outside
}

fn drop_outside_rows(
    elements: &mut Vec<Element>,
    collisions: &mut Vec<Collision>,
    animations: &mut [Animation],
    mut keyframes: Option<&mut KeyframeBlock>,
    outside: &mut BTreeSet<String>,
) {
    let mut inside = |path: &str| {
        let out = points_outside(path);
        if out {
            outside.insert(path.to_owned());
        }
        !out
    };
    // 番号ごとの、残した行の数。
    let mut kept: BTreeMap<u32, u32> = BTreeMap::new();
    elements.retain(|e| {
        let path = e.path.as_str();
        let nth = kept.entry(e.layer).or_default();
        let keep = split_lent_picture(path).is_some() || inside(path);
        if keep {
            *nth += 1;
        } else if let Some(keyframes) = &mut keyframes {
            keyframes.drop_element(e.layer, *nth);
        }
        keep
    });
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

fn lent_fields(world: &EmoWorld) -> BTreeMap<u32, Vec<String>> {
    let fields_of = |id| {
        let elements = world.surface(id)?.elements.iter();
        let fields = elements.map(|e| e.path.as_str());
        let fields: Vec<_> = fields
            .filter(|field| split_lent_picture(field).is_some())
            .map(str::to_string)
            .collect();
        (!fields.is_empty()).then_some((id, fields))
    };
    world.surface_ids().filter_map(fields_of).collect()
}

#[cfg(test)]
#[path = "shell_weave_read_tests.rs"]
mod tests;
