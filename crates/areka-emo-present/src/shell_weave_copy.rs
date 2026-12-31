//! たどったサーフェスに番号を割り当て、1 つのシェルへ写す。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_atlas::SetId;
use areka_emo_compose::fold::{MAX_COPIED_LINES, body_lines, expand_targets};
use areka_emo_compose::keyframe::{CopiedBraces, CopiedFrom};
use areka_emo_compose::{ElementKind, EmoWorld, element_kind};
use areka_parsers::package::{BindGroupDefaults, ScopeBinds};
use areka_parsers::shell::{
    AliasOwner, AliasTarget, Animation, AppendTarget, Collision, CollisionShape, DefRef, Element,
    ElementPath, LenderId, LentText, PatternWord, PointHost, Shell, Surface, SurfaceAppend,
    pattern_word, split_lent_picture,
};

use super::number::{Numbered, Taken, assign};
use super::overrides::{LentRow, LentRows, OverrideNote, Overrides, brace_key};
use super::picture::{LentClip, rewrite_own};
use super::{Side, Traced};
use crate::shell_target::base_image_surface;

/// 合成シェル自身の定義。
pub(crate) struct OwnShell<'a> {
    pub shell: Shell,
    /// 別名の添字は `shell.aliases` に合わせてある。
    pub lent: &'a LentText,
    pub images: &'a BTreeMap<u32, String>,
    pub binds: &'a BindGroupDefaults,
}

/// 借りたサーフェスを写したシェル。
pub(crate) struct Copied {
    /// 自前の定義の前に、相手のブレスを番号ごとに置いたもの。自前の別名の候補は埋めてある。
    pub shell: Shell,
    /// 自前のサーフェスの番号（絵だけのものも含む）。
    pub own: BTreeSet<u32>,
    /// `numbers` は写したサーフェスだけを持つ。
    pub numbered: Numbered,
    /// 写す行の上限に収まらず断ったサーフェス。
    pub over_lines: Vec<(LenderId, u32)>,
    /// 自前の `surfaces`・`appends` の数（写したブレスはその後ろに並ぶ）。
    pub own_braces: (usize, usize),
    /// `surfaces`、`appends` の順に並べた、ブレスごとの書いたシェルの借り口。
    pub writers: Vec<LenderId>,
    /// 写したブレスが、書いたシェルのどこに在ったか。
    pub copied_from: CopiedBraces,
    /// 借りたサーフェスに上書きで足したアニメーション（サーフェスの番号, アニメーションの番号）→ 足したシェルの借り口。
    pub animation_writers: BTreeMap<(u32, u32), LenderId>,
    /// 当てられなかった上書き。
    pub override_notes: Vec<OverrideNote>,
    /// 自前の行が切り抜く、相手の画像。
    pub own_clips: Vec<LentClip>,
    /// どのサーフェスにも無い番号。写していないサーフェスの代わりに指す。
    pub nowhere: u32,
}

/// たどったサーフェスに番号を割り当て、1 つのシェルへ写す。
pub(crate) fn copy_borrowed(own: OwnShell<'_>, traced: &Traced) -> Copied {
    copy_within(own, traced, MAX_COPIED_LINES)
}

