//! 意味層（Decode）— 構文トークン → 値正規化済み `Shell`（emo2 subset 限定）。
//!
//! Lexer（`lexer::lex`）が産んだ構文トークン列 `Vec<Token>` を消費し、シェルサーフェス
//! モデル `Shell` を組み立てる（依存方向 `model ← lexer ← decode`）。下流が再パース
//! 不要なのは、この層が値を decode しきるため。sakura 同様に `Result` を
//! 返さず・パニックせず・空入力で空を返す寛容決定的パスを採る。
//!
//! 入口は `decode_token`（`parse_all` が字句の列を登場順に 1 つずつ渡す）。読む途中の状態
//! （範囲の幅の合計・今の見出し・積んだ崩れ）は `Reading` が持つ。
//! - 閉じたブレス（`Token::Brace`）は見出しで振り分ける。優先順位は
//!   `descript` → `surface.alias` → キャラクターの別名 → `surface.append*` → `surfaceNNN` → 未知。
//!   alias／append は "surface" を含むので、`surfaceNNN` より**先**に判定する。
//! - descriptブレスとトップレベル行（`Token::TopLevel`）からは `animation-sort`／`collision-sort`
//!   だけを読む。charset・version など他の行は保持しない。
//! - `surfaceNNN`・`surface.append*` は見出しの記述子（`N,M`・`N-M`・`!N`）を `lender::read_heading` で
//!   展開せずに捕捉し、本体の element（`overlay`・`base`）・collision・animation を共有の
//!   `decode_elements`・`decode_collisions`・`decode_animations` で読む。
//! - `sakura.`・`kero.`・`char<N>.` の `surface.alias` と頭の無い `surface.alias` は `KEY,[id,...]` を持ち主つきの不透明キー＋順序付き ID へ写す（重複も保持）。
//!   ほかのシェルから借りる書き方は `lender` が読む。
//! - 読めない番号は 0 にせず飛ばして崩れ（`ShellIssue`）を積む。範囲の幅は
//!   シェル全体の合計に上限 `RANGE_WIDTH_CAP` をかける。崩れの知らせ
//!   （`Token::Unclosed`／`Token::Reopened`）は `parse_all` が写すので、ここでは読まない。
//! - surface と `surface.append` のお座り位置（`point.osuwaripos`）は、そのブレスの項目の直後に登場順の列へ積む。
//! - `collisionex*` は `collision*` と同じ並びへ書いた順に積み、読めない行は理由つきの崩れを積む。
//!   楕円・円・多角形・region も値にして並びへ入れる（崩れの記録は出さない）。
//! - それ以外のメソッド・interval の語・未知のブレスや行は、値にしないか原文のまま
//!   運び、走査を中断しない。

use std::collections::HashMap;

use super::animation_options::{AnimationOptionFault, read_option_line};
use super::element_method_words::is_image_element_method;
use super::element_options::read_options;
use super::interval::read_interval;
use super::legacy::{self, FormatSeen, LegacyKey};
use super::lender::{
    LenderName, LentFault, LentTargets, LentText, read_heading, split_lent_picture,
};
use super::lexer::{Token, heading_text};
use super::model::{
    AliasKey, AliasOwner, Animation, AppendTarget, Collision, CollisionBounds, CollisionExFault,
    CollisionName, CollisionRegion, CollisionShape, DefRef, DrawMethod, Element,
    ElementOptionFault, ElementOptions, ElementPath, Interval, Pattern, PointHost, RANGE_WIDTH_CAP,
    Shell, ShellIssue, SortOrder, SourceLine, Surface, SurfaceAlias, SurfaceAppend,
};
use super::osuwari_point::read_osuwari_point;
use super::pattern_wait::{WaitScale, read_wait};
use crate::package::split_scope;

/// 1 つのシェルを読む途中の状態: シェル全体の範囲の幅の合計・今のブレスの見出し・積んだ崩れ。
#[derive(Default)]
pub(crate) struct Reading {
    range_width: u64,
    /// 今の文面の番号（渡した順・0 始まり）。
    pub(super) file: usize,
    heading: String,
    pub(crate) issues: Vec<ShellIssue>,
    formats: FormatSeen,
    /// 今の文面が最後に書いた `animation-sort`（外の `None` は書いていない・内の `None` は空の値）。
    pub(super) animation_sort: Option<Option<SortOrder>>,
    option_lines: Vec<(u32, String, Vec<AnimationOptionFault>)>,
    /// ほかのシェルから借りる書き方の読み。`None` なら読まない（alias.txt）。
    pub(super) lent: Option<LentText>,
}

impl Reading {
    /// 借りる書き方も読む（surfaces.txt）。
    pub(super) fn with_lent() -> Self {
        Self {
            lent: Some(LentText::default()),
            ..Self::default()
        }
    }

    /// ブレスの見出しを崩れの名指しに使う原文として控える。
    pub(crate) fn begin(&mut self, header: &[String]) {
        self.heading = heading_text(header);
    }

