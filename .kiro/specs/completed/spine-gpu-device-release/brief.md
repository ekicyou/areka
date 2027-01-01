# Brief: spine-gpu-device-release

> 2026-12-27 `/kiro-discovery` で起票。出どころは `menu-thumbnail-preview` の実装中の発見（完了の棚卸）。

- 優先度の区分: B（資源の片付け漏れ）。版に縛らない（道具と手入れ）。

## Problem

背骨の足場 `SpineHarness` を使うテストは、足場を全部捨てた後も GPU の装置を放さない。テストを走らせるほどメモリとスレッドが積み上がり、`cargo test -p areka` は終わりに最大 6.5 GB を使う。

- **開発者**: 並べて走らせるほかのビルドやテストのメモリが足りなくなる。
- **利用者**: 本番の片付けの経路に同じ漏れが在れば、ゴーストを替えるたびにメモリが増える。在るかは確かめていない。

## Current State

- 足場は `crates/areka/src/runtime_tests/spine.rs`。GPU の装置は `make_world_with_gpu` が、`areka_runtime::frame::test_support::gpu_on` を通して作る。
- 足場を捨てた後に残る参照の数は、D3D が 112、D2D が 11（どちらも、数えるための 1 件を含む）。
- テスト 1 本ごとに、Intel の描画ドライバーのスレッドが約 22 本以上と、メモリ約 150 MB が残る。
- `cargo test -p areka` の終わりには、スレッドが最大 1,064 本、メモリが 6.5 GB になる。
- `menu-thumbnail-preview` の変更を含まない実行ファイルでも同じである。
- 装置を握っている物は分かっていない。本番の片付けで同じ物が残るかも分かっていない。

## Desired Outcome

- 足場を捨てた後に装置を握っている物が、名前で分かっている。
- 足場を捨てると装置が放され、テストの本数を増やしてもメモリとスレッドが積み上がらない。
- 本番の片付け（ゴーストの切り替えと終了）で同じ漏れが在るかが確かめられ、在れば直っている。

## Approach

### 提案（未決・要件の議題）

1. 足場を 1 つだけ作って捨てる小さな試験を用意し、残る参照の数を観測する。
2. 足場の部品を 1 つずつ外し、参照の数が減る部品を探す。
3. 見つかった持ち主が製品の型なら、製品を直す。足場だけの物なら、足場を直す。
4. 「捨てた後に装置が残らない」ことを、数で固定する試験を 1 本残す。

## Scope

- **In**: 装置を握っている物の特定、その直し、本番の片付けでの有無の確かめ、戻りを防ぐ試験。
- **Out**: 全体テストの並べ方と所要（`full-test-speedup`）。負荷の下で赤になるテスト（`areka-test-parallel-flakes`・`wintf-gpu-test-load-flakes`）。

## Boundary Candidates

- 足場の片付け（`runtime_tests/spine.rs`・`areka-runtime` の `frame/test_support`）
- 製品の側の持ち主の片付け（原因が製品に在ったとき）

## Out of Boundary

- GPU の試験を WARP などへ替えること（実のハードウェア GPU で行う決まり）
- 同時に作る装置の数の絞り（`GpuPermit`）の見直し

## Upstream / Downstream

- **Upstream**: なし。
- **Downstream**: `full-test-speedup`。同時に走らせる数をメモリの実測で決めるので、この漏れが直ると決め方が変わる。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `full-test-speedup`・`alloc-talk-cage-flakes`（同じ足場を使う試験）・`areka-test-parallel-flakes`・`reactor-window-reopen-growth`・`text-record-heap-growth`（どちらも別の場所のメモリの増え）

## Constraints

- メモリの大きさと参照の数を見るだけの走りは、窓を出さなければ机が要らない（`doc/impl-watch.md`）。
- 規模の見込み: 原因しだいで決まらない。要件の前に、握っている物を突き止める調べを先に行う。
- 要件定義のモデル: Opus。Windows の実 GPU で調べるので、クラウドでは進めない。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 着地の順: 足場の `crates/areka/src/runtime_tests/spine.rs`（875 行・型を名指すファイルはほかに 26）は、`crate-tangle-tests-home` が引っ越す木に在る。直しはその着地の後にする。装置を握っている物の調べは、今の `main` で先に始められる。調べに、ほかの spec の実装は要らない。
- `gpu_on` は `crates/areka-runtime/src/frame_test_support.rs` の 947 行目に在る（使う側の道は `frame::test_support::gpu_on` のまま）。このファイルは 1,000 行に近い。
- 同じ足場を `balloon-font-file`・`range-choice-tag`・`talk-flow-tags` も触る。
- 規模: 4〜8 タスク（握っている物しだい）。優先度の区分: B。要件定義のモデル: Opus。
- 後ろに `full-test-speedup` が控える。この spec の着地で、同時に走らせる数の決め方が変わる。

## 2027-01-01 要件の前の調べの結果（main d206c1c90・実 GPU）

使い捨ての試験で足場を組み、片付けの各段で装置の参照の数（数えるための 1 件を含む）と、プロセスのスレッドの数と、プライベートメモリを読んだ。試験のコードはコミットしていない。

### 装置を握っている物

