# ギャップ分析: idle-memory-growth

> 対象: `requirements.md`（2026-12-06 生成・未承認）と、`main` 28f5e9e06 の上の枝 8e1fbfd00 のコード。行番号はこの時点のもの。設計の着手時に今の `main` で引き直すこと。
> 方針: 決めはしない。案と、決めるのに要る事実を並べる。決めの候補は末尾の「設計で決めること」と「要件討議へ送る点」に置いた。

## 1. 要約

- **測りの道具は、ほぼ足すだけで済む。** `invoke-perf-run.ps1` の水準の分け（512〜519 行）に 1 本足せば、run-meta の水準と長さ（`profile`・`env_smoke_exit_ms`）、SSP の emo2 の同時の走り（`companion_ssp_*`）、指紋（`exe_sha256`）、コミット（`git_head`）は今の仕組みのまま残る。`procs.csv` は areka と SSP の `private_bytes` を 15 秒ごとにもう取っている。足りないのは 3 つ。`judge-perf.py` が水準を `short`／`long` に限る門（3110 行）、⑷b の「途中で切れた長い走り」の枝（2841〜2876 行。いまは `long` で 20 分の下限しか見ない）、内訳の private の読み。
- **要件の間の食い違いが 1 つある。** 内訳の自己試験は `breakdown.txt` を期待のファイルと丸ごと比べる（`idle_breakdown_selftest.py` 62〜70 行）。`procs.csv` を持つ fixture（`marks_on`）があるので、`run` の出力に行を足すと `expected_marks_on.txt` が変わる。要件 3.8 の「新しい行で足す」と要件 2.7 の「既存の fixture の結果を変えない」は、出し方を決めないと同時に満たせない。
- **1 時間の走りで「増え続ける」と出ても、上限の無い溜まりとは限らない。** 上限はあるが頭打ちになるのが数時間先、という集まりがある。`log_history` は種類ごとに 1,000 件の上限だが、Script の列はトーク 1 回で 1 件積むので、15〜30 秒に 1 回の会話では上限まで約 4〜8 時間かかる。brief は「増えの元ではない」としたが、1 時間の窓の中では線形に増える候補に戻る。これで要件 4（判定の意味）と要件 5.3／6.6（閉じ方）の読みが変わる。
- **溜まりの候補の最有力は bevy の除去の記録。** wintf はどこからも `World::clear_trackers` を呼ばない（`crates/wintf/src/runtime/mod.rs` 246 行の doc に明記・本番に呼び出し 0）。despawn と `remove::<T>()` のたびに bevy の除去の記録（`RemovedComponentMessages`）が積まれ、捨てる口が無い。トークのたびに文字の行の節を作り直す（`areka-emo-text/src/viewbox_draw_nodes.rs` 75〜76・107 行）ので、トーク数に比例して増える形に合う。ここは推定で、大きさはまだ測っていない。
- **診断の数え上げの置き場が、同じウェーブの約束と当たる。** 数えたい集まりは wintf の ECS・emo-text・areka-session（`log_history`）にまたがる。areka-session と本体の `main.rs` には測りの段で触れない（ウェーブ C35 の約束 ⑷）。測りの段で置けるのは、wintf の World の中（`tick_diag` と同じ形）か、コードを触らない OS の道具（WPR のヒープの追跡）か、決定論テストだけになる。

## 2. 今あるもの（調べた所）

### 2.1 測りの道具（`tools/perf/`）

| 物 | 行数 | 今の形 | 本 spec との関わり |
|---|---|---|---|
| `invoke-perf-run.ps1` | 976 | `-Profile` は `short`（`SMOKE_EXIT_MS_SHORT=420000`）と `long`（`SMOKE_EXIT_MS_LONG=1500000`）だけ（204〜205・512〜519 行）。run-meta の `[実行]` に `profile`、`[対象]` に `env_smoke_exit_ms`・`exe_sha256`、`[較正値]` に `SMOKE_EXIT_MS_*` を書く（700〜745 行）。兄弟の `.ps1` を dot-source する（196〜198 行） | 1 時間の水準を足す所。1,000 行の目安まで残り 24 行なので、足す分は兄弟の `.ps1` へ回す（brief のとおり） |
| `invoke-perf-run.procs.ps1` | 371 | `procs.csv` の見出しは `timestamp,process,pid,cpu_percent_1core,working_set_bytes,private_bytes,gpu_dedicated_bytes,gpu_shared_bytes,surface`（20 行）。走りの前の確かめは `Invoke-CompanionPrecheck`（163 行）で、結果は run-meta の `precheck = ok` | 要件 1.5／1.6／3.5 の材料はもう揃っている。SSP の `private_bytes` も同じ行の輪で取っている |
| `check-quiet.ps1`（`-AutoQuiet`）／`-ConfirmQuiet` | — | `invoke-perf-run.ps1` は静寂の確認を関門にしている（どちらも無ければ終了コード 2）。`-AutoQuiet` は機械の CPU と重いプロセスを見る。areka が別に起きていると、在るだけで「静かでない」になる | 要件 1.3（排他テストの机を取らない）とぶつかりうる。下の 4.3 |
| `idle-breakdown.py` | 633 | `workingset_lines`（406〜472 行）が areka の定常の行の WorkingSet の平均・`private_mb` の平均・WorkingSet の傾き（`ws slope_mb_per_min`・`GROWING_SLOPE_MB_PER_MIN=0.1`）を 1 本出す。定常の始まりは「最初の `perf(apply_show)` の行＋`WARMUP_EXCLUDE_SEC`=60 秒」（`require_run` 196〜205 行）。傾きと窓の切り方は `judge-perf.py` を importlib で読み、写しを持たない（59〜68 行） | 要件 3 の読みを足す所。トーク数を数える読みはまだ無い |
| `idle_breakdown_selftest.py` と `fixtures-breakdown/` | 175 | `run` の出力を期待のファイルと**丸ごと**比べる（62〜70 行）。`procs.csv` を持つのは `marks_on` だけ（4 行） | 1. の食い違い |
| `judge-perf.py` | 3817 | 水準の門は `short`／`long` 以外を判定不能（2）で拒む（3110〜3123 行）。⑷b は `span >= LONG_RUN_MIN_SPAN_SEC=1200` で適用し、届かないときは `profile == "long"` のときだけ判定不能にする（2841〜2876 行）。収束判定 `judge_convergence`（2639〜2711 行）は CPU の系列（`agg.steady_cpu`）に結びついている。汎用に使えるのは `split_windows`（1077 行）と `regression_slope_per_min`（1085 行）だけ。発話の印は `J_TALK_START_EVENTS`／`J_TALK_END_EVENTS`（544〜561 行）で、`target: "kanade"` の info! として印の有無にかかわらず出る | 要件 2.4〜2.6 の門と ⑷b の枝。すでに 1,000 行の目安を大きく超えているので、足す量はできるだけ小さくしたい |
| judge の fixture（`tools/perf/fixtures/`） | — | `L1`〜`L5`（長い走り）・`M1_profile_empty`・`M2_profile_unknown`。fixture は `generate.py`（1223 行）と `generate_more.py`（484 行）で組む。README が新しい検体は `generate_more.py` に足すと決めている | 1 時間の水準の受け付けと、途中で切れた 1 時間の走りの fixture を足す |
| `perf_ledger_goal.py` | — | `PROFILE_MINUTES = {"short": 7, "long": 25}`（75 行）。`perf-loop.measure.ps1` は `-Profile` を渡す（81・227 行） | 自走ループ（`perf-loop`）は範囲外。1 時間の水準をループで使わないなら触らなくてよい |
| `tools/perf/README.md` | 1446 | §3「2 つの水準と、その使い分け」（103〜120 行）・§9 の fixture の表（439 行〜） | 要件 2.7 で直す所 |