    pub(super) fn unreadable(&mut self, text: &str) {
        let heading = self.heading.clone();
        let text = text.to_string();
        self.issues
            .push(ShellIssue::UnreadableNumber { heading, text });
    }

    /// 別名の値は欄 1 の `[id,...]` だけ。角括弧の無い `6,2106,2206` の 2 つ目より後は読まないので崩れに積む。
    pub(super) fn unread_extras(&mut self, fields: &[String]) {
        for extra in fields.iter().skip(2) {
            self.unreadable(extra);
        }
    }

    fn too_wide(&mut self, text: &str) {
        let heading = self.heading.clone();
        let text = text.to_string();
        self.issues.push(ShellIssue::RangeTooWide { heading, text });
    }

    /// 借りる書き方を使ったことを残す。
    pub(super) fn mark_lent(&mut self) {
        if let Some(lent) = &mut self.lent {
            lent.uses_syntax = true;
        }
    }

    pub(super) fn refuse_lent(&mut self, text: &str, fault: LentFault) {
        if let Some(lent) = &mut self.lent {
            lent.refuse(text.to_string(), fault);
        }
    }

    /// 今の見出しを丸ごと断る（語と相手の名前を空白で区切った見出し）。
    pub(super) fn refuse_heading(&mut self) {
        self.refuse_lent(&self.heading.clone(), LentFault::BlankInHeading);
    }

    fn override_lent(&mut self, brace: DefRef, targets: Vec<(LenderName, AppendTarget)>) {
        if let Some(lent) = &mut self.lent
            && !targets.is_empty()
        {
            lent.overrides.push(LentTargets {
                file: self.file,
                brace,
                targets,
            });
        }
    }

    /// 範囲の幅をシェル全体の合計に足す。上限を越える範囲は足さずに崩れを積み、`false` を返す。
    pub(super) fn admits(&mut self, target: &AppendTarget, field: &str) -> bool {
        if let AppendTarget::Range { start, end } = target {
            // 逆向きの範囲も同じ幅で数える（少なく見積もらない）。
            let width = u64::from(start.abs_diff(*end)) + 1;
            if self.range_width + width > RANGE_WIDTH_CAP {
                self.too_wide(field);
                return false;
            }
            self.range_width += width;
        }
        true
    }

    /// 文面の終わりに 1 回: 新旧の混在・版の宣言の食い違い・読めない宣言・知らない `animation-sort` を各 1 件まで積み、次の文面のために控えを空に戻す。
    pub(crate) fn finish(&mut self) {
        std::mem::take(&mut self.formats).finish(&mut self.issues);
        if let Some(Some(SortOrder::Other(value))) = self.animation_sort.take() {
            let value = value.to_string();
            self.issues.push(ShellIssue::UnknownAnimationSort { value });
        }
    }

    fn saw_legacy(&mut self, fields: &[String]) {
        self.formats.saw_legacy(&self.heading, fields);
    }

    fn saw_modern(&mut self, fields: &[String]) {
        self.formats.saw_modern(&self.heading, fields);
    }

    /// 今のブレスの見出しと `text` を名指す崩れを 1 件積む。
    pub(super) fn named(&mut self, issue: fn(String, String) -> ShellIssue, text: &str) {
        self.issues
            .push(issue(self.heading.clone(), text.to_string()));
    }

    fn option_line(
        &mut self,
        id: u32,
        fields: &[String],
        animations: &mut Vec<Animation>,
        slots: &mut HashMap<u32, usize>,
    ) {
        let text = fields.join(",");
        let line = SourceLine {
            heading: self.heading.clone(),
            text: text.clone(),
        };
        let read = read_option_line(fields, line);
        animation_slot(animations, slots, id).options = read.options;
        self.option_lines.push((id, text, read.faults));
    }

    /// ブレスの animation を読み終えた後に 1 回: 着せ替えの animation の `exclusive` を落とし、
    /// 理由のある option の行を 1 行 1 件積む。
    fn settle_option_lines(&mut self, animations: &mut [Animation]) {
        let mut lines = std::mem::take(&mut self.option_lines);
        let last: HashMap<u32, usize> = lines
            .iter()
            .enumerate()
            .map(|(at, (id, ..))| (*id, at))
            .collect();
        for animation in animations.iter_mut() {
            if let Some(&at) = last.get(&animation.id)
                && animation.interval.needs_bind()
                && animation.options.exclusive.take().is_some()
            {
                lines[at].2.push(AnimationOptionFault::ExclusiveOnBind);
            }
        }
        for (_, text, faults) in lines.into_iter().filter(|(.., f)| !f.is_empty()) {
            self.issues.push(ShellIssue::AnimationOption {
                heading: self.heading.clone(),
                text,
                faults: faults.into(),
            });
        }
    }

    fn collision_ex(&mut self, fields: &[String], fault: CollisionExFault) {
        let heading = self.heading.clone();
        let text = fields.join(",");
        self.issues.push(ShellIssue::CollisionEx {
            heading,
            text,
            fault,
        });
    }

