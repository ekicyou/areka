//! 借りる相手（ほかのシェル）を指す型と、`surfaces.txt` の別名の行・見出し・`element` の画像の欄にある借りる書き方の読み。

use super::decode::{Reading, alias_items, parse_target_element, read_target};
use super::model::{AliasOwner, AppendTarget, DefRef};
use crate::package::split_scope;

/// 借り口の番号。0 は合成シェル自身。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LenderId(pub u32);

/// `[ゴースト/]シェル`（書かれた綴り）。探せない綴りは作れない。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LenderName {
    ghost: Option<String>,
    shell: String,
}

/// `[ゴースト/]シェル:[側.]番号`（相手のサーフェス 1 つ）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LentSurface {
    pub lender: LenderName,
    /// 0＝sakura・1＝kero・2 以上＝`char*`。
    pub side: u32,
    pub id: u32,
}

/// 別名の行き先の候補 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AliasTarget {
    Own(u32),
    Lent(LentSurface),
}

/// 候補に相手を含む別名の行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LentAlias {
    /// `Shell.aliases` の添字。その `ids` には自前の番号だけが入っている。
    pub alias: usize,
    /// 書いた順の候補（自前の番号も含む）。
    pub targets: Vec<AliasTarget>,
}

/// まとめ書き 1 行（鍵と行き先の両方が `*` で終わる別名）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BulkAlias {
    /// この行の次に積まれる別名の、`Shell.aliases` の添字（別名の行との書いた順を比べる）。
    pub alias: usize,
    /// `Shared` か `Character`。
    pub owner: AliasOwner,
    /// 鍵の `*` より前の字。
    pub prefix: String,
    pub lender: LenderName,
    /// 0＝sakura・1＝kero・2 以上＝`char*`。
    pub side: u32,
}

/// 相手を指す見出しのブレス 1 つ。本体と自前の番号は `Shell` の `surfaces`・`appends` に在る。
#[derive(Clone, Debug, PartialEq)]
pub struct LentTargets {
    /// 見出しが在った文面の番号（渡した順・0 始まり）。
    pub file: usize,
    pub brace: DefRef,
    pub targets: Vec<(LenderName, AppendTarget)>,
}

/// 相手を借りる書き方を断った理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LentFault {
    /// 頭の無い `surface.alias` の、数字だけの鍵。
    NumericSharedKey,
    /// `*` の前が数字だけのまとめ書き。
    NumericBulkPrefix,
    /// 頭の無い `surface.alias` の、鍵が `*` だけのまとめ書き。
    BareSharedBulk,
    /// 相手の名前が絶対パス。
    AbsolutePath,
    /// 相手の名前が `..`（か `.`）を含む。
    RelativePath,
    /// 相手の名前に `/` が 2 つ以上ある。
    TooManySlashes,
    /// 見出しの番号に側が書かれている。
    SideInHeading,
    /// 見出しの語と相手の名前が、`,` でなく空白で区切られている。
    BlankInHeading,
    /// 相手だけを指す見出しのブレスに `name` が書かれている。
    NameOfLent,
    /// 相手の名前が空か、フォルダ名に使えない `\`・`:` を含む。`LentText.refused` には入らない（番号の崩れとして残す）。
    NotAName,
}

/// 断った行・行き先・見出し。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedLent {
    /// 書かれた字（行ごと断ったら行の全部、行き先か見出しの項目だけならその字）。
    pub text: String,
    pub fault: LentFault,
}

/// 相手を借りる書き方の読みの結果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LentText {
    /// 借りる書き方を 1 か所でも使ったか（断った書き方も数える）。
    pub uses_syntax: bool,
    pub aliases: Vec<LentAlias>,
    /// 書いた順。
    pub bulks: Vec<BulkAlias>,
    /// 相手を指す見出し（書いた順）。
    pub overrides: Vec<LentTargets>,
    pub refused: Vec<RefusedLent>,
}

impl LenderName {
    /// 書かれた綴りを分ける。探せない綴りは理由を返す。
    pub fn new(text: &str) -> Result<Self, LentFault> {
        if text.starts_with(['/', '\\']) || is_drive_path(text) {
            return Err(LentFault::AbsolutePath);
        }
        // Windows は名前の末尾の `.` と空白を落とすので、`.. ` も親のフォルダを指しうる。
        let climbs =
            |part: &str| part.contains('.') && part.chars().all(|c| matches!(c, '.' | ' '));
        if text.split(['/', '\\']).any(climbs) {
            return Err(LentFault::RelativePath);
        }
        let (ghost, shell) = match text.split_once('/') {
            Some((_, rest)) if rest.contains('/') => return Err(LentFault::TooManySlashes),
            Some((ghost, shell)) => (Some(ghost), shell),
            None => (None, text),
        };
        if text.contains(['\\', ':']) || shell.is_empty() || ghost.is_some_and(str::is_empty) {
            return Err(LentFault::NotAName);
        }
        Ok(Self {
            ghost: ghost.map(str::to_string),
            shell: shell.to_string(),
        })
    }

    /// 書かれたゴーストの名前（無ければ `None`）。
    pub fn ghost(&self) -> Option<&str> {
        self.ghost.as_deref()
    }

    /// 書かれたシェルの名前。
    pub fn shell(&self) -> &str {
        &self.shell
    }
}

fn is_drive_path(text: &str) -> bool {
    matches!(text.as_bytes(), [drive, b':', b'/' | b'\\', ..] if drive.is_ascii_alphabetic())
}

