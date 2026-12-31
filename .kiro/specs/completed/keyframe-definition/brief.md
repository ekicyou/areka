# Brief: keyframe-definition

> 文法の正本は [doc/keyframe-grammar.md](../../../../doc/keyframe-grammar.md)。この spec は 2 章・3 章・5 章の surfaces.txt の側と 7 章の、読み取りと検証を作る。動かす所は作らない。

## Problem

シェルの作者が `keyframe.hop1{ … }` と `--keyframe,hop1` を書いても、areka は黙って捨てる。動かす側の spec が、それぞれ自分で文字を読み始めると、同じ書き方の読みが食い違う。

## Current State

- ブレスの見出しの表は `is_brace_name`（`crates/areka-parsers/src/shell/lexer.rs:156-170`）。`keyframe.*` は表に無く、`{` の直前の行なら見出しになるが、`decode.rs:220` が記録なしで捨てる。独自のブレスの前例は `balloon.名前`（転記 `shell/boxes.rs:82-89`・検証と畳み込み `crates/areka-emo-compose/src/boxes.rs`・同名は後の物で丸ごと置き換え）。
- 欄の分割は `[ ]` の中のカンマだけを守り、`( )` の中は割る（`lexer.rs:184-210`）。点の行と `easing` の行は、割る前の原文から読む必要がある。
- element の行の第 6 欄から後ろは、原文のまま `ElementOptions` に入る（`decode.rs:241-248`・`model.rs:74-103`）。読むのは `--clipping` だけで、ほかはまとめて「描画に映さない」の警告になる（`element_options.rs` 99 行）。原文は正規化で落ちる（`crates/areka-emo-compose/src/fold.rs:548-572`）。
- animation の行で読むのは `interval`・`option`（警告だけ）・`pattern*`（`decode.rs:475-514`）。`animation*.name` も `animation*.keyframe` も記録なしで落ちる。
- 同じサーフェスの中で element の番号は一意でない（同じ番号でも両方を残す・`fold.rs:249-318`）。
- 記録は `ShellIssue` を積み、読み込みの入口がまとめて出す（`model.rs:397-442`・`crates/areka-emo-present/src/shell_target.rs:451-458`）。
- CSS の形は dola の `CssEasing` が `FromStr` で読む。`em`・`lh`・`%`・`@` の読み手は文字の側に在る（`crates/areka-emo-text/src/state.rs` の `parse_cursor_coord`）。

## Desired Outcome

キーフレームの定義と、element・アニメーションの行からの参照が、型の付いた値になって合成の側まで届く。読めない所は文法の 7 章のとおりに記録され、残りは生きる。動かす側の spec は、文字を 1 つも読まずに済む。

## Approach

`balloon.名前` の前例に沿い、転記（`areka-parsers`）と検証・畳み込み（`areka-emo-compose`）に分ける。値は「target の種類・成分・単位つきの数」にして渡し、`em`・`%` を物理の数へ直すのは当てる側に任せる（相手の大きさが要るため）。割合は読んだ所で 1 を全部とする数に揃える。`hop` と `swing` は同じ文法の文字列を crate に持ち、同じ読み手で読む。

## Scope

- **In**: `keyframe.*` ブレスの読み取り・2 章の全部の行・3 章の 13 個の `target` の値と単位（`offset-distance`・`offset-distance-rotate` と `offset-path` は書き方だけ決まっていて作るのは後の段。ここでは「まだ使えない」と記録する）・点の並べ替えと後勝ち・`default`・CSS の形（dola の読み手を使う）・`option,shared`（`infinite` でない定義では行を無視して記録。定義に「分け合う」の印を持たせて渡す）・合成と循環・`hop` と `swing`・element の行の `--name`・`--keyframe`・`--transform-origin`・再生のオプション（効く範囲の決まり。`option,shared` の定義に当てた再生のオプションは無視して記録）・サーフェスブレスの `keyframe,名前`（サーフェス自身に当てる）・`animation*.keyframe`（どちらも `--transform-origin` を含む）・`animation*.name`（`seriko-script-triggers` が先に読んでいなければ）・固有名の重なり・7 章の記録・`NormalizedElement` と面の型への受け渡し・`doc/compat-architecture.md` §8 の行・決定論のテスト。
- **Out**: 動かすこと・描くこと・画像の読み込み・台本の命令・台本の引数の読み。ただし、値と再生のオプションの読み手は、台本の側（`keyframe-script-control`）からも呼べる形に置く。

## Boundary Candidates