    fn element_options(&mut self, element: &Element) {
        let reading = read_options(element.options.as_str());
        let path = element.path.as_str();
        // 入れ子の面の見分けは emo-compose の `element_kind` と同じ規則。`シェル:番号` も同じに見る。
        let number = match split_lent_picture(path) {
            Some((Ok(_), number)) => number,
            _ => path,
        };
        let nested = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        let nested_fault = (nested && reading.clip.is_some()).then(|| {
            (
                ElementOptionFault::NestedSurface,
                element.options.as_str().to_string(),
            )
        });
        // 入れ子の面は矩形を使わずに置くので、空の矩形の「描かない」は事実と合わない。
        let faults = reading
            .faults
            .into_iter()
            .filter(|(fault, _)| !(nested && *fault == ElementOptionFault::ClipEmpty));
        for (fault, text) in faults.chain(nested_fault) {
            self.issues.push(ShellIssue::ElementOption {
                heading: self.heading.clone(),
                element: element.layer,
                text,
                fault,
            });
        }
    }
}

/// 空の `Shell`（読み始め）。
pub(crate) fn empty_shell() -> Shell {
    Shell {
        surfaces: Vec::new(),
        appends: Vec::new(),
        aliases: Vec::new(),
        animation_sort: None,
        collision_sort: None,
        definitions: Vec::new(),
    }
}

/// 構文トークン列を値正規化済みの `Shell` へ写像する（テストの口・崩れは捨てる）。
#[cfg(test)]
pub(crate) fn decode(tokens: Vec<Token>) -> Shell {
    let mut shell = empty_shell();
    let mut reading = Reading::with_lent();
    for token in &tokens {
        decode_token(&mut shell, token, &mut reading);
    }
    shell
}

/// 構文トークン 1 つを `shell` へ写す（`parse_all` が登場順に呼ぶ）。
///
/// ブロックヘッダで振り分ける。charset は読み飛ばし保持しない。
/// 失敗しない（`Result` でない）。飛ばしたものは `reading` に崩れを積む。
pub(crate) fn decode_token(shell: &mut Shell, token: &Token, reading: &mut Reading) {
    match token {
        Token::Brace { header, body, .. } => {
            reading.begin(header);
            dispatch_block(shell, header, body, reading);
        }
        // `animation-sort`/`collision-sort` 以外（charset 行など）は保持しない。
        Token::TopLevel(fields) => decode_sort_key(shell, fields, reading),
        // 崩れの知らせは `parse_all` が `ShellIssue` へ写す（ここでは読まない）。
        Token::Unclosed { .. } | Token::Reopened { .. } | Token::Stray { .. } => {}
    }
}

/// ブレスの見出し（CSV フィールド列）でブロック種別を判定し振り分ける。
///
/// 優先順位は `descript` → `surface.alias` → キャラクターの別名 → `surface.append*` → `surfaceNNN` → 未知。
/// alias/append は "surface" を含むため plain `surfaceNNN` より先に判定する。
fn dispatch_block(
    shell: &mut Shell,
    header: &[String],
    body: &[Vec<String>],
    reading: &mut Reading,
) {
    let head = header.first().map(String::as_str).unwrap_or("");

    if head == "descript" {
        // 後の行が勝つ。`version` は新旧の控えへ渡し、ほかの行は保持しない。
        for fields in body {
            if fields.first().is_some_and(|key| key == "version") {
                reading.formats.declare(fields);
            }
            decode_sort_key(shell, fields, reading);
        }
        return;
    }
    if head == "surface.alias" {
        decode_alias_block(shell, body, AliasOwner::Shared, reading);
        return;
    }
    if let Some(owner) = alias_owner(head) {
        decode_alias_block(shell, body, owner, reading);
        return;
    }
    if head.starts_with("surface.append") {
        decode_append_block(shell, header, body, reading);
        return;
    }
    if let Some(header_number) = head.strip_prefix("surface") {
        let rest = header.get(1..).unwrap_or(&[]);
        let (targets, lent) = read_heading(header_number, rest, reading);
        if targets.is_empty() && lent.is_empty() {
            // 記述子が 1 つも残らないブレスは積まない。
            return;
        }
        let index = shell.surfaces.len();
        let lends = !lent.is_empty();
        reading.override_lent(DefRef::Surface(index), lent);
        shell.definitions.push(DefRef::Surface(index));
        // overlay・base 以外の element メソッド等は値にしない。
        shell.surfaces.push(Surface {
            targets,
            elements: decode_elements(body, reading),
            collisions: decode_collisions(body, reading),
            animations: decode_animations(body, reading),
        });
        push_osuwari_point(shell, PointHost::Surface(index), body, reading);
        decode_surface_names(shell, body, lends, reading);
    }

    // 未知ブロック（未対応ヘッダ）は何も積まない。
}

