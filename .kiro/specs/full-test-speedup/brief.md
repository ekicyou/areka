# Brief: full-test-speedup

> 2026-12-27 `/kiro-discovery` で起票。出どころは `mcp-shiori-query` の完了の全体テスト（コミット `40c561c5a`）の記録。

- 優先度の区分: A（開発者が起票を頼んだ）。版に縛らない（道具と手入れ）。

## Problem

全体テスト（`tools/test-all.ps1`）に時間がかかり、spec の着地を待たせる。排他テストの机は 1 つなので、1 回の長さがほかのセッションの待ちにもなる。直列に走る段の合計は、2026-12-27 の約 44 分から 2027-01-01 の約 62 分へ延びた。

どの変更でも全部のテストを流している。変更と関係のないテストや、道具の自己検査も毎回走る。

## Current State

- **段ごとの所要**: 直列に走る段のうち長いのは、`x64 workspace tests` 2,101 秒・`build x64 tests` 678 秒・`gui tests` 183 秒。直列の段の合計は約 51 分。
- **時間の偏り**: `x64 workspace tests` が出した結果 220 件の所要の合計は 2,020 秒で、上位 6 本の合計が 1,615 秒（80%）を占める。

  | 実行ファイル | 所要（秒） | 通った本数 |
  |---|---|---|
  | `areka`（bin） | 363 | 2,221 |
  | `areka-session` | 358 | 1,244 |
  | `areka-emo-text` | 342 | 1,774 |
  | `areka-runtime` | 217 | 1,896 |
  | `areka-emo-present` | 207 | 805 |
  | `areka-emo-text` の `visual_tree_answer_test` | 129 | 20 |

- 上の秒数は、検査の組・トークの確保のテスト・ほかのセッションの作業と重なった走行の値。単独の所要ではない。
- **1 本で 60 秒を超えたテスト**: 8 本。
  - `areka-emo-text` の lib の 6 本: `a_painter_rebuilt_in_the_same_frame_borrows_the_pictures_and_keeps_the_pixels`・`a_horizontal_row_shares_its_pictures_between_the_two_paths`・`baked_and_placed_emoji_match_the_direct_draw`・`baked_and_placed_vertical_emoji_match_the_direct_draw`・`rows_on_display_keep_their_pixels_while_glyphs_are_added_to_a_fading_row`・`rows_on_display_keep_their_pixels_while_moving_glyphs_settle`。6 本とも、2026-12-25 の `34e56ca5e`（`emo-text-color-glyph-reuse`）が足したファイルに在る。
  - `areka-emo-present` の `keyed_out_pixels_let_clicks_through_and_the_rest_stay_inside`。ファイルは 2026-09-24 から在る。
  - `visual_tree_answer_test` の `emo2_vertical_typing_and_arrow_scrolls_match_a_fresh_region`。ファイルは 2026-11-29 から在る。
- `areka`・`areka-session`・`areka-runtime` は、60 秒を超えたテストが無い。どのテストが重いかは分かっていない。
- **直列の実行**: `cargo test --workspace` は実行ファイルを 1 つずつ順に走らせる。遅いテストが 1 本残ると、ほかのスレッドが空く。
- **機械の空き**: 走行の終わり近く（doc テストのあたり）で 24 秒測ると、CPU は 61〜73%、メモリのコミットの使用率は 91〜99%（空きの物理メモリは 3.0〜4.9 GB）だった。ほかのセッションの分も含む。遅いテストが走っている間の値は測っていない。
- **並べて走る段**: 検査の組では `bindings api guard` が 638 秒、`perf loop selftest` が 326 秒、`bindings drift check` が 164 秒、`encoding check` が 158 秒。トークの確保のテストは 3 組で 295・292・461 秒。どちらも `x64 workspace tests` と同時に走る。
- **2027-01-01 の実測**（残っていた全体テストの記録の比べ。12-27 は `71e70b059`、01-01 は `000920e18`。どちらも緑で、ほかのセッションの負荷を含む）:

  | 直列の段 | 12-27（秒） | 01-01（秒） |
  |---|---|---|
  | `build x64 tests` | 623 | 889 |
  | `x64 workspace tests` | 1,796 | 2,532 |
  | `gui tests` | 122 | 178 |

  - `x64 workspace tests` の所要の約 8 割は、`areka-session`・`areka-emo-text`・`areka`・`areka-runtime`・`areka-emo-present` の 5 クレートが占める。
  - 負荷による揺れが大きい。`areka-session` の lib は同じ 1,417 本で、619 秒の回と 387 秒の回があった。
  - テストも増えた。`areka-emo-text` の lib は 1,774 本から 2,005 本になり、312 秒から 390 秒へ延びた。`nicxlive` の約 70 秒が加わった。
  - 検査の組では `perf loop selftest` が 539 秒、`bindings api guard` が 463 秒、`impl check` の 3 段が計 496 秒だった。検査の組は x64 のテストより先に終わるので、段の合計には足されない。CPU は取り合う。
