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
| `hour-after-1` | hour（60 分・直しの後） | 判定済み（`rising`） | 使う（直しの後の 1 本） |
| `heap-3` | probe（36 分・直しの後のヒープの記録つきの調べの走り。`heap-trace.ps1 -Broker`・`VIRT_ALLOC` あり） | ヒープの記録を読んだ | 使わない（記録が確保の振る舞いを変えうる） |
| `hour-after-2` | hour（60 分・直しの後の足し） | 判定済み（`rising`） | 使わない（要件 5.6 の判定の走りは `hour-after-1`。揺れを見る足し） |
| `hour-after-3` | hour（60 分・確保の繰り返しを減らした後の足し） | 判定済み（`rising`） | 使わない（要件 5.6 の判定の走りは `hour-after-1`。7.5 の効き目を見る足し） |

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

### 溜まりの分けと枝の決め（タスク 4.4）

元のファイル: `results/hour-before-1/breakdown.txt`（`mem floors`・`mem verdict`・`mem talks`）・`results/heap-1/heap-top.txt`・`results/memdiag-1/mem-growth.txt` と、下に挙げたソース。各欄の値に「観測」（走りの記録から読んだ値）か「計算」（ソースの型の大きさや観測の値から計算した値。プロセスの中で測っていない）かを付ける。

基準の数（`hour-before-1`・判定に使う走り）:

- private の底: 毎分の底の最小 246.398 MB（2 分目・観測）。その 10 % ＝ 24.64 MB（計算）。これを超える上限での大きさは `/kiro-discovery` で起票する（要件 6.7）。
- 後半の窓: 毎分の底の 59 個を判定の道具と同じ切り方（`judge-perf.py` の `split_windows`・4 窓）で分けた 3〜4 窓＝ 30〜59 分目の 30 個＝ 30.0 分（計算。`idle_memory.py` の `span_min` と同じ定義）。傾き 0.05261 MB/分（`mem verdict` の 0.0526 を同じ 30 個から計算し直した値）・トーク 79 回（`mem talks` の `latter_count`・観測）。検算: 0.05261 × 30.0 × 1024 ÷ 79 ＝ 20.46 KB/トークで、`mem talks` の `per_talk_kb=20.5` と合う。
- トークの速さ: 定常 3524 秒に 157 回＝ 2.67 回/分（観測から計算）。

分けの表:

| # | 置き場 | 積む所 | 捨てる所 | 上限 | 1 件の大きさ | 上限に届くまでの時間 | 上限での大きさ | トークあたりの増え | 分け | 根拠 |
|---|---|---|---|---|---|---|---|---|---|---|
| A-1 | bevy_ecs 0.19.1 の World の中（`RemovedComponentMessages`・部品の種類ごとの `Messages<RemovedComponentEntity>` の Vec）。wintf の `EcsWorld` が持つ | 資源の取り出し・部品の取り外し・実体の despawn のたび（`bundle/remove.rs:208` の `removed_components.write`）。最も長い `MonitorWatch` は `crates/areka-runtime/src/frame.rs:187` の `frame_system` → `crates/areka-runtime/src/frame/work_area_sync.rs:73` の `resource_scope::<MonitorWatch>` が巡ごとに 1 件。ほかの 19 種類は文字の行の節の作り直し（`ViewboxExecutor::render_styled` の `World::despawn`）・コマンドの `BundleRemover::remove` ほか | 無い。`World::clear_trackers`（`Messages::update`）だけが捨てるが、wintf の製品コードはどこからも呼ばない（`crates/wintf/src/runtime/mod.rs` の doc に明記・タスク 4.2 の記録） | 無い | 16 バイト（計算。`MessageInstance` ＝ `MessageId.id` 8 ＋ `MaybeLocation` 0（`track_location` 機能なし）＋ `Entity` 8） | 届かない（上限が無い） | 無い（際限なく伸びる。Vec の容量は長さの 1〜2 倍） | 4.05 KB（計算。件数の伸び 259.4 件/トーク（観測）× 16 バイト。分あたりでは 670.3 件 ＝ 10.47 KB/分）。うち `MonitorWatch` 2.29 KB・ほかの 19 種類 1.77 KB | **上限の無い溜まり**（直しの的） | `memdiag-1/mem-growth.txt`（35 本で一度も減らない・`removed_total` 1,221 → 24,050）・`heap-1/heap-top.txt`（`RemovedComponentMessages::write` 469.0 KB・確保 0 回・再確保 32 回）・bevy_ecs 0.19.1 の `src/world/mod.rs:2882`・`src/world/entity_access/world_mut.rs:1246`・`src/message/messages.rs:142` |
| A-2 | `crates/areka-session/src/log_history.rs` の `History`（種類ごとの `VecDeque<Arc<Record>>`・5 種類） | 空でないトークのたびに Script の記録 1 件（`History::push`。`heap-1` では 55 トークで `body_text` の塊 56 個） | 種類ごとに 1,000 件に届いてから古い順に 1 件ずつ（`PER_KIND_CAP`） | 種類ごとに 1,000 件（`PER_KIND_CAP = 1000`）・本文は 4,096 字まで（`BODY_CAP_CHARS = 4096` ＋印 15 字） | 観測の平均で約 0.6 KB（本文の塊の平均 479 バイト（観測。26.2 KB ÷ 56 個）＋ `Arc<Record>` 104 バイト（計算。Arc の頭 16 ＋ `Record` 88）＋列の 1 枠 8 バイト（計算）。`label`・`name` の塊は経路に出ず数えていない）。上限は 1 件あたり本文 16,399 バイト（計算。4,096 字 × UTF-8 の 4 バイト ＋ 印 15 バイト）＋ 112 バイト | Script の列: 1,000 件 ÷ 2.67 回/分 ＝ 約 374 分 ＝ 約 6.2 時間（計算）。ほかの 4 種類は待機の走りでは積まれていない（`heap-1` の塊の数がトーク数と合う） | ⑴ 観測の平均の大きさで Script の列が満ちたとき 約 0.6 MB（計算・底の 0.24 %）。⑵ Script の列が 4,096 字の日本語（UTF-8 3 バイト）の本文で満ちたとき 約 11.8 MB（計算・底の 4.8 %）。⑶ 本文の上限だけで数えたコードが許す最大（5 種類 × 1,000 件 × (16,399 ＋ 112) バイト）約 78.7 MB（計算・底の 31.9 %）。`label`・`name` には長さの上限が無い（`draft` が切るのは本文だけ。`log_history.rs` 195〜196 行で本文を切り、201〜202 行で `label`・`name` をそのまま写す）ので、厳密にはバイトの上限は無い | 0.48 KB（観測の上限の目安。`heap-1/heap-top.txt` の `body_text` 26.2 KB ÷ 55 トーク） | 上限のある集まり | `crates/areka-session/src/log_history.rs`（178・195〜202・262・284〜297 行）・`heap-1/heap-top.txt`（16 位・まとめの `body_text` 26.2 KB／56 個） |
| A-3 | `crates/areka-emo-text/src/draw_metrics.rs` の `DWriteMetrics::cache`（計測鍵 → 字 → 送り幅とインクの 2 段の `HashMap`）。**文字の場所（スコープ × 普通のバルーン／箱）ごとに 1 つずつ**ある: `TextLayerRuntime::surfaces: HashMap<PlaceKey, ActorRender>`（`crates/areka-emo-text/src/actor.rs:241`）の `ActorRender` が `metrics: DWriteMetrics` を持ち（`actor.rs:176`）、`build_actor_render` が場所ごとに `DWriteMetrics::new_shared` を呼ぶ（`crates/areka-emo-text/src/actor_decoration.rs:65`）。`new_shared` は表を `RefCell::new(HashMap::new())` で新しく作る（`draw_metrics.rs:210`）。共有するのはフォント候補の台帳（`FontCatalog`）だけで、それも場所ごとに `Rc::new(FontCatalog::new(..))`（`actor_decoration.rs:63`）なので、場所をまたいで共有する表は無い | 初めて測る字ごとに 1 件（`measure`） | 台詞の切れ目の `sync_talk` が既定の鍵の 1 スカラーの成功した字のほかを捨てる。既定の鍵の 1 スカラーの字はわざと残す。表ごと消えるのは `ActorRender` を捨てるとき（再追従 `actor_attach.rs:407`・スコープを忘れる `actor_forget.rs:22`） | 場所 1 つあたり、既定の鍵で使われた Unicode のスカラーの種類の数（コードに数の上限は無いが、字の種類で頭打ち）。場所の数にコードの上限は無い（スコープ番号は `MAX_WINDOW_SCOPE = i32::MAX`（`crates/areka-placement/src/scope_set.rs:8`）まで受け、台本の `\p[N]` とシェルの `balloon.*`ブレスの箱の名前で決まる） | 約 65 バイト（計算。表の 1 枠 40 バイト（`Arc<str>` 16 ＋ `Option<GlyphProbe>` 20 を 8 に揃えた値）＋制御 1 バイト＋ `Arc<str>` の塊 約 24 バイト）。表の倍々の伸びの直後は 1 件あたり最大 約 120 バイト | 分からない（ゴーストが話す字の種類で決まる。`heap-1` の 20.8 分では表の作り直しが 2 回（20.5 KB の塊 2 個＝ 512 枠の表）見えた） | 場所 1 つあたり、文字として割り当てられた 149,813 字（Unicode 15.1・私用の領域を除く）を全部測ったとき 約 9.29〜17.14 MB（計算・底の 3.8〜7.0 %）。**上限での大きさはこれの場所の数倍**: 場所 2 つ 約 18.6〜34.3 MB（計算・底の 7.5〜13.9 %）・3 つ 約 27.9〜51.4 MB（計算・底の 11.3〜20.9 %）。私用の領域（137,468 字）まで入れると場所 1 つ 約 17.8〜32.9 MB・2 つ 約 35.6〜65.8 MB（計算）。場所の数に上限が無いので、コードが許す最大にはバイトの上限が無い。emo2 の走りで使われた場所は 2 つ（観測。`hour-before-1`・`memdiag-1`・`heap-1` の `run.log` で `テキスト供給面を予約スロットへ装着した` の行が各 2 行＝ `actor=0 place=Balloon` と `actor=1 place=Balloon`。再追従の行 `文字層の再追従` は 0 行で、表の作り直しは無い） | 0.89 KB（観測の上限の目安。`heap-1/heap-top.txt` の `DWriteMetrics::measure` 48.8 KB ÷ 55 トーク。表の作り直し 2 回の 41 KB を含む。ヒープの記録はプロセス全体なので、場所 2 つの表の合計） | 上限のある集まり（場所 1 つあたりは字の種類で頭打ち。場所の数にはコードの頭打ちが無いが、場所は台本が使うスコープと箱で決まり、トークの繰り返しでは増えない（3 本の走りで 2 つのまま・観測）。よって待機の上限の無い溜まりには入れず、10 % の決まりで起票する（下）） | `crates/areka-emo-text/src/draw_metrics.rs`（84・210・260〜272・319〜335・479・483 行）・`crates/areka-emo-text/src/actor.rs`（176・241 行）・`crates/areka-emo-text/src/actor_decoration.rs`（63・65 行）・`crates/areka-emo-text/src/layout.rs:211`・`heap-1/heap-top.txt`（19・20 位とまとめ）・各走りの `target\perf\idle-memory-growth\<走り>\run.log` |
| A-4 | Direct2D・DirectWrite の今の文字の絵（`ID2D1DeviceContext::CreateBitmap`・`IDWriteTextLayout::Draw`・`ID2D1RenderTarget::EndDraw` の下。`areka_emo_text` の文字の行の描画） | トークごとの文字の行の描画（`ViewboxExecutor::render_styled` → `sync_lines`） | 次のトークの作り直しで入れ替わると読む（推定） | 今のトークの文字の行の分（推定） | 分からない（D2D・DWrite の中で止まる） | トーク 1 回で入れ替わる（推定） | 約 0.5 MB（観測の上限の目安。窓の残り 492.6 KB。トーク 32 の段の標本の時点で `CreateBitmap` 234.7 KB・`DWrite Draw` 70.8 KB。底の 0.2 %） | 8.96 KB（観測の上限の目安。窓の残り ÷ 55。窓の前に作られた物が見えないため、作り直された長生きの物が丸ごと数えられる） | 上限のある集まり（推定。`EndDraw` の下の 290.7 KB のうちドライバの確保の分は A-5 と同じく上限が分からない） | `heap-1/heap-top.txt`（4・12・13 位・まとめ）・`record.md` のヒープの記録の節（トーク 32・44 で同じ塊が段と一緒に減らない） |
| A-5 | Intel の GPU のドライバ（`igd10umt64xe.dll`）・DirectComposition・d3d11 の中。areka のフレームの無い経路と、areka のメッセージの回しから win32k の呼び戻しで入る経路。wintf の面の描画（`render_surface`）の下のドライバの確保も同じ | ドライバ（トーク 49 の残る段にまとまって来た。窓の 1〜3 位の多くがこの範囲） | 分からない（ドライバの中） | 分からない（ドライバのソースが無く、20.8 分の 1 本の記録では頭打ちを見られない） | 分からない | 分からない | 分からない | 26.1 KB（観測の上限の目安。1,437.0 KB ÷ 55。大半はトーク 49 の 1 回の段で、均した見かけの数）。`render_surface` の下 3.46 KB（190.3 KB ÷ 55） | 分けられない（areka の外。上限の有無が分からない） | `heap-1/heap-top.txt`（1・2・6〜11・14・15・17・18 位とまとめ・Notes）・`record.md` のトーク 49 の表 |
| A-6 | トーク直後の約 1.5 MB の戻る段 | トークの後 | 30 秒前後で戻る（観測） | — | — | — | — | 0（戻る） | 溜まりではない（一時的な段。要件 6.8 で直さない） | `record.md` のトーク 32・44 の表。正体は分からない（標本の時点で生きているヒープの塊ではない。VirtualAlloc は記録していない） |