/// 本体行群の `elementN,<描画メソッド>,PATH,X,Y` を `Element` へ decode する。
///
/// - [`image_element_number`] が番号を返す行だけを扱う。ほかの行は値化せず読み飛ばす。
/// - 画像パス（field[2]）は無加工保持（区切り正規化なし）。
/// - element はレイヤインデックス昇順・安定ソート（同レイヤは出現順維持）。
fn decode_elements(body: &[Vec<String>], reading: &mut Reading) -> Vec<Element> {
    let mut elements: Vec<Element> = Vec::new();

    for fields in body {
        if let Some(number) = image_element_number(fields) {
            let layer = match number {
                Ok(layer) => layer,
                Err(key) => {
                    reading.unreadable(key);
                    continue;
                }
            };
            let element = Element {
                layer,
                path: ElementPath::new(field_string(fields, 2)),
                x: field_i64(fields, 3),
                y: field_i64(fields, 4),
                method: DrawMethod::new(field_string(fields, 1)),
                options: ElementOptions::new(fields.get(5..).unwrap_or_default().join(",")),
            };
            if split_lent_picture(element.path.as_str()).is_some() {
                reading.mark_lent();
            }
            reading.element_options(&element);
            elements.push(element);
        }
    }

    elements.sort_by_key(|e| e.layer);

    elements
}

/// 画像の element定義の行（第 2 欄が [`is_image_element_method`] で真）の番号。違う行は `None`、
/// 番号が読めない行は行の頭の欄を `Err` で返す。キーフレームの行の転記（`keyframe_lines.rs`）と共有する。
pub(super) fn image_element_number(fields: &[String]) -> Option<Result<u32, &str>> {
    let key = fields.first()?;
    let number = key.strip_prefix("element")?;
    is_image_element_method(fields.get(1)?).then(|| number.parse().map_err(|_| key.as_str()))
}

/// 箱の転記（`boxes.rs`）が拾う element定義の描画メソッドの語か（完全一致・`balloon`）。
/// 描けない行の転記（`undrawn.rs`）は、これと [`is_image_element_method`] のどちらも偽の行を拾う。
pub(super) fn is_box_element_method(word: &str) -> bool {
    word == "balloon"
}

/// 本体行群の `collisionN,始点X,始点Y,終点X,終点Y,ID` と `collisionexN,ID,タイプ,座標…` を
/// 書いた順に 1 つの `Collision` の並びへ decode する。
///
/// - `collision*` は ukadoc 順序 始点X/始点Y/終点X/終点Y ＝ left/top/right/bottom の矩形。
///   欠落・非数値は既定 0（パニックしない）。
/// - `collisionex*` は `collision` より先に見分け、`decode_collisionex_row` で読む。使えない行は
///   理由つきの崩れを積んで飛ばし、欄が多い行だけは前から使って崩れを積む。
/// - どちらも番号は数字だけの N。番号の無い・桁あふれは飛ばして崩れを積み、数字でない残りは黙って飛ばす。
fn decode_collisions(body: &[Vec<String>], reading: &mut Reading) -> Vec<Collision> {
    let mut collisions: Vec<Collision> = Vec::new();

    for fields in body {
        let key = fields.first().map(String::as_str).unwrap_or("");
        if let Some(rest) = key.strip_prefix("collisionex") {
            if !rest.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let Ok(index) = rest.parse::<u32>() else {
                reading.unreadable(&fields.join(","));
                continue;
            };
            match decode_collisionex_row(index, fields) {
                Ok((collision, fault)) => {
                    if let Some(fault) = fault {
                        reading.collision_ex(fields, fault);
                    }
                    collisions.push(collision);
                }
                Err(fault) => reading.collision_ex(fields, fault),
            }
        } else if let Some(rest) = key.strip_prefix("collision")
            && rest.chars().all(|c| c.is_ascii_digit())
        {
            // 番号の無い・桁あふれの番号は飛ばす。
            let Ok(index) = rest.parse::<u32>() else {
                reading.unreadable(key);
                continue;
            };
            collisions.push(Collision {
                index,
                shape: CollisionShape::Rect(CollisionBounds {
                    left: field_i64(fields, 1),
                    top: field_i64(fields, 2),
                    right: field_i64(fields, 3),
                    bottom: field_i64(fields, 4),
                }),
                name: CollisionName::new(field_string(fields, 5)),
            });
        }
    }

    collisions
}

