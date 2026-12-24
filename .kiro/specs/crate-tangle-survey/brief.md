# Brief: crate-tangle-survey

## Problem

- **areka の開発者**: クレートの構成の調べは、今は 1 回きりの手作業の読み（構成図 https://claude.ai/artifact/UaKSHW5nKHPfJJszKkDMvZ ）しかない。整理の spec を 1 本着地させるたびに、どこまでほどけたかを同じ物差しで測り直せない。
- 一度ほどいた所が、後の spec でまた絡まっても気付けない（再公開を足し直す・上向きの口を足す・本体が下の段を直接名指す）。

## Current State

main `1c55c5bf` で、構成図は次の手順で作られた。

- `cargo metadata --no-deps` でワークスペースの依存を取り出し、通常の依存（dev と optional を除く）で依存の段と、別の依存を通しても届く重複を数えた。
- 上向きの口は `pub struct …Hooks` と `BodySystems` を探して中身を読んだ。
- 再公開は `pub use` と、各クレートの `use` の道を数えた。
- 数えた結果: クレート 43（製品 27）・依存の段 9・内部依存 122 本のうち重複 72 本・上向きの口 27・本体の中のテストの木 約 29,000 行・src の直下のファイル emo-text 200／runtime 205／placement 177／session 168。
- 似た道具: `crates/ukadoc-survey`（調べの道具のクレート）・`crates/tool-bindings`・`tools/*.ps1`。

## Desired Outcome

- 1 本のコマンドで、上の数をいつでも測り直せる。走りは 1 分以内。
- 出力は ASCII の数行の要約と、細部を書いた機械で読める形（JSON など）のファイル。
- 各数に「前の値との差」を出せる。整理の spec は、着地の前後でこの数を比べて報告する。
- ほどいた所が絡まり直したら赤にできる。どの数を門にするかは、整理の spec が 1 本ずつ足していく。

## Approach

- 道具のクレートを 1 つ足す（`ukadoc-survey` と同じ置き方）。`cargo metadata` の JSON と、ソースの字面の走査だけで数える。コンパイルはしない。
- 数える物:
  1. クレートごとの依存の段・直接の依存・重複した依存。
  2. 型の入口: 別のクレートの型を `pub use` で再公開している所と、同じ型を何通りの道で引いているか。
  3. 上向きの口: 関数ポインタのフィールドを持つ `Resource` の束と、その口の数。
  4. テストの置き場: 試す物の持ち主でないクレートにあるテストの木と行数。
  5. `src/` の直下のファイルの数と、接頭辞の集まり。
- 門（赤にする決まり）は、許す値を書いた表を 1 つ持ち、表より悪くなったら赤にする。表の値は、整理の spec が着地するたびに締める。

## Scope

- **In**: 道具のクレート・数える 5 つの物・要約と JSON の出力・前の値との差・許す値の表と門・道具の使い方の文書（`doc/` に 1 ページ）。
- **Out**: 構成を直すこと（`crate-tangle-owners` から後の 4 本）・絵の出力（構成図は作らない）・`test-all.ps1` に段を足すこと（要件の段の議題）。

## Boundary Candidates

- 数える部分（5 つの物）。
- 出力と差の部分。
- 門の部分（許す値の表）。

## Out of Boundary

- ワークスペースの外の依存（crates.io のクレート）の調べ。

## Upstream / Downstream

- **Upstream**: なし。
- **Downstream**: `crate-tangle-owners`・`crate-tangle-interface`・`crate-tangle-tests-home`・`crate-tangle-src-folders`（どれも着地の前後でこの道具の数を比べ、門の表を締める）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `ukadoc-survey` の置き方・`tools/test-all.ps1`。

## Constraints

- 区分 A・版に縛らない列。規模の見立て S〜M（5〜8 タスク）。Opus。
- 時期: 触るのは新しいクレートと `Cargo.toml` の members の 1 行だけなので、v0.4.0 の割り込みでいつでも取れる。`crate-tangle-owners` より先に着地させる。
- 道具の名前は areka 本体でないので `areka-` を付けない。端末へ出す文は ASCII だけ。
- 数える決まりの分岐（重複の判定・再公開の判定・口の判定）には、小さな手作りのワークスペースを使った決定論テストを置く。

## 要件の段で決めること

1. 道具のクレートの名前（`crate-tangle-` の spec と 1 語で引ける形か、`ukadoc-survey` に倣った `crate-survey` か）。
2. 門を `test-all.ps1` の段にするか、整理の spec が手で回すだけにするか。
3. 上向きの口の見分け方: 関数ポインタのフィールドを持つ `Resource` を全部数えるか、背骨のクレートに限るか（`wintf::ecs::cursor::CursorQuery` のような前例も数えるか）。
4. 同じ型を何通りの道で引いているかを、字面の `use` だけで数えるか、`rustdoc` の JSON を使うか。

## 2026-12-25 棚卸62の再測定（main 126e0f177）

- 前提の変化: 要件・設計・タスク（22）が `main` に在る。クレートは 43 から 44 になった（`flele`）。`cfg_attr` の中の `path` は今も 0 件で、同じ名前のクレートは無い。設計の参考の数は main `42f78cf` の物なので、7.1 で違いの理由を書く。
- 触るファイル: 新しい `crates/crate-survey/` と `doc/crate-survey.md`・`Cargo.lock`・`THIRD-PARTY-NOTICES.md`・`doc/README.md`（表の 1 行）・`structure.md`。根の `Cargo.toml`（members は `crates/*`）・`tools/test-all.ps1`・今あるクレートのソースには触らない。Constraints の「members の 1 行」は古い。
- 並べられる相手: `Cargo.lock` に触らない spec。並んだ spec が着地して数が動いても困らない（テストは見本だけで数え、許す値の表は 0 行。整理の spec は自分の着手のときに前の値を取り直す）。`msix-app-identity`・`keyframe-definition` は `Cargo.lock` を変えるので並べない。
- 規模: 22 タスク。分割なし。先に要るもの: 無し。
- 優先度の区分: A。`/kiro-validate-design` から始める。
- 見つけた穴: 無し（門を `test-all.ps1` の段にしないことは要件で決まった）。