fn copy_within(own: OwnShell<'_>, traced: &Traced, limit: usize) -> Copied {
    let OwnShell {
        mut shell,
        lent,
        images,
        binds,
    } = own;
    let mut own: BTreeSet<u32> = EmoWorld::build_with_images_quiet(&shell, images)
        .surface_ids()
        .collect();
    let lenders: Vec<Taken> = traced
        .lenders
        .iter()
        .map(|lender| {
            let Ok(borrowed) = &lender.found else {
                return Taken::default();
            };
            let binds = traced.shells[borrowed.shell].binds.get(&lender.side);
            Taken {
                surfaces: borrowed.used.clone(),
                dresses: binds.into_iter().flat_map(dress_numbers).collect(),
            }
        })
        .collect();
    let forbidden = forbidden_numbers(&own, &shell, lent, traced);
    let mut numbered = assign(&lenders, &forbidden, &own_dresses(&shell, binds));
    let assigned: BTreeSet<u32> = numbered.numbers.values().copied().collect();
    let nowhere = (0..=i32::MAX as u32)
        .rev()
        .find(|id| !forbidden.contains(id) && !assigned.contains(id))
        .unwrap_or(i32::MAX as u32);

    let own_braces = (shell.surfaces.len(), shell.appends.len());
    let mut overrides = Overrides::write(&mut shell, lent, traced, &numbered.numbers, limit);
    // ブレスを断ると、畳み込みに入る自前のブレスが、番号を集めたときと変わる。
    if overrides.emptied {
        let kept = shell.surfaces.iter();
        let kept = kept.flat_map(|s| expand_targets(&s.targets));
        let kept = kept.filter(|id| !assigned.contains(id));
        own = kept.chain(images.keys().copied()).collect();
    }
    let braces: Vec<_> = traced
        .shells
        .iter()
        .map(|read| braces_by_surface(&read.shell))
        .collect();
    let sources = |lender: LenderId, id: u32| {
        let borrowed = traced.lenders[lender.0 as usize - 1].found.as_ref().ok()?;
        let lent = traced.lent_rows.get(&(lender, id));
        let theirs = braces[borrowed.shell].get(&id);
        let theirs = theirs.filter(|_| !lent.is_some_and(|lent| lent.written.replaces));
        let theirs = theirs.into_iter().flatten().map(|&def| LentRow {
            writer: lender,
            shell: borrowed.shell,
            def,
        });
        let rows = theirs.chain(lent.into_iter().flat_map(LentRows::rows));
        let read = &traced.shells[borrowed.shell];
        Some(Source {
            image: read
                .images
                .get(&id)
                .filter(|_| !lent.is_some_and(|lent| lent.written.replaces)),
            rows: rows
                .map(|row| (&traced.shells[row.shell].shell, row))
                .collect(),
        })
    };
    let mut left = limit - own_lines(&shell, limit);
    let mut long: BTreeMap<(usize, Option<(bool, usize)>), usize> = BTreeMap::new();
    let mut over_lines = Vec::new();
    let mut refused = BTreeSet::new();
    numbered.numbers.retain(|&(lender, id), number| {
        let copied = sources(lender, id).filter(|_| !overrides.replaced.contains(number));
        let lines = copied.map_or(0, |source| {
            let head = head_brace(&source, id, false).map_or(0, |head| head.elements.len());
            let rows = source.rows.iter();
            rows.fold(head, |n, &(shell, row)| {
                let long = long.entry((row.shell, brace_key(row.def)));
                let long = *long.or_insert_with(|| long_lines(shell, row.def));
                // 空のブレスも、番号ごとに 1 つ写る。
                n.saturating_add(lines_of(shell, row.def).max(1) + long)
            })
        });
        let fits = lines <= left;
        if fits {
            left -= lines;
        } else {
            over_lines.push((lender, id));
            refused.insert(*number);
        }
        fits
    });
    overrides.forget(&mut shell, lent, &refused);
    let own_left = LinesLeft(limit);
    let rows = overrides.own_rows(&shell, traced, &numbered.numbers, own_left, |lender, id| {
        let source = sources(lender, id);
        let animations = source.iter().flat_map(Source::animations);
        animations.map(|(_, animation)| animation).collect()
    });

    let mut own_clips = Vec::new();
    for (at, brace) in shell.surfaces.iter_mut().enumerate() {
        let heading = || overrides.heading_of((true, at), &brace.targets);
        let numbers = &numbered.numbers;
        rewrite_own(
            &mut brace.elements,
            traced,
            numbers,
            heading,
            &mut own_clips,
        );
    }
    for (at, brace) in shell.appends.iter_mut().enumerate() {
        let heading = || overrides.heading_of((false, at), &brace.targets);
        let numbers = &numbered.numbers;
        rewrite_own(
            &mut brace.elements,
            traced,
            numbers,
            heading,
            &mut own_clips,
        );
    }

    let own_animations = rows.animations.into_iter();
    let mut animation_writers: BTreeMap<_, _> =
        own_animations.map(|at| (at, LenderId::default())).collect();
    let mut writers = Writers {
        surfaces: vec![LenderId::default(); own_braces.0],
        appends: vec![LenderId::default(); own_braces.1],
        copied_from: CopiedBraces::default(),
    };
    let mut definitions = Vec::new();
    for (&(lender, id), &number) in &numbered.numbers {
        let Some(source) = sources(lender, id) else {
            continue;
        };
        if overrides.replaced.contains(&number) {
            continue;
        }
        let mut present = BTreeSet::new();
        for (writer, animation) in source.animations() {
            if present.insert(animation) && writer != lender {
                animation_writers.insert((number, animation), writer);
            }
        }
        let head = head_brace(&source, id, rows.drawn.contains(&number));
        let renumber = |lender| Renumber {
            lender,
            traced,
            numbers: &numbered.numbers,
            nowhere,
        };
        copy_surface(
            &mut shell,
            &mut writers,
            &mut definitions,
            (head.map(|head| (lender, head)), &source.rows),
            number,
            renumber,
        );
    }
    shell.definitions.splice(0..0, definitions);
    fill_aliases(&mut shell, lent, &own, traced, &numbered.numbers);
    Copied {
        shell,
        own,
        numbered,
        over_lines,
        own_braces,
        writers: [writers.surfaces, writers.appends].concat(),
        copied_from: writers.copied_from,
        animation_writers,
        override_notes: overrides.notes,
        own_clips,
        nowhere,
    }
}