/// collisionex の 1 行（番号は読めた後）を値にする。`Err` の行は並びに入れない。
/// `Ok((c, Some(ExtraFields)))` は「前から求める数だけを使ったうえで記録する」行。
///
/// 欄は 0＝`collisionexN`・1＝名前（書いたまま）・2＝形（大小文字を区別しない）・3 以降＝座標か region の欄。
/// 行末の空の欄 1 つは数える前に除く。
/// 1 行に複数の理由が当てはまっても理由は 1 つ。ファイルは開かない。
fn decode_collisionex_row(
    index: u32,
    fields: &[String],
) -> Result<(Collision, Option<CollisionExFault>), CollisionExFault> {
    let fields = match fields.split_last() {
        Some((last, head)) if last.is_empty() && !head.is_empty() => head,
        _ => fields,
    };
    let args = fields.get(3..).unwrap_or(&[]);
    let shape_name = field_string(fields, 2).to_ascii_lowercase();
    let (shape, used) = match shape_name.as_str() {
        "rect" | "ellipse" | "circle" | "polygon" => {
            let need = match shape_name.as_str() {
                "circle" => 3,
                "polygon" => 6,
                _ => 4,
            };
            if args.len() < need {
                return Err(CollisionExFault::MissingCoordinates);
            }
            // 多角形は全部の欄を使うので「欄が多い」は出ない。
            let used = if shape_name == "polygon" {
                if args.len() % 2 == 1 {
                    return Err(CollisionExFault::OddCoordinates);
                }
                args.len()
            } else {
                need
            };
            let v = args[..used]
                .iter()
                .map(|f| f.parse::<i64>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| CollisionExFault::NotInteger)?;
            let bounds = || CollisionBounds {
                left: v[0],
                top: v[1],
                right: v[2],
                bottom: v[3],
            };
            let shape = match shape_name.as_str() {
                "rect" => CollisionShape::Rect(bounds()),
                "ellipse" => CollisionShape::Ellipse(bounds()),
                "circle" => CollisionShape::Circle {
                    x: v[0],
                    y: v[1],
                    radius: v[2],
                },
                _ => CollisionShape::Polygon(v.chunks(2).map(|p| (p[0], p[1])).collect()),
            };
            (shape, used)
        }
        "region" => {
            let color = |i: usize| args.get(i).and_then(|f| f.parse::<u8>().ok());
            let invert = match args.get(4) {
                None => Some(false),
                Some(f) if f.eq_ignore_ascii_case("true") => Some(true),
                Some(f) if f.eq_ignore_ascii_case("false") => Some(false),
                Some(_) => None,
            };
            let file = field_string(args, 0);
            let (false, Some(red), Some(green), Some(blue), Some(invert)) =
                (file.is_empty(), color(1), color(2), color(3), invert)
            else {
                return Err(CollisionExFault::BadRegion);
            };
            let region = CollisionRegion {
                file: ElementPath::new(file),
                red,
                green,
                blue,
                invert,
                x: 0,
                y: 0,
            };
            (CollisionShape::Region(region), 5)
        }
        _ => return Err(CollisionExFault::UnknownShape),
    };
    let extra = (args.len() > used).then_some(CollisionExFault::ExtraFields);
    let name = CollisionName::new(field_string(fields, 1));
    Ok((Collision { index, shape, name }, extra))
}

/// 本体行の `idx` フィールドを無加工の `String` として取り出す（欠落は空文字列）。
pub(super) fn field_string(fields: &[String], idx: usize) -> String {
    fields.get(idx).cloned().unwrap_or_default()
}

/// 本体行の `idx` フィールドを `i64` として取り出す（欠落・非数値は既定 0）。
pub(super) fn field_i64(fields: &[String], idx: usize) -> i64 {
    fields
        .get(idx)
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
}

/// 本体行の `idx` フィールドを `u32` として取り出す（欠落・非数値は既定 0）。
pub(super) fn field_u32(fields: &[String], idx: usize) -> u32 {
    fields
        .get(idx)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
}

/// 本体行群の `animationN.interval` / `animationN.patternM` を animation ID で集約する。
///
/// 集約規則:
/// - **ドット分割＋ ID 集約**: field[0] を最初の `.` で分割し、接頭辞
///   `animationN` から N を、接尾辞から `interval` / `patternM` を得る。同一 N の行は
///   1 個の `Animation` へ束ね、animation は N の**初出順**で保持する。
/// - **interval**: 欄の読み方は `interval::read_interval` が持つ。
///   interval のみで pattern が無くても animation を積み、pattern が interval 行より先に
///   現れても同一 ID へ束ねる。
/// - **既定 interval**: ある ID に pattern はあるが interval 行が現れない場合、
///   既定 `Interval::Bind` で `Animation` を積む。
/// - **pattern**: `patternM,描画メソッド,ID,WAIT,X,Y` の M を**そのまま**保持し、
///   欠番を合成しない。field[1] は描画メソッドとして原文のまま運ぶ（意味解釈は下流）。
///   `surface_id` は field[2] を **i64** で保持し、負値（`-1`/`-2`）をセンチネルとして失わない。
///
/// 失敗しない（`Vec` を返す・パニックしない・空/崩れ入力に寛容）。
fn decode_animations(body: &[Vec<String>], reading: &mut Reading) -> Vec<Animation> {
    let mut animations: Vec<Animation> = Vec::new();
    let mut slots: HashMap<u32, usize> = HashMap::new();

    for fields in body {
        let key = fields.first().map(String::as_str).unwrap_or("");

        if let Some(legacy_key) = legacy::classify(key) {
            decode_legacy_line(legacy_key, fields, &mut animations, &mut slots, reading);
            continue;
        }

        let rest = match key.strip_prefix("animation") {
            Some(rest) => rest,
            None => continue,
        };
        // `.` が無い崩れキー（例 `animationX`）は読み飛ばす。
        let (id_text, suffix) = match rest.split_once('.') {
            Some(pair) => pair,
            None => continue,
        };
        let Ok(id) = id_text.parse::<u32>() else {
            reading.unreadable(key);
            continue;
        };

        if suffix == "interval" {
            let interval = read_interval(fields);
            let anim = animation_slot(&mut animations, &mut slots, id);
            anim.interval = interval;
            reading.saw_modern(fields);
            continue;
        }

        if suffix == "option" {
            reading.option_line(id, fields, &mut animations, &mut slots);
            reading.saw_modern(fields);
            continue;
        }

        if let Some(index_text) = suffix.strip_prefix("pattern") {
            // 非 overlay（replace/base/制御系 等）も落とさず method を運ぶ（意味解釈は下流）。
            // 欄 2 が `(` の並びなら `)` まで継ぎ直し、待ち・X・Y はその次から読む。
            let Ok(index) = index_text.parse::<u32>() else {
                reading.unreadable(key);
                continue;
            };
            let (target, tail) = pattern_target(fields, 2);
            let pattern = Pattern {
                index,
                // 欠落は空文字（下流で `Unknown` になる）。
                method: DrawMethod::new(field_string(fields, 1)),
                surface_id: field_i64(fields, 2),
                target,
                wait: read_wait(fields, tail, WaitScale::Millis, reading),
                x: field_i64(fields, tail + 1),
                y: field_i64(fields, tail + 2),
            };
            let anim = animation_slot(&mut animations, &mut slots, id);
            anim.patterns.push(pattern);
            reading.saw_modern(fields);
            continue;
        }
    }

    reading.settle_option_lines(&mut animations);
    animations
}

