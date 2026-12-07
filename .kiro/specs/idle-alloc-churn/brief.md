# Brief: idle-alloc-churn

## Problem
待機の areka は、1 秒に約 5,100 回ヒープを確保しては返している。生きている物の量は増えないのに、プロセスのヒープが確定した領域（Extents）が少しずつ広がり、private の底が 1 時間の走りで 0.015〜0.020 MB/分（1 日に約 22〜29 MB）伸び続ける。常駐するデスクトップマスコットとして、待機でメモリの底が伸び続けるのは避けたい。

## Current State
- `idle-memory-growth` で bevy の除去の記録の溜まりを直した後も、1 時間の走り 2 本（`hour-after-1`・`hour-after-2`）の後半の傾きは 0.0417・0.0234 MB/分で、上限 0.010 MB/分を超える。段を除いたなだらかな伸びは 0.0198・0.0155 MB/分。
- 直しの後のヒープの記録 `heap-3`（20 分 55.9 秒）では、窓の中で確保して生きている塊は 545〜1,068 KB の間を上下するだけで増え続けない。一方で Extents は 140 → 676 KB と段を踏んで広がり、窓の中の private の伸び（0.65 MB）とほぼ同じ大きさ。
- 確保の回数の上位（20 分 55.9 秒で計 6,411,625 回）: seriko のループの `LoopRuntime::on_tick` 1,141,854 回・`hit_test_in_window` 602,572 回・`ScopeStates::stage_slots` 549,248 回・`event_listener::Event::listen` 451,929 回・`update_draw_trees` 204,084 回・`run_click_through` 150,643 回。どれも確保して同じフレームの内に返す物。
- `idle-memory-growth` のタスク 7.5 で、上位のうち `ActorKey` の複製（`String` → `Arc<str>`）・当たり判定の走査の積み場・毎フレームの待ち合わせ 3 か所（`listener!`）・クリック透過の対象の集めは直した。その後の 1 時間の走り `hour-after-3` は後半の傾き 0.0075 MB/分（上限未満）・末尾と中間の窓の差 0.470 MB（上限 0.300 超）で `rising`。残る上位は seriko の `on_tick` の `PatternState` の複製と `staged` の `Vec`・`stage_slots`／`shown_slots` の `BTreeSet`・`update_draw_trees` の `Vec`。この spec はまず確保の回数を数え直す記録（直しの後の heap-4）から始める。
- 根拠は `.kiro/specs/idle-memory-growth/results/record.md` の「直しの後の残る増えの調べ（`heap-3`・`hour-after-2`・タスク 7.3）」と、`results/heap-3/heap-extents.txt`・`heap-alloc-count.txt`。

## Desired Outcome
- 待機の毎フレームの経路で、確保を返すだけの繰り返し（一時の `Vec`・`String`・`HashMap`・クロージャの箱など）が使い回しや確保の無い形になり、待機の確保の回数が桁で下がる。
- 1 時間の走り（`tools/perf/invoke-perf-run.ps1 -Profile hour`）の private の後半の傾きが 0.010 MB/分以下になるかを確かめる。ならなければ、ヒープの広がりが頭打ちになるかを長い走りで確かめて記録する。
- 待機の CPU が悪くならない（`judge-perf.py` の数で比べる）。

## Approach
`heap-trace.ps1 -Broker` の記録（`xperf -a heap -stacks stc`）で確保の回数の多い経路を順に挙げ、上から使い回しの形に直す。直すたびに、確保の回数をトークの繰り返しの決定論テスト（または系の 1 tick あたりの確保の回数を数えるテスト）で固定する。どの経路まで直せば傾きが上限に収まるかは、直しの途中で測って決める。

## Scope
- **In**: 待機の毎フレームの経路（seriko のループ・当たり判定・描画の木の更新・クリック透過・イベントの待ち合わせ）の確保の削減、確保の回数を固定するテスト、直しの前後の 1 時間の走り。
- **Out**: OS のヒープの設定（LFH・ヒープの種類の切り替え）や `#[global_allocator]` の差し替えで広がりを隠す手当て。上限のある集まり（`log-history-byte-cap`・`dwrite-metrics-cache-cap` が持つ）。

## Boundary Candidates
- seriko のループの tick（`areka-seriko` の `looper`・`state`）
- wintf の当たり判定と描画の木の更新（`hit_test`・`visual::systems`）
- クリック透過の制御とイベントの待ち合わせ（`clickthrough::controller`・`event_listener` を使う所）

## Out of Boundary
- 待機の CPU の改善そのもの（性能改善のループが持つ）。ただし確保の削減で CPU が下がるのは構わない
- GPU のドライバの確保（areka の外）

## Upstream / Downstream
- **Upstream**: `idle-memory-growth`（調べの結果と道具 `heap-trace.ps1 -Broker`・`idle-breakdown.py` の `mem` の行）
- **Downstream**: なし

## Existing Spec Touchpoints
- **Extends**: なし（新しい spec）
- **Adjacent**: seriko を触る spec（`seriko-*`）、wintf の当たり判定・クリック透過を触る spec。同じウェーブに置くなら触るファイルを突き合わせる

## Constraints
- 区分 B（バグ）・版に縛らない・規模 M。
- 利用者に見える動き（アニメの時刻・当たり判定の結果・描画）を変えない。
- ヒープの記録は仲介役（`heap-trace-broker-install.ps1` で登録したタスク）があれば昇格なしで取れる。`idle-memory-growth` の閉じで仲介役を外していたら、取り直す前に開発者に登録し直してもらう。
