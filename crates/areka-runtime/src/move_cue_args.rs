//! `\![move]` の引数の読み。
//!
//! 名前付きの形（`--キー=値`）と旧い位置の形の両方を、同じ既定・同じ欄の読みで 1 つの
//! [`MoveDirective`] へ読む。時間・速さの形・知らせの ID は `areka_sakura::timed_directive_of` の
//! 結果を使い（compile と同じ長さになる）、ここでは読まない。読めない値・知らない語は SSP 2.9.18 の
//! 実測と同じ値へ置き換え、置き換えたことを [`MoveNote`] として 1 件ずつ返す（記録は受け口が
//! `warn!` で出す）。`\![moveasync]` は同じ関数で読む。
//!
//! 純粋（`World`・`tracing`・wintf の窓を綴らない）・決定論・panic しない。
//!
//! # 形の判定
//!
//! 引数のどれかが `--` で始まれば名前付きの形、それ以外は旧い位置の形（`-353` は旧い形）。
//!
//! # 旧い位置の形
//!
//! | idx | 欄 | 省略時 |
//! |----:|----|--------|
//! | 0 | X | `fix` |
//! | 1 | Y | `fix` |
//! | 2 | time（ms・時間の読み手が読む） | 0 |
//! | 3 | base | `screen` |
//! | 4 | base-offset | `left.top` |
//! | 5 | move-offset | `left.top` |
//!
//! 7 欄目以降は読まない（記録もしない）。
//!
//! # 名前付きの形
//!
//! 最初の `=` でキーと値に分け、キーは小文字にそろえて引く。正典のキーは `x`・`y`・`time`・
//! `easing`・`ease`・`event`・`async`・`base`・`base-offset`・`move-offset`・`option`。値が空のキーは
//! 省略と同じ（重複とも数えない）。
//! 空の引数（`\![move,--X=0,]` の末尾など）は何も書かれていないので記録せずに読み飛ばす。

use areka_sakura::{EasingChoice, TimedNote, timed_directive_of};
use dola::TimeSpan;

use super::{Axis, AxisSpec, MotionSpec, MoveBase, MoveDirective, RefPoint, RefX, RefY};

/// 読みの結果。
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedMove {
    pub directive: MoveDirective,
    pub motion: MotionSpec,
    /// `--event=`／`--async=` の知らせの ID。
    pub event: Option<String>,
    /// 読みで置き換えた・無視した・記録すべき点（出現順）。空なら台本どおり。
    pub notes: Vec<MoveNote>,
}

/// 参照点がどちら側か（[`MoveNote::UnknownRefWord`] の識別）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetSide {
    /// `base-offset`（基準の矩形の参照点）。
    Base,
    /// `move-offset`（動かす窓の参照点）。
    Move,
}

/// 読みの置き換えの記録（受け口が `move_arg_substituted` の `warn!` で 1 件ずつ出す）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveNote {
    /// `--` で始まらない・`=` の無い引数を無視した（名前付きの形）。
    MalformedArg { arg: String },
    /// 正典に無いキーを無視した。`key` は書かれたままの綴り。
    UnknownKey { key: String },
    /// `--option` の知らない値を無視した。
    UnknownOption { value: String },
    /// `option` 以外の同じキーが重なり後の値を使った。`key` は小文字。
    DuplicateKey { key: String },
    /// X・Y が整数として読めず `fix` にした。
    UnparsableAxis { axis: Axis, token: String },
    /// 参照点の知らない語を横 `left`・縦 `top` にした。
    UnknownRefWord {
        side: OffsetSide,
        axis: Axis,
        word: String,
    },
    /// 基準の本体側名のゴーストが走っていないので、自分のスコープ 0 にした（解く段が残す）。
    OtherGhostBase { name: String },
    /// 時間の読み手が置き換えた。
    Timed(TimedNote),
}

/// `\![move]`・`\![moveasync]`・`\![moveasync,cancel]` の読み。
#[derive(Debug, Clone, PartialEq)]
pub enum MoveCommand {
    Move(ParsedMove),
    MoveAsync(ParsedMove),
    Cancel,
}

/// 名前と引数列を [`MoveCommand`] へ読む。移動の指令でなければ `None`。
pub fn parse_move_command(name: &str, scope: u32, tokens: &[String]) -> Option<MoveCommand> {
    match (name, tokens.first().map(String::as_str)) {
        ("moveasync", Some("cancel")) => Some(MoveCommand::Cancel),
        ("moveasync", _) => Some(MoveCommand::MoveAsync(parse_move_directive(scope, tokens))),
        ("move", _) => Some(MoveCommand::Move(parse_move_directive(scope, tokens))),
        _ => None,
    }
}

/// `\![move]` の引数列を [`ParsedMove`] へ読む（両方の形・常に指令を返す）。
///
/// `scope` は動かす窓（cue.actor 由来）。`tokens` はキャリアの `params`（コマンド名を除く）。
pub fn parse_move_directive(scope: u32, tokens: &[String]) -> ParsedMove {
    let mut notes = Vec::new();
    let fields = if tokens.iter().any(|t| t.starts_with("--")) {
        named_fields(tokens, &mut notes)
    } else {
        let tok = |i: usize| tokens.get(i).map(String::as_str).unwrap_or("");
        Fields {
            x: tok(0),
            y: tok(1),
            base: tok(3),
            base_offset: tok(4),
            move_offset: tok(5),
            ..Fields::default()
        }
    };

    let directive = MoveDirective {
        scope,
        x: read_axis(fields.x, Axis::X, &mut notes),
        y: read_axis(fields.y, Axis::Y, &mut notes),
        base: read_base(fields.base),
        base_offset: read_ref_point(fields.base_offset, OffsetSide::Base, &mut notes),
        move_offset: read_ref_point(fields.move_offset, OffsetSide::Move, &mut notes),
        ignore_sticky_window: fields.ignore_sticky_window,
    };
    let (motion, event) = match timed_directive_of("move", tokens) {
        Some(t) => {
            notes.extend(t.notes.into_iter().map(MoveNote::Timed));
            let motion = MotionSpec {
                duration: t.duration,
                easing: t.easing,
            };
            (motion, t.event)
        }
        None => {
            let motion = MotionSpec {
                duration: TimeSpan::ZERO,
                easing: EasingChoice::Linear,
            };
            (motion, None)
        }
    };
    ParsedMove {
        directive,
        motion,
        event,
        notes,
    }
}