/// 数字で始まるキーの行（旧書式の候補）を、新しい書式と同じ枠へ入れるか崩れにする。
fn decode_legacy_line(
    legacy_key: Result<LegacyKey, ()>,
    fields: &[String],
    animations: &mut Vec<Animation>,
    slots: &mut HashMap<u32, usize>,
    reading: &mut Reading,
) {
    let text = fields.join(",");
    match legacy_key {
        Ok(LegacyKey::Interval { id }) => {
            animation_slot(animations, slots, id).interval = read_interval(fields);
        }
        Ok(LegacyKey::Pattern { id, index }) => {
            let pattern = legacy::pattern(index, fields, reading);
            animation_slot(animations, slots, id).patterns.push(pattern);
        }
        Ok(LegacyKey::Option { id }) => {
            reading.option_line(id, fields, animations, slots);
        }
        Err(()) => {
            reading.named(
                |heading, text| ShellIssue::LegacyLine { heading, text },
                &text,
            );
            return;
        }
    }
    reading.saw_legacy(fields);
}

/// pattern定義の相手の欄 `at`（新しい書式は 2・旧書式は 4）の原文と、その次の欄の位置を返す。
///
/// 字句の段は `[ ]` の中のカンマしか守らないので、欄が `(` で始まり `)` を含まないときだけ、
/// `)` を含む欄（無ければ行の終わり）までを `,` で継ぎ直す。語の意味は知らない（原文を写すだけ）。
pub(super) fn pattern_target(fields: &[String], at: usize) -> (String, usize) {
    let col = field_string(fields, at);
    if !col.starts_with('(') || col.contains(')') {
        return (col, at + 1);
    }
    let end = fields[at..]
        .iter()
        .position(|f| f.contains(')'))
        .map_or(fields.len(), |p| at + p + 1);
    (fields[at..end].join(","), end)
}

/// `animations` 内の ID `id` の `Animation` への可変参照を返す。無ければ既定 `Interval::Bind`
/// ＋空 pattern の枠を初出順で末尾に積んでから返す（interval が pattern より後に来ても
/// 同一 ID へ束ねられるようにする）。`slots` は番号 → `animations` の位置の表。
fn animation_slot<'a>(
    animations: &'a mut Vec<Animation>,
    slots: &mut HashMap<u32, usize>,
    id: u32,
) -> &'a mut Animation {
    let pos = *slots.entry(id).or_insert_with(|| {
        animations.push(Animation {
            options: Default::default(),
            id,
            interval: Interval::Bind,
            patterns: Vec::new(),
        });
        animations.len() - 1
    });
    &mut animations[pos]
}

/// `surface.append*` 追記ブロックを `SurfaceAppend` へ decode し `shell.appends` へ積む。
///
/// - ターゲット指定はヘッダから `read_heading` で記述子リストとして捕捉する（展開しない）。
/// - element・collision・animation・お座り位置は通常 surface と同じ読み手で読む。
/// - append は出現順で `shell.appends` に保持する。
/// - 失敗しない（`Result` でない・パニックしない）。
fn decode_append_block(
    shell: &mut Shell,
    header: &[String],
    body: &[Vec<String>],
    reading: &mut Reading,
) {
    let head = header.first().map(String::as_str).unwrap_or("");
    let header_number = head.strip_prefix("surface.append").unwrap_or("");
    let rest = header.get(1..).unwrap_or(&[]);
    let (targets, lent) = read_heading(header_number, rest, reading);
    if targets.is_empty() && lent.is_empty() {
        return;
    }

    let index = shell.appends.len();
    reading.override_lent(DefRef::Append(index), lent);
    shell.definitions.push(DefRef::Append(index));
    shell.appends.push(SurfaceAppend {
        targets,
        elements: decode_elements(body, reading),
        collisions: decode_collisions(body, reading),
        animations: decode_animations(body, reading),
    });
    push_osuwari_point(shell, PointHost::Append(index), body, reading);
}

