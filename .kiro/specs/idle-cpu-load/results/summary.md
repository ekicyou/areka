# idle-cpu-load — 改善ループの結果まとめ

- 台帳: `loop-ledger.md`（周 5・記録 4 件）
- 相: FINAL
- 開始: 2026-12-05T09:50:57Z
- 走行トークン: 46098416

## brief 旧数値との対比

出所: .kiro/specs/completed/areka-P0-draw-load-parity/brief.md `## Problem`（2026-08-15 実測）

| 指標 | brief 旧数値（areka） | 参考（SSP） | ベースライン | 最良 | 最終 |
|---|---:|---:|---:|---:|---:|
| アイドル CPU 平均（1 コア換算 %） | 10.97 | 3.05 | 6.45 | 3.75 | release-1=2.9・release-2=5.7（7 分最終判定・final-20261206） |
| CPU の底（アイドル・%） | 3.60 | 1.77 | - | - | - |
| CPU の頂（発話中・%） | 20.42 | 4.64 | - | - | - |
| Private メモリ（MB） | 163.4 | 54.2 | - | - | - |
| スレッド数 | 83 | 32 | - | - | - |
| 定常 catch-up 件数（release・短時間） | 17 | - | - | - | - |
| 定常 catch-up 件数（release・25 分） | 69 | - | - | - | - |

注:
- 表示 1 コマの適用経路は先行 spec `areka-P0-recompose-budget` が 22,210µs → 1,240µs（18 分の 1）まで削ったが、アイドル CPU の 3.3% しか占めておらず中央値は 9.3% のまま動かなかった。
- 残る主役はフレーム駆動そのもの——ECS の tick が毎秒 120 回・1 回あたり約 578µs で 13 本のスケジュールを全部回し、その 98% は表示に変化が無い（上位 2 本 FrameFinalize 182µs・Draw 143µs で 56%）。
- SSP 列は参考値であり合否には使わない（要件 5.2）。

## 周ごとの採否

| 周 | 日時 | 仮説 | 採否 | 前 | 後 | 差 | ばらつき | コミット |
|---:|---|---|---|---:|---:|---:|---:|---|
| 1 | 2026-12-05T10:42:02Z | 何もしない tick の固定費は多スレッドの実行器で回る 7 本（約 467µs/tick・全体の 84%）と毎 tick 840 回のワーカー起床（task_pool 3.22%）にある。13 本すべてを SingleThreadedExecutor にして起床と待ちを無くす（120Hz は保つ） | TESTS_RED | - | - | - | - | - |
| 2 | 2026-12-05T13:17:14Z | 何もしない tick の固定費は多スレッドの実行器で回る 7 本（約 467µs/tick・全体の 84%）と毎 tick 840 回のワーカー起床（task_pool 3.22%）にある。13 本すべてを SingleThreadedExecutor にして起床と待ちを無くす（120Hz は保つ）。周 1 と同じ変更で、揺れたテストを別スレッドへ隔離して直した | ADOPTED | 15.54 | 3.75 | -11.79 | 1.82 | 2a9b11ec5 |
| 3 | 2026-12-05T15:02:30Z | F2 の後も PostLayout の propagate_parent_transforms（roots.par_iter_mut）と sync_simple_transforms（par_iter_mut）と末尾の ComputeTaskPool::scope が毎 tick プールのスコープを作りワーカーを起こす（compute_pool 0.156 cpu_s/60s・PostLayout 23.8µs/tick）。UI スレッドでの順番の歩きへ替え、毎 tick の起床とスコープの待ちを無くす（120Hz は保つ） | NO_DIFF | 5.44 | 5.83 | +0.39 | 1.94 | - |
| 4 | 2026-12-05T17:26:39Z | 何も変わらないフレームでも文字の相（26.5µs/run・frame_system の 36%）は場所ごとの render_styled で全部の行のはみ出し（line_overhang）を測り直し、行ごとに String・Vec・行の表の引き当て・COM の AddRef/Release を作り直す。FrameMemo が当たり（キャンバスが同じ）・行の表の revision と k が同じなら測った値は前のフレームと同じなので、覚えて使い回す（描く時刻・回数・画素・当たり行・記録の道は変えない） | NO_DIFF | 6.25 | 6.84 | +0.59 | 1.24 | - |