10 % の決まりの当て方（上限のある集まり）:

- A-2（記録の履歴）: ⑴ 0.6 MB と ⑵ 11.8 MB は底の 10 %（24.64 MB）の内。⑶ 本文の上限だけで数えたコードが許す最大 78.7 MB は 10 % を超える（`label`・`name` に長さの上限が無いので、厳密にはバイトの上限そのものが無い）。上限は件数と本文の字数で持っていてバイトの合計の上限が無く、5 種類の列が長い本文で満ちる形を除く手当ては無いので、⑶ を上限での大きさとして決まりを当て、**起票が要る**: `/kiro-discovery` で「記録の履歴（`areka-session` の `log_history`）の上限を件数と字数だけでなく種類ごとのバイトの合計でも持つ（上限での大きさがコードの許す最大で約 79 MB・private の底の約 32 %）」。これは待機の増えの元ではなく（待機では Script の列だけが 0.48 KB/トークで伸び、約 6.2 時間で止まる）、本 spec の直しの的にはしない（要件 6.7）。
- A-3（字の幅の控え）: A-2 と同じく、コードが許す最悪の形で決まりを当てる。表は場所ごとに 1 つずつあり（上の表）、場所の数にコードの上限が無いので、コードが許す最大にはバイトの上限が無く、10 % を超える。私用の領域を除いた割り当て済みの字だけで数えても、emo2 の走りで観測した場所 2 つで上の端 34.3 MB（底の 13.9 %）が 24.64 MB を超え、場所 3 つなら下の端 27.9 MB（底の 11.3 %）でも超える（24.64 ÷ 9.29 ＝ 2.65、24.64 ÷ 17.14 ＝ 1.44 なので、下の端は場所 3 つから、上の端は場所 2 つから超える）。**起票が要る**: `/kiro-discovery` で「字の幅の控え（`areka-emo-text` の `DWriteMetrics::cache`）が文字の場所ごとに 1 つずつあり、場所 1 つの上限が字の種類だけ・場所の数の上限が無い（割り当て済みの字だけで場所 1 つ約 9.3〜17.1 MB、場所 2 つ約 18.6〜34.3 MB・private の底の 7.5〜13.9 %。場所の数に比例して伸びる）。上限を場所をまたいだバイトの合計で持つ」。これも待機の増えの元ではなく（待機では場所 2 つの合計で 0.89 KB/トーク、話す字の種類が尽きれば止まる）、本 spec の直しの的にはしない（要件 6.7）。
- 起票の済み（2026-12-07）: A-2 は `log-history-byte-cap`、A-3 は `dwrite-metrics-cache-cap` として `/kiro-discovery` で起票した（`.kiro/specs/<名前>/brief.md`・roadmap の「idle-memory-growth の持ち越し」）。
- A-4（今の文字の絵）: 約 0.5 MB（底の 0.2 %）。起票しない。
- A-5（ドライバ）: 上限が分からないので決まりを当てられない。待機の残りの増えとしては下の「直しの後に残ると見込む増え」で扱い、7.2 の走りの後に調べ直す（下）。今は起票しない。

枝の決め（タスク 4.4 の決まりを順に当てた）:

1. areka の外か（要件 6.6）: 当たらない。A-1 は wintf の `EcsWorld` が持つ World の中の集まりで、areka の側（`try_tick_world`）で捨てる口を呼べる。増えの元の一部（下の計算で約 2 割）が areka の持つ集まりに現れているので、「areka の持つ集まりに現れない」とは言えない。
2. 上限の無い溜まりがあるか: ある（A-1）。よって「上限のある集まりだけで説明がつく」（直さずに閉じる）の枝には入らない。
3. **選んだ枝: 上限の無い溜まりを直す**（タスク 5〜7 へ進む）。

残りの傾き（4.4 の式。上限の無い A-1 を直した後に残ると見込む分を出すため、A-1 も引いて並べる）:

`残りの傾き = 後半の窓の傾き − Σ(トークあたりの増え[KB] × 後半の窓のトーク数 79 ÷ 後半の窓の分 30.0 ÷ 1024)`（すべて計算）

| 引く物 | トークあたりの増え | 傾きへの換算（MB/分） | 引いた後の残り（MB/分） |
|---|---|---|---|
| 後半の窓の傾き（`hour-before-1`） | — | — | 0.0526 |
| A-1 除去の記録（長さで数えた値・`memdiag-1`） | 4.05 KB | 0.0104 | 0.0422 |
| A-2 記録の履歴（`heap-1`） | 0.48 KB | 0.0012 | 0.0410 |
| A-3 字の幅の控え（`heap-1`） | 0.89 KB | 0.0023 | 0.0387 |
| A-4 今の文字の絵 | 引かない（入れ替わる物で、定常の傾きには効かないと読む） | — | 0.0387 |