/// ブレスがお座り位置を書いていれば、登場順の列へ持ち主つきで積む。
fn push_osuwari_point(
    shell: &mut Shell,
    host: PointHost,
    body: &[Vec<String>],
    reading: &mut Reading,
) {
    if let Some(point) = read_osuwari_point(body, reading) {
        shell.definitions.push(DefRef::OsuwariPoint { host, point });
    }
}

/// 自前の番号の 1 欄を記述子にする（ヘッダ数値・列挙要素で共用）。
///
/// 読めない欄（`UnreadableNumber`）と、範囲の幅の合計が上限を越える欄（`RangeTooWide`）は、
/// 0 にせず `None`。番号の値と除外の範囲（広げない）には上限をかけない。
/// 箱の転記も同じ読みを通るので同じ上限がかかる。
pub(super) fn parse_target_element(field: &str, reading: &mut Reading) -> Option<AppendTarget> {
    let Some(target) = read_target(field) else {
        reading.unreadable(field);
        return None;
    };
    reading.admits(&target, field).then_some(target)
}

/// 番号の欄を記述子へ写す（読めなければ `None`）。
///
/// - 先頭 `!` は除外指定（`!N`→`Exclude`・`!a-b`→`ExcludeRange`）。記述子のまま保持し減算しない。
/// - `-` を含むフィールドは `a-b` 範囲とみなし `Range{start,end}` を返す（展開しない）。それ以外は `Single`。
///   範囲の両端は trim する。
pub(super) fn read_target(field: &str) -> Option<AppendTarget> {
    let number = |text: &str| text.trim().parse::<u32>().ok();
    let pair = |text: &str| {
        let (start, end) = text.split_once('-')?;
        Some((number(start)?, number(end)?))
    };
    // 除外指定 `!`（satori 実例・ukadoc）。
    match field.strip_prefix('!') {
        Some(excluded) if excluded.contains('-') => {
            pair(excluded).map(|(start, end)| AppendTarget::ExcludeRange { start, end })
        }
        Some(excluded) => number(excluded).map(AppendTarget::Exclude),
        None if field.contains('-') => {
            pair(field).map(|(start, end)| AppendTarget::Range { start, end })
        }
        None => number(field).map(AppendTarget::Single),
    }
}

/// トップレベル行が `animation-sort`／`collision-sort` なら値を `shell` へ充填する。
///
/// - field[0] がキー名・field[1] が値（`ascend`→`Ascend`・`descend`→`Descend`）。
/// - それ以外の空でない値は原文のまま `Other` で運ぶ。空の値・欠落は `None`（既定適用は下流）。
/// - キーが両者いずれでもない行（`charset` 等）は何もしない（非保持）。
fn decode_sort_key(shell: &mut Shell, fields: &[String], reading: &mut Reading) {
    let key = fields.first().map(String::as_str).unwrap_or("");
    let value = fields.get(1).map(String::as_str);
    let order = match value {
        Some("ascend") => Some(SortOrder::Ascend),
        Some("descend") => Some(SortOrder::Descend),
        // 知らない値は原文を運ぶ（既定 descend/none の解釈は下流）。
        Some(other) if !other.is_empty() => Some(SortOrder::Other(other.into())),
        _ => None,
    };
    match key {
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#animation-sort_2c_30bd_30fc_30c8_9806_5e8f:1
        "animation-sort" => {
            reading.animation_sort = Some(order.clone());
            shell.animation_sort = order;
        }
        "collision-sort" => shell.collision_sort = order,
        _ => {}
    }
}

/// 別名のブレスの見出しから持ち主を決める（`sakura.`＝0・`kero.`＝1・`char<N>.`＝N は 2 以上）。
///
/// 接頭の規則は bindgroup と同じ `split_scope`。接頭の無い `surface.alias` と `char0.`・`char1.` は `None`。
pub(crate) fn alias_owner(head: &str) -> Option<AliasOwner> {
    match split_scope(head)? {
        (character, "surface.alias") => Some(AliasOwner::Character(character)),
        _ => None,
    }
}

