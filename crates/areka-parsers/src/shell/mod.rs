//! shell — surfaces.txt パーサ。
//!
//! 公開面の集約。中身は次のとおり:
//! - `model`  : 下流共有 I/O 契約型（Shell ルート＋各型＋opaque NewType）
//! - `lexer`  : 構文層（ブロック/行/ドットキー/CSV/`[id,...]` 配列のトークン化）
//! - `decode` : 意味層（animationN 集約・append 範囲展開・alias 写像・subset 値正規化）
//! - `parse`  : 公開 facade（`pub fn parse(input: &str) -> Shell`・複数の文面は `parse_files`）
//!
//! 依存方向は `model ← lexer ← decode ← parse`。本 `mod.rs` は
//! `parse` / `Shell` / 各値型を公開面へ `pub use` で集約する。

mod model;

// 借りる相手を指す型と、借りる書き方の読み。
mod lender;

#[cfg(test)]
mod lender_tests;

mod lexer;

#[cfg(test)]
mod lexer_tests;

mod decode;

// interval の欄の読み（単独の語と `+` の組み合わせ）。
mod interval;

#[cfg(test)]
mod interval_combination_tests;

// 旧 SERIKO 1.x の書式の見分けと写し・新旧の行と版の宣言の控え。
mod legacy;

#[cfg(test)]
mod legacy_tests;

// pattern定義のウェイトの欄の読み（新しい書式はミリ秒・旧書式は 10 ミリ秒単位）。
mod pattern_wait;

#[cfg(test)]
mod pattern_wait_tests;

// alias.txt の読み手: 別名のブレスだけを `decode::decode_token` へ渡す。
mod alias_file;

#[cfg(test)]
mod alias_file_tests;

mod element_method_words;

#[cfg(test)]
mod element_method_words_tests;

#[cfg(test)]
mod decode_tests;

mod parse;

#[cfg(test)]
mod parse_tests;

#[cfg(test)]
mod parse_unreadable_tests;

#[cfg(test)]
mod parse_files_tests;

#[cfg(test)]
mod validation_tests;

// 箱の転記: 画像の読み手とは別に、同じ文面から箱に関わる行だけを
// 原文のまま並べる。`lender::read_heading` を見出しの読み取りとして共用する。
mod boxes;

#[cfg(test)]
mod boxes_tests;

// 描けない行の転記: 画像の読み手・箱の転記のどちらも拾わない
// element定義の行を原文のまま並べる。記録は入口（`load_shell_target`）が出す。
mod undrawn;

#[cfg(test)]
mod undrawn_tests;

// cursorブレスの転記: 画像の読み手とは別に、同じ文面から cursorブレスだけを
// 原文のまま並べる。検証と記録は下流（`areka-runtime` の `shell_cursor_table`）。
mod cursor;

#[cfg(test)]
mod cursor_tests;

// tooltipブレスの転記: 画像の読み手とは別に、同じ文面から tooltipブレスの行の原文だけを並べる。
mod tooltip;

#[cfg(test)]
mod tooltip_tests;

// 表情の表の転記: surfacetable.txt を行の列へ写すだけ。
// lexer・decode・model は使わない。
mod surfacetable;

#[cfg(test)]
mod surfacetable_tests;

// 描画メソッドの 8 語の表と綴りの比べ方: emo-compose と emo-atlas が共有する唯一の正本。
mod pattern_word;

#[cfg(test)]
mod pattern_word_tests;

mod element_options;

#[cfg(test)]
mod element_options_tests;

mod keyframe_lines;

mod keyframe_options;

mod animation_options;

#[cfg(test)]
mod animation_options_tests;

// point.osuwaripos の行の読み。
mod osuwari_point;

#[cfg(test)]
mod osuwari_point_tests;

// 下流は本モジュールからの import だけでモデル型と公開 facade を使え、
// 内部の model/lexer/decode/parse 分割に直接依存しない。
pub use alias_file::{AliasFile, parse_alias_file};
pub use animation_options::{AnimationOptionFault, AnimationOptions, Exclusive};
pub use boxes::{BoxBrace, BoxDefinition, BoxElementLine, BoxSurfaceLines, parse_boxes};
pub use cursor::{CursorBrace, parse_cursor_braces};
pub use element_method_words::{BLEND_ELEMENT_WORDS, D2D_ELEMENT_WORDS};
pub use element_options::ElementClip;
pub use keyframe_lines::{
    AnimationKeyframeRow, AnimationRowKind, ElementKeyframeRow, KeyframeBlock, KeyframeBrace,
    KeyframeRow, KeyframeText,
};
pub use keyframe_options::OptionWord;
pub use lender::{
    AliasTarget, BulkAlias, LenderId, LenderName, LentAlias, LentFault, LentSurface, LentTargets,
    LentText, RefusedLent, split_lent_picture,
};
pub use model::{
    AliasKey, AliasOwner, Animation, AppendTarget, Collision, CollisionBounds, CollisionExFault,
    CollisionName, CollisionRegion, CollisionShape, CombinationFault, CombinedInterval,
    DeclaredVersion, DefRef, DrawMethod, Element, ElementOptionFault, ElementOptions, ElementPath,
    HoverInterval, Interval, OsuwariPoint, Pattern, PatternWait, PointHost, RefusedCombination,
    Shell, ShellIssue, SortOrder, SourceLine, Surface, SurfaceAlias, SurfaceAppend,
};
pub use parse::{FileIssue, ShellText, parse, parse_all, parse_files};
pub use pattern_word::{
    PatternWord, canonical_method_name, pattern_word, same_canonical, split_targets,
};
pub use surfacetable::{SurfaceTable, SurfaceTableRow, parse_surfacetable};
pub use tooltip::TooltipBrace;
pub use undrawn::{ElementLine, parse_undrawn_elements};
