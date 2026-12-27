//! 意味層（Decode）— 構文トークン → 値正規化済み `Instruction`（emo2 subset 限定）。
//!
//! Lexer（`lexer::lex`・位置つきは `lexer::lex_spanned`）が産んだ構文トークン列を消費し、
//! emo2 subset タグの値正規化を施した `Instruction` 列を産む（依存方向
//! `model ← lexer ← decode`）。下流が再パース不要なのは、この層が値を decode しきるため。
//!
//! 本ファイルが担うのは **emo2 subset の値正規化**と、それ以外のトークンの素通し:
//! - 待ち時間 `\wN` / `\_w[ms]` → 単一 `Wait(Duration)`
//!   （`\wN` = n × 50ms、`\_w[ms]` = 絶対 ms）。正典に無い括弧形
//!   `\w[n]` は待ちにしない（`\w` は知らない素の綴りの `Raw`、`[n]` は字）。
//! - 改行 `\n` / `\n[percent]` / `\n[half]` → `NewLine(NewLineRatio)`
//!   （素の `\n` = 1.0、`percent`/100、`half` = 0.5、負値は符号付き保持）。
//! - 選択肢 `\q[disp,target,refs...]` → `Choice`（disp/target 分離）。
//! - `\![name,...]` → `GenericCommand`（`move` も含め、どの名前も同じ汎用の道。書けない名前だけは `Raw`）。
//! - 話者スコープ → `SpeakerScope`: 角括弧付き `\p[n]`、括弧なし `\pN`（0〜9・shorthand）、
//!   および正典 bare 形 `\0`/`\h`（本体側=0）・`\1`/`\u`（相方側=1）を写像。
//!   サーフェス `\s[...]` → `Surface`（無加工保持）、
//!   カーソル `\_l[x,y]` → `Cursor`、制御 `\e`/`\c`/`\-` → `End`/`Clear`/`Quit`。
//! - アンカー: 角括弧付き `\_a[ID,r…]` → `Anchor`（ID と引数の列）、角括弧の無い `\_a` →
//!   `AnchorEnd`（意味を読まない転記・開きと閉じの対応は消費側）。
//! - 裸の `\+`／`\_+` → `\![change,ghost,random]`／`\![change,ghost,sequential]` と同じ `GenericCommand`（別名の転記）。
//! - システム変数 `%keyword` → `SystemVar`（展開なし）、テキスト → `Text`。
//! - subset 外タグ・不正トークンは `decode_passthrough_*` の関数が `GenericCommand` / `Raw` へ
//!   素通しする。`\q` 旧 2 連形はシーケンス依存ゆえ `fold_legacy_q` が捕捉する。
//!   印 `\![*]` は汎用の `\!` の道、`%*` は同じ印の命令になる。
//!
//! 本体の入口は `decode_noted`（`parse_noted`→`parse` から呼ぶ）。範囲なしの `decode` は
//! その上に載せた、テストだけの入口。

use super::char_code::{CharCodeRead, read_char_code};
use super::lexer::{ShorthandWord, Token};
use super::model::{
    Anchor, CharCodeDrop, Choice, Instruction, MARKER_COMMAND, NewLineRatio, Read, ReadNote,
    SurfaceArg, is_reserved_command_name,
};
use std::iter::Peekable;
use std::ops::Range;
use std::time::Duration;
use std::vec;

/// 範囲つきのトークン列を先読みしながら走査する型（`decode_noted` と `fold_*` 群が共有）。
type SpannedTokens = Peekable<vec::IntoIter<(Token, Range<usize>)>>;

/// 1 ウェイト単位（`\wN` の n に乗ずる基準。ukadoc 確定: 50ms）。
const WAIT_UNIT_MS: u64 = 50;

/// 構文トークン列を値正規化済みの `Instruction` 列へ写像する（呼び手はテストだけ）。
///
/// 本体は `decode_noted` で、ここは範囲と印を落としたもの（経路は 1 本・写しを作らない）。
/// 範囲は持たないので空の範囲を添えて渡す。
#[cfg(test)]
pub(crate) fn decode(tokens: Vec<Token>) -> Vec<Instruction> {
    let spanned = tokens.into_iter().map(|tok| (tok, 0..0)).collect();
    decode_noted(spanned)
        .into_iter()
        .map(|read| read.instruction)
        .collect()
}

