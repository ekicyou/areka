# Brief: reactor-cycle-first-open

> 起票: 2026-12-19（`version-info-menu` の完了の棚卸）。実装の確かめと最後の確かめで、実機の試験が 2 回続けて赤だった件。直したことを確かめるのに実機の試験を何度も回す必要があるので、その場では直さなかった。

## Problem

- 実機の試験 `present_cycle_opens_twenty_times_near_the_point_and_stops_cleanly`（`crates/areka/tests/reactor_real_run.rs`）が、2026-12-18 に 2 回続けて 20 回中 19 回で赤だった。
- 筋書き `cycle`（`crates/areka/src/reactor/trial.rs`）は、メニューを開くよう頼んでから 200 ms 後に閉じを頼む（`CYCLE_CLOSE_AFTER`）。起動の直後の 1 回目のメニューは、開くまでに 200 ms より長くかかる。そのため閉じが `Opened` より先に着き、`reactor_part_opened` の行が出ない。2 回目以降の 19 回は正常に開いて閉じる。
- **開発者**: 全体テストや実機の試験を回すたびに、関係の無い赤が混ざる。完了の判定のたびに「範囲外の赤」を仕分ける手間がかかる。

## Current State

- `tasktray-icon` の完了のときは緑だった。`version-info-menu` の差分は、メニューを開く処理に触れていない（実装のレビューで確認）。ただ、main で同じ試験を回して比べてはいないので、`version-info-menu` が足した reactor の窓の宣言（`app.rs` の `view`）で 1 回目が遅くなった可能性は残る。
- 筋書き `info`・`readme` も同じ `CYCLE_CLOSE_AFTER` を使うが、こちらは開くのが窓で、メニューの `Opened` を待たないので赤にならない。

## Desired Outcome

- 試験 `present_cycle…` が、起動の直後の 1 回目を含めて 20 回とも開いて閉じ、続けて回しても緑のまま。
- 1 回目が遅い理由が分かっている（試験の筋書きの作りの問題か、areka の 1 回目のメニューが本当に遅いのか）。本当に遅いなら、その時間を測った記録がある。

## Approach

まず測る。1 回目の開くまでの時間を、main と `version-info-menu` の着地後の両方で記録から読む。
- 試験の作りの問題なら: 筋書き `cycle` の閉じを「開いてから 200 ms 後」に変える（`Opened` を見てから閉じを頼む）。固定の時間を延ばすだけの直しは取らない。
- areka の 1 回目のメニューが遅いのなら: どこに時間がかかるかを測り、利用者が感じる遅さかどうかで扱いを決める（別の論点として開発者に出す）。

## Scope

- **In**: 1 回目の開くまでの時間の測り、筋書き `cycle` の閉じの頼み方、試験の判定
- **Out**: メニューの部品そのものの作り直し、アクセスキーや最前面の件（`reactor-popup-menu-followup`）

## Boundary Candidates

- 筋書きの状態機械（`crates/areka/src/reactor/trial.rs`）
- 実機の試験の判定（`crates/areka/tests/reactor_real_run.rs`）

## Out of Boundary

- `reactor-popup-menu-followup` の件 1〜3（版上げを待つもの）
- 実機の試験の机の運用（`doc/impl-watch.md`）

## Upstream / Downstream

- **Upstream**: `reactor-popup-menu`・`tasktray-icon`・`version-info-menu`（どれも着地済み）
- **Downstream**: 実機の試験を回す後の spec すべて（範囲外の赤が減る）

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: `reactor-popup-menu-followup`（同じメニューの部品・触るファイルは `reactor_thread/menu.rs` で重ならない）

## Constraints

- 実機の試験は排他テストの机を取って 1 本ずつ回す（`doc/impl-watch.md`）。
- 1 フレーム遅らせる・固定の待ちを延ばすだけの直しは取らない。

- 優先度の区分: B。要件定義のモデル: Opus。規模: S（3〜6 タスク）。