- **変更したクレートと、それに依存するクレートのテストだけを流す場合の試算**: 直近のコードの PR 12 本に 01-01 の秒数を当てはめると、`x64 workspace tests` の所要は平均で約 28% 減る。12 本のうち 7 本は下の層のクレートを触り、ほぼ全部のテストが対象になる。クレート単位の絞り込みだけでは足りない。
- **並べる仕組みの前例**: `tools/test-all.ps1` は、トークの確保のテスト 3 組を、建て済みの実行ファイルから別のプロセスで起こしている。

## Desired Outcome

- どのテストに時間がかかるかが、1 本ごとの秒数で分かる。
- 全体テストの所要が短くなる。
- テストごとに、いつ流すかが決まっている。テストと確かめる中身は全部残り、どのテストも `/release` の前までに必ず流れる。
- 遅いテストが新しく入ったときに気づける。

## Approach

### 決め

- 調べることも、この spec の仕事に含める。
- 遅くても負荷の低いテストには、並べて走らせる案を検討する。
- テストを流す時機を分けてよい。毎回の全体テストで、全部のテストを流さなくてよい。

### 提案（未決・要件の議題）

1. **1 本ごとに測る**: 上位 6 本の実行ファイルを、ほかの負荷が無い状態で走らせ、1 本ごとの所要と CPU の使用率を記録する。待っているだけのテストと、計算が重いテストを分ける。`34e56ca5e` の前後で `areka-emo-text` の所要も比べる。
2. **実行ファイルを並べて走らせる**: 遅くて負荷の低いものから、2〜3 本を同時に起こす。メモリのコミットが上限に近いので、同時に走らせる数はメモリの実測で決める。
3. **重いテストを軽くする**: 絵を大きく描きすぎていないか、同じ準備を何度もしていないか、組み合わせを 1 本ずつ全部描いていないかを見る。
4. **遅いテストを知らせる**: 全体テストの終わりに、所要の長い実行ファイルとテストを数行で出す。
5. **流す時機を 3 つに分ける**:

   | 区分 | 対象の案 | 流すとき |
   |---|---|---|
   | 毎回 | 速いテスト、リポジトリ全体を見張るテスト（`log-capture-kit` など） | spec の完了のたび |
   | 関係するときだけ | 道具の自己検査、`nicxlive`、`flele` | その道具・クレートか、その依存先を変えたとき |
   | 重いテスト | 1 本で 60 秒を超える画素の比べ、`alloc_talk_*` | 描画かトークの経路を変えたときと、`/release` の前 |

   - 道具の自己検査から始める。製品のテストを減らさずに CPU が空く。短くなる秒数は測っていない。
   - 変更と関係があるかを判定できないときは、全部流す。
   - 重いテストを毎回から外すと、赤の発見が遅れる。どの経路の変更で流すかを、要件で決める。
6. **全体テスト済みの印を分ける**: `/release` は spec.json の `full_test` を見て、全体テストの回し直しを省く。毎回の分だけが緑のときに今の印を書くと、流していないテストを緑と読み違える。毎回の分と全部の印を分けるか、全部を流したときだけ印を書く。

## Scope

- **In**: 1 本ごとの所要の測定、`tools/test-all.ps1` の走らせ方、テストを流す時機の仕分け、仕分けに合わせた `/kiro-complete`・`/release`・`/update` の手順と `full_test` の印の直し、遅いテストの直し、遅いテストの知らせ。
- **Out**: テストを消すこと・確かめる中身を減らすこと。ビルドの時間。負荷の下で赤になるテストの直し（`areka-test-parallel-flakes`）。赤のテストの回し直し（`impl-check-tools`）。

## Constraints