/// 範囲つきの構文トークン列を、値正規化済みの `Instruction` と範囲・印の列へ写像する
/// （mod 内・`parse_noted` が結線）。
///
/// - 入力 `tokens` は lexer 出力（構文区切り済み・`lex_spanned`）。
/// - 全 `Token` がいずれかの `Instruction` へ写像され、未デコード文字列断片は残さない。
///   出力順は入力順。
/// - 各 `Read::span` は元のトークンの範囲。畳んだ命令は畳んだ全部を覆う。
/// - 失敗しない（`Vec` を返す・`Result` でない）。
///
/// **シーケンス認識**: 大半のトークンは 1:1 写像だが、一部は隣接トークンを見て局所的に畳む:
/// - 旧 2 連 `\q[ID][タイトル]`（`Tag{q|q*,[1]}` ＋ 直後 `Text("[...]")`）→ 単一 `Raw`
///   （Choice 化せず丸ごと吸収）。
pub(crate) fn decode_noted(tokens: Vec<(Token, Range<usize>)>) -> Vec<Read> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut it = tokens.into_iter().peekable();
    while let Some((token, span)) = it.next() {
        // 畳んだ命令は、畳んだトークンの末尾まで範囲を伸ばす。
        let mut end = span.end;
        // 読む段が自分で下した扱いの印（下した関数がその場で積む）。
        let mut notes = Vec::new();
        let instruction = match token {
            // 旧 2 連 `\q[ID][タイトル]` / `\q*[...]`: 直後 `Text("[...]")` を併せて
            // 単一 `Raw` に吸収（Choice 化しない）。
            Token::Tag { word, args } if is_legacy_q_head(&word, &args, it.peek()) => {
                fold_legacy_q(&word, &args, &mut it, &mut end, &mut notes)
            }
            // 文字の番号 `\_u[…]`・`\_m[…]`: サロゲートの組を
            // 作るのに次のトークンを先読みするので、ここで読む。
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_u_5b0x0000_5d:1
            // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_m_5b0x00_5d:1
            Token::Tag { word, args } if is_char_code_tag(&word) => {
                decode_char_code(&word, &args, &mut it, &mut end)
            }
            other => decode_token(other, &mut notes),
        };
        // 本文が続くのは埋め込みの隣だけ。前の本文へつなぎ、出力に本文を 2 つ続けない。
        if let Instruction::Text(s) = &instruction
            && let Some(Read {
                instruction: Instruction::Text(prev),
                span: prev_span,
                notes: prev_notes,
            }) = out.last_mut()
        {
            prev.push_str(s);
            prev_span.end = end;
            prev_notes.extend(notes);
            continue;
        }
        out.push(Read {
            instruction,
            span: span.start..end,
            notes,
        });
    }
    out
}

/// `\_u`・`\_m`（文字の番号の埋め込み）の綴りか。2 つは同じ決まりで読む。
fn is_char_code_tag(word: &str) -> bool {
    word == "_u" || word == "_m"
}

/// `\_u[…]`・`\_m[…]` を最初の引数だけで読み、出せる番号は本文の字、捨てる番号は
/// `CharCodeDropped` にする。上位のサロゲートの直後が下位のサロゲートの埋め込みなら、その
/// トークンも消化して 1 字にする。組にならない片割れは捨てる。
pub(super) fn decode_char_code(
    word: &str,
    args: &[String],
    it: &mut SpannedTokens,
    end: &mut usize,
) -> Instruction {
    let reason = match read_char_code(args.first().map(String::as_str)) {
        CharCodeRead::Char(c) => return Instruction::Text(c.to_string()),
        CharCodeRead::Drop(reason) => reason,
        CharCodeRead::HighSurrogate(high) => {
            if let Some((
                Token::Tag {
                    word: next,
                    args: next_args,
                },
                _,
            )) = it.peek()
                && is_char_code_tag(next)
                && let CharCodeRead::LowSurrogate(low) =
                    read_char_code(next_args.first().map(String::as_str))
                && let Some(Ok(c)) = char::decode_utf16([high, low]).next()
            {
                if let Some((_, span)) = it.next() {
                    *end = span.end;
                }
                return Instruction::Text(c.to_string());
            }
            CharCodeDrop::LoneSurrogate
        }
        CharCodeRead::LowSurrogate(_) => CharCodeDrop::LoneSurrogate,
    };
    Instruction::CharCodeDropped {
        raw: reconstruct_tag(word, args),
        reason,
    }
}