/// 借りたサーフェス 1 つの元。相手自身の行の後ろに、それを借りた相手が上書きした行が続く。
struct Source<'a> {
    /// `surface<番号>.png` のファイル名。上書きが置き換えていれば無い。
    image: Option<&'a String>,
    rows: Vec<SourceRow<'a>>,
}

/// 写す行と、それが入っている定義。
type SourceRow<'a> = (&'a Shell, LentRow);

impl Source<'_> {
    /// 書いた順の（書いたシェルの借り口, アニメーションの番号）。同じ番号の 2 つ目も入る。
    /// 番号のブレスも絵も無いうちの追記は、畳み込みが捨てるので入らない。
    fn animations(&self) -> impl Iterator<Item = (LenderId, u32)> + '_ {
        let early = |row: &LentRow| self.image.is_none() && !matches!(row.def, DefRef::Surface(_));
        let rows = self.rows.iter().skip_while(move |(_, row)| early(row));
        rows.flat_map(|(shell, row)| {
            let animations = animations_of(shell, row.def).iter();
            animations.map(|animation| (row.writer, animation.id))
        })
    }
}

/// ブレスごとの、書いたシェルの借り口（添字は `Shell` の並びと同じ）。
struct Writers {
    surfaces: Vec<LenderId>,
    appends: Vec<LenderId>,
    copied_from: CopiedBraces,
}

