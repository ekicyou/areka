# Brief: digit-element-surface-first

## Problem

element の行のファイル名の欄に数字だけを書いたとき（`element1,overlay,200,0,0`）、今の areka は `200.png` が在ればその画像を置き、無ければサーフェス 200 を子として置く。サーフェス 200 と `200.png` の両方が在るシェルでは、areka も SSP も `200.png` を描くので、子のサーフェスを置く areka の書き方が使えない。

開発者の決め（2026-12-15）: 両方が在るときは **サーフェス 200 を先に見る**。こうすると作者は、areka では子のサーフェス、SSP では `200.png`（SSP は欄の拡張子を補って画像を探す）という縮退の形を作れる。`200.png` は子のサーフェスを 1 枚に焼いた代わりの絵として置けばよい。

## Current State

- 2026-12-12 のコミット `12d40bd9a`（feat(shell): 数字だけの element定義は、同じ名前の画像が在ればその画像として読む）で、画像を先に見る形になった。
- 読み替えは `crates/areka-emo-present/src/shell_target_digit_image.rs` の `resolve_digit_images` の 1 か所。`surfaces.txt` を読んだ直後に、`<数字>.png` が在る欄をそのファイル名へ書き換える（`shell_target.rs:399` から呼ぶ）。このときは `EmoWorld` がまだ無く、サーフェスが在るかは見ていない。
- 両方が在るときは `log_shadowed_surfaces` が `warn!` を 1 行残す（`shell_target.rs:493`・`world` ができた後）。
- 画像として読んだ欄の `--clipping` の警告を消す `is_stale_issue` がある。
- 欄の読み分けの定義点は `crates/areka-emo-compose/src/nesting.rs` の `element_kind`（数字だけならサーフェスの番号）。
- 同じ決まりを書いた文書: `doc/keyframe-grammar.md`（数字だけの欄の読み方）・`doc/COMPAT_ARCHITECTURE.md` §8 の表の行・`doc/ideas/easing-grammar-2026-12-12.md` の決め 86（理由・弱点・採らなかった形）・`.kiro/specs/element-keyframe-image/brief.md`（`image` の値の数字だけの欄）。
- テスト: `shell_target_digit_image_tests.rs`・`shell_target_nesting_tests.rs`・`crates/areka-emo-compose/src/nesting_kind_tests.rs`・`tests/fixtures/surface-nesting/surfaces.txt`。

## Desired Outcome

数字だけの欄 `200` の読み方:

| サーフェス 200 | `200.png` | areka | SSP |
|---|---|---|---|
| 在る | 在る | サーフェス 200 を子として置く | `200.png` を描く（縮退） |
| 在る | 無い | サーフェス 200 を子として置く | 部品を描かない |
| 無い | 在る | `200.png` を描く（`--clipping` も効く） | `200.png` を描く |
| 無い | 無い | 今までどおり、無い番号として警告し、その element だけ描かない | 部品を描かない |

- 「サーフェスが在る」は、`surface*`ブレスで定義されたサーフェスと、ブレスを持たずファイル名の慣習（`surface<数字>.png`）だけで建つサーフェスの両方を数える（`areka-P0-surface-element-nesting` 要件 1.8 と同じ）。
- 名前の比べ方（綴りのまま・`0200` は `0200.png` だけに当たる・大小文字は問わない）は今のまま。
- 文書（上の 4 つ）を新しい順に書き直す。決め 86 は「サーフェスを先に見る・理由＝SSP への縮退を作者が作れる」に改め、前の形（画像が先）を採らなかった形へ回す。

## Approach

`resolve_digit_images` で欄を画像のファイル名へ書き換える前に、その番号のサーフェスが在るかを見て、在れば書き換えない。読み込みの直後で `EmoWorld` がまだ無いので、在るかどうかは `Shell` の `surfaces`（ブレスの番号）とシェルのフォルダのファイル名（`surface<数字>.png`）から求める。`EmoWorld` を作った後に回す形も選べるが、画像として焼く一覧と合成の畳み込みが書き換えの後の欄を読むので、今の位置で決める方が触る所が少ない。どちらにするかは設計の段で決める。

## Scope