1,000 行の機械の番人（`crates/log-capture-kit/tests/file_length_guard_test.rs`）が見るのは `crates/**/*.rs` だけ。`tools/perf` の `.ps1`／`.py` は目安（`structure.md` 180 行）で縛られるだけで、赤にはならない。

### 2.2 25 分の走りの残り（`.kiro/specs/completed/idle-cpu-load/results/iter-7/memlong-1/`）

- 残っているのは `breakdown.txt`・`judge.txt`・`run-meta.txt` だけ。`breakdown.txt` には WorkingSet の傾き 1 本（`ws slope_mb_per_min=0.102 range_mb=5.23 growing=yes`）と、private の**平均**（`private_mb=247.72`）しか無い。brief の毎分の底と前半・後半の傾きは、生の `procs.csv` から手で読んだもの。git の記録からは読み直せない（要件 5.1 が直そうとしている穴そのもの）。
- `judge.txt` の ⑷b（CPU の系列）は「不合格（単調上昇）」。後半の窓の傾き +0.0596 %/分が上限 0.05 を超えた。メモリの判定ではない。
- `judge.txt` [4] の「発話区間の印 event=」は **132 本**（始まりと終わりの和）。25 分全体で約 66 回の発話になる。brief の「5〜24 分目で約 100 回」と合わない。1.1 MB を 66 回で割ると約 17 KB／回で、brief の 8〜10 KB とは倍ほど違う（下の R-5）。
- run-meta は `quiet_mode = auto`・`quiet_attempts = 1` で、`-AutoQuiet` を 1 回で通っている。

### 2.3 診断の出力の今の形（Rust）

| 物 | 形 | 本 spec との関わり |
|---|---|---|
| `crates/wintf/src/ecs/world/cost_diag.rs`（192） | **所要の時間**の窓（`[cost]` 行・target `wintf::cost`・既定 OFF・前置きの判定 `is_enabled`）。`windows::Win32` を use する | 時間の観測で、数え上げとは役目が違う。足すと `windows-rs-migration` と重なる（brief のとおり） |
| `crates/areka-seriko/src/cost_diag.rs`（219） | 同じく所要の時間 | 同上 |
| `crates/wintf/src/ecs/world/tick_diag.rs` と `EcsWorld::try_tick_world`（`ecs/world/mod.rs` 555 行〜） | World の tick の中で、既定 OFF の観測を 1 秒の窓で出す型の前例 | ECS の実体・部品・資源の数を数える観測を置ける形の前例。`mod.rs` は同じウェーブのどの spec の触るファイルにも無い |
| `crates/areka/src/perf_thread_report.rs` | 別のスレッドで 60 秒ごとに `perf(process)`／`perf(thread)` を出す（target `areka::perf`・既定 OFF）。起動の結線は本体の `main.rs` 127 行 | World を借りられないので ECS の数は出せない。結線は `main.rs`（測りの段では触れない） |
| `crates/areka-runtime/src/frame/phase_cost.rs` | 席ごとの相の時間（`[frame_cost]`・既定 OFF） | areka-runtime の中で閉じる観測の前例 |
| 決定論テストで確保を縛る前例 | `areka-emo-compose/src/golden_tests_determinism_budget_tests.rs`・`areka-emo-present/src/presenter/budget.rs` は**容量が変わらないことの assert** を採り、`#[global_allocator]` の差し替えは採らない（プロセス全体を汚すため） | 要件 6.5 の「トークを繰り返す決定論テスト」の形の前例 |

OS の道具: `wpr.exe`（`C:\WINDOWS\system32`）と `xperf.exe`（Windows Performance Toolkit）がこの機械にある。ヒープの追跡（WPR の Heap の記録）はコードを触らずに、確保した呼び出しの経路ごとの残りを出せる。UMDH は無い。

## 3. 要件と今あるものの対応

タグ: **有**＝今のまま使える／**足す**＝今の形の延長で足りる／**欠**＝今は無い／**未知**＝調べが要る／**制約**＝決まりとぶつかる

