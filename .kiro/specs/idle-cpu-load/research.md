# ギャップ分析: idle-cpu-load

> 対象: `requirements.md`（要件 1〜11・議題 1〜7）と、今の main（`9c856d477` の木）のコードと `tools/perf/`。
> 決めはしない。選べる形と、設計の前に決めることを並べる。コードの位置と数は設計・実装の着手時（C33 の着地の後）に引き直すこと。

## 0. 要約

- **測りの道具はほとんど揃っている。** `tools/perf/` には、プロセス（`cpu.csv`）・スレッド別（`perf(thread)`／`perf(process)`）・関数別（xperf の `dump.txt`・昇格が要る）・フレーム駆動の相別（`[tick] kind=window`・13 本のスケジュールごとの所要）の 4 段の採り方と順位表（`perf-rank.py`）、交互の採否（`perf-loop.ps1 prepare-ab／measure-ab`・`perf-compare.py`）が既にある。要件 3.1 の区分のうち「wintf の合成と写し」「表示の適用」「刻み（スレッド単位）」は今の記録から読める。
- **足りないのは 4 つ。** ⑴ SSP を同じ数え方で採る道具（今の `invoke-perf-run.ps1` は areka しか起こせず、棚卸の後の対の走りの `others/ssp.csv` はリポジトリの外の台本で採っている）。⑵ WorkingSet の採取（`tools/perf/` にもコードにも無い）。⑶ 区分の一部の印（クリック透過の毎 vblank の評価・SERIKO の `on_tick`・記録を書く処理）。⑷ bevy のタスクプールのワーカーを名簿へ載せる口（今は `unregistered_rest` に混ざる）。
- **要件の区分「DComp の commit」は今のコードに無い。** 合成層は WUC へ移っており、`CommitComposition` のスケジュールは空で、WUC は UI スレッドのメッセージの汲み上げの中で暗黙に反映する。印を置くコードの場所が無い。
- **待機の CPU の最有力の行き先は、表示の適用でも合成でもなく、画面の更新ごとの ECS の tick の固定費である**（根拠は §2）。emo2 の待機では表示の適用は 7 分で 276〜340 回（毎秒 1 回未満）しか起きないのに、tick は画面の更新周期（この機械では約 120 回/秒）で 13 本のスケジュールを全部回し、うち 7 本は bevy の多スレッドの実行器でワーカーを起こす。過去の `areka-P0-draw-load-parity` の順位表と A/B もこれを指している。
- **直しの最有力の 1 つ（tick の門を既定で入れる）は、要件が範囲の外に置いた `tick-gate-adoption`（保留）の持ち物で、その前に `background-result-tick-wake`（未着手）が要る。** 内訳がそう出たときに本 spec がどこまで直すかは、要件討議で決める必要がある（§7 の議題 2）。

---

## 1. 今あるもの（調べた結果）

### 1.1 `tools/perf/`（測りの道具）