- **In**: 数字だけの欄で、サーフェスと画像の両方が在るときにサーフェスを先にすること。在るかどうかの求め方。両方が在るときのログの扱い。テストの付け替え。上の 4 つの文書の書き直し。
- **Out**: 数字だけの欄そのものの書き方を変えること（`surface:200` などの別の綴り）。SSP の側の読み方。キーフレームの `image` の値の読み方の実装（`element-keyframe-image` が同じ関数を通すので、この spec の決まりにそのまま従う）。

## Boundary Candidates

- 欄の読み替え（`shell_target_digit_image.rs`）
- サーフェスが在るかどうかの求め方（ブレスの番号＋ファイル名の慣習）
- ログ（両方が在るのは作者が狙った縮退の形になったので、`warn!` のままにするか、`debug!` などへ下げるか）

## Out of Boundary

- 合成と描画（`areka-emo-compose`・`areka-emo-atlas` の描く側）は変えない。読み替えの結果が「画像の欄」か「番号の欄」かが変わるだけ。
- `element_kind` の判定（数字だけならサーフェスの番号）は変えない。

## Upstream / Downstream

- **Upstream**: 完了 spec `areka-P0-surface-element-nesting`（子のサーフェスを置く仕組み）・`areka-P0-shell-implicit-surface`（ファイル名の慣習だけで建つサーフェス）・コミット `12d40bd9a`（画像を先に見る今の形）。
- **Downstream**: `element-keyframe-image`（`image` の値の数字だけの欄を `resolve_digit_images` に通す。この spec の後に着手すれば、新しい順にそのまま乗る。先に着手するなら、brief の該当の行をこの spec の順に読み替える）。SSP の側との文法の議論（`doc/keyframe-grammar.md` は SSP に採られることがある）。

## Existing Spec Touchpoints

- **Extends**: なし（完了 spec の決まりを改める。完了 spec の文書は直さず、正本の `doc/` を直す）
- **Adjacent**: `element-keyframe-image`（同じ関数を使う）・`keyframe-definition`（シェルの読み手を触る）・`seriko-animation-options`（シェルの読み手）

## Constraints

- 今在るシェルの絵を変えるのは「サーフェスと `<数字>.png` の両方が在り、数字だけの欄を書いている」シェルだけ。手元の SSP に入っているシェルの element の行 5,425 本に数字だけの欄は 0 本（2026-12-12 の測り・決め 86）なので、影響はほぼ無い。
- 区分 A（開発者が起票を頼んだ）・規模 S（3〜5 タスク）・Fable は不要（−）・待つ物なし。触るのは `areka-emo-present` の `shell_target_digit_image.rs`・`shell_target.rs` とそのテスト、上の 4 つの文書。

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）

- 前提の変化: `seriko-animation-options` が着地した。数字だけの欄の読み（`resolve_digit_images`・`log_shadowed_surfaces`・`is_stale_issue`）は変わっておらず、`shell_target.rs` から呼ぶ行も 399・455・493 のまま。`element-keyframe-image` の brief の Constraints は、もう「サーフェスが先」に直っている（Current State の 12 行目は古い順のまま）。
- 在るかどうかの材料は呼ぶ所に揃っている: ブレスの番号は `shell.surfaces`、ファイル名の慣習のサーフェスは先に求めた `selection.images`（番号の表）。`EmoWorld` を待つ形にする理由は無い。
- 触るファイル: `crates/areka-emo-present/src/{shell_target_digit_image.rs 82, shell_target.rs 994}`（`shell_target.rs` は呼ぶ行の書き換えだけ＝足せるのは 6 行）・テスト `shell_target_digit_image_tests.rs`（122）・`shell_target_nesting_tests.rs`（146）・`doc/keyframe-grammar.md`（143・150 行目）・`doc/COMPAT_ARCHITECTURE.md` §8 の 411 行目・`doc/ideas/easing-grammar-2026-12-12.md` の決め 86（22・229〜231 行目）。依存の足し外しは無い。
- 規模: 3〜5 タスク。分割の案: なし。先に要るもの: 無し。v0.4.0 の残り 4 本とは重なり 0。
- 同じウェーブに置かない相手: `keyframe-definition`（決めしだいで `shell_target.rs`）・`element-keyframe-image`・`composite-shell`・`surfaces-basepos`・`shell-surfaces-split-files`・`config-parse-diagnostics`（どれも `shell_target.rs`）。`element-transform-draw` とは重ならない。
- 優先度の区分: A（開発者が起票を頼んだ）。要件定義のモデル: Opus。