/// 両方の形に共通の欄（空＝省略）。時間のキーの欄は重なりの記録にだけ使う（値は時間の読み手が読む）。
#[derive(Default)]
struct Fields<'a> {
    x: &'a str,
    y: &'a str,
    time: &'a str,
    easing: &'a str,
    ease: &'a str,
    event: &'a str,
    base: &'a str,
    base_offset: &'a str,
    move_offset: &'a str,
    ignore_sticky_window: bool,
}

/// 名前付きの形の引数列を欄へ振り分ける（無視・重複・知らない option を記録）。
fn named_fields<'a>(tokens: &'a [String], notes: &mut Vec<MoveNote>) -> Fields<'a> {
    let mut f = Fields::default();
    for arg in tokens.iter().filter(|t| !t.is_empty()) {
        let Some((key, value)) = arg.strip_prefix("--").and_then(|kv| kv.split_once('=')) else {
            notes.push(MoveNote::MalformedArg { arg: arg.clone() });
            continue;
        };
        let lower = key.to_ascii_lowercase();
        let slot = match lower.as_str() {
            "x" => &mut f.x,
            "y" => &mut f.y,
            "time" => &mut f.time,
            "easing" => &mut f.easing,
            "ease" => &mut f.ease,
            "event" | "async" => &mut f.event,
            "base" => &mut f.base,
            "base-offset" => &mut f.base_offset,
            "move-offset" => &mut f.move_offset,
            "option" => {
                if value.eq_ignore_ascii_case("ignore-sticky-window") {
                    f.ignore_sticky_window = true;
                } else if !value.is_empty() {
                    notes.push(MoveNote::UnknownOption {
                        value: value.to_string(),
                    });
                }
                continue;
            }
            _ => {
                notes.push(MoveNote::UnknownKey {
                    key: key.to_string(),
                });
                continue;
            }
        };
        if value.is_empty() {
            continue;
        }
        if !slot.is_empty() {
            notes.push(MoveNote::DuplicateKey { key: lower });
        }
        *slot = value;
    }
    f
}

/// X・Y: 空か `fix` → `Fix`・`i32` → `Px`・他 → `Fix`＋記録。
fn read_axis(token: &str, axis: Axis, notes: &mut Vec<MoveNote>) -> AxisSpec {
    if token.is_empty() || token.eq_ignore_ascii_case("fix") {
        return AxisSpec::Fix;
    }
    token.parse::<i32>().map(AxisSpec::Px).unwrap_or_else(|_| {
        notes.push(MoveNote::UnparsableAxis {
            axis,
            token: token.to_string(),
        });
        AxisSpec::Fix
    })
}

/// base: 空 → `Screen`・正典の語（大小を問わない）・`u32` → `Scope`・他 → 他のゴーストの基準。
fn read_base(token: &str) -> MoveBase {
    if token.is_empty() {
        return MoveBase::Screen;
    }
    match token.to_ascii_lowercase().as_str() {
        "screen" => MoveBase::Screen,
        "primaryscreen" => MoveBase::PrimaryScreen,
        "me" => MoveBase::Me,
        "global" => MoveBase::Global,
        _ => token
            .parse::<u32>()
            .map(MoveBase::Scope)
            .unwrap_or_else(|_| other_ghost_base(token)),
    }
}

/// 他のゴーストの基準: 最後の `/` の後ろが数に読めればそれを ID、読めなければ全体を本体側名・ID 0。
fn other_ghost_base(token: &str) -> MoveBase {
    let (sakura_name, scope) = token
        .rsplit_once('/')
        .and_then(|(name, id)| Some((name, id.parse::<u32>().ok()?)))
        .unwrap_or((token, 0));
    MoveBase::OtherGhost {
        sakura_name: sakura_name.to_string(),
        scope,
    }
}

/// 参照点: 空 → `left.top`・`横.縦`・点の無い 1 語は両軸へ。知らない語は軸ごとに横 `left`・縦 `top`＋記録。
fn read_ref_point(token: &str, side: OffsetSide, notes: &mut Vec<MoveNote>) -> RefPoint {
    if token.is_empty() {
        return RefPoint::LEFT_TOP;
    }
    let (xs, ys) = token.split_once('.').unwrap_or((token, token));
    let mut unknown = |axis: Axis, word: &str| {
        notes.push(MoveNote::UnknownRefWord {
            side,
            axis,
            word: word.to_string(),
        })
    };
    let x = RefX::parse(xs).unwrap_or_else(|| {
        unknown(Axis::X, xs);
        RefX::Left
    });
    let y = RefY::parse(ys).unwrap_or_else(|| {
        unknown(Axis::Y, ys);
        RefY::Top
    });
    RefPoint { x, y }
}

#[cfg(test)]
#[path = "move_cue_args_tests.rs"]
mod tests;