- 上限のある集まり（A-2・A-3）だけを引いた残りは 0.0526 − 0.0035 ＝ 0.0491 MB/分で、上限 0.010 MB/分を超える。A-1 を足して引いても 0.0387 MB/分で、上限を超える。
- A-1 を Vec の容量（長さの最大 2 倍）で数えると 0.0208 MB/分になり、残りは 0.0283 MB/分（計算）。それでも上限を超える。
- A-1 の分あたりの件数は `memdiag-1` の値で、うち `MonitorWatch`（378.4 件/分）はフレームの回数に比例する。フレームの回数は機械の CPU の負荷で変わるので、走りごとに揺れうる（`memdiag-1` の機械全体の CPU の平均は 47.31 %、`hour-before-1` は 65.00 %。どちらも机なしの並走）。トークの速さは `hour-before-1` の後半 2.63 回/分（79 ÷ 30.0）と `memdiag-1` 2.58 回/分（88 ÷ 34.06）でほぼ同じ。

直しの後に残ると見込む増え（タスク 7.2 の走りの見込み）:

- 除去の記録の直し（`try_tick_world` の末尾の `clear_trackers`）で消えると見込むのは、後半の傾きの約 2 割（0.0104 MB/分・容量で数えて最大約 4 割の 0.0208 MB/分）である。
- 直しの後の `hour-after-1` の後半の傾きは、約 0.032〜0.042 MB/分（0.0526 から A-1 の 0.0104〜0.0208 を引いた値・計算）と見込み、そこから A-2・A-3 を引いた残りの傾きも 0.028〜0.039 MB/分で上限 0.010 MB/分を超える見込みである。つまり、A-1 を直しただけでは `settled` にも「説明がつく」にもならない見込みで、7.2 の決まりどおりタスク 4 に戻って残りを調べることになる。
- 残ると見込む分の候補: A-5 のドライバの確保（`heap-1` の観測の上限の目安 26.1 KB/トーク。大半はトーク 49 の 1 回の段）と、まだ当てていない分（VirtualAlloc は記録していない・標本の間だけ生きる塊・解放の後もヒープが持つ領域）。戻ったときの調べは、`VIRT_ALLOC` を付けた記録と、ドライバの確保が頭打ちになるかを見る長い窓が要る。

次に進むタスク:

- 進む: タスク 5.1（A-1 をトークの繰り返しの決定論テストで赤にする。置き場は design.md の ReproTest の `crates/wintf/src/ecs/world/world_removed_messages_tests.rs`）→ 5.2（直しの形 `clear_trackers` と確かめる点 ⑴〜⑶ を今の木の grep つきで書く）→ 6（並走の 3 本の着地を待ち `main` を取り込む）→ 7.1（直し）→ 7.2（`hour-after-1`。上の見込みと並べる）→ 8。
- 行わない: 「areka の外」の閉じ方（上の 1）と「上限のある集まりだけで説明がつく」の閉じ方（上の 2）。タスク 4.2・4.3 は行った（4.1 で当てられなかったため）。
- 起票（進行役が行う）: A-2 の記録の履歴のバイトの上限の 1 件と、A-3 の字の幅の控えの場所をまたいだ上限の 1 件の、計 2 件（上）。

### 除去の記録の赤の再現（タスク 5.1）

テスト: `crates/wintf/src/ecs/world/world_removed_messages_tests.rs` の `removed_records_stay_bounded_over_repeated_talks`（`mod.rs` の宣言は `#[cfg(test)] #[path = "world_removed_messages_tests.rs"] mod removed_messages_tests;`）。`EcsWorld::new()` の上で、1 回のトークを「部品 `TextRow` を持つ実体を作る → `try_tick_world` → 消す → `try_tick_world`」とし、`Update` に毎 tick の `resource_scope`（`frame_system` の `MonitorWatch` と同じ積み方）を差して、トークを K ＝ 200 回繰り返す。除去の記録の長さは `mem_diag::MemCounts::read(..).removed_total`（部品の種類ごとの記録の長さの和）で数え、上限は 2 回目の後の長さの 2 倍。実時間・実機・SSP に頼らず、`#[global_allocator]` は差し替えない。

直しの無い今の木（`a6b76f6bf`）での赤の出力（`cargo test -p wintf --lib removed_messages_tests`）:

```
removed records after talk 2 = 6, after talk 200 = 600, bound = 12
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1833 filtered out
```

- 2 回目の後の長さ 6（トーク 1 回で tick 2 回の `resource_scope` 2 件＋ despawn 1 件 ＝ 3 件）・K 回目の後の長さ 600（3 件 × 200 回。繰り返しの回数に比例して伸び、一度も減らない）・上限 12。
- 試しに `try_tick_world` の末尾（`mem_diag::emit_if_enabled` の後）へ `self.world.clear_trackers();` を 1 行足すと同じテストは緑になった（`test result: ok. 1 passed`）。その 1 行はすぐ戻し、枝には入れていない（直しはタスク 7.1）。

テストのファイルは枝にコミットしていない。置き場（作業場の `target\` の下・消えうる）:

- `target\perf\idle-memory-growth\repro\removed-messages-repro.patch`: テストのファイルの追加と `mod.rs` の宣言の 2 つをまとめた `git diff`。`git apply --check` が `a6b76f6bf` に通ることを確かめた。タスク 7.1 ではこれを `git apply` で当て直す
- `target\perf\idle-memory-growth\repro\mod-declaration.patch`: `mod.rs` の宣言だけの `git diff`
- `target\perf\idle-memory-growth\repro\world_removed_messages_tests.rs`: テストのファイルの写し

戻した後の枝の上: `git status --short` は `record.md` だけ・`cargo test -p wintf` は緑・`cargo fmt --all -- --check` は通る。

### 直しの形と確かめる点（タスク 5.2）

今の木（`540a38e56`。`origin/main` の `ca95e08c0` はまだ取り込んでいない）を読んで書いた。直しのコードはまだ入れていない（タスク 7.1）。grep はワークツリーの根で `git grep` を回した。

溜まりの元: A-1（上の分けの表）。bevy_ecs 0.19.1 の World の除去の記録（`RemovedComponentMessages`）は、資源の取り出し・部品の取り外し・despawn のたびに `messages_b` へ 1 件積まれ（`bundle/remove.rs:208`・`message/messages.rs:142`）、捨てる口は `World::clear_trackers` だけである。製品コードはこれを呼ばないので、20 種類の記録が起動からの累計を持ち続ける（`memdiag-1` で 35 本の間に一度も減らない・5.1 の赤で 200 回のトークで 600 件）。

#### 直しの置き場と形

- 置き場: `crates/wintf/src/ecs/world/mod.rs` の `EcsWorld::try_tick_world`（559 行）。13 本のスケジュールの最後 `try_run_schedule(FrameFinalize)`（640 行）、NCHITTEST のキャッシュの掃除（644 行）、相別観測 `tick_diag` の集計と行（651〜659 行）、`mem_diag::emit_if_enabled`（661 行）の後、`true`（663 行）の直前に `self.world.clear_trackers();` を 1 行足す。5.1 で試した置き場と同じ。
- `mem_diag` の後に置く理由: `[mem]` 行は読み手が読める記録（2 つのバッファの和）を数え続け、行の欄の形も変わらない。`clear_trackers` の後に置くと、この tick に積んだ記録が数から抜ける。
- bevy_ecs 0.19.1 の `clear_trackers` の中身（`src/world/mod.rs:1735〜1738`）は 2 つ: ⒜ `self.removed_components.update()`（`src/lifecycle.rs:451〜455`。部品の種類ごとに `Messages::update` を呼ぶ）、⒝ `self.last_change_tick = self.increment_change_tick()`。`Messages::update`（`src/message/messages.rs:193〜201`）は 2 つのバッファを入れ替えて古い方を空にする（容量は残す）。毎 tick 呼べば、記録は書かれた tick と次の tick の 2 回分だけ残る。除去の記録だけを捨てる公開の口は無い（`removed_components` の欄は `pub(crate)`）ので `clear_trackers` を使い、外部の crate はフォークも `[patch]` もしない。
- 1 フレーム遅らせる直しではない: 読み手が読む時点は変わらない。今と同じく、同じ tick の前段で書かれた記録はその tick の中で、後段や tick の間（窓の手続き）で書かれた記録は次の tick で読む。`clear_trackers` が捨てるのは、毎 tick 走る読み手が読み終えた記録（`RemovedComponents` は系ごとの読みのカーソルを持ち、2 tick の間にカーソルが必ず記録を越える）だけで、読む前に捨てる記録は無い（下の ⑴）。何かを次のフレームへ送る形もない。
- 利用者に見える動き（台本の再生・表示・記録の行の形）を変えない: ⒜ は読み手が読み終えた記録だけを捨てる（⑴）。⒝ の `last_change_tick` を読むのは、系の外から World を直に引いて変化の印を読む所だけで、製品コードにそういう所は無い（⑵）。`increment_change_tick` で World の時刻が tick ごとに 1 進むが、系の変化の見分けは系ごとの `last_run` と比べるので変わらない。時刻の一周は `Schedule::run` が毎回呼ぶ `world.check_change_ticks()`（`src/schedule/schedule.rs:564`）が今と同じく手当てする。tick の門が省いた回（`note_skipped_tick`・`crates/wintf/src/runtime/tick_bridge.rs:238`）は `try_tick_world` を通らないので捨てず、省いている間に積んだ記録は次に回った tick で読める（`crates/wintf/src/ecs/world/world_tick_gate_tests.rs:363` の `removals_made_during_skipped_frames_are_seen_by_the_next_run` は直しの後も同じ形で通る見込み: 外したのは tick の間なので `messages_b` に入り、次の tick で読まれ、2 度目の tick の末尾で捨てられる）。記録の行に出す欄は増減しない。
- 待機の CPU: tick ごとに部品の種類（`memdiag-1` で 20）の数だけバッファを入れ替える。計りは 7.2 の judge の数で見る（設計の Performance の節と同じ）。

#### 確かめる点 ⑴: 除去の記録を読む系の全部が毎回の tick で走るか

grep:

- `git grep -n "RemovedComponents<" -- 'crates/*.rs'` → 34 行。うちテストのファイル 4 行（`world_tick_gate_tests.rs` ほか）、doc の文だけの行 4 行（`crates/wintf/src/ecs/drag/mod.rs:111`・`crates/wintf/src/ecs/window/window_handle.rs:265`・`crates/wintf/src/ecs/window_proc/lifecycle.rs:64`・`crates/wintf/src/runtime/mod.rs:246`。`drag/mod.rs:111` は `RemovedComponents<WindowDragging>` と書くが、その型を引数に持つ系は木に無い）、系の引数 26 行。
- `git grep -nE "\.removed::<|removed_with_id|removed_components\(\)|RemovedComponentMessages" -- 'crates/*.rs'` → 3 行。製品コードの読みは `crates/wintf/src/ecs/world/mem_diag.rs:60` の `world.removed_components().iter()`（長さを数えるだけ・`try_tick_world` の中で `clear_trackers` より前）の 1 か所。残り 2 行は doc（`mem_diag.rs:7`）とテストの名前（`crates/wintf/tests/ecs/tree_propagation_test.rs:139`）。
- `git grep -nE "run_if" -- 'crates/*.rs'`（テストのファイルを除く）→ 4 行（`crates/wintf/src/ecs/world/mod.rs:294・295・340・348`）。付く系は `init_wuc_resource`・`init_window_graphics`・`visual_resource_management_system`・`deferred_surface_creation_system` で、どれも `RemovedComponents` を引数に持たない（上の 26 行に無い）。
- `git grep -nE "run_schedule\(|\.run_system(_once)?\(|sched(ule)?\.run\(|register_system\(" -- 'crates/*.rs'`（テストのファイルを除く）→ 30 行。どれも `*_test_support.rs`・`examples/`・`crates/pilot/`・`#[cfg(test)]` の mod の中で、製品が `try_tick_world` の外でスケジュールを回す所は無い。`FixedUpdate`／`FixedMain` は 0 件で、固定の刻みのスケジュールは無い。