/// 相手のサーフェス 1 つを定義するブレスを `shell` へ写し、その並びを `definitions` の末尾へ足す。
fn copy_surface<'a>(
    shell: &mut Shell,
    writers: &mut Writers,
    definitions: &mut Vec<DefRef>,
    (head, rows): (Option<(LenderId, Surface)>, &[SourceRow<'_>]),
    number: u32,
    renumber: impl Fn(LenderId) -> Renumber<'a>,
) {
    let mut add = |writer, mut brace: Surface, from: Option<CopiedFrom>| {
        brace.targets = vec![AppendTarget::Single(number)];
        renumber(writer).lines(
            &mut brace.elements,
            &mut brace.collisions,
            &mut brace.animations,
        );
        let copied = from.map(|from| (shell.surfaces.len(), from));
        writers.copied_from.surfaces.extend(copied);
        shell.surfaces.push(brace);
        writers.surfaces.push(writer);
        DefRef::Surface(shell.surfaces.len() - 1)
    };
    definitions.extend(head.map(|(lender, head)| add(lender, head, None)));
    for &(from, row) in rows {
        let copied_from = |at| CopiedFrom {
            shell: SetId(row.shell as u32 + 1),
            at,
        };
        definitions.push(match row.def {
            // 見出しは写さない（番号の多い見出しを、番号の数だけ写すことになる）。
            DefRef::Surface(at) => {
                let brace = &from.surfaces[at];
                let brace = Surface {
                    targets: Vec::new(),
                    elements: brace.elements.clone(),
                    collisions: brace.collisions.clone(),
                    animations: brace.animations.clone(),
                };
                add(row.writer, brace, Some(copied_from(at)))
            }
            DefRef::Append(at) => {
                let brace = &from.appends[at];
                let mut brace = SurfaceAppend {
                    targets: vec![AppendTarget::Single(number)],
                    elements: brace.elements.clone(),
                    collisions: brace.collisions.clone(),
                    animations: brace.animations.clone(),
                };
                renumber(row.writer).lines(
                    &mut brace.elements,
                    &mut brace.collisions,
                    &mut brace.animations,
                );
                let copied = (shell.appends.len(), copied_from(at));
                writers.copied_from.appends.extend([copied]);
                shell.appends.push(brace);
                writers.appends.push(row.writer);
                DefRef::Append(shell.appends.len() - 1)
            }
            // 点は、すぐ前に写した持ち主のブレスに付ける。
            DefRef::OsuwariPoint { point, .. } => match definitions.last() {
                Some(&DefRef::Surface(at)) => DefRef::OsuwariPoint {
                    host: PointHost::Surface(at),
                    point,
                },
                Some(&DefRef::Append(at)) => DefRef::OsuwariPoint {
                    host: PointHost::Append(at),
                    point,
                },
                _ => continue,
            },
            _ => continue,
        });
    }
}

/// 借りたサーフェスに使えない番号: 自前の番号と、自前の表か `*` だけの鍵のまとめ書きで呼べる数字の鍵。
fn forbidden_numbers(
    own: &BTreeSet<u32>,
    shell: &Shell,
    lent: &LentText,
    traced: &Traced,
) -> BTreeSet<u32> {
    fn numeric_keys(shell: &Shell, seen: impl Fn(AliasOwner) -> bool) -> impl Iterator<Item = u32> {
        let rows = shell.aliases.iter().filter(move |row| seen(row.owner));
        rows.filter_map(|row| row.key.as_str().parse().ok())
    }
    let mut forbidden = own.clone();
    // 行の上限で畳み込みに入らなかったブレスも、`Overrides::write` の後には入りうる。
    forbidden.extend(
        shell
            .surfaces
            .iter()
            .flat_map(|s| expand_targets(&s.targets)),
    );
    forbidden.extend(numeric_keys(shell, |_| true));
    let borrower = (traced.own.clone(), 0);
    let bare = lent.bulks.iter().filter(|b| b.prefix.is_empty());
    let mut next: Vec<usize> = bare
        .filter_map(|b| traced.link(&borrower, &b.lender, b.side))
        .collect();
    let mut visited = BTreeSet::new();
    while let Some(at) = next.pop() {
        let lender = &traced.lenders[at];
        let Ok(borrowed) = &lender.found else {
            continue;
        };
        if !visited.insert(at) {
            continue;
        }
        let read = &traced.shells[borrowed.shell];
        forbidden.extend(read.uses.keys());
        forbidden.extend(numeric_keys(&read.shell, |owner| match owner {
            AliasOwner::Character(side) => side == lender.side,
            _ => true,
        }));
        next.extend(traced.passed_on(at));
    }
    forbidden
}

pub(super) fn dress_numbers(binds: &ScopeBinds) -> impl Iterator<Item = u32> {
    let named = binds.names.iter().map(|name| name.id);
    let on = binds.default_on.iter().copied();
    on.chain(named).chain(binds.hover.keys().copied())
}

/// 自前の着せ替えとアニメーションの番号。
fn own_dresses(shell: &Shell, binds: &BindGroupDefaults) -> BTreeSet<u32> {
    let surfaces = shell.surfaces.iter().flat_map(|s| &s.animations);
    let appends = shell.appends.iter().flat_map(|a| &a.animations);
    let animations = surfaces.chain(appends).map(|a| a.id);
    animations
        .chain(binds.values().flat_map(dress_numbers))
        .collect()
}

/// サーフェスの番号ごとの、効くブレスとお座り位置（書いた順）。
fn braces_by_surface(shell: &Shell) -> BTreeMap<u32, Vec<DefRef>> {
    let mut braces: BTreeMap<u32, Vec<DefRef>> = BTreeMap::new();
    for &def in &shell.definitions {
        for id in expand_targets(targets_of(shell, def)) {
            braces.entry(id).or_default().push(def);
        }
    }
    braces
}

/// お座り位置なら、それを書いたブレス。ほかはそのまま。
pub(super) fn brace_of(def: DefRef) -> DefRef {
    match def {
        DefRef::OsuwariPoint { host, .. } => match host {
            PointHost::Surface(at) => DefRef::Surface(at),
            PointHost::Append(at) => DefRef::Append(at),
        },
        _ => def,
    }
}

fn targets_of(shell: &Shell, def: DefRef) -> &[AppendTarget] {
    match brace_of(def) {
        DefRef::Surface(at) => &shell.surfaces[at].targets,
        DefRef::Append(at) => &shell.appends[at].targets,
        _ => &[],
    }
}

fn animations_of(shell: &Shell, def: DefRef) -> &[Animation] {
    match def {
        DefRef::Surface(at) => &shell.surfaces[at].animations,
        DefRef::Append(at) => &shell.appends[at].animations,
        _ => &[],
    }
}

/// ブレス 1 つが、番号 1 つにつき写す行の数。
pub(super) fn lines_of(shell: &Shell, def: DefRef) -> usize {
    match def {
        DefRef::Surface(at) => {
            let s = &shell.surfaces[at];
            body_lines(&s.elements, &s.collisions, &s.animations)
        }
        DefRef::Append(at) => {
            let a = &shell.appends[at];
            body_lines(&a.elements, &a.collisions, &a.animations)
        }
        _ => 0,
    }
}

/// ブレス 1 つの長い行の、行の上限に足して数える分。
pub(super) fn long_lines(shell: &Shell, def: DefRef) -> usize {
    let text = match def {
        DefRef::Surface(at) => {
            let s = &shell.surfaces[at];
            format!("{:?}", (&s.elements, &s.collisions, &s.animations))
        }
        DefRef::Append(at) => {
            let a = &shell.appends[at];
            format!("{:?}", (&a.elements, &a.collisions, &a.animations))
        }
        _ => return 0,
    };
    long_text(text.len(), lines_of(shell, def))
}

/// `lines` 行を書き出した `text` 字のうち、1 行 256 字を超えた分を 64 字ごとに 1 行と数える。
///
/// 数十 KB の名前や多角形も 1 行なので、行の数だけでは写す量を抑えられない。
pub(super) fn long_text(text: usize, lines: usize) -> usize {
    text.saturating_sub(256 * (lines + 1)) / 64
}

/// 写せる行の残り。入りきらないブレスは畳み込みが捨てる。
pub(super) struct LinesLeft(pub usize);

impl LinesLeft {
    /// `ids` 個の番号へ `lines` 行ずつ写すブレスが入るなら、その分を引く。
    pub(super) fn takes(&mut self, ids: usize, lines: usize) -> bool {
        let left = self.0.checked_sub(ids.saturating_mul(lines));
        self.0 = left.unwrap_or(self.0);
        left.is_some()
    }
}

/// 定義の全部が写す行の数。`limit` に入りきらないブレスは数えない。
pub(super) fn own_lines(shell: &Shell, limit: usize) -> usize {
    let mut left = LinesLeft(limit);
    for &def in &shell.definitions {
        let ids = expand_targets(targets_of(shell, def));
        left.takes(ids.len(), lines_of(shell, def));
    }
    limit - left.0
}

/// 絵の在るサーフェスの、相手のブレスの前に置くブレス。`element0` が在れば絵は入れない
/// （`own_drawn` は、自前の追記が書いているか）。
///
/// 絵の在る番号への `surface.append` は、番号のブレスより前に書いても効く。絵の一覧は写した先に
/// 無いので、代わりのブレスが要る。
fn head_brace(source: &Source<'_>, id: u32, own_drawn: bool) -> Option<Surface> {
    let mut head = base_image_surface(id, source.image?);
    let drawn = |&(shell, row): &SourceRow<'_>| match row.def {
        DefRef::Surface(at) => shell.surfaces[at].elements.iter().any(|e| e.layer == 0),
        DefRef::Append(at) => shell.appends[at].elements.iter().any(|e| e.layer == 0),
        _ => false,
    };
    if own_drawn || source.rows.iter().any(drawn) {
        let first = source.rows.first().map(|(_, row)| row.def);
        if matches!(first, Some(DefRef::Surface(_))) {
            return None;
        }
        head.elements.clear();
    }
    Some(head)
}