- 転記（`crates/areka-parsers/src/shell/`）と、検証・畳み込み（`crates/areka-emo-compose/src/`）。
- 値・単位・割合の読み手（2 つの入口で共有）。

## Out of Boundary

- 正典の `--scaling`・`--alpha` を描くこと（`element-transform-draw`）。
- `\![bind,…]` や `\![anim,…]` での名前の使い方（`seriko-script-triggers`）。

## Upstream / Downstream

- **Upstream**: なし（dola の CSS の読み手は着地済み）。
- **Downstream**: `element-keyframe-motion`・`element-keyframe-image`・`keyframe-script-control`・`balloon-window-keyframe`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `seriko-script-triggers`（`animation*.name` の読み取りの持ち主。先に着いた方が読み、後の方は使う）・`seriko-animation-options`（`decode_animations` を触る）・`element-transform-draw`（`element_options.rs` を触る）・`shell-surfaces-split-files`（分けた surfaces のファイル）。

## Constraints

- 今あるシェルの読みと記録を変えない（キーフレームを書いていないシェルで差が 0）。
- 記録の無い失敗を作らない。
- `decode.rs` は 861 行なので、新しい読み手は別のファイルに置く。
- 規模の見立て: 17〜21 タスク。

## 要件の段で決めること

1. `--name` の無い element の見分けで、同じ番号が 2 つ在るとき（推し: 番号と登場の順で見分ける）。
2. `keyframe.*` と同じ名前の `animation*.keyframe` だけを持ち pattern の無い番号の扱い（推し: 描く物が無いので記録して無視。空の animation を作らない）。
3. 分けた surfaces のファイルにまたがる同名の後勝ちの順（読み込む順）。

## 2026-12-25 棚卸62の再測定（main 126e0f177）

- 要件・設計・タスク（27）が `main` に在る。触るファイルと手順は `design.md`・`tasks.md` が正本。先に要るものは無い。優先度の区分: A。
- 前提の変化: 棚卸61 の後に着地した 5 本は、この設計が触るソースを変えていない。行数も設計のまま（`decode.rs` 885・`fold.rs` 659・`world.rs` 581・`shell_target.rs` 992）。
- `Cargo.lock` の席は要る: `crates/areka-emo-compose/Cargo.toml` に `dola` の行を足すと、`Cargo.lock` の `areka-emo-compose` の並びに 1 行増える。外のクレートは増えない。
- `crate-tangle-*` との並び: `survey`・`owners`・`interface` は `Cargo.lock` の席を取るので並べない。`tests-home` は dev の依存を整理するので、席を取る見込み。`src-folders` は `areka-emo-compose` と `areka-emo-present` の直下（どちらも 125 本）を動かすので並べない。どれかと並べるには、席を取らないことが先に決まっている必要がある。
- `src-folders` の後に始めるときは、`fold.rs`・`world.rs`・`shell_target.rs` の道と、設計の新しいファイルの置き場を引き直す。
- ほかの設計との食い違い: `shell-tooltip` の設計は `Token::Brace` に原文を足し、この設計は `lex_with_lines` が別の並びで返す。先に着地した側に、後の側が合わせる。`shell_target.rs` はどちらも先に分ける。
- 同じ番号の element は「番号と、同じ番号の行の中の何行目か（描かない行も数える）」で見分ける（`crates/areka-emo-compose/src/origin.rs` の `PathStep::Element`）。
- 古くなった記述: Current State の「読むのは `--clipping` だけ」「原文は正規化で落ちる」と行の番号、Constraints の「`decode.rs` は 861 行」「17〜21 タスク」。

## 申し送り（`composite-shell` より・2026-12-28）

- `ElementPath` に借り口の欄（`LenderId`）が増えた。画像の道を作るときは `ElementPath::new`（自前）か `lent`（相手）を使う。
- 借りたサーフェスは、`shell_weave_copy.rs` が相手の行を写して作る。`@keyframes` と `element` の新しいオプションを借りた絵でも効かせるかと、相手の `@keyframes` の名前を自前とどう分けるかを、設計で決める。
- 記録の関数を移す先に決めていた `shell_target_issue_log.rs` は、もう在る（235 行）。その分のタスクは要らない。
- 読み込みの入口は `load_shell_target_from(ShellSource, …)` に変わった。今の行数: `shell_target.rs` 957、`shell/decode.rs` 954、`fold.rs` 684、`world.rs` 614。
- 出どころ: `composite-shell/design.md`「変えるファイル」・「取り込み（`shell_weave*.rs`）」、作者向けの文書 `doc/composite-shell.md`。