/// 旧 2 連 `\q` の先頭タグか判定する。
///
/// lexer は `\q[ID][タイトル]` を `Tag{q,[ID]}` ＋ `Text("[タイトル]")` に分割し、
/// `\q*[ID][タイトル]` を `Tag{q*,[ID]}` ＋ `Text("[タイトル]")` に分割する（実トークン形）。
/// 旧形の弁別条件:
/// - word が `q`（現行形と同綴）または `q*`／`q0`〜`q9`（旧専用綴り・`*` は通し番号）。
/// - 直後トークンが `Text` で、`[` 始まり `]` 終わり（宙に浮く 2 個目の `[...]`）。
fn is_legacy_q_head(word: &str, args: &[String], next: Option<&(Token, Range<usize>)>) -> bool {
    // lexer が `q` で始まる語にするのは `q`・旧形の `q*`・`q0`〜`q9` だけ。
    word.starts_with('q')
        && args.len() == 1
        && matches!(next, Some((Token::Text(t), _)) if t.starts_with('[') && t.ends_with(']'))
}

/// 旧 2 連 `\q` を単一 `Raw` へ畳む。先頭タグ（`\q[ID]` / `\q*[ID]`）と直後の浮く
/// `Text("[タイトル]")` を結合し、元の見かけを復元した `Raw` を 1 個だけ産む
/// （Choice 化しない・情報を失わない）。腕の無い綴りなので「知らないタグ」の印。
fn fold_legacy_q(
    word: &str,
    args: &[String],
    it: &mut SpannedTokens,
    end: &mut usize,
    notes: &mut Vec<ReadNote>,
) -> Instruction {
    notes.push(ReadNote::UnknownTag);
    let mut raw = reconstruct_tag(word, args);
    // 直後の浮く `Text("[...]")` を取り込む（判定済みなので必ず存在する）。
    if let Some((Token::Text(t), span)) = it.next() {
        *end = span.end;
        raw.push_str(&t);
    }
    Instruction::Raw(raw)
}

/// 単一の構文トークンを `Instruction` へ写像する。
///
/// emo2 subset に該当するものはここで値正規化し、それ以外は `decode_passthrough_*` へ委ねる。
fn decode_token(token: Token, notes: &mut Vec<ReadNote>) -> Instruction {
    match token {
        Token::Text(s) => Instruction::Text(s),
        // `%*` は `\![*]` と同じ印の命令。
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_25_2a:1
        Token::SysVar(keyword) if keyword == MARKER_COMMAND => Instruction::GenericCommand {
            name: keyword,
            raw_args: Vec::new(),
        },
        Token::SysVar(keyword) => Instruction::SystemVar(keyword),
        // 短縮形 `\<word>N` の意味は語で分岐する。待ち `\wN` = n × 50ms。
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cw_6642_9593:1
        Token::Shorthand {
            word: ShorthandWord::Wait,
            n,
        } => Instruction::Wait(wait_units(n as u64)),
        // バルーン面短縮 `\bN`: 1 桁の面数字を不透明文字列で保持して
        // `BalloonSurface` へ。`\b[N]` ブラケット形の第 1 引数と対称（数値化しない）。
        Token::Shorthand {
            word: ShorthandWord::Balloon,
            n,
        } => Instruction::BalloonSurface(SurfaceArg::new(n.to_string())),
        // 話者スコープ括弧なし短縮 `\pN`（0〜9 のみ）。lexer が 1 桁のみ消費するため
        // `\p10` = scope 1 ＋ Text("0")。
        Token::Shorthand {
            word: ShorthandWord::Scope,
            n,
        } => Instruction::SpeakerScope { n: n as u32 },
        Token::Bare(word) => decode_bare(&word, notes),
        Token::Tag { word, args } => decode_tag(word, args, notes),
        // 字句が区切れず `Raw` に吸収した不正断片（未閉じ `[`/`"`）は
        // 意味を詐称せずそのまま保持し、「閉じていない」の印を付ける。
        Token::Raw(s) => {
            notes.push(ReadNote::Unclosed);
            Instruction::Raw(s)
        }
    }
}