/// 借り口 1 つの行の、サーフェスの番号と絵の持ち主の書き換え。アニメーションの番号は変えない。
struct Renumber<'a> {
    lender: LenderId,
    traced: &'a Traced,
    numbers: &'a BTreeMap<(LenderId, u32), u32>,
    /// 写していないサーフェスを指す番号。どこにも無い番号なので、何も描かない。
    nowhere: u32,
}

impl Renumber<'_> {
    fn number(&self, id: u32) -> u32 {
        let number = self.numbers.get(&(self.lender, id));
        number.copied().unwrap_or(self.nowhere)
    }

    fn lines(
        &self,
        elements: &mut [Element],
        collisions: &mut [Collision],
        animations: &mut [Animation],
    ) {
        for element in elements {
            let field = element.path.as_str();
            if split_lent_picture(field).is_some() {
                element.path = self.traced.lent_path(self.lender, field, self.numbers);
                continue;
            }
            let path = match element_kind(&element.path) {
                ElementKind::Surface(id) => self.number(id).to_string(),
                _ => field.to_string(),
            };
            element.path = ElementPath::lent(path, self.lender);
        }
        for collision in collisions {
            if let CollisionShape::Region(region) = &mut collision.shape {
                region.file = ElementPath::lent(region.file.as_str().to_string(), self.lender);
            }
        }
        for pattern in animations.iter_mut().flat_map(|a| &mut a.patterns) {
            if pattern_word(pattern.method.as_str()) == PatternWord::Draw
                && let Ok(id) = u32::try_from(pattern.surface_id)
            {
                pattern.surface_id = self.number(id).into();
            }
        }
    }
}