| 要件 | 今あるもの | タグ | ギャップ |
|---|---|---|---|
| 1.1 同じ条件 | `invoke-perf-run.ps1`＋`-Companions ssp`・カーソルの退避・印の既定 OFF（`rust_log_profile = marks-off`） | 有 | — |
| 1.2 同じ条件同士で比べる | 手順の決め | 足す | README に書く |
| 1.3 机を取らない | 道具は impl-watch の机に触らない。ただし静寂の関門（`-ConfirmQuiet`／`-AutoQuiet`）がある | 制約 | 4.3 |
| 1.4 `target\` の下 | `-OutDir` | 有 | 手順で指定する |
| 1.5 記録の項目 | run-meta の `build`・`git_head`・`exe_sha256`・`companion_ssp_ghost`・`profile`・`env_smoke_exit_ms`・`out_dir` | 有 | 水準を足せば自動で残る |
| 1.6 走りの前の確かめ | `Invoke-CompanionPrecheck`（SSP の emo2）。ほかのセッションとの重なりは道具では見ない | 足す | 重なりの確かめは伝言で合わせる手順（道具の外）。`-AutoQuiet` は別の areka を在るだけで「静かでない」にする |
| 2.1 1 時間の水準 | 水準の分け（512〜519 行） | 足す | 名前と `SMOKE_EXIT_MS_*` の定数 1 本。`[較正値]` に行が 1 本増える |
| 2.2 既存の水準を変えない | — | 有 | — |
| 2.3 run-meta | `profile`・`env_smoke_exit_ms` | 有 | — |
| 2.4 ⑷b を `long` と同じ決まりで当てる | ⑷b は時間幅だけで適用を決める | 足す | 水準の門（3110 行）に名前を足す |
| 2.5 途中で切れた 1 時間の走りは判定不能 | 「切れた」の判定は `long` で 1200 秒未満のときだけ | **欠** | 1 時間の走りが 25 分で切れても、今は ⑷b が「長い走り」として当たる。1 時間の水準の下限の較正値（新しい定数）と枝が要る |
| 2.6 知らない名前は判定不能 | 3110 行の門 | 有 | 足す名前だけ通す |
| 2.7 README・自己試験 | README §3／§9・`invoke-perf-run.selftest.ps1`（`-Profile short` の DryRun の型）・judge の `M*`／`L*` | 足す | fixture を足す（judge は `generate_more.py`） |
| 3.1 毎分の底 | `procs.csv` の `private_bytes`（15 秒ごと＝1 分に 4 点） | 足す | 新しい読み |
| 3.2 前半・後半の傾き | `regression_slope_per_min` | 足す | 時間で半分に分ける（`split_windows` は**個数**で等分。⑷b の窓とは分け方が違う） |
| 3.3 トーク数とトークあたり | `J_TALK_START_EVENTS`（`event=` の info!・印が OFF でも出る） | 足す／未知 | 何を 1 回のトークと数えるか（`steady_talk` だけか、始まりの全種か、`steady_talk_replace` の入れ子をどう畳むか）。brief との数の食い違い（R-5） |
| 3.4 WS − private | 両方 `procs.csv` にある | 足す | — |
| 3.5 SSP の private の傾き | 同じ行の輪で SSP の `private_bytes` がある | 足す | — |
| 3.6 数えられない | — | 足す | `NA` の出し方の前例（`NA = "-"`）がある |
| 3.7 起動直後を除く | `require_run` の `steady_from` | 有 | — |
| 3.8 既存の行を変えない | 自己試験は丸ごと比べる | **制約** | 4.1 |
| 4.1〜4.4 頭打ちの判定 | `judge_convergence` は CPU の系列に結びついている。上限は `%`／`%/分` | 欠 | メモリの系列の判定（窓・傾き・末尾 − 中間・上限は MB）を新しく書くか、`judge_convergence` を系列と上限を受け取る形に開くか（4.2） |
| 4.5 総合判定に混ぜない | 内訳の道具は判定をしない（docstring の「判定はしない」） | 制約 | 内訳の道具の役目（「判定はしない」）を書き換えることになる。docstring と README の直しが要る |
| 5.1〜5.5 記録と閉じ方 | 置き場の前例は `completed/idle-cpu-load/results/iter-7/` | 足す | 毎分の底の並びを残す形（内訳に出すか、別のファイルか） |
| 6.1 何が溜まるかの特定 | 診断の数え上げは無い。WPR がある | 欠 | 4.4・5 |
| 6.2 数え上げの出力 | 前例は `tick_diag`（World の中）・`perf_thread_report`（別スレッド）・`phase_cost` | 欠 | 数えたい物が crate をまたぐ（4.4） |
| 6.3 既定 OFF | 前置きの判定 `tracing::enabled!` の前例が揃っている | 足す | — |
| 6.4 既存の記録の行を変えない | 新しい target・新しい文言で足す前例がある | 有 | `perf_thread_report.rs` の doc の決まり（1 行に同じ名前を 2 度出さない・値の空白は `_`）に従う |
| 6.5 決定論テスト（直しが無ければ赤） | 容量不変の assert の前例・emo-text の `actor_test_support.rs` | 足す／未知 | 候補しだい（bevy の除去の記録なら World だけで組める） |
| 6.6 areka の外にある場合 | — | 足す | 閉じ方の決め |
| 6.7 一時的な段の正体 | — | 未知 | 候補: 合成メモの書き出しの控え（`areka-emo-present/src/cache.rs` の注記では 1 項 835,816 バイト）・トークのあいだの文字の配置 |
| 7.1〜7.6 直し | 候補しだい | 未知 | 直す所がウェーブの約束の外（areka-session・wintf の `Send`／`Sync` のファイル）に出うる（4.5） |

## 4. 実装の案

### 4.1 private の読みの出し方（要件 3.8 と 2.7 の食い違い）

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| **A1: 新しいサブコマンド** `idle-breakdown.py memory <run-dir>` → `memory.txt` | `run` の出力は 1 行も変わらない。新しい fixture（20 分を超える `procs.csv`）と期待のファイルを足す | 要件 2.7／3.8 を字面どおり満たす。perf-loop の `run` の呼び出し（`perf-loop.ps1` 64 行）も変わらない | 内訳のファイルが 2 つになる。要件 3 の「内訳の道具 shall … 出す」を「別のサブコマンドで」と読むことになる |
| A2: `run` に行を足し、期待のファイルを直す | `expected_marks_on.txt` に新しい行が入る | ファイルが 1 つで済む | 要件 2.7 の「fixture の結果を変えない」を破る（要件の文言を直す必要がある） |
| A3: `run` に足すが、20 分を超える走りのときだけ出す | 短い fixture は変わらない | ファイルが 1 つで、fixture も変わらない | 要件 3.1〜3.4 は走りの長さを問わず出すと書いている。短い走りでは出ない読みになる（条件つきの出力） |

置き場: どの案でも、新しい読みは `idle-breakdown.py` の兄弟のモジュール（例: `idle_memory.py`）に置けば、`idle-breakdown.py`（633 行）を 1,000 行の目安の内に保てる。

### 4.2 頭打ちの判定の書き方（要件 4.2）

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| **B1: 内訳の側に新しく書く** | `split_windows`・`regression_slope_per_min` だけを `judge_perf` から借り、窓・後半の傾き・末尾 − 中間・MB の上限を新しいモジュールに書く | `judge-perf.py`（3817 行）を触らない。既存の判定式の較正値は 0 変更 | ⑷b と「考え方をそろえる」のが、写しの形になる（窓の数・後半の窓の範囲の定数を 2 か所に持つおそれ） |
| B2: `judge_convergence` を系列と上限を受け取る形に開く | CPU の呼び出しは今の上限で呼び、メモリは MB の上限で呼ぶ | 定義が 1 か所に保てる | 3817 行のファイルに手を入れる。judge の fixture（`L*`）が同じ結果のままか確かめが要る |
| B3: 窓の定数だけ `judge_perf` から読み、上限と量は新しく持つ | B1 と B2 の中間 | 窓の切り方（`CONVERGENCE_WINDOW_COUNT` ほか）がずれない | 判定の本体は 2 つになる |

窓の分け方: ⑷b は**個数で等分**（`CONVERGENCE_WINDOW_SPLIT`）。毎分の底は 1 分に 1 点なので、個数と時間の等分が一致する。1 時間なら定常は約 59 点で、4 窓なら 1 窓 14〜15 点。

### 4.3 静寂の関門（要件 1.3）

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| C1: 今のまま `-AutoQuiet` で通す | memlong-1 と同じ（1 回で通った） | 道具を変えない。25 分の走りと条件がそろう | ほかのセッションのビルドやテストが走っていると、確かめ直しの後に終了コード 2 で始まらない。1 時間の走りの席が取りにくい |
| C2: `-ConfirmQuiet` を人の代わりに付ける | 関門は通る | 道具を変えない | 「静かであることを確かめた」という記録（`quiet_confirmed = True`）が事実と違う |
| C3: 1 時間の水準は静寂の関門を求めない、または関門の代わりに記録だけを残す | 水準ごとに関門の要否を変える | 要件 1.3 と記録の意味が合う | 道具の振る舞いが水準で分かれる。既存の水準の挙動は変えないことを自己試験で縛る必要がある |

### 4.4 診断の数え上げの置き場（要件 6.2〜6.4）

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| D1: wintf の World の中に新しい観測（例: `ecs/world/mem_diag.rs`）を `tick_diag` の型で置く | 決まった間隔で実体の数・アーキタイプの数・資源の数・bevy の除去の記録の長さを出す。`try_tick_world` から 1 行で呼ぶ | 測りの段でウェーブの約束の内に収まる（`ecs/world/mod.rs` はどの兄弟の触るファイルにも無い）。`windows::` を書かなければ `windows-rs-migration` とも重ならない | 数えられるのは ECS の中だけ。emo-text の字の幅のキャッシュ・`log_history` の列の長さは出せない。トークの切れ目は分からないので「決まった間隔」になる |
| D2: crate ごとに数え上げを足す（wintf・emo-text・areka-session） | 候補の集まりごとに長さを出す | 要件 6.2 を広く満たす | areka-session には測りの段で触れない。直しと同じく、兄弟の着地の後になる |
| D3: コードを触らず WPR のヒープの追跡で特定する | 1 時間の走りの一部でヒープの確保の経路を記録し、残った確保を経路で並べる | 製品に何も残さない。候補を当てずに、残りの大きい経路から読める | 記録が大きい。release の PDB が要る。要件 6.2 の「記録の行」とは形が違う（要件 6.2／6.3 の読み直しが要る） |
| D4: 決定論テストだけで特定する | 候補ごとにトークを N 回繰り返し、集まりの長さか容量が変わらないことを assert | 要件 6.5 の形がそのまま証拠になる | 候補を当てて外すと何も見えない（溜まりの元を先に知っている必要がある） |

組み合わせの例: D3 か D1 で場所の当たりをつけ、D4 で赤を立て、直しの後に緑にする。

### 4.5 直しの置き場（要件 7・候補しだい）

- bevy の除去の記録が元なら、直しは wintf の `ecs/world/mod.rs`（`try_tick_world` の末尾で `clear_trackers` を呼ぶなど）。ただし `wintf/src/runtime/mod.rs` 246 行の doc は「`clear_trackers` を呼ばないので、どの読み手も除去を取りこぼさない」ことに頼っている。`RemovedComponents` の読み手（`tree_system.rs` 28・54 行、`clip_sync.rs` 69〜70 行、`surface.rs` 301〜302 行、`visual_sync.rs` 325〜326 行、`ghost_session_scope_rect.rs` 128 行、`reconcile_window_registry`）が 2 tick のバッファの中で必ず読むかを確かめる必要がある。設計の判断が要る直しになる。
- `log_history` が元なら、上限そのものの見直しになる。areka-session に触るのは兄弟の着地の後。
- emo-text の字の幅のキャッシュ（`draw_metrics.rs` 84 行）が元なら、emo-text の中の直しになる。`windows-rs-boundary-prep` が触る `viewbox_draw_underline.rs`／`viewbox_draw_glyphs.rs` とは別のファイル。

## 5. 溜まりの候補（調べの旗・結論ではない）

本番のコードだけを読んだ（テストの補助・pilot・examples は除く）。大きさはどれも測っていない。

### 5.1 強い候補

| # | 置き場 | 型 | 積む所 | 捨てる所 | トークごとに増えうる理由 |
|---|---|---|---|---|---|
| M-1 | bevy の World の中（`RemovedComponentMessages`・bevy_ecs 0.19.1） | 内部の Vec（1 件 約 16 B） | 実体の despawn の全部品（bevy `world/entity_access/world_mut.rs` 1713〜1717 行）・`remove::<T>()`（bevy `bundle/remove.rs` 208 行）。areka の側: 文字の行の節の作り直し（`areka-emo-text/src/viewbox_draw_nodes.rs` 75〜76 行で despawn、107 行で spawn）・印の節（`marker_surface.rs` 168〜182 行）・箱の持ち主（`surface_window_child.rs` 181 行）・描く節の作り直し（`areka-emo-present/src/draw_nodes.rs` 171〜176・207〜243 行）。毎フレームの `remove::<…>`: wintf `graphics/visual/systems.rs` 104・149・404 行、`graphics/systems/window_pos.rs` 160・165 行、`pointer/systems.rs` 27 行、emo-text `viewbox_draw_nodes.rs` 127 行、`surface.rs` 278 行 | 無し。`World::clear_trackers` だけが捨てるが、本番に呼び出しが無い（`wintf/src/runtime/mod.rs` 246 行に「どこでも呼ばない」と明記） | トークと表情の変わり目のたびに積み、捨てる口が無い。頭打ちにならない形にいちばん合う |
| M-2 | `crates/areka-session/src/log_history.rs` 262 行（`PER_KIND_CAP = 1000`）・積む所 284〜297 行・本文の上限 178 行（4,096 字） | 種類ごとの `VecDeque<Arc<Record>>` | 空でないトークのたびに Script の記録 1 件（`areka-kanade/src/schedule/script_log.rs` 29〜30 行の info!）。WARN 以上は Error の列へ | 上限 1,000 件に達してから古い順に捨てる | 上限はあるが、15〜30 秒に 1 回のトークでは 1,000 件まで約 4〜8 時間かかる。1 時間の走りの中では台本の本文＋名前＋`Arc` の分が線形に増える。brief の「増えの元ではない」は、この時間の尺では成り立たない |
| M-3 | `crates/areka-emo-text/src/draw_metrics.rs` 84 行（`cache`）・`sync_talk` 260〜272 行 | `HashMap<FontKey, HashMap<Arc<str>, Option<GlyphProbe>>>` | 初めて測る字ごとに 1 件 | トークの切れ目で、既定の鍵の 1 字で測れた項目は**わざと残す**（doc: 「台詞が使う見た目と字の数が頭打ち」） | 無作為のトークで初めての漢字が出るたびに増える。字の種類で頭打ちになるが遅い（1 件 60〜100 B 程度の見立て） |

### 5.2 弱い候補（頭打ちが遅い・容量だけが残る）

- `areka-emo-present/src/gpu_atlas.rs` 86・89 行（`leaves`／`toned`）: 素材 1 つごとに初めて描いたとき `ID2D1CommandList` を 1 つ記録する（253〜314・187〜190 行）。上限は素材の数。めったに発火しないアニメがあると、ゆっくり埋まる。
- `areka-emo-present/src/hit_shapes.rs` 29 行・`wintf/src/ecs/graphics/id_target.rs` 153 行: `Arc` のアドレスを鍵にして `Arc` を握る。領域の作り直しがシェル 1 回である限りは有界。
- `wintf/src/ecs/graphics/systems/render.rs` 58 行（失敗の記録）: 失敗中に消えた実体が残る（コードの shortcut の注記に明記）。描画の失敗が起きるときだけ。
- 容量だけが残る（長さは増えない）: seriko の `TalkFeed`（`talk.rs` 162・171 行）、emo-text の `BreakMemo`（`segment.rs` 220〜224 行）、`StyleTable`（`look.rs` 448〜453 行）、`LineLayoutStore`（`draw_line_store.rs` 78・211・217 行）、M-1 の Vec そのもの（直しても容量は残る）。
- `areka-emo-text/src/draw_catalog.rs` 128 行（`warned`）: 候補列の種類で有界。

### 5.3 読んで有界と確かめた物（除いてよい）

- areka-kanade の状態（`schedule/types.rs` 224〜273 行）: 待ちの列は pop と purge で減る（`wait_queue.rs` 50・67 行、`post_settle.rs` 96・164 行）。
- areka-seriko: 履歴は評価のたびに消す（`looper.rs` 601 行）。部品の時計は retain／remove（`parts.rs` 309・401・413・848 行）。
- areka-emo-text: 先読み・装飾・本文・ブラシ・警告の集まりはトークごとに作り直すか消す（`lookahead.rs` 131〜161 行、`state_decoration.rs` 401〜415 行、`viewbox_draw.rs` 273〜276 行、`actor_present.rs` 76 行）。
- areka-runtime: 本番の `mpsc` の受け手は毎フレーム全部読む（`drain_resnap.rs` 109・183 行、`balloon_visibility_phase.rs` 210 行、`zorder_drain.rs` 76 行、`window_state.rs` 77 行、`scope_add.rs` 290 行）。
- 合成メモ `areka-emo-present/src/cache.rs`（容量 3・LRU）。
- wintf: taffy の対応表は除去で消す（`taffy_systems.rs` 349〜352 行）。クリック透過の登録は実体で重複を除く（`registry.rs` 64〜79・136 行）。スレッドの名簿は掃く（`thread_registry.rs` 235・271 行）。
- `areka-shiori-client/src/charset.rs` 126 行（`WARNED_LIMIT = 64`）。`areka-actor` の UI の非同期チャネル（`ui.rs` 84 行）は送り出しのタスクが読む。

調べていない: SHIORI の別プロセス（helper・areka の private には入らない）、ドライバ・合成の基盤の中の確保、sqlite の memdb のページの増え、本体 `areka/src` の mcp・menu・update・install の外。

## 6. 規模と危うさ

- **規模: M（測りと原因の調べ）／直しが入れば L。** 道具は今の形の延長（水準 1 本・門と ⑷b の枝・新しい読みと fixture）で、新しい仕組みは要らない。原因の特定は候補の当たりによって振れ、直しの候補（M-1）は wintf の ECS の土台に触る。
- **危うさ: 中。** 道具の側は低い（前例と自己試験が揃っている）。高いのは 3 点。⑴ 1 時間の走りの「増え続ける」が、上限があって頭打ちの遅い集まり（M-2・M-3）を拾い、上限の無い溜まり（M-1）と分けられない。⑵ M-1 の直しは、`RemovedComponents` の読み手全部の取りこぼしの有無に響く。⑶ 1 時間の走りは SSP と画面を使う兄弟の走り（`mcp-ssp-catch-up` の SSP の測り・`ghost-call` の実機の確かめ）と時間を分ける必要がある。

## 7. 同じウェーブとのファイルの重なり

| 触りうるファイル | `ghost-call` | `windows-rs-boundary-prep` | `mcp-ssp-catch-up` | 段 |
|---|---|---|---|---|
| `tools/perf/*`（ps1・py・fixture・README） | 無し | 無し（約束 ⑶ で `tools/perf` に触らない） | 無し | 測り |
| `crates/wintf/src/ecs/world/mod.rs`・新しい `ecs/world/<数え上げ>.rs`（D1） | 無し | 無し（触るのは `typewriter/mod.rs`・`wndproc_bridge.rs`・`Cargo.toml`） | 無し | 測り（D1 を採るなら） |
| `crates/wintf/src/ecs/world/cost_diag.rs` | 無し | 無し | 無し | 測り（足すなら。`windows-rs-migration` とは重なる） |
| `crates/areka-emo-text/src/draw_metrics.rs`（M-3 の直し） | 無し | 無し（触るのは `viewbox_draw_underline.rs`・`viewbox_draw_glyphs.rs`） | 無し | 直し |
| `crates/areka-session/src/log_history.rs`（M-2 の直し・D2） | 無し（触るのは `ghost_seat_extra.rs` ほか） | 無し | 無し（areka-session は `reload.rs` だけ） | 直し（約束 ⑷ で areka-session は兄弟の着地の後） |
| 本体の `crates/areka/src/main.rs`（`perf_thread_report` 型の結線を足すなら） | 無し（約束 ⑴） | **有**（92 行の 1 行） | 無し | 測りの段では触れない |
| wintf の `unsafe impl Send/Sync` の 24 ファイル（`graphics/components.rs`・`graphics/visual/draw_tree.rs` ほか） | 無し | **有** | 無し | 直しが当たれば兄弟の着地の後 |

測りの段（`tools/perf` と、D1 なら wintf の `ecs/world/` の新しいファイルと `mod.rs` の 1 行）の重なりは 0。後のウェーブの `windows-rs-migration` とは、`cost_diag.rs` に足す場合と、直しが `windows::` を書くファイルに入る場合に重なる。

## 8. 設計で決めること（案と調べの持ち越し）

1. 内訳の private の読みを、新しいサブコマンドにするか、`run` に足すか、長い走りだけに出すか（4.1 の A1〜A3）。
2. 頭打ちの判定を、内訳の側に新しく書くか、`judge_convergence` を開くか（4.2 の B1〜B3）。
3. 1 時間の水準の下限（途中で切れた判定）の較正値と、⑷b の枝の足し方（要件 2.5）。
4. 静寂の関門の扱い（4.3 の C1〜C3）。
5. 診断の数え上げの置き場（4.4 の D1〜D4 とその組み合わせ）。
6. 毎分の底の並びを、どの形で spec のフォルダに残すか（内訳の中か別のファイルか。要件 5.1）。
7. トークの回数に数える印の組と、`steady_talk_replace` の畳み方（要件 3.3・R-5）。
8. 静寂の関門の外し方（要件 1.3 で CPU の静寂の確認を走りの前提にしないと決めた。4.3 の C3 の中で、既存の水準の挙動を変えない形を選ぶ）。

**調べが要る（Research Needed）**

- R-1: bevy_ecs 0.19.1 で、除去の記録の長さを外から読めるか（`World::removed_components()` の公開の口・`Messages` の `len`）。`clear_trackers` を毎 tick 呼んだとき、今の `RemovedComponents` の読み手が取りこぼさないか（2 tick のバッファの決まり）。
- R-2: M-1・M-2・M-3 の 1 トークあたりの大きさの見積もり（M-2 は emo2 の台本の本文の長さの分布から読める）。
- R-3: WPR のヒープの追跡を、release の areka（PDB の有無）に 1 時間かけられるか。記録の大きさと、走りの CPU を乱す度合い（メモリの走りは CPU を採否に使わないので許されるかもしれない）。
- R-4: トーク直後の約 1.5 MB の段が 15〜30 秒残ると、15 秒の採取の 4 点の最小が段の上に乗る分があるか（トークの間隔が 15 秒に近いと、毎分の底が段を含みうる）。1 分の底でよいか、2 分の底か。
- R-5（数え直し済み）: 作業場に残っていた生の `run.log`・`procs.csv`（別の作業場の `target\perf-loop\idle-cpu-load\iter-7\memlong-1\`）で数え直した。`steady_talk` は 25 分全体で 65 回・5〜24 分目で 52 回、`steady_talk_done` は 66 回。毎分の底は 5 分目 247.05 MB → 24 分目 248.16 MB で、トーク 1 回あたり約 22 KB。brief の「約 100 回・8〜10 KB」は数え過ぎだった。requirements.md の現状の数は直した。設計で決めるのは、`steady_talk` 以外の始まりの印（`boot_talk`・`sstp_*`・`choice_script_started` ほか）を数えに入れるかと、`steady_talk_replace` の畳み方。

## 9. 要件討議へ送る点（要件の文言に関わるもの）

1. **要件 2.7 と 3.8 の食い違い**: `run` の出力に行を足すと `expected_marks_on.txt` が変わる。「既存の fixture の結果を変えない」を守るなら出し方を絞る（新しいサブコマンドか、長い走りだけ）。`run` に足すなら、要件 2.7 の文言を「既存の行の期待を変えない」に読み替える必要がある。
2. **「増え続ける」の意味（要件 4・5.3・6.6）**: 1 時間の走りでは、上限があって頭打ちの遅い集まり（`log_history` の Script の列は上限まで約 4〜8 時間）も「増え続ける」と出る。判定を「1 時間の窓の中の増え」と定めるのか、上限が分かっている集まりの分を除いて読むのか。上限のある増えが元と分かったときに、閉じる・上限を見直す・起票するのどれにするのか（brief の「`log_history` は増えの元ではない」の前提が崩れた）。
3. **頭打ちの上限の値（未決の点 2）**: 25 分の走りの後半 0.064 MB/分を「増え続ける」側に入れるなら、傾きの上限はそれより下になる。M-2 だけでもトーク 1 回に 1〜数 KB 増えうるので、上限の値によっては「頭打ち」に届かない。
4. **トーク数の数え方（要件 3.3）**: どの `event=` を 1 回と数えるか。brief の数との食い違い（R-5）。
5. **静寂の関門（要件 1.3）**: 1 時間の走りに静寂の確認を求めるか。`-AutoQuiet` は別の areka を在るだけで「静かでない」にするので、ほかのセッションの実機の走りとの重なりの確かめ（要件 1.6）の一部をすでに担っている。
6. **診断の数え上げの範囲と時期（要件 6.2）**: 測りの段で置けるのは wintf の ECS の数（か OS の道具）まで。areka-session（`log_history`）や emo-text の集まりの長さまで数えるなら、兄弟の着地の後になる。要件 6.2 の「トークごと」は、World の中では「決まった間隔ごと」になる。
7. **診断の数え上げを製品に残すか（未決の点 5）**: WPR のヒープの追跡で特定できるなら、製品に数え上げを残さない道もある。

要件討議で決まった: 1・5 は自明な直しとして要件 2.7・1.3 に入れた。2 は要件 5.4・6.7・7.5 に（上限のある集まりは上限に届いたときの大きさを記録して直しの的から外す）。3 は要件 4.2 に（傾きの上限の出発点 0.01 MB/分を設計で較正）。4 は要件 3.3 に（数えた印を並べる・印の組は §8 の 7）。6・7 は要件 6.2〜6.4 に（OS のヒープの追跡で当たりをつけ、指せない物だけ既定 OFF の観測を足して製品に残す）。

## 次の段

- 要件討議（`/kiro-requirements-discussion idle-memory-growth`）で上の 9. を決める。
- その後、設計（`/kiro-design idle-memory-growth`）で 8. の案を選び、R-1〜R-5 を調べる。

## 10. 設計の段の調べ（design 生成時）

- **Discovery Scope**: Extension（既存の `tools/perf` の道具の延長と、調べの結果で決まる直し）。light の調べに、R-1・R-3・R-4 の実物の読みを足した。
- **使った手引き**: `kiro-spec-design` の規則（design-principles・discovery-light・synthesis・review-gate）。領域のスキル（perf-loop-iteration・pasta 系）は範囲外のため読んでいない。

### 10.1 R-1: bevy_ecs 0.19.1 の除去の記録

- **読んだ物**: `C:\rust\cargo\registry\src\index.crates.io-1949cf8c6b5b557f\bevy_ecs-0.19.1\src\lifecycle.rs`（439〜475 行）・`world\mod.rs`（109・298・1735 行）・`message\messages.rs`（95〜245 行）。
- **外から長さを読めるか**: 読める。`World::removed_components()`（pub）が `&RemovedComponentMessages` を返し、`iter()` が部品ごとの `(&ComponentId, &Messages<RemovedComponentEntity>)` を返す。`Messages::len()`（pub）は 2 つのバッファの和。容量（`MessageSequence`）は `pub(crate)` で読めない。数え上げに要るのは長さだけなので足りる。
- **捨てる口**: `World::clear_trackers()` だけ（中身は `removed_components.update()` と `last_change_tick = increment_change_tick()`）。`removed_components` の欄は `pub(crate)` で、除去の記録だけを捨てる公開の口は無い。`Messages::update` は 2 つのバッファを入れ替えて古い方を空にする＝毎回呼べば記録は 2 回分だけ残る。呼ばなければ新しい方のバッファが際限なく伸びる（今の wintf）。
- **毎 tick 呼んだときの取りこぼし**: `try_tick_world` は 13 本のスケジュールを毎回すべて回すので、毎回走る系の `RemovedComponents` の読み手は、書かれた tick とその次の tick のどちらかで必ず読む。取りこぼしうるのは `run_if` で走らない回がある読み手だけ。`run_if` が付くのは `init_wuc_resource`・`init_window_graphics`・`visual_resource_management_system`・`deferred_surface_creation_system`（`ecs/world/mod.rs` 291〜345 行）で、後の 2 つが除去の記録を読むかは直しの段で確かめる。tick の門が省いた回は `try_tick_world` そのものが走らないので記録は捨てられない。
- **`last_change_tick` が進む影響**: 系はそれぞれの `last_run` で変化を読むので影響しない。影響するのは系の外から World を直に引いて `Changed`／`Added` を読む所だけ。見つけた `window_band.rs` 120 行の `Added<WindowHandle>` の問い合わせは排他の系 `apply_window_band(world: &mut World)` の中（bevy は排他の系の間 `last_change_tick` を系の時刻に置き換える）。`read_change_tick` を使う `areka-emo-text/src/actor_present.rs` 165 行・`areka-emo-present/src/presenter/refresh.rs` 165 行は、自分で控えた時刻と比べるので影響しない。
- **含意**: 直しの形は `try_tick_world` の末尾の `clear_trackers` 1 呼び出し。数え上げは公開の口だけで組める。外部の crate はそのまま使う。

### 10.2 R-3: release の記号（PDB）と xperf のヒープの記録

- **読んだ物**: `Cargo.toml` の `[profile.release]`（`opt-level='z'`・`lto=true`・`codegen-units=1`・`panic='unwind'`・`strip=false`・`debug` の指定なし）、`tools/perf/perf-loop.build.ps1`（144〜153・211〜214 行）、`invoke-cpu-sample.ps1` の冒頭。memlong-1 の実行体の置き場（別の作業場の `target\perf-loop\idle-cpu-load\iter-7\bin-B\`）に `areka.pdb`（42 MB）と `BUILD.txt`（`release_debug_env=line-tables-only`）がある。
- **結論**: 記号つきの release は、`Cargo.toml` に触らずに環境変数 `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で組む（perf-loop と CPU のサンプリングの道具の前例）。25 分の走りの実行体もこの組み方なので、本 spec の走りも同じ組み方にすると条件がそろう（要件 1.1）。
- **ヒープの記録**: この機械の `xperf.exe`（Windows Kits 10 の WPT）の `-help start` に `-heap`・`-Pids`（走っているプロセスに付ける）・`-PidNewProcess` がある。`-help heap` に `-a heap -pid N -stacks so`（残りの大きさの順に経路で束ねる）・`-range`・`-lifetime`・`-size` がある。areka は `#[global_allocator]` を差し替えていない（`send_timeout_tests.rs` のテストだけ）ので、確保は Windows のヒープ（`HeapAlloc`）を通り、記録に乗る。開始と停止は昇格が要る（`invoke-cpu-sample.ps1` の前例＝昇格していなければ UNAVAILABLE）。`wpaexporter.exe` も同じ所にある（使わない）。
- **含意**: 新しい script は作らず、手順を README に書く。昇格の要る 2 手は開発者に頼みうる。ETL は `target\` の下。

### 10.3 R-4 と判定の較正: memlong-1 の毎分の底

- **読んだ物**: 別の作業場に残っていた memlong-1 の `procs.csv`（areka 100 行・定常 96 行）と `run.log`。定常の始まり＝最初の `perf(apply_show)`（02:58:17.894）＋ 60 秒。定常の `steady_talk` は 63 回。
- **毎分の底（定常の始まりから 1 分ごと・MB）**: 246.871, 247.031, 245.500, 245.695, 247.055, 247.129, 247.184, 247.230, 247.438, 247.590, 247.633, 247.633, 247.633, 247.738, 247.738, 247.777, 247.777, 247.859, 247.906, 247.906, 248.160, 248.160, 248.129, 248.160。3〜4 区間目の凹みは起動直後の落ち着き。
- **4 窓の判定の形で読むと**: 後半の窓（3〜4）の傾き 0.0511 MB/分、窓の平均 246.547／247.451／247.754／248.070、末尾 − 中間 0.619 MB。後半の残差の標準偏差 0.0545 MB。2 分の底でも後半の傾き 0.0554 MB/分・残差 0.0543 MB でほぼ同じ。
- **R-4 の答え**: 1 分の底は、トーク直後の約 1.5 MB の段に乗っていない（後半の隣り合う底の上がりは最大 0.25 MB）。1 分の底を採る。
- **較正**: 60 分の走りの後半は約 29 点。残差 0.055 MB から傾きの標準誤差は約 0.0012 MB/分、3σ で約 0.004 MB/分。出発点の上限 0.010 MB/分（1 日 14.4 MB）はぶれの外にあるので、そのまま採る。25 分の走り（後半約 12 点）では 3σ が約 0.014 MB/分で上限に届くため、25 分の判定は参考に留める。差の上限は傾きの上限 × 窓の中心の間の分（60 分で約 0.29 MB）で、差のぶれ（約 0.02 MB）の外にある。
- **WS − private**: 定常の始め 31.2 MB・終わり 32.1 MB。
- **含意**: memlong-1 は新しい読みで `rising`（0.0511 > 0.010・0.619 > 約 0.12）。要件 4.2 の「25 分の後半は増え続ける側」と合う。要件の「前半 10 分 0.109・後半 10 分 0.064」「トークあたり約 22 KB（5〜24 分目）」は窓の取り方が新しい読みと違うので、記録では両方を並べて違いを書く。

### 10.4 道具の今の形（設計で引き直した所）

- `invoke-perf-run.ps1` は 976 行。静寂の関門は節 1（水準の検証より前）で、`-ConfirmQuiet`／`-AutoQuiet` が無く `-DryRun` でもなければ 2 で止まる。水準の正規化を関門の前へ上げれば、`hour` だけ関門を越えられる。自己試験は子の pwsh で本体を回せる（`-Build bogus` で関門を越えたかを 3 と 2 で見分けられる）。
- `idle-breakdown.py` の自己試験で `run` を丸ごと比べるのは `marks_on`（`procs.csv` あり）と `other_zero`（なし）の 2 件。`no_tick` は `cat=other` の行だけを見る。`breakdown.txt` を読むほかの道具（`compare`・`perf-analyze`・`perf-measure`）は `cat=` の行だけを読むので、`mem` の行を足しても動きは変わらない。
- judge の fixture は `case.txt` の終了コードで比べる。新しい検体は `generate_more.py` に足す決まり。
- `areka` の走りの採取は PID で絞るので、ほかの areka が走っていても数は混ざらない。静寂の関門を外すと「ほかの areka が在る」ことの機械の検出が無くなるので、走りの前に `Get-Process areka` で確かめる手順を置いた。

## 11. 設計の総合（Synthesis）

- **一般化**: 「長時間の走りの下限」を水準ごとの表 `PROFILE_MIN_SPAN_SEC` にし、judge の ⑷b と内訳の private の判定の両方が同じ表を読む。`long` だけの特別な枝を表の 1 行にした。
- **作るか使うか**: 窓・傾き・定常の始まり・発話の印の読みは `judge-perf.py` の物を使う（写しを持たない）。原因の調べは OS の道具（xperf のヒープの記録）を使い、製品の観測は xperf で指せない物に限る。除去の記録の捨て方は bevy の `clear_trackers` を使う（フォークも `[patch]` もしない）。ヒープの記録の要約は `xperf -a heap` を使い、`wpaexporter` の設定ファイルは作らない。
- **削ったもの**: ヒープの記録の script（手順で足りる）・毎分の底の別のファイル（`breakdown.txt` の `mem floors` の行で足りる）・`[mem]` 行を内訳の道具で読む口（grep で足りる）・`perf-loop` の `hour` 対応（使わない）・水準ごとの関門の引数（`hour` に結びつけた）。

## 12. 設計の段で決めたこと（§8 の 1〜8 の答え）

| § 8 | 決め | 根拠 |
|---|---|---|
| 1 出し方 | `run` の出力の**末尾**に `mem ` の頭の行で足す（A2）。既存の行は 1 文字も変えない | 要件討議で要件 2.7 を「新しい読みの行が足されることは除く」に直した。新しいサブコマンドにすると要件 3 の「内訳を出す」が 2 つのファイルに割れる |
| 2 判定の書き方 | 内訳の側の兄弟 `idle_memory.py` に書き、窓の定数と `split_windows`・`regression_slope_per_min` は `judge_perf` から読む（B3） | judge（3,817 行）を広く触らない。窓の切り方が 2 か所にずれない |
| 3 1 時間の下限 | `HOUR_RUN_MIN_SPAN_SEC = 3300`、⑷b の切れた枝を `PROFILE_MIN_SPAN_SEC` で一般化 | `long` の余裕（1,438.7 − 1,200 ≒ 240 秒）にそろえた |
| 4・8 静寂の関門 | `hour` は関門を求めず `quiet_mode = not_required`（C3）。`short`・`long` は変えない | 要件 1.3。関門の前に水準を正規化するだけで済む |
| 5 数え上げの置き場 | xperf のヒープの記録が先。指せないときだけ wintf の `ecs/world/mem_diag.rs`（D3 → D1）。決定論テストで赤を立てる（D4） | 要件 6.2。`ecs/world/` は兄弟の触るファイルにも約束 ⑷ の禁じたファイルにも無い |
| 6 毎分の底の残し方 | `breakdown.txt` の `mem floors` の行 | 要件 5.1。別のファイルを足さずに済む |
| 7 トークの数え方 | `steady_talk` だけ。トークあたりは判定と同じ後半の窓 | R-5 の数え直しと同じ印。`steady_talk_replace` は差し替えで二重になる。起動直後の凹みを避ける |

## 13. 設計討議で決まった点

- 閉じ方の判定式: 残りの傾き（後半の窓の傾きから上限のある集まりの増えの和を引いたもの）が傾きの上限 0.010 MB/分以下なら「説明がつく」。上限のある集まりだけが見つかったときは、直しの前の走りに同じ式を当てて閉じる（要件 5.4 に書き足した）。
- 決定論テストは直しと同じコミットに入れる。赤の証拠は、直しの無い状態でテストだけを回した出力を `record.md` に写して残す（枝の上の `cargo test` を常に緑に保つ）。
- 原因の調べと直しの検討（溜まりの元・直しの形・確かめる点）は兄弟の着地を待たずに続けて行い、待つのは直しのコードの変更から（要件 7.1 に書き足した）。
- 静寂の関門は `hour` の水準でだけ外す・`[mem]` 行はヒープの追跡で指せないときだけ作る・ヒープの追跡は README の手順だけ・水準の名前 `hour`・`HOUR_RUN_MIN_SPAN_SEC = 3300`・差の上限は 1 日 14.4 MB から走りごとに求める・トークは `steady_talk` だけを後半の窓で数える。