読み手の一覧（系の名前・スケジュール・読む部品・読みの行）。13 本のスケジュールは `try_tick_world` が毎回全部回す（616〜640 行）:

| スケジュール | 系 | 読む部品 | 読みの行 | 毎 tick 読むか |
|---|---|---|---|---|
| Layout | `build_taffy_styles_system`（`crates/wintf/src/ecs/layout/systems/taffy_systems.rs:23`） | `BoxStyle` | 32 行の引数を 39 行で読む | 読む（`run_if` なし・前に戻る所なし） |
| Layout | `sync_taffy_tree_system`（同 78 行） | `ChildOf`・`TaffyStyle` | 154 行 | 読む（同） |
| Layout | `compute_taffy_layout_system`（同 165 行） | `ChildOf`・`TaffyStyle` | 177 行 | 読む（同） |
| Layout | `cleanup_removed_entities_system`（同 347 行） | `TaffyStyle` | 351 行 | 読む（同） |
| PostLayout | `sync_simple_arrangements`（`crates/wintf/src/ecs/layout/systems/arrangement_systems.rs:12`。中身は `crates/wintf/src/ecs/common/tree_system.rs:16` の `sync_simple_transforms`） | `ChildOf` | `tree_system.rs:41` | 読む（同） |
| PostLayout | `mark_dirty_arrangement_trees`（同 32 行。中身は `tree_system.rs:52` の `mark_dirty_trees`） | `ChildOf` | `tree_system.rs:61` | 読む（同） |
| PreRenderSurface | `sync_surface_owner_parts`（`crates/wintf/src/ecs/graphics/visual/systems.rs:47`） | `OwnSurface`・`GraphicsCommandList` | 110 行 | 読む（同） |
| PreRenderSurface | `update_draw_trees`（同 233 行。引数の `TreeEdits` の `any`（184〜196 行）が 6 種類を毎回読み切る） | `VisualDrawContent`・`VisualTransform`・`VisualGroup`・`ChildOf`・`OwnSurface`・`VisualGraphics` | 248 行（本文の先頭） | 読む（同） |
| PreRenderSurface | `cleanup_surface_on_commandlist_removed`（`crates/wintf/src/ecs/graphics/systems/surface.rs:300`） | `GraphicsCommandList`・`DrawTree` | 313 行 | 読む（同） |
| Composition | `visual_property_sync_system`（`crates/wintf/src/ecs/graphics/systems/visual_sync.rs:323`） | `SurfacePlacement`・`VisualTransform` | 331〜332 行 | 読む（同） |
| Composition | `clip_sync_system`（`crates/wintf/src/ecs/graphics/systems/clip_sync.rs:65`） | `SurfacePlacement`・`VisualTransform` | 81〜82 行 | **WUC の資源か合成器が無い回は 73〜78 行で読む前に戻る**（下） |
| FrameFinalize | `reconcile_window_registry::<Window<WndState>>`（`crates/wintf/src/runtime/window_registry.rs:80`。登録は `crates/wintf/src/runtime/mod.rs:266` の `wire_new_path`） | `Window` | 85 行 | 読む（同） |
| FrameFinalize | `sync_scope_window_table`（`crates/areka-session/src/ghost_session_scope_rect.rs:119`。登録は同 163 行） | `WindowHandle` | 131 行 | 読む（同） |

設計の一覧（wintf の 8 ファイルと areka-session の 1 ファイル）と同じファイルの集まりで、増えていない。

一部の tick にしか読まない読み手は `clip_sync_system` の 1 本だけで、WUC の資源（`WucGraphicsResource`）か合成器が無い間は記録を読まずに戻る。直しの後は、その間に 2 tick より前に積まれた `SurfacePlacement`・`VisualTransform` の除去は読まれずに捨てられる。これは見える動きを変えない: ⒜ 同じ系の `Changed<…>` の問い合わせ（`ClipSyncFilter`・34〜42 行）も、戻った回に系の `last_run` が進むので、今でも WUC の無い間の変化の印は読まれずに消えている。WUC の無い間の取りこぼしは、今も除去の記録の側だけが残していたことになる。⒝ WUC の無い間は合成の木が無く、切り抜きを当てる相手が無い。装置を失ったときは `invalidate_dependent_components`（`crates/wintf/src/ecs/graphics/systems/window_pos.rs:126`）が有効な `VisualGraphics` を全部倒し（変化の印が立つ）、作り直された見た目は `Changed<VisualGraphics>` で全部の切り抜きを今の部品から組み直す。外れた `SurfacePlacement`・`VisualTransform` は、組み直しの時点で部品が無い形として読まれる。7.1 では、この 1 本を実際の失いの経路（`check_device_removed` → `invalidate_dependent_components`）のテストで緑のまま確かめる。

読み手を後から足す所: 系の登録が最初の tick より後になると、今は起動からの全部の記録を初回に読むが、直しの後は直近 2 tick の分しか読めない。製品の登録は、wintf の分が `EcsWorld::new`（`crates/wintf/src/ecs/world/mod.rs` の 230〜405 行）、`reconcile_window_registry` が `WinApp::run`（`crates/wintf/src/runtime/mod.rs:343`）の先頭の `wire_new_path`、`sync_scope_window_table` が `crates/areka/src/main.rs:171` の `ghost_session::register_systems`（`run()` より前）で、どれもメッセージの回し（最初の `try_tick_world`）より前に済む。

#### 確かめる点 ⑵: 系の外から World の変化の印を読む所が無いか

grep（テストのファイル・`*_test_support.rs`・`examples/`・`crates/pilot/` を除く）:

- `git grep -nE "is_resource_changed|is_resource_added|last_change_tick|read_change_tick|clear_trackers|clear_all\(|check_change_ticks|FixedUpdate|FixedMain" -- 'crates/*.rs'` → 3 行: `crates/areka-emo-present/src/presenter/refresh.rs:165`・`crates/areka-emo-text/src/actor_present.rs:165` の `world.read_change_tick()` と、⑶ の doc（`crates/wintf/src/runtime/mod.rs:246`）。
- `git grep -nE "(query|query_filtered)::<[^;]*(Changed|Added)<" -- 'crates/*.rs'` → 1 行: `crates/wintf/src/ecs/window/window_band.rs:120`。
- `git grep -nE "\.is_changed\(\)|\.is_added\(\)|last_changed\(\)|\.added\(\)|change_ticks|get_ref::<|resource_ref::<|ComponentTicks|\.has_changed_since|is_changed_since|\.changed_by\(" -- 'crates/*.rs'` → 34 行。

読み:

- `window_band.rs:120` の `world.query_filtered::<…, (Added<WindowHandle>, With<StayOnTop>)>()` は排他の系 `apply_window_band(world: &mut World)`（109 行。`crates/areka-placement/src/spawn.rs:718〜722` で `FrameFinalize` に登録）の中。bevy は排他の系を回す間 `last_change_tick` を系の `last_run` に置き換える（`src/system/exclusive_function_system.rs:113` の `last_change_tick_scope`）ので、`clear_trackers` の ⒝ の影響を受けない。
- `read_change_tick` の 2 か所と `get_resource_change_ticks` の 5 か所（`refresh.rs:160`・`actor_present.rs:160・198・299・620`）は、資源の変化の時刻を自分で控えた時刻か前の値と比べる（`is_newer_than(seen, now)` か値の一致）。World の `last_change_tick` を使わない。
- `crates/areka-runtime/src/frame/work_area_sync.rs:81〜82` の `is_changed()` は、`MonitorWatch` に持つ `SystemState` の `get(world)` で引いた `Res` の印で、`SystemState` が自分の `last_run` を持つ（bevy の `src/system/function_system.rs:464`）。しかも呼ぶのは排他の系 `frame_system`（`crates/areka-runtime/src/frame.rs:168`・`Update`）の中。
- 残りの `is_changed()`／`is_added()` は、どれも系の引数の `Query`・`Res`・`Ref`・`Mut` の印（`tree_system.rs:43・64・261`・`surface.rs:86〜88`・`surface_tone.rs:125・129`・`visual_sync.rs:355`・`visual/systems.rs:250・261・280・282`・`world_visual.rs:365〜392・430`（`update_draw_trees` から渡る `Query`）・`taffy_systems.rs:281`・`bitmap_source/systems.rs:119`・`typewriter_layout.rs:68`・`zorder_pair_establish.rs:139`・`ghost_session_scope_rect.rs:135`）で、系ごとの `last_run` と比べる。
- 系の外で除去の記録を読む所は `mem_diag.rs:60` の 1 か所で、`clear_trackers` より前に置く（上）。

テストの側: `try_tick_world` を呼ぶファイル 25 本のうち、World を直に引いて変化の印や除去の記録を読むもの（`query::<…Changed|Added…>`・`is_resource_changed`・`.removed::<`・`last_change_tick`）は 0 本。`clear_trackers()` を自分で呼ぶテストの 8 ファイル（`git grep -nE "\.clear_trackers\(\)" -- crates` → 26 行・すべてテスト）は、どれも `try_tick_world` を呼ばない（ファイルごとに数えて 0）。

#### 確かめる点 ⑶: 「どこでも呼ばない」と書く doc の直し

`git grep -n "clear_trackers" -- crates doc` のうちテストの外は `crates/wintf/src/runtime/mod.rs` の 1 行（246 行）だけ。直しと同じコミットで直すもの:

- `crates/wintf/src/runtime/mod.rs:245〜251`（`wire_new_path` の doc の「reconcile を `FrameFinalize` に置く理由」）: 「本クレートは `clear_trackers`/`clear_all` を **どこでも呼ばない**。bevy の `RemovedComponents<Window>` は `clear_trackers` までバッファに残り」を、`try_tick_world` が回した tick の末尾で `clear_trackers` を 1 度呼び、除去の記録は書かれた tick と次の tick の 2 回分残るので、毎 tick 走る `FrameFinalize` の系は取りこぼさない、という事実に合わせる。`clear_all` は今も製品コードで呼ばない（`git grep -nE "\.clear_all\(\)" -- crates` の製品コード 0 件）。
- `crates/wintf/src/ecs/world/world_tick_gate_tests.rs:361〜362` のテストの前の文: 「外した記録は `clear_trackers` を呼ばない限り捨てられない」を、回した tick の末尾でだけ捨て、省略の回には捨てない、という形に合わせる（テストの本文と名前はそのまま）。
- 記録の側: このファイルの 4.2〜4.4 の「本番で呼ばない」は直しの前の観測の記録なので書き換えない。`mem_diag.rs` の doc（7〜9 行）は「記録の長さ」と書くだけで、直しの後も正しい。

#### 直す所とほかの 3 本の重なり

直しが触るファイル: `crates/wintf/src/ecs/world/mod.rs`（1 行と 5.1 のテストの `#[path]` 宣言）・`crates/wintf/src/ecs/world/world_removed_messages_tests.rs`（5.1 のテスト・新しいファイル）・`crates/wintf/src/runtime/mod.rs`（doc）・`crates/wintf/src/ecs/world/world_tick_gate_tests.rs`（doc）。

| spec | 着地 | 触るファイル（調べた所） | 重なり |
|---|---|---|---|
| `mcp-ssp-catch-up` | 着地済み。`git fetch origin` の後の `origin/main` の先頭 `ca95e08c0`（PR #560）。この枝にはまだ取り込んでいない（`git merge-base --is-ancestor origin/main HEAD` は偽・分かれ目は `28f5e9e06`） | `git show --name-only ca95e08c0` の 60 ファイル。crate は `areka-kanade`・`areka-mcp`・`areka/src/mcp`・`areka-session/src/reload.rs` と `doc/ssp-mcp/` で、`crates/wintf` は 0 ファイル。足した行に `RemovedComponents`・`clear_trackers`・`removed::<`・`is_resource_changed`・`last_change_tick`・`query_filtered::<…Changed|Added…>` は 0 件 | 無い |
| `ghost-call` | 着地していない。枝 `claude/kiro-start-ghost-call-23f574`（ワークツリー `C:\home\maz\git\areka\.claude\worktrees\kiro-next-07f799`）・`spec.json` の `phase` は `tasks-generated`・タスク 16/32 が `[x]`・分かれ目 `28f5e9e06` から 28 コミット | 枝の差分 92 ファイル（`areka-kanade`・`areka-runtime`・`areka-session`・`areka` ほか。`crates/wintf` は 0）。design.md が挙げる `crates/(wintf|areka-session|areka-runtime)/src` のファイル 16 本に、直す 4 ファイルと読み手の 13 系のファイルは無い。tasks.md・design.md に `ecs/world/mod.rs`・`runtime/mod.rs`・`try_tick_world`・`clear_trackers`・`RemovedComponents`・`ghost_session_scope_rect`・`work_area_sync`・`window_registry` は 0 件。ワークツリーの未コミットの 4 ファイル（`areka-session` の `ghost_call_progress.rs`・`ghost_seats_pair_switch_test_support.rs`・`runtime_boot.rs`・`switch_seat.rs`）にも当たらず、足した行の読み手の語は 0 件 | 無い |
| `windows-rs-boundary-prep` | 着地していない。枝 `claude/kiro-start-windows-rs-boundary-prep-f9c2d1`（ワークツリー `C:\home\maz\git\areka\.claude\worktrees\kiro-start-bottom-row-text-clip-461b51`・未コミット 0）・`phase` は `tasks-generated`・タスク 21/21 が `[x]`・分かれ目 `28f5e9e06` から 26 コミット | 枝の差分 97 ファイル。`crates/wintf` は `ecs/window`・`window_proc`・`graphics`・`drag` ほかを触るが、直す 4 ファイルは 0。読み手の 13 系のファイルも 0。design.md は `try_tick_world` と `ecs/world/mod.rs` を「13 本は `SingleThreadedExecutor`」の説明（67 行）で挙げるだけで、変えない。足した行の読み手の語は 0 件。触る `crates/wintf/src/ecs/window/window_handle.rs` は 265 行に `RemovedComponents<Window>` を書く doc があるが、直しはこの文を変えない | 無い |

3 本とも直す所と重ならない（要件 7.3）。直しのコードはタスク 6 で 3 本の着地と `main` の取り込みを確かめてから入れる（要件 7.1）。取り込みの後に、⑴ の 2 つの grep（`RemovedComponents<`・`run_if`）と ⑵ の 3 つの grep をもう一度回し、読み手と系の外の読みが増えていないことを確かめ直す（7.1）。

#### 直しで消えると見込む分と 7.2 の見込み

- 消えると見込むのは A-1 の除去の記録の伸びで、`hour-before-1` の後半の傾き 0.0526 MB/分の約 2 割（長さで数えて 0.0104 MB/分・Vec の容量で数えて最大約 4 割の 0.0208 MB/分。上の 4.4 の節の計算）。直しの後は種類ごとの記録が 2 tick 分になり、トークや時間に比例して伸びない（5.1 のテストが緑になる形）。
- 7.2 の `hour-after-1` の後半の傾きは約 0.032〜0.042 MB/分、上限のある集まり（A-2・A-3）を引いた残りの傾きも 0.028〜0.039 MB/分と見込む。上限 0.010 MB/分を超えるので、7.2 の判定はまだ `rising` になる公算が大きく、その場合は 7.2 の決まりどおりタスク 4 に戻って残り（A-5 のドライバの確保と、まだ当てていない分）を調べる。

### VirtualAlloc つきのヒープの記録（heap-2・タスク 7 の前の調べの足し）