/// 別名のブレスの本体行群を持ち主 `owner` の `SurfaceAlias` 群へ decode し `shell.aliases` へ積む。
///
/// `KEY,[id,...]` は field[0]==KEY・field[1]=="[id,...]" として届く
/// （`[...]` 内カンマは lexer が保護するため 1 フィールド）。
///
/// - **キーは不透明**（field[0]）: 数値（`6`）・日本語（`静観`）いずれも意味解釈せず `AliasKey` へ包む。
/// - **値は順序付き数値 ID**: field[1] の角括弧を剥がし、内側をカンマ分割して u32 へ写す。
///   読めない項目は 0 にせず飛ばして崩れを積む。
/// - **重複キーは潰さない**: 同一キーの複数出現を全保持する（衝突解決は下流）。
/// - まとめ書きと断った行は積まない（`lender` が控える）。
/// - キー欠落は読み飛ばす。値欠落・空 `[]` は空 ids で保持する。
fn decode_alias_block(
    shell: &mut Shell,
    body: &[Vec<String>],
    owner: AliasOwner,
    reading: &mut Reading,
) {
    let mut lent = reading.lent.take();
    for fields in body {
        let key = match fields.first() {
            Some(k) => k,
            None => continue,
        };
        let ids = match &mut lent {
            Some(lent) => lent.read_alias_row(shell.aliases.len(), owner, fields, reading),
            None => Some(parse_alias_ids(
                fields.get(1).map(String::as_str).unwrap_or(""),
                reading,
            )),
        };
        let Some(ids) = ids else {
            continue;
        };
        shell.definitions.push(DefRef::Alias(shell.aliases.len()));
        shell.aliases.push(SurfaceAlias {
            key: AliasKey::new(key.clone()),
            ids,
            owner,
        });
        reading.unread_extras(fields);
    }
    reading.lent = lent;
}

/// surface ブレスの本体の `name,定義名` を、最後に積んだ面の面の名前として積む。
///
/// 指す番号は見出しの最初の `Single` か `Range` の始まり（除外は数えない）。無ければ積まない。
/// `lends`（見出しが相手を指す）なら、指す番号の無い名前を断る。
fn decode_surface_names(
    shell: &mut Shell,
    body: &[Vec<String>],
    lends: bool,
    reading: &mut Reading,
) {
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html#name_2c_5b9a_7fa9_540d:1
    let id = shell.surfaces.last().and_then(|surface| {
        surface.targets.iter().find_map(|target| match *target {
            AppendTarget::Single(id) | AppendTarget::Range { start: id, .. } => Some(id),
            _ => None,
        })
    });
    for fields in body {
        match fields.as_slice() {
            [key, name, ..] if key == "name" && !name.is_empty() => {
                let Some(id) = id else {
                    if lends {
                        let text = format!("{} name,{name}", reading.heading);
                        reading.refuse_lent(&text, LentFault::NameOfLent);
                    }
                    continue;
                };
                shell.definitions.push(DefRef::Alias(shell.aliases.len()));
                shell.aliases.push(SurfaceAlias {
                    key: AliasKey::new(name.clone()),
                    ids: vec![id],
                    owner: AliasOwner::SurfaceName,
                });
            }
            _ => {}
        }
    }
}

/// alias 値フィールド `[id,id,...]` を順序付き `Vec<u32>` へ写す。
///
/// 前後の `[` `]` は無くてもよい。空要素・非数値は飛ばして崩れを積む。
/// 空（`[]` または空文字列）は空 `Vec` を返す。
fn parse_alias_ids(value: &str, reading: &mut Reading) -> Vec<u32> {
    alias_items(value)
        .filter_map(|item| {
            let id = item.parse::<u32>().ok();
            if id.is_none() {
                reading.unreadable(item);
            }
            id
        })
        .collect()
}

/// alias 値フィールドの角括弧を剥がし、`,` で分けた項目（trim 済み）を返す。中身が空なら 0 件。
pub(super) fn alias_items(value: &str) -> impl Iterator<Item = &str> {
    let inner = value
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(value)
        .trim();
    (!inner.is_empty())
        .then(|| inner.split(',').map(str::trim))
        .into_iter()
        .flatten()
}

/// 文字コードごとの固定物 4 種が同一の解析結果を産むことを固定する兄弟テスト。
#[cfg(test)]
#[path = "decode_charset_tests.rs"]
mod charset_tests;

/// 引き金の 3 語（`talk,数値`・`runonce`・`periodic,数値`）の読みを固定する兄弟テスト。
#[cfg(test)]
#[path = "decode_interval_trigger_tests.rs"]
mod interval_trigger_tests;

/// pattern定義の欄 2 の原文（`(` で始まる並びの継ぎ直しを含む）を固定する兄弟テスト。
#[cfg(test)]
#[path = "decode_pattern_target_tests.rs"]
mod pattern_target_tests;

/// `collisionex` の記録の型と読み手を固定する兄弟テスト。
#[cfg(test)]
#[path = "decode_collisionex_tests.rs"]
mod collisionex_tests;

/// element定義の語とオプションの並びの原文を固定する兄弟テスト。
#[cfg(test)]
#[path = "decode_element_method_tests.rs"]
mod element_method_tests;

/// 旧書式の読み・版の宣言・新旧の混在を `parse_all` を通して固定する兄弟テスト。
#[cfg(test)]
#[path = "decode_legacy_format_tests.rs"]
mod legacy_format_tests;
