# Brief: idle-memory-growth

## Problem
areka は常駐するデスクトップマスコットで、何時間も、何日も起きたままになる。待機中（emo2 が 15〜30 秒ごとに話し、SERIKO が回る）に、areka のプロセスの private ヒープが少しずつ増え続けている疑いがある。トーク 1 回で数 KB ずつ残るなら、1 日（数千トーク）で数十 MB になり、利用者の機械の資源を食い続ける。

## Current State
- `idle-cpu-load` の 25 分の長い走り（3695b2a13 の release・刻みを省く門を既定で有効・SSP の emo2 と同時・カーソル退避・印なし）の結果は `target\perf-loop\idle-cpu-load\iter-7\memlong-1\`（`procs.csv`・`run.log`・`breakdown.txt`・`judge.txt`）にある。
  - 毎分の底の private: 1 分目 246.9 MB → 24 分目 248.2 MB。5〜24 分目で約 1.1 MB、その間のトークは約 100 回＝トーク 1 回あたり約 8〜10 KB 底が上がる。
  - 傾き（MB/分）: 前半 10 分 private 0.109・WS 0.181、後半 10 分 private 0.064・WS 0.080。鈍ってはいるが横ばいではない。
  - WS − private は約 32 MB で一定＝増えているのは private ヒープ。
  - トークの直後に約 1.5 MB 増えて 15〜30 秒後に戻る一時的な段がある（戻るので底の増えではない）。
  - 同じ条件で隣の SSP の private は後半 0.18 MB/分で増えていた。
- 7 分の短い走り（`iter-7\{A1,A2,B1,B2}`）では 0.3〜0.7 MB/分に見えるが、主に起動直後の落ち着きと一時的な段が重なったもの。短い走りでは頭打ちと遅い増えを分けられない。
- MCP の記録の履歴（`areka_session::log_history`）は種類ごとに 1,000 件の上限があり、増えの元ではないと読みで確かめた。
- 判定の道具は `tools/perf/`（`invoke-perf-run.ps1` の `-Profile long`＝25 分・`idle-breakdown.py` の `ws slope_mb_per_min`・`judge-perf.py` の ⑷b）。1 時間の走りの水準はまだ無い。

## Desired Outcome
- 1 時間程度の待機の走りで、areka の private ヒープが頭打ちになるか増え続けるかが数で分かっている（毎分の底・前半と後半の傾き・トーク数あたりの増え）。
- 増え続けるなら、何が溜まっているか（どの型・どの集まり・どの経路）が根拠つきで特定され、再現する決定論テスト（直しが無ければ赤になる形）がある。
- 頭打ちなら、その水準と頭打ちになる時刻が記録され、閉じてよい根拠がある。
- 直しは、並走している開発 spec が完了して `main` を取り込んだ後に行う。直しの後にもう一度 1 時間の走りで確かめる。

## Approach
2 段に分ける。
1. **測りと原因の調べ（必須）**: 1 時間の待機の走りを道具に足して回し、増えの形を確かめる。増え続けるなら、トークごとの数え上げ（ECS の実体・部品・資源の数、集まりの長さ、描画面とキャッシュの数、チャネルの待ち行列の長さ）を診断の出力に足すか、トークを繰り返す決定論テストで、増える物を特定する。
2. **直し（並走の開発 spec の完了の後）**: `main` を取り込んでから根本の 1 か所を直し、決定論テストで固め、1 時間の走りで確かめる。

## Scope
- **In**:
  - 1 時間の待機の走りの水準（道具の profile・判定の読み）を足す
  - 待機の走りでの private ヒープの増えの測り・頭打ちの判定
  - 増える物の特定（診断・決定論テスト）と記録
  - 増え続けると分かったときの直し（並走の開発 spec の完了と `main` の取り込みの後）
- **Out**:
  - 待機の CPU の削減（`idle-cpu-load` の持ち物）
  - トーク直後の一時的な約 1.5 MB の段そのものの削減（戻るので増えではない。原因の調べの途中で正体が分かれば記録はする）
  - SSP 側のメモリ

## Boundary Candidates
- 測りの道具（`tools/perf/` の 1 時間の profile と判定の読み）
- 増える物の特定（診断の数え上げ・決定論テスト）
- 直し（溜まる元の 1 か所）

## Out of Boundary
- 待機の CPU の判定式 ⑷a・刻みを省く門（`idle-cpu-load`）
- 一般の性能改善ループ（`perf-loop`）の仕組みの作り直し

## Upstream / Downstream
- **Upstream**: `idle-cpu-load`（刻みを省く門を既定で有効にした後の build で測る。測りの道具と結果の置き場を使う）
- **Downstream**: なし（直しが入れば、常駐の長時間の安定に効く）

## Existing Spec Touchpoints
- **Extends**: なし
- **Adjacent**: `idle-cpu-load`（同じ待機の走りと道具を使う・CPU の判定とは分ける）

## Constraints
- 測りは 1 時間程度の待機の走り。7 分・25 分の走りでは頭打ちを分けられない。
- メモリのテストなので、排他テストの机は取らない（CPU の静かさは要らない）。重ならないよう合わせるのは、SSP と画面（カーソル・窓）を使う他のセッションとだけ。
- 測りの条件は `idle-cpu-load` の待機の走りと同じにそろえる（emo2・SSP の emo2 と同時・カーソル退避・印なし）。比べるときは同じ条件の走り同士で。
- テストと原因の調べは必須。直しは、並走している開発 spec が完了して `main` を取り込んだ後に行う（直す場所が並走の spec の持ち物と重なりうるため）。
- 判定の基準は `idle-cpu-load` の ⑷b（20 分を超える走りで増え続けないこと）の考え方にそろえる。

## 2026-12-06 棚卸㊿の再測定（main a03fe3d2）
- 前提の変化: 起票の後の初めての測り。✅ `idle-cpu-load`（PR#557）が着地し、刻みを省く門は既定で入った＝測る build の前提は満たされた。25 分の走りの結果は git に `.kiro/specs/completed/idle-cpu-load/results/iter-7/memlong-1/`（`breakdown.txt`・`judge.txt`・`run-meta.txt`）として残った。Current State が挙げる `procs.csv`・`run.log` は git に無く、作業場ごとの `target\perf-loop\idle-cpu-load\iter-7\memlong-1\`（消えうる）にだけ在る。
- 触るファイル（測りの段）: `tools/perf/invoke-perf-run.ps1` 976（`-Profile` は `short`／`long` だけ・512〜518 行＝1 時間の水準を足す・上限の近く＝足す分は兄弟の `.ps1` へ）・`invoke-perf-run.procs.ps1` 371（`private_bytes` は毎回もう取っている）・`idle-breakdown.py` 633（91 行の `GROWING_SLOPE_MB_PER_MIN` と `ws slope_mb_per_min`＝private の傾き・前半と後半・トークあたりを足す）・`judge-perf.py` 3817（⑷b）・自己試験 `idle_breakdown_selftest.py`・`invoke-perf-run.selftest.ps1` と `fixtures-breakdown/`・`tools/perf/README.md`。診断の数え上げを足すなら新しいファイルか、今ある診断の出力（wintf の `ecs/world/cost_diag.rs` 192・seriko の `cost_diag.rs` 219）。直す場所は測ってから決まる（未定）。
- 規模: 測りと原因の調べで 5〜8 タスク、直しが要れば 2〜4 を足して 7〜12。
- 先に要るもの: 働きの上では無い。測りの段が `tools/perf/` と診断の新しいファイル（か `cost_diag.rs`）だけなら、`ghost-call`・`windows-rs-boundary-prep`・`mcp-ssp-catch-up`・`seat-switch-target-race` とファイルの重なりは 0（`cost_diag.rs` はどれの触るファイルにも無い）。本体の `main.rs`・kanade・wintf の `Send`／`Sync` のファイルには測りの段で触らない。`windows-rs-migration` とは重なる（`cost_diag.rs` は `windows::` を書く）。直しは並走の spec の着地と `main` の取り込みの後（Constraints のとおり）。SSP と画面は、SSP の MCP を測る `mcp-ssp-catch-up` と実機の走りをする spec と時間をずらす。
- 席: 排他テストの机は取らない（C35 に並走で入れる）。`Cargo.lock`・emo-text の席は使わない。
- 優先度の区分: B（常駐での資源の増えの疑い＝トーク 1 回あたり約 8〜10 KB 底が上がる）。版は brief に書かれていない。
- 要件定義のモデル: Opus（測りは `idle-cpu-load` の道具の延長・原因の特定と直しは前例どおりで、新しい境界や順の保証を作らない）。
- 分割の案: 無し。
- 見つけた穴・古くなった記述: Current State の結果の置き場（上の前提の変化）。