- 並べ方を変えると、並べたときだけ赤になるテストが増えうる。`areka-test-parallel-flakes` の件と `areka-session` の揺れを先に読む。
- `gui_` のテストは 1 本ずつ走らせる。トークの確保のテストは、組ごとに別のプロセスで走らせる。
- `-j 4` は、ビルドがページングの不足（os error 1455）で落ちるのを避けるための値。
- 測定は 1 回 10 分くらいで終わる形にする。静かな CPU で比べる測定は、負荷テストの机を取る。
- 描いた絵の比べは実 GPU で行う。

## Boundary Candidates

- 測る道具と知らせ / 流す時機の仕分けと印 / 走らせ方 / 重いテストの直し

## Upstream / Downstream

- **Upstream**: なし。
- **Downstream**: 全体テストを走らせるすべての spec の着地。

## Existing Spec Touchpoints

- `areka-test-parallel-flakes`: 並べたときの揺れの持ち主。
- `impl-check-tools`: 全体テストの記録を読む道具を作る。記録の読み方を分け合える。

## 申し送り（menu-thumbnail-preview より・2026-12-27）

- `areka` の試験の実行ファイルは、走るほどメモリが増え、終わりに最大 6.5 GB を使う。背骨の足場が GPU の装置を放さないためである。直しは `spine-gpu-device-release` が持つ。
- 同時に走らせる数をメモリの実測で決めるなら、この増え方を先に見込む。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- **始める時期**（並べ方と重いテストの直し。道具の自己検査の仕分けは、どの着地も待たずに始められる）: `crate-tangle-tests-home` と `spine-gpu-device-release` の着地の後。前者は `areka` の実行ファイルのテストを背骨のクレートへ移すので、実行ファイルごとの秒数が変わる。後者は `areka` のテストのメモリの増え方を変え、同時に走らせる数の決め方が変わる。今測った値で設計すると、測り直しになる。
- `nicxlive-rs` が `tools/test-all.ps1` に段を足す。この spec は同じファイルの走らせ方を組み替えるので、その着地も待つ方がよい。
- `alloc_talk_*` は、`tools/test-all.ps1` が `areka` の実行ファイルから名前で起こしている。引っ越しの後の置き場を先に確かめる。
- 測るときは、ほかの負荷の無い状態が要る（排他テストの机と実装の机のひとり占め）。測りは 1 回 10 分くらいに分ける。並べ方の確かめに、全体テストが前と後で 1 回ずつ要る。
- 規模: 8〜12 タスク。優先度の区分: A。要件定義のモデル: Opus。

## 申し送り（impl-check-tools より・2027-01-01）

- 全体テストの記録を読む道具 `tools/impl-check-rerun.ps1` が入った。読み手は `tools/impl-check-common.ps1` の `Read-TestLog` と、`impl-check-rerun.ps1` の `Read-StepList` である。段の見出し `==> <段>`、終わりの一覧 `==== results (`、`OK`／`FAIL`／`SKIP` の行、終わりの行 `red: N steps`／`all steps green` の形を読む。`tools/test-all.ps1` の出力の形か走らせ方を変えるなら、この読み手と自己検査（`tools/impl-check.selftest.ps1 rerun`）も直す。
- 実行ファイルを並べて走らせると、記録の中で出力が混ざりうる。読み手は、1 つの実行ファイルの出力が続けて書かれることを前提にしている。
- 検査の組に 3 段（`impl check break`・`impl check warnings`・`impl check rerun`）が増えた。混んだ机での実測は、`break` が 340 秒、`rerun` が 250 秒だった。

## 申し送り（spine-gpu-device-release より・2027-01-01）

- **変わった事実**: 足場が GPU の装置を放すようになり、テストのプロセスの最大が減った（`--test-threads=4`・前と後で 1 回ずつ・ほかの作業場のビルドと重なった走り）。
  - `areka`（`alloc_talk_*` の 3 組を外す）: 474 スレッド・2,874 MB → 165 スレッド・991 MB。
  - `areka-session`（通し）: 1,016 スレッド・7,512 MB → 200 スレッド・1,451 MB。
- 上の「終わりに最大 6.5 GB を使う」は、もう当たらない。同時に走らせる数は、着地の後の値で決める。走りの時間が短くなったとは言えない（混み方がそろっていない）。
- **参照先**: `completed/spine-gpu-device-release/verification/peak-before.md` と `peak-after.md`（測る道具の全文は前者に在る）。
