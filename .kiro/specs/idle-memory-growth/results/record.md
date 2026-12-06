# 記録: idle-memory-growth

数は `results/<run>/` のファイルから写した。写した元のファイル名を表に書く。手で数えた数は「手で数えた」と書く。

## 走りの一覧

| 走り | 水準 | 状態 | 判定に使うか |
|---|---|---|---|
| `memlong-1-recount` | long（25 分・`idle-cpu-load` の走りの生の採取を数え直したもの） | 数え直し済み | 使わない（道具の確かめと要件の数の突き合わせ） |
| `hour-before-1-FAILED` | hour（60 分） | 始まってすぐ終わった（areka の終了コード 1・2026-12-06T09:15:13.483Z。run-meta は `shiori_helper_present = False`＝32bit の SHIORI ヘルパ `areka-shiori-host.x86.exe` が無かった）。採取は `target\perf\idle-memory-growth\hour-before-1-FAILED\` の `FAILED.txt`・`run-meta.txt` に残し、`results/` へは写さない | 使わない |
| `hour-before-1` | hour（60 分） | 判定済み（`rising`） | 使う（直しの前の 1 本） |
| `heap-1` | hour（60 分・ヒープの記録つきの調べの走り。昇格した端末で `tools/perf/heap-trace.ps1` を開発者が回した） | ヒープの記録を読んだ（記録の窓は 2026-12-06T10:50:58.781Z〜11:11:45.421Z。走りが 60 分の自動終了に届く前に読んだ） | 使わない（記録が確保の振る舞いを変えうる） |
| `memdiag-1` | probe（36 分・`[mem]` 行を点けた調べの走り。`wintf/mem-names` の機能で組み直した実行体・`RUST_LOG` に `wintf::mem=debug`） | `[mem]` 行を数えた（35 本・`areka_exit_code` 0） | 使わない（実行体と記録の量が違う） |

## 条件の表

出どころは各走りの `run-meta.txt`。

| 項目 | memlong-1-recount | hour-before-1 |
|---|---|---|
| 水準 `profile` | long | hour |
| 走りの長さ（`env_smoke_exit_ms`） | 1,500,000 ms（定常状態 `steady_sec` 1424 秒） | 3,600,000 ms（定常状態 `steady_sec` 3524 秒・`elapsed_sec` 3602.7・`areka_exit_code` 0） |
| ビルド `build` | release（`git_head` 4cee9c2a6faa4042ccf23b1c0eb6955cc3c8b74a） | release（`git_head` 57ed305193229327d8b86d9efa53b36b057fa73f・`git_dirty_files` 0） |
| 実行体 | `idle-cpu-load` の `iter-7` の `bin-B\areka.exe`（15,071,744 バイト） | 本作業場の `target\release\areka.exe`（15,071,744 バイト・`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で組んだ。組み方は run-meta に欄が無い） |
| `exe_sha256` | BDBC56ED991A0631DEACC2D6E79E88867DE79A5617FFB7B1CCF485DDB6280DC4 | 2D6C9C448D22D65D8D97F7D86D9ACCBF4BE6DF395B9F8E31F4E1BF261E18DE47 |
| 32bit の SHIORI ヘルパ `shiori_helper_present` | True | True（`target\release\areka-shiori-host.x86.exe`） |
| 検体 | emo2（`sample_sha256` 54ba08c5aa3a9e59c5bbc5cd68cefd9d42ceb834d6d0c989af2b7d8ff5bc6c99・`sample_commit` acefad7ba85ebb58e6041067107862e5778f2980） | emo2（`sample_sha256` 54ba08c5aa3a9e59c5bbc5cd68cefd9d42ceb834d6d0c989af2b7d8ff5bc6c99・`sample_commit` a03fe3d25abc05d5f1ecb71bac914eddcbff26c7） |
| 同時に動かすもの | SSP 2.9.42.3000 の えも？？（`companion_ssp_ghost`・面 1000 のまま） | SSP なし（`companions = none`） |
| 走りの前の確かめ `precheck` | ok | ok |
| `RUST_LOG` | `info,areka_emo_present=debug` | `info,areka_emo_present=debug` |
| カーソル退避 `cursor_park` | 8,8 | 8,8 |
| 静かな机の確認 `quiet_confirmed` | False（`quiet_mode = auto`） | False（`quiet_mode = not_required`・机なしでほかの作業と並走） |
| 機械全体の CPU の平均 `machine_cpu_mean_pct` | 6.69 | 65.00 |
| 開始時刻 `started_utc` | 2026-12-06T02:58:14Z | 2026-12-06T09:17:49.527Z |
| 採取の置き場 | `target\perf\idle-memory-growth\memlong-1-recount\`（元は別の作業場の `target\perf-loop\idle-cpu-load\iter-7\memlong-1\`・同一のバイトであることを `cmp` で確かめた） | `target\perf\idle-memory-growth\hour-before-1\`（`breakdown.txt`・`judge.txt`・`run-meta.txt`・`procs.csv` を `results/hour-before-1/` へ写し、同一のバイトであることを `cmp` で確かめた。`run.log` は `target\` に置いたまま） |
| 内訳の道具 | `tools/perf/idle-breakdown.py run`（`mem` の行あり） | `tools/perf/idle-breakdown.py run`（`mem` の行あり）・`tools/perf/judge-perf.py --mode baseline`（`judge.txt`） |

比べるときの違い:

- 走りの長さ: 25 分（定常状態 1424 秒）と 60 分（定常状態 3524 秒）。判定に要る長さと差の上限も水準で違う（`required_sec` 1200 と 3300・`diff_max_mb` 0.120 と 0.300。各 `breakdown.txt` の `mem verdict`）。
- 同時に動かすもの: `memlong-1-recount` は SSP の emo2 が同時に動いていた。`hour-before-1` は SSP なし。
- 静かな机: どちらも `quiet_confirmed = False`。`memlong-1-recount` は `quiet_mode = auto`、`hour-before-1` は `quiet_mode = not_required` で、ほかの作業と並走した。機械全体の CPU の平均は 6.69 と 65.00（各 `run-meta.txt`）。
- ビルド: `git_head` と `exe_sha256` が違う（大きさは同じ 15,071,744 バイト）。検体は `sample_sha256` が同じで、`sample_commit` が違う。
- 同じもの: release・emo2・`RUST_LOG`・`cursor_park`・`precheck = ok`・32bit の SHIORI ヘルパあり。

## 25 分の数え直しと比べの表

| 量 | ⑴ 要件の数（`idle-cpu-load` の 25 分の結果から。窓は分の範囲で取った） | ⑵ 新しい読みの 25 分（`memlong-1-recount/breakdown.txt`） | ⑶ 1 時間（`hour-before-1/breakdown.txt`） |
|---|---|---|---|
| 毎分の底の private | 1 分目 246.9 MB → 24 分目 248.2 MB（5 分目 247.05 → 24 分目 248.16 MB） | 1 分目 246.871 → 24 分目 248.160 MB（24 個。`mem floors` の行に全部） | 1 分目 246.410 → 59 分目 251.551 MB（59 個。`hour-before-1/breakdown.txt` の `mem floors` の行に全部） |
| 前半の傾き（private） | 0.109 MB/分（前半 10 分） | 0.1319 MB/分（定常状態を時間で 2 つに分けた前半・`mem halves`） | 0.0902 MB/分（`mem halves`） |
| 後半の傾き（private） | 0.064 MB/分（後半 10 分） | 0.0511 MB/分（同・後半。判定の後半の窓 3〜4 の傾きも同じ 0.0511） | 0.0526 MB/分（`mem halves`。判定の後半の窓 3〜4 の傾きも同じ 0.0526） |
| 前半の傾き（WorkingSet） | 0.181 MB/分 | 0.1948 MB/分 | 0.1411 MB/分（`mem halves`） |
| 後半の傾き（WorkingSet） | 0.080 MB/分 | 0.0735 MB/分 | −5.3816 MB/分（`mem halves`。WorkingSet の刈り込みのため、この走りでは読めない。下の注） |
| トークの回数 | 5〜24 分目で 52 回（全体 65 回） | 定常状態で 63 回・後半の窓で 32 回（`mem talks`） | 定常状態で 157 回・後半の窓で 79 回（`mem talks`） |
| トーク 1 回あたりの増え | 約 22 KB（5〜24 分目の底の上がり約 1.1 MB を 52 回で割った値） | 19.6 KB（後半の窓の傾き × 窓の長さ ÷ 後半の窓のトーク数・`mem talks`） | 20.5 KB（同じ定義・`mem talks`） |
| WorkingSet − private | 約 32 MB で一定 | 31.217 → 32.156 MB（`mem ws_minus_private`） | 31.278 → −163.578 MB（`mem ws_minus_private`。終わりは WorkingSet の刈り込みのため読めない。下の注） |
| 同時の SSP の private（後半） | 0.18 MB/分 | 0.2273 MB/分（参考・`mem companion`） | `mem companion` の行なし（SSP なし） |
| 判定 `mem verdict` | （判定の行は無かった） | `rising` | `rising` |

窓の取り方の違い:

- ⑴ は、1 分ごとの底を分の番号で切った範囲（前半 10 分・後半 10 分・トークは 5〜24 分目）で数えた。起動直後の落ち着きを除く位置が、道具の決まりと同じとは限らない。
- ⑵⑶ は、道具の定常状態の除き方（起動直後の落ち着きを除く既存の決まり）を通した後の定常状態を、時間で半分に分けた前半と後半、または 4 つの窓のうち 3〜4 番目（後半の窓）で読む。トークの数え方も同じ後半の窓の範囲に限る。
- ⑵ と ⑶ は同じ定義で、並べてよい（条件の違いは条件の表に書いた）。⑴ との差は定義の差であり、同じ値にはならない。傾きは窓の位置で変わる（前半の傾きの方が後半より大きい）ことは、⑴ と ⑵ のどちらでも同じ向きに出ている。

## 判定

### 25 分の数え直し（`memlong-1-recount`）

`mem verdict=rising`（`memlong-1-recount/breakdown.txt`。`latter_slope_mb_per_min=0.0511` が上限 `slope_max_mb_per_min=0.010` を超え、末尾の窓と中間の窓の平均の差 `diff_mb=0.619` が上限 `diff_max_mb=0.120` を超える。定常状態 1424 秒は要る長さ 1200 秒に届いている）。

要件 4.2 の見込み（25 分の走りの後半は「増え続ける」側に入る）と合っている。判定は `rising` なので、見込みとの違いはない。

この 25 分では、頭打ちか遅い増えかは分けられない。分けるのは 1 時間の走りである（`hour-before-1`）。

WorkingSet の刈り込み（`hour-before-1`）: `hour-before-1/procs.csv` の areka の行で、WorkingSet が 2026-12-06T10:09:47Z に 284.3 → 197.5 MB、2026-12-06T10:16:02Z に 184.7 → 89.2 MB と落ち、最後の行（10:17:47Z）は約 88 MB で終わる。同じ間 private は約 251〜253 MB のままで、最後の行は約 251.8 MB である（MB は `procs.csv` のバイトを 1,048,576 で割って手で数えた）。private が減らずに WorkingSet だけが落ちているので、OS が areka の頁を WorkingSet から外したと読める。ほかの作業と並走していたことによるメモリの圧迫が考えられるが、原因は確かめていない。判定は private の毎分の底で読むので、この落ちは判定に入らない。一方、この走りの WorkingSet の後半の傾き（−5.3816 MB/分）と WS − private の終わり（−163.578 MB）は、この落ちを含むので、増えが private ヒープにあるかの読みには使えない。始めの WS − private（31.278 MB）は 25 分の走り（31.217 MB）と同じ水準である。

### 1 時間の走り（`hour-before-1`）

`mem verdict=rising`（`hour-before-1/breakdown.txt`。`latter_slope_mb_per_min=0.0526` が上限 `slope_max_mb_per_min=0.010` を超え、末尾の窓と中間の窓の平均の差 `diff_mb=1.725`（`tail_mean_mb=251.037`・`middle_mean_mb=249.312`）が上限 `diff_max_mb=0.300` を超える。定常状態 3524 秒は要る長さ 3300 秒に届いている。`reason=-`）。

判定に使う走りは `hour-before-1`（直しの前の 1 本）である。判定は `rising` なので、`inconclusive` の走り直しは要らず、`settled` の閉じ方にも当たらない。

25 分の走りとの比べ（どちらも各 `breakdown.txt` の `mem` の行）: 後半の傾きは 0.0511 と 0.0526 MB/分、トーク 1 回あたりの増えは 19.6 と 20.5 KB で、ほぼ同じである。60 分の走りの後半でも、25 分の走りの後半と同じ速さで増えており、60 分の中で頭打ちに向かう様子は出ていない。毎分の底は 59 分目まで上がり続ける（1 分目 246.410 → 59 分目 251.551 MB）。

次に進む枝: `rising` なので、タスク 4（原因の調べ）へ進む。

## 原因・直しと確かめ・閉じ方

直しの前の 1 時間の走りは `rising` で、原因の調べ（タスク 4）から書く。

### ヒープの記録（`heap-1`・タスク 4.1）

要約は `results/heap-1/heap-top.txt`（上位 20 経路・トークあたりの残り・数え方）。ETL（3.3 GB）と全経路の出力 `heap-stacks.txt` は `target\perf\idle-memory-growth\heap-1\` に置いたまま、`results/` へは写さない。

条件:

| 項目 | 値（出どころ） |
|---|---|
| 実行体 | `hour-before-1` と同じ（`exe_sha256` 2D6C9C448D22D65D8D97F7D86D9ACCBF4BE6DF395B9F8E31F4E1BF261E18DE47・`heap-1/run-meta.txt`） |
| 走り | `-Profile hour -Build release`・SSP なし・`git_head` 095270e47fb463dc654f0e60cdffa29729826e0a・areka の pid 40128・起動 2026-12-06T10:39:56.95Z（`run.log` の最初の行） |
| カーソル退避 `cursor_park` | 退避できなかった（`not parked: SetCursorPos returned True, cursor at 5,8`・`heap-1/run-meta.txt`）。`hour-before-1` は 8,8。CPU の水準が変わりうる違いだが、この走りは CPU を使わない |
| 記録の窓 | 10:50:58.781Z〜11:11:45.421Z（20 分 46.6 秒。`xperf -a tracestats`。失われたバッファと事象は 0）。起動から 11 分＝定常の始まり（起動 + 60 秒）から 10 分で始めた |
| 窓の中のトーク | `steady_talk` 55 回（talk_id 30〜84）・`steady_talk_done` 55 回（`heap-1/run.log` を時刻で絞って数えた）。記録の終わりは talk_id=84 の終わり（11:11:37.035Z）の 8 秒後で、talk_id=85（11:11:46.737Z）の前（話している途中のトークは無い）。`procs.csv` の private は 11:11:30.064Z と 11:11:45.045Z でどちらも 250.50 MB で、終わりに段はかかっていない。道具の止め方（20 分の後の最初の `steady_talk_done` の 30 秒後）はトークの間隔より長く、段が戻った後に止まる保証は無い（README §20） |
| 記号 | 解けた。1,343 経路のうち 1,284 経路に `areka.exe!` のフレームがある（`_NT_SYMBOL_PATH` は `target\release`、記号の控えは `target\perf\idle-memory-growth\symcache`） |

設計との違い（design.md「HeapTraceProcedure」）:

- 道具の script を 1 本作った（`tools/perf/heap-trace.ps1`）。設計は「新しい道具の script は作らない」だった。進行役が、開発者の手を昇格した端末での 1 コマンドに減らすために作らせた。昇格していなければ何も始めず 5 で終わり、途中の失敗や Ctrl+C でも xperf の記録を必ず止め、自己試験が 18 件ある（`-SelfTest`）。
- xperf の引数が設計の手順 2・3 と違う。カーネルの記録とヒープの記録を別のセッションで同時に始め（`-on PROC_THREAD+LOADER … -f <heap-1>\kernel.etl -start AreKaHeap -heap -Pids <pid> -stackwalk HeapAlloc+HeapRealloc … -f <heap-1>\heap.raw.etl`）、カーネルの記録にも `-f` を付けた（省くとドライブの直下の `\kernel.etl` に書かれ、置き場を作業場の `target\` の下に限る決まりに反する）。止めは `-stop AreKaHeap -heap -stop -d <heap-1>\heap.etl` で 2 本を 1 本にまとめた（記号を解くのにカーネルの記録の読み込みの事象が要る）。引数は README §20 に書いた。
- `heap-1` は §19 と同じ `-Profile hour`（60 分）で取り、記録を止めた後も約 29 分走り続けた。その後、道具は `-Profile probe`（36 分で自動で終わる判定に使わない水準。`tools/perf/invoke-perf-run.ps1` に足した）を使うように改め、全部で約 37 分になった。記録の窓（定常の始まりから 10 分後に始めて 20 分）は変えていない。終わりの `HEAP-TRACE RESULT` の行は `heap-trace.txt` の末尾にも足す（README §20）。

数え方: `xperf -a heap -stacks so` の「残り」（窓の中で確保され、窓の終わりにまだ生きている量）を経路ごとに読み、55 回で割ってトークあたりにした。窓の前に確保された物は見えないので、窓の中で作り直された長生きの物は丸ごと残りに数えられる。トークあたりの値は、その経路が 1 トークで残す量の上限の目安である。

全体: 残り 2,896.4 KB（4,813 個）＝ 1 トークあたり 52.7 KB。同じ長さの窓で `hour-before-1` の後半の傾き（0.0526 MB/分）が増やす量は約 1,119 KB ＝ 1 トークあたり 20.3 KB で、残りの方が大きい（上の数え方のため。残りの全部が溜まりではない）。

当てた先（`heap-top.txt` の「attributed to」ごとのまとめ）:

| 集まり・経路 | 残り | トークあたり | 当てられたか |
|---|---|---|---|
| bevy の除去の記録（`bevy_ecs::lifecycle::RemovedComponentMessages::write`・6 経路） | 469.0 KB（17 個） | 8.53 KB | 当てられた（集まりと書き手）。窓の中の確保は 0 回で、再確保だけが 32 回ある＝定常の間も除去の記録の Vec の容量が伸び続けている。捨てる口が無い（`World::clear_trackers` を本番で呼ばない・`research.md`）ことと合う。書き手は `areka_emo_text` の `ViewboxExecutor::render_styled` からの `World::despawn`（トークごとの文字の行の節の作り直し）・`areka_runtime::frame::frame_system`・コマンドの `BundleRemover::remove`。どの部品（ComponentId）の記録かは経路に出ない（実行時の値のため） |
| Intel の GPU のドライバ（`igd10umt64xe.dll`。`areka.exe` のフレームが無い 19 経路 900.8 KB と、areka のメッセージの回しから win32k の呼び戻しで入る 31 経路 536.2 KB） | 1,437.0 KB | 26.1 KB | areka の外（ドライバ・DirectComposition）。この 1 本の記録では上限があるか（頭打ちになるキャッシュか）は分からない |
| Direct2D・DirectWrite（`ID2D1RenderTarget::EndDraw` 290.7 KB・`ID2D1DeviceContext::CreateBitmap` 147.7 KB・`IDWriteTextLayout::Draw` 54.2 KB。どれも `areka_emo_text` の文字の行の描画の下） | 492.6 KB | 8.96 KB | 型は D2D・DWrite の中で止まる。段のあるトーク 32 の窓（下）では、段の標本の時点で `CreateBitmap` 234.7 KB・`render_surface` 190.7 KB・`IDWriteTextLayout::Draw` 70.8 KB が今の文字の絵として生きており、次のトークで作り直される物と読める |
| wintf の面の描画（`wintf::ecs::graphics::systems::render::render_surface`・87 経路） | 190.3 KB | 3.46 KB | 中はドライバの確保。上限があるかは分からない |
| ログの履歴（`areka_session::log_history::body_text`・6 経路） | 26.2 KB（56 個） | 0.48 KB | 上限のある集まり。1 トークに 1 件、種類ごとに 1,000 件まで（`PER_KIND_CAP`）・本文は 4,096 字まで（`BODY_CAP_CHARS`）（`crates/areka-session/src/log_history.rs`） |

トークと private の段（`-range` で読んだ。数は記録の始め 10:50:58.781034Z からのマイクロ秒で区切り、残り＝範囲の中で確保され範囲の終わりにまだ生きている塊（範囲の後の解放は見ない）、Extents＝範囲の中で作られ終わりにまだあるヒープの広がり（`Out Ext KB`）。元は `target\perf\idle-memory-growth\heap-1\` の `step-<トーク>-<時点>-totals.txt`・`step-talk32-atstep-stacks.txt`・`step-talk49-later-stacks.txt`・`talk56-*.txt`。private は `heap-1/procs.csv` の 15 秒ごとの標本）:

| トーク | 話している間 | private の動き | 範囲の始め → 終わり | 残り | Extents |
|---|---|---|---|---|---|
| 32（戻る段） | 10:51:46.726Z〜10:51:53.921Z | 247.08 MB（10:51:48.219Z）→ 248.60（10:52:00.318Z・+1.52 MB）→ 248.66（10:52:16.132Z）→ 247.18（10:52:30.367Z・−1.48 MB）。間にトーク 33・34 | 10:51:46.000Z → 話し終わり 10:51:54.000Z | 637.5 KB（1,638 個） | 68.0 KB |
| | | | 同 → 段の標本 10:52:00.318Z | 637.5 KB（1,638 個） | 68.0 KB |
| | | | 同 → 段の戻った標本 10:52:30.367Z | 736.2 KB（1,725 個） | 172.0 KB |
| 44（戻る段） | 10:56:04.726Z〜10:56:11.424Z | 247.21 MB（10:55:59.833Z）→ 248.92（10:56:14.828Z・+1.71 MB）→ 248.97（10:56:33.061Z）→ 247.35（10:56:44.867Z・−1.62 MB）。間にトーク 45 | 10:56:04.000Z → 話し終わり 10:56:12.000Z | 587.0 KB（1,486 個） | 0.0 KB |
| | | | 同 → 段の標本 10:56:14.828Z | 587.0 KB（1,486 個） | 0.0 KB |
| | | | 同 → 段の戻った標本 10:56:44.867Z | 376.1 KB（1,142 個） | 0.0 KB |
| 49（残る段） | 10:58:19.735Z〜10:58:25.526Z | 247.56 MB（10:58:16.140Z）→ 249.89（10:58:29.959Z・+2.33 MB）。その後 11:02:44.784Z まで 249.88〜250.21 で戻らない | 10:58:19.000Z → 話し終わり 10:58:26.000Z | 1,892.1 KB（2,101 個） | 1,464.0 KB |
| | | | 同 → 段の標本 10:58:29.959Z | 1,899.0 KB（2,105 個） | 1,464.0 KB |
| | | | 同 → 1 分後 10:59:30.000Z | 2,176.2 KB（2,191 個） | 1,732.0 KB |
| 56（段の無いトーク・比べ） | 11:00:59.734Z〜11:01:03.528Z | 250.13 MB（11:00:54.699Z）・250.18（11:01:00.079Z）・250.13（11:01:15.183Z）で段は無い | 11:00:59.000Z → 11:01:04.000Z | 196.7 KB（557 個） | 0.0 KB |
| | | | 同 → 11:01:20.000Z | 214.4 KB（564 個） | 0.0 KB |

窓の中で段（±1.5 MB 前後）が見えた標本は 10:52:00・10:53:14・10:54:15・10:56:14・10:57:44・10:58:29・11:02:59 で、10:58:29 のもの（トーク 49）だけが戻らなかった（11:02:59 のトーク 61 の段は戻った後に 0.26 MB 残った）。

トーク直後の約 1.5 MB の段（戻る段）: 段のあるトーク 32 と 44 で読んだ。トークの始めから確保されて段の標本の時点で生きているヒープの塊は 637.5 KB と 587.0 KB で、段（1.52 MB と 1.71 MB）に足りない（多くて約 41 % と約 34 %）。中身はトーク 32 で `CreateBitmap` 234.7 KB・`render_surface` 190.7 KB・`IDWriteTextLayout::Draw` 70.8 KB ほかの文字の行の絵。ヒープの広がりの増えは 68 KB と 0 KB。private が 1.48 MB と 1.62 MB 戻ったとき、同じ塊は一緒には減っていない（+98.7 KB と −210.9 KB）。よって、段のうち来ては戻る部分は、これらの標本の時点で生きているヒープの塊ではない。除けていないもの: 標本の間だけ生きる塊（2 つの時点の間で確保されて解放されたもの）、解放の後もヒープが持ち続ける確保済みの領域、VirtualAlloc（今の記録はカーネルの旗 `VIRT_ALLOC` を付けておらず取っていない）。段の正体はこの記録では分からない。段は直さない（要件 6.8）。

残る段（トーク 49）: 窓の全体の private の増え（246.93 MB（10:50:59.994Z）→ 250.50 MB（11:11:45.045Z）＝ +3.57 MB）の約 3 分の 2 がこの 1 つの段で、ヒープの上にある。ヒープの広がりが 1,464 KB 増え、段の標本の時点で生きている塊は 1,899.0 KB。1 分後（10:59:30.000Z）の 2,176.2 KB の内訳は、`areka.exe` のフレームの無い Intel のドライバ 701.0 KB・areka のメッセージの回しから入るドライバ（DirectComposition・d3d11）520.1 KB・D2D の `EndDraw` 271.3 KB・bevy の `RemovedComponentMessages::write` 264.0 KB（2 個。窓の全体の 3 位の 256 KB の再確保 1 回はここで起きた）・`render_surface` 152.3 KB・`CreateBitmap` 120.4 KB。窓の全体の 1〜3 位（408.4・399.4・256.0 KB）はほとんどこの範囲のもの（404.3・399.4・256.0 KB）で、上のトークあたりの値は、一度に来た物を 55 回に均した数である。

結論（タスク 4.1）: 集まりと書き手は見つかった。定常の間も容量が伸び続ける（再確保だけの）bevy の除去の記録（`RemovedComponentMessages`）で、書き手は `areka_emo_text` の `ViewboxExecutor::render_styled` からの `World::despawn`・`areka_runtime::frame::frame_system`・コマンドの `BundleRemover::remove`。ただし経路は bevy の内部の `RemovedComponentMessages::write` で止まり、どの部品の種類（ComponentId）の記録が伸びているかも、記録の長さ（件数）も指せない。これは設計の HeapTraceProcedure の「当てられないとき」（経路が bevy の内部で止まり、どの部品の記録かを指せない）の枝にあたる。次はタスク 4.2（MemDiag・既定 OFF の `[mem]` 行）へ進む。Intel の GPU のドライバの確保は areka の外で、上限があるかはこの記録では決められない。

### 除去の記録の数え上げ（`memdiag-1`・タスク 4.3）

元のファイル: `results/memdiag-1/mem-lines.txt`（`run.log` の `[mem]` 行 35 本をそのまま抜いた）・`results/memdiag-1/mem-growth.txt`（下の表と数を手で書いた script で計算した結果・ASCII）・`results/memdiag-1/run-meta.txt`（`target\perf\idle-memory-growth\memdiag-1\run-meta.txt` と同一のバイトであることを `cmp` で確かめた）。`run.log`・`cpu.csv`・`procs.csv` は `target\perf\idle-memory-growth\memdiag-1\` に置いたまま、`results/` へは写さない。

条件（`memdiag-1/run-meta.txt`）と `hour-before-1` との違い:

| 項目 | memdiag-1 | hour-before-1 との違い |
|---|---|---|
| 水準 `profile` | probe（`env_smoke_exit_ms` 2,160,000・`elapsed_sec` 2161.7・`areka_exit_code` 0） | 違う。タスクの文は「3.1 と同じ条件」（60 分）だが、この走りは判定に使わないので、開発者の時間を省くために 36 分の `probe` で取った |
| ビルド | release・`git_head` 951eb5d43382ff010c0cf5a99546b621eaf7fe17・`git_dirty_files` 0。`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build -p areka --release --features wintf/mem-names` で組んだ（組み方は run-meta に欄が無い） | 違う。`mem-names`（`bevy_ecs/debug`）で実行体が変わる（`exe_size_bytes` 15,294,976 と 15,071,744・`exe_sha256` BF15C772E8511C6361FF70BD2E104ADCBD61B307B7E993A79E01EFD02216442C と 2D6C9C44…） |
| `RUST_LOG` | `info,areka_emo_present=debug,wintf::mem=debug` | `wintf::mem=debug` を足した |
| 機械全体の CPU の平均 `machine_cpu_mean_pct` | 47.31 | 65.00。どちらも机なしでほかの作業と並走 |
| 開始時刻 `started_utc` | 2026-12-06T12:43:05.165Z（areka の最初の記録の行は 12:43:14.104811Z） | — |
| 同じもの | 検体 emo2（`sample_sha256` 54ba08c5…・`sample_commit` a03fe3d2…）・`ghost_root`・`balloon_root`・SSP なし（`companions = none`）・`precheck = ok`・`cursor_park` 8,8・32bit の SHIORI ヘルパあり・`compose_mode` U8・`quiet_mode = not_required` | — |

読み方: `[mem]` 行の `t_ms` は窓の長さ（約 60 秒）で、走りの経過ではない。経過は記録の行の時刻から areka の最初の記録の行の時刻を引いて出した。トーク数は `event="steady_talk"` の行をその `[mem]` 行の時刻まで数えた（走りの全体で 93 回）。`removed_total` は `Messages::len()`（2 つのバッファの長さの和）の全部の種類の和で、`World::clear_trackers` を本番で呼ばない（タスク 4.2 の記録）ので、起動からの累計の件数である。

始めと終わり（`memdiag-1/mem-growth.txt`）:

| 量 | 1 本目（経過 1.01 分・トーク 2） | 35 本目（経過 35.07 分・トーク 90） | 伸び（34.06 分・88 トーク） | 分あたり | トークあたり |
|---|---|---|---|---|---|
| `removed_total`（20 種類の和） | 1,221 | 24,050 | 22,829 | 670.3 | 259.4 |
| `removed_max`（`areka_runtime::frame::work_area_sync::MonitorWatch`・`removed_max_id` 126） | 961 | 13,851 | 12,890 | 378.4 | 146.5 |
| ほかの 19 種類（`removed_total − removed_max`） | 260 | 10,199 | 9,939 | 291.8 | 112.9 |
| `removed_kinds` | 20 | 20 | 0 | — | — |
| `entities` | 128 | 256（3 本目から 256 のまま） | — | — | — |
| `archetypes` | 142 | 142 | 0 | — | — |

35 本すべてで最も長い記録は `MonitorWatch` だった（`mem-lines.txt`）。伸びた記録の部品の名前で行から読めるのは `MonitorWatch` だけで、ほかの 19 種類は和しか分からない（行は最も長い 1 種類だけを名指す）。

トークか時間か（`memdiag-1/mem-growth.txt` の末尾 3 行。窓ごとの増えをその窓のトーク数に直線で当てた）:

- `MonitorWatch`: 窓あたり 295.9 件 ＋ トークあたり 32.1 件（相関 0.541）。トークが 2 回の窓 14 本の平均 360 件、3 回の窓 20 本の平均 392 件。増えのほとんどは時間（毎フレーム）で決まり、トークで少し増える。
- ほかの 19 種類: 窓あたり 62.7 件 ＋ トークあたり 88.7 件（相関 0.466）。2 回の窓の平均 240 件、3 回の窓の平均 329 件。増えのほとんどはトークで決まる。
- 窓のトーク数は 2 か 3 だけなので、この当てはめの分け方は粗い。どちらの種類も 35 本の間に増えが鈍る様子は無い（窓ごとの増えは `MonitorWatch` 328〜446 件、全体 494〜962 件）。

`MonitorWatch` を毎回記録に積む書き手（ソースを読んで当てた。直していない）:

- `crates/areka-runtime/src/frame.rs:187` の `frame_system`（`Update` の系・巡ごとに 1 回）が `work_area_sync::sync_monitor_snapshot(world)` を呼ぶ。
- `crates/areka-runtime/src/frame/work_area_sync.rs:73` の `world.resource_scope(|world, mut watch: Mut<MonitorWatch>| …)` が、モニターの変化の有無に関係なく毎回 `MonitorWatch` の資源を取り出して戻す。
- bevy_ecs 0.19.1 では資源は実体の上の部品で、`World::try_resource_scope`（`src/world/mod.rs:2882`）が `entity_mut.take::<R>()` で取り出す。`take`（`src/world/entity_access/world_mut.rs:1246`）は `BundleRemover::remove` を通り、`src/bundle/remove.rs:208` の `world.removed_components.write(component_id, entity)` で除去の記録を 1 件積む。戻すのは挿し直しで、記録は消えない。
- よって `frame_system` が 1 回回るごとに `MonitorWatch` の記録が 1 件増える。この走りでは分あたり 378.4 件（`mem-growth.txt`）。ほかの 19 種類の書き手は行から名指せない（タスク 4.1 の経路の書き手 `ViewboxExecutor::render_styled` からの `World::despawn`・コマンドの `BundleRemover::remove` はトークごとの増えと合うが、種類ごとには当てていない）。

大きさ（計算。測っていない）: 記録 1 件は `Messages<RemovedComponentEntity>` の `Vec<MessageInstance<RemovedComponentEntity>>` の 1 要素で、`MessageInstance` は `MessageId { id: usize, caller: MaybeLocation, _marker }` と `RemovedComponentEntity(Entity)`（bevy_ecs 0.19.1 の `src/message/mod.rs:104`・`src/lifecycle.rs:402`）。この組みでは bevy_ecs の `track_location` 機能が点いていない（`cargo tree -e features` で確かめた）ので `MaybeLocation` は大きさ 0、`Entity` は 8 バイトで、1 件 16 バイトになる。書き込みは `messages_b` へ積むだけ（`src/message/messages.rs:142`）で、`update` を呼ばない限り捨てられない。

| 量 | 件数から計算した大きさ（16 バイト × 件数） | 比べる相手（測った値） |
|---|---|---|
| 終わりの全体 | 24,050 件 → 375.8 KB | — |
| 伸び（34.06 分） | 22,829 件 → 356.7 KB ＝ 10.47 KB/分 ＝ 4.05 KB/トーク | `hour-before-1` の後半の private の傾き 0.0526 MB/分（＝約 53.9 KB/分）・トークあたり 20.5 KB（`hour-before-1/breakdown.txt`）。長さで数えた記録の伸びは、その約 19〜20 % |
| `MonitorWatch` の伸び | 12,890 件 → 201.4 KB ＝ 5.91 KB/分 ＝ 2.29 KB/トーク | — |
| ほかの 19 種類の伸び | 9,939 件 → 155.3 KB ＝ 4.56 KB/分 ＝ 1.77 KB/トーク | — |
| `MonitorWatch` の Vec の容量（終わり） | 13,851 件を収める 2 の冪の容量 16,384 件 → 256 KB（Rust の `Vec` は容量を倍に伸ばす。計算） | `heap-1` の `RemovedComponentMessages::write` の 3 位の 256 KB の再確保 1 回（`heap-1/heap-top.txt`）。`memdiag-1` では `MonitorWatch` が 8,192 件を超えて 16,384 件の容量へ伸びるのは経過 19.05〜20.05 分の間で、`heap-1` の再確保はトーク 49（起動から約 18.4 分）だった。走りが別なので同じ Vec だとは確かめていない（推定） |
| 20.8 分ぶんの伸び | 10.47 KB/分 × 20.8 分 ＝ 約 218 KB（長さで数えた量） | `heap-1` の記録の窓で `RemovedComponentMessages::write` の残り 469.0 KB（再確保 32 回・`heap-1/heap-top.txt`）。残りは再確保した Vec の容量の全部（使っていない後ろ半分を含む）を数えるので、長さの伸びより大きく出る |

測った値と計算した値の分け: `[mem]` 行の件数（`removed_total`・`removed_max`・`removed_kinds`・`entities`・`archetypes`）・トーク数・経過は `run.log` から読んだ観測の値である。バイトの大きさ（1 件 16 バイト・容量 16,384 件・KB の値）と、窓ごとの増えのトークと時間への分け方は、bevy_ecs 0.19.1 のソースと上の当てはめから計算した値で、プロセスの中で測っていない。容量はほかの 19 種類については分からない（長さの和しか無いので、容量は長さの 1〜2 倍の間）。

結論（タスク 4.3）: 除去の記録の和（`removed_total`）と `MonitorWatch` の件数は 35 本の間に一度も減らなかった。捨てる口（`World::clear_trackers`）を本番で呼ばないので、20 種類とも起動からの累計を持ち続けると読める（種類ごとの件数は `MonitorWatch` のほかは行に出ない）。最も長いのは `MonitorWatch` で、`frame_system` が巡ごとに `resource_scope` で資源を取り出すたびに 1 件ずつ積まれ、時間に比例して増える（トークへの依りは小さい）。ほかの 19 種類はトークに比例して増える。長さで数えた伸びは 10.47 KB/分・4.05 KB/トークで、private の伸び（約 53.9 KB/分・20.5 KB/トーク）の約 2 割にあたり、Vec の容量の倍々の伸びを入れると段のように大きく見える（`heap-1` の 256 KB の再確保と大きさが合う）。残りの約 8 割はこの行では説明がつかない。分けと閉じるか直すかはタスク 4.4 で決める。