/// 自前の別名の候補を、書いた順のまま、見つかったものだけにする。
fn fill_aliases(
    shell: &mut Shell,
    lent: &LentText,
    own: &BTreeSet<u32>,
    traced: &Traced,
    numbers: &BTreeMap<(LenderId, u32), u32>,
) {
    for row in &mut shell.aliases {
        row.ids.retain(|id| own.contains(id));
    }
    let borrower = (traced.own.clone(), 0);
    let own = |id| own.contains(&id).then_some(id);
    for row in &lent.aliases {
        shell.aliases[row.alias].ids = found_targets(&row.targets, &borrower, own, traced, numbers);
    }
}

/// `borrower` が書いた候補のうち、見つかったものの番号（書いた順）。`own` は `borrower` 自身の番号を引く。
pub(super) fn found_targets(
    targets: &[AliasTarget],
    borrower: &Side,
    own: impl Fn(u32) -> Option<u32>,
    traced: &Traced,
    numbers: &BTreeMap<(LenderId, u32), u32>,
) -> Vec<u32> {
    let found = targets.iter().filter_map(|target| match target {
        AliasTarget::Own(id) => own(*id),
        AliasTarget::Lent(to) => {
            let at = traced.link(borrower, &to.lender, to.side)?;
            numbers.get(&(LenderId(at as u32 + 1), to.id)).copied()
        }
    });
    found.collect()
}

#[cfg(test)]
#[path = "shell_weave_copy_tests.rs"]
mod tests;