元のファイル: `results/heap-2/`（`heap-trace.txt`・`tracestats.txt`・`run-meta.txt`）。ETL（6.4 GB）と書き出し（`virtalloc-stacks.txt`・`heap-stacks.txt`・`va-events.txt`）は `target\perf\idle-memory-growth\heap-2\` に置いた（git に入れない）。取り方は `heap-trace.ps1 -Broker`（昇格なし・仲介役のカーネルの記録に `VIRT_ALLOC` を足した）。build は直しの前（`clear_trackers` 無し）。

| 項目 | 値 |
|---|---|
| 走り | areka pid 27008・起動 2026-12-06T22:32:38Z・`-Profile probe`・SSP なし・机なし |
| 記録の窓 | 22:43:45.16Z〜23:04:38.67Z（20 分 53.5 秒・失った buffer 0・失った event 0） |
| ヒープの残り（`-a heap`） | 3,451.9 KB・4,993 塊（`heap-1` は 2,896.4 KB） |
| VirtualAlloc の残り（`-a virtualalloc -stacks soc`） | 7,592 KB・97 回。最大は 1 回の 3,328 KB（`igd10umt64xe.dll` > `d3d11.dll` > `dcomp.dll` > `CoreMessaging.dll` > `user32.dll` > win32k の呼び戻し > `areka::main`）。ほかもほとんど `igd10umt64xe.dll`・`dxgkrnl.sys` の下 |
| VirtualAlloc の正味（`va-events.txt` の確定と解放をページで数えた・窓の中で確定して終わりまで残った量） | 窓の 0〜14 分は 0.3〜0.6 MB で横ばい。14.5 分（22:58:14Z）に 3,328 KB・1,600 KB・256 KB×2・268 KB の確定がまとまって来て 2.9 MB → 7.2 MB に上がり、そのまま残った |
| private の毎分の底（`procs.csv`） | 窓の 0〜14 分: 246.21 → 246.64 MB（0.031 MB/分）。15 分目: 252.12 MB（**＋5.5 MB の段**・戻らない）。15〜24 分: 252.12 → 252.60 MB |
| 段の時刻の areka | トーク 65（22:58:09Z・`OnSecondChange`）の再生中。run.log に変わった行は無い。本文の長さ（423 字）はそれまでの最大（521 字）より短い |
| 1,600 KB の確定 | 窓の中に 10 回（約 100 秒ごと）。多くは後で解放され、トークの後に戻る約 1.5 MB の段（A-6）と時刻と大きさが合う |

読み:

- 待機の private の増えは、なだらかな伸び（この窓の 0〜14 分で約 0.031 MB/分。A-1 の除去の記録を含む）と、まれに来て戻らない数 MB の段の重ね合わせである。段の正体は Intel の GPU のドライバの VirtualAlloc で、areka のメッセージの回しから DirectComposition の確定（commit）の中で確保される。`heap-1` のトーク 49 の段（ドライバの確保・A-5）と同じ形である。
- A-6（戻る約 1.5 MB の段）の正体は、ドライバの 1,600 KB の VirtualAlloc と読める（大きさと時刻が合う）。
- 残る問い: この段が上限のある集まり（ドライバが一番大きい要求に合わせて池を広げ、そこで止まる）か、上限の無い溜まりか。`hour-before-1` の後半の傾き 0.0526 MB/分のうち、どれだけが段かは、毎分の底を段と伸びに分けて数え直すと分かる（次の調べ）。段を起こすのが DirectComposition の面（大きさの変わる面の作り直し）なら、areka の側に面の作り方の手当ての余地がある。

### 直しの後の 1 時間の走り（`hour-after-1`・タスク 7.2）

元のファイル: `results/hour-after-1/`（`breakdown.txt`・`judge.txt`・`run-meta.txt`・`procs.csv`）。`run.log` は `target\perf\idle-memory-growth\hour-after-1\` に置いたまま。組み方と走らせ方は 3.1 と同じ（`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` で `cargo build -p areka --release`、32bit の SHIORI ヘルパを組んで `target\release\areka-shiori-host.x86.exe` へ写し、`invoke-perf-run.ps1 -Profile hour -Build release`）。判定は 3.2 と同じ（`idle-breakdown.py run`・`judge-perf.py --mode baseline`）。

条件（`hour-after-1/run-meta.txt`）と `hour-before-1` との違い:

| 項目 | hour-after-1 | hour-before-1 との違い |
|---|---|---|
| ビルド | release（`git_head` 8fe45cb57551df4d9e5d5b5e35715998f220344b＝ 7.1 の直しの入った木・`git_dirty_files` 0） | 直し（`try_tick_world` の末尾の `clear_trackers`）と、6 で取り込んだ `main` の変更が入っている |
| 実行体 | `target\release\areka.exe`（15,146,496 バイト・`exe_sha256` 80A73207D70E6F8F45806861E0D5479030EF3A722B58E71863776B23914F83F2） | 大きさが 74,752 バイト増えた（`main` の取り込みを含む） |
| 走りの長さ | `env_smoke_exit_ms` 3,600,000・`elapsed_sec` 3601・`areka_exit_code` 0・定常状態 `steady_sec` 3525 | 同じ水準 |
| 開始時刻 | 2026-12-06T23:48:41.032Z | — |
| 検体・同時に動かすもの・`RUST_LOG`・`cursor_park`・`precheck` | emo2（`sample_sha256` 54ba08c5…・`sample_commit` a03fe3d2…）・SSP なし・`info,areka_emo_present=debug`・8,8・ok | 同じ |
| 静かな机・機械全体の CPU の平均 | `quiet_mode = not_required`（机なしで並走）・21.47 % | 65.00 % より低い（フレームの回数が変わりうる。A-1 の `MonitorWatch` の件数はフレームに比例していた） |

直しの前と後の数（`breakdown.txt` の `mem`・`ws` の行。すべて観測）:

| 量 | hour-before-1（直しの前） | hour-after-1（直しの後） |
|---|---|---|
| 判定 `mem verdict` | `rising` | `rising` |
| 後半の窓の傾き `latter_slope_mb_per_min`（上限 0.010） | 0.0526 | 0.0417 |
| 末尾の窓と中間の窓の平均の差 `diff_mb`（上限 0.300） | 1.725（251.037 − 249.312） | 1.245（246.810 − 245.565） |
| 前半・後半の private の傾き `mem halves` | 0.0902・0.0526 | 0.2504・0.0417 |
| 毎分の底の private（1 分目 → 59 分目） | 246.410 → 251.551 MB | 237.305 → 247.770 MB |
| トーク（定常状態・後半の窓）とトークあたりの増え `mem talks` | 157 回・79 回・20.5 KB | 156 回・79 回・16.2 KB |
| WS − private（始め → 終わり） | 31.278 → −163.578 MB（WorkingSet の刈り込みを含む） | 31.643 → 33.267 MB（刈り込みは無い） |

毎分の底を段となだらかな伸びに分けた数（計算。毎分の底から「その分より後の底の最小」を取って、戻る山を除いた線を作り、隣の分との差が 0.3 MB を超えるところを段、残りをなだらかな伸びとした）:

| 窓 | hour-before-1 | hour-after-1 |
|---|---|---|
| 後半（30〜59 分・29 分） | 増え 1.731 MB。段 42 分目 0.527・56 分目 0.531 MB。なだらかな伸び 0.0232 MB/分 | 増え 1.610 MB。段 56 分目 1.035 MB。なだらかな伸び 0.0198 MB/分 |
| 全体（1〜59 分・58 分） | 増え 5.153 MB。段 4 分目 1.527・6 分目 0.313・21 分目 0.445・42 分目 0.527・56 分目 0.531 MB。なだらかな伸び 0.0312 MB/分 | 増え 10.465 MB。段 2 分目 0.894・4 分目 3.524・5 分目 1.359・19 分目 2.078・56 分目 1.035 MB。なだらかな伸び 0.0272 MB/分 |

4.4 の式で残りの傾きを出す（計算。トークあたりの増えは 4.4 の表と同じ値を使い、A-1 は直したので引かない）:

| 引く物 | 傾きへの換算（MB/分） | 引いた後の残り（MB/分） |
|---|---|---|
| 後半の窓の傾き（`hour-after-1`） | — | 0.0417 |
| A-2 記録の履歴（0.48 KB/トーク） | 0.0012 | 0.0405 |
| A-3 字の幅の控え（0.89 KB/トーク） | 0.0023 | 0.0382 |

読み:

- 後半の窓の傾きは 0.0526 → 0.0417 MB/分で、0.0109 MB/分下がった。4.4 の見込み（A-1 を長さで数えて 0.0104 MB/分下がり、0.032〜0.042 MB/分に収まる）の内にある。走りは各 1 本で、機械全体の CPU の平均も違う（65.00 % と 21.47 %）ので、この差のすべてが直しの効き目とは言い切れない。
- 直しの前の後半にあった 0.53 MB ほどの段 2 つ（42・56 分目）は、直しの後の後半では 56 分目の 1.035 MB の 1 つになった。0.53 MB の段が A-1 の Vec の容量の倍々の伸びだったという見立てと矛盾しないが、1 本ずつの走りでは確かめられない。
- 直しの後でも、段を除いたなだらかな伸びだけで 0.0198 MB/分あり、上限 0.010 MB/分を超える。段が上限のある集まり（ドライバの池の頭打ち）だと分かっても、なだらかな伸びだけで閉じられない。
- 前半の大きな段（2・4・5・19 分目・計 7.9 MB）は始めの底を下げ、終わりの底は 247.770 MB と直しの前（251.551 MB）より低い。段の大きさと時刻は走りごとに違い、heap-2 で見たドライバの VirtualAlloc の段（A-5）と同じ形と読める（この走りは記録を取っていないので確かめていない）。

閉じ方の決め（要件 7.5・7.6）:

- `settled` ではない（`rising`）。残りの傾き（4.4 の式）は 0.0382 MB/分で、上限 0.010 MB/分を超える。上限のある集まり（A-2・A-3）で説明がつく分は 0.0035 MB/分だけである。
- よって閉じない。7.2 の決まりどおり、タスク 4 に戻って残る増えを調べる。
- 残る増えの候補: ⑴ なだらかな伸び約 0.020 MB/分（約 7.7 KB/トーク）。直しの前の heap-2 では窓の 0〜14 分で 0.031 MB/分あり、ヒープの塊か VirtualAlloc かはまだ分けていない。⑵ ドライバの段（A-5）。頭打ちになるかは、もっと長い窓でないと分からない。
- 戻ったときの調べの形（案）: 直しの入った実行体で、仲介役（`heap-trace.ps1 -Broker`）の `VIRT_ALLOC` つきの記録を取る。なだらかな伸びをヒープの塊と VirtualAlloc に分け、ヒープの残りの上位の呼び出し元を heap-1 と並べる。段が頭打ちになるかは、記録なしの長い走りで見る。

### 直しの後の残る増えの調べ（`heap-3`・`hour-after-2`・タスク 7.3）

#### 取った走り

| 走り | 中身 | 置き場 |
|---|---|---|
| `heap-3` | 直しの入った実行体（`exe_sha256` 80A73207…＝ `hour-after-1` と同じ）で `heap-trace.ps1 -Broker`（`-Profile probe`・SSP なし・机なし・機械全体の CPU の平均 5.31 %・`areka_exit_code` 0）。記録の窓 2026-12-07T05:19:09.591Z〜05:40:05.500Z（20 分 55.9 秒・失った buffer 0・失った event 0・窓の中のトーク 57 回）。カーネルの記録に `VIRT_ALLOC` あり | `results/heap-3/`（`heap-top.txt`・`heap-extents.txt`・`heap-alloc-count.txt`・`heap-trace.txt`・`tracestats.txt`・`run-meta.txt`・`procs.csv`）。ETL と書き出し（`heap-stacks.txt`・`heap-stacks-count.txt`・`virtalloc-stacks.txt`・`va-events.txt`・`va-areka.txt`）は `target\perf\idle-memory-growth\heap-3\` |
| `hour-after-2` | 同じ実行体で 3.1 と同じ 1 時間の走り（`git_head` 92ca01100・SSP なし・机なし・機械全体の CPU の平均 5.10 %・`areka_exit_code` 0・開始 2026-12-07T05:46:05.604Z）。要件 5.6 の判定に使う走りは直しの後の 1 本（`hour-after-1`）のままで、これは揺れを見るための足しの走り | `results/hour-after-2/`（4 ファイル） |

#### 直しの後の 1 時間の走り 2 本（観測。段となだらかな伸びの分け方は 7.2 の節と同じ・計算）

| 量 | hour-after-1 | hour-after-2 |
|---|---|---|
| 判定 | `rising` | `rising` |
| 後半の窓の傾き（上限 0.010 MB/分） | 0.0417 | 0.0234 |
| `diff_mb`（上限 0.300） | 1.245 | 0.765 |
| トークあたりの増え `mem talks` | 16.2 KB | 9.1 KB |
| 後半の段 | 56 分目 1.035 MB | 無し |
| 後半のなだらかな伸び | 0.0198 MB/分 | 0.0155 MB/分 |
| 戻る山を除いた底の 10 分ごとの伸び（9〜19・19〜29・29〜39・39〜49・49〜59 分） | 253・10・23・14・132 KB/分 | 73・7・27・21・13 KB/分 |
| GPU の共有メモリ（毎 5 分の底） | 173〜203 MB で上下・傾き無し | — |

- 段を除いても、なだらかな伸びが 0.015〜0.020 MB/分残り、10 分ごとの伸びに減っていく形は見えない（1 時間の内では頭打ちにならない）。
- GPU の共有メモリは直しの前（`hour-before-1` 183〜203 MB）も後も横ばいで、ビットマップや面を areka が捨て忘れて溜める形は見えない（`procs.csv` の `gpu_shared_bytes`）。

#### ヒープの記録 `heap-3` の読み（観測）

| 量 | heap-1（直しの前・20.8 分・55 トーク） | heap-3（直しの後・20.9 分・57 トーク） |
|---|---|---|
| 窓の中で確保して終わりに生きている塊（Out） | 2,896.4 KB | 897.4 KB |
| うち bevy の除去の記録（`RemovedComponentMessages::write`） | 469.0 KB | 0（上位 15 に無い） |
| うち `areka::main`（ドライバの段・A-5） | 536.2 KB | 6.1 KB |
| うちドライバの自分のスレッド（`igd10umt64xe.dll` > `kernel32.dll`） | 900.8 KB | 270.1 KB |
| うち描く呼び出しの下のドライバ（`render_surface`・`CreateBitmap`・`EndDraw`） | 628.7 KB | 338.6 KB |
| うち上限のある集まり A-3（`DWriteMetrics::measure`）・A-2（`log_history::body_text`） | 48.8・26.2 KB | 48.8・27.6 KB |
| ヒープの広がり（Extents・窓の中でヒープが新たに確定した領域） | — | 676.0 KB |
| VirtualAlloc の正味（窓の中で確定して終わりに残った量） | —（heap-2 は 7,664 KB・14.5 分目の段を含む） | 716 KB（23 回・`ucrtbase.dll` > `DWrite.dll` > `d2d1.dll` の下が 280 KB、ほかはドライバと Rust の大きい Vec。段は無い） |
| 窓の中の private の毎分の底 | — | 246.39 → 247.04 MB（＋0.65 MB） |

時間を区切った数（`heap-extents.txt`。`-range 0 T` の Out は「0〜T 分に確保して T 分に生きている塊」と読んだ。xperf の help は「T1〜T2 の event を使う」とだけ書く）:

| T（分） | 2 | 4 | 6 | 8 | 10 | 12 | 14 | 16 | 18 | 20 | 20.9 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Out（KB） | 545 | 543 | 683 | 591 | 854 | 928 | 892 | 1,068 | 1,013 | 943 | 897 |
| Extents（KB） | 140 | 168 | 180 | 248 | 440 | 540 | 540 | 608 | 608 | 608 | 676 |

読み:

- 直しの前に一番大きかった areka の側の溜まり（bevy の除去の記録）は、ヒープの記録から消えた。7.1 の直しはヒープの上でも効いている。
- 直しの後に窓の中で確保されて生きている塊は 545〜1,068 KB の間を上下し、2 分目から終わりまで増え続ける形にならない。生きている塊の上位は、ドライバの確保と上限のある集まり（A-2・A-3）だけで、areka の持つ集まりで長さが伸び続ける物は上位に現れない。
- 一方、ヒープの広がり（Extents）は 140 → 676 KB と段を踏んで広がり、窓の中の private の伸び（0.65 MB）とほぼ同じ大きさである。VirtualAlloc の正味（716 KB）も、ヒープが広がった分と重なると読める（同じ確定を別の口から見ている）。つまり残る増えは、生きている物の量ではなく、ヒープが確定した領域の広がり（使っては返す確保の繰り返しによる断片化と高水位）と読む。
- 待機の確保の回数は 20 分 55.9 秒で 6,411,625 回（1 秒に約 5,100 回・合わせて 671,852.5 KB）で、上位は seriko のループの `LoopRuntime::on_tick`（1,141,854 回）・`hit_test_in_window`（602,572 回）・`ScopeStates::stage_slots`（549,248 回）・`event_listener::Event::listen`（451,929 回）・`update_draw_trees`（204,084 回）（`heap-alloc-count.txt`）。どれも確保して同じフレームの内に返す物で、溜まりではない。
- 確かめていないこと: ヒープの広がりがもっと長い時間で頭打ちになるか（1 時間の走り 2 本の内では止まらない）。広がりを生む確保の経路を 1 つに当てること（xperf の `-a heap` は広がりを経路に分けない）。

#### 分けと枝の決め

| 元 | 置き場 | 分け | 根拠 |
|---|---|---|---|
| A-1 bevy の除去の記録 | wintf の World | 直した（7.1） | heap-3 で 0 KB（heap-1 は 469.0 KB） |
| A-2 記録の履歴・A-3 字の幅の控え | areka-session・areka-emo-text | 上限のある集まり（起票済み 2 件） | heap-3 でも同じ大きさ（27.6 KB・48.8 KB） |
| A-5 ドライバの段 | Intel の GPU のドライバ（`igd10umt64xe.dll`）の VirtualAlloc | areka の外 | heap-3 の窓では段が無く、`hour-after-2` の後半にも段が無い。GPU の共有メモリは横ばい |
| ヒープの広がり（残りのなだらかな伸び 0.015〜0.020 MB/分） | プロセスのヒープ（OS のヒープの確定した領域） | areka の持つ集まりの数に現れない（要件 6.6）。ただし広がりを生むのは areka の確保の繰り返しなので、areka の側で手の打てる件が残る | 生きている塊が増え続けない一方で Extents が広がる（上の表）。待機で 1 秒に約 5,100 回の確保 |

選んだ枝: **要件 6.6 の閉じ方**（増えの元が areka の持つ集まりに現れない所、ここでは OS のヒープの広がりにあると根拠つきで分かった）。areka の持つ集まりの中に上限の無い溜まりはもう当たらないので、タスク 7.4（2 本目の直し）は行わない。areka の側で手の打てる件（待機の確保の繰り返しを減らしてヒープの広がりを抑える）は `/kiro-discovery` で起票する。

閉じる前の注意（数の上の事実）: 直しの後の後半の傾きは 2 本とも上限 0.010 MB/分を超える（0.0417・0.0234）。要件 5.4 の「頭打ち」でも「上限のある集まりで数として説明がつく」でもなく、閉じる根拠は要件 6.6 だけである。1 日に直すと 0.015〜0.020 MB/分 ＝ 約 22〜29 MB で、ヒープの広がりが頭打ちになるかは確かめていない。

起票（7.3 の後に進行役が行った）: `idle-alloc-churn`（`.kiro/specs/completed/idle-alloc-churn/brief.md`・`roadmap.md` の台帳の行と末尾の一覧）。

## 閉じ方のまとめ（タスク 8）

- 判定に使った走り（要件 5.6）: 直しの前 `hour-before-1`（`rising`・後半の傾き 0.0526 MB/分）と、直しの後 `hour-after-1`（`rising`・0.0417 MB/分）の 2 本。`inconclusive` の走り直しは無い。ほかの走り（`memlong-1-recount`・`heap-1`・`memdiag-1`・`heap-2`・`heap-3`・`hour-after-2`）は判定に使わない（走りの一覧）。
- 閉じた枝: 上限の無い溜まり（A-1 bevy の除去の記録）を直して決定論テストを緑にし（7.1）、直しの後の残る増えを要件 6.6 の閉じ方で閉じた（7.3）。残る伸び（後半のなだらかな伸び 0.015〜0.020 MB/分）は areka の持つ集まりの数に現れず、プロセスのヒープの確定した領域の広がりと読んだ。
- 閉じる数の根拠: 「直しの後の残る増えの調べ」の節の表（heap-3 の生きている塊と Extents の時間の並び・heap-1 との比べ・1 時間の走り 2 本の比べ）。
- 閉じていないこと（数の上の事実）: 直しの後の傾きは上限 0.010 MB/分を超えたまま（要件 5.4 の「頭打ち」でも「上限のある集まりで数として説明がつく」でもない）。ヒープの広がりが長い時間で頭打ちになるかは確かめていない。
- 起票: `log-history-byte-cap`（A-2）・`dwrite-metrics-cache-cap`（A-3）・`idle-alloc-churn`（待機の確保の繰り返しとヒープの広がり）の 3 件。
- 行わなかったタスク: 7.4（2 本目の直し。7.3 で areka の持つ集まりの中に上限の無い溜まりが当たらなかったため）。タスク 4.2・4.3 は行った（4.1 で当てられなかったため）。
- トーク直後の約 1.5 MB の一時的な段（要件 6.8）の正体: ドライバの 1,600 KB の VirtualAlloc（heap-2 の節）。直していない。

### 待機の確保の繰り返しを減らした後の 1 時間の走り（`hour-after-3`・タスク 7.5）

直し（コミット 50448ab9f）: `heap-alloc-count.txt` の上位のうち、毎フレーム確保して返すだけの経路を 4 つ直した。利用者に見える動きは変えていない（ワークスペースのテスト緑・審査 APPROVED）。

- `ActorKey` を `Arc<str>` で持つ（seriko の毎刻みの鍵の複製 `String::clone` が 20.9 分で計 約 130 万回あった）。
- 当たり判定の走査の積み場をスレッドごとに使い回す（`hit_test_in_window` の `vec!` 602,572 回）。
- 毎フレームの待ち合わせ 3 か所（tick・vblank の中継・クリック透過）を `listener!` のスタックの待ち手にする（`Event::listen` の箱 計 451,929 回）。
- クリック透過の対象の集めをスレッドごとに使い回す（150,643 回）。
- 直していない上位: seriko の `on_tick` の `PatternState` の複製と `staged` の `Vec`、`stage_slots`・`shown_slots` の `BTreeSet`、`update_draw_trees` の `Vec`。再生の進め方の中身に手が入るので、`idle-alloc-churn` に残す。

走り（`results/hour-after-3/`）: 直しの入った release（`exe_sha256` 0CF944552C62079845A85F0C9572515CA778DB667984E37E872A57E7501C3343・組んだ木は 50448ab9f と同じ中身で、走りの開始時は未コミット＝ `git_head` 9907a6ee5・`git_dirty_files` 6）・SSP なし・机なし・機械全体の CPU の平均 12.19 %・`areka_exit_code` 0・開始 2026-12-07T07:49:55.428Z。

| 量 | hour-before-1 | hour-after-1 | hour-after-2 | hour-after-3 |
|---|---|---|---|---|
| 判定 | `rising` | `rising` | `rising` | `rising` |
| 後半の窓の傾き（上限 0.010） | 0.0526 | 0.0417 | 0.0234 | **0.0075** |
| `diff_mb`（上限 0.300） | 1.725 | 1.245 | 0.765 | 0.470 |
| トークあたりの増え | 20.5 KB | 16.2 KB | 9.1 KB | 2.8 KB |
| 後半の段 | 0.527・0.531 MB | 1.035 MB | 無し | 無し |
| 後半のなだらかな伸び（計算） | 0.0232 | 0.0198 | 0.0155 | 0.0116 |
| 戻る山を除いた底の 10 分ごとの伸び（29〜39・39〜49・49〜59 分・KB/分・計算） | — | 23・14・132 | 27・21・13 | 20・3・12 |

読み:

- 後半の窓の傾きは初めて上限 0.010 MB/分を下回った（0.0075）。ただし末尾の窓と中間の窓の差 0.470 MB が差の上限 0.300 MB を超えるので、判定は `rising` のまま（要件 4 の両方の条件を満たさない）。前半（4〜14 分目）の段 計 約 3.8 MB は後半には無い。
- 後半のなだらかな伸びは 0.0198・0.0155 → 0.0116 MB/分と下がり、上限に近づいた。走りは各 1 本で、機械全体の CPU の平均も違う（21.47・5.10・12.19 %）ので、下がった分のすべてが直しの効き目とは言い切れない。確保の回数を数え直す記録（heap-4）は取っていない。
- 閉じ方の枝は 7.3 のまま（要件 6.6）。残りの確保の繰り返しの削減は `idle-alloc-churn` に残す（brief の上位の数は直しの前の `heap-3` のもの）。

`hour-after-3` の後の足しの直し（コミット 2ff0935f0）: seriko の `LoopRuntime::on_tick` が毎刻み確保していた下ごしらえの `Vec`（`heap-3` で 80,063 回・51,818 KB）を、`LoopRuntime` の持つ積み場で使い回す。`areka-seriko` のテスト 790 件ほか緑。この直しは `hour-after-3` にも `heap-4` にも入っていない（どちらもその前に組んだ実行体）。

続く足しの直し（コミット ac32ea569）: 描画の木の更新の `run_round`（昇格の段の列）と `fill_world_visuals`（木を辿る積み場）の作業の `Vec` を thread_local で使い回し、seriko の `shown_slots` の `BTreeSet` は抽選の境を跨いだ刻みでだけ集める。`wintf`・`areka-seriko` のテスト緑（`wintf` の GPU のテスト 10 件が `heap-4` の走りと並べて回したときだけ赤になり、絞って回し直して緑）。これも `heap-4` には入っていない。

続く足しの直し（コミット 4b3e7b772）: `heap-3` で `exclusive_function_system::run_unsafe` の下の `FilteredAccess::add_read`（Access のビット集合の伸び）が 21 分で約 27 万回あった。入力の段の排他の系 4 つ（`dispatch_pointer_events`・`clear_balloon_hover_on_leave`・`clear_box_hover_on_leave`・`char_watch`）が毎フレーム `world.query` で `QueryState` を組み直していたもので、wintf の `with_cached_query`（World ごとに `QueryState` を thread_local へ持ち越す）に替えた。系の形 `fn(&mut World)` は変えていない。`wintf`・`areka-input`・`areka-emo-text` のテスト緑。`heap-4` には入っていない。

続く足しの直し（コミット e0ade572b）: seriko の刻みごとの `PatternState` の複製（`heap-4` で `on_tick` の 312,064 回・67,626 KB の大半）を軽くした。`PatternState` の表 4 本を `Arc` で共有し、書き換えは値が変わる時にだけ写す形にした。`areka-emo-compose`・`areka-seriko`・`areka-emo-present` のテストは緑。

### 確保の回数を減らした後のヒープの記録（`heap-4`・観測）

`heap-trace.ps1 -Broker` で取った（`-Profile probe`・SSP なし・机なし・`git_head` 7984c37cb）。実行体は `hour-after-3` と同じで、上の 2ff0935f0 以降の直しは入っていない。記録の窓は 2026-12-07T09:06:05.458Z〜09:26:48.641Z（20 分 43.2 秒・失った buffer 0・失った event 0）。元のファイルは `results/heap-4/`（`heap-totals.txt`・`heap-extents.txt`・`heap-alloc-count.txt`・`heap-trace.txt`・`run-meta.txt`・`procs.csv`）にあり、ETL は `target\perf\idle-memory-growth\heap-4\` に置いた。

| 量 | heap-3（20.9 分） | heap-4（20.7 分） |
|---|---|---|
| 確保の回数（窓の全体） | 6,411,625 | 3,859,707 |
| `hit_test_in_window`・`Event::listen`・`run_click_through` | 602,572・451,929・150,643 | 上位に無い |
| `LoopRuntime::on_tick`・`stage_slots` | 1,141,854・549,248 | 312,064・232,833 |
| 窓の終わりに生きている塊（Out） | 897 KB | 1,405 KB |
| Extents（2・4・8・12・16・20 分） | 140・168・248・540・608・608 KB | 92・524・800・908・908・1,264 KB |

読み:

- 確保の回数は約 4 割減った。直した経路は上位から消えた。
- Extents の広がりは止まっていない。heap-3 より小さくもならず、段（4・8・12・20 分目）を踏んで広がる。確保の回数を割合で減らしても、ヒープの広がりという問題は潰れていない。
- 何が段を生むのか（どの確保がどの番地に残って、新しい領域の確定を呼ぶのか）は、xperf の集計では追えない。

決め: この spec はここで閉じる。問題そのもの（Extents の段の原因）を追う手段を作り、原因を設計で取り除く仕事は、`idle-alloc-churn` に渡す（brief を書き直した）。