| 道具 | 今できること | 本 spec との関係 |
|---|---|---|
| `invoke-perf-run.ps1`（1.2.0） | areka を `AREKA_APP_SMOKE_EXIT_MS` で決まった時間（`short`＝420 秒・`long`＝1500 秒）動かし、`run.log`・`cpu.csv`（`\Process(areka*)\% Processor Time` を 15 秒ごと・1 コア換算・約 1 秒幅の瞬時値）・`run-meta.txt` を出す。`-OutDir`・`-BinDir`（A/B の実行体）・`-RustLogExtra`・`-AutoQuiet`・`-SampleEtl`（段③）を持つ | 要件 1・2・9 の areka 側はそのまま使える。**既定の `RUST_LOG` は `info,areka_emo_present=debug`**（emo-present の perf の行が常に出る）。**`-OutDir` を省くと `%LOCALAPPDATA%\areka-diag\…` に出る**＝要件 1.3 のため毎回 `target\` の下を明示する。**`PASTA_DEBUG` は消さない**（下の 1.5） |
| `check-quiet.ps1` | 機械ぜんたいの CPU と、重いプロセスが働いていたかを見て `QUIET／NOT_QUIET` を出す。`-AutoQuiet` で走りの前に呼ばれる | 要件 1.2 はそのまま。**既定の「在るだけで落とす名前」は `areka` だけで、SSP は入っていない**＝「SSP なしの走り」を機械では確かめていない（要件 1.6・2.1） |
| `judge-perf.py` | 判定式 ⑴（コマの適用の間隔の p95 ≦ 172.5ms・系列は emo2 の `TargetId(0)/1000` に固定）・⑵（定常の刻みの追いつき 0）・⑶（確保 0）・⑷a（release の定常の平均 < 3.0%・ウォームアップ 60 秒を除く・採取点 5 点以上）・⑷b（20 分超で単調上昇しない＝`long` だけ） | 要件 9 の合否はこれ。**⑴ の系列は emo2 の値**（`FRAME_INTERVAL_JUDGED_SERIES`）なので、ぱすたの面 1002 の走りを `--mode verdict` にかけると ⑴ は判定不能（fixture `H20_judged_series_absent` の形）になる。面 1002 は `--mode baseline` の数か ⑷a の値だけを読む形になる |
| `perf-rank.py` | 4 段の順位表 `rank.txt`（`[1] プロセス`〜`[4] 相`） | 要件 3 の内訳の土台にそのまま使える |
| `perf-loop.ps1` ＋ `perf-compare.py` | A→B→A→B の交互の 4 本と採否（`noise = max(|A1−A2|, 0.30)`・`delta ≤ −noise` で ADOPTED・副指標 ⑴⑵⑶ の悪化で WORSE） | 要件 6.3・6.4 はこれ。目標の定義（`goals/*.toml`）は `draw-load-parity` しか無い＝本 spec 用の目標の定義を足すかは設計で決める |
| `invoke-cpu-sample.ps1` | xperf で CPU のサンプリング（呼出スタック）を採り `dump.txt` を書く（**昇格した PowerShell と `xperf.exe` が要る**） | 「そのほか」を割る最後の手段（要件 3.4）。release は `lto=true`・`opt-level='z'` でスタックが浅く出る |
| `perf_lines.py` | ログの行と `cpu.csv` の読み方を 5 つの道具で共有。**`cpu.csv` の見出しは `timestamp,cpu_percent_1core` に厳密一致**（違えば失敗） | WorkingSet の列を `cpu.csv` に足すと全部の読み手が倒れる＝別のファイルにする必要がある |

- **段② スレッド別**（`RUST_LOG` に `areka::perf=debug`）: 60 秒ごとに `perf(thread)`（役割名つき）と `perf(process)` を出す。役割名は固定語彙 `vblank`・`cursor_monitor`・`ui`・`ticker_dispatcher_kanade`・`ticker_loop`・`actor:<名前>`・`perf_report`・`unregistered_rest`（`crates/wintf/src/ecs/world/thread_registry.rs`・`crates/areka/src/thread_roles.rs`・`crates/areka/src/perf_thread_report.rs`）。**粒度は 15.625ms の量子**（1 秒あたり ±約 1.6 ポイント）。
- **段④ 相別**（`RUST_LOG` に `wintf::tick=debug`）: 1 秒窓ごとに `[tick] kind=window frame t_ms ticks skipped heartbeat wall_us max_us ui_cpu_us` と 13 本の `*_us`（`input_us`〜`framefinalize_us`・`commitcomposition_us` を含む）を出す（`crates/wintf/src/ecs/world/tick_diag.rs`）。13 本は壁時計、`ui_cpu_us` だけが UI スレッドの CPU 時間。消灯なら時刻も取らない。
- **SSP の同時の採取**: 棚卸の後の対の走り（`.claude/worktrees/kiro-start-bottom-row-text-clip-461b51/target/perf/inv49-pair/`）は `areka/`（`invoke-perf-run.ps1` の出力）と `others/ssp.csv`・`others/helper.csv`（見出し `timestamp,pid,cpu_percent_1core`・15 秒ごと）を持つが、**`others/` を書いた台本は `tools/perf/` に無い**。`tools/perf/README.md` §16 も「`invoke-perf-run.ps1` は SSP には使えない・SSP は手で起動し同じカウンタを同じ刻みで採る」と書くだけである。
- **WorkingSet**: `tools/perf/` にもクレートにも採る所が無い（`perf_ledger_goal.py` に古い Private メモリの数が 1 行あるだけ）。2026-10-31 の 176 MB／94 MB は `animated-surface-log-flood` の作業フォルダの使い捨ての台本（`health.csv`・5 秒ごと）で採ったもの。

### 1.2 既存の時間の印（形を変えてはいけない行）

| 行 | 出す所 | 読む所 |
|---|---|---|
| `perf(apply_show): 段階別計時`（target `areka_emo_present::presenter::timing`・debug） | `crates/areka-emo-present/src/presenter/timing.rs` の `emit_at`（`show.rs` から） | `judge-perf.py`・`perf-rank.py`・`perf_lines.py`・`fixtures/generate*.py`・クレートのテスト |
| `[render_surface] damage`（target `wintf::damage`・debug・12 欄） | `crates/wintf/src/ecs/graphics/systems/render.rs` の `log_damage` | **`tools/perf/` の道具は読んでいない**。読むのはクレートのテスト（`render_tests.rs`・`composite_systems_test.rs`・`areka-emo-text` の `visual_tree_*_test.rs` ほか） |
| `[tick] kind=window`（target `wintf::tick`・debug） | `crates/wintf/src/ecs/world/tick_diag.rs` | `perf-rank.py`・`judge-perf.py`（任意種） |
| `perf(thread)`／`perf(process)`（target `areka::perf`・debug） | `crates/areka/src/perf_thread_report.rs` | `perf-rank.py`・`judge-perf.py`（任意種） |
| 発話区間の印 `event="steady_talk"` ほか | `crates/areka-kanade/src/schedule/{boot,steady,sstp,close,change,mod}.rs` | `judge-perf.py`（`talk_peak_cpu_pct`） |

- どの行も `tracing` の fmt の層（`crates/areka-session/src/log_history.rs` の `init`）が既定の時刻（UTC・マイクロ秒）で出す。新しい印を同じ `tracing` の debug の行で出せば、要件 4.4（同じ時刻の基準）は追加の仕組み無しで満たせる。
- 記録の層は 3 つ（標準出力の fmt・履歴・写し）で、fmt の層は呼んだスレッドの上で同期に書く。

### 1.3 スレッドと「何がどこで回るか」

| スレッド（役割） | 回るもの | 起きる頻度（待機中） | 出どころ |
|---|---|---|---|
| `wintf-vsync`（`vblank`） | `DwmFlush()` で次の vblank を待ち、共有の `Event` を `notify` | 画面の更新周期（この機械は約 120 回/秒） | `crates/wintf/src/runtime/tick_bridge.rs` |
| UI スレッド（`ui`） | `run_async_tick` → `tick_one_frame` → `decide_tick`（門・既定は無効）→ `try_tick_world`（13 本のスケジュール）→ `flush_window_pos_commands`。同じ vblank で `relay_vblank` → クリック透過の `run_click_through` → `evaluate_targets`。WUC の暗黙の反映（DispatcherQueue をメッセージの汲み上げに相乗り）。emo-present の表示の適用（`EmoPresenter` は NonSend）。`render_surface`（印の付いた描画面だけ） | tick とクリック透過の評価は vblank ごと。表示の適用と描き直しは変化のあるときだけ | `tick_bridge.rs`・`crates/wintf/src/ecs/world/mod.rs`・`crates/wintf/src/ecs/clickthrough/controller.rs`・`render.rs` |
| bevy の `ComputeTaskPool` のワーカー（**名簿に無い**＝`unregistered_rest`） | 多スレッドの実行器で回る 7 本（`Input`・`Update`・`PreLayout`・`Layout`・`PostLayout`・`Draw`・`FrameFinalize`）の係。`tree_system.rs` の並列の巡回 | tick ごとに 7 回の起床と待ち（既定の `TaskPool::default`＝論理 CPU 数ぶん・この機械は 22） | `world/mod.rs` の `single_threaded_schedules()`（単一スレッドは 6 本だけ）・`crates/wintf/src/ecs/common/tree_system.rs` |
| カーソル監視（`cursor_monitor`） | `GetCursorPos` を 12ms ごと | 約 83 回/秒 | `crates/wintf/src/ecs/clickthrough/monitor.rs`（`POLL_INTERVAL`） |
| `loop-ticker`（`ticker_loop`） | 16ms の絶対グリッドで `SerikoSink::send_tick` | 62.5 回/秒（表示の変化に関係なく） | `crates/areka-ghost/src/ticker.rs`（`LoopTickerConfig::default`）・`crates/areka-runtime/src/lib.rs`（結線） |
| seriko のアクター（`actor:seriko` 相当） | `SerikoMsg::Tick` ごとに `LoopRuntime::on_tick`（表示中の slot があれば評価） | 62.5 回/秒 | `crates/areka-seriko/src/actor.rs` |
| `ticker`（`ticker_dispatcher_kanade`） | dispatcher へ 50ms・kanade へ 1000ms | 20 回/秒＋1 回/秒 | `ticker.rs`（`TickerConfig::default`） |
| shiori のアクター | 手空きのたびに 500ms で汲み上げ | 2 回/秒 | `crates/areka-kanade/src/shiori/real.rs`（`IDLE_INTERVAL`） |

- メッセージの汲み上げは `GetMessageW` で待つ（`crates/wintf-winmsg-executor/src/lib.rs`）＝空回りは無い。
- **DComp の commit は無い。** 合成層は WUC へ移り（`tech.md`「`Commit()` 廃止→vsync tick の暗黙反映」）、`CommitComposition` のスケジュールは係が 0 本（`world/mod.rs` の 354〜355 行の注記）。WUC の反映は UI スレッドの上の OS の部品（DispatcherQueue・CoreMessaging）で起きる。

### 1.4 WorkingSet の見積もりに要る材料

- **入れ物（`SurfaceComposite`）**: 描画面ごとに 1 枚（`crates/wintf/src/ecs/graphics/composite.rs` の `storage`）＋1×1 の写し先。形式は合成の色空間で決まり、`U8`＝`B8G8R8A8_UNORM`（4 B/画素）・`F16`＝`R16G16B16A16_FLOAT`（8 B/画素）（`crates/wintf/src/ecs/graphics/color.rs`）。既定は `U8`（ゴーストの `descript.txt` の `areka.compose` が無ければ・`crates/areka-emo-present/src/compose_mode.rs`）。
- **WUC の描画面**: `B8G8R8A8UIntNormalized`（`crates/wintf/src/com/wuc.rs`）。atlas の offset へ写す形。
- **当たりの ID の描き先**: `B8G8R8A8_UNORM`（`crates/wintf/src/ecs/graphics/id_target.rs`）。
- **画像の覚え**: emo-present の合成メモ `ComposeCache`（容量 3・LRU・書き出しの控えは原寸の絵、例 382×547×4＝835,816 バイト・`crates/areka-emo-present/src/cache.rs`）、emo-present の atlas（`gpu_atlas.rs`）、復号した画像（WIC → D2D の bitmap）、動く絵のコマ。全部の目録はまだ無い＝**Research Needed**。
- この機械の GPU は CPU 内蔵（Core Ultra 9 185H）なので、D3D の資源が WorkingSet にどう数えられるか（共有のメモリの分が入るか）は自明でない＝**Research Needed**（`\GPU Process Memory(pid_*)\Shared Usage`・`Dedicated Usage` のカウンタと並べる案）。

### 1.5 ぱすたと 9276

- `doc/pasta-real-run.md` 2 節: 開発者の PC には利用者の環境変数 `PASTA_DEBUG=1`・`PASTA_DEBUG_PORT=9276` があり、ぱすたのゴーストはどれも 9276 で待ち受けようとする。起動の塊の中で `PASTA_DEBUG` を消すと、areka のぱすたは 9276 を開かない（確かめ済みと書いてある）。
- `invoke-perf-run.ps1` は `PASTA_DEBUG` を消さない。emo2 もぱすたで作られているので、SSP のぱすたが 9276 を握っていると、そのままの起こし方では emo2 の読み込みに影響しうる（記憶にある LOAD 失敗の件）。要件 1.4 の確かめ（9276 の空き）は手順として足す必要がある。

---

## 2. 待機の CPU の行き先の候補（もっともらしい順・直しは決めない）

**手がかりの数**: 棚卸の後の emo2 の 2 本の `run.log` は、7 分で `perf(apply_show)` が 276 行（SSP なし）と 340 行（SSP と同時）＝**表示の適用は毎秒 1 回未満**、`run.log` は 7 分で 1,312 行（毎秒約 3 行）。それでも定常の平均は 10.88%・14.83%。待機の CPU は「変化の量」に比例する所ではなく、**時間に比例する固定費**にある見込みが高い。

| 順 | 候補 | コードの根拠 | 過去の数（今の main では取り直し） | 今の記録で読めるか |
|---:|---|---|---|---|
| 1 | **画面の更新ごとの ECS の tick の固定費**（門が既定で無効なので、変化の無い回も 13 本を全部回す） | `tick_bridge.rs` の `run_async_tick`／`tick_one_frame`・`world/mod.rs` の `tick_gate_enabled`（既定 `false`）と `try_tick_world`・`tick_gate.rs` | `completed/areka-P0-draw-load-parity/results/summary.md`: tick は 119.58 回/秒・1 回あたり約 578µs・その 98% は表示に変化が無い・上位は `FrameFinalize` 182µs と `Draw` 143µs。門を入れた点灯の走りは定常 3.30%（門なし 17.04%・`tick-gate-adoption` の brief） | 読める（段④ `[tick]`・段② `ui`） |
| 2 | **bevy の多スレッドの実行器のワーカーの起床と待ち**（7 本 × tick ごと） | `single_threaded_schedules()` が 6 本だけ・bevy 0.19 の `multi_threaded.rs` は `ComputeTaskPool::get_or_init(TaskPool::default)` | 同 summary の周 3: 名簿の外 51.8%（5.859 cpu_s/60s）は tick に比例する `ComputeTaskPool` のワーカー・1 tick あたりワーカー側 815µs 対 UI 自身 695µs。7 本を `SingleThreadedExecutor` へ寄せた A/B は差 −12.19 ポイント・ばらつき 12.80 で不採用 | 一部（`unregistered_rest` の差としてだけ。ワーカーは名簿に無い） |
| 3 | **クリック透過の vblank ごとの評価とカーソル監視** | `tick_bridge.rs` の `relay_vblank`（vblank ごとに `notify`）→ `controller.rs` の `run_click_through` → `evaluate_targets`（窓ごとに `ScreenToClient` と当たりの読み）。`monitor.rs` の 12ms の `GetCursorPos` | 測っていない | 一部（`cursor_monitor` はスレッド別で読める。UI スレッドの上の評価は `ui` に混ざる） |
| 4 | **SERIKO の 16ms の刻みと `on_tick`**（変化に関係なく 62.5 回/秒のスレッドの往復）と 50ms・1s の刻み | `ticker.rs` の `LoopTickerConfig::default`（16ms）・`areka-runtime/src/lib.rs` の結線・`areka-seriko/src/actor.rs` の `SerikoMsg::Tick` | brief: 刻みの追いつきは 0 件。刻みの起こし方を dola の時刻へ移しても CPU は減っていない | スレッドの CPU は読める（`ticker_loop`・`actor:*`）。`on_tick` 1 回の所要は印が無い |
| 5 | **描き直し（入れ物への合成と描画面への写し）と GPU のドライバのスレッド** | `render.rs` の `render_surface`（`Changed<SurfaceGraphicsDirty>` の描画面だけ）。面 1002 はコマごとに根の命令の列が替わり全部の合成になる見込み | 面 1002（入れ物が入る前）: 適用 1 回 1,987µs・毎秒約 14 回＝1 コアの約 3% | 読める（`wintf::damage` の `compose_us`・`present_us`・段④ `rendersurface_us`）。ドライバのスレッドは `unregistered_rest` |
| 6 | **WUC の暗黙の反映・DWM との往復**（UI スレッドの tick の外） | `tech.md`・`world/mod.rs` の空の `CommitComposition` | 測っていない | 差し引きでなら読める（段② `ui` の CPU − 段④ `ui_cpu_us` の和＝UI スレッドの tick の外） |
| 7 | **記録を書く処理** | `log_history.rs` の fmt の層（同期）＋履歴と写しの層。`invoke-perf-run.ps1` は `areka_emo_present=debug` を常に開ける | emo2 は毎秒約 3 行＝小さい見込み。面 1002 は適用ごとの debug 行が毎秒約 14 行 | 印が無い（行の数は数えられる） |

- 1 と 2 は同じ根（vblank ごとに 13 本を回すこと）の 2 つの面で、UI スレッドとワーカーに分かれて出る。この機械は 120Hz なので、60Hz の機械より tick の固定費が倍に出る。SSP は画面の更新周期に縛られない＝**測りの機械の画面の更新周期を条件として記録する必要がある**（要件 1.6 の欄に無い）。
- 過去の数は bevy 0.19 への更新の後・`wintf-visual-damage-redraw`・入れ物・`tick_wake` の dola の時刻への移しより前のもので、そのまま今の姿として使えない（要件 2 の取り直しが要る理由）。

---

## 3. 要件と資産の対応（ギャップの印: Missing＝無い・Unknown＝調べが要る・Constraint＝制約）

| 要件 | 使える資産 | ギャップ |
|---|---|---|
| 1.1 `tools/perf/` の手順で測る | `invoke-perf-run.ps1`・`judge-perf.py`・`perf-loop.ps1`・`perf-compare.py` | Constraint: 7 分 ×2 の交互は過去に分解能が足りなかった（`draw-load-parity` で A 自身が 6.3〜27.5% に散らばった・`tick-gate-adoption` の brief は夜間・25 分・n≥3 のどれかを求める） |
| 1.2 静かな机 | `check-quiet.ps1`・`-AutoQuiet` | なし |
| 1.3 `target\` の下だけ | `-OutDir` | Constraint: 省くと `%LOCALAPPDATA%` へ出る |
| 1.4 9276 の確かめ | `doc/pasta-real-run.md` の `Get-NetTCPConnection` の 1 行 | Missing: ランナーに確かめが無い・`PASTA_DEBUG` を消さない |
| 1.6 条件の記録 | `run-meta.txt`（版・コミット・マシン・電源の設定） | Missing: SSP の版・同時に動いていたもの・**画面の更新周期と拡大率** |
| 1.7 SSP と同じ数え方 | `cpu.csv` の数え方（`% Processor Time`・15 秒・60 秒のウォームアップ） | **Missing: SSP を採る道具**（今は使い捨ての台本・見出しも違う） |
| 2.1 emo2 の取り直し（SSP なし・SSP と同時） | ランナー | Missing: 「SSP なし」を機械で確かめる所（`check-quiet` の既定は SSP を見ない）。WorkingSet |
| 2.2 面 1002 | `doc/pasta-real-run.md` | Unknown: 面 1002 を出したままにする手順（ぱすたの台本の流れで面 1000 へ替わることがある・`animated-surface-log-flood` の記録）。⑴ は emo2 固有で使えない |
| 2.3 SSP の emo2・面 1002 | `README.md` §16 の手順（手で） | Missing: SSP 側の採取・面 1002 の確かめ（SSTP の `GetProperty`・SSP の MCP） |
| 3.1 区分ごとの内訳 | 段②④・`wintf::damage`・`perf(apply_show)` | Missing: 「DComp の commit」に当たる所が無い（§4）。tick の固定費・ワーカー・クリック透過が区分に無い |
| 3.2 回数・所要・積 | `[tick]`（1 秒窓）・`wintf::damage`（回ごと）・`perf(apply_show)`（回ごと） | Missing: SERIKO の `on_tick`・クリック透過の評価・記録の 1 回ごとの所要 |
| 3.3 「そのほか」 | 段② `unregistered_rest` | Missing: bevy のワーカーを名簿へ載せる口（`bevy_tasks` 0.19.1 の `TaskPoolBuilder::on_thread_spawn` が使える） |
| 3.5 印そのものの重さ | 段②④ は消灯で費用 0（前置ガード） | なし（点灯と素の走りの比べは道具でできる） |
| 4.1 新しい印 | `tracing::enabled!` の前置ガードの型（`render.rs`・`tick_diag.rs`） | Missing: 上の 3 か所。target の名前を決める |
| 4.2 既存の行を変えない | — | Constraint: `[tick]`・`perf(thread)`・`perf(process)` も読まれている（要件に名前が無い） |
| 4.5 fixture の結果を変えない | `judge-perf.py --selftest`・`perf-loop.ps1 selftest` | Constraint: 道具を触るなら同じ塊で自己較正を通す |
| 5 WorkingSet の内訳 | 1.4 の材料 | Missing: 採取・描画面と入れ物の数と大きさの一覧の出し方。Unknown: CPU 内蔵の GPU の資源の数え方 |
| 6 直しと交互の測り | `perf-loop.ps1`・`perf-compare.py` | Constraint: 分解能（1.1 と同じ）。目標の定義が `draw-load-parity` しか無い |
| 7 直しが守ること | 刻みの門は「疑わしいときは回す」で作ってある（`tick_gate.rs`） | Constraint: 門を既定で入れると、旗を立てない背景の結果が最大 30 コマ遅れる（`background-result-tick-wake` の brief）＝要件 7.2 と当たる |
| 8 収まらないとき | — | なし（手続き） |
| 9 完了の確かめ | ⑷a | Constraint: 定常の平均は発話の区間を除かない（`judge-perf.py` の `steady_cpu`） |
| 10 件 2 | `perf(apply_show)` の時刻・`[tick]`（1 秒窓） | Missing: 長い間隔の中を区分で埋めるには 1 秒窓では粗い＝回ごとの印か、長い tick だけを出す印が要る |
| 11 記録 | — | なし |

---

## 4. 要件とコードの食い違い

1. **「DComp の commit」（要件 3.1・10.1・brief）**: DComp は撤去済みで、WUC は明示の commit を持たない。`CommitComposition` は空のスケジュールで、段④の `commitcomposition_us` はほぼ 0 になる。この区分は「WUC の暗黙の反映（UI スレッドの tick の外の時間）」と読み替えるか、段③の関数別（`Windows.UI.Composition`・`dcomp.dll`・`CoreMessaging` のフレーム）でしか割れない。
2. **要件 3.1 の区分に最有力の候補が無い**: tick の固定費（変化の無い回の 13 本）・bevy のワーカー・クリック透過の毎 vblank の評価とカーソル監視は、今の区分ではどれも「そのほか」へ落ちる。過去の数どおりなら「そのほか」が大半になり、要件 3.4 の分岐へ必ず入る。
3. **要件 4.1 の「印の無い区分」**: 段④の `[tick] kind=window`（13 本ごとの所要・`rendersurface_us` を含む）と段②の `perf(thread)` が既にある。要件の作り手はこれを前提にしていない。足す印は §3 の 3 か所程度に縮む見込み。
4. **Out of scope の理由書き「`wintf::damage` の行は `tools/perf/` の判定の台本が読む」**: `tools/perf/` の道具は `wintf::damage` を読んでいない（読むのはクレートのテスト）。「形を変えない」こと自体は正しい。逆に、`tools/perf/` が読む `[tick]`・`perf(thread)`・`perf(process)` の行が「変えない」一覧に入っていない。
5. **要件 1.7・2.3・9.3 の「同じ数え方」**: それを担う道具がリポジトリに無い。棚卸の後の対の走りの SSP の数は、見出しの違う使い捨ての CSV から出ている。
6. **要件 1.4（SSP のぱすたと areka のぱすたを同時に起こさない）**: `doc/pasta-real-run.md` は `PASTA_DEBUG` を消せば両方を同時に起こせる（areka は 9276 を開かない）と書く。要件の「同時に起こさない」はこの手順より強い。どちらに寄せるかで面 1002 の測り方（交互か同時か）が変わる。
7. **要件 2.2・9.5（面 1002 を `tools/perf/` の手順で）**: `judge-perf.py` の ⑴ の系列は emo2 の定義に固定されており、ぱすたの走りでは判定不能になる。面 1002 は ⑷a の値と `--mode baseline` の数を読む形になる。面 1002 を出し続ける手順も道具に無い。
8. **範囲の外の「刻みを省く門」と、最有力の直し**: 内訳が §2 の 1・2 を大きいと示したとき、一番効く直しは門の既定の有効（`tick-gate-adoption`・保留・`background-result-tick-wake` の後）か、実行器の単一スレッド化（過去に効きは見えたが分解能で不採用）になる。前者は要件の Out of scope に当たる。

---

## 5. 実装の選択肢

### 案 A: 既存の道具と行を延ばす（最小）

- 測り: `invoke-perf-run.ps1` に「並べて採る相手のプロセス」（SSP・helper）の CPU と、areka／相手の WorkingSet を別のファイル（例 `companions.csv`・`mem.csv`）へ書く口を足す。`cpu.csv` の見出しは変えない。9276 の確かめと、SSP の在不在・画面の更新周期を `run-meta.txt` に足す。
- 内訳: 段②④ を点灯した走りで読み、UI スレッドの tick の外を差し引きで出す。新しい印は 3 か所だけ（クリック透過の評価・SERIKO の `on_tick`・記録）を新しい target の debug の行で足す。bevy のワーカーは `ComputeTaskPool` を起動時に `on_thread_spawn` つきで作って名簿へ載せる。
- ✅ 道具の形（`perf-rank.py` の 4 段・交互の手順）にそのまま乗る。読み手が増えない。
- ❌ `invoke-perf-run.ps1`（921 行）がさらに太る。SSP を起こす手順は手のまま。

### 案 B: SSP 側を別の道具にする

- `tools/perf/` に「既に動いているプロセスを pid で決まった時間採る」道具（`invoke-process-sample.ps1` の類）を新しく置き、SSP・helper・areka のどれにも同じ数え方（`% Processor Time`・15 秒・WorkingSet）を当てる。`invoke-perf-run.ps1` はそれを子として呼ぶか、並べて走らせる。
- ✅ 数え方が 1 か所に閉じ、要件 1.7 の「同じ数え方」を構造で示せる。SSP の面 1002 の走りにもそのまま使える。
- ❌ 新しい道具に自己較正（`--selftest` の型）と README の節が要る。

### 案 C: 段階を分ける（測りを先に・直しは内訳の後）

- 段 1: 案 A か B で取り直しと内訳（要件 2・3・5）。段 2: 内訳を開発者に示し（要件 6.2）、直しの形を決める。段 3: 直しと交互の測り。段 4: 完了の確かめ（要件 9）と件 2。
- 直しの候補（内訳しだい・決めない）: ⒜ 多スレッドの 7 本を単一スレッドの実行器へ（`world/mod.rs` の 1 か所・WUC の制約とは逆向きなので安全側）。⒝ tick の門を既定で有効に（`tick-gate-adoption` を取り込むか待つ）。⒞ クリック透過の評価を「カーソルが動いた回と描画面が替わった回」に絞る。⒟ SERIKO の刻みを固定の 16ms から dola の締め切り（次のコマの時刻）へ。⒠ 描き直しの経路の詰め（面 1002）。
- ✅ 要件 6.2 の承認の点と、要件 8 の分ける判断の点が自然に入る。
- ❌ 直しの規模が段 2 まで見えない。

---

## 6. 規模とリスク

- **規模: L**（1〜2 週間）。測り（道具の足し・取り直し・内訳）で M、直しは内訳しだいで S〜L。過去の数どおりなら直しの中心は wintf の tick の駆動で、1 か所の変更は小さいが、交互の測りの本数と夜間・長い走りの所要が大きい。
- **リスク: High**。⑴ 測りの分解能（7 分の交互では差が見えなかった前例）。⑵ 最有力の直しが別 spec（`tick-gate-adoption`）の持ち物で、その前提（`background-result-tick-wake`）が未着手。⑶ 実行器を単一スレッドにする・門を入れるはどちらも全部の係の順序とドラッグ・入力・アニメの時刻に触る（過去の周 1 はドラッグで落ちた）。⑷ CPU 内蔵の GPU で WorkingSet の内訳が自明でない。

---

## 7. 設計への申し送り

### 要件討議で決めること（答えで作業が変わるもの）

1. **内訳の区分の組み直し**: 「DComp の commit」を「WUC の暗黙の反映＝UI スレッドの tick の外の時間（差し引き）」に読み替えるか。区分に「変化の無い回の tick（13 本）」「bevy のタスクプールのワーカー」「クリック透過の評価とカーソル監視」を足すか。足さなければ要件 3.4 の分岐へ入る見込みが高い。
2. **刻みの門と本 spec の境界**: 内訳が tick の固定費を最大と示したとき、⒜ 門の採用（`tick-gate-adoption`）を v0.2.0 へ入れて本 spec の前提にする、⒝ 本 spec に取り込む（`background-result-tick-wake` を先に）、⒞ 門以外（実行器の単一スレッド化・クリック透過の絞り・SERIKO の刻みの締め切り化）だけで ⑷a を目指す、のどれにするか。v0.2.0 の門（⑷a）を止める要因になる spec は版へ入れる、が今の決まりの読み方。
3. **交互の測りの分解能と採否の規則**: 7 分 ×2 の交互（`short`）で足りるか。n を増やす・`long` で採る・夜間に採る・点灯した走りの段②④の差（スレッドの CPU 秒）を採否の副の根拠にする、のどれか。要件 6.4（下がったと言えなければ採らない）の「言える」の基準をどこに置くか。
4. **SSP 側の採取を `tools/perf/` の道具にするか**（案 A の口か、案 B の別の道具か）と、SSP のウォームアップの除き方（areka は起動から 60 秒・SSP は採取の始めから？）。
5. **画面の更新周期と拡大率を測りの条件に入れるか**（要件 1.6）。tick の数は更新周期に比例し、SSP は比例しない。
6. **面 1002 を出したままにする手順**（MCP の `sakurascript` で `\s[1002]`・SSTP・ぱすたの台本任せ）と、SSP 側で面 1002 を確かめる手順。⑴ が使えないことの扱い。
7. **要件 1.4 の強さ**: SSP のぱすたと areka のぱすたを同時に起こさない（交互）か、`PASTA_DEBUG` を消して同時に起こすか。
8. **記録を書く処理の測り方**: 新しい印（記録の層の所要を測る層）か、`RUST_LOG` を変えた走りの差か。
9. **新しい印の置き場と target の名前**: クリック透過の評価（wintf）・SERIKO の `on_tick`（areka-seriko）・記録（areka-session）・bevy のワーカーの名簿（wintf か areka の起動）。件 2 のために、長い tick（例えば上限を超えた回）だけを回ごとに出す印を足すか。

> 要件討議での扱い: 1（区分の組み直し）と 5（画面の更新周期と拡大率）は要件へ直した（要件 3.1・10.1・1.6）。2（刻みの門の境界）と 7（9276 の強さ）は議題にした。3・4・6・8・9 は設計（`/kiro-design`）で決める。

### Research Needed（設計の段で調べる）

- CPU 内蔵の GPU（Intel Arc）で、D3D11 の texture と WUC の描画面が `WorkingSet` にどう入るか。`GPU Process Memory` のカウンタとの並べ方。
- WUC の暗黙の反映の CPU が UI スレッドの上に出るか、別の OS のスレッド（`unregistered_rest`）に出るか。段③（昇格した xperf）で 1 度確かめる。
- `ComputeTaskPool` を起動時に作り直す（`on_thread_spawn` で名簿へ登録）ことが、bevy 0.19 の `get_or_init` と、`tree_system.rs` の使い方とぶつからないか。
- 画像の覚えの全部の目録（`ComposeCache`・atlas・復号した画像・動く絵のコマ）と、その大きさの出し方。
- 120Hz と 60Hz の機械で tick の固定費がどう違うか（同じ機械で更新周期を変えて測れるか）。

---

## 8. C33（`multi-ghost-closing`・`extra-character-windows`）との重なり

本 spec は C33 の着地の後に単独のウェーブで取る（`roadmap.md`）ので、同時の編集の衝突は起きない。着地の後に測りへ効く所を挙げる。

| C33 の spec | 触る所 | 本 spec への効き |
|---|---|---|
| `multi-ghost-closing` | `crates/areka-session/src/smoke_exit.rs`・`app_exit.rs`・`session_end.rs` ほか | `invoke-perf-run.ps1` は `AREKA_APP_SMOKE_EXIT_MS` と目印の文言 `smoke 自動 close ゲート有効`（`LOG_MARKER_SMOKE_GATE`）で走りを終え、終了コードを見る。終わり方が変わると採取が失敗しうる＝着地の後に `-DryRun` と短い 1 本で確かめる |
| `multi-ghost-closing` | `crates/areka-kanade/src/schedule/{mod,close}.rs`・`msg.rs`・`actor.rs` | `judge-perf.py` は発話区間の印の `event=` の名前（`schedule/*.rs` の語）を写しで持つ。名前が変われば `talk_peak_cpu_pct` が黙って空になる |
| `multi-ghost-closing` | `crates/areka/src/main.rs` | `AREKA_TICK_GATE` の読み（`tick_gate_config::apply_from_env`）と `perf(thread)` の報告器の起動がここにある。本 spec が門や実行器を触るなら同じファイル |
| `extra-character-windows` | `crates/areka-runtime/src/lib.rs`・`target_map.rs`・`switch_assets.rs`・`crates/areka/src/emo2_boot/mod.rs`・`crates/areka/src/menu/captions.rs`・`crates/areka-emo-present/src/balloon.rs` | `areka-runtime/src/lib.rs` は SERIKO の 16ms の刻みの結線の場所（直しの候補 ⒟ と同じファイル）。3 人目からの窓が増えるゴーストでは、窓ごとのクリック透過の評価と描画面の数（WorkingSet）が増える。emo2 の窓の数が変わるかは着地の後に確かめる |
| 両方 | `crates/areka-session/*` | 記録の層（`log_history.rs`）は `areka-session` にある。記録の印をここに足すなら、着地の後の木で行の番号を引き直す |

- `multi-ghost-runtime`（着地済み）で席ごとの kanade・seriko の束になっている。1 体の走りでもスレッドの数と役割名が前と違いうるので、段②の役割名の一覧は取り直しの最初の走りで確かめる。
- 棚卸の後の 2 本（10.88%・14.83%）は C33 より前の木の数。要件 2 の取り直しは C33 の着地の後の main で行う。

---

## 9. 設計の段の調べと決め（`/kiro-spec-design`）

> 発見の種類: **light**（既存の系の延長）。読んだ skill: `kiro-spec-design`（規則 5 本）・`perf-loop-iteration`（相の手順）・係の文書 `perf-analyze`／`perf-implement`／`perf-measure`／`perf-review`。外部の新しい依存は無い。

### 9.1 自走の改善ループの調べ

- 目標の定義（`tools/perf/goals/<名前>.toml`）で道具は切り替わる。`draw-load-parity` は本 spec と同じ合否（⑷a・3.0%）を目指して作られており、鍵はどれも汎用（README §13）。
- `draw-load-parity` に書き込まれている所: `perf-analyze.md` の台帳と設計の在り処と候補 C16〜C20、`perf_ledger_goal.py` の `GOAL_TEXT_TEMPLATE`（⑴〜⑷b・25 分の最終判定）と `BRIEF_ROWS`、スキルの出力の根（`%LOCALAPPDATA%`）。
- `perf-loop.ps1` は相手のプロセスを起こさず採らない。WorkingSet は `tools/perf/` のどこにも無い。出力の根は `-OutRoot` で変えられる。FINAL は build ごとに 1 本（`builds_final`）、水準は `long_profile`。
- `perf-compare.py` の採否: `noise = max(|A1−A2|, 0.30)`・`delta ≤ −noise` で ADOPTED・副指標の悪化（`_ms`・`_pct` は 1.05 倍超、数は増え）で WORSE・それ以外 NO_DIFF。
- `perf-review` の 7 つの機械の検査（Cargo.toml・13 本の順序・Z 指令のテスト・既存の行の語彙・前置ガード・1,000 行・兄弟の置き場）は本 spec の要件 4.2・4.3・7 にそのまま合う。
- 順位付けの走りの `RUST_LOG` の足しは定数 `wintf::tick=debug,areka::perf=debug`（`perf-loop.measure.ps1`）。

### 9.2 印の置き場の調べ

- tick の全体: `crates/wintf/src/runtime/tick_bridge.rs` の `tick_one_frame_with`。クリック透過の評価: `crates/wintf/src/ecs/clickthrough/controller.rs` の `run_click_through` → `evaluate_targets`。SERIKO: `crates/areka-seriko/src/actor.rs` の `dispatch_message` の `SerikoMsg::Tick` の腕。
- 前置ガードの型: `tick_diag.rs` の `is_enabled`（`tracing::enabled!`）・`render.rs` の `log_damage`。
- areka-seriko の依存は dola・areka-sakura・areka-emo-compose・areka-parsers・areka-actor・tracing で、wintf に依存しない。dola は tracing に依存しない＝共有の集計の型を置ける葉が無い。
- bevy のプール: `tree_system.rs` が `ComputeTaskPool::get_or_init(TaskPool::default)`。別に `WintfTaskPool::new`（復号のプール・`TaskPool::new()`）がある。wintf は `bevy_tasks` を直接の依存に持つ。名簿の登録口は `thread_registry::register_current_thread`。
- `perf-rank.py` は役割名のうち `unregistered_rest` だけを名で扱う＝役割名を足しても段②の読みは壊れない。

### 9.3 総合（synthesis）

- **一般化**: SSP・helper・areka の CPU と WorkingSet を「同じ採取の輪の同じ瞬間に採る 1 つのファイル（`procs.csv`）」にまとめた。要件 1.7・2.3・5・9.3 が 1 つの採り方で済む。
- **作るか採るか**: 合否は `judge-perf.py`、採否は `perf-compare.py`、ループは既存のものを採る。新しく作るのは読み手が無い所（内訳の表の `idle-breakdown.py`）と印だけ。性能カウンタは `Get-Counter` を採り、ETW などの新しい仕組みは入れない。
- **削ったもの**:
  - SSP 専用の pid の採取の道具（案 B）は作らない。SSP はどの emo2 の走りでも areka と同時に動いているので、`invoke-perf-run.ps1` の輪の中で足りる。
  - WorkingSet の見積もりのための新しい印は作らない。`wintf::damage` の `surface_area` と画素の形式から出せる。
  - 記録を書く処理の印は作らない。印を出す走りと出さない走りの差（要件 3.5 の走り）から 1 行の費用を出し、内数として書く。
  - `[tick]` の行に欄を足さない（形を変えない）。tick 1 回の分布は新しい `[cost] cat=tick` で出す。

### 9.4 設計の決め（design.md に写した）

| 決め | 選んだ形 | 退けた形と理由 |
|---|---|---|
| SSP の採取 | `invoke-perf-run.ps1 -Companions` で同じ輪の同じ瞬間 | 別の道具（案 B）: 採取の瞬間がずれ、同じ数え方を構造で示せない |
| WorkingSet | `procs.csv`（`cpu.csv` は変えない） | `cpu.csv` に列を足す: `perf_lines.py` の見出しの厳密一致で全部の読み手が倒れる |
| 内訳の集計 | 新しい `idle-breakdown.py` | `perf-rank.py` に段を足す: 順位表の形と自己較正が変わる |
| 交互の走り | 4 本とも印を出す | 印を出さない: 要件 6.3 の区分の差が採らなかった直しで出せない |
| 完了の判定 | FINAL を `short`・release 2 本・⑷a だけ・⑴〜⑶ は直す前と比べる | 既存の ⑴〜⑷b の 25 分: 要件 1.1（`short`）・9.2・10（SSP と同時の ⑴ は条件にしない）と合わない |
| 新しい印の target | `wintf::cost`・`areka_seriko::cost`（行頭 `[cost]`） | 1 つの共有の target 名: クレートごとの target の慣例から外れる |

### 9.5 残る調べ（実装の着手時）

- CPU 内蔵の GPU で D3D のテクスチャと WUC の描画面が `Working Set` に入るか（直す前の最初の走りで GPU のカウンタと並べて決める）。
- 表示の適用（`apply_show`）が tick のスケジュールの中で回るか外か（区分の差し引きの向き）。
- SSP の面とゴーストを読む口（MCP の `get_property` か SSTP の `GetProperty`）と、ぱすたが話して面が替わることへの対し方。

### 9.6 設計討議の決め（2026-12-05・推奨案で一括承認）

| 議題 | 決め | 根拠 |
|---|---|---|
| SSP を誰がどう起こすか（A2・A12） | ループ（AI）が起こす。SSP が居なければ起こし、emo2 が居なければ `\![call,ghost,emo2]` で呼ぶ。SSP とほかのゴーストは閉じない。面 1002 の対の走りでは AI が SSP のゴーストをぱすたへ替え、測り終えたら emo2 へ戻す | AI にできる操作は AI が行う。夜通しの自律のループが SSP の不在で止まらない。開発者が待つ形は退けた（ループが朝まで止まる） |
| 差が見えないとき・止まりそうなとき（A13） | 短い交互で `NO_DIFF` かつ `noise` ≥ 1.0 ポイントなら `long`（25 分）の交互で 1 度だけ測り直す。止まりの規則（3 周続けて効果なし・30 周）に当たったら完了にせず、内訳と残りの差を数で報告して止まる（段③の昇格は開発者の手） | `draw-load-parity` では A どうしが 6.3〜27.5% に散り、短い交互では差が見えず 3 周とも不採用で止まった。いつも長い走り（1 周約 2 時間）と止まりの規則の撤去は退けた |
| 残りの前提（A1・A3〜A11） | 下書きのまま確定 | どれも測った後に数を見て直せる閾値 |