impl LentText {
    /// 別名の 1 行を読み、`Shell.aliases` の `index` 番目に積む自前の番号を返す。
    /// まとめ書きと断った行は積まないので `None`。
    pub(super) fn read_alias_row(
        &mut self,
        index: usize,
        owner: AliasOwner,
        fields: &[String],
        reading: &mut Reading,
    ) -> Option<Vec<u32>> {
        let key = fields.first().map(String::as_str).unwrap_or("");
        let value = fields.get(1).map(String::as_str).unwrap_or("");
        let shared = owner == AliasOwner::Shared;
        self.uses_syntax |= shared;
        if shared && is_digits(key) {
            self.refuse(fields.join(","), LentFault::NumericSharedKey);
            return None;
        }
        if let Some((prefix, lender, side)) = bulk_pair(key, value) {
            let fault = match lender {
                _ if is_digits(prefix) => LentFault::NumericBulkPrefix,
                _ if shared && prefix.is_empty() => LentFault::BareSharedBulk,
                Err(fault) => fault,
                Ok(lender) => {
                    self.uses_syntax = true;
                    self.bulks.push(BulkAlias {
                        alias: index,
                        owner,
                        prefix: prefix.to_string(),
                        lender,
                        side,
                    });
                    reading.unread_extras(fields);
                    return None;
                }
            };
            self.refuse(fields.join(","), fault);
            return None;
        }

        let mut ids = Vec::new();
        let mut targets = Vec::new();
        for item in alias_items(value) {
            if let Ok(id) = item.parse() {
                ids.push(id);
                targets.push(AliasTarget::Own(id));
                continue;
            }
            let numbered = split_lender(item).and_then(|(lender, side, number)| {
                Some((lender, side, number.trim().parse().ok()?))
            });
            match numbered {
                Some((Ok(lender), side, id)) => {
                    targets.push(AliasTarget::Lent(LentSurface { lender, side, id }));
                }
                Some((Err(fault), ..)) => self.refuse(item.to_string(), fault),
                None => reading.unreadable(item),
            }
        }
        if targets.len() > ids.len() {
            self.uses_syntax = true;
            self.aliases.push(LentAlias {
                alias: index,
                targets,
            });
        }
        Some(ids)
    }

    pub(super) fn refuse(&mut self, text: String, fault: LentFault) {
        self.uses_syntax = true;
        self.refused.push(RefusedLent { text, fault });
    }
}

type LenderRead = Result<LenderName, LentFault>;

/// まとめ書きの行なら、鍵の `*` より前の字と、相手・側。
fn bulk_pair<'a>(key: &'a str, value: &str) -> Option<(&'a str, LenderRead, u32)> {
    let prefix = key.strip_suffix('*')?;
    let mut items = alias_items(value);
    let (item, None) = (items.next()?, items.next()) else {
        return None;
    };
    let (lender, side, rest) = split_lender(item)?;
    (rest.trim() == "*").then_some((prefix, lender, side))
}

/// `[ゴースト/]シェル:残り` を分ける。`:` が無いか、相手の名前と読めなければ `None`。
fn split_name(item: &str) -> Option<(LenderRead, &str)> {
    let (lender, rest) = item.rsplit_once(':')?;
    let lender = LenderName::new(lender);
    (lender != Err(LentFault::NotAName)).then_some((lender, rest.trim()))
}

/// `[ゴースト/]シェル:[側.]残り` を分ける。
fn split_lender(item: &str) -> Option<(LenderRead, u32, &str)> {
    let (lender, rest) = split_name(item)?;
    let (side, rest) = split_scope(rest).unwrap_or((0, rest));
    Some((lender, side, rest))
}

/// `surface`・`surface.append` の見出しの番号を、自前の記述子と相手つきの記述子に分ける（展開しない）。
///
/// `first` は語の直後の字、`rest` は `,` で分けた後ろの欄。読めない欄は飛ばして崩れを積む。
pub(super) fn read_heading(
    first: &str,
    rest: &[String],
    reading: &mut Reading,
) -> (Vec<AppendTarget>, Vec<(LenderName, AppendTarget)>) {
    let (mut own, mut lent) = (Vec::new(), Vec::new());
    if first.contains(char::is_whitespace) && lent_target(first).is_some() {
        reading.refuse_heading();
        return (own, lent);
    }
    let lends = rest.iter().any(|field| lent_target(field).is_some());
    if lends {
        reading.mark_lent();
    }
    if !(first.is_empty() && lends) {
        own.extend(parse_target_element(first, reading));
    }
    for field in rest {
        match lent_target(field) {
            None => own.extend(parse_target_element(field, reading)),
            Some(Ok((lender, target))) if reading.admits(&target, field) => {
                lent.push((lender, target));
            }
            Some(Ok(_)) => {}
            Some(Err(fault)) => reading.refuse_lent(field, fault),
        }
    }
    (own, lent)
}

/// 見出しの 1 欄が相手を指すなら、相手と記述子か、断る理由。
fn lent_target(field: &str) -> Option<Result<(LenderName, AppendTarget), LentFault>> {
    let (lender, number) = split_name(field)?;
    let side = split_scope(number.strip_prefix('!').unwrap_or(number));
    let target = read_target(side.map_or(number, |(_, number)| number))?;
    Some(match (lender, side) {
        (Err(fault), _) => Err(fault),
        (Ok(_), Some(_)) => Err(LentFault::SideInHeading),
        (Ok(lender), None) => Ok((lender, target)),
    })
}

/// `element` の画像の欄の `[ゴースト/]シェル:画像` を、相手と画像の名前へ分ける。
/// ドライブで始まるパスと、相手を指さない欄は `None`。画像の名前の中身は調べない。
pub fn split_lent_picture(field: &str) -> Option<(Result<LenderName, LentFault>, &str)> {
    if is_drive_path(field) {
        return None;
    }
    split_name(field).filter(|(_, picture)| !picture.is_empty())
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}