`spawn_emo_text`（`crates/areka-emo-text/src/actor.rs`）が UI スレッドに起こす受け取りの仕事である。この仕事は `Rc<RefCell<TextLayerRuntime>>` を持ち、`TextLayerRuntime` は字を描いた場所ごとの描画資源を持つ。

足場の `shutdown_bounded` は `drop(text_pump)` で仕事を手放すだけである（`wintf-winmsg-executor` の `JoinHandle` は捨てても仕事を続ける）。送信端が全部落ちると仕事を起こすメッセージが積まれるが、その後に誰もメッセージループを回さないので、仕事は終わらず、スレッドが終わっても残る。

### 測った数

| 走り | 片付けの後 D3D / D2D | ループを 1 回回した後 D3D / D2D | 装置を手放した後のスレッド |
|---|---|---|---|
| 装置だけを作って捨てる | 91 / 1 | − | − |
| 足場の起動だけ | 91 / 1 | − | 7 |
| 起動と絵の装着 | 91 / 1 | 91 / 1 | 7 |
| 起動・装着・字の提示 | 106 / 9 | 101 / 1 | 回さない 32・回す 7 |

- D3D の参照は、D2D の参照が 1 でも 91〜101 を示す。中の持ち合いを含むので、D3D の数だけでは漏れを判じられない。D2D の参照が 1 に戻ることで判じられる。
- 字を描く走りを 1 つのプロセスで 4 回くり返すと、回さないときはスレッドが 32 → 57 → 83 → 108 本、メモリが 124 → 229 → 334 → 438 MB に増えた。1 回ごとに約 25 本・約 105 MB である。ループを回すと 7〜8 本・109〜123 MB で横ばいだった。
- 字を描かない走りでも、受け取りの仕事と `TextLayerRuntime` は残る（`Rc` の強い参照が 1）。装置を握らないだけである。

### まだ確かめていないこと

- 本番の片付け。本番（`areka-runtime/src/lib.rs` の `spawn_emo_text` の呼び出し）は同じく手を放すが、UI のループが回り続けるので、ゴーストの切り替えでは仕事が終わる見込みである。コードを読んだだけで、測っていない。
- 足場を使わずに `spawn_emo_text`・`spawn_ui` を呼ぶほかの試験（`areka-emo-text`・`areka-input`・`areka-runtime`・`areka-session`、本体の `alloc_talk_test_support.rs`）が、同じ形で装置を残すか。
- `cargo test -p areka-session` 全体での最大のスレッドの数とメモリ。足場のテストは `crate-tangle-tests-home` で `areka-session` へ移った。

### 古くなった記述

足場の場所は `crates/areka-session/src/spine_harness_test_support.rs`（789 行）、使う試験は同クレートの `spine_tests/` である。

## 申し送り: 設計の確かめ直し（2027-01-01・ウェーブを起こしたセッションより）

- 待つ相手がすべて着地した後、実装の直前に 1 回だけ設計を確かめ直す。1 本着地するたびには確かめない。設計フェーズの中の検証は予定どおり行う。
- 見るのは、設計を検証した時点の `main` から後の変更のうち、設計が名指すファイルと関数だけである。検証した時点のコミットを設計文書に残す。
- まだ `main` に無いコードに強く頼ると設計で分かったら、着地後に `/kiro-validate-design` を 1 回かける形へ変えるよう、設計の話し合いで開発者に示す。
- 行番号や件数のずれは、その場で直して進める。型や関数の形・処理の順・要件に響くずれは `/kiro-validate-design` に格上げする。
- `/kiro-impl` は開発者が打つ。

### この確かめ直しを `tasks.md` の最初のタスクにする

タスク分解のとき、上の確かめ直しを `tasks.md` の最初のタスクとして入れる。ほかの全タスクは、このタスクの後に始める。設計の文書にも、このタスクを置くことを書いて引き継ぐ。

- **中身**: 設計を検証した時点のコミットから後の `main` の変更と、設計が名指すファイルと関数を突き合わせる。行番号や件数のずれは、その場で文書を直して進める。型や関数の形・処理の順・要件に響くずれが見つかったら、`/kiro-validate-design spine-gpu-device-release` を実行し、議題を開発者に示して止まる。
- 設計の話し合いで「着地後に `/kiro-validate-design` を 1 回かける」と決まったら、初めからそれを実行するタスクにする。
- **完了の条件**: 見た範囲（コミットの始めと終わり）と結果を、`tasks.md` の Implementation Notes に残す。ずれが無ければ「無い」と書く。
- **担当**: `/kiro-impl` の進行役が自分で行う。開発者との話し合いになりうるので、下請けに出さない。このことをタスクに明記する。
- 実施は、開発者が `/kiro-impl` を打った後である。スキルの手順書は変えない。

## 実装の順の変更（2027-01-01・要件の討議で開発者が承認）

`keyframe-script-control` の着地を待たずに実装してよい。残る待つ相手は無い（`crate-tangle-tests-home` は着地済み）。後から着地する側が合わせる。本番のコード（`areka-runtime/src/lib.rs`・`areka-session/src/ghost_session_runtime.rs` など）にも直しが要ると分かったら、進める前に開発者へ相談する。

`roadmap.md` の「C56 の実装の順」の 25 番は、まだ前の順のままである。上の確かめ直しのタスクは、そのまま最初に置く。