/// bare タグ（角括弧なしタグの綴り・1〜3 文字）を写像する。
///
/// `\n`（bare）は既定比率 1.0 の改行。`\e`/`\c`/`\-` は制御命令。
///
/// **正典スコープタグ（bare 形）**: ukadoc により `\0`/`\h` = 本体側
/// （scope 0）、`\1`/`\u` = 相方側（scope 1）。これらを `SpeakerScope{n}` へ写像する
/// （角括弧付き `\p[n]` と等価）。bare タグ経路の fixture（`boot.pasta:79` の
/// `\1\![move,...]` 等）が正しく動くようにするためで、emo2 自身は `\p[n]` を発行する
/// ので無影響。
fn decode_bare(word: &str, notes: &mut Vec<ReadNote>) -> Instruction {
    match word {
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5ce:1
        "e" => Instruction::End,
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cc:1
        "c" => Instruction::Clear,
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cC:1
        "C" => Instruction::Append,
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_2a:1
        "*" => Instruction::NoChoiceTimeout,
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c-:1
        "-" => Instruction::Quit,
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cn:1
        "n" => Instruction::NewLine(NewLineRatio::new(1.0)),
        // 正典スコープタグ bare 形: `\0`/`\h`=本体側、`\1`/`\u`=相方側。
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c0_3082_3057_304f_306f_5ch:1
        "0" | "h" => Instruction::SpeakerScope { n: 0 },
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c1_3082_3057_304f_306f_5cu:1
        "1" | "u" => Instruction::SpeakerScope { n: 1 },
        // 引数なしの裸の `\f`: 角括弧付きと同じ受け皿へ引数 0 個で載せる
        // （表示を変えない扱いは消費側が担う）。
        "f" => Instruction::Font { args: Vec::new() },
        // 裸の `\+`／`\_+`: 角括弧付き `\![change,ghost,random]`／
        // `\![change,ghost,sequential]` と同じ値へ写す別名の転記（意味づけは消費側）。
        // 角括弧付きの `\+[…]` は正典に無いので `decode_tag` に腕を作らない。
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_2b:1
        "+" => decode_passthrough_bang(
            ["change", "ghost", "random"].map(String::from).into(),
            notes,
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c__2b:1
        "_+" => decode_passthrough_bang(
            ["change", "ghost", "sequential"].map(String::from).into(),
            notes,
        ),
        // アンカーの閉じ: 角括弧の無い `\_a`。開きとの対応は読まない（判定は消費側）。
        "_a" => Instruction::AnchorEnd,
        // 手前へ出す裸の `\v`: `\j` の前例と同じく運搬名の汎用コマンドへ写す（窓をどう動かすかは
        // 消費側）。角括弧付きの `\v[…]` は正典に無いので `decode_tag` に腕を作らない。
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cv:1
        "v" => Instruction::GenericCommand {
            name: super::model::RAISE_TAG_CARRIER.to_owned(),
            raw_args: Vec::new(),
        },
        other => decode_passthrough_bare(other, notes),
    }
}

/// 正準タグ `\word[args]` を写像する。
///
/// word ごとに emo2 subset の値正規化を施す。subset 外 word は素通しする。
fn decode_tag(word: String, args: Vec<String>, notes: &mut Vec<ReadNote>) -> Instruction {
    match word.as_str() {
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_w_5b_6642_9593_5d:1
        "_w" => Instruction::Wait(wait_absolute_ms(args.first(), notes)),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cn_5b_30d1_30fc_30bb_30f3_30c8_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cn_5bhalf_5d:1
        "n" => Instruction::NewLine(newline_ratio_from_arg(args.first(), notes)),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cp_5bID_756a_53f7_5d:1
        "p" => Instruction::SpeakerScope {
            n: speaker_scope_n(args.first(), notes),
        },
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cs_5bID_756a_53f7_5d:1
        "s" => Instruction::Surface(SurfaceArg::new(args.into_iter().next().unwrap_or_default())),
        // **第 1 引数のみ**を不透明保持する（fallback 形 `\b[2,--fallback=4]` は `"2"` に
        // 落ちる＝graceful）。数値化・範囲展開・alias 解決・`-1` 解釈は一切行わない。
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cb_5bID_756a_53f7_5d:1
        "b" => Instruction::BalloonSurface(SurfaceArg::new(
            args.into_iter().next().unwrap_or_default(),
        )),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_l_5bx_2cy_5d:1
        "_l" => decode_cursor(args),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cq_5b_30bf_30a4_30c8_30eb_2cID_2cr2_2cr3..._5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cq_5b_30bf_30a4_30c8_30eb_2cOnID_2cr0_2cr1_2c..._5d:1
        "q" => decode_choice(args, notes),
        // `\!` コマンド: `move` も含め、どの名前も汎用の道（書けない名前は除く）。
        "!" => decode_passthrough_bang(args, notes),
        // 文字装飾 `\f[key,args...]`: 引数列を意味を読まずに記述順のまま転記する
        // （空のトークンも潰さない）。キーの意味付けは消費側（文字レンダリング層）が行う。
        //
        // 意味を与える 12 項目（フォント系 10 ＋ 一括の戻し 2）:
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bname_2c_30d5_30a9_30f3_30c8_540d_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bheight_2c_6570_5024_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bcolor_2c_8272_6307_5b9a_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bbold_2c_30d1_30e9_30e1_30fc_30bf_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bitalic_2c_30d1_30e9_30e1_30fc_30bf_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bunderline_2c_30d1_30e9_30e1_30fc_30bf_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bstrike_2c_30d1_30e9_30e1_30fc_30bf_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bsub_2c_30d1_30e9_30e1_30fc_30bf_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bsup_2c_30d1_30e9_30e1_30fc_30bf_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5boutline_2c_30d1_30e9_30e1_30fc_30bf_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bdefault_5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cf_5bdisable_5d:1
        //
        // 残る 31 形（寄せ 2・影 3・選択肢マーカー 10・アンカー 16）は本腕が同じ受け皿へ
        // 転記するだけで、意味は消費側が与える。
        "f" => Instruction::Font { args },
        // ジャンプ `\j[ID]`: 運搬名の汎用コマンドへ
        // 引数列を記述順のまま転記する。ID の意味付け（URL・ファイル・イベント）は消費側。
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5cj_5bID_5d:1
        "j" => Instruction::GenericCommand {
            name: super::model::JUMP_TAG_CARRIER.to_owned(),
            raw_args: args,
        },
        // アンカーの開き `\_a[ID,r…]`: 第 1 引数を ID、
        // 以降を引数の列として記述順のまま転記する。ID が `On` で始まるかどうかは読まない
        // （どのイベントを送るかは消費側）。
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_a_5bID_2cr2_2cr3..._5d:1
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_a_5bOnID_2cr0_2cr1..._5d:1
        "_a" => decode_anchor(args),
        _ => decode_passthrough_tag(word, args, notes),
    }
}

/// `\_l[x,y]` → カーソル絶対位置。x/y は文字列のまま保持。
fn decode_cursor(args: Vec<String>) -> Instruction {
    let mut it = args.into_iter();
    let x = it.next().unwrap_or_default();
    let y = it.next().unwrap_or_default();
    Instruction::Cursor { x, y }
}

/// `\q[disp,target,refs...]` → disp/target 分離 ＋ 追加 references（順序保持）。
///
/// 引数が 2 つ未満なら欠けた分を空にするので「既定へ落とした」印を付ける。
fn decode_choice(args: Vec<String>, notes: &mut Vec<ReadNote>) -> Instruction {
    if args.len() < 2 {
        notes.push(ReadNote::ArgumentDefaulted);
    }
    let mut it = args.into_iter();
    let disp = it.next().unwrap_or_default();
    let target = it.next().unwrap_or_default();
    let references: Vec<String> = it.collect();
    Instruction::Choice(Choice {
        disp,
        target,
        references,
    })
}

/// `\_a[ID,r…]` → アンカーの開き。第 1 引数が ID、以降が引数の列（記述順・空のトークンも
/// 潰さない）。
///
/// 正典は ID の形を限っていないので、`\_a[]`（ID が空）でも「既定へ落とした」印は付けない。
fn decode_anchor(args: Vec<String>) -> Instruction {
    let mut it = args.into_iter();
    let id = it.next().unwrap_or_default();
    let references: Vec<String> = it.collect();
    Instruction::Anchor(Anchor { id, references })
}

/// n ウェイト単位を `Duration` へ（`\wN` = n × 50ms）。
fn wait_units(n: u64) -> Duration {
    Duration::from_millis(n.saturating_mul(WAIT_UNIT_MS))
}

/// `\_w[ms]` の引数（絶対ミリ秒）から待ち時間を求める。引数欠落・非数は 0ms
/// （「既定へ落とした」印を付ける）。
fn wait_absolute_ms(arg: Option<&String>, notes: &mut Vec<ReadNote>) -> Duration {
    let ms = arg.and_then(|s| s.parse::<u64>().ok()).unwrap_or_else(|| {
        notes.push(ReadNote::ArgumentDefaulted);
        0
    });
    Duration::from_millis(ms)
}

/// `\n[percent]` / `\n[half]` から比率を求める。
///
/// - `half` → 0.5。
/// - 数値 percent → percent / 100（`150` → 1.5・負値は符号付き保持）。
/// - 引数欠落・非数・有限でない数（`NaN`・`inf`・桁あふれの `1e40`）→ 既定 1.0（素の `\n` と
///   同等）。引数欠落のほかは「既定へ落とした」印を付ける
///   （引数欠落の `\n[]` は素の `\n` と同じ値なので印を付けない）。
fn newline_ratio_from_arg(arg: Option<&String>, notes: &mut Vec<ReadNote>) -> NewLineRatio {
    match arg.map(String::as_str) {
        Some("half") => NewLineRatio::new(0.5),
        Some(s) => match s.parse::<f32>() {
            Ok(percent) if percent.is_finite() => NewLineRatio::new(percent / 100.0),
            _ => {
                notes.push(ReadNote::ArgumentDefaulted);
                NewLineRatio::new(1.0)
            }
        },
        None => NewLineRatio::new(1.0),
    }
}

/// `\p[n]` の話者スコープ番号。引数欠落・非数は 0（「既定へ落とした」印を付ける）。
fn speaker_scope_n(arg: Option<&String>, notes: &mut Vec<ReadNote>) -> u32 {
    arg.and_then(|s| s.parse::<u32>().ok()).unwrap_or_else(|| {
        notes.push(ReadNote::ArgumentDefaulted);
        0
    })
}

// ───────────────────────────────────────────────────────────────────
// 寛容パススルー規則
//
// emo2 subset 外タグ・`\!`・不正トークンの吸収先。
// `\!` は `GenericCommand`（種別＋生引数保持）、それ以外（subset 外正準タグ・
// subset 外 bare＝**正典スコープ bare `\0`/`\1`/`\h`/`\u` を除く**・lexer Raw 断片）は
// 生情報を失わない `Raw` へ。いずれもエラーを送出せず解析を中断しない。
// `\q` 旧 2 連形はシーケンス依存ゆえ `decode_noted` の peekable 走査側で捕捉する
// （fold_legacy_q）。
// ───────────────────────────────────────────────────────────────────

/// subset 外の正準タグ（`\i` `\q*[..]` 等）→ 構文区切りのまま `Raw`
/// 保持。生情報を復元して失わない。
/// 腕の無い綴りなので「知らないタグ」の印を付ける。
fn decode_passthrough_tag(
    word: String,
    args: Vec<String>,
    notes: &mut Vec<ReadNote>,
) -> Instruction {
    notes.push(ReadNote::UnknownTag);
    Instruction::Raw(reconstruct_tag(&word, &args))
}

/// `\!` → `GenericCommand { name, raw_args }`。
///
/// 第 1 引数をコマンド種別 `name`、残りを生引数 `raw_args` として保持する
/// （意味解釈・構造化はしない）。引数が空（`\![]`）の場合は
/// 種別空・生引数空の汎用コマンドとし、情報を捨てずエラーも送出しない。
///
/// 印 `\![*]` もこの道で `MARKER_COMMAND` の汎用コマンドになる。
/// 台本から書けない名前は `Raw` にして印を付ける。
fn decode_passthrough_bang(args: Vec<String>, notes: &mut Vec<ReadNote>) -> Instruction {
    if args
        .first()
        .is_some_and(|name| is_reserved_command_name(name))
    {
        notes.push(ReadNote::ReservedCommand);
        return Instruction::Raw(reconstruct_tag("!", &args));
    }
    let mut it = args.into_iter();
    let name = it.next().unwrap_or_default();
    let raw_args: Vec<String> = it.collect();
    Instruction::GenericCommand { name, raw_args }
}

/// subset 外の bare タグ（`\i` `\j`・`\_n` `\__q` 等・**スコープタグを除く**）
/// → 綴りを `\` 付きで復元した `Raw` として保持し、生情報を失わない。
/// 正典スコープ bare 形 `\0`/`\1`/`\h`/`\u` は `decode_bare` で
/// `SpeakerScope` へ写像されるため、ここへは到達しない。
/// 腕の無い綴りなので「知らないタグ」の印を付ける。
fn decode_passthrough_bare(word: &str, notes: &mut Vec<ReadNote>) -> Instruction {
    notes.push(ReadNote::UnknownTag);
    Instruction::Raw(format!("\\{word}"))
}

/// `Raw` プレースホルダ用に `\word[args]` を概形再構成する（情報を失わないため）。
fn reconstruct_tag(word: &str, args: &[String]) -> String {
    if args.is_empty() {
        format!("\\{word}")
    } else {
        format!("\\{word}[{}]", args.join(","))
    }
}

#[cfg(test)]
#[path = "decode_font_tests.rs"]
mod font_tests;
