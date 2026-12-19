# Brief: keyframe-definition

> 文法の正本は [doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md)。この spec は 2 章・3 章・5 章の surfaces.txt の側と 7 章の、読み取りと検証を作る。動かす所は作らない。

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

- **In**: `keyframe.*` ブレスの読み取り・2 章の全部の行・3 章の 13 個の `target` の値と単位（`offset-distance`・`offset-distance-rotate` と `offset-path` は書き方だけ決まっていて作るのは後の段。ここでは「まだ使えない」と記録する）・点の並べ替えと後勝ち・`default`・CSS の形（dola の読み手を使う）・`option,shared`（`infinite` でない定義では行を無視して記録。定義に「分け合う」の印を持たせて渡す）・合成と循環・`hop` と `swing`・element の行の `--name`・`--keyframe`・`--transform-origin`・再生のオプション（効く範囲の決まり。`option,shared` の定義に当てた再生のオプションは無視して記録）・サーフェスブレスの `keyframe,名前`（サーフェス自身に当てる）・`animation*.keyframe`（どちらも `--transform-origin` を含む）・`animation*.name`（`seriko-script-triggers` が先に読んでいなければ）・固有名の重なり・7 章の記録・`NormalizedElement` と面の型への受け渡し・`doc/COMPAT_ARCHITECTURE.md` §8 の行・決定論のテスト。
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

## 2026-12-19 棚卸58の再測定（main f4274d0dd）
- 前提の変化: `seriko-interval-combinations`・`shell-hover-animation` が `crates/areka-parsers/src/shell/` に `interval.rs`（新しいファイル）と `Interval::Combined`・`Interval::Hover` を足した。`decode.rs` は 828 行（Constraints の 861 行は古い）・`model.rs` は 781 行。行の番号がずれた: `is_brace_name` は `lexer.rs` の 164 行目、element のオプションの原文は `decode.rs` の 248 行目、`decode_animations` は 447 行目から、`ElementOptions` は `model.rs` の 91 行目、`ShellIssue` は 540 行目。
- 触るファイル: `crates/areka-parsers/src/shell/{lexer.rs 210, decode.rs 828, model.rs 781, element_options.rs 99}` と読み手の新しいファイル・`crates/areka-emo-compose/src/{normalized.rs 127, fold.rs 620}` と検証・畳み込みの新しいファイル・決め次第で `crates/areka-emo-present/src/shell_target.rs`（記録を出す所）・台帳 `assets.toml`・`doc/COMPAT_ARCHITECTURE.md` §8。
- 1 本だけの席: CSS の形の読み手は dola の `CssEasing` だが、`areka-parsers` も `areka-emo-compose` も今は dola に依存しない。どちらかに dola を足すと `Cargo.lock` を取る。emo-text の新しいファイルは無い。
- 規模: 17〜21 タスク。分割の案: なし。畳む候補: なし。先に要るもの: 無し。
- 同じウェーブに置けない: `seriko-animation-options`（`decode.rs` の `decode_animations`・`model.rs` の `Animation`・`Animation` に欄を足すなら `fold.rs`）・`window-snap-other-windows`（`decode.rs`・`model.rs`）・`element-transform-draw`（`element_options.rs`・`normalized.rs`）。v0.4.0 の 2 本と重なるので、v0.4.0 の公開の前の割り込みには入らない。
- 優先度の区分: A。要件定義のモデル: Opus（転記と検証の分け方は `balloon.名前` の前例に乗る）。
